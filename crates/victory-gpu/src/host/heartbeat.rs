//! Diagnostics: a GPU heartbeat (`VICTORY_GPU_HEARTBEAT`, on by default;
//! `0`: no queue, no fence and no thread). Every 100 ms a thread of ours
//! sends a 4-byte copy between two small buffers of its own, then a fence
//! signal, on a copy queue of its own, and times how long the fence takes to
//! complete.
//!
//! In the device-reset runs of a 16 GB PC the device went with a GPU timeout
//! from another context, seconds after paging peaked, while nothing of ours
//! was on the card. On this PC the copy takes 0.2 to 0.5 ms while the card
//! has other work, and 1.3 to 1.7 ms when it has none (waking up, by
//! inference); with two other copy queues keeping the copy engine busy, 8 to
//! 15 ms. One that takes longer says the copy engine, or the system's memory
//! manager feeding it, made a 4-byte copy wait that long. So the latency
//! tells when a stall begins, and how long before the loss. (An empty signal
//! would not tell: on this driver it completes without waiting for the copy
//! engine, in some 10 to 70 µs whether the engine is idle or busy.)
//!
//! A heartbeat that waits is waited for, never skipped: a stall reads as one
//! long latency. Each wait is bounded (100 ms at a time), so the largest
//! latency grows while a stall lasts. A heartbeat that has waited 500 ms logs
//! a line with the RAM pressure of that moment, and one more with its full
//! length when it completes. The thread takes no lock of ours and touches no
//! queue but its own; it ends when the host is dropped, the device is gone or
//! a signal fails. On every PC. Its only work is that copy, which shares the
//! copy engine with the copy queues of the title and of our own: 4 bytes
//! every 100 ms.

use std::ffi::OsStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::System::Threading::{
    CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::Interface;

/// From one heartbeat to the next.
const PERIOD: Duration = Duration::from_millis(100);
/// The longest one wait for the fence lasts before the thread looks again.
const STEP_MS: u32 = 100;
/// A heartbeat that waits this long is logged, once.
const SLOW: Duration = Duration::from_millis(500);

/// What the heartbeat measured, in microseconds.
pub(super) struct Beats {
    /// The latency of the last heartbeat that completed.
    last: AtomicU64,
    /// The largest since the last read; a heartbeat still waiting counts
    /// with what it has waited so far.
    largest: AtomicU64,
    /// Heartbeats completed.
    beats: AtomicU64,
    /// Lines logged for slow heartbeats.
    slow: AtomicU64,
    /// Copy queues made for a heartbeat.
    queues: AtomicU64,
    /// Whether a heartbeat thread runs.
    running: AtomicBool,
}

impl Beats {
    pub(super) const fn new() -> Self {
        Beats {
            last: AtomicU64::new(0),
            largest: AtomicU64::new(0),
            beats: AtomicU64::new(0),
            slow: AtomicU64::new(0),
            queues: AtomicU64::new(0),
            running: AtomicBool::new(false),
        }
    }

    /// The last latency and the largest since the previous call, which this
    /// resets; `None` when no heartbeat runs.
    fn latency_us(&self) -> Option<(u64, u64)> {
        if !self.running.load(Relaxed) {
            return None;
        }
        Some((self.last.load(Relaxed), self.largest.swap(0, Relaxed)))
    }

    /// A heartbeat that has waited `waited` so far.
    fn waiting(&self, waited: Duration) {
        self.largest.fetch_max(waited.as_micros() as u64, Relaxed);
    }

    /// A heartbeat that completed after `waited`.
    fn done(&self, waited: Duration) {
        let us = waited.as_micros() as u64;
        self.last.store(us, Relaxed);
        self.largest.fetch_max(us, Relaxed);
        self.beats.fetch_add(1, Relaxed);
    }
}

/// What the host's heartbeat measured.
static BEATS: Beats = Beats::new();

/// The host's heartbeat, in microseconds: the latency of the last heartbeat
/// and the largest since the previous call (which this resets; a heartbeat
/// still waiting counts with what it has waited so far). `None` when no
/// heartbeat runs: `VICTORY_GPU_HEARTBEAT=0`, or the device is gone.
pub(crate) fn heartbeat_latency_us() -> Option<(u64, u64)> {
    BEATS.latency_us()
}

/// Whether the switch's value asks for a heartbeat: unset, or not `0`.
fn wanted(value: Option<&OsStr>) -> bool {
    value.is_none_or(|v| v != "0")
}

/// The host's heartbeat on `device`, unless `VICTORY_GPU_HEARTBEAT=0`.
pub(super) fn from_env(device: &ID3D12Device) -> Option<Heartbeat> {
    begin(
        device,
        std::env::var_os("VICTORY_GPU_HEARTBEAT").as_deref(),
        &BEATS,
    )
}

/// The heartbeat's thread; it ends when this is dropped.
pub(super) struct Heartbeat {
    /// Set to end the thread: a manual-reset event it waits on.
    stop: HANDLE,
    thread: Option<std::thread::JoinHandle<()>>,
    #[cfg(test)]
    probe: Probe,
}

/// Tests: what the heartbeat runs on, to make it stand or end.
#[cfg(test)]
struct Probe {
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    fence_event: HANDLE,
    /// Whether each heartbeat runs its copy.
    copies: bool,
}

impl Drop for Heartbeat {
    fn drop(&mut self) {
        // SAFETY: our own event, closed below once the thread is gone.
        unsafe {
            let _ = SetEvent(self.stop);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        // SAFETY: as above.
        unsafe {
            let _ = CloseHandle(self.stop);
        }
    }
}

/// The thread's events: its fence's (auto-reset) and the stop.
struct Events {
    fence: HANDLE,
    stop: HANDLE,
}

// SAFETY: kernel handles, usable from any thread. The stop event outlives
// the thread (`Heartbeat::drop` joins it before closing the event).
unsafe impl Send for Events {}

/// What the thread sends to the card: its queue, fence and copy (`None`:
/// an empty signal).
struct Parts {
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    work: Option<Work>,
}

/// A heartbeat on `device` writing to `beats`, if `switch` (the value of
/// `VICTORY_GPU_HEARTBEAT`) asks for one.
fn begin(
    device: &ID3D12Device,
    switch: Option<&OsStr>,
    beats: &'static Beats,
) -> Option<Heartbeat> {
    begin_with(device, switch, beats, make_work)
}

/// [`begin`], with `work` making its copy. If that fails, each heartbeat is
/// an empty signal, which a busy copy engine does not hold up on this
/// driver, but the heartbeat still runs.
fn begin_with(
    device: &ID3D12Device,
    switch: Option<&OsStr>,
    beats: &'static Beats,
    work: fn(&ID3D12Device) -> windows::core::Result<Work>,
) -> Option<Heartbeat> {
    if !wanted(switch) {
        return None;
    }
    let (queue, fence, events) = match make(device, beats) {
        Ok(made) => made,
        Err(e) => {
            tracing::warn!(error = %e, "no GPU heartbeat: its queue, fence or events could not be made");
            return None;
        }
    };
    let (work, missing) = match work(device) {
        Ok(work) => (Some(work), None),
        Err(e) => (None, Some(e)),
    };
    let (stop, fence_event) = (events.stop, events.fence);
    #[cfg(test)]
    let probe = Probe {
        queue: queue.clone(),
        fence: fence.clone(),
        fence_event,
        copies: work.is_some(),
    };
    let parts = Parts { queue, fence, work };
    beats.running.store(true, Relaxed);
    let thread = std::thread::Builder::new()
        .name("victory-gpu-heartbeat".into())
        .spawn(move || {
            if run(&parts, &events, beats) {
                // SAFETY: no completion of the fence is still to set it.
                unsafe {
                    let _ = CloseHandle(events.fence);
                }
            } else {
                // The card may still run the copy, and the fence may still
                // set its event: all is kept.
                std::mem::forget(parts);
            }
            beats.running.store(false, Relaxed);
        });
    match thread {
        Ok(thread) => {
            match missing {
                None => tracing::info!(
                    "GPU heartbeat on: every {} ms a 4-byte copy and a fence signal on a copy queue of its own, timed (VICTORY_GPU_HEARTBEAT=0: off)",
                    PERIOD.as_millis()
                ),
                Some(e) => tracing::warn!(
                    error = %e,
                    "GPU heartbeat on, with an empty signal every {} ms on a copy queue of its own: its 4-byte copy could not be made, \
                     and a busy copy engine does not hold an empty signal up (VICTORY_GPU_HEARTBEAT=0: off)",
                    PERIOD.as_millis()
                ),
            }
            Some(Heartbeat {
                stop,
                thread: Some(thread),
                #[cfg(test)]
                probe,
            })
        }
        Err(e) => {
            beats.running.store(false, Relaxed);
            tracing::warn!(error = %e, "no GPU heartbeat: no thread for it");
            // SAFETY: our own events, which nothing waits on.
            unsafe {
                let _ = CloseHandle(stop);
                let _ = CloseHandle(fence_event);
            }
            None
        }
    }
}

/// The heartbeat's queue (copy, normal priority), fence and events.
fn make(
    device: &ID3D12Device,
    beats: &Beats,
) -> windows::core::Result<(ID3D12CommandQueue, ID3D12Fence, Events)> {
    // SAFETY: plain object creation; an event is closed if the next one
    // cannot be made.
    unsafe {
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_COPY,
            Priority: D3D12_COMMAND_QUEUE_PRIORITY_NORMAL.0,
            ..Default::default()
        })?;
        beats.queues.fetch_add(1, Relaxed);
        super::name(&queue, || "GPU heartbeat".into());
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let fence_event = CreateEventW(None, false, false, None)?;
        let stop = CreateEventW(None, true, false, None).inspect_err(|_| {
            let _ = CloseHandle(fence_event);
        })?;
        Ok((
            queue,
            fence,
            Events {
                fence: fence_event,
                stop,
            },
        ))
    }
}

/// What each heartbeat runs before its signal: a 4-byte copy between two
/// small buffers of its own, recorded once. An empty signal completes on
/// this driver without waiting for the copy engine (in 10 to 70 µs, idle or
/// busy); a copy waits for it.
struct Work {
    lists: [Option<ID3D12CommandList>; 1],
    _keep: (ID3D12CommandAllocator, [ID3D12Resource; 2]),
}

/// The heartbeat's copy: two buffers of 64 KiB in the card's memory, and a
/// list that copies 4 bytes from one to the other.
fn make_work(device: &ID3D12Device) -> windows::core::Result<Work> {
    const SIZE: u64 = 64 << 10;
    // SAFETY: plain object creation; the list names buffers kept with it.
    // Buffers start in the common state, which copies move them out of
    // implicitly (and back once the list has run, on a copy queue).
    unsafe {
        let buffer = |what: &'static str| -> windows::core::Result<ID3D12Resource> {
            let mut made: Option<ID3D12Resource> = None;
            device.CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    ..Default::default()
                },
                D3D12_HEAP_FLAG_NONE,
                &buffer_desc(SIZE),
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut made,
            )?;
            let made = made.ok_or_else(windows::core::Error::empty)?;
            super::name(&made, || what.into());
            Ok(made)
        };
        let from = buffer("GPU heartbeat copy source")?;
        let to = buffer("GPU heartbeat copy destination")?;
        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY)?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &allocator, None)?;
        list.CopyBufferRegion(&to, 0, &from, 0, 4);
        list.Close()?;
        Ok(Work {
            lists: [Some(list.cast()?)],
            _keep: (allocator, [from, to]),
        })
    }
}

/// A buffer of `size` bytes.
fn buffer_desc(size: u64) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    }
}

/// Heartbeats until the stop is set or the device is gone. Whether nothing
/// it sent is still on its way: then its copy can go and the fence's event
/// be closed (no completion of the fence is still to set it).
fn run(parts: &Parts, events: &Events, beats: &Beats) -> bool {
    let Parts { queue, fence, work } = parts;
    let mut value = 0;
    let mut next = Instant::now();
    loop {
        let rest = next.saturating_duration_since(Instant::now()).as_millis() as u32;
        // SAFETY: our own event.
        if unsafe { WaitForSingleObject(events.stop, rest) } != WAIT_TIMEOUT {
            return true;
        }
        value += 1;
        let began = Instant::now();
        next = began + PERIOD;
        // SAFETY: our own queue, list, fence and event. The list goes again
        // only once its last sending has run: each heartbeat is waited for.
        let sent = unsafe {
            if let Some(work) = work {
                queue.ExecuteCommandLists(&work.lists);
            }
            queue
                .Signal(fence, value)
                .and_then(|()| fence.SetEventOnCompletion(value, events.fence))
        };
        if let Err(e) = sent {
            tracing::info!(error = %e, "GPU heartbeat off: its signal could not be sent");
            return false;
        }
        // Waited for until it completes: a stall is one long latency. The
        // fence's value decides, not its event, which one completion seen
        // late may have left set.
        let mut told = false;
        loop {
            // SAFETY: our own events.
            let woke =
                unsafe { WaitForMultipleObjects(&[events.fence, events.stop], false, STEP_MS) };
            if woke != WAIT_OBJECT_0 && woke != WAIT_TIMEOUT {
                // Stopped (or the wait failed) while the fence is still to
                // set its event: that is left open.
                return false;
            }
            // SAFETY: a plain query.
            if unsafe { fence.GetCompletedValue() } >= value {
                break;
            }
            let waited = began.elapsed();
            beats.waiting(waited);
            if !told && waited >= SLOW {
                told = true;
                tell_slow(waited, false, beats);
            }
        }
        let waited = began.elapsed();
        beats.done(waited);
        // SAFETY: a plain query. A device that is gone completes every
        // fence with all bits set. (A fence set so from the CPU is not a
        // lost device: what was sent may still run, so it is all kept.)
        if unsafe { fence.GetCompletedValue() } == u64::MAX {
            tracing::info!(
                "GPU heartbeat off: the device is gone; the last heartbeat waited {} ms",
                waited.as_millis()
            );
            return false;
        }
        // A slow one ends with its full length, after its line as it
        // passed 500 ms if it had one. (Not when the device is gone: that
        // is no completion, and the line above says how long it waited.)
        if waited >= SLOW {
            tell_slow(waited, true, beats);
        }
    }
}

/// Logs a heartbeat that waited `waited` (`done`: and then completed), with
/// the pressure of the moment, read without a lock of ours.
fn tell_slow(waited: Duration, done: bool, beats: &Beats) {
    beats.slow.fetch_add(1, Relaxed);
    // (Not `Host::video_memory`: it notes what it read for the line on a
    // change of the card's budget, which a read from here would move.)
    let video = super::made_host().and_then(|host| host.video_memory_groups());
    tracing::info!(
        "{}",
        slow_line(waited.as_millis() as u64, done, super::ram_sample(), video)
    );
}

/// The line for a heartbeat that waited `ms` (`done`: and then completed),
/// with what [`super::ram_sample`] and [`super::Host::video_memory_groups`]
/// read.
fn slow_line(
    ms: u64,
    done: bool,
    ram: Option<(u64, u64, u64, u64, u64, u64)>,
    video: Option<[[u64; 4]; 2]>,
) -> String {
    let ram = ram.map_or_else(
        || "the RAM figures could not be read".to_string(),
        |(working, private, free, headroom, ..)| {
            format!(
                "the process had {} MB in memory and {} MB private, the PC {} MB free and {} MB left to commit",
                working >> 20,
                private >> 20,
                free >> 20,
                headroom >> 20
            )
        },
    );
    let video = video.map_or_else(
        || "the card's memory could not be read".to_string(),
        |[own, shared]| {
            format!(
                "the card's memory {} of {} MB in use, the PC's shared with the card {} of {} MB",
                own[1] >> 20,
                own[0] >> 20,
                shared[1] >> 20,
                shared[0] >> 20
            )
        },
    );
    format!(
        "GPU heartbeat slow: a heartbeat on a copy queue of ours {} after {ms} ms \
         (VICTORY_GPU_HEARTBEAT=0: no heartbeat); then {ram}; {video}",
        if done {
            "completed"
        } else {
            "had not completed"
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waits, 10 s at most, until `beats` has completed `n` heartbeats.
    fn until_beats(beats: &Beats, n: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(10);
        while beats.beats.load(Relaxed) < n {
            if Instant::now() > end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    /// Only `0` switches the heartbeat off.
    #[test]
    fn only_0_switches_the_heartbeat_off() {
        assert!(wanted(None));
        assert!(wanted(Some(OsStr::new("1"))));
        assert!(!wanted(Some(OsStr::new("0"))));
    }

    /// The 16 GB plan's T17.2: on an idle device a heartbeat's latency is
    /// recorded and stays under 100 ms; the thread ends when let go.
    #[test]
    fn an_idle_device_answers_the_heartbeat_within_100_ms() {
        static BEATS: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        let heartbeat = begin(&host.device, None, &BEATS);
        assert!(heartbeat.is_some(), "a heartbeat runs");
        assert!(until_beats(&BEATS, 3), "three heartbeats in 10 s");
        let (last, largest) = BEATS.latency_us().unwrap();
        eprintln!("idle heartbeat: last {last} us, largest of three {largest} us");
        assert!(
            largest >= last && largest < 100_000,
            "last {last} us, largest {largest} us"
        );
        drop(heartbeat);
        assert_eq!(BEATS.latency_us(), None, "no heartbeat runs once let go");
    }

    /// Its copy is made with it; without one, the heartbeat still runs, as an
    /// empty signal.
    #[test]
    fn without_its_copy_the_heartbeat_still_runs() {
        static BEATS: Beats = Beats::new();
        static WITHOUT: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        let with = begin(&host.device, None, &BEATS).expect("a heartbeat runs");
        assert!(with.probe.copies, "with its copy");
        let without = begin_with(&host.device, None, &WITHOUT, |_| {
            Err(windows::core::Error::empty())
        })
        .expect("a heartbeat runs");
        assert!(!without.probe.copies, "without");
        assert!(
            until_beats(&BEATS, 2) && until_beats(&WITHOUT, 2),
            "both beat"
        );
    }

    /// With the switch at 0 there is no heartbeat: no queue, no thread.
    #[test]
    fn with_the_switch_at_0_no_queue_is_made() {
        static BEATS: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        assert!(begin(&host.device, Some(OsStr::new("0")), &BEATS).is_none());
        assert_eq!(BEATS.queues.load(Relaxed), 0, "no queue");
        assert_eq!(BEATS.latency_us(), None, "no thread");
    }

    /// The host's own heartbeat starts with its device, unless switched off.
    #[test]
    fn the_host_starts_its_heartbeat_with_its_device() {
        if crate::host::host().is_none() {
            return;
        }
        if !wanted(std::env::var_os("VICTORY_GPU_HEARTBEAT").as_deref()) {
            assert_eq!(BEATS.queues.load(Relaxed), 0, "no queue");
            assert_eq!(heartbeat_latency_us(), None, "no thread");
            return;
        }
        assert!(until_beats(&BEATS, 1), "the host's heartbeat beats");
        assert!(heartbeat_latency_us().is_some());
    }

    /// A fence of the test's that a queue waits for; set when dropped, so
    /// the queue never stands for good.
    struct Gate(ID3D12Fence);

    impl Drop for Gate {
        fn drop(&mut self) {
            // SAFETY: a plain signal from the CPU.
            let _ = unsafe { self.0.Signal(1) };
        }
    }

    /// Makes `queue` stand until the gate is dropped.
    fn stand(device: &ID3D12Device, queue: &ID3D12CommandQueue) -> Gate {
        // SAFETY: a plain fence on our device, and a wait on our queue.
        unsafe {
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Wait(&fence, 1).unwrap();
            Gate(fence)
        }
    }

    /// A stall reads as one long heartbeat, not as missed ones: the largest
    /// latency grows while the queue stands, and a line tells it as it passes
    /// 500 ms, then one its full length. Let go in the middle of a stall, the
    /// heartbeat ends at once.
    #[test]
    fn a_stall_is_one_long_heartbeat_told_as_it_passes_500_ms_and_when_it_ends() {
        static BEATS: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        let heartbeat = begin(&host.device, None, &BEATS).expect("a heartbeat runs");
        assert!(until_beats(&BEATS, 1));
        // (Kept until the gates are open: the queue has work behind them.)
        let queue = heartbeat.probe.queue.clone();
        let stand = || stand(&host.device, &queue);
        let gate = stand();
        std::thread::sleep(Duration::from_millis(400));
        let before = BEATS.beats.load(Relaxed);
        let (_, so_far) = BEATS.latency_us().unwrap();
        assert!(
            so_far >= 150_000,
            "a waiting heartbeat counts while it waits: {so_far} us"
        );
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(
            BEATS.beats.load(Relaxed),
            before,
            "none completes while the queue stands"
        );
        drop(gate);
        assert!(
            until_beats(&BEATS, before + 2),
            "the heartbeat goes on after the stall"
        );
        let (_, largest) = BEATS.latency_us().unwrap();
        assert!(largest >= 500_000, "the stall is one latency: {largest} us");
        assert_eq!(
            BEATS.slow.load(Relaxed),
            2,
            "a line as it passes 500 ms, one when it ends"
        );
        let gate = stand();
        std::thread::sleep(Duration::from_millis(300));
        let began = Instant::now();
        drop(heartbeat);
        assert!(
            began.elapsed() < Duration::from_secs(1),
            "let go at once in a stall"
        );
        assert_eq!(BEATS.latency_us(), None);
        drop(gate);
    }

    /// The fence's value decides, not its event: a stray set of the event in
    /// the middle of a stall completes no heartbeat.
    #[test]
    fn a_stray_set_of_the_event_completes_no_heartbeat() {
        static BEATS: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        let heartbeat = begin(&host.device, None, &BEATS).expect("a heartbeat runs");
        assert!(until_beats(&BEATS, 1));
        let queue = heartbeat.probe.queue.clone();
        let gate = stand(&host.device, &queue);
        std::thread::sleep(Duration::from_millis(250));
        let before = BEATS.beats.load(Relaxed);
        for _ in 0..3 {
            // SAFETY: the heartbeat's event, open while its thread runs.
            unsafe { SetEvent(heartbeat.probe.fence_event) }.unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(BEATS.beats.load(Relaxed), before, "none completes");
        drop(gate);
        assert!(until_beats(&BEATS, before + 1), "it completes once open");
        drop(heartbeat);
    }

    /// The device-gone path: the fence set to all bits (as a lost device
    /// leaves every fence) in the middle of a stall ends the thread within
    /// 300 ms.
    #[test]
    fn a_fence_set_to_all_bits_ends_the_heartbeat() {
        static BEATS: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        let heartbeat = begin(&host.device, None, &BEATS).expect("a heartbeat runs");
        assert!(until_beats(&BEATS, 1));
        let queue = heartbeat.probe.queue.clone();
        let gate = stand(&host.device, &queue);
        std::thread::sleep(Duration::from_millis(200));
        // SAFETY: a plain signal from the CPU.
        unsafe { heartbeat.probe.fence.Signal(u64::MAX) }.unwrap();
        let began = Instant::now();
        while BEATS.running.load(Relaxed) && began.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let took = began.elapsed();
        assert!(!BEATS.running.load(Relaxed), "the thread ended");
        assert!(took < Duration::from_millis(300), "it ended after {took:?}");
        drop(heartbeat);
        drop(gate);
    }

    /// The latencies of the next `n` heartbeats `beats` completes, calling
    /// `meanwhile` as it waits (10 s at most).
    fn lasts(beats: &Beats, n: usize, mut meanwhile: impl FnMut()) -> Vec<u64> {
        let end = Instant::now() + Duration::from_secs(10);
        let mut seen = beats.beats.load(Relaxed);
        let mut got = Vec::new();
        while got.len() < n && Instant::now() < end {
            meanwhile();
            let now = beats.beats.load(Relaxed);
            if now != seen {
                seen = now;
                got.push(beats.last.load(Relaxed));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        got
    }

    fn median(mut of: Vec<u64>) -> u64 {
        of.sort_unstable();
        of.get(of.len() / 2).copied().unwrap_or(0)
    }

    /// Copy queues of the test that keep the copy engine busy: each sends
    /// lists of 8 copies of 64 MiB, two on the way at most.
    struct Busy {
        queues: Vec<(
            ID3D12CommandQueue,
            [Option<ID3D12CommandList>; 2],
            ID3D12Fence,
            u64,
        )>,
        keep: Vec<(ID3D12CommandAllocator, ID3D12Resource)>,
        from: Option<ID3D12Resource>,
    }

    impl Busy {
        fn new(device: &ID3D12Device, queues: usize) -> Busy {
            const SIZE: u64 = 64 << 20;
            // SAFETY: plain object creation; the lists name buffers kept here.
            unsafe {
                let buffer = || {
                    let mut made: Option<ID3D12Resource> = None;
                    device
                        .CreateCommittedResource(
                            &D3D12_HEAP_PROPERTIES {
                                Type: D3D12_HEAP_TYPE_DEFAULT,
                                ..Default::default()
                            },
                            D3D12_HEAP_FLAG_NONE,
                            &buffer_desc(SIZE),
                            D3D12_RESOURCE_STATE_COMMON,
                            None,
                            &mut made,
                        )
                        .unwrap();
                    made.unwrap()
                };
                let from = buffer();
                let mut busy = Busy {
                    queues: Vec::new(),
                    keep: Vec::new(),
                    from: Some(from.clone()),
                };
                for _ in 0..queues {
                    let to = buffer();
                    let queue: ID3D12CommandQueue = device
                        .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                            Type: D3D12_COMMAND_LIST_TYPE_COPY,
                            ..Default::default()
                        })
                        .unwrap();
                    let allocator: ID3D12CommandAllocator = device
                        .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY)
                        .unwrap();
                    let list = || {
                        let list: ID3D12GraphicsCommandList = device
                            .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &allocator, None)
                            .unwrap();
                        for _ in 0..8 {
                            list.CopyBufferRegion(&to, 0, &from, 0, SIZE);
                        }
                        list.Close().unwrap();
                        Some(list.cast::<ID3D12CommandList>().unwrap())
                    };
                    let lists = [list(), list()];
                    let fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
                    busy.queues.push((queue, lists, fence, 0));
                    busy.keep.push((allocator, to));
                }
                busy
            }
        }

        /// Keeps two lists on the way on each queue; a list goes again only
        /// once its last sending has run.
        fn feed(&mut self) {
            for (queue, lists, fence, sent) in &mut self.queues {
                // SAFETY: the test's own queues, lists and fences.
                unsafe {
                    while *sent < fence.GetCompletedValue().saturating_add(2) {
                        queue.ExecuteCommandLists(&lists[(*sent % 2) as usize..][..1]);
                        *sent += 1;
                        queue.Signal(&*fence, *sent).unwrap();
                    }
                }
            }
        }
    }

    impl Drop for Busy {
        /// Waits, 5 s at most, until what was sent has run; past that, keeps
        /// what it may still use.
        fn drop(&mut self) {
            let end = Instant::now() + Duration::from_secs(5);
            // SAFETY: plain queries.
            while self
                .queues
                .iter()
                .any(|(_, _, fence, sent)| unsafe { fence.GetCompletedValue() } < *sent)
            {
                if Instant::now() > end {
                    std::mem::forget(std::mem::take(&mut self.queues));
                    std::mem::forget(std::mem::take(&mut self.keep));
                    std::mem::forget(self.from.take());
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// The verifier's probe: while two copy queues of the test keep the copy
    /// engine busy, a heartbeat takes well longer than on an idle engine. An
    /// empty signal does not: on this driver it completes without waiting for
    /// the engine (7 us idle and busy in the verifier's probe). A software
    /// adapter has no copy engine to hold up (CI's runners have no GPU), so
    /// the probe needs a card.
    #[test]
    fn a_busy_copy_engine_holds_the_heartbeat_up() {
        static BEATS: Beats = Beats::new();
        let Some(host) = crate::host::host() else {
            return;
        };
        if victory_shader::emit::host::on_software_adapter(&host.device) {
            eprintln!("host device on a software adapter, no copy engine to hold up; skipped");
            return;
        }
        let heartbeat = begin(&host.device, None, &BEATS).expect("a heartbeat runs");
        // Other GPU tests of the parallel suite may load the card in either
        // phase (the verifier saw this fail once in five suite runs), so up
        // to three tries. An empty signal fails every one: about 30 us busy,
        // under the 1 ms floor.
        let mut tries = Vec::new();
        for _ in 0..3 {
            let idle = lasts(&BEATS, 5, || {});
            let mut busy = Busy::new(&host.device, 2);
            // (The first may have begun before the engine was busy.)
            let _ = lasts(&BEATS, 1, || busy.feed());
            let held = lasts(&BEATS, 5, || busy.feed());
            drop(busy);
            eprintln!("heartbeat on an idle copy engine {idle:?} us, on a busy one {held:?} us");
            let (idle, held) = (median(idle), median(held));
            if held >= 1_000 && held >= 4 * idle {
                drop(heartbeat);
                return;
            }
            tries.push((idle, held));
        }
        drop(heartbeat);
        panic!("median on an idle copy engine and on a busy one, in us, at each try: {tries:?}");
    }

    /// The slow line says how long the heartbeat waited and has the
    /// pressure numbers, in MB.
    #[test]
    fn the_slow_line_has_the_pressure_numbers() {
        const MB: u64 = 1 << 20;
        let ram = Some((
            11_000 * MB,
            25_000 * MB,
            182 * MB,
            900 * MB,
            16_000 * MB,
            40_000 * MB,
        ));
        let video = Some([
            [15_600 * MB, 12_800 * MB, 2_000 * MB, 0],
            [8_000 * MB, 4_500 * MB, 3_000 * MB, 0],
        ]);
        let line = slow_line(612, false, ram, video);
        assert!(line.starts_with("GPU heartbeat slow: "), "{line}");
        for part in [
            "612 ms",
            "11000 MB",
            "25000 MB",
            "182 MB",
            "900 MB",
            "12800 of 15600 MB",
            "4500 of 8000 MB",
        ] {
            assert!(line.contains(part), "{part} in {line}");
        }
        assert!(slow_line(612, false, None, None).contains("612 ms"));
    }
}

//! What goes up to copies in the card's memory goes up as it was when its
//! submission was prepared (`VICTORY_SEND_OWN`, on by default; `0`: as
//! before).
//!
//! The sends were copies out of the copies' CPU sides, which the card makes
//! when it comes to the submission. By then later submissions are prepared
//! (two frames of them with `VICTORY_RELAY`), and their refreshes have
//! written the same CPU sides: the earlier submission's shaders then read a
//! later one's bytes. For what the title's CPU writes that is as on the
//! console (it does not write what the card still reads). But the title's
//! own buffer copies are commands in its lists, and those are done by us
//! when a submission is prepared: "a value to a buffer, a draw that reads
//! it" in one submission and the same with another value in the next is
//! ordinary, and both draws read the second value.
//!
//! So each submission's bytes are taken out of the CPU sides into memory of
//! the submission's own when they are taken from the dirty lists, and the
//! card copies them from there. Runs of a few words, which a refresh that
//! sends only what changed makes many of, go as pairs of offset and value,
//! stored by one dispatch per copy; the others as a copy each.
//!
//! A copy of title memory with no RAM side (`crate::shadow`: a window,
//! `window_card_only`, or a title buffer's, `buffer_card_only`) has no CPU
//! side to take its bytes from: they are read out of title memory into the
//! same memory, where a page that is not there reads as zeros.

use super::*;
use crate::shadow::Shadow;

pub(crate) fn own() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SEND_OWN").is_none_or(|v| v != "0"))
}

/// Whether the pass that stores the words a submission sends could be made.
pub(super) fn ready(host: &Host) -> bool {
    pass(host).is_some()
}

/// Runs up to this many bytes go as pairs.
const SHORT: usize = 256;

/// Whether a run of `len` bytes at offset `at` of a copy goes as pairs.
fn short(at: usize, len: usize) -> bool {
    len <= SHORT && at.is_multiple_of(4) && len.is_multiple_of(4)
}

/// Whether a run of `len` bytes at offset `at` of a copy in the card's memory
/// is no copy command of its own, but pairs of one dispatch.
pub(crate) fn goes_as_words(at: usize, len: usize) -> bool {
    own() && short(at, len)
}

/// Whether the title's bytes that go in under flights' writes
/// (`Shadow::merge_under_writes`) go in by whole words
/// (`VICTORY_UNDER_WORDS=0`: by the bytes that changed, as before).
///
/// By bytes nearly every run (a float's three low bytes) was a copy command
/// of its own, and a submission with more than 4,096 of them stood until the
/// flights had landed: 4 to 14 ms of a steady frame (session play-1125-0203:
/// "more changed runs than a submission sends up"), for some 20 KB. Whole
/// words are pairs of one dispatch, and are not counted.
///
/// A word is taken to be the title's or the shaders', not shared: where the
/// title changed a byte of a word of which a flight's shader writes another
/// byte, that byte is as it was before the flight. The landing rests on the
/// same ([`crate::shadow::exact_back`]).
pub(crate) fn words_under() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| own() && std::env::var_os("VICTORY_UNDER_WORDS").is_none_or(|v| v != "0"))
}

const SCATTER: &str = r#"
#define RS "RootConstants(num32BitConstants=2, b0), SRV(t0), UAV(u0)"
cbuffer Part : register(b0) { uint at; uint count; };
ByteAddressBuffer pairs : register(t0);
RWByteAddressBuffer card : register(u0);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= count) return;
    uint2 p = pairs.Load2(at + id.x * 8u);
    card.Store(p.x, p.y);
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

fn pass(host: &Host) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let code = compile(SCATTER, windows::core::s!("main"), windows::core::s!("cs_5_1")).ok()?;
        // SAFETY: the code lives through the calls; the root signature is
        // inside it.
        unsafe {
            let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code).ok()?;
            let pso: ID3D12PipelineState = host
                .device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                })
                .ok()?;
            name(&pso, || "victory: changed words sent to the card".into());
            Some(Pass { root, pso })
        }
    })
    .as_ref()
}

/// Memory a submission's sends come from, mapped.
pub(super) struct Memory {
    buffer: ID3D12Resource,
    data: usize,
    size: u64,
}

// SAFETY: a D3D12 object (free-threaded) and its mapping, with one owner.
unsafe impl Send for Memory {}

/// What submissions that have run gave back.
static SPARE: Mutex<Vec<Memory>> = Mutex::new(Vec::new());

/// At most this much is kept (of the card's memory, with [`on_card`]).
fn kept() -> u64 {
    kept_for(on_card(), crate::residency::limited_host_ram())
}

/// 256 MiB of the card's memory; of RAM 768 MiB, and 256 MiB where little RAM
/// limits the budgets (`residency::limited_host_ram`). What is let go is made
/// anew when needed: memory given back is kept because making it again took
/// 3 % of the submitting thread in the opening (52e0c03).
fn kept_for(on_card: bool, limited: bool) -> u64 {
    if on_card || limited {
        256 << 20
    } else {
        768 << 20
    }
}

/// The size memory for `size` bytes is made with: by doubles, so that the
/// next of about this size finds it (what submissions send differs from frame
/// to frame), and at least 8 MiB; of RAM at least 2 MiB where little RAM
/// limits the budgets, so that small submissions do not hold 8 MiB each.
fn size_for(size: u64, on_card: bool, limited: bool) -> u64 {
    let least = if limited && !on_card {
        2 << 20
    } else {
        8 << 20
    };
    size.max(least).next_power_of_two()
}

/// Whether the memory lies in the card's memory, written by the CPU through
/// the bus (`VICTORY_SEND_BAR=1`): the copies on the card's drawing queue, which
/// nothing overlaps, then cross no bus. In a captured frame they took 5.4 ms of
/// the card's 30 (342 copies), and take 0.4 this way; but filling it takes the
/// submitting thread 8-9 ms a frame instead of 3 (73-93 MB, run card-3 against
/// card-1), so it is a loss while the card waits for that thread: off by
/// default.
fn on_card() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SEND_BAR").is_some_and(|v| v == "1"))
}

fn memory(host: &Host, size: u64) -> Option<Memory> {
    {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let fit = spare.iter().enumerate().filter(|(_, m)| m.size >= size).min_by_key(|(_, m)| m.size).map(|(i, _)| i);
        if let Some(i) = fit {
            return Some(spare.swap_remove(i));
        }
    }
    let size = size_for(size, on_card(), crate::residency::limited_host_ram());
    let mapped = if on_card() { host.mapped_card_buffer(size, false) } else { None };
    let (buffer, data) = match mapped {
        Some(made) => made,
        None => host.upload_buffer(size)?,
    };
    name(&buffer, || "bytes a submission sends up".into());
    Some(Memory {
        buffer,
        data: data as usize,
        size,
    })
}

/// The submission has run.
pub(super) fn give_back(memory: Memory) {
    let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
    spare.push(memory);
    spare.sort_by_key(|m| std::cmp::Reverse(m.size));
    while spare.iter().map(|m| m.size).sum::<u64>() > kept() {
        spare.remove(0);
    }
}

/// Since the last frame-rate line: bytes copied, runs copied, words stored,
/// microseconds of taking them out of the CPU sides.
pub(super) static STATS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// One copy's sends: ranges copied (offset in the copy, in the memory,
/// bytes), and its pairs (where in the memory, how many).
struct Copy {
    runs: Vec<(usize, u64, usize)>,
    pairs: (u64, u32),
}

/// Where a submission's bytes are taken to.
pub(super) struct Own {
    memory: Memory,
    copies: Vec<Copy>,
    /// Bytes of memory used.
    used: u64,
}

/// Runs whose pairs are one piece of work.
const RUNS_AT_A_TIME: usize = 4096;

/// Takes what `dirty` sends up out of the CPU sides, and out of title memory
/// for copies with no RAM side (`crate::shadow`, `window_card_only`,
/// `buffer_card_only`), which go up only this way: `None` leaves their
/// ranges unsent.
pub(super) fn take(host: &Host, dirty: &[(std::sync::Arc<Shadow>, Vec<(usize, usize)>)]) -> Option<Own> {
    let began = std::time::Instant::now();
    pass(host)?;
    // Runs of whole words of the copy: only those are pairs. (A byte beside
    // them in a word may be the card's.)
    let short = |&(a, b): &(usize, usize)| short(a, b - a);
    let mut at = 0u64;
    let mut copies = Vec::with_capacity(dirty.len());
    for (_, ranges) in dirty {
        let mut runs = Vec::new();
        for &(a, b) in ranges.iter().filter(|r| !short(r)) {
            runs.push((a, at, b - a));
            at += ((b - a) as u64).next_multiple_of(16);
        }
        let words: usize = ranges.iter().filter(|r| short(r)).map(|r| (r.1 - r.0) / 4).sum();
        copies.push(Copy { runs, pairs: (at, words as u32) });
        at += (words as u64 * 8).next_multiple_of(16);
    }
    if at == 0 {
        return None;
    }
    let memory = memory(host, at)?;
    let mut moves: Vec<(usize, usize, usize)> = Vec::new();
    // Out of title memory: of copies with no RAM side.
    let mut titled: Vec<(usize, usize, usize)> = Vec::new();
    let mut work: Vec<(usize, &[(usize, usize)], usize, bool)> = Vec::new();
    for ((shadow, ranges), copy) in dirty.iter().zip(&copies) {
        // A copy with no RAM side (`Shadow::card_data` null) sends title
        // memory itself, from the copy's start on: read now, after this
        // submission's refreshes, so as new as they would have taken it or
        // newer (what the title writes later is noted and goes up again).
        let side = shadow.card_data() as usize;
        let (from, title) = if side == 0 {
            (shadow.span().0 as usize, true)
        } else {
            (side, false)
        };
        let runs = copy
            .runs
            .iter()
            .map(|&(a, to, n)| (from + a, memory.data + to as usize, n));
        if title {
            titled.extend(runs);
        } else {
            moves.extend(runs);
        }
        // (80,000 runs of some words a frame: in pieces of work.)
        let mut to = memory.data + copy.pairs.0 as usize;
        for ranges in ranges.chunks(RUNS_AT_A_TIME) {
            let words: usize = ranges.iter().filter(|r| short(r)).map(|r| (r.1 - r.0) / 4).sum();
            if words > 0 {
                work.push((from, ranges, to, title));
                to += words * 8;
            }
        }
    }
    let one = |i: usize| {
        let (from, ranges, to, title) = work[i];
        let mut to = to as *mut [u32; 2];
        let mut read = [0u32; SHORT / 4];
        for &(a, b) in ranges.iter().filter(|r| short(r)) {
            let words = if title {
                // (Pages that are not there read as zeros.)
                copy_mapped(
                    read.as_mut_ptr().cast(),
                    (from + a) as *const u8,
                    b - a,
                    false,
                );
                read.as_ptr()
            } else {
                (from + a) as *const u32
            };
            for k in 0..(b - a) / 4 {
                // SAFETY: inside `read`, which holds a short run, or inside
                // the copy's mapping (its CPU side, which the thread that
                // asked, and waits, alone writes in these ranges); and inside
                // the memory, which has room for every pair, a piece of
                // work's behind the last one's.
                unsafe {
                    to.write([(a + k * 4) as u32, words.add(k).read_unaligned()]);
                    to = to.add(1);
                }
            }
        }
    };
    crate::land::each_under(work.len(), &one);
    STATS[0].fetch_add(
        moves.iter().chain(&titled).map(|m| m.2 as u64).sum(),
        Ordering::Relaxed,
    );
    STATS[1].fetch_add((moves.len() + titled.len()) as u64, Ordering::Relaxed);
    STATS[2].fetch_add(copies.iter().map(|c| u64::from(c.pairs.1)).sum(), Ordering::Relaxed);
    crate::shadow::copy_all(moves);
    crate::shadow::copy_all_mapped(titled);
    STATS[3].fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
    Some(Own { memory, copies, used: at })
}

impl Own {
    /// Records the sends into `list`; the copies that `looked` says are in
    /// `COPY_DEST`, the others in the common state. Those with a "before" are
    /// left readable by compute shaders.
    ///
    /// # Safety
    /// An open list of ours, whose compute state is set anew behind this.
    pub(super) unsafe fn record(
        &self,
        host: &Host,
        list: &ID3D12GraphicsCommandList,
        dirty: &[(std::sync::Arc<Shadow>, Vec<(usize, usize)>)],
        looked: impl Fn(&Shadow) -> bool,
        from: Option<&ID3D12Resource>,
    ) {
        // (With `crate::host::upq`: a copy of the memory in the card's.)
        let source = from.unwrap_or(&self.memory.buffer);
        let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let dest = D3D12_RESOURCE_STATE_COPY_DEST;
        let (mut first, mut last) = (Vec::new(), Vec::new());
        for ((shadow, _), copy) in dirty.iter().zip(&self.copies) {
            for &(a, from, n) in &copy.runs {
                // SAFETY: the caller's; live buffers, ranges inside them.
                unsafe { list.CopyBufferRegion(&shadow.buffer, a as u64, source, from, n as u64) };
            }
            let mut state = (looked(shadow) || !copy.runs.is_empty()).then_some(dest);
            if copy.pairs.1 > 0 {
                if let Some(was) = state {
                    first.push(transition(&shadow.buffer, was, write));
                }
                state = Some(write);
            }
            let hashed = shadow.card_sides().is_some_and(|(_, before, _)| before.is_some());
            if let Some(was) = state
                && hashed
                && (!copy.runs.is_empty() || copy.pairs.1 > 0)
            {
                last.push(transition(&shadow.buffer, was, read));
            }
        }
        // SAFETY: the caller's; live objects.
        unsafe {
            if !first.is_empty() {
                list.ResourceBarrier(&first);
            }
            if let Some(pass) = pass(host)
                && self.copies.iter().any(|c| c.pairs.1 > 0)
            {
                list.SetComputeRootSignature(&pass.root);
                list.SetPipelineState(&pass.pso);
                list.SetComputeRootShaderResourceView(1, source.GetGPUVirtualAddress());
                for ((shadow, _), copy) in dirty.iter().zip(&self.copies).filter(|(_, c)| c.pairs.1 > 0) {
                    list.SetComputeRootUnorderedAccessView(2, shadow.buffer.GetGPUVirtualAddress());
                    const MOST: u32 = 64 * D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION;
                    let (at, words) = copy.pairs;
                    let mut done = 0;
                    while done < words {
                        let n = (words - done).min(MOST);
                        let constants = [at as u32 + done * 8, n];
                        list.SetComputeRoot32BitConstants(0, 2, constants.as_ptr().cast(), 0);
                        list.Dispatch(n.div_ceil(64), 1, 1);
                        done += n;
                    }
                }
            }
            if !last.is_empty() {
                list.ResourceBarrier(&last);
            }
        }
    }

    /// The memory and the bytes of it used.
    pub(super) fn source(&self) -> (&ID3D12Resource, u64) {
        (&self.memory.buffer, self.used)
    }

    /// The memory, to be kept until the submission has run.
    pub(super) fn memory(self) -> Memory {
        self.memory
    }
}

#[cfg(test)]
mod tests {
    use super::{kept_for, size_for};

    const MIB: u64 = 1 << 20;

    #[test]
    fn little_ram_keeps_256_mib_of_send_memory() {
        assert_eq!(kept_for(false, true), 256 * MIB);
    }

    #[test]
    fn little_ram_makes_send_memory_from_2_mib() {
        assert_eq!(size_for(1, false, true), 2 * MIB);
        assert_eq!(size_for(3 * MIB, false, true), 4 * MIB);
        assert_eq!(size_for(9 * MIB, false, true), 16 * MIB);
    }

    #[test]
    fn enough_ram_and_the_card_keep_their_send_memory_sizes() {
        assert_eq!(kept_for(false, false), 768 * MIB);
        assert_eq!(kept_for(true, false), 256 * MIB);
        assert_eq!(kept_for(true, true), 256 * MIB);
        assert_eq!(size_for(1, false, false), 8 * MIB);
        assert_eq!(size_for(3 * MIB, false, false), 8 * MIB);
        assert_eq!(size_for(9 * MIB, false, false), 16 * MIB);
        assert_eq!(size_for(3 * MIB, true, false), 8 * MIB);
        assert_eq!(size_for(3 * MIB, true, true), 8 * MIB);
    }

    /// Windows of title memory in the card's memory with no RAM side
    /// (`crate::shadow`, `window_card_only`), on the host GPU: what goes up
    /// is read from title memory itself.
    mod windows_on_the_card {
        use super::super::*;
        use std::sync::Arc;
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc,
        };

        const LEN: usize = 1 << 20;
        const MEM_WRITE_WATCH: u32 = 0x20_0000;

        /// Write-watched title memory of the test's own (never given back),
        /// filled with `seed`'s bytes.
        fn title(seed: u8) -> &'static mut [u8] {
            title_with(seed, true)
        }

        /// [`title`], write-watched or not (`watch`).
        fn title_with(seed: u8, watch: bool) -> &'static mut [u8] {
            let watched = if watch { MEM_WRITE_WATCH } else { 0 };
            // SAFETY: a plain allocation of our own.
            let at = unsafe {
                VirtualAlloc(
                    std::ptr::null(),
                    LEN,
                    MEM_RESERVE | MEM_COMMIT | watched,
                    PAGE_READWRITE,
                )
            };
            assert!(!at.is_null());
            // SAFETY: `LEN` bytes just committed.
            let title = unsafe { std::slice::from_raw_parts_mut(at.cast::<u8>(), LEN) };
            for (i, b) in title.iter_mut().enumerate() {
                *b = (i * 7 + i / 251) as u8 ^ seed;
            }
            title
        }

        /// Runs what `record` puts into a list of ours, and waits for it.
        fn run(host: &Host, record: impl FnOnce(&ID3D12GraphicsCommandList)) {
            let (allocator, list) = host.make_prelude().expect("a list");
            // SAFETY: objects of our own, waited for before they go.
            unsafe {
                allocator.Reset().expect("reset");
                list.Reset(&allocator, None).expect("reset");
                record(&list);
                list.Close().expect("closed");
                let fence: ID3D12Fence = host
                    .device
                    .CreateFence(0, D3D12_FENCE_FLAG_NONE)
                    .expect("a fence");
                host.queue
                    .ExecuteCommandLists(&[Some(list.cast().expect("a list"))]);
                host.queue.Signal(&fence, 1).expect("signalled");
                while fence.GetCompletedValue() < 1 {
                    std::thread::yield_now();
                }
            }
        }

        /// What the window's card side holds.
        fn on_card(host: &Host, shadow: &Shadow) -> Vec<u8> {
            let (back, data) = host.shared_buffer(LEN as u64).expect("a buffer");
            // SAFETY: an open list; live buffers of `LEN` bytes or more.
            run(host, |list| unsafe {
                list.CopyBufferRegion(&back, 0, &shadow.buffer, 0, LEN as u64)
            });
            // SAFETY: the mapping, `LEN` bytes; the copy into it has run.
            unsafe { std::slice::from_raw_parts(data.cast_const(), LEN) }.to_vec()
        }

        /// A refresh of the whole window, then its sends up, as a
        /// submission does (`Host::card_before`): the ranges sent.
        fn send_up(host: &Host, shadow: &Arc<Shadow>) -> Vec<(usize, usize)> {
            refresh(shadow);
            send(host, shadow)
        }

        /// A refresh of the whole window.
        fn refresh(shadow: &Shadow) {
            let (start, len) = shadow.span();
            shadow.update(start as usize, len as usize);
        }

        /// The window's sends up, as a submission takes and records them:
        /// the ranges sent.
        fn send(host: &Host, shadow: &Arc<Shadow>) -> Vec<(usize, usize)> {
            let ranges = shadow.take_dirty();
            if ranges.is_empty() {
                return ranges;
            }
            let dirty = vec![(shadow.clone(), ranges.clone())];
            let own = take(host, &dirty).expect("sends of the submission's own");
            // SAFETY: an open list of ours.
            run(host, |list| unsafe {
                own.record(host, list, &dirty, |_| false, None)
            });
            ranges
        }

        #[test]
        fn a_window_with_no_ram_side_sends_title_memory_up() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0x5a);
            let shadow = Shadow::test_card_only_window(title.as_ptr() as u64, LEN as u64)
                .expect("a window on the card");
            assert!(shadow.carded(), "on the card");
            assert!(shadow.card_data().is_null(), "no RAM side");
            assert!(
                shadow
                    .card_sides()
                    .is_some_and(|(staging, before, _)| staging.is_none() && before.is_none())
            );
            assert!(shadow.card_held(0, LEN).is_empty(), "nothing held in RAM");
            let [count, bytes] = crate::shadow::card_only_windows();
            assert!(
                count >= 1 && bytes >= LEN as u64,
                "counted: {count} windows, {bytes} bytes"
            );
            let sent = send_up(host, &shadow);
            assert_eq!(sent, [(0, LEN)], "the whole window goes up the first time");
            assert!(
                on_card(host, &shadow) == title,
                "the card holds title memory"
            );
            assert!(shadow.card_data().is_null(), "still no RAM side");
        }

        #[test]
        fn a_change_to_title_memory_reaches_the_card_at_the_next_send() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0x33);
            let shadow = Shadow::test_card_only_window(title.as_ptr() as u64, LEN as u64)
                .expect("a window on the card");
            send_up(host, &shadow);
            assert!(!shadow.unwatched(), "the window's memory is write-watched");
            // A dword, and a run across a 64 KiB line.
            title[70_000..70_004].copy_from_slice(&0xdead_beefu32.to_le_bytes());
            title[(3 << 16) - 100..(3 << 16) + 100].fill(0xc3);
            let sent = send_up(host, &shadow);
            let bytes: usize = sent.iter().map(|r| r.1 - r.0).sum();
            assert!(
                bytes > 0 && bytes <= 3 << 16,
                "only the pages written go up: {sent:x?}"
            );
            assert!(on_card(host, &shadow) == title, "the card holds the change");
            assert!(
                send_up(host, &shadow).is_empty(),
                "nothing changed, nothing goes up"
            );
        }

        #[test]
        fn the_first_declared_write_gives_the_window_its_ram_side_filled_from_title_memory() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0x96);
            let shadow = Shadow::test_card_only_window(title.as_ptr() as u64, LEN as u64)
                .expect("a window on the card");
            send_up(host, &shadow);
            // Changed after the last send: the RAM side takes title memory as it is.
            title[200_000..200_100].fill(0x11);
            let at = title.as_ptr() as usize + 4096;
            shadow.writing(at, 256);
            assert!(!shadow.card_data().is_null(), "a RAM side");
            assert!(
                shadow
                    .card_sides()
                    .is_some_and(|(staging, ..)| staging.is_some())
            );
            assert!(
                shadow.card_held(0, LEN) == title,
                "filled whole from title memory"
            );
            assert_eq!(shadow.take_dirty(), [(0, LEN)], "all of it goes up next");
            assert!(
                shadow.writes_pending_in(at, at + 256),
                "the write is declared"
            );
        }

        #[test]
        fn a_window_made_as_before_keeps_its_ram_side() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            for card_only in [false, true] {
                // `true`: the card had no room, so the window is made as on a
                // larger PC.
                let title = title(0x0f);
                let shadow = Shadow::test_ram_window(title.as_ptr() as u64, LEN as u64, card_only)
                    .expect("a window");
                assert!(!shadow.card_data().is_null(), "a RAM side");
                if card_only {
                    assert!(!shadow.carded(), "no card side after the card had no room");
                }
                shadow.update(title.as_ptr() as usize, LEN);
                // SAFETY: the RAM side's mapping, `LEN` bytes.
                let held = unsafe { std::slice::from_raw_parts(shadow.card_data(), LEN) };
                assert!(held == title, "the RAM side holds title memory");
                if shadow.carded() {
                    send_up(host, &shadow);
                    assert!(on_card(host, &shadow) == title, "the card side too");
                }
            }
        }

        /// A title buffer's length off the 64 KiB line and off the dword
        /// line: its card side is [`LEN`] bytes.
        const BUFFER: usize = LEN - 1001;

        #[test]
        fn a_buffer_copy_with_no_ram_side_sends_title_memory_up() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0xa5);
            let shadow = Shadow::test_card_only_buffer(title.as_ptr() as u64, BUFFER as u64)
                .expect("a copy on the card");
            assert!(shadow.carded(), "on the card");
            assert!(shadow.card_data().is_null(), "no RAM side");
            assert!(
                shadow
                    .card_sides()
                    .is_some_and(|(staging, before, size)| staging.is_none()
                        && before.is_none()
                        && size == LEN as u64)
            );
            assert!(shadow.card_held(0, LEN).is_empty(), "nothing held in RAM");
            let [count, bytes] = crate::shadow::card_only_buffers();
            assert!(
                count >= 1 && bytes >= BUFFER as u64,
                "counted: {count} copies, {bytes} bytes"
            );
            let sent = send_up(host, &shadow);
            assert_eq!(
                sent,
                [(0, BUFFER)],
                "the whole buffer goes up the first time"
            );
            assert!(
                on_card(host, &shadow)[..BUFFER] == title[..BUFFER],
                "the card holds title memory"
            );
            assert!(shadow.card_data().is_null(), "still no RAM side");
        }

        #[test]
        fn a_change_to_a_title_buffer_reaches_its_copy_on_the_card_alone_at_the_next_send() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0x3c);
            let shadow = Shadow::test_card_only_buffer(title.as_ptr() as u64, BUFFER as u64)
                .expect("a copy on the card");
            send_up(host, &shadow);
            // A dword, a run across a 64 KiB line, and the buffer's last bytes.
            title[70_000..70_004].copy_from_slice(&0xdead_beefu32.to_le_bytes());
            title[(3 << 16) - 100..(3 << 16) + 100].fill(0xc3);
            title[BUFFER - 7..BUFFER].fill(0x9e);
            let sent = send_up(host, &shadow);
            let bytes: usize = sent.iter().map(|r| r.1 - r.0).sum();
            assert!(
                bytes > 0 && bytes <= 4 << 16,
                "only the pages written go up: {sent:x?}"
            );
            assert!(
                sent.iter().all(|r| r.1 <= BUFFER),
                "within the buffer: {sent:x?}"
            );
            assert!(
                on_card(host, &shadow)[..BUFFER] == title[..BUFFER],
                "the card holds the change"
            );
            assert!(
                send_up(host, &shadow).is_empty(),
                "nothing changed, nothing goes up"
            );
        }

        #[test]
        fn the_first_declared_write_gives_a_buffer_copy_its_ram_side_filled_whole() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0x69);
            let shadow = Shadow::test_card_only_buffer(title.as_ptr() as u64, BUFFER as u64)
                .expect("a copy on the card");
            send_up(host, &shadow);
            // Changed after the last send: the RAM side takes title memory as it is.
            title[200_000..200_100].fill(0x11);
            title[BUFFER - 3..BUFFER].fill(0x22);
            let at = title.as_ptr() as usize + 4096;
            shadow.writing(at, 256);
            assert!(!shadow.card_data().is_null(), "a RAM side");
            assert!(!shadow.card_only());
            let (staging, _, size) = shadow.card_sides().expect("on the card");
            let staging = staging.expect("the CPU's side");
            assert_eq!(size, LEN as u64, "the card side, rounded up to 64 KiB");
            // SAFETY: a live buffer.
            assert_eq!(
                unsafe { staging.GetDesc() }.Width,
                size,
                "the RAM side is made of the card side's size"
            );
            assert!(
                shadow.card_held(0, LEN) == title[..BUFFER],
                "filled whole from title memory, the buffer's length"
            );
            assert!(
                shadow.writes_pending_in(at, at + 256),
                "the write is declared"
            );
            assert_eq!(send(host, &shadow), [(0, BUFFER)], "all of it goes up next");
            assert!(
                on_card(host, &shadow)[..BUFFER] == title[..BUFFER],
                "the card holds it"
            );
        }

        /// A dword the structure builder stores by address in a title
        /// buffer's copy (`crate::memory`, `Shadow::keep_stores`), at offset
        /// 0x2100, and the title's write of a dword at 0x2000 in the same
        /// page: the T9 verifier's `probe_keep_stores_card_only_and_two_sided`.
        /// The copy is sent, the builder's dispatch keeps its stores, that
        /// submission's sends go up and its store lands on the card, the title
        /// writes, and the next sends go up. Returns what went up with the
        /// builder's submission, what went up after the title's write, and
        /// the card's side then.
        fn kept_store(
            host: &Host,
            shadow: &Arc<Shadow>,
            title: &mut [u8],
        ) -> (Vec<(usize, usize)>, Vec<(usize, usize)>, Vec<u8>) {
            send_up(host, shadow);
            shadow.keep_stores();
            let with_builder = send(host, shadow);
            let (up, data) = host.shared_buffer(1 << 16).expect("a buffer");
            // SAFETY: the mapping of a buffer of our own; an open list, live
            // buffers.
            unsafe { data.cast::<u32>().write(0xcafe_babe) };
            run(host, |list| unsafe {
                list.CopyBufferRegion(&shadow.buffer, 0x2100, &up, 0, 4)
            });
            title[0x2000..0x2004].copy_from_slice(&0x1234_5678u32.to_le_bytes());
            let after = send_up(host, shadow);
            (with_builder, after, on_card(host, shadow))
        }

        #[test]
        fn a_store_the_structure_builder_keeps_survives_a_title_write_in_its_page() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title(0x5a);
            let shadow = Shadow::test_card_only_buffer(title.as_ptr() as u64, BUFFER as u64)
                .expect("a copy on the card");
            let (with_builder, after, card) = kept_store(host, &shadow, title);
            assert_eq!(
                card[0x2100..0x2104],
                0xcafe_babeu32.to_le_bytes(),
                "the builder's store stays on the card (sent after the title's write: {after:x?})"
            );
            assert_eq!(
                after,
                [(0x2000, 0x2004)],
                "only the dword the title changed goes up"
            );
            assert!(
                card[..BUFFER]
                    .iter()
                    .zip(&title[..BUFFER])
                    .enumerate()
                    .all(|(i, (c, t))| c == t || (0x2100..0x2104).contains(&i)),
                "the card holds title memory beside the store"
            );
            assert!(
                !shadow.card_only(),
                "kept stores give the copy its RAM side"
            );
            assert_eq!(
                with_builder,
                [(0, BUFFER)],
                "the whole copy goes up ahead of the builder's stores"
            );
        }

        /// [`kept_store`] of a copy with both sides, as before T9: its RAM
        /// side made nothing new go up.
        #[test]
        fn a_store_the_structure_builder_keeps_in_a_copy_with_both_sides_survives_as_before() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            const BIG: usize = 16 << 20;
            // SAFETY: a plain allocation of our own, never given back.
            let at = unsafe {
                VirtualAlloc(
                    std::ptr::null(),
                    BIG,
                    MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                    PAGE_READWRITE,
                )
            };
            assert!(!at.is_null());
            // SAFETY: `BIG` bytes just committed.
            let title = unsafe { std::slice::from_raw_parts_mut(at.cast::<u8>(), BIG) };
            for (i, b) in title.iter_mut().enumerate() {
                *b = (i * 7 + i / 251) as u8 ^ 0x5a;
            }
            let shadow = Shadow::test_ram_buffer(at as u64, BIG as u64, false).expect("a copy");
            if !shadow.carded() {
                return; // the card had no room at this moment
            }
            let (with_builder, after, card) = kept_store(host, &shadow, title);
            assert_eq!(card[0x2100..0x2104], 0xcafe_babeu32.to_le_bytes());
            assert_eq!(after, [(0x2000, 0x2004)]);
            assert_eq!(card[0x2000..0x2004], title[0x2000..0x2004]);
            assert!(with_builder.is_empty(), "nothing new to send");
        }

        /// The T9 verifier's `probe_card_before_ordering`: a copy with no RAM
        /// side that a submission looks at (`crate::picked`) gets its RAM
        /// side in `Host::card_before` before what changed is taken, so the
        /// whole of it goes up ahead of the lists. A page the title wrote
        /// after the refresh (Q, at 0x30000) is then the same on the card and
        /// in the RAM side, and a shader's write in Q's 64 KiB piece puts only
        /// itself into title memory. Taken after, the card held Q's old
        /// bytes and the merge put them over the title's write.
        #[test]
        fn a_copy_on_the_card_alone_that_is_looked_at_goes_up_whole_before_the_merge() {
            let Some(host) = host() else {
                return; // no host GPU
            };
            if !crate::shadow::cards() || !host.card_ready() || !host.sends_from_title() {
                return; // no copies in the card's memory, or no sends of ours
            }
            let title = title(0x2d);
            let at = title.as_ptr() as usize;
            let shadow = Shadow::test_card_only_buffer(at as u64, BUFFER as u64)
                .expect("a copy on the card");
            // Among the copies whose changes `card_before` takes.
            shadow.test_among_carded();
            // The first submission: the whole copy goes up.
            shadow.update(at, BUFFER);
            let plan = host.card_before(&[], &Default::default(), false);
            run(host, |_| {});
            drop(plan);
            assert!(
                on_card(host, &shadow)[..BUFFER] == title[..BUFFER],
                "the first send"
            );
            // The next submission's refresh takes page P; the title writes
            // page Q after it.
            title[0x10000..0x10004].copy_from_slice(&0xaaaa_aaaau32.to_le_bytes());
            shadow.update(at + 0x10000, 4);
            title[0x30000..0x30004].copy_from_slice(&0xbbbb_bbbbu32.to_le_bytes());
            let picked = crate::picked::Ranges {
                written: Vec::new(),
                looked: vec![(shadow.clone(), at, BUFFER)],
            };
            let plan = host.card_before(&[], &picked, false);
            run(host, |_| {});
            let card = on_card(host, &shadow);
            let ram = shadow.card_held(0, LEN);
            let differ = card[..BUFFER]
                .iter()
                .zip(&ram)
                .filter(|(c, r)| c != r)
                .count();
            // A shader writes a dword in Q's piece, on the card.
            let (up, data) = host.shared_buffer(1 << 16).expect("a buffer");
            // SAFETY: the mapping of a buffer of our own; an open list, live
            // buffers.
            unsafe { data.cast::<u32>().write(0xdead_beef) };
            run(host, |list| unsafe {
                list.CopyBufferRegion(&shadow.buffer, 0x30100, &up, 0, 4)
            });
            let card = on_card(host, &shadow);
            let mut scratch = Vec::new();
            let merged = shadow.card_merge(0x30000, &card[0x30000..0x40000], &mut scratch);
            drop(plan);
            assert_eq!(
                title[0x30000..0x30004],
                [0xbb; 4],
                "title memory keeps the title's write ({differ} bytes differed between the card and the RAM side)"
            );
            assert_eq!(
                title[0x30100..0x30104],
                0xdead_beefu32.to_le_bytes(),
                "the shader's write is merged"
            );
            assert_eq!(merged, 4, "only the shader's write is merged");
            assert_eq!(differ, 0, "the card's side holds what the RAM side does");
        }

        /// The T7.2 verifier's `round_trip`: what the title writes reaches
        /// the card at the next refresh, also when it writes after the
        /// refresh's asking, in write-watched memory (`watch`) or not.
        fn round_trip(watch: bool) {
            let Some(host) = host() else {
                return; // no host GPU
            };
            let title = title_with(0x77, watch);
            let shadow = Shadow::test_card_only_window(title.as_ptr() as u64, LEN as u64)
                .expect("a window on the card");
            send_up(host, &shadow);
            assert!(on_card(host, &shadow) == title, "the first send");
            title[70_000..70_004].copy_from_slice(&0xdead_beefu32.to_le_bytes());
            title[(3 << 16) - 100..(3 << 16) + 100].fill(0xc3);
            send_up(host, &shadow);
            assert!(on_card(host, &shadow) == title, "the next refresh");
            // Written after the refresh's asking: on a page it took, and on
            // one it did not.
            title[200_000..200_008].fill(0x11);
            refresh(&shadow);
            title[200_000..200_008].fill(0x22);
            title[500_000..500_008].fill(0x33);
            send(host, &shadow);
            let card = on_card(host, &shadow);
            assert_eq!(
                card[200_000..200_008],
                [0x22; 8],
                "read at the send: as new as title memory"
            );
            send_up(host, &shadow);
            assert!(
                on_card(host, &shadow) == title,
                "a write after the asking goes up at the next refresh"
            );
        }

        #[test]
        fn writes_reach_the_card_at_the_next_refresh_in_watched_memory() {
            round_trip(true);
        }

        #[test]
        fn writes_reach_the_card_at_the_next_refresh_in_unwatched_memory() {
            round_trip(false);
        }

        /// The T7.2 verifier's stress: a first declared write gives the window
        /// its RAM side (`make_ram_side`) on another thread while the title
        /// writes the window and submissions refresh and send it. Once the
        /// title stops, a refresh and a send leave the RAM side and the card
        /// as title memory.
        #[test]
        fn a_window_given_its_ram_side_while_written_and_sent_ends_as_title_memory() {
            use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
            let Some(host) = host() else {
                return; // no host GPU
            };
            for round in 0..20u64 {
                let at = title(round as u8).as_ptr() as usize;
                let shadow = Shadow::test_card_only_window(at as u64, LEN as u64)
                    .expect("a window on the card");
                send_up(host, &shadow);
                let stop = AtomicBool::new(false);
                std::thread::scope(|s| {
                    s.spawn(|| {
                        let mut k = 0u32;
                        while !stop.load(Relaxed) {
                            let off = ((k as usize * 4099 * 4) % LEN) & !3;
                            // SAFETY: title memory of the test's own; nothing
                            // holds a reference to it meanwhile.
                            unsafe { ((at + off) as *mut u32).write_volatile(k) };
                            k = k.wrapping_add(1);
                        }
                    });
                    let maker = s.spawn(|| {
                        std::thread::sleep(std::time::Duration::from_micros(150 * round));
                        assert!(shadow.make_ram_side(), "a RAM side");
                    });
                    for _ in 0..30 {
                        send_up(host, &shadow);
                    }
                    maker.join().expect("made");
                    assert!(!shadow.card_only(), "round {round}: converted");
                    for _ in 0..5 {
                        send_up(host, &shadow);
                    }
                    stop.store(true, Relaxed);
                });
                send_up(host, &shadow);
                // SAFETY: title memory of the test's own; the writer is done.
                let title = unsafe { std::slice::from_raw_parts(at as *const u8, LEN) };
                assert!(
                    shadow.card_held(0, LEN) == title,
                    "round {round}: the RAM side"
                );
                let card = on_card(host, &shadow);
                let first = card.iter().zip(title).position(|(a, b)| a != b);
                assert!(
                    first.is_none(),
                    "round {round}: the card differs at {first:?}"
                );
            }
        }
    }
}

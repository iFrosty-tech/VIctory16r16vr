//! Presents on the display's refresh (`VICTORY_VBLANK_PACING`, on unless
//! `=0`). The frame clock ([`crate::frame`]) ticks from an instant of its own,
//! not from the display's vblank, and a windowed `Present(0)` is shown at the
//! first refresh after it. At 30 frames a second on a 60 Hz display, frames
//! that come near a vblank are then shown for 1 refresh and the next for 3
//! (16.7 ms, then 50 ms) while the counter still reads 30: the startup video
//! and the menus judder.
//!
//! A thread of ours ("victory-vblank") waits for each vblank of the display
//! presents go to and counts them, with the moment of the last one and the
//! period measured ([`Seen`]). When the frame interval is a whole number k of
//! refreshes (within 2 %: at 30 a second, 2 at 60 Hz, 3 at 90, 4 at 120, 6 at
//! 180, 8 at 240; not at 75, 144 or 165 Hz), a present goes half a refresh
//! after the vblank k after the last one's, far from the moment the display
//! takes a frame: each frame is shown for k refreshes. Every present reads
//! the vblanks afresh, so nothing is extrapolated for long.
//!
//! Only frames that keep to the interval are paced (the menus and the
//! videos). Pacing starts once [`ENGAGE_AFTER`] frames in a row each came
//! within an eighth of the interval of the one before and, together, took no
//! more than as many intervals and a 32nd of one. The title's clock is
//! absolute, so a scene that keeps up averages the interval exactly, even when
//! a heavy one (the video after the title screen) is a millisecond late on
//! some ticks; one that does not keeps falling behind it. Pacing stops at a
//! frame that took longer than the interval since the last present. A scene
//! slower than the interval (the world at about 19 frames a second, or one at
//! 28 or 29.9) presents as before, at once. A frame that comes just too late
//! for its refresh (the title's clock and the display drift apart: at 60.05
//! Hz, one refresh every 20 s) goes on the next one, and pacing goes on.
//!
//! The display and its rate come from the presenter, read again every second:
//! a change of rate or of display starts the count over. The mode's whole
//! hertz give the first period; the vblanks refine it.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::IDXGIOutput;

/// Frames in a row that keep to the interval before presents are paced.
pub(crate) const ENGAGE_AFTER: u32 = 30;

/// How far from a whole number of refreshes a frame interval may be, as a
/// share of the interval.
const WHOLE_WITHIN: f64 = 0.02;

/// Whether presents may be paced (`VICTORY_VBLANK_PACING`, on unless `=0`).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    let on = *ON.get_or_init(|| switch(std::env::var("VICTORY_VBLANK_PACING").ok().as_deref()));
    #[cfg(feature = "diagnostics")]
    let on = crate::ab::pick("VICTORY_VBLANK_PACING").unwrap_or(on);
    on
}

/// The switch's value: on unless `0`.
fn switch(value: Option<&str>) -> bool {
    value.map(str::trim) != Some("0")
}

/// The refresh period of a display mode of `hertz` (0 and 1 stand for the
/// hardware's default: unknown).
pub(crate) fn period_of(hertz: u32) -> Option<Duration> {
    (hertz > 1).then(|| Duration::from_secs_f64(1.0 / f64::from(hertz)))
}

/// How many refreshes of `period` a frame of `interval` is shown for: `None`
/// when that is not a whole number (within [`WHOLE_WITHIN`]) or there is no
/// wait at all.
pub(crate) fn refreshes_per_frame(interval: Duration, period: Duration) -> Option<u32> {
    if interval.is_zero() || period.is_zero() {
        return None;
    }
    let ratio = interval.as_secs_f64() / period.as_secs_f64();
    let whole = ratio.round();
    (whole >= 1.0 && (ratio - whole).abs() <= WHOLE_WITHIN * ratio).then_some(whole as u32)
}

/// Sleeps until `at`, if it is ahead.
pub(crate) fn sleep_until(at: Instant) {
    let now = Instant::now();
    if at > now {
        std::thread::sleep(at - now);
    }
}

/// The vblanks the thread has seen on the display presents go to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    /// Vblanks since the display was given (one missed by a late wake is
    /// counted by the time between).
    pub(crate) count: u64,
    /// When the last one was seen.
    pub(crate) at: Instant,
    /// The refresh period.
    pub(crate) period: Duration,
}

impl Seen {
    /// After a vblank seen at `at`. The gap since the last one is a whole
    /// number of refreshes, and moves the period a sixteenth of the way to
    /// the one it measures; a gap far from whole periods (a late wake) is
    /// counted, not measured, and one under half a period has no vblank in
    /// it. A new rate comes from the presenter's reading of the mode.
    fn next(self, at: Instant) -> Seen {
        let gap = at.saturating_duration_since(self.at).as_secs_f64();
        let p = self.period.as_secs_f64();
        if gap < p / 2.0 {
            return self;
        }
        let n = (gap / p).round();
        let measured = gap / n;
        let period = if (measured - p).abs() <= p / 8.0 {
            p + (measured - p) / 16.0
        } else {
            p
        };
        Seen {
            count: self.count + n as u64,
            at,
            period: Duration::from_secs_f64(period),
        }
    }
}

/// What the presenter and the thread share: the display presents go to, a
/// number that changes with it, its mode's period, and what was seen.
struct Watched {
    output: Option<IDXGIOutput>,
    generation: u64,
    period: Option<Duration>,
    seen: Option<Seen>,
    /// With no period from the mode: the first vblank seen, to measure one.
    first: Option<Instant>,
}

static WATCHED: Mutex<Watched> = Mutex::new(Watched {
    output: None,
    generation: 0,
    period: None,
    seen: None,
    first: None,
});
static CHANGED: Condvar = Condvar::new();

fn watched() -> MutexGuard<'static, Watched> {
    WATCHED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Presents go to `output` from now on (`None`: no display known), of
/// `period` by its mode: the count of its vblanks starts over.
pub(crate) fn watch(output: Option<IDXGIOutput>, period: Option<Duration>) {
    if output.is_some() {
        start();
    }
    let mut w = watched();
    *w = Watched {
        output,
        generation: w.generation + 1,
        period,
        seen: None,
        first: None,
    };
    CHANGED.notify_all();
}

/// The vblanks seen on the display presents go to, once there are some.
pub(crate) fn seen() -> Option<Seen> {
    watched().seen
}

fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        let spawned = std::thread::Builder::new()
            .name("victory-vblank".into())
            .spawn(watcher);
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "no thread to wait for the display's vblanks: frames go as they come");
        }
    });
}

/// The thread: waits for each vblank of the display presents go to. The
/// lock is never held while it waits.
fn watcher() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
    };
    // A late wake moves the moment presents are put at: ours goes before the
    // title's threads.
    // SAFETY: our own thread's pseudo handle.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let mut said = false;
    let mut have: Option<(u64, IDXGIOutput)> = None;
    loop {
        let generation = {
            let mut w = watched();
            while w.output.is_none() {
                have = None;
                w = CHANGED.wait(w).unwrap_or_else(|e| e.into_inner());
            }
            if have.as_ref().is_none_or(|(g, _)| *g != w.generation) {
                have = w.output.clone().map(|o| (w.generation, o));
            }
            w.generation
        };
        let Some((_, output)) = &have else {
            continue;
        };
        // SAFETY: a live output (`have` holds a reference to it).
        let waited = unsafe { output.WaitForVBlank() };
        let now = Instant::now();
        let mut w = watched();
        if w.generation != generation {
            continue;
        }
        match waited {
            Ok(()) => {
                let seen = match (w.seen, w.period, w.first) {
                    (Some(seen), ..) => Some(seen.next(now)),
                    (None, Some(period), _) => Some(Seen {
                        count: 0,
                        at: now,
                        period,
                    }),
                    (None, None, Some(first)) if now - first >= Duration::from_millis(1) => {
                        Some(Seen {
                            count: 1,
                            at: now,
                            period: now - first,
                        })
                    }
                    (None, None, _) => {
                        w.first = Some(now);
                        None
                    }
                };
                w.seen = seen;
            }
            Err(e) => {
                w.seen = None;
                drop(w);
                if !std::mem::replace(&mut said, true) {
                    tracing::warn!(error = %e, "no wait for the display's vblank: frames go as they come");
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// What a present does first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Presents at once.
    Now,
    /// Presents at this moment (sleeping until it, if it is ahead).
    At(Instant),
}

/// The presenter's pacing.
#[derive(Debug, Default)]
pub(crate) struct Pacer {
    /// Refreshes a paced frame is shown for (k).
    refreshes: u32,
    /// Whether presents are paced now.
    engaged: bool,
    /// While not paced: when the last frames in a row came, each within an
    /// eighth of the interval of the one before (at most ENGAGE_AFTER + 1).
    arrivals: VecDeque<Instant>,
    /// When the last present came (before any wait).
    last_arrival: Option<Instant>,
    /// When the last present went (after any wait).
    released: Option<Instant>,
    /// While paced: the vblank (by the thread's count) the last present
    /// went after.
    shown: Option<u64>,
    /// Frames that went one refresh late to keep the pacing.
    slips: u64,
}

impl Pacer {
    pub(crate) fn refreshes(&self) -> u32 {
        self.refreshes
    }

    pub(crate) fn engaged(&self) -> bool {
        self.engaged
    }

    pub(crate) fn slips(&self) -> u64 {
        self.slips
    }

    /// A present comes at `now`, with frames of `interval` (`None`: the
    /// title has set none); `seen`: the display's vblanks.
    pub(crate) fn step(
        &mut self,
        now: Instant,
        interval: Option<Duration>,
        seen: Option<Seen>,
    ) -> Step {
        let last = self.last_arrival.replace(now);
        let released = self.released.replace(now);
        let paced = interval.zip(seen).and_then(|(interval, seen)| {
            let fresh = now.saturating_duration_since(seen.at) <= seen.period * 8;
            let refreshes = refreshes_per_frame(interval, seen.period).filter(|_| fresh)?;
            Some((interval, seen, refreshes))
        });
        let Some((interval, seen, refreshes)) = paced else {
            self.let_go();
            return Step::Now;
        };
        self.refreshes = refreshes;
        let period = seen.period;
        // The vblank at or before now, by count, and when a vblank is.
        let since = now.saturating_duration_since(seen.at).as_nanos();
        let current = seen.count + (since / period.as_nanos().max(1)) as u64;
        let when = |vblank: u64| {
            let n = vblank.abs_diff(seen.count).min(u64::from(u16::MAX)) as u32;
            if vblank >= seen.count {
                seen.at + period * n
            } else {
                seen.at.checked_sub(period * n).unwrap_or(seen.at)
            }
        };
        let middle = |vblank: u64| when(vblank) + period / 2;
        if !self.engaged {
            let kept_up = last
                .is_some_and(|last| now.saturating_duration_since(last) <= interval + interval / 8);
            if !kept_up {
                self.arrivals.clear();
            }
            self.arrivals.push_back(now);
            if self.arrivals.len() > ENGAGE_AFTER as usize + 1 {
                self.arrivals.pop_front();
            }
            // On average to the interval: the title's clock is not falling
            // behind.
            let steady = self.arrivals.len() > ENGAGE_AFTER as usize
                && self.arrivals.front().is_some_and(|first| {
                    now.saturating_duration_since(*first) <= interval * ENGAGE_AFTER + interval / 32
                });
            if !steady {
                return Step::Now;
            }
            self.engaged = true;
            let target = if now < middle(current) {
                current
            } else {
                current + 1
            };
            return self.go(target, middle(target));
        }
        let target = self
            .shown
            .map_or(current, |shown| shown + u64::from(refreshes));
        let worked = released.map_or(Duration::ZERO, |r| now.saturating_duration_since(r));
        // Slower than the interval, or a count started over: presents as
        // they come from here on.
        if worked > interval + interval / 16 || target > current + u64::from(refreshes) + 1 {
            self.let_go();
            return Step::Now;
        }
        if now < middle(target) {
            return self.go(target, middle(target));
        }
        // Past the middle, not near the next vblank (a quarter refresh, at
        // least 2 ms, before it): shown as if it had waited. A heavy scene's
        // frames that come a little late one after another stay on time.
        if now + (period / 4).max(Duration::from_millis(2)) < when(target) + period {
            self.shown = Some(target);
            return Step::Now;
        }
        // Just too late: one refresh later, still paced.
        if now < middle(target) + period {
            self.slips += 1;
            return self.go(target + 1, middle(target + 1));
        }
        self.let_go();
        Step::Now
    }

    /// Paced: the present goes after vblank `target`, at `at`.
    fn go(&mut self, target: u64, at: Instant) -> Step {
        self.shown = Some(target);
        self.released = Some(at);
        Step::At(at)
    }

    /// Presents as they come, until frames keep to the interval again.
    pub(crate) fn let_go(&mut self) {
        self.engaged = false;
        self.arrivals.clear();
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_micros(33_333);

    fn hz(hertz: f64) -> Duration {
        Duration::from_secs_f64(1.0 / hertz)
    }

    fn ms(ms: f64) -> Duration {
        Duration::from_secs_f64(ms / 1e3)
    }

    /// The vblanks a thread has seen by `t` on a display of `period` whose
    /// vblank 0 was at `base`.
    fn grid(base: Instant, period: Duration, t: Instant) -> Seen {
        let n = (t.saturating_duration_since(base).as_nanos() / period.as_nanos()) as u64;
        Seen {
            count: n,
            at: base + period * n as u32,
            period,
        }
    }

    /// When vblank `n` is, and the middle of its refresh.
    fn vblank(base: Instant, period: Duration, n: u64) -> Instant {
        base + period * n as u32
    }

    fn middle(base: Instant, period: Duration, n: u64) -> Instant {
        vblank(base, period, n) + period / 2
    }

    /// A pacer that has seen frames keep to the interval, the last of them
    /// at `at`: returns the vblank it put that one after.
    fn engaged(pacer: &mut Pacer, base: Instant, period: Duration, at: Instant) -> u64 {
        let start = at - FRAME * ENGAGE_AFTER;
        for i in 0..ENGAGE_AFTER {
            let t = start + FRAME * i;
            assert_eq!(
                pacer.step(t, Some(FRAME), Some(grid(base, period, t))),
                Step::Now
            );
        }
        let seen = grid(base, period, at);
        let target = if at < middle(base, period, seen.count) {
            seen.count
        } else {
            seen.count + 1
        };
        assert_eq!(
            pacer.step(at, Some(FRAME), Some(seen)),
            Step::At(middle(base, period, target))
        );
        assert!(pacer.engaged());
        target
    }

    #[test]
    fn the_switch_is_on_unless_0() {
        assert!(switch(None));
        assert!(switch(Some("1")));
        assert!(!switch(Some("0")));
        assert!(!switch(Some(" 0 ")));
    }

    #[test]
    fn the_period_follows_the_rate_in_hertz() {
        assert_eq!(period_of(60), Some(hz(60.0)));
        assert_eq!(period_of(180), Some(hz(180.0)));
        assert_eq!(period_of(0), None);
        assert_eq!(period_of(1), None);
    }

    /// S3: the display's rate is a parameter, 60 or 180 Hz alike.
    #[test]
    fn a_frame_is_paced_over_a_whole_number_of_refreshes() {
        for (hertz, refreshes) in [
            (30.0, 1),
            (59.94, 2),
            (59.0, 2),
            (60.0, 2),
            (90.0, 3),
            (120.0, 4),
            (180.0, 6),
            (240.0, 8),
        ] {
            assert_eq!(
                refreshes_per_frame(FRAME, hz(hertz)),
                Some(refreshes),
                "{hertz} Hz"
            );
        }
        assert_eq!(refreshes_per_frame(ms(16.667), hz(60.0)), Some(1));
        for hertz in [75.0, 100.0, 144.0, 165.0] {
            assert_eq!(refreshes_per_frame(FRAME, hz(hertz)), None, "{hertz} Hz");
        }
        assert_eq!(refreshes_per_frame(Duration::ZERO, hz(60.0)), None);
    }

    /// A1: frames slower than the interval (the world) present at once, as
    /// before, however many come.
    #[test]
    fn frames_slower_than_the_interval_are_not_paced() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        for i in 0..100 {
            let t = base + ms(53.0) * i;
            assert_eq!(
                pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
                Step::Now
            );
        }
        assert!(!pacer.engaged());
    }

    /// A1: a scene just under the rate (35 or 33.5 ms frames: the title's
    /// clock falls behind) is not paced, though each frame comes within an
    /// eighth of the interval of the one before.
    #[test]
    fn a_scene_under_the_rate_is_not_paced() {
        let (base, p) = (Instant::now(), hz(60.0));
        for frame in [35.0, 33.5] {
            let mut pacer = Pacer::default();
            for i in 0..200 {
                let t = base + ms(frame) * i;
                assert_eq!(
                    pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
                    Step::Now,
                    "{frame} ms"
                );
            }
            assert!(!pacer.engaged());
        }
    }

    /// A1, the video after the title screen: a heavy scene that keeps up is
    /// a millisecond or so late on some of its ticks, and is paced all the
    /// same.
    #[test]
    fn frames_a_little_late_on_their_ticks_are_paced() {
        let (base, p) = (Instant::now(), hz(60.0));
        let late = [0.0, 1.5, 0.3, 1.2, 0.8, 0.1, 1.4];
        let mut pacer = Pacer::default();
        let engaged_at = (0..2 * ENGAGE_AFTER).find(|&i| {
            let t = base + FRAME * i + ms(late[i as usize % late.len()]);
            matches!(
                pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
                Step::At(_)
            )
        });
        assert_eq!(engaged_at, Some(ENGAGE_AFTER));
    }

    /// A1: frames that keep to the interval (menus, videos) are paced after
    /// ENGAGE_AFTER of them in a row, in the middle of a refresh.
    #[test]
    fn frames_that_keep_to_the_interval_are_paced_after_a_few() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        let at = base + Duration::from_secs(1) + ms(3.0);
        let target = engaged(&mut pacer, base, p, at);
        assert_eq!(pacer.refreshes(), 2);
        assert_eq!(target, grid(base, p, at).count);
        // Past the middle of its refresh: the middle of the next one.
        let mut later = Pacer::default();
        let at = base + Duration::from_secs(1) + ms(12.0);
        assert_eq!(
            engaged(&mut later, base, p, at),
            grid(base, p, at).count + 1
        );
    }

    /// A late frame (40 ms) starts the count again.
    #[test]
    fn a_late_frame_starts_the_count_again() {
        let (base, p) = (Instant::now(), hz(60.0));
        let step =
            |pacer: &mut Pacer, t: Instant| pacer.step(t, Some(FRAME), Some(grid(base, p, t)));
        let mut pacer = Pacer::default();
        let mut t = base;
        for _ in 0..ENGAGE_AFTER {
            t += FRAME;
            assert_eq!(step(&mut pacer, t), Step::Now);
        }
        t += ms(40.0);
        assert_eq!(step(&mut pacer, t), Step::Now);
        for i in 0..ENGAGE_AFTER - 1 {
            t += FRAME;
            assert_eq!(step(&mut pacer, t), Step::Now, "frame {i}");
        }
        t += FRAME;
        assert!(matches!(step(&mut pacer, t), Step::At(_)));
    }

    /// A3: an early frame goes in the middle of the refresh k after the
    /// last one's.
    #[test]
    fn an_early_frame_goes_k_refreshes_after_the_last() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        let shown = engaged(&mut pacer, base, p, base + Duration::from_secs(1) + ms(3.0));
        let t = middle(base, p, shown) + ms(6.0);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::At(middle(base, p, shown + 2))
        );
        let t = middle(base, p, shown + 2) + ms(20.0);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::At(middle(base, p, shown + 4))
        );
        assert!(pacer.engaged());
    }

    /// Frames past the middle of their refresh go at once while a quarter
    /// refresh is left before the next vblank; one that comes later than
    /// that (a heavy scene late twice in a row, or the title's clock drifting
    /// from a faster display) goes in the middle of the next refresh, and
    /// the frame after k refreshes after that.
    #[test]
    fn a_frame_just_too_late_goes_one_refresh_later() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        let shown = engaged(&mut pacer, base, p, base + Duration::from_secs(1) + ms(3.0));
        let t = middle(base, p, shown + 2) + ms(1.0);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::Now
        );
        let t = t + FRAME + ms(2.0);
        assert!(t > middle(base, p, shown + 4) && t < vblank(base, p, shown + 5) - p / 4);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::Now
        );
        let t = t + FRAME + ms(2.0);
        assert!(t > vblank(base, p, shown + 7) - p / 4 && t < middle(base, p, shown + 7));
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::At(middle(base, p, shown + 7))
        );
        assert_eq!(pacer.slips(), 1);
        let t = middle(base, p, shown + 7) + ms(5.0);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::At(middle(base, p, shown + 9))
        );
        assert!(pacer.engaged());
    }

    /// A frame that took longer than the interval since the last present
    /// goes at once, and pacing stops.
    #[test]
    fn a_frame_slower_than_the_interval_stops_the_pacing() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        let shown = engaged(&mut pacer, base, p, base + Duration::from_secs(1) + ms(3.0));
        let t = middle(base, p, shown) + ms(36.0);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::Now
        );
        assert!(!pacer.engaged());
        let t = t + FRAME;
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::Now
        );
    }

    /// S3: at 180 Hz a frame of 33.3 ms is shown for 6 refreshes.
    #[test]
    fn at_180_hz_a_frame_goes_six_refreshes_after_the_last() {
        let (base, p) = (Instant::now(), hz(180.0));
        let mut pacer = Pacer::default();
        let shown = engaged(&mut pacer, base, p, base + Duration::from_secs(1) + ms(1.0));
        assert_eq!(pacer.refreshes(), 6);
        let t = middle(base, p, shown) + ms(4.0);
        assert_eq!(
            pacer.step(t, Some(FRAME), Some(grid(base, p, t))),
            Step::At(middle(base, p, shown + 6))
        );
    }

    /// Vblanks not seen for a while (the thread stuck or failing), none at
    /// all, or no interval: presents go at once.
    #[test]
    fn without_fresh_vblanks_or_an_interval_presents_go_at_once() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        let shown = engaged(&mut pacer, base, p, base + Duration::from_secs(1) + ms(3.0));
        let t = middle(base, p, shown) + ms(6.0);
        let stale = grid(base, p, t - p * 9);
        assert_eq!(pacer.step(t, Some(FRAME), Some(stale)), Step::Now);
        assert!(!pacer.engaged());
        for i in 0..3 * ENGAGE_AFTER {
            let t = t + FRAME * i;
            assert_eq!(pacer.step(t, Some(FRAME), None), Step::Now);
            assert_eq!(pacer.step(t, None, Some(grid(base, p, t))), Step::Now);
            assert_eq!(
                pacer.step(t, Some(Duration::ZERO), Some(grid(base, p, t))),
                Step::Now
            );
        }
    }

    /// A count that started over (the thread lost the display a moment)
    /// never makes a present wait for a vblank far ahead.
    #[test]
    fn a_count_started_over_does_not_hold_a_present() {
        let (base, p) = (Instant::now(), hz(60.0));
        let mut pacer = Pacer::default();
        let shown = engaged(&mut pacer, base, p, base + Duration::from_secs(5) + ms(3.0));
        assert!(shown > 100);
        let t = middle(base, p, shown) + ms(6.0);
        let restarted = Seen {
            count: 2,
            at: t - ms(1.0),
            period: p,
        };
        assert_eq!(pacer.step(t, Some(FRAME), Some(restarted)), Step::Now);
        assert!(!pacer.engaged());
    }

    /// The thread's count: a late wake counts the vblanks missed; the whole
    /// hertz of the mode (59) move toward the measured period (59.94); a late
    /// wake is not measured; a wake with no vblank since is ignored.
    #[test]
    fn the_thread_counts_vblanks_and_refines_the_period() {
        let start = Instant::now();
        let real = hz(59.94);
        let mut seen = Seen {
            count: 0,
            at: start,
            period: hz(59.0),
        };
        for i in 1..=200u32 {
            seen = seen.next(start + real * i);
        }
        assert_eq!(seen.count, 200);
        let refined = seen.period.as_secs_f64();
        assert!((refined - real.as_secs_f64()).abs() < 1e-6, "{refined}");
        let at = seen.at;
        let missed = seen.next(at + real * 3 + ms(0.3));
        assert_eq!(missed.count, 203);
        let late = seen.next(at + real + ms(4.0));
        assert_eq!((late.count, late.period), (201, seen.period));
        assert_eq!(seen.next(at + ms(2.0)), seen);
    }

    /// The title's loop and a display, simulated around the pacer on
    /// synthetic instants (after the verifier's probes for a9ae593).
    mod simulated {
        use super::*;

        pub(super) struct Rng(u64);

        impl Rng {
            pub(super) fn unit(&mut self) -> f64 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                (self.0 >> 11) as f64 / (1u64 << 53) as f64
            }
        }

        pub(super) struct Sim {
            pacing: bool,
            hertz: f64,
            /// When vblank 0 is, in seconds.
            phase: f64,
            secs: f64,
            /// Sleep overshoot, uniform 0..jitter seconds.
            jitter: f64,
            /// The thread's wake after a vblank, uniform 0..wake seconds.
            wake: f64,
            /// The period the thread measured, off by this share.
            period_error: f64,
            /// A present this long before a vblank is shown at it.
            latch: f64,
            seed: u64,
            /// The thread as it runs: from 0.5 s it sees every vblank through
            /// [`Seen::next`], from a period of the mode's whole hertz (in
            /// place of one off by `period_error`).
            mode_hertz: Option<u32>,
        }

        pub(super) fn sim(pacing: bool, hertz: f64, phase: f64, secs: f64) -> Sim {
            Sim {
                pacing,
                hertz,
                phase,
                secs,
                jitter: 0.0003,
                wake: 0.0002,
                period_error: 1e-4,
                latch: 0.001,
                seed: 0x9e37_79b9_7f4a_7c15 ^ (phase * 1e6) as u64 ^ hertz.to_bits(),
                mode_hertz: None,
            }
        }

        /// A display of `hertz` whose mode reads `mode_hertz` (after the
        /// verifier's recheck of a98c97e).
        pub(super) fn with_mode(mode_hertz: u32, hertz: f64, phase: f64, secs: f64) -> Sim {
            Sim {
                mode_hertz: Some(mode_hertz),
                ..sim(true, hertz, phase, secs)
            }
        }

        #[derive(Default, Debug)]
        pub(super) struct Out {
            pub(super) frames: usize,
            pub(super) engages: usize,
            pub(super) let_gos: usize,
            /// Refreshes each frame was shown for, by count.
            pub(super) shown: [usize; 12],
            /// Paced presents within min(1.5 ms, a quarter refresh) of a vblank.
            pub(super) near_vblank: usize,
            /// Frames that came more than the interval after the one before
            /// and still waited at the present.
            pub(super) slow_waited: usize,
            pub(super) gaps_over_40: usize,
        }

        impl Out {
            pub(super) fn not_shown_for(&self, refreshes: usize) -> usize {
                let all: usize = self.shown.iter().sum();
                all - self.shown[refreshes]
            }
        }

        pub(super) fn run(s: &Sim, mut work: impl FnMut(&mut Rng) -> f64) -> Out {
            let mut rng = Rng(s.seed | 1);
            let base = Instant::now();
            let at = |t: f64| base + Duration::from_secs_f64(t);
            let back = |i: Instant| i.saturating_duration_since(base).as_secs_f64();
            let real = 1.0 / s.hertz;
            let before = |t: f64| ((t - s.phase) / real).floor();
            let next_vblank = |t: f64| s.phase + (before(t) + 1.0) * real;
            let near = 0.0015f64.min(real / 4.0);
            let i = FRAME.as_secs_f64();
            let period = Duration::from_secs_f64(real * (1.0 + s.period_error));
            let mut pacer = Pacer::default();
            let mut out = Out::default();
            // With `mode_hertz`: the next vblank the thread has not seen, its
            // wake, and what it has seen.
            let mut unseen = ((0.5 - s.phase) / real).ceil();
            let mut thread: Option<Seen> = None;
            let mut ret = 1.0;
            let mut last_tick = (ret / i) as i64;
            let (mut prev_arrival, mut prev_present, mut prev_shown) =
                (None::<f64>, None::<f64>, None::<f64>);
            while ret < s.secs {
                let ready = ret + work(&mut rng);
                let passed = (ready / i).floor() as i64;
                // Late for its tick: at once; else at the tick.
                let arrival = if passed > last_tick {
                    last_tick = passed;
                    ready
                } else {
                    last_tick += 1;
                    last_tick as f64 * i + s.jitter * rng.unit()
                };
                // The last vblank the thread woke for by then.
                let lateness = s.wake * rng.unit();
                let mut n = before(arrival);
                if s.phase + n * real + lateness > arrival {
                    n -= 1.0;
                }
                let mut seen = Seen {
                    count: n as u64,
                    at: at(s.phase + n * real + lateness),
                    period,
                };
                if let Some(mode) = s.mode_hertz {
                    loop {
                        let woke = s.phase + unseen * real + s.wake * rng.unit();
                        if woke > arrival {
                            break;
                        }
                        thread = Some(match thread {
                            Some(seen) => seen.next(at(woke)),
                            None => Seen {
                                count: 0,
                                at: at(woke),
                                period: period_of(mode).unwrap(),
                            },
                        });
                        unseen += 1.0;
                    }
                    seen = thread.unwrap();
                }
                let was = pacer.engaged();
                let present = if s.pacing {
                    match pacer.step(at(arrival), Some(FRAME), Some(seen)) {
                        Step::Now => arrival,
                        Step::At(x) => back(x).max(arrival) + s.jitter * rng.unit(),
                    }
                } else {
                    arrival
                };
                match (was, pacer.engaged()) {
                    (false, true) => out.engages += 1,
                    (true, false) => out.let_gos += 1,
                    _ => {}
                }
                let to_next = next_vblank(present) - present;
                if pacer.engaged() && to_next.min(real - to_next) < near {
                    out.near_vblank += 1;
                }
                if prev_arrival.is_some_and(|pa| arrival - pa > i + 0.0005)
                    && present - arrival > 0.0005
                {
                    out.slow_waited += 1;
                }
                if prev_present.is_some_and(|pp| present - pp > 0.040) {
                    out.gaps_over_40 += 1;
                }
                // Paced: how long a paced frame stayed after the paced one
                // before it.
                let shown = next_vblank(present + s.latch);
                if let Some(ps) = prev_shown
                    && (!s.pacing || was && pacer.engaged())
                {
                    out.shown[(((shown - ps) / real).round() as usize).min(11)] += 1;
                }
                prev_arrival = Some(arrival);
                prev_present = Some(present);
                prev_shown = Some(shown);
                ret = present + 0.0002;
                out.frames += 1;
            }
            out
        }
    }

    use simulated::{run, sim, with_mode};

    const PHASES: [f64; 8] = [0.0, 0.002, 0.004, 0.006, 0.008, 0.010, 0.012, 0.0145];

    /// Blocker 1 of a9ae593 (S2/A1): a scene that cannot hold 30 (34 to 37
    /// ms of work a frame) presents exactly as before.
    #[test]
    fn a_scene_just_below_the_rate_never_waits() {
        for work in [0.034, 0.035, 0.037] {
            for &phase in &PHASES[..4] {
                let paced = run(&sim(true, 60.0, phase, 60.0), |_| work);
                let before = run(&sim(false, 60.0, phase, 60.0), |_| work);
                assert_eq!(
                    (paced.engages, paced.slow_waited, paced.gaps_over_40),
                    (0, 0, before.gaps_over_40),
                    "work {work} phase {phase}: {paced:?}"
                );
            }
        }
    }

    /// A1: a scene at 33.5 ms a frame (29.85 a second: the title's clock
    /// falls behind) presents exactly as before.
    #[test]
    fn a_scene_a_little_slower_than_the_interval_never_waits() {
        for &phase in &PHASES[..4] {
            let paced = run(&sim(true, 60.0, phase, 60.0), |_| 0.0335);
            assert_eq!(
                (paced.engages, paced.slow_waited),
                (0, 0),
                "phase {phase}: {paced:?}"
            );
        }
    }

    /// S1, the video after the title screen: a heavy scene that keeps up
    /// (31.3 to 34.3 ms of work a frame, late on some ticks) is paced and
    /// stays off the vblank. Only a frame late twice in a row by more than
    /// its refresh allows is shown for 3 refreshes: at most 10 a minute, and
    /// five times fewer than without pacing.
    #[test]
    fn a_heavy_scene_that_keeps_up_is_paced() {
        let work = |r: &mut simulated::Rng| 0.0313 + 0.003 * r.unit();
        let (mut paced, mut before) = (0, 0);
        for hertz in [60.0, 59.94] {
            for &phase in &PHASES {
                let phase = phase * 60.0 / hertz;
                let o = run(&sim(true, hertz, phase, 60.0), work);
                assert!(
                    o.engages >= 1 && o.near_vblank == 0 && o.not_shown_for(2) <= 10,
                    "{hertz} Hz phase {phase}: {o:?}"
                );
                paced += o.not_shown_for(2);
                before += run(&sim(false, hertz, phase, 60.0), work).not_shown_for(2);
            }
        }
        assert!(paced * 5 < before, "paced {paced}, unpaced {before}");
    }

    /// S2/A1: the world (45 to 60 ms, 53 ms, and a mix of 20 and 45 ms)
    /// never waits at a slow frame.
    #[test]
    fn the_world_never_waits_at_a_slow_frame() {
        let cases: [fn(&mut simulated::Rng) -> f64; 3] = [
            |r| 0.045 + 0.015 * r.unit(),
            |_| 0.053,
            |r| if r.unit() < 0.5 { 0.020 } else { 0.045 },
        ];
        for (n, work) in cases.into_iter().enumerate() {
            let paced = run(&sim(true, 60.0, 0.004, 60.0), work);
            assert_eq!(paced.slow_waited, 0, "case {n}: {paced:?}");
        }
    }

    /// Blocker 2 of a9ae593 (A3/S1): menus (5 to 7 ms a frame) stay paced and
    /// their presents stay off the vblank, at any phase and rate: each frame
    /// is shown for k refreshes but for the slips the drift between the
    /// title's clock and a faster display makes (one refresh in 20 s at
    /// 60.05 Hz).
    #[test]
    fn menus_stay_off_the_vblank_at_any_phase_and_rate() {
        let secs = 120.0;
        for hertz in [60.0, 60.05, 59.95, 59.94, 120.0, 180.0, 240.0] {
            let refreshes = (hertz / 30.0f64).round();
            let drift = (hertz - refreshes / FRAME.as_secs_f64()).max(0.0) * secs;
            for &phase in &PHASES {
                let phase = phase * 60.0 / hertz;
                let o = run(&sim(true, hertz, phase, secs), |r| 0.005 + 0.002 * r.unit());
                assert!(
                    o.engages == 1
                        && o.let_gos == 0
                        && o.near_vblank == 0
                        && o.not_shown_for(refreshes as usize) as f64 <= 3.0 + 1.2 * drift,
                    "{hertz} Hz phase {phase}: {o:?}"
                );
            }
        }
    }

    /// Blocker 2 again, with the thread as it runs: its period starts from
    /// the mode's whole hertz (60 for 60.05 or 59.95, 59 for 59.94) and only
    /// the vblanks it sees refine it.
    #[test]
    fn menus_stay_off_the_vblank_from_the_mode_s_whole_hertz() {
        let secs = 120.0;
        for (mode, hertz) in [
            (60, 60.05),
            (60, 59.95),
            (60, 60.0),
            (59, 59.94),
            (180, 180.0),
            (120, 120.0),
        ] {
            let refreshes = (hertz / 30.0f64).round();
            let drift = (hertz - refreshes / FRAME.as_secs_f64()).max(0.0) * secs;
            for &phase in &PHASES {
                let phase = phase * 60.0 / hertz;
                let o = run(&with_mode(mode, hertz, phase, secs), |r| {
                    0.005 + 0.002 * r.unit()
                });
                assert!(
                    o.engages == 1
                        && o.let_gos == 0
                        && o.near_vblank == 0
                        && o.not_shown_for(refreshes as usize) as f64 <= 3.0 + 1.2 * drift,
                    "mode {mode}, {hertz} Hz, phase {phase}: {o:?}"
                );
            }
        }
    }

    /// Unpaced, the same menus judder at 60.05 Hz in some phases (what S1
    /// describes), so the tests above show a change.
    #[test]
    fn unpaced_menus_judder() {
        let judder: usize = PHASES
            .iter()
            .map(|&phase| {
                run(&sim(false, 60.05, phase, 120.0), |r| {
                    0.005 + 0.002 * r.unit()
                })
                .not_shown_for(2)
            })
            .sum();
        assert!(judder > 50, "{judder}");
    }
}

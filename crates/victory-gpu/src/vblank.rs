//! Presents on the display's refresh (`VICTORY_VBLANK_PACING`, on unless
//! `=0`). The frame clock ([`crate::frame`]) ticks from an instant of its own,
//! not from the display's vblank, and a windowed `Present(0)` is shown at the
//! first refresh after it. At 30 frames a second on a 60 Hz display, frames
//! that come near a vblank are then shown for 1 refresh and the next for 3
//! (16.7 ms, then 50 ms) while the counter still reads 30: the startup video
//! and the menus judder.
//!
//! When the frame interval is a whole number k of the display's refreshes
//! (within 2 %: at 30 a second, 2 at 60 Hz, 3 at 90, 4 at 120, 6 at 180, 8 at
//! 240; not at 75, 144 or 165 Hz), a present waits for its vblank, k after the
//! last one, and goes half a refresh after it, far from the moment the
//! display takes a frame: each frame is shown for k refreshes.
//!
//! Only frames that keep to the interval are paced (the menus and the videos):
//! pacing starts after [`ENGAGE_AFTER`] frames in a row that each come within
//! an eighth of the interval of the one before, and stops at the first frame
//! that misses its refresh. A scene slower than the interval (the world at
//! about 19 frames a second) presents as before, at once.
//!
//! The display's period comes from its mode (whole hertz, read again every
//! second by the presenter, so a change of rate or of display is followed) and
//! is refined by the vblanks waited for.

use std::time::{Duration, Instant};

/// Frames in a row that keep to the interval before presents are paced.
pub(crate) const ENGAGE_AFTER: u32 = 10;

/// How far from a whole number of refreshes a frame interval may be, as a
/// share of the interval.
const WHOLE_WITHIN: f64 = 0.02;

/// Whether presents may be paced (`VICTORY_VBLANK_PACING`, on unless `=0`).
pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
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

/// What a present does first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Presents at once.
    Now,
    /// Sleeps until `wake` (if any), waits for the next vblank, tells
    /// [`Pacer::vblank`] and presents when it answers.
    Vblank { wake: Option<Instant> },
    /// Presents at this moment (sleeping until it, if it is ahead).
    At(Instant),
}

/// The presenter's pacing.
#[derive(Debug, Default)]
pub(crate) struct Pacer {
    /// The display's refresh period: from its mode, refined by the vblanks
    /// waited for.
    period: Option<Duration>,
    /// Refreshes a paced frame is shown for (k).
    refreshes: u32,
    /// Whether presents are paced now.
    engaged: bool,
    /// While not paced: frames in a row that came within an eighth of the
    /// interval of the one before.
    keeping_up: u32,
    /// When the last present came (before any wait).
    last_arrival: Option<Instant>,
    /// While paced: the vblank the next present is due after.
    due: Option<Instant>,
    /// The last vblank waited for (to refine the period).
    seen: Option<Instant>,
}

impl Pacer {
    /// The display is (now) one of refresh `period` (`None`: unknown):
    /// what was paced on the one before stops.
    pub(crate) fn display(&mut self, period: Option<Duration>) {
        *self = Pacer {
            period,
            ..Pacer::default()
        };
    }

    pub(crate) fn period(&self) -> Option<Duration> {
        self.period
    }

    pub(crate) fn refreshes(&self) -> u32 {
        self.refreshes
    }

    pub(crate) fn engaged(&self) -> bool {
        self.engaged
    }

    /// A present comes at `now`, with frames of `interval` (`None`: the
    /// title has not set one): what it does first.
    pub(crate) fn step(&mut self, now: Instant, interval: Option<Duration>) -> Step {
        let last = self.last_arrival.replace(now);
        let paced = interval.zip(self.period).and_then(|(interval, period)| {
            Some((interval, period, refreshes_per_frame(interval, period)?))
        });
        let Some((interval, period, refreshes)) = paced else {
            self.let_go();
            return Step::Now;
        };
        self.refreshes = refreshes;
        if !self.engaged {
            let kept_up = last
                .is_some_and(|last| now.saturating_duration_since(last) <= interval + interval / 8);
            self.keeping_up = if kept_up { self.keeping_up + 1 } else { 0 };
            if self.keeping_up < ENGAGE_AFTER {
                return Step::Now;
            }
            self.engaged = true;
            self.due = None;
            return Step::Vblank { wake: None };
        }
        let Some(due) = self.due else {
            return Step::Vblank { wake: None };
        };
        // Early: the vblank it is due after is still ahead, by more than
        // the error of its estimate.
        let quarter = period / 4;
        if now + quarter < due {
            return Step::Vblank {
                wake: Some(due - quarter),
            };
        }
        // Around the vblank, or past it but before the next one is near:
        // shown on the same refresh as if it had waited.
        if now < due + period * 7 / 8 {
            self.due = Some(due + period * refreshes);
            let half = due + period / 2;
            return if now < half {
                Step::At(half)
            } else {
                Step::Now
            };
        }
        // It missed its refresh: presents as they come from here on.
        self.let_go();
        Step::Now
    }

    /// The vblank waited for came at `at`: when to present.
    pub(crate) fn vblank(&mut self, at: Instant) -> Instant {
        let Some(mut period) = self.period else {
            return at;
        };
        if let Some(seen) = self.seen.replace(at) {
            // The gap since the last vblank waited for is a whole number of
            // refreshes: each one moves the period a quarter of the way to
            // what it measured (the mode's whole hertz are 1 % off at 59.94).
            let gap = at.saturating_duration_since(seen).as_secs_f64();
            let p = period.as_secs_f64();
            let n = (gap / p).round();
            if (1.0..=16.0).contains(&n) && (gap / n - p).abs() <= p / 10.0 {
                period = Duration::from_secs_f64(p + (gap / n - p) / 4.0);
                self.period = Some(period);
            }
        }
        self.due = Some(at + period * self.refreshes.max(1));
        at + period / 2
    }

    /// Presents as they come, until frames keep to the interval again.
    pub(crate) fn let_go(&mut self) {
        self.engaged = false;
        self.keeping_up = 0;
        self.due = None;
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

    /// A pacer on a display of `period` that has seen frames keep to the
    /// interval and has just waited for its first vblank, at `at`.
    fn engaged(period: Duration, at: Instant) -> Pacer {
        let mut pacer = Pacer::default();
        pacer.display(Some(period));
        let start = at - FRAME * (ENGAGE_AFTER + 1);
        let mut step = Step::Now;
        for i in 0..=ENGAGE_AFTER {
            step = pacer.step(start + FRAME * i, Some(FRAME));
        }
        assert_eq!(step, Step::Vblank { wake: None });
        assert_eq!(pacer.vblank(at), at + period / 2);
        pacer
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
        let mut pacer = Pacer::default();
        pacer.display(Some(hz(60.0)));
        let start = Instant::now();
        for i in 0..100 {
            assert_eq!(pacer.step(start + ms(53.0) * i, Some(FRAME)), Step::Now);
        }
        assert!(!pacer.engaged());
    }

    /// A1: frames that keep to the interval (menus, videos) are paced after
    /// ENGAGE_AFTER of them in a row.
    #[test]
    fn frames_that_keep_to_the_interval_are_paced_after_a_few() {
        let mut pacer = Pacer::default();
        pacer.display(Some(hz(60.0)));
        let start = Instant::now();
        for i in 0..ENGAGE_AFTER {
            assert_eq!(
                pacer.step(start + FRAME * i, Some(FRAME)),
                Step::Now,
                "frame {i}"
            );
        }
        assert_eq!(
            pacer.step(start + FRAME * ENGAGE_AFTER, Some(FRAME)),
            Step::Vblank { wake: None }
        );
        assert!(pacer.engaged());
        assert_eq!(pacer.refreshes(), 2);
    }

    /// A late frame breaks the run: ENGAGE_AFTER more are needed.
    #[test]
    fn a_late_frame_starts_the_count_again() {
        let mut pacer = Pacer::default();
        pacer.display(Some(hz(60.0)));
        let mut at = Instant::now();
        for _ in 0..ENGAGE_AFTER - 1 {
            at += FRAME;
            assert_eq!(pacer.step(at, Some(FRAME)), Step::Now);
        }
        at += ms(60.0);
        assert_eq!(pacer.step(at, Some(FRAME)), Step::Now);
        for _ in 0..ENGAGE_AFTER - 1 {
            at += FRAME;
            assert_eq!(pacer.step(at, Some(FRAME)), Step::Now);
        }
        at += FRAME;
        assert_eq!(pacer.step(at, Some(FRAME)), Step::Vblank { wake: None });
    }

    /// A3: an early frame waits for its vblank, k after the last, and goes
    /// half a refresh after it.
    #[test]
    fn an_early_frame_waits_for_its_vblank() {
        let p = hz(60.0);
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(p, first);
        let due = first + p * 2;
        assert_eq!(
            pacer.step(first + ms(5.0), Some(FRAME)),
            Step::Vblank {
                wake: Some(due - p / 4)
            }
        );
        let came = due + ms(0.2);
        assert_eq!(pacer.vblank(came), came + pacer.period().unwrap() / 2);
        assert!(pacer.engaged());
    }

    /// A frame that comes around its vblank goes half a refresh after it,
    /// and one past the middle of that refresh goes at once: shown for k.
    #[test]
    fn a_frame_around_its_vblank_goes_in_the_middle_of_the_refresh() {
        let p = hz(60.0);
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(p, first);
        let due = first + p * 2;
        assert_eq!(
            pacer.step(due - ms(1.0), Some(FRAME)),
            Step::At(due + p / 2)
        );
        let next = due + p * 2;
        assert_eq!(pacer.step(next + p * 5 / 8, Some(FRAME)), Step::Now);
        assert!(pacer.engaged());
        let after = next + p * 2;
        assert_eq!(
            pacer.step(after - ms(10.0), Some(FRAME)),
            Step::Vblank {
                wake: Some(after - p / 4)
            }
        );
    }

    /// A frame that misses its refresh goes at once and pacing stops.
    #[test]
    fn a_frame_that_misses_its_refresh_stops_the_pacing() {
        let p = hz(60.0);
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(p, first);
        let due = first + p * 2;
        assert_eq!(pacer.step(due + p * 15 / 16, Some(FRAME)), Step::Now);
        assert!(!pacer.engaged());
        assert_eq!(pacer.step(due + p * 3, Some(FRAME)), Step::Now);
    }

    /// S3: at 180 Hz a frame of 33.3 ms is shown for 6 refreshes.
    #[test]
    fn at_180_hz_a_frame_waits_six_refreshes() {
        let p = hz(180.0);
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(p, first);
        assert_eq!(pacer.refreshes(), 6);
        let due = first + p * 6;
        assert_eq!(
            pacer.step(first + ms(3.0), Some(FRAME)),
            Step::Vblank {
                wake: Some(due - p / 4)
            }
        );
    }

    /// A rate or display that changes stops the pacing and brings its period.
    #[test]
    fn a_new_display_stops_the_pacing() {
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(hz(60.0), first);
        pacer.display(Some(hz(144.0)));
        assert!(!pacer.engaged());
        assert_eq!(pacer.period(), Some(hz(144.0)));
        let mut at = first;
        for _ in 0..3 * ENGAGE_AFTER {
            at += FRAME;
            assert_eq!(pacer.step(at, Some(FRAME)), Step::Now);
        }
        pacer.display(None);
        assert_eq!(pacer.step(at + FRAME, Some(FRAME)), Step::Now);
    }

    /// With no frame interval (the title has set none, or no wait at all)
    /// nothing is paced.
    #[test]
    fn no_interval_no_pacing() {
        let mut pacer = Pacer::default();
        pacer.display(Some(hz(60.0)));
        let start = Instant::now();
        for i in 0..3 * ENGAGE_AFTER {
            assert_eq!(pacer.step(start + FRAME * i, None), Step::Now);
            assert_eq!(
                pacer.step(start + FRAME * i, Some(Duration::ZERO)),
                Step::Now
            );
        }
    }

    /// The period from whole hertz (59) is refined by the vblanks waited for
    /// (59.94 Hz).
    #[test]
    fn the_vblanks_refine_the_period() {
        let p = hz(59.0);
        let real = hz(59.94);
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(p, first);
        let mut vblank = first;
        for _ in 0..40 {
            let wake = match pacer.step(vblank + ms(5.0), Some(FRAME)) {
                Step::Vblank { wake: Some(wake) } => wake,
                other => panic!("{other:?}"),
            };
            vblank += real * 2;
            assert!(wake < vblank);
            pacer.vblank(vblank);
        }
        let refined = pacer.period().unwrap().as_secs_f64();
        assert!((refined - real.as_secs_f64()).abs() < 1e-5, "{refined}");
    }

    /// A failed wait for the vblank lets go.
    #[test]
    fn letting_go_presents_as_they_come() {
        let first = Instant::now() + Duration::from_secs(1);
        let mut pacer = engaged(hz(60.0), first);
        pacer.let_go();
        assert!(!pacer.engaged());
        assert_eq!(pacer.step(first + FRAME, Some(FRAME)), Step::Now);
    }
}

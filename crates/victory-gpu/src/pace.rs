//! One RAM pressure band for the whole process, where little RAM limits the
//! budgets (`residency::limited_host_ram`), kept fresh by a thread of ours.
//!
//! In runs 10 to 13 on a 16 GB PC the loading burst decided the device loss:
//! private bytes rose some 0.76 GB/s (run 12: 12.8 to 25.7 GB in some 17 s)
//! and free RAM stayed under 600 MB for 10 to 18 s. The two readers of
//! [`crate::host::ram_band`] sampled it on their own: the heap pass once a
//! pass, up to some 2 s apart while a place loads, and the window sweep at
//! most once a second, before a submission only. At that rate each second
//! of lag costs some 0.75 GB.
//!
//! So one thread of ours samples [`crate::host::ram_sample`] every 50 ms and
//! keeps the band in one atomic ([`band`]). The band keeps the level rules
//! and exit marks of `ram_band`, and adds
//! - a trend: free RAM projected 1 s ahead from its fall over the last
//!   200 ms; under 2 GiB, High. At 0.76 GB/s the 2 GiB level alone warns
//!   some 2.5 s before free RAM runs out. Once in High or Floor, the trend
//!   holds High until the projection reaches 2.5 GiB, so a projection that
//!   hovers around 2 GiB does not flap between High and Watch;
//! - a fourth band above High, Floor: free RAM or commit headroom under
//!   1 GiB. The trend never enters it, so one large allocation does not
//!   (the user's choice). Back to High only after 500 ms with free RAM of
//!   1.5 GiB or more and headroom of 2 GiB or more.
//!
//! Moves up are immediate; any move down waits 200 ms in the band. Each
//! change logs one `memory, pace:` line with the numbers.
//!
//! The band is one atomic that the thread alone writes. Its readers, the
//! title's view threads (the heap pass), its submitting thread (the window
//! sweep) and the brakes of T17, load it with no lock, so the thread never
//! holds one of them back, nor they it. Until the thread's first good
//! sample there is no band: the heap pass and the window sweep sample on
//! their own, as before, and [`brake`] gives `None`.
//!
//! `VICTORY_PACE=0`, or a PC with more RAM: no thread, the heap pass and the
//! window sweep sample on their own as before, and every brake that asks
//! [`brake`] is off.

use std::ffi::{OsStr, OsString};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::host::RamBand;

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

/// How often the thread samples, in milliseconds.
const PERIOD_MS: u64 = 50;
/// The samples before the current one that the trend looks back over: 4 of
/// 50 ms, 200 ms.
const TREND_SAMPLES: usize = 4;
/// How far ahead the trend projects free RAM, in milliseconds.
const AHEAD_MS: u64 = 1000;
/// High below this much projected free RAM.
const TREND_HIGH: u64 = 2 * GIB;
/// In High or Floor, the trend holds High below this much projected free RAM
/// (A18). In runs 14 and 15 the band changed between High and Watch every
/// 200 to 250 ms while the projection hovered around 2 GiB (1.7 to 2.4 GiB).
const TREND_EXIT: u64 = 2 * GIB + 512 * MIB;
/// Floor below this much free RAM or this much commit headroom; the
/// projection never enters Floor.
const FLOOR_FREE: u64 = GIB;
const FLOOR_HEADROOM: u64 = GIB;
/// Out of Floor after free RAM and headroom stayed at or above these for
/// `FLOOR_EXIT_MS`.
const FLOOR_EXIT_FREE: u64 = 1536 * MIB;
const FLOOR_EXIT_HEADROOM: u64 = 2 * GIB;
const FLOOR_EXIT_MS: u64 = 500;
/// The least time in a band before a move down, in milliseconds.
const DWELL_MS: u64 = 200;

/// RAM pressure, lowest first: `band >= Band::High` reads "High or Floor".
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub enum Band {
    Calm,
    Watch,
    High,
    /// Above High: free RAM or commit headroom nearly gone.
    Floor,
}

impl Band {
    /// The band for a reader that knows three ([`RamBand`]: the heap pass,
    /// the window sweep): Floor counts as High.
    pub(crate) fn ram_band(self) -> RamBand {
        match self {
            Band::Calm => RamBand::Calm,
            Band::Watch => RamBand::Watch,
            Band::High | Band::Floor => RamBand::High,
        }
    }

    fn of(band: RamBand) -> Self {
        match band {
            RamBand::Calm => Band::Calm,
            RamBand::Watch => Band::Watch,
            RamBand::High => Band::High,
        }
    }

    /// Its name in the log, as the heap pass's line names its band.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Band::Calm => "calm",
            Band::Watch => "watch",
            Band::High => "high",
            Band::Floor => "floor",
        }
    }

    fn bits(self) -> u8 {
        self as u8
    }

    fn from_bits(bits: u8) -> Option<Self> {
        [Band::Calm, Band::Watch, Band::High, Band::Floor]
            .into_iter()
            .find(|band| band.bits() == bits)
    }
}

/// One sample, in bytes, as [`crate::host::ram_sample`] gives it.
#[derive(Clone, Copy, Debug)]
struct Sample {
    working: u64,
    private: u64,
    free: u64,
    headroom: u64,
    total: u64,
    limit: u64,
}

impl Sample {
    fn of(
        (working, private, free, headroom, total, limit): (u64, u64, u64, u64, u64, u64),
    ) -> Self {
        Self {
            working,
            private,
            free,
            headroom,
            total,
            limit,
        }
    }
}

/// What [`pace_band`] keeps from one sample to the next.
#[derive(Clone, Copy, Debug)]
struct Pace {
    band: Band,
    /// When `band` was entered, in milliseconds.
    since: u64,
    /// The level alone, [`crate::host::ram_band`] chained on its own output
    /// as today's two readers chain it, so its exit marks are those of the
    /// level it is on, whatever the trend or the dwell made the band.
    level: RamBand,
    /// The free RAM of the samples before the current one (when, bytes),
    /// oldest first; `None` until there were that many.
    history: [Option<(u64, u64)>; TREND_SAMPLES],
    /// In Floor: since when every sample was at or above its exit marks.
    clear_since: Option<u64>,
    /// The free RAM the last sample projected 1 s ahead, for the log.
    projected: u64,
}

impl Pace {
    /// Calm, as the bands of the heap pass and the window sweep begin.
    fn new() -> Self {
        Self {
            band: Band::Calm,
            since: 0,
            level: RamBand::Calm,
            history: [None; TREND_SAMPLES],
            clear_since: None,
            projected: 0,
        }
    }
}

/// Free RAM projected `AHEAD_MS` ahead from its fall since the oldest sample
/// kept (`history`), to the current one (`free` at `now`).
///
/// Readings A14 leaves open:
/// - free RAM that rises or holds projects to where it is, never higher: a
///   rise is not counted on to last, so it never moves the band down sooner
///   than the level does;
/// - before 4 samples are kept (the first 150 ms of the thread), the trend
///   reads over those there are: a warning as soon as the thread can give
///   one; with one sample, there is no trend.
fn projection(history: &[Option<(u64, u64)>; TREND_SAMPLES], now: u64, free: u64) -> u64 {
    let Some(&(then, was)) = history.iter().flatten().next() else {
        return free;
    };
    let fell = was.saturating_sub(free);
    let took = now.saturating_sub(then);
    if fell == 0 || took == 0 {
        return free;
    }
    free.saturating_sub(fell.saturating_mul(AHEAD_MS) / took)
}

/// The band after a sample taken at `now`, in milliseconds: the highest of
/// - the level, [`crate::host::ram_band`] chained on its own last output
///   (`Pace::level`), with its exit marks, as today's two readers;
/// - High while the free RAM projected 1 s ahead is under 2 GiB, or under
///   2.5 GiB once the band is High or Floor;
/// - Floor while free RAM or commit headroom is under 1 GiB.
///
/// Moves up are immediate. A move down waits until the band has lasted
/// 200 ms. Out of Floor it waits until every sample for 500 ms had free RAM
/// of 1.5 GiB or more and headroom of 2 GiB or more (so Floor's entry no
/// longer holds), and then goes to High only; lower bands take their own
/// 200 ms from there.
fn pace_band(pace: &mut Pace, now: u64, s: Sample) -> Band {
    let projected = projection(&pace.history, now, s.free);
    pace.history.rotate_left(1);
    pace.history[TREND_SAMPLES - 1] = Some((now, s.free));
    pace.projected = projected;
    pace.level = crate::host::ram_band(
        pace.level, s.working, s.private, s.free, s.headroom, s.total, s.limit,
    );
    let trend_mark = if pace.band >= Band::High {
        TREND_EXIT
    } else {
        TREND_HIGH
    };
    let wanted = if s.free < FLOOR_FREE || s.headroom < FLOOR_HEADROOM {
        Band::Floor
    } else if projected < trend_mark {
        Band::High
    } else {
        Band::of(pace.level)
    };
    let clear = s.free >= FLOOR_EXIT_FREE && s.headroom >= FLOOR_EXIT_HEADROOM;
    pace.clear_since = if pace.band == Band::Floor && clear {
        pace.clear_since.or(Some(now))
    } else {
        None
    };
    let next = if wanted >= pace.band {
        wanted
    } else if pace.band == Band::Floor {
        match pace.clear_since {
            Some(since) if now.saturating_sub(since) >= FLOOR_EXIT_MS => Band::High,
            _ => Band::Floor,
        }
    } else if now.saturating_sub(pace.since) >= DWELL_MS {
        wanted
    } else {
        pace.band
    };
    if next != pace.band {
        pace.band = next;
        pace.since = now;
        pace.clear_since = None;
    }
    next
}

/// The process band as [`Band::bits`]; [`UNSAMPLED`] until the thread's first
/// good sample. Written by the thread alone.
static BAND: AtomicU8 = AtomicU8::new(UNSAMPLED);
const UNSAMPLED: u8 = u8::MAX;
/// Whether the thread was started (or its start tried).
static STARTED: AtomicBool = AtomicBool::new(false);
/// Tests: how many sampler threads were started.
#[cfg(test)]
static SPAWNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Starts the thread once. Once it is started, one relaxed load; the first
/// caller to swap the flag starts it, and others go on at once: no lock and
/// no wait. The thread is detached (its handle is dropped), so it never keeps
/// a process, or a test run, from ending.
fn start() {
    if STARTED.load(Ordering::Relaxed) || STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    #[cfg(test)]
    SPAWNS.fetch_add(1, Ordering::Relaxed);
    let spawned = std::thread::Builder::new()
        .name("victory pace".into())
        .spawn(sample_forever);
    if let Err(error) = spawned {
        tracing::warn!(
            %error,
            "memory, pace: no thread to sample the RAM band; the heap pass and the window sweep sample on their own"
        );
    }
}

/// The thread: a sample every 50 ms; a band that changed is stored, then
/// logged. A sample that fails keeps the band (and, before the first good
/// one, keeps it unsampled).
fn sample_forever() {
    let mut pace = Pace::new();
    loop {
        if let Some(numbers) = crate::host::ram_sample() {
            let sample = Sample::of(numbers);
            let was = Band::from_bits(BAND.load(Ordering::Relaxed));
            let band = pace_band(&mut pace, crate::host::now_ms(), sample);
            if was != Some(band) {
                // Relaxed: the band is the whole message; nothing else is
                // published with it.
                BAND.store(band.bits(), Ordering::Relaxed);
                changed(was, band, &sample, pace.projected);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(PERIOD_MS));
    }
}

/// The line for a change, after the band is stored: the card's memory is
/// asked here only, at a change, so a slow answer never holds the band back.
/// It is asked through `video_memory_groups`, which keeps no state:
/// `video_memory` notes each answer for the frame path's line on a budget
/// change, and an answer taken here would move when that line fires.
fn changed(from: Option<Band>, to: Band, s: &Sample, projected: u64) {
    let video = crate::host::made_host().and_then(|host| host.video_memory_groups());
    tracing::info!(
        from = from.map_or("unsampled", Band::name),
        to = to.name(),
        free_mb = s.free >> 20,
        headroom_mb = s.headroom >> 20,
        working_mb = s.working >> 20,
        private_mb = s.private >> 20,
        projected_mb = projected >> 20,
        shared_mb = video.map(|[_, shared]| shared[1] >> 20),
        "memory, pace: the process RAM band changed"
    );
}

/// Tests: whether the thread was started.
#[cfg(test)]
pub(crate) fn sampler_started() -> bool {
    STARTED.load(Ordering::Relaxed)
}

/// The band the thread last sampled, starting it at the first call; `None`
/// before its first good sample, or if it could not start.
fn sampled() -> Option<Band> {
    start();
    Band::from_bits(BAND.load(Ordering::Relaxed))
}

/// The process band for the pressure trace (`crate::copystat`): `None`
/// where it is not kept, or before the thread's first sample. It never
/// starts the thread.
#[cfg(feature = "diagnostics")]
pub(crate) fn traced_band() -> Option<Band> {
    if !pacing() {
        return None;
    }
    Band::from_bits(BAND.load(Ordering::Relaxed))
}

/// Whether the process band is kept: where little RAM limits the budgets,
/// unless `VICTORY_PACE=0`. Read once.
pub(crate) fn pacing() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        pacing_from(crate::residency::limited_host_ram(), |name| {
            std::env::var_os(name)
        })
    })
}

/// [`pacing`] for whether little RAM limits the budgets (`limited`), with
/// `read` giving an environment variable's value: `VICTORY_PACE` read as `0`
/// turns pacing off.
fn pacing_from(limited: bool, read: impl Fn(&str) -> Option<OsString>) -> bool {
    limited && !off(read("VICTORY_PACE").as_deref())
}

/// Whether a switch that is on unless it is `0` is off: the rule of
/// `crate::toggled!`, read here without `VICTORY_AB`.
fn off(value: Option<&OsStr>) -> bool {
    value.is_some_and(|v| v == "0")
}

/// The process band. Where pacing ([`pacing`]) the first call starts the
/// thread; every call then reads one atomic, with no lock and no system
/// call. Calm until the thread's first sample, a moment after its start.
/// Elsewhere Calm, never sampled: a caller must not act on it there,
/// and keeps its path from before T17.3 ([`brake`] and [`shared_band`] say
/// when).
#[allow(dead_code)] // For the brakes of T17.4 on.
pub(crate) fn band() -> Band {
    if !pacing() {
        return Band::Calm;
    }
    sampled().unwrap_or(Band::Calm)
}

/// The band for a brake of T17 named by its own switch
/// (`VICTORY_PACE_PIPELINES` and the like): `Some` only where pacing, with
/// the brake's switch on (`switch_on`: not `0`, or `1` for the brakes
/// that make the title's threads wait or hold content back; read once per
/// name), once the thread
/// has sampled; `None` otherwise, and the caller keeps its path from before.
pub fn brake(switch: &str) -> Option<Band> {
    brake_for(pacing(), || brake_on(switch), sampled)
}

/// [`brake`] for whether pacing (`pacing`), whether the brake's own switch
/// is on (`on`, asked only where pacing) and the band (`band`, asked only
/// where both are).
fn brake_for(
    pacing: bool,
    on: impl FnOnce() -> bool,
    band: impl FnOnce() -> Option<Band>,
) -> Option<Band> {
    if !pacing || !on() {
        return None;
    }
    band()
}

/// Whether a brake's switch is on ([`switch_on`]), read once per name.
fn brake_on(switch: &str) -> bool {
    static READ: [OnceLock<(String, bool)>; 16] = [const { OnceLock::new() }; 16];
    read_once(&READ, switch, |name| {
        switch_on(name, std::env::var_os(name).as_deref())
    })
}

/// The brakes that make the title's own threads wait: the floor stall
/// (T17.10) and fewer lists in the air (T17.9). On a PC of 16 GB the band
/// stays in Floor all through play, so they held the title in play as in
/// loading: with them, run 26 drew at 303 ms a frame (median, 2 to 10
/// minutes in); with only
/// these two off, run 28 drew at 114 ms, with less shared and private memory
/// than with every brake off (run 27), and went through the loading burst as well (the
/// bury lag carries it, part 2 of the 16 GB plan, L8 and L13).
const WAITING_BRAKES: [&str; 2] = [FLOOR_SWITCH, crate::host::PACE_SUBMIT_SWITCH];

/// The brakes that hold content back in Floor: textures picked by index get
/// no new host copy (T17.5) and the heap pass makes no new copies (T17.6),
/// so their slots show black or read zeros until the band leaves Floor. On
/// a PC of 16 GB it does not leave it in play, and the room around the
/// player was drawn black all through a 45-minute run (run 33); with these
/// two off, it was drawn, at 104 ms a frame against 111, for 0.9 GB more of
/// the PC's memory shared with the card (runs 35 and 36, part 2 of the 16 GB
/// plan, L28).
const CONTENT_BRAKES: [&str; 2] = [
    crate::residency::PACE_TEXTURES_SWITCH,
    crate::draw::HEAP_PASS_FLOOR_SWITCH,
];

/// Whether the brake named `name` is on, its switch set to `value`: those
/// that make the title's threads wait ([`WAITING_BRAKES`]) and those that
/// hold content back ([`CONTENT_BRAKES`]) only at `1`, every other unless
/// `0`.
fn switch_on(name: &str, value: Option<&OsStr>) -> bool {
    if WAITING_BRAKES.contains(&name) || CONTENT_BRAKES.contains(&name) {
        value.is_some_and(|v| v == "1")
    } else {
        !off(value)
    }
}

/// `read(name)` once per name while `slots` last, then from its slot. A slot
/// keeps the name it was first set to, so later calls read it with no lock
/// (only callers racing to set the same slot wait, once); a call that finds
/// a slot set to another name goes on to the next. Past the last slot, each
/// call reads.
fn read_once(slots: &[OnceLock<(String, bool)>], name: &str, read: impl Fn(&str) -> bool) -> bool {
    for slot in slots {
        let (held, on) = slot.get_or_init(|| (name.to_owned(), read(name)));
        if held == name {
            return *on;
        }
    }
    read(name)
}

/// The band for a reader that also keeps a sample of its own (the heap
/// pass, the window sweep): where pacing and sampled, the process band, Floor
/// counted as High; `None` elsewhere, and the reader samples on its own as
/// before T17.3.
pub(crate) fn shared_band() -> Option<RamBand> {
    #[cfg(test)]
    SHARED_ASKED.with(|asked| asked.set(asked.get() + 1));
    shared_band_for(pacing(), sampled)
}

#[cfg(test)]
thread_local! {
    /// Tests: how many times this thread asked [`shared_band`].
    static SHARED_ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Tests: how many times the calling thread asked [`shared_band`], so a
/// reader's test sees that it asks, whatever other tests do meanwhile.
#[cfg(test)]
pub(crate) fn shared_band_asks() -> u32 {
    SHARED_ASKED.with(std::cell::Cell::get)
}

/// [`shared_band`] for whether pacing (`pacing`) and the band (`band`, asked
/// only where pacing, so the thread starts only there).
pub(crate) fn shared_band_for(
    pacing: bool,
    band: impl FnOnce() -> Option<Band>,
) -> Option<RamBand> {
    if !pacing {
        return None;
    }
    band().map(Band::ram_band)
}

/// The emergency floor (T17.10): its own switch, the most one draw stalls,
/// the most one thread stalls in a second, and the step between two looks
/// at the band, in milliseconds (A16).
const FLOOR_SWITCH: &str = "VICTORY_PACE_FLOOR";
const FLOOR_DRAW_MS: u64 = 20;
const FLOOR_SECOND_MS: u64 = 500;
const FLOOR_STEP_MS: u64 = 5;

/// How long a draw may stall in `band`, its thread having stalled `spent`
/// milliseconds in this second: none outside Floor, at most 20 ms, and none
/// once the thread has stalled 500 ms in the second.
fn floor_wait(band: Band, spent: u64) -> u64 {
    if band != Band::Floor {
        return 0;
    }
    FLOOR_DRAW_MS.min(FLOOR_SECOND_MS.saturating_sub(spent))
}

/// What a recording thread keeps for the emergency floor: the second its
/// stalls are counted in (`now_ms / 1000`), the milliseconds it stalled in
/// that second, and its production mark at its last draw in Floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FloorBudget {
    second: u64,
    spent: u64,
    seen: u64,
}

impl FloorBudget {
    const NEW: Self = Self {
        second: 0,
        spent: 0,
        seen: 0,
    };
}

thread_local! {
    /// This thread's [`FloorBudget`].
    static FLOOR_BUDGET: std::cell::Cell<FloorBudget> =
        const { std::cell::Cell::new(FloorBudget::NEW) };
}

/// The emergency floor (T17.10), asked by each draw and dispatch the title
/// records, at its start (`crate::draw`), before the draw looks anything up
/// or makes anything. In Floor, if the thread made a new copy or host
/// texture since its last draw in Floor (`made`: its production mark, which
/// only grows), the thread sleeps in steps of 5 ms until the band leaves
/// Floor: at most 20 ms for the draw and 500 ms in a second. Then the draw
/// goes on as before; nothing is refused or skipped. The band is the one
/// [`brake`] gives for `VICTORY_PACE_FLOOR`, read in the other order: the
/// band first ([`floor_band`]), its switch in Floor only. So in any other
/// band, and before the first sample, a draw costs [`pacing`] and one atomic
/// load; with `VICTORY_PACE=0` or on a larger PC, [`pacing`] alone; with
/// `VICTORY_PACE_FLOOR` unset or not `1` (the default, [`WAITING_BRAKES`]),
/// the switch too, in Floor only, and no stall. The milliseconds
/// slept. With `VICTORY_THIN=1` the draws run on threads of ours
/// (`crate::list` `thin`), and those are the ones that stall.
pub(crate) fn floor_stall(made: impl FnOnce() -> u64) -> u64 {
    #[cfg(test)]
    FLOOR_ASKED.with(|asked| asked.set(asked.get() + 1));
    let slept = floor_stall_from(
        floor_band,
        brake_on,
        made,
        on_thread_budget,
        crate::host::now_ms,
        std::thread::sleep,
    );
    static SAID: AtomicBool = AtomicBool::new(false);
    if slept > 0 && !SAID.load(Ordering::Relaxed) && !SAID.swap(true, Ordering::Relaxed) {
        tracing::info!(
            slept_ms = slept,
            "memory, pace: the floor band stalls the title's recording threads before their draws (at most 20 ms a draw and 500 ms a second each)"
        );
    }
    slept
}

/// The process band for the emergency floor, its switch not asked: as
/// [`brake`] gives it, where pacing and once the thread has sampled, `None`
/// elsewhere. Once sampled, [`pacing`] and one atomic load, with no string
/// compared; before that it makes sure the thread is started, as
/// [`sampled`] does.
fn floor_band() -> Option<Band> {
    floor_band_for(
        pacing(),
        || Band::from_bits(BAND.load(Ordering::Relaxed)),
        start,
    )
}

/// [`floor_band`] for whether pacing (`pacing`), the band as stored (`load`,
/// asked only where pacing) and the thread's start (`start`, called only
/// while the band is unsampled).
fn floor_band_for(
    pacing: bool,
    load: impl FnOnce() -> Option<Band>,
    start: impl FnOnce(),
) -> Option<Band> {
    if !pacing {
        return None;
    }
    let band = load();
    if band.is_none() {
        start();
    }
    band
}

/// Runs `stall` on this thread's [`FloorBudget`] and keeps what it changed,
/// so the budget lasts from one draw to the next on the thread.
fn on_thread_budget(stall: &mut dyn FnMut(&mut FloorBudget) -> u64) -> u64 {
    FLOOR_BUDGET.with(|budget| {
        let mut kept = budget.get();
        let slept = stall(&mut kept);
        budget.set(kept);
        slept
    })
}

/// [`floor_stall`] with what it reads and does given:
/// - `band`: the band ([`floor_band`]), at the draw's start and between steps;
/// - `switch`: whether a brake's switch is on, by name ([`brake_on`]), asked
///   for [`FLOOR_SWITCH`] in Floor only;
/// - `made`: the thread's production mark, asked in Floor with the switch on;
/// - `budget`: runs the stall on the thread's [`FloorBudget`];
/// - `now`: the clock, in milliseconds; `sleep`: a sleep.
///
/// Outside Floor: one look at the band and nothing else.
fn floor_stall_from(
    mut band: impl FnMut() -> Option<Band>,
    switch: impl FnOnce(&str) -> bool,
    made: impl FnOnce() -> u64,
    budget: impl FnOnce(&mut dyn FnMut(&mut FloorBudget) -> u64) -> u64,
    mut now: impl FnMut() -> u64,
    mut sleep: impl FnMut(std::time::Duration),
) -> u64 {
    let first = band();
    if first != Some(Band::Floor) || !switch(FLOOR_SWITCH) {
        return 0;
    }
    let made = made();
    budget(&mut |kept| {
        floor_stall_with(kept, first, made, &mut band, &mut now, |ms| {
            sleep(std::time::Duration::from_millis(ms));
        })
    })
}

/// [`floor_stall`] for the band at the draw's start (`band`), the thread's
/// production mark (`made`), a later look at the band (`band_now`), the
/// clock (`now`, milliseconds) and a sleep (`sleep`, milliseconds), on the
/// thread's budget. Outside Floor, or with nothing new made, it touches
/// neither the budget, the clock, the band nor the sleep. A step that
/// sleeps longer than asked counts what the clock saw, so the budget is
/// spent in real time and the stall ends at the step that reaches 20 ms.
fn floor_stall_with(
    budget: &mut FloorBudget,
    band: Option<Band>,
    made: u64,
    mut band_now: impl FnMut() -> Option<Band>,
    mut now: impl FnMut() -> u64,
    mut sleep: impl FnMut(u64),
) -> u64 {
    if band != Some(Band::Floor) || made == budget.seen {
        return 0;
    }
    budget.seen = made;
    let start = now();
    if budget.second != start / 1000 {
        budget.second = start / 1000;
        budget.spent = 0;
    }
    let most = floor_wait(Band::Floor, budget.spent);
    let mut slept = 0;
    while slept < most {
        if slept > 0 && band_now() != Some(Band::Floor) {
            break;
        }
        let step = FLOOR_STEP_MS.min(most - slept);
        sleep(step);
        slept = (slept + step).max(now().saturating_sub(start));
    }
    budget.spent += slept;
    slept
}

#[cfg(test)]
thread_local! {
    /// Tests: how many times this thread asked [`floor_stall`].
    static FLOOR_ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Tests: how many times the calling thread asked [`floor_stall`], so a
/// draw's test sees that each draw asks once, whatever other tests do.
#[cfg(test)]
pub(crate) fn floor_asks() -> u32 {
    FLOOR_ASKED.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::{
        Band, FLOOR_SWITCH, FloorBudget, GIB, Pace, SPAWNS, Sample, band, brake, brake_for,
        floor_band_for, floor_stall_from, floor_stall_with, floor_wait, off, on_thread_budget,
        pace_band, pacing, pacing_from, read_once, sampled, shared_band, shared_band_for,
        switch_on,
    };
    use crate::host::{RamBand, ram_band};
    use std::cell::Cell;
    use std::ffi::{OsStr, OsString};
    use std::sync::OnceLock;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    const M: u64 = 1024 * 1024;

    /// A 16 GB PC with a 24 GB pagefile, mid-load: only free RAM and
    /// headroom move the level.
    fn sample(free: u64, headroom: u64) -> Sample {
        Sample {
            working: 3 * GIB,
            private: 10 * GIB,
            free,
            headroom,
            total: 16 * GIB,
            limit: 40 * GIB,
        }
    }

    /// Feeds `free` RAM samples 50 ms apart from `start` (ms), headroom
    /// `headroom`, and gives each band.
    fn feed(pace: &mut Pace, start: u64, headroom: u64, free: &[u64]) -> Vec<Band> {
        free.iter()
            .enumerate()
            .map(|(i, &free)| pace_band(pace, start + 50 * i as u64, sample(free, headroom)))
            .collect()
    }

    /// At the burst's 0.76 GB/s, the projection 1 s ahead enters High while
    /// free RAM is still 2 GiB or more, at least half a second earlier than
    /// the level alone (which waits for free RAM under 2 GiB).
    #[test]
    fn free_ram_falling_at_the_bursts_rate_enters_high_while_still_over_2_gib() {
        let mut pace = Pace::new();
        let mut free = 3 * GIB + GIB / 2;
        let mut entered = None;
        for i in 0..100 {
            let band = pace_band(&mut pace, 1000 + 50 * i, sample(free, 20 * GIB));
            if band >= Band::High {
                entered = Some(free);
                break;
            }
            assert_eq!(band, Band::Watch, "free {} MiB", free >> 20);
            // 0.76 GB/s over 50 ms.
            free -= 38_000_000;
        }
        let free = entered.expect("High is entered");
        assert!(free >= 2 * GIB, "High entered at {} MiB free", free >> 20);
        let ahead_ms = (free - 2 * GIB) * 1000 / 760_000_000;
        assert!(ahead_ms >= 500, "only {ahead_ms} ms before the 2 GiB level");
    }

    /// Free RAM under 1 GiB or commit headroom under 1 GiB enters Floor at
    /// once, from any band; a fall that projects free RAM under 512 MiB
    /// enters High only (L85).
    #[test]
    fn free_ram_under_1_gib_enters_floor() {
        let mut pace = Pace::new();
        assert_eq!(
            feed(&mut pace, 0, 20 * GIB, &[8 * GIB, 900 * M]),
            [Band::Calm, Band::Floor]
        );
        let mut pace = Pace::new();
        assert_eq!(
            pace_band(&mut pace, 0, sample(8 * GIB, 900 * M)),
            Band::Floor
        );
        // 0.8 GiB gone in 50 ms: 1.2 GiB free, nothing a second ahead. The
        // projection enters High only (L85).
        let mut pace = Pace::new();
        assert_eq!(
            feed(&mut pace, 0, 20 * GIB, &[2 * GIB, 1200 * M]),
            [Band::Watch, Band::High]
        );
        // At 1 GiB and with no fall: High, not Floor.
        let mut pace = Pace::new();
        assert_eq!(
            feed(&mut pace, 0, 20 * GIB, &[GIB, GIB]),
            [Band::High, Band::High]
        );
    }

    /// Enters High by the trend alone: free RAM falls from 3 to 2.5 GiB in
    /// 50 ms, so nothing is left a second ahead, while the level (2.5 GiB
    /// free) stays Watch.
    fn high_by_the_trend() -> Pace {
        let mut pace = Pace::new();
        let bands = feed(&mut pace, 0, 20 * GIB, &[3 * GIB, 2560 * M]);
        assert_eq!(bands[1], Band::High, "{bands:?}");
        pace
    }

    /// Once in High, the trend holds it while the projection is under
    /// 2.5 GiB (A18), so a projection hovering around 2 GiB no longer flaps
    /// between High and Watch (runs 14 and 15, whose projections reached
    /// 2,455 MiB): free RAM steady at 2,559 MiB, just under 2.5 GiB, whose
    /// level is Watch, keeps High for a whole second.
    #[test]
    fn high_by_the_trend_holds_while_the_projection_is_under_2_5_gib() {
        let mut pace = high_by_the_trend();
        let held = feed(&mut pace, 100, 20 * GIB, &[2559 * M; 20]);
        assert!(held.iter().all(|&b| b == Band::High), "{held:?}");
    }

    /// At 2.5 GiB projected the trend lets go: once the history is steady,
    /// the band goes down to the level's Watch after its 200 ms dwell.
    #[test]
    fn high_by_the_trend_moves_down_at_2_5_gib_projected() {
        let mut pace = high_by_the_trend();
        let bands = feed(&mut pace, 100, 20 * GIB, &[2560 * M; 20]);
        assert_eq!(bands.last(), Some(&Band::Watch), "{bands:?}");
        let first = bands.iter().position(|&b| b == Band::Watch).unwrap();
        assert!(
            bands[first..].iter().all(|&b| b == Band::Watch),
            "{bands:?}"
        );
    }

    /// Entering High by the trend still needs a projection under 2 GiB: from
    /// Watch, free RAM steady at 2.2 GiB stays Watch (pinned).
    #[test]
    fn watch_with_2_2_gib_projected_stays_watch() {
        let mut pace = Pace::new();
        let bands = feed(&mut pace, 0, 20 * GIB, &[2200 * M; 10]);
        assert!(bands.iter().all(|&b| b == Band::Watch), "{bands:?}");
    }

    /// Floor goes back to High only after 500 ms of samples at or above its
    /// exit marks (1.5 GiB free, 2 GiB of headroom); one sample below them
    /// starts the 500 ms again. It goes to High even when the level is
    /// Calm; Calm follows 200 ms later.
    #[test]
    fn floor_exits_only_after_500_ms_above_its_exit_marks() {
        let mut pace = Pace::new();
        assert_eq!(
            pace_band(&mut pace, 0, sample(900 * M, 20 * GIB)),
            Band::Floor
        );
        // From 50 ms at the marks: Floor through 500 ms, High at 550.
        let clear = feed(&mut pace, 50, 2 * GIB, &[1536 * M; 11]);
        assert!(clear[..10].iter().all(|&b| b == Band::Floor), "{clear:?}");
        assert_eq!(clear[10], Band::High);

        let mut pace = Pace::new();
        assert_eq!(
            pace_band(&mut pace, 0, sample(900 * M, 20 * GIB)),
            Band::Floor
        );
        // Clear from 50 ms, below the marks at 300 (1.4 GiB, still out of
        // Floor's entry), clear again from 350: High at 850, not before.
        let mut free = vec![1600 * M; 5];
        free.push(1400 * M);
        free.extend([1600 * M; 11]);
        let bands = feed(&mut pace, 50, 3 * GIB, &free);
        assert!(bands[..16].iter().all(|&b| b == Band::Floor), "{bands:?}");
        assert_eq!(bands[16], Band::High);
        // Headroom under 2 GiB keeps Floor however free RAM is.
        let mut pace = Pace::new();
        assert_eq!(
            pace_band(&mut pace, 0, sample(900 * M, 20 * GIB)),
            Band::Floor
        );
        let held = feed(&mut pace, 50, 2 * GIB - M, &[8 * GIB; 20]);
        assert!(held.iter().all(|&b| b == Band::Floor), "{held:?}");

        // The level is Calm (8 GiB free): High first, Calm 200 ms later.
        let mut pace = Pace::new();
        assert_eq!(
            pace_band(&mut pace, 0, sample(900 * M, 20 * GIB)),
            Band::Floor
        );
        let down = feed(&mut pace, 50, 20 * GIB, &[8 * GIB; 16]);
        assert!(down[..10].iter().all(|&b| b == Band::Floor), "{down:?}");
        assert!(down[10..14].iter().all(|&b| b == Band::High), "{down:?}");
        assert_eq!(down[14..], [Band::Calm, Band::Calm]);
    }

    /// A move down waits until the band has lasted 200 ms; a move up is
    /// immediate.
    #[test]
    fn a_move_down_waits_200_ms_in_the_band() {
        let mut pace = Pace::new();
        // High at 0 by the level (1.9 GiB free), Watch's level from 50 ms.
        let bands = feed(
            &mut pace,
            0,
            20 * GIB,
            &[1900 * M, 3 * GIB, 3 * GIB, 3 * GIB, 3 * GIB, 3 * GIB],
        );
        assert_eq!(
            bands,
            [
                Band::High,
                Band::High,
                Band::High,
                Band::High,
                Band::Watch,
                Band::Watch
            ]
        );
        // Back up at once (a working set of half the RAM, free RAM still).
        let high = Sample {
            working: 8 * GIB,
            ..sample(3 * GIB, 20 * GIB)
        };
        assert_eq!(pace_band(&mut pace, 300, high), Band::High);
    }

    /// `ram_band` chained alone over `samples`, from Calm, as today's two
    /// readers chain it.
    fn chained(samples: &[Sample]) -> Vec<RamBand> {
        let mut level = RamBand::Calm;
        samples
            .iter()
            .map(|s| {
                level = ram_band(
                    level, s.working, s.private, s.free, s.headroom, s.total, s.limit,
                );
                level
            })
            .collect()
    }

    /// The level chains on its own output, as `ram_band`'s readers do, and
    /// keeps its exit marks: after High, free RAM of 3.9 then 5 GiB with
    /// 4 GiB of headroom stays Watch until free RAM is 6 GiB (Watch's way
    /// to Calm), even while the dwell held High, whose own way to Calm
    /// (4 GiB free) is not the one the level is on.
    #[test]
    fn the_level_chains_on_its_own_output() {
        let mut free = vec![1900 * M, 3900 * M];
        free.extend([5 * GIB; 10]);
        free.push(6 * GIB);
        let samples: Vec<Sample> = free.iter().map(|&f| sample(f, 4 * GIB)).collect();
        let level = chained(&samples);
        assert_eq!(level[0], RamBand::High);
        assert!(
            level[1..12].iter().all(|&l| l == RamBand::Watch),
            "{level:?}"
        );
        assert_eq!(level[12], RamBand::Calm);
        let mut pace = Pace::new();
        let bands = feed(&mut pace, 0, 4 * GIB, &free);
        // High through the dwell (0 to 150 ms), then the level's Watch.
        assert_eq!(bands[..4], [Band::High; 4], "{bands:?}");
        assert!(bands[4..12].iter().all(|&b| b == Band::Watch), "{bands:?}");
        assert_eq!(bands[12], Band::Calm, "{bands:?}");
    }

    /// One allocation of 1.2 GiB at 6 GiB free projects free RAM under
    /// 2 GiB for 200 ms: High, never Floor, which only free RAM or headroom
    /// under 1 GiB enter (A15 as the user chose it, L85).
    #[test]
    fn one_large_allocation_enters_high_but_never_floor() {
        let mut free = vec![6 * GIB; 6];
        free.extend([6 * GIB - 1229 * M; 20]);
        let mut pace = Pace::new();
        let bands = feed(&mut pace, 0, 20 * GIB, &free);
        assert!(!bands.contains(&Band::Floor), "{bands:?}");
        assert!(bands.contains(&Band::High), "{bands:?}");
        assert_eq!(bands.last(), Some(&Band::Calm), "{bands:?}");
    }

    /// The burst at 0.76 GB/s from 6 GiB free: High while free RAM is
    /// still 2 GiB or more, and Floor at the first sample under 1 GiB, not
    /// before.
    #[test]
    fn the_burst_enters_high_early_and_floor_only_under_1_gib() {
        let mut pace = Pace::new();
        let (mut free, mut high, mut floor) = (6 * GIB, None, None);
        let mut now = 0;
        while free > 600 * M {
            let band = pace_band(&mut pace, now, sample(free, 20 * GIB));
            if band >= Band::High {
                high.get_or_insert(free);
            }
            if band == Band::Floor {
                floor.get_or_insert(free);
            }
            now += 50;
            free -= 38_000_000;
        }
        let high = high.expect("High is entered");
        assert!(high >= 2 * GIB, "High entered at {} MiB free", high >> 20);
        let floor = floor.expect("Floor is entered");
        assert!(
            floor < GIB && floor + 38_000_000 >= GIB,
            "Floor entered at {} MiB free",
            floor >> 20
        );
    }

    /// Floor's exit at its boundary: with its exit marks met from 100 ms,
    /// Floor at 550 ms (450 ms of them), High at 600 ms (500 ms).
    #[test]
    fn floor_exits_at_500_ms_of_its_marks_not_before() {
        let mut pace = Pace::new();
        let mut free = vec![900 * M, 1200 * M];
        free.extend([1600 * M; 11]);
        let bands = feed(&mut pace, 0, 3 * GIB, &free);
        // 0 to 550 ms: Floor; 600 ms: High.
        assert!(bands[..12].iter().all(|&b| b == Band::Floor), "{bands:?}");
        assert_eq!(bands[12], Band::High, "{bands:?}");
    }

    /// Moves up take one sample whatever raises the level: the working
    /// set, private bytes and the headroom, not only free RAM.
    #[test]
    fn moves_up_take_one_sample_through_any_of_the_levels() {
        let calm = sample(8 * GIB, 20 * GIB);
        for (raised, want) in [
            (
                Sample {
                    working: 4 * GIB,
                    ..calm
                },
                Band::Watch,
            ),
            (
                Sample {
                    working: 8 * GIB,
                    ..calm
                },
                Band::High,
            ),
            (
                Sample {
                    private: 28 * GIB,
                    ..calm
                },
                Band::Watch,
            ),
            (
                Sample {
                    private: 32 * GIB,
                    ..calm
                },
                Band::High,
            ),
            (
                Sample {
                    headroom: 1536 * M,
                    ..calm
                },
                Band::Watch,
            ),
            (
                Sample {
                    headroom: 900 * M,
                    ..calm
                },
                Band::Floor,
            ),
        ] {
            // The very next sample after one in Calm: a move up waits no
            // dwell.
            let mut pace = Pace::new();
            assert_eq!(pace_band(&mut pace, 0, calm), Band::Calm);
            assert_eq!(pace_band(&mut pace, 50, raised), want, "{raised:?}");
        }
    }

    /// Over a grid of flat samples (no fall, so no trend), the band settles
    /// where `ram_band` chained alone does, Floor counted as High, and is
    /// Floor exactly where free RAM or headroom is under 1 GiB.
    #[test]
    fn flat_samples_settle_where_ram_band_chained_alone_does() {
        for free in [512 * M, 1536 * M, 3 * GIB, 5 * GIB, 7 * GIB, 12 * GIB] {
            for headroom in [512 * M, 1536 * M, 5 * GIB / 2, 4 * GIB] {
                for working in [2 * GIB, 5 * GIB, 9 * GIB] {
                    for private in [10 * GIB, 30 * GIB] {
                        let s = Sample {
                            working,
                            private,
                            ..sample(free, headroom)
                        };
                        let samples = [s; 12];
                        let mut pace = Pace::new();
                        let mut band = Band::Calm;
                        for (i, &s) in samples.iter().enumerate() {
                            band = pace_band(&mut pace, 50 * i as u64, s);
                        }
                        let level = chained(&samples)[11];
                        assert_eq!(band.ram_band(), level, "{s:?}");
                        assert_eq!(band == Band::Floor, free < GIB || headroom < GIB, "{s:?}");
                    }
                }
            }
        }
    }

    /// With free RAM holding still, the band is the level `ram_band` gives
    /// (the samples of its tests), Floor counted as High: a headroom of
    /// 154 MiB is High for `ram_band` and Floor here.
    #[test]
    fn the_level_rules_of_ram_band_hold() {
        let cases = [
            (
                (
                    3857 * M,
                    7500 * M,
                    15900 * M,
                    3962 * M,
                    32 * 1024 * M,
                    11 * 1024 * M,
                ),
                Band::Calm,
            ),
            (
                (
                    3857 * M,
                    8200 * M,
                    15900 * M,
                    3962 * M,
                    32 * 1024 * M,
                    11 * 1024 * M,
                ),
                Band::Watch,
            ),
            (
                (
                    4452 * M,
                    10191 * M,
                    16047 * M,
                    154 * M,
                    32 * 1024 * M,
                    11 * 1024 * M,
                ),
                Band::Floor,
            ),
        ];
        for (numbers, want) in cases {
            let mut pace = Pace::new();
            let mut band = Band::Calm;
            for i in 0..8 {
                band = pace_band(&mut pace, 50 * i, Sample::of(numbers));
            }
            let (w, p, f, c, t, l) = numbers;
            assert_eq!(band, want);
            assert_eq!(band.ram_band(), ram_band(RamBand::Calm, w, p, f, c, t, l));
        }
        // The exit marks: from High, a sample `ram_band` keeps in Watch
        // (1.2 GiB of headroom is not yet the 3 GiB to leave High for Calm).
        let mut pace = Pace::new();
        pace_band(&mut pace, 0, sample(1900 * M, 20 * GIB));
        let bands = feed(&mut pace, 50, 2500 * M, &[16 * GIB; 6]);
        assert_eq!(bands.last(), Some(&Band::Watch));
    }

    /// An environment where `zero` alone is set, to `0`.
    fn zero(zero: &'static str) -> impl Fn(&str) -> Option<OsString> {
        move |name| (name == zero).then(|| OsString::from("0"))
    }

    /// `VICTORY_PACE` read as `0` turns pacing off; any other value, none,
    /// or another variable at `0`, leaves it to whether little RAM limits
    /// the budgets.
    #[test]
    fn pacing_needs_little_ram_and_victory_pace_not_zero() {
        assert!(!pacing_from(true, zero("VICTORY_PACE")));
        assert!(pacing_from(true, zero("VICTORY_PACE_PIPELINES")));
        for value in [None, Some("1"), Some(""), Some("00")] {
            let read = |_: &str| value.map(OsString::from);
            assert!(pacing_from(true, read), "{value:?}");
            assert!(!pacing_from(false, read), "{value:?}");
        }
        assert!(off(Some(OsStr::new("0"))));
        assert!(!off(None));
        assert!(!off(Some(OsStr::new(""))));
    }

    /// `pacing()` reads the process's own `VICTORY_PACE` (the suite run
    /// with `VICTORY_PACE=0` checks the off side).
    #[test]
    fn pacing_follows_the_environment() {
        let zero = std::env::var_os("VICTORY_PACE").is_some_and(|v| v == "0");
        assert_eq!(pacing(), crate::residency::limited_host_ram() && !zero);
    }

    /// The two brakes that make the title's threads wait, the floor stall
    /// (T17.10) and the lists in the air (T17.9), are off unless their
    /// switch is `1`.
    #[test]
    fn the_brakes_that_make_the_titles_threads_wait_are_off_unless_set_to_1() {
        for name in ["VICTORY_PACE_FLOOR", "VICTORY_PACE_SUBMIT"] {
            assert!(!switch_on(name, None), "{name} unset");
            assert!(!switch_on(name, Some(OsStr::new("0"))), "{name}=0");
            assert!(!switch_on(name, Some(OsStr::new(""))), "{name} empty");
            assert!(switch_on(name, Some(OsStr::new("1"))), "{name}=1");
        }
        assert_eq!(FLOOR_SWITCH, "VICTORY_PACE_FLOOR");
        assert_eq!(crate::host::PACE_SUBMIT_SWITCH, "VICTORY_PACE_SUBMIT");
    }

    /// The brakes that hold content back in Floor, textures picked by index
    /// (T17.5) and the heap pass's new copies (T17.6), are off unless their
    /// switch is `1`.
    #[test]
    fn the_brakes_that_hold_content_back_are_off_unless_set_to_1() {
        for name in ["VICTORY_PACE_TEXTURES", "VICTORY_PACE_HEAP_PASS"] {
            assert!(!switch_on(name, None), "{name} unset");
            assert!(!switch_on(name, Some(OsStr::new("0"))), "{name}=0");
            assert!(!switch_on(name, Some(OsStr::new(""))), "{name} empty");
            assert!(switch_on(name, Some(OsStr::new("1"))), "{name}=1");
        }
        assert_eq!(
            crate::residency::PACE_TEXTURES_SWITCH,
            "VICTORY_PACE_TEXTURES"
        );
        assert_eq!(
            crate::draw::HEAP_PASS_FLOOR_SWITCH,
            "VICTORY_PACE_HEAP_PASS"
        );
    }

    /// Every other brake is on unless its switch is `0`, as before.
    #[test]
    fn the_other_brakes_are_on_unless_set_to_0() {
        for name in ["VICTORY_PACE_DSTORAGE", "VICTORY_PACE_PIPELINES"] {
            assert!(switch_on(name, None), "{name} unset");
            assert!(!switch_on(name, Some(OsStr::new("0"))), "{name}=0");
            assert!(switch_on(name, Some(OsStr::new("1"))), "{name}=1");
            assert!(switch_on(name, Some(OsStr::new(""))), "{name} empty");
        }
    }

    /// A brake is off with `VICTORY_PACE=0`, with its own switch at `0`, and
    /// where little RAM does not limit the budgets; on, it gets the band.
    #[test]
    fn brake_gives_none_unless_pacing_with_its_switch_on() {
        let high = || Some(Band::High);
        let switch = |v: Option<&'static str>| move || !off(v.map(OsStr::new));
        let paced = pacing_from(true, |_| None);
        assert_eq!(
            brake_for(pacing_from(true, zero("VICTORY_PACE")), switch(None), high),
            None
        );
        assert_eq!(brake_for(paced, switch(Some("0")), high), None);
        assert_eq!(
            brake_for(pacing_from(false, |_| None), switch(None), high),
            None
        );
        assert_eq!(brake_for(paced, switch(None), high), Some(Band::High));
        assert_eq!(brake_for(paced, switch(Some("1")), || None), None);
        // Neither the switch nor the band is asked where not pacing.
        assert_eq!(
            brake_for(false, || panic!("switch read"), || panic!("band read")),
            None
        );
    }

    /// Each brake's switch is read once per name, and keeps its own value;
    /// past the slots, a name is read at each call and still right.
    #[test]
    fn a_brakes_switch_is_read_once_per_name() {
        let slots: [OnceLock<(String, bool)>; 2] = [const { OnceLock::new() }; 2];
        let reads = Cell::new(0);
        let read = |name: &str| {
            reads.set(reads.get() + 1);
            name != "VICTORY_PACE_OFF"
        };
        for _ in 0..3 {
            assert!(read_once(&slots, "VICTORY_PACE_ON", read));
            assert!(!read_once(&slots, "VICTORY_PACE_OFF", read));
        }
        assert_eq!(reads.get(), 2);
        assert!(read_once(&slots, "VICTORY_PACE_THIRD", read));
        assert!(read_once(&slots, "VICTORY_PACE_THIRD", read));
        assert_eq!(reads.get(), 4);
        assert!(!read_once(&slots, "VICTORY_PACE_OFF", read));
        assert_eq!(reads.get(), 4);
    }

    /// Where not pacing a reader samples on its own (the band is not asked,
    /// so no thread starts); where pacing it reads the band, Floor as High,
    /// and samples on its own until the thread's first sample.
    #[test]
    fn readers_take_the_shared_band_only_where_pacing() {
        assert_eq!(shared_band_for(false, || panic!("band read")), None);
        assert_eq!(shared_band_for(true, || None), None);
        for (band, want) in [
            (Band::Calm, RamBand::Calm),
            (Band::Watch, RamBand::Watch),
            (Band::High, RamBand::High),
            (Band::Floor, RamBand::High),
        ] {
            assert_eq!(shared_band_for(true, || Some(band)), Some(want));
        }
        assert!(Band::Floor > Band::High && Band::High > Band::Watch && Band::Watch > Band::Calm);
    }

    /// Where pacing, threads asking at once start one sampler thread, and a
    /// band is known soon after; elsewhere no thread starts, and brakes and
    /// readers get `None`.
    #[test]
    fn the_sampler_starts_once_where_pacing_and_never_elsewhere() {
        let askers: Vec<_> = (0..8).map(|_| std::thread::spawn(band)).collect();
        for asker in askers {
            asker.join().expect("asker");
        }
        assert_eq!(SPAWNS.load(Ordering::Relaxed), u32::from(pacing()));
        if pacing() {
            let known = (0..200).any(|_| {
                sampled().is_some() || {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    false
                }
            });
            assert!(known, "no band 2 s after the start");
            assert!(brake("VICTORY_PACE_TEST_UNSET_BRAKE").is_some());
            assert!(shared_band().is_some());
        } else {
            assert_eq!(brake("VICTORY_PACE_TEST_UNSET_BRAKE"), None);
            assert_eq!(shared_band(), None);
            assert_eq!(band(), Band::Calm);
        }
    }

    /// The emergency floor waits in Floor only (T17.10).
    #[test]
    fn floor_wait_is_zero_outside_floor() {
        for band in [Band::Calm, Band::Watch, Band::High] {
            for spent in [0, 100, 499, 500] {
                assert_eq!(floor_wait(band, spent), 0, "{band:?} after {spent} ms");
            }
        }
    }

    /// One draw waits 20 ms at most, whatever its thread spent before.
    #[test]
    fn floor_wait_is_at_most_20_ms_a_call() {
        assert_eq!(floor_wait(Band::Floor, 0), 20);
        for spent in 0..=600 {
            assert!(floor_wait(Band::Floor, spent) <= 20, "after {spent} ms");
        }
    }

    /// Once its thread stalled 500 ms in the second, a draw waits no more in
    /// it; just before, what is left of the 500 ms.
    #[test]
    fn floor_wait_is_zero_once_500_ms_are_spent_in_the_second() {
        assert_eq!(floor_wait(Band::Floor, 500), 0);
        assert_eq!(floor_wait(Band::Floor, 520), 0);
        assert_eq!(floor_wait(Band::Floor, 490), 10);
        assert_eq!(floor_wait(Band::Floor, 480), 20);
    }

    /// `floor_stall_with` from Floor, for a thread whose production mark is
    /// `made`, with a clock at `start` ms that each sleep moves on by what
    /// it asked times `over`, and `band_now` for each later look: the
    /// milliseconds slept and the sleeps asked.
    fn stall(
        budget: &mut FloorBudget,
        (start, over): (u64, u64),
        made: u64,
        band_now: impl FnMut() -> Option<Band>,
    ) -> (u64, Vec<u64>) {
        let now = Cell::new(start);
        let sleeps = std::cell::RefCell::new(Vec::new());
        let slept = floor_stall_with(
            budget,
            Some(Band::Floor),
            made,
            band_now,
            || now.get(),
            |ms| {
                sleeps.borrow_mut().push(ms);
                now.set(now.get() + ms * over);
            },
        );
        (slept, sleeps.into_inner())
    }

    /// While Floor holds, a draw sleeps in steps of 5 ms, 20 ms in all; it
    /// stops at the first look that finds the band out of Floor. A step that
    /// sleeps longer than asked counts what the clock saw.
    #[test]
    fn the_floor_stall_sleeps_in_steps_of_5_ms_while_floor_holds() {
        let floor = || Some(Band::Floor);
        let mut budget = FloorBudget::NEW;
        assert_eq!(stall(&mut budget, (1000, 1), 1, floor), (20, vec![5; 4]));
        assert_eq!(budget.spent, 20);
        let mut looks = [Some(Band::Floor), Some(Band::High)].into_iter();
        let mut budget = FloorBudget::NEW;
        let left = || looks.next().flatten();
        assert_eq!(stall(&mut budget, (1000, 1), 1, left), (10, vec![5; 2]));
        let mut budget = FloorBudget::NEW;
        assert_eq!(stall(&mut budget, (1000, 1), 1, || None), (5, vec![5]));
        // Each 5 ms asked takes 15: 15 ms, then 30, and the stall ends.
        let mut budget = FloorBudget::NEW;
        assert_eq!(stall(&mut budget, (1000, 3), 1, floor), (30, vec![5; 2]));
        assert_eq!(budget.spent, 30);
    }

    /// A thread stalls 500 ms at most in one second of the clock: 25 draws
    /// of 20 ms, then none; 20 ms again in the next second.
    #[test]
    fn a_thread_stalls_at_most_500_ms_a_second() {
        let floor = || Some(Band::Floor);
        let mut budget = FloorBudget::NEW;
        let mut total = 0;
        for made in 1..=30 {
            total += stall(&mut budget, (5000 + total, 1), made, floor).0;
        }
        assert_eq!((total, budget.spent), (500, 500));
        assert_eq!(stall(&mut budget, (5999, 1), 31, floor), (0, vec![]));
        assert_eq!(stall(&mut budget, (6000, 1), 32, floor).0, 20);
        assert_eq!((budget.second, budget.spent), (6, 20));
    }

    /// In Floor a draw stalls only if its thread made a new copy or host
    /// texture since its last draw in Floor; a thread that made none never.
    #[test]
    fn the_floor_stalls_only_a_thread_that_made_something_new() {
        let floor = || Some(Band::Floor);
        let mut budget = FloorBudget::NEW;
        assert_eq!(stall(&mut budget, (0, 1), 0, floor), (0, vec![]));
        assert_eq!(stall(&mut budget, (0, 1), 7, floor).0, 20);
        assert_eq!(stall(&mut budget, (20, 1), 7, floor), (0, vec![]));
        assert_eq!(stall(&mut budget, (20, 1), 8, floor).0, 20);
    }

    /// In any other band, before the first sample, and with
    /// `VICTORY_PACE_FLOOR=0` or `VICTORY_PACE=0` (no band from `brake`), a
    /// draw goes on as before T17.10: no sleep, no clock, no later look at
    /// the band, the thread's budget as it was.
    #[test]
    fn outside_floor_a_draw_goes_on_with_no_clock_and_no_sleep() {
        let kept = FloorBudget {
            second: 3,
            spent: 40,
            seen: 1,
        };
        for band in [None, Some(Band::Calm), Some(Band::Watch), Some(Band::High)] {
            let mut budget = kept;
            let slept = floor_stall_with(
                &mut budget,
                band,
                2,
                || panic!("band looked at again"),
                || panic!("clock read"),
                |_| panic!("slept"),
            );
            assert_eq!((slept, budget), (0, kept), "{band:?}");
        }
        assert_eq!(FLOOR_SWITCH, "VICTORY_PACE_FLOOR");
        let floor = || Some(Band::Floor);
        let switch = |v: &'static str| move || !off(Some(OsStr::new(v)));
        assert_eq!(brake_for(true, switch("0"), floor), None);
        assert_eq!(
            brake_for(pacing_from(true, zero("VICTORY_PACE")), switch("1"), floor),
            None
        );
        assert_eq!(brake_for(true, switch("1"), floor), Some(Band::Floor));
    }

    /// Outside Floor, a draw only looks at the band: the switch is not read
    /// (no string compared), nor the production mark, the budget, the clock
    /// or the sleep.
    #[test]
    fn outside_floor_a_draw_does_not_read_the_switch() {
        for band in [None, Some(Band::Calm), Some(Band::Watch), Some(Band::High)] {
            let slept = floor_stall_from(
                || band,
                |_| panic!("switch read"),
                || panic!("mark read"),
                |_| panic!("budget used"),
                || panic!("clock read"),
                |_| panic!("slept"),
            );
            assert_eq!(slept, 0, "{band:?}");
        }
    }

    /// `floor_stall_from` from a thread whose mark is `made`, on `budget`,
    /// with the switch `switch` gives for each name asked, the bands
    /// `bands` gives at each look, and a clock at 7000 ms that each sleep
    /// moves on: the milliseconds slept, the names asked and the sleeps.
    fn stall_from(
        budget: &mut FloorBudget,
        made: u64,
        switch: impl Fn(&str) -> bool,
        bands: impl FnMut() -> Option<Band>,
    ) -> (u64, Vec<String>, Vec<Duration>) {
        let now = Cell::new(7000);
        let names = std::cell::RefCell::new(Vec::new());
        let sleeps = std::cell::RefCell::new(Vec::new());
        let slept = floor_stall_from(
            bands,
            |name| {
                names.borrow_mut().push(name.to_owned());
                switch(name)
            },
            || made,
            |stall| stall(budget),
            || now.get(),
            |d| {
                sleeps.borrow_mut().push(d);
                now.set(now.get() + d.as_millis() as u64);
            },
        );
        (slept, names.into_inner(), sleeps.into_inner())
    }

    /// The floor's band is kept only where pacing: elsewhere it neither loads
    /// the band nor starts the thread, so no draw stalls there. Where pacing
    /// it gives the loaded band and starts the thread while unsampled.
    #[test]
    fn the_floor_band_is_kept_only_where_pacing() {
        let loaded = || -> Option<Band> { panic!("band loaded") };
        let started = || panic!("thread started");
        assert_eq!(floor_band_for(false, loaded, started), None);
        assert_eq!(
            floor_band_for(true, || Some(Band::Floor), started),
            Some(Band::Floor)
        );
        let starts = Cell::new(0);
        let none = floor_band_for(true, || None, || starts.set(starts.get() + 1));
        assert_eq!((none, starts.get()), (None, 1));
    }

    /// The stall's budget is the thread's own and lasts from one draw to the
    /// next, so the 500 ms a second and the production mark hold across
    /// draws; another thread starts from nothing.
    #[test]
    fn the_floor_budget_lasts_from_draw_to_draw_on_its_thread() {
        let first = std::thread::spawn(|| {
            let seen = on_thread_budget(&mut |kept| {
                assert_eq!(*kept, FloorBudget::NEW);
                *kept = FloorBudget {
                    second: 7,
                    spent: 20,
                    seen: 3,
                };
                20
            });
            let next = on_thread_budget(&mut |kept| {
                assert_eq!((kept.second, kept.spent, kept.seen), (7, 20, 3));
                0
            });
            (seen, next)
        });
        assert_eq!(first.join().unwrap(), (20, 0));
        let other = std::thread::spawn(|| on_thread_budget(&mut |kept| kept.spent));
        assert_eq!(other.join().unwrap(), 0);
    }

    /// In Floor the stall asks its own switch, `VICTORY_PACE_FLOOR`, and
    /// does nothing more when it is off.
    #[test]
    fn the_floor_asks_its_own_switch() {
        let floor = || Some(Band::Floor);
        let ours = |name: &str| name == "VICTORY_PACE_FLOOR";
        let mut budget = FloorBudget::NEW;
        let (slept, names, _) = stall_from(&mut budget, 1, ours, floor);
        assert_eq!((slept, names), (20, vec!["VICTORY_PACE_FLOOR".to_owned()]));
        let mut budget = FloorBudget::NEW;
        let (slept, names, sleeps) = stall_from(&mut budget, 1, |_| false, floor);
        assert_eq!((slept, sleeps, budget), (0, vec![], FloorBudget::NEW));
        assert_eq!(names, ["VICTORY_PACE_FLOOR"]);
    }

    /// The stall looks at the band again between its steps, stops when the
    /// band has left Floor, sleeps 5 milliseconds a step and spends the
    /// thread's budget.
    #[test]
    fn the_floor_looks_at_the_band_between_steps_of_5_ms() {
        let on = |_: &str| true;
        let mut budget = FloorBudget::NEW;
        let mut bands = [Band::Floor, Band::Floor, Band::High].into_iter();
        let (slept, _, sleeps) = stall_from(&mut budget, 1, on, || bands.next());
        assert_eq!((slept, sleeps), (10, vec![Duration::from_millis(5); 2]));
        assert_eq!((budget.second, budget.spent, budget.seen), (7, 10, 1));
        let (slept, _, sleeps) = stall_from(&mut budget, 2, on, || Some(Band::Floor));
        assert_eq!((slept, sleeps), (20, vec![Duration::from_millis(5); 4]));
        assert_eq!(budget.spent, 30);
    }
}

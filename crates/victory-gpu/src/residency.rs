//! Host-memory admission for speculative texture work and reusable upload storage.
//!
//! From codec-d/cool_fox (641835a4, fabb872a, c64fc9b4, 08e4574d, e94d277a; the
//! values of the last). Only with `VICTORY_RESIDENCY=1` ([`on`]): the memory
//! of the system is then asked once a second; below 3 GiB of free RAM or 4 GiB
//! of commit (out again above 5 / 6) texture prefetch is limited to 64 MiB a
//! frame and idle scratch and staging blocks are let go; below 1.5 GiB of
//! commit to 16 MiB; the texture pass stops below 512 MiB of commit, new
//! staging blocks for textures picked by index below 1 GiB. With 32 GiB of RAM
//! or less (or `VICTORY_RESIDENCY_LIMITED=1`) the budgets of a smaller PC.
//! Off, nothing here changes anything, except that for 500 ms after the card
//! refused memory (E_OUTOFMEMORY) the texture pass stops ([`upload_refused`]),
//! and that with 20 GiB of RAM or less the budgets of a smaller PC apply on
//! their own ([`limited_host_ram`]; `VICTORY_RESIDENCY_LIMITED=0`: not), the
//! bury lag of 16 (`host::bury_lag`) among them, but for the spare scratch
//! (`host::spare_limit`), which stays 1 GiB.
use crate::pace::Band;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const MIB: u64 = 1 << 20;

/// `VICTORY_RESIDENCY=1`: the memory budgets of this module (off by default).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RESIDENCY").is_some_and(|v| v == "1"))
}
const GIB: u64 = 1 << 30;
static PRESSURED: AtomicBool = AtomicBool::new(false);
static HEADROOM: AtomicU64 = AtomicU64::new(u64::MAX);

fn memory_status() -> Option<MEMORYSTATUSEX> {
    // SAFETY: the API initializes the fields of a correctly sized structure.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status)
}

// The texture sweep may run for seconds inside a single submitted frame.
static NEXT_COMMIT_SAMPLE: AtomicU64 = AtomicU64::new(0);
static AVAILABLE_COMMIT: AtomicU64 = AtomicU64::new(u64::MAX);
static RETRY_UPLOAD_AT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn allocation_error(error: &windows::core::Error) {
    if error.code() == windows::Win32::Foundation::E_OUTOFMEMORY {
        RETRY_UPLOAD_AT.fetch_max(crate::host::coarse_ms().saturating_add(500), Ordering::Relaxed);
    }
}

thread_local! {
    static STAGING_DEFERRED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn note_staging_deferred() {
    STAGING_DEFERRED.set(true);
}

pub(crate) fn take_staging_deferred() -> bool {
    STAGING_DEFERRED.replace(false)
}

pub(crate) fn upload_refused() -> bool {
    crate::host::coarse_ms() < RETRY_UPLOAD_AT.load(Ordering::Relaxed)
}

fn sample_commit(now: u64) -> u64 {
    let next = NEXT_COMMIT_SAMPLE.load(Ordering::Relaxed);
    if now >= next
        && NEXT_COMMIT_SAMPLE
            .compare_exchange(next, now.saturating_add(32), Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        && let Some(status) = memory_status()
    {
        AVAILABLE_COMMIT.store(status.ullAvailPageFile, Ordering::Relaxed);
    }
    AVAILABLE_COMMIT.load(Ordering::Relaxed)
}

fn has_upload_reserve(commit: u64, bake: bool) -> bool {
    // Keep a protective floor against Rust/game OOM aborts without starving
    // bindless world textures or one-shot ped decoration bakes when steady-state
    // commit headroom sits in the 1-4 GiB range on 32 GiB hosts.
    commit >= if bake { 256 * MIB } else { 512 * MIB }
}

fn has_growth_reserve(commit: u64, bake: bool) -> bool {
    // Growing a fresh 64 MiB upload block for speculative bindless prefetch
    // requires more headroom than reusing slices already committed inside the
    // staging pool.
    commit >= if bake { 256 * MIB } else { 1024 * MIB }
}

/// Leave commit for game allocations and submissions already in flight while
/// still letting bindless textures and one-shot material bakes upload.
pub(crate) fn admit_texture_pass(bake: bool) -> bool {
    let now = crate::host::coarse_ms();
    if now < RETRY_UPLOAD_AT.load(Ordering::Relaxed) {
        return false;
    }
    if !on() {
        return true;
    }
    has_upload_reserve(sample_commit(now), bake)
}

/// Whether the staging allocator may commit a brand-new OS upload buffer
/// (reusing existing free ranges in already-committed pool blocks stays open
/// whenever `admit_texture_pass` is true).
pub(crate) fn allow_staging_growth(bake: bool) -> bool {
    if !on() {
        return true;
    }
    let now = crate::host::coarse_ms();
    if now < RETRY_UPLOAD_AT.load(Ordering::Relaxed) {
        return false;
    }
    has_growth_reserve(sample_commit(now), bake)
}

/// The budgets of a smaller PC (the module's doc; the callers name what they
/// lower). Asked once, and logged then.
pub(crate) fn limited_host_ram() -> bool {
    static LIMITED: OnceLock<bool> = OnceLock::new();
    *LIMITED.get_or_init(|| {
        let asked = std::env::var_os("VICTORY_RESIDENCY_LIMITED");
        let total = memory_status().map(|s| s.ullTotalPhys);
        let limited = limited_for(on(), asked.as_deref().and_then(|v| v.to_str()), total);
        tracing::info!(
            limited,
            residency = on(),
            physical_total_mib = total.map(|bytes| bytes >> 20),
            "host RAM budgets: those of a smaller PC when limited"
        );
        limited
    })
}

/// With 20 GiB of RAM or less (`asked`, `VICTORY_RESIDENCY_LIMITED`, `0`: not).
/// With `VICTORY_RESIDENCY=1` as before: with 32 GiB or less, or `1`.
fn limited_for(residency: bool, asked: Option<&str>, total_phys: Option<u64>) -> bool {
    if residency {
        asked == Some("1") || total_phys.is_some_and(|total| total <= 32 * GIB)
    } else {
        asked != Some("0") && total_phys.is_some_and(|total| total <= 20 * GIB)
    }
}

fn next_pressure(was: bool, physical: u64, commit: u64) -> bool {
    if was {
        physical < 5 * GIB || commit < 6 * GIB
    } else {
        physical <= 3 * GIB || commit <= 4 * GIB
    }
}

/// Called by the once-per-second submission sweep. A failed sample keeps the last good state.
pub(crate) fn refresh() {
    if !on() {
        return;
    }
    let Some(status) = memory_status() else { return };
    let (physical, commit) = (status.ullAvailPhys, status.ullAvailPageFile);
    HEADROOM.store(physical.min(commit), Ordering::Relaxed);
    let was = pressured();
    let pressure = next_pressure(was, physical, commit);
    if pressure != was {
        PRESSURED.store(pressure, Ordering::Relaxed);
        if pressure {
            tracing::warn!(
                pid = std::process::id(),
                frame = crate::frame::current(),
                physical_free_mib = physical >> 20,
                available_commit_mib = commit >> 20,
                buffer_mirror_span_mib = crate::shadow::live_span_bytes() >> 20,
                texture_staging_mib = crate::texture::live_staging_bytes() >> 20,
                spare_scratch_mib = crate::host::ALIVE[4].load(Ordering::Relaxed) >> 20,
                game_filled_gpu_texture_mib = crate::resource::KINDS[1].load(Ordering::Relaxed) >> 20,
                "host memory pressure: limiting texture prefetch and idle upload storage"
            );
        } else {
            tracing::info!(physical_free_mib = physical >> 20, available_commit_mib = commit >> 20, "host memory pressure cleared");
        }
    }
}

pub(crate) fn headroom() -> Option<u64> {
    let bytes = HEADROOM.load(Ordering::Relaxed);
    (bytes != u64::MAX).then_some(bytes)
}

pub(crate) fn pressured() -> bool {
    PRESSURED.load(Ordering::Relaxed)
}

/// True when OS commit headroom is critically low (< 1.5 GiB) or an allocation
/// just failed with `E_OUTOFMEMORY`, requiring emergency throttling.
pub(crate) fn critical_commit() -> bool {
    if !on() {
        return false;
    }
    let now = crate::host::coarse_ms();
    now < RETRY_UPLOAD_AT.load(Ordering::Relaxed) || sample_commit(now) < 1536 * MIB
}

/// A soft per-frame admission limit. A single texture can cross it. The
/// queue retains unserved slots so they can be retried on later frames.
pub(crate) fn prefetch_limit(bytes: u64, pressure: bool, critical: bool, limited: bool, staging: u64) -> u64 {
    if critical {
        bytes.min(16 << 20)
    } else if pressure || (limited && staging >= GIB) {
        bytes.min(64 << 20)
    } else {
        bytes
    }
}

/// The most bytes of textures picked by index a frame stages in the High
/// band of the brake on them ([`prefetch_limit_for`]).
const HIGH_PREFETCH: u64 = 32 * MIB;

/// The switch of the brake on textures picked by index (T17.5).
pub(crate) const PACE_TEXTURES_SWITCH: &str = "VICTORY_PACE_TEXTURES";

/// The process band for the brake on textures picked by index (T17.5):
/// [`crate::pace::brake`] with the brake's switch, [`PACE_TEXTURES_SWITCH`].
/// `None` where little RAM does not limit the budgets, with the switch
/// unset or not `1` (the default: on a 16 GB PC the band stays in Floor all
/// through play), with `VICTORY_PACE=0`, or before the band's first sample:
/// the heap texture pass is then as it was.
pub(crate) fn texture_brake() -> Option<Band> {
    crate::pace::brake(PACE_TEXTURES_SWITCH)
}

/// [`prefetch_limit`] with the brake on textures picked by index (T17.5),
/// `band` from [`texture_brake`]: no band, Calm and Watch give it as it
/// is; High at most [`HIGH_PREFETCH`] a frame; Floor nothing.
pub(crate) fn prefetch_limit_for(
    band: Option<Band>,
    bytes: u64,
    pressure: bool,
    critical: bool,
    limited: bool,
    staging: u64,
) -> u64 {
    let limit = prefetch_limit(bytes, pressure, critical, limited, staging);
    band_cap(band, limit)
}

/// The budget of a heap texture pass at a re-ask (T17.5): the budget it
/// has (`budget`), capped by the band now (`band`, from [`texture_brake`])
/// as [`prefetch_limit_for`] caps it at the pass's start, and never raised.
/// Kept where the pass's start did not cap it (`capped` false: a draw of
/// the title's bake, or a set `VICTORY_TEXTURE_STAGE_MB`).
pub(crate) fn prefetch_limit_again(band: Option<Band>, budget: u64, capped: bool) -> u64 {
    if capped {
        band_cap(band, budget)
    } else {
        budget
    }
}

/// The brake's cap on a budget: no band, Calm and Watch keep it; High at
/// most [`HIGH_PREFETCH`]; Floor nothing.
fn band_cap(band: Option<Band>, budget: u64) -> u64 {
    match band {
        Some(Band::Floor) => 0,
        Some(Band::High) => budget.min(HIGH_PREFETCH),
        Some(Band::Calm | Band::Watch) | None => budget,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bake_and_lookahead_leave_room_for_live_game_allocations() {
        for (commit, bake, lookahead, growth) in [
            (128 * MIB, false, false, false),
            (256 * MIB, true, false, false),
            (512 * MIB, true, true, false),
            (768 * MIB, true, true, false),
            (1024 * MIB, true, true, true),
        ] {
            assert_eq!(has_upload_reserve(commit, true), bake);
            assert_eq!(has_upload_reserve(commit, false), lookahead);
            assert_eq!(has_growth_reserve(commit, false), growth);
        }
    }

    #[test]
    fn either_constraint_enters_pressure_and_both_must_recover() {
        assert!(next_pressure(false, 12 * GIB, 4 * GIB));
        assert!(next_pressure(false, 3 * GIB, 16 * GIB));
        assert!(next_pressure(true, 4 * GIB, 7 * GIB));
        assert!(next_pressure(true, 6 * GIB, 5 * GIB));
        assert!(!next_pressure(true, 5 * GIB, 6 * GIB));
        assert!(!next_pressure(false, 4 * GIB, 5 * GIB));
    }

    #[test]
    fn prefetch_respects_existing_budgets_and_resumes_after_recovery() {
        assert_eq!(prefetch_limit(512 << 20, false, false, true, GIB), 64 << 20);
        assert_eq!(prefetch_limit(512 << 20, false, false, true, GIB - 1), 512 << 20);
        assert_eq!(prefetch_limit(512 << 20, false, false, false, 2 * GIB), 512 << 20);
        assert_eq!(prefetch_limit(0, true, true, false, 0), 0);
        assert_eq!(prefetch_limit(8 << 20, true, true, false, 0), 8 << 20);
        assert_eq!(prefetch_limit(512 << 20, true, false, false, 0), 64 << 20);
        assert_eq!(prefetch_limit(512 << 20, true, true, false, 0), 16 << 20);
        assert_eq!(prefetch_limit(192 << 20, false, false, false, 0), 192 << 20);
    }

    /// T17.5: in the High band a frame stages at most 32 MiB of textures
    /// picked by index; less where the limit was already lower.
    #[test]
    fn prefetch_in_the_high_band_is_at_most_32_mib_a_frame() {
        let high = |bytes, pressure, critical, staging| {
            prefetch_limit_for(Some(Band::High), bytes, pressure, critical, true, staging)
        };
        assert_eq!(high(384 << 20, false, false, 0), 32 << 20);
        assert_eq!(high(512 << 20, true, false, 0), 32 << 20);
        assert_eq!(high(512 << 20, false, false, 2 * GIB), 32 << 20);
        assert_eq!(high(512 << 20, true, true, 0), 16 << 20);
        assert_eq!(high(8 << 20, false, false, 0), 8 << 20);
    }

    /// T17.5: in the Floor band a frame stages no texture picked by index.
    #[test]
    fn prefetch_in_the_floor_band_is_nothing() {
        for (bytes, pressure, critical) in [
            (384 << 20, false, false),
            (512 << 20, true, false),
            (512 << 20, true, true),
            (1, false, false),
        ] {
            let limit = prefetch_limit_for(Some(Band::Floor), bytes, pressure, critical, true, 0);
            assert_eq!(limit, 0, "{bytes}");
        }
    }

    /// Calm and Watch, and no band (not pacing, `VICTORY_PACE_TEXTURES` not `1`,
    /// `VICTORY_PACE=0`, or before the first sample), keep the limit as it was.
    #[test]
    fn prefetch_in_calm_or_watch_or_without_a_band_is_as_before() {
        let pressures = [(false, false), (true, false), (true, true), (false, true)];
        let stagings = [(false, 0), (true, GIB - 1), (true, GIB), (false, 2 * GIB)];
        for band in [None, Some(Band::Calm), Some(Band::Watch)] {
            for bytes in [0, 8 << 20, 192 << 20, 512 << 20] {
                for (pressure, critical) in pressures {
                    for (limited, staging) in stagings {
                        assert_eq!(
                            prefetch_limit_for(band, bytes, pressure, critical, limited, staging),
                            prefetch_limit(bytes, pressure, critical, limited, staging),
                            "{band:?} {bytes} {pressure} {critical} {limited} {staging}"
                        );
                    }
                }
            }
        }
    }

    /// T17.5: a pass that began in Calm or Watch and finds High or Floor at
    /// a re-ask is capped as a pass that begins there; a lower budget stays.
    #[test]
    fn a_pass_that_finds_a_higher_band_at_a_reask_takes_its_budget() {
        let high = Some(Band::High);
        assert_eq!(prefetch_limit_again(high, 384 << 20, true), 32 << 20);
        assert_eq!(prefetch_limit_again(high, 16 << 20, true), 16 << 20);
        assert_eq!(prefetch_limit_again(Some(Band::Floor), 128 << 20, true), 0);
    }

    /// At a re-ask no band, Calm and Watch keep the budget the pass began
    /// with, and so does every band where the pass's start did not cap it (a
    /// draw of the title's bake, a set `VICTORY_TEXTURE_STAGE_MB`).
    #[test]
    fn a_reask_never_raises_or_caps_a_budget_the_band_leaves_alone() {
        let lower = [None, Some(Band::Calm), Some(Band::Watch)];
        let higher = [Some(Band::High), Some(Band::Floor)];
        for budget in [0, 16 << 20, 384 << 20] {
            for band in lower {
                assert_eq!(prefetch_limit_again(band, budget, true), budget, "{band:?}");
            }
            for band in lower.into_iter().chain(higher) {
                let again = prefetch_limit_again(band, budget, false);
                assert_eq!(again, budget, "{band:?}");
            }
        }
    }

    /// The brake reads its own switch: no band unless `VICTORY_PACE_TEXTURES=1`,
    /// with `VICTORY_PACE=0`, or where little RAM does not limit the budgets
    /// (a run with the switch unset checks that side); otherwise the process
    /// band, once the sampler has sampled. With the switch not `1` where
    /// pacing, it waits for the sampler's first sample before it asks, so a
    /// brake that ignored its switch would give a band and fail, whatever
    /// test ran first.
    #[test]
    fn the_texture_brake_follows_its_switch() {
        fn within_2_s(mut ready: impl FnMut() -> bool) -> bool {
            (0..200).any(|_| {
                ready() || {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    false
                }
            })
        }
        assert_eq!(PACE_TEXTURES_SWITCH, "VICTORY_PACE_TEXTURES");
        let one = std::env::var_os(PACE_TEXTURES_SWITCH).is_some_and(|v| v == "1");
        if !one || !crate::pace::pacing() {
            if crate::pace::pacing() {
                let sampled = within_2_s(|| crate::pace::shared_band().is_some());
                assert!(sampled, "no band 2 s after the first ask");
            }
            assert_eq!(texture_brake(), None);
            return;
        }
        let known = within_2_s(|| texture_brake().is_some());
        assert!(known, "no band 2 s after the first ask");
    }

    #[test]
    fn twenty_gib_of_ram_or_less_limits_the_budgets_without_the_residency_switch() {
        assert!(limited_for(false, None, Some(16 * GIB - 300 * MIB)));
        assert!(limited_for(false, None, Some(20 * GIB)));
        assert!(!limited_for(false, None, Some(20 * GIB + 1)));
        assert!(!limited_for(false, None, Some(32 * GIB)));
        assert!(!limited_for(false, None, None));
        // `VICTORY_RESIDENCY_LIMITED=0` turns the automatic choice off.
        assert!(!limited_for(false, Some("0"), Some(16 * GIB)));
        // `=1` still forces the budgets only with `VICTORY_RESIDENCY=1`.
        assert!(!limited_for(false, Some("1"), Some(64 * GIB)));
    }

    #[test]
    fn the_residency_switch_keeps_its_32_gib_rule() {
        assert!(limited_for(true, None, Some(16 * GIB)));
        assert!(limited_for(true, None, Some(32 * GIB)));
        assert!(!limited_for(true, None, Some(32 * GIB + 1)));
        assert!(!limited_for(true, None, None));
        assert!(limited_for(true, Some("1"), Some(64 * GIB)));
        assert!(limited_for(true, Some("0"), Some(16 * GIB)));
    }
}

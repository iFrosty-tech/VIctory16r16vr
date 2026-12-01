//! Diagnostics: where the submission copies of title memory go (which
//! ranges, how often, of what memory) and what limits their rate, logged
//! with the frame-rate line. `VICTORY_COPY_MODE=plain` copies without the
//! mapped-page guard, `none` skips the copies (both for timing only). Set
//! `VICTORY_MEMORY_CATEGORIES=1` for one extra periodic line that gathers the
//! memory categories already counted here into one approximation.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Counters since the last line.
pub(crate) enum C {
    Submissions,
    Copies,
    CopyBytes,
    Refreshes,
    RefreshBytes,
    Skipped,
    SkippedBytes,
    Runs,
    RunUs,
    Queries,
    QueryUs,
    MoveUs,
    Unmapped,
    /// Write-watch askings and their time.
    Watches,
    WatchUs,
    /// Bytes of watched ranges checked, and of those found unchanged.
    Checked,
    Unchanged,
    /// Copies that met an unmapped page.
    Fallbacks,
    /// Writes taken by the guard on view memory.
    GuardFaults,
    /// Texture bytes detiled after a watched write; hashed; detiled after a
    /// hash change.
    TexWatched,
    TexHashed,
    TexChanged,
    /// Changes of guarded textures the hash found and the guard did not see.
    TexHot,
    /// Frames presented since the last line (what the line divides by).
    Frames,
    /// Calls of list methods that record into a host list, and the
    /// nanoseconds they took, summed over the title's recording threads.
    RecordCalls,
    RecordNs,
    /// Waiting for host pipelines being made (`pipeline::make`).
    PipelineWaitUs,
    /// Dynamic descriptor slots: tables asked for, refused (no free run),
    /// and the nanoseconds of the searches.
    DynamicAsked,
    DynamicRefused,
    DynamicNs,
    /// Marker texts for device-removed data (`HostList::note`).
    NoteNs,
    /// Ranges given to shaders (steps), their snapshots, and the bytes
    /// compared after the submission.
    GpuWrites,
    SnapshotUs,
    BackCompared,
    /// Reading around unmapped pages after a failed bulk read.
    SparseUs,
    /// Guarding view memory (part of the write-watch askings' time).
    GuardUs,
    /// Bytes copied whole because their memory is neither write-watched
    /// nor a view (`Shadow::update_free`).
    WholeBytes,
    /// Submissions with ranges shaders write (they need the GPU's results
    /// before they return).
    BackSubmissions,
    /// The title's frame waits (`frame::wait`) and the time slept in them,
    /// over all its threads.
    PaceWaits,
    PaceUs,
    /// After a present: until the title's first list call and until its
    /// first submission; and from its last submission to its next present.
    UntilRecordUs,
    UntilSubmitUs,
    TailUs,
    /// Resetting host lists (`HostList::reset`).
    ResetNs,
    /// What shaders wrote: finding the 64 KiB pieces that differ, how many
    /// do, and putting them into title memory.
    BackScanUs,
    BackDiffer,
    BackSyncUs,
    /// Texture uploads recorded, and left out as unchanged.
    TexUploads,
    TexSkipped,
    /// Held submissions a present ran although their waits were not met.
    Forced,
    /// Ranges named through unordered access views by shaders that cannot
    /// store to buffers, not given to shaders as written, and their bytes.
    GpuWritesLeftOut,
    GpuWritesLeftOutBytes,
    /// Waits for memory values looked at (`list::ValueWait::met`) and the
    /// nanoseconds the looks took, on every thread.
    WaitChecks,
    WaitCheckNs,
    /// Host lists made (`Host::new_list`: for the lists a queue holds and
    /// for the parts of lists cut at waits) and the nanoseconds that took.
    HostLists,
    HostListNs,
    /// Parts of held submissions that ran while the part behind them could
    /// have run with them (its waits were met already).
    PartsTogether,
    /// Microseconds of the copies counted in `WholeBytes`.
    WholeUs,
    /// Submissions by how long the card was waited for (under 2 ms, 2-8,
    /// 8-32, longer), and the microseconds waited in each class.
    CardUnder2,
    Card2To8,
    Card8To32,
    CardOver32,
    CardUnder2Us,
    Card2To8Us,
    Card8To32Us,
    CardOver32Us,
    /// Submissions that hand nothing back to the title (no range shaders
    /// write, no value written when done), and the microseconds the card
    /// was waited for them.
    NothingBack,
    NothingBackUs,
    /// Waits for every earlier shader write recorded into host lists: for
    /// the title's barrier groups, for its barriers on buffers, and the
    /// indirect commands bounded (each a dispatch of ours between two such
    /// waits).
    WaitsForGroups,
    WaitsForBuffers,
    IndirectBounded,
}
const COUNTERS: usize = 80;
/// One of some sets of counters, each in lines of the processor's memory of
/// its own: a set for all threads had them wait for each other's lines at
/// every list call (what counts here is summed up for the log alone).
#[repr(align(64))]
struct Bank<const N: usize>([AtomicU64; N]);

/// The sets.
const BANKS: usize = 32;

static COUNT: [Bank<COUNTERS>; BANKS] = [const { Bank([const { AtomicU64::new(0) }; COUNTERS]) }; BANKS];

/// This thread's set.
#[inline]
fn bank() -> usize {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    thread_local!(static MINE: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) });
    // (Asked by the allocator too: nothing here allocates.)
    MINE.try_with(|mine| {
        if mine.get() == usize::MAX {
            mine.set(NEXT.fetch_add(1, Relaxed) % BANKS);
        }
        mine.get()
    })
    .unwrap_or(0)
}

pub(crate) fn add(c: C, n: u64) {
    COUNT[bank()].0[c as usize].fetch_add(n, Relaxed);
}

/// The counter, all sets together, as it is now (it goes back to 0 with
/// [`log`]).
pub(crate) fn peek(c: C) -> u64 {
    let i = c as usize;
    COUNT.iter().map(|b| b.0[i].load(Relaxed)).sum()
}

/// Counter `i`, all sets together, from now on 0.
fn taken(i: usize) -> u64 {
    COUNT.iter().map(|b| b.0[i].swap(0, Relaxed)).sum()
}

/// How copies run: 0 guarded (as always), 1 plain, 2 not at all.
pub(crate) fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("VICTORY_COPY_MODE").as_deref() {
        Ok("plain") => 1,
        Ok("none") => 2,
        _ => 0,
    })
}

/// Per source range (start, length): copies, bytes, microseconds, memory type.
type Ranges = HashMap<(usize, usize), (u64, u64, u64, u32)>;
static RANGES: Mutex<Option<Ranges>> = Mutex::new(None);

/// Per range copied whole because its memory is not watched (start,
/// length): copies and microseconds.
static WHOLE: Mutex<Option<HashMap<(usize, usize), (u64, u64)>>> = Mutex::new(None);

/// `len` bytes at `src`, memory that is not watched, were copied whole in
/// `us`.
pub(crate) fn whole(src: usize, len: usize, us: u64) {
    add(C::WholeUs, us);
    let mut map = WHOLE.lock().unwrap_or_else(|e| e.into_inner());
    let e = map.get_or_insert_with(HashMap::new).entry((src, len)).or_insert((0, 0));
    e.0 += 1;
    e.1 += us;
}

/// The longest wait for the card since the last line: microseconds, and
/// what ran (lists and pipelines).
static LONGEST: Mutex<(u64, String)> = Mutex::new((0, String::new()));

/// The waits for the card since the last line by what ran (lists and
/// pipelines): how many, and their microseconds.
static WAITS_BY_WORK: Mutex<Option<HashMap<String, (u64, u64)>>> = Mutex::new(None);

/// With `VICTORY_GPU_TIMING`: the commands' time on the card since the last
/// line by what they ran (a pipeline, or the kind of command): how many,
/// their microseconds, and the longest one's.
static COMMANDS_BY_WORK: Mutex<Option<HashMap<String, (u64, u64, u64)>>> = Mutex::new(None);

/// What a list of a submission is, for a timing run's sums by list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Timed {
    /// A run's prelude: refreshes of the copies its commands read.
    Prelude,
    /// The title's list, the run of that place in the submission.
    Title(usize),
    /// Ours in front of the lists, the steps done on the card.
    Steps,
    /// The compare of copies in the card's memory, behind the lists.
    Compare,
    /// Another of ours (the timeline's stamps).
    Other,
}

impl Timed {
    fn index(self) -> usize {
        match self {
            Timed::Prelude => 0,
            Timed::Title(_) => 1,
            Timed::Steps => 2,
            Timed::Compare => 3,
            Timed::Other => 4,
        }
    }
}

/// With `VICTORY_GPU_TIMING`, per kind of list ([`Timed`]): lists, their
/// microseconds from sending to the card's signal, and the microseconds of
/// the commands noted in them; then the least time of any list (what a
/// submission of nothing costs, about).
static LISTS_TIMED: Mutex<([[u64; 3]; 5], u64)> = Mutex::new(([[0; 3]; 5], u64::MAX));

/// A list of kind `kind` took `wall` microseconds from its sending to the
/// card's signal, `noted` of them in its noted commands (timing run).
pub(crate) fn list_took(kind: Timed, wall: u64, noted: u64) {
    let mut t = LISTS_TIMED.lock().unwrap_or_else(|e| e.into_inner());
    let e = &mut t.0[kind.index()];
    e[0] += 1;
    e[1] += wall;
    e[2] += noted;
    t.1 = t.1.min(wall);
}

/// A command took `ms` on the card (timing run). `op` is its note: the
/// kind and size first, then the pipeline in brackets, then what it binds.
pub(crate) fn command_took(op: &str, ms: f64) {
    let us = (ms * 1e3) as u64;
    let mut by = COMMANDS_BY_WORK.lock().unwrap_or_else(|e| e.into_inner());
    let e = by.get_or_insert_with(HashMap::new).entry(command_key(op)).or_insert((0, 0, 0));
    e.0 += 1;
    e.1 += us;
    e.2 = e.2.max(us);
}

/// What a command's note is summed under: its pipeline (`[compute ...]`,
/// `[mesh ..., pixel ...]`) with the command's first word, or without a
/// pipeline its first two words.
fn command_key(op: &str) -> String {
    let head = op.split(" | ").next().unwrap_or(op);
    let word = head.split(' ').next().unwrap_or("");
    match (head.find('['), head.find(']')) {
        (Some(a), Some(b)) if a < b => format!("{word} {}", &head[a..=b]),
        _ => head.split(' ').take(2).collect::<Vec<_>>().join(" "),
    }
}

/// The card was waited for `us` for a submission; `what` names it if it is
/// the longest since the last line.
pub(crate) fn card_waited(us: u64, what: impl FnOnce() -> String) {
    let (n, t) = match us {
        0..2_000 => (C::CardUnder2, C::CardUnder2Us),
        2_000..8_000 => (C::Card2To8, C::Card2To8Us),
        8_000..32_000 => (C::Card8To32, C::Card8To32Us),
        _ => (C::CardOver32, C::CardOver32Us),
    };
    add(n, 1);
    add(t, us);
    // Every submission is named (some forty a frame): the same lists run
    // every frame, and the eight longest waits of a line were one list
    // eight times.
    let text = what();
    {
        let mut by = WAITS_BY_WORK.lock().unwrap_or_else(|e| e.into_inner());
        let e = by.get_or_insert_with(HashMap::new).entry(text.clone()).or_insert((0, 0));
        e.0 += 1;
        e.1 += us;
    }
    let mut longest = LONGEST.lock().unwrap_or_else(|e| e.into_inner());
    if us > longest.0 {
        *longest = (us, text);
    }
}

/// Whether an experiment on barriers is on (`VICTORY_BARRIER_TEST`): bit 0
/// for `groups` (the title's barrier groups record no wait for earlier
/// shader writes), bit 1 for `indirect` (the pass that bounds an indirect
/// command runs without its two such waits; its state changes stay), both
/// bits for `both`. For timing only: without the waits a shader may read
/// what another has not finished writing.
pub(crate) fn barrier_test() -> u8 {
    static TEST: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *TEST.get_or_init(|| match std::env::var("VICTORY_BARRIER_TEST").as_deref() {
        Ok("groups") => 1,
        Ok("indirect") => 2,
        Ok("both") => 3,
        _ => 0,
    })
}

/// Per range compared after a submission (start, length): times, and the
/// bytes of it written back to the title.
static COMPARED: Mutex<Option<HashMap<(usize, usize), (u64, u64)>>> = Mutex::new(None);

/// `len` bytes at `src` were compared after a submission and `written` of
/// them put back into title memory.
pub(crate) fn compared(src: usize, len: usize, written: usize) {
    let mut map = COMPARED.lock().unwrap_or_else(|e| e.into_inner());
    let e = map.get_or_insert_with(HashMap::new).entry((src, len)).or_insert((0, 0));
    e.0 += 1;
    e.1 += written as u64;
}

/// A copy of `len` bytes from `src` (memory type `kind`) took `us`.
pub(crate) fn range(src: usize, len: usize, us: u64, kind: u32) {
    let mut map = RANGES.lock().unwrap_or_else(|e| e.into_inner());
    let e = map
        .get_or_insert_with(HashMap::new)
        .entry((src, len))
        .or_insert((0, 0, 0, kind));
    e.0 += 1;
    e.1 += len as u64;
    e.2 += us;
}

/// Our own allocations alive now, by size of block (under 4 KiB, to 64 KiB,
/// to 1 MiB, larger): bytes, then blocks. "Our own" is the Rust code of
/// every crate in the process: in diagnostics builds [`Counting`] stands in
/// front of the system's heap. The memory map's "process heap segments"
/// hold the blocks under about half a megabyte of ours, of the graphics
/// runtime and of the driver alike (3.5 GB in run 60's gameplay, growing by
/// some 2 MB a frame, and nothing said whose): this says which part is
/// ours. Bigger blocks are allocations of their own in the map.
static OWN: [Bank<8>; BANKS] = [const { Bank([const { AtomicU64::new(0) }; 8]) }; BANKS];

/// Count `i` of [`OWN`], all sets together (a block made by one thread and
/// released by another leaves one set below zero: the sum is right).
fn owned(i: usize) -> u64 {
    OWN.iter().fold(0u64, |sum, b| sum.wrapping_add(b.0[i].load(Relaxed)))
}

/// Formats already-collected byte counts for the optional category line.
/// Values are not summed here: several categories overlap, so only the
/// individual numbers are meaningful.
fn category_text(fields: &[(&str, u64)]) -> String {
    let mut out = String::new();
    for (name, bytes) in fields {
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(&format!("{name} {:.0} MB", *bytes as f64 / (1 << 20) as f64));
    }
    out
}

/// The class of [`OWN`] a block of `size` bytes counts in.
fn block_class(size: usize) -> usize {
    match size {
        0..0x1000 => 0,
        0x1000..0x1_0000 => 1,
        0x1_0000..0x10_0000 => 2,
        _ => 3,
    }
}

fn own(size: usize, made: bool) {
    let class = block_class(size);
    let own = &OWN[bank()].0;
    if made {
        own[class].fetch_add(size as u64, Relaxed);
        own[4 + class].fetch_add(1, Relaxed);
    } else {
        own[class].fetch_sub(size as u64, Relaxed);
        own[4 + class].fetch_sub(1, Relaxed);
    }
}

/// Our own blocks of [`BIG`] bytes and more alive now: where each is (0:
/// none) and its bytes. The memory map lists the process's big allocations
/// by size without saying whose they are (run 65: one of 544 MB, one of
/// 401 MB, two of 174 MB, two of 115 MB); the sizes here say which of them
/// are ours.
static BIG_AT: [std::sync::atomic::AtomicUsize; 64] = [const { std::sync::atomic::AtomicUsize::new(0) }; 64];
static BIG_BYTES: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];
const BIG: usize = 32 << 20;

/// A block of [`BIG`] bytes or more was made at `at`, or released there.
fn big(at: *mut u8, size: usize, made: bool) {
    if size < BIG {
        return;
    }
    for (place, bytes) in BIG_AT.iter().zip(&BIG_BYTES) {
        if made {
            if place.compare_exchange(0, at as usize, Relaxed, Relaxed).is_ok() {
                bytes.store(size as u64, Relaxed);
                return;
            }
        } else if place.load(Relaxed) == at as usize {
            bytes.store(0, Relaxed);
            place.store(0, Relaxed);
            return;
        }
    }
}

/// The sizes of our own big blocks alive, largest first, in MB.
fn big_blocks() -> String {
    let mut sizes: Vec<u64> = BIG_BYTES.iter().map(|b| b.load(Relaxed)).filter(|&b| b != 0).collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let text: Vec<String> = sizes.iter().map(|b| format!("{:.2}", *b as f64 / (1 << 20) as f64)).collect();
    if text.is_empty() { "none".into() } else { text.join(", ") }
}

/// The system's allocator with every block counted in [`OWN`] (two atomic
/// additions per allocation and per release: diagnostics builds only).
struct Counting;

// SAFETY: every call goes to the system's allocator unchanged; only
// counters are kept beside it.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { std::alloc::System.alloc(layout) };
        if !at.is_null() {
            own(layout.size(), true);
            big(at, layout.size(), true);
        }
        at
    }

    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { std::alloc::System.alloc_zeroed(layout) };
        if !at.is_null() {
            own(layout.size(), true);
            big(at, layout.size(), true);
        }
        at
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: std::alloc::Layout) {
        own(layout.size(), false);
        big(at, layout.size(), false);
        // SAFETY: the caller's contract, passed on.
        unsafe { std::alloc::System.dealloc(at, layout) };
    }

    unsafe fn realloc(&self, at: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let moved = unsafe { std::alloc::System.realloc(at, layout, size) };
        if !moved.is_null() {
            own(layout.size(), false);
            own(size, true);
            big(at, layout.size(), false);
            big(moved, size, true);
        }
        moved
    }
}

#[global_allocator]
static HEAP: Counting = Counting;

#[cfg(test)]
mod command_tests {
    /// Commands are summed by pipeline and first word; those without a
    /// pipeline by their first two words.
    #[test]
    fn commands_are_named_by_their_pipeline() {
        use super::command_key;
        assert_eq!(
            command_key("dispatch 182x1x1 [compute 24f989b98dcb03f0] | 24f989b98dcb03f0: u4=0xa6b080 [heap 341380: x]"),
            "dispatch [compute 24f989b98dcb03f0]"
        );
        assert_eq!(
            command_key("indirect kind 10 max 1 at 0xd9358fce0 [mesh 0750cb2d975c7563, pixel 085d374c5a795549] | t"),
            "indirect [mesh 0750cb2d975c7563, pixel 085d374c5a795549]"
        );
        assert_eq!(command_key("texture upload 0x271b61c28b0 (2048x2048x1 f99 mips 10) sub 0"), "texture upload");
        assert_eq!(command_key("alias copy of 0x26f66aca780 into 0x26fbdc93890"), "alias copy");
    }
}

#[cfg(test)]
mod own_tests {
    use super::{block_class, category_text, owned};
    use std::sync::atomic::Ordering::Relaxed;

    #[test]
    fn the_category_line_formats_megabytes() {
        let fields = [("first", 1u64 << 20), ("zero", 0), ("last", 5u64 << 20)];
        assert_eq!(
            category_text(&fields),
            "first 1 MB, zero 0 MB, last 5 MB"
        );
        assert_eq!(fields[0].0, "first");
    }

    #[test]
    fn blocks_count_in_their_size_class() {
        assert_eq!(block_class(0), 0);
        assert_eq!(block_class(4095), 0);
        assert_eq!(block_class(4096), 1);
        assert_eq!(block_class(65535), 1);
        assert_eq!(block_class(65536), 2);
        assert_eq!(block_class((1 << 20) - 1), 2);
        assert_eq!(block_class(1 << 20), 3);
    }

    /// A block of 32 MiB or more is listed by its size while it lives.
    #[test]
    fn big_blocks_are_listed_while_they_live() {
        let size = (48usize << 20) + 4096;
        let listed = |at: usize| {
            super::BIG_AT
                .iter()
                .zip(&super::BIG_BYTES)
                .any(|(place, bytes)| place.load(Relaxed) == at && bytes.load(Relaxed) == size as u64)
        };
        let block = vec![0u8; size];
        let at = block.as_ptr() as usize;
        assert!(listed(at));
        assert!(super::big_blocks().contains("48.00"));
        drop(block);
        assert!(!listed(at));
    }

    /// A big block shows in the counters while it lives (other tests
    /// allocate small blocks meanwhile: only the big class is looked at,
    /// and only for at least this block).
    #[test]
    fn a_block_is_counted_while_it_lives() {
        let block = vec![1u8; 8 << 20];
        assert!(owned(3) >= 8 << 20);
        assert!(owned(7) >= 1);
        drop(block);
        assert!(owned(7) < u64::MAX / 2, "no count below zero");
    }
}

/// The process's memory in bytes: in physical memory, and committed
/// (private bytes).
pub(crate) fn process_memory() -> (u64, u64) {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: our own process and a sized structure.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (c.WorkingSetSize as u64, c.PagefileUsage as u64)
}

/// The PC's memory in bytes: physical memory free, and what is left to
/// commit.
fn system_memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullAvailPhys, m.ullAvailPageFile)
}

/// Every how many memory lines (one each 5 s) the address space is walked
/// for the memory map line ([`log_memory_map`]): `VICTORY_MEMORY_MAP=<n>`,
/// 60 if unset (about every 5 minutes; 6 before), `0` leaves the walk out.
/// (This module is in diagnostics builds only.)
///
/// The walk asks Windows about every region, 250,000 of them in a street
/// (0.9 s), and its questions hold the process's memory map: the submitting
/// thread's write-watch askings and the title's faults wait meanwhile (run
/// lane2-0: two askings of 11 and 13 ms, each ending with one of the walk's
/// questions).
fn memory_map() -> u64 {
    static EVERY: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *EVERY.get_or_init(|| match std::env::var("VICTORY_MEMORY_MAP") {
        Ok(v) => v.trim().parse().unwrap_or(60),
        Err(_) => 60,
    })
}

/// Whether to print the optional one-line category summary. Off by default.
fn memory_categories() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VICTORY_MEMORY_CATEGORIES"))
}

/// Asks which of the pages in `asked` (address, answer) are in physical
/// memory and adds the bytes each stands for (kind, bytes) to its kind.
fn in_memory(asked: &mut Vec<[usize; 2]>, stands: &mut Vec<(usize, u64)>, present: &mut [u64; 10]) {
    use windows_sys::Win32::System::ProcessStatus::K32QueryWorkingSetEx;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: our own process; `asked` holds that many entries of two
    // words each, as the call fills them in.
    let ok = unsafe {
        K32QueryWorkingSetEx(GetCurrentProcess(), asked.as_mut_ptr().cast(), (asked.len() * 16) as u32)
    } != 0;
    if ok {
        for (a, &(kind, bytes)) in asked.iter().zip(stands.iter()) {
            // Bit 0 of the answer: the page is in the process's memory.
            if a[1] & 1 != 0 {
                present[kind] += bytes;
            }
        }
    }
    asked.clear();
    stands.clear();
}

/// The memory map's kind ([`log_memory_map`], an index into its `KINDS`) of
/// a committed region whose allocation starts at `base` and spans `whole`
/// bytes (reserved parts included), of type `ty` (`MEM_IMAGE`, `MEM_MAPPED`
/// or `MEM_PRIVATE`) and protection `protect`.
fn region_kind(base: usize, whole: usize, ty: u32, protect: u32) -> usize {
    use windows_sys::Win32::System::Memory::{MEM_IMAGE, MEM_MAPPED, PAGE_WRITECOMBINE};
    /// Console addresses lie below this.
    const HOST: usize = 1 << 40;
    let console = base < HOST;
    if ty == MEM_IMAGE {
        9
    } else if ty == MEM_MAPPED {
        match (console, whole >= 1 << 30) {
            (false, _) => 8,
            (true, true) => 2,
            (true, false) => 1,
        }
    } else if console {
        0
    } else if protect & PAGE_WRITECOMBINE != 0 {
        // Before the sizes: list scratch chunks and other upload buffers
        // are 4 MiB like the windows of title memory.
        5
    } else if whole == 0xfd_0000 {
        3
    } else if whole == 4 << 20 {
        4
    } else if whole >= 1 << 20 {
        6
    } else {
        7
    }
}

#[cfg(test)]
mod map_tests {
    use super::region_kind;
    use windows_sys::Win32::System::Memory::{
        MEM_IMAGE, MEM_MAPPED, MEM_PRIVATE, PAGE_READWRITE, PAGE_WRITECOMBINE,
    };

    /// A host address (above 1 TiB) and a console one.
    const HOST: usize = 0x200_0000_0000;
    const CONSOLE: usize = 0xd_0000_0000;
    /// Write-back and write-combined protections.
    const WB: u32 = PAGE_READWRITE;
    const WC: u32 = PAGE_READWRITE | PAGE_WRITECOMBINE;

    /// List scratch chunks and other upload buffers are 4 MiB like the
    /// windows of title memory, but mapped write-combined: they count as
    /// write-combined, not as windows.
    #[test]
    fn a_write_combined_4_mib_allocation_is_not_a_window() {
        assert_eq!(region_kind(HOST, 4 << 20, MEM_PRIVATE, WC), 5);
        assert_eq!(region_kind(HOST, 4 << 20, MEM_PRIVATE, WB), 4);
    }

    #[test]
    fn every_other_kind_keeps_its_test() {
        assert_eq!(region_kind(HOST, 4 << 20, MEM_IMAGE, WB), 9);
        assert_eq!(region_kind(HOST, 1 << 30, MEM_MAPPED, WB), 8);
        assert_eq!(region_kind(CONSOLE, 1 << 30, MEM_MAPPED, WB), 2);
        assert_eq!(region_kind(CONSOLE, 64 << 10, MEM_MAPPED, WB), 1);
        assert_eq!(region_kind(CONSOLE, 4 << 20, MEM_PRIVATE, WC), 0);
        assert_eq!(region_kind(HOST, 0xfd_0000, MEM_PRIVATE, WB), 3);
        assert_eq!(region_kind(HOST, 8 << 20, MEM_PRIVATE, WC), 5);
        assert_eq!(region_kind(HOST, 8 << 20, MEM_PRIVATE, WB), 6);
        assert_eq!(region_kind(HOST, 64 << 10, MEM_PRIVATE, WB), 7);
    }
}

/// Logs what the process has committed by kind, from a walk of its address
/// space, and how much of each kind is in physical memory (one page in
/// sixteen is asked about). The kinds tell the title's own memory from
/// ours: the title's heaps and page views lie at console addresses (below
/// 1 TiB), everything the host allocates lies far above. Run 30, seen
/// from outside at 18.0 GB private: 4.6 GB the title's heaps, 2.6 GB in
/// 162 segments of the process heap, 2.7 GB in 707 allocations of 4 MiB
/// (windows of title memory), 0.46 GB the pipeline library's file; mapped
/// and so not private: 6.2 GB the title's page pool, 2.0 GB the driver's
/// shader cache file.
/// shortcut: the walk takes about 0.6 s on a thread of its own, and a
/// query of a region of gigabytes holds up other threads' memory calls
/// for its length (89 ms for the 6.2 GB pool), so it runs with every
/// sixth memory line only.
fn log_memory_map() {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_FREE, MEMORY_BASIC_INFORMATION, VirtualQuery,
    };
    const KINDS: [&str; 10] = [
        "the title's heaps (private, console addresses)",
        "views of the title's pages (mapped, console addresses)",
        "the title's page pool (mapped, 1 GB and more)",
        "process heap segments (private, 15.8 MB each)",
        "windows of title memory and other 4 MiB allocations (write-back)",
        "write-combined (upload buffers: list scratch chunks and others)",
        "other private allocations of 1 MB and more",
        "other private allocations under 1 MB",
        "files and other mappings at host addresses",
        "programs and libraries",
    ];
    /// One page asked about stands for this much.
    const STEP: usize = 64 << 10;
    let started = std::time::Instant::now();
    // Allocation, start, bytes, committed, type, protection.
    type Region = (usize, usize, usize, bool, u32, u32);
    let mut regions: Vec<Region> = Vec::new();
    let mut at = 0usize;
    loop {
        // SAFETY: plain data filled in by the query.
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        if unsafe { VirtualQuery(at as *const _, &mut m, size_of_val(&m)) } == 0 {
            break;
        }
        if m.State != MEM_FREE {
            regions.push((
                m.AllocationBase as usize,
                m.BaseAddress as usize,
                m.RegionSize,
                m.State == MEM_COMMIT,
                m.Type,
                m.Protect,
            ));
        }
        let next = (m.BaseAddress as usize).saturating_add(m.RegionSize);
        if next <= at {
            break;
        }
        at = next;
    }
    // Each allocation's whole size, reserved parts included.
    let mut whole: HashMap<usize, usize> = HashMap::new();
    for r in &regions {
        *whole.entry(r.0).or_default() += r.2;
    }
    let kind =
        |r: &Region| -> usize { region_kind(r.0, whole.get(&r.0).copied().unwrap_or(0), r.4, r.5) };
    let mut committed = [0u64; 10];
    let mut present = [0u64; 10];
    let mut asked: Vec<[usize; 2]> = Vec::with_capacity(4096);
    let mut stands: Vec<(usize, u64)> = Vec::with_capacity(4096);
    for r in regions.iter().filter(|r| r.3) {
        let k = kind(r);
        committed[k] += r.2 as u64;
        let mut offset = 0;
        while offset < r.2 {
            asked.push([r.1 + offset, 0]);
            stands.push((k, STEP.min(r.2 - offset) as u64));
            if asked.len() == 4096 {
                in_memory(&mut asked, &mut stands, &mut present);
            }
            offset += STEP;
        }
    }
    if !asked.is_empty() {
        in_memory(&mut asked, &mut stands, &mut present);
    }
    let text: Vec<String> = (0..KINDS.len())
        .filter(|&k| committed[k] > 0)
        .map(|k| format!("{} {} MB ({} MB in memory)", KINDS[k], committed[k] >> 20, present[k] >> 20))
        .collect();
    tracing::info!(
        "memory map ({} regions, {} ms): {}",
        regions.len(),
        started.elapsed().as_millis(),
        text.join("; ")
    );
    // The private allocations the kinds above leave as "other" (and the
    // write-combined ones), grouped by their size: the sizes name their
    // owners (the pipeline library's file to the byte, a snapshot buffer
    // of a title heap's size, the driver's blocks). Committed bytes by
    // allocation first, then allocations by (kind, whole size).
    let mut by_allocation: HashMap<usize, (usize, u64)> = HashMap::new();
    for r in regions.iter().filter(|r| r.3) {
        let k = kind(r);
        if k == 5 || k == 6 {
            by_allocation.entry(r.0).or_insert((k, 0)).1 += r.2 as u64;
        }
    }
    let mut groups: HashMap<(usize, usize), (u64, u64)> = HashMap::new();
    for (base, &(k, bytes)) in &by_allocation {
        let group = groups.entry((k, whole.get(base).copied().unwrap_or(0))).or_default();
        group.0 += 1;
        group.1 += bytes;
    }
    let mut groups: Vec<((usize, usize), (u64, u64))> = groups.into_iter().collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.1.1));
    let biggest: Vec<String> = groups
        .iter()
        .take(20)
        .map(|&((k, size), (n, bytes))| {
            format!(
                "{n} of {:.2} MB{}: {} MB",
                size as f64 / (1 << 20) as f64,
                if k == 5 { " write-combined" } else { "" },
                bytes >> 20
            )
        })
        .collect();
    tracing::info!(
        "memory map, other private allocations by size, the {} biggest groups of {} (committed): {}",
        biggest.len(),
        groups.len(),
        biggest.join("; ")
    );
}

/// The memory line of host lists: how many are where (`at`, by
/// [`crate::host::Where`]), the sum of each alive list's most calls in one
/// recording (`calls`), and, since the last line (`recent`), recordings,
/// their calls, and the most in one; then the lists the sweep destroyed
/// since the start (`swept`, `crate::list::SWEPT`): how many, the sum of
/// their most calls, and the bytes of scratch they kept; then the lists
/// open now and, of them, those with nothing recorded since they were
/// opened (`open`, `crate::host::rec::OPEN`); where host lists share
/// allocators (by default where little RAM limits the budgets,
/// `VICTORY_SHARED_ALLOCATORS`), those allocators (`shared`,
/// `crate::host::shared_allocator_counts`): alive, open, filling, full and
/// free.
/// The end of the `memory, more:` line: committed resources whose memory
/// from the title's allocator was zeroed on the CPU since the start
/// (`crate::resource::ZEROED`): how many and their MB in heaps for the GPU
/// alone, then in the others.
fn zeroed_text(zeroed: [u64; 4]) -> String {
    let [gpu, gpu_bytes, others, others_bytes] = zeroed;
    format!(
        "; committed resources zeroed on the CPU since the start: {gpu} in heaps for the GPU \
         alone {} MB, {others} in others {} MB",
        gpu_bytes >> 20,
        others_bytes >> 20
    )
}

fn host_lists_text(
    at: &[u64],
    calls: u64,
    recent: [u64; 3],
    swept: [u64; 3],
    open: [u64; 2],
    shared: Option<[u64; 5]>,
) -> String {
    let [recordings, recorded, most] = recent;
    let [destroyed, scratch, destroyed_calls] = swept;
    let [open, empty] = open;
    let shared = shared.map_or(String::new(), |[alive, open, filling, full, free]| {
        format!(
            "; allocators the host lists share: {alive} alive: \
             {open} with a list open, {filling} filling (they take the next list), {full} full \
             (they wait for their lists to be let go), {free} free"
        )
    });
    format!(
        "memory, host lists: {} alive: {} idle in the pool, {} parked on title lists, {} in \
         flight, {} buried, {} elsewhere (being recorded, queued, not used yet, the host's own); \
         calls recorded between two resets, standing in for the size of their allocators: {} the \
         sum of each alive list's most; since the last line {} recordings of {} calls, the most \
         {} in one; destroyed by the sweep since the start (idle in the pool for more than 2 s, \
         where little RAM limits the budgets): {} lists, {} calls the sum of their most, {} MB \
         of scratch they kept; open now (made or reset, and not closed since): {} lists, of \
         them {} with nothing recorded since they were opened{}",
        at.iter().sum::<u64>(),
        at[1],
        at[2],
        at[3],
        at[4],
        at[0],
        calls,
        recordings,
        recorded,
        most,
        destroyed,
        destroyed_calls,
        scratch >> 20,
        open,
        empty,
        shared
    )
}

#[cfg(test)]
mod host_lists_tests {
    /// The counts are printed by name, alive being their sum.
    #[test]
    fn the_host_list_line_names_each_count() {
        let text = super::host_lists_text(
            &[5, 1, 2, 3, 4],
            900,
            [6, 70, 30],
            [7, 3 << 20, 400],
            [12, 8],
            None,
        );
        assert_eq!(
            text,
            "memory, host lists: 15 alive: 1 idle in the pool, 2 parked on title lists, 3 in \
             flight, 4 buried, 5 elsewhere (being recorded, queued, not used yet, the host's \
             own); calls recorded between two resets, standing in for the size of their \
             allocators: 900 the sum of each alive list's most; since the last line 6 \
             recordings of 70 calls, the most 30 in one; destroyed by the sweep since the \
             start (idle in the pool for more than 2 s, where little RAM limits the \
             budgets): 7 lists, 400 calls the sum of their most, 3 MB of scratch they kept; \
             open now (made or reset, and not closed since): 12 lists, of them 8 with nothing \
             recorded since they were opened"
        );
    }

    /// The `memory, more:` line ends with the committed resources zeroed on
    /// the CPU: how many and their MB in heaps for the GPU alone, then in
    /// the others.
    #[test]
    fn the_more_line_names_the_committed_resources_zeroed_on_the_cpu() {
        assert_eq!(
            super::zeroed_text([12, 300 << 20, 5, 7 << 20]),
            "; committed resources zeroed on the CPU since the start: 12 in heaps for the GPU \
             alone 300 MB, 5 in others 7 MB"
        );
    }

    /// Where host lists share allocators the line ends with them: alive,
    /// then how many are open, filling, full and free.
    #[test]
    fn the_host_list_line_names_the_shared_allocators_when_they_are_on() {
        let text = super::host_lists_text(
            &[5, 1, 2, 3, 4],
            900,
            [6, 70, 30],
            [7, 3 << 20, 400],
            [12, 8],
            Some([10, 4, 3, 2, 1]),
        );
        assert!(
            text.ends_with(
                "of them 8 with nothing recorded since they were opened; allocators the host \
                 lists share: 10 alive: 4 with a list open, 3 filling (they take the next \
                 list), 2 full (they wait for their lists to be let go), 1 free"
            ),
            "{text}"
        );
    }
}

/// Logs where the memory is: the process and the PC, then what this crate
/// holds by kind (alive now), then the host buffers made since the start.
fn log_memory() {
    use std::sync::atomic::Ordering::Relaxed;
    let mb = |v: u64| v as f64 / (1 << 20) as f64;
    let (working, private) = process_memory();
    let (free, left) = system_memory();
    let copies = crate::shadow::memory();
    let staged = crate::texture::memory();
    let pool = crate::pool::memory();
    let textures = [0, 1].map(|i| crate::resource::HOST_TEXTURES[i].load(Relaxed));
    let made: Vec<u64> = crate::host::MADE.iter().map(|m| m.load(Relaxed)).collect();
    let windows = crate::shadow::windows();
    let stagings = crate::texture::let_go();
    let census = crate::resource::census();
    let kinds: Vec<u64> = crate::resource::KINDS.iter().map(|k| k.load(Relaxed)).collect();
    let card = crate::host::host()
        .and_then(|h| h.video_memory())
        .unwrap_or_default();
    // Everything the system says of the two memory groups, beside the
    // budget and use the lines below print.
    if let Some(h) = crate::host::host() {
        h.log_video_memory("with the memory line");
    }
    // What else holds memory: the map, on a thread of its own, with every
    // sixth line; and what the shader table and the pipeline library keep.
    static LINES: AtomicU64 = AtomicU64::new(0);
    static WALKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let every = memory_map();
    if every > 0 && LINES.fetch_add(1, Relaxed) % every == every - 1 && !WALKING.swap(true, Relaxed) {
        let walk = std::thread::Builder::new().name("victory-memory-map".into()).spawn(|| {
            log_memory_map();
            WALKING.store(false, Relaxed);
        });
        if walk.is_err() {
            WALKING.store(false, Relaxed);
        }
    }
    let kept = crate::pipeline::kept();
    tracing::info!(
        "memory kept beside the lines below: {} shader containers {:.0} MB, {} translations \
         {:.0} MB; the pipeline library's file {:.0} MB (its last save wrote {:.0} MB)",
        kept[0],
        mb(kept[1]),
        kept[2],
        mb(kept[3]),
        mb(kept[4]),
        mb(kept[5]),
    );
    tracing::info!(
        "memory of textures: {} title textures have no host copy yet ({:.0} MB of title memory); \
         host copies the host renders to or writes: {} alive {:.0} MB; host copies the title \
         fills: {} alive {:.0} MB ({} of them placed), {} let go {:.0} MB and {} made again \
         {:.0} MB since the start; {} host copies made in all; passes that made none for lack of \
         room: {}; the card: {:.0} MB in use of a budget of {:.0} MB, {:.0} MB of the PC's memory \
         shared with it in use",
        census[2],
        mb(census[3]),
        census[0],
        mb(census[1]),
        census[4],
        mb(census[5]),
        census[6],
        kinds[2],
        mb(kinds[3]),
        kinds[4],
        mb(kinds[5]),
        kinds[6],
        crate::draw::HEAP_TEXTURES_FULL.load(Relaxed),
        mb(card[1]),
        mb(card[0]),
        mb(card[3]),
    );
    {
        let [textures, staging] = pool;
        tracing::info!("memory in blocks (VICTORY_TEXTURE_POOL=0 turns them off): {textures} MB of textures, {staging} MB of their staging buffers");
    }
    let targets = crate::resource::targets_census();
    tracing::info!(
        "host copies the sweep never lets go: {} the host renders to or writes {:.0} MB ({} of them placed {:.0} MB);          of them {} have title memory that is not mapped now {:.0} MB, {} were not used for 30 s and are held by no          list and no slot {:.0} MB, {} are both {:.0} MB; and {} copies of textures the title fills that the host          copied into {:.0} MB",
        targets[0],
        mb(targets[1]),
        targets[10],
        mb(targets[11]),
        targets[2],
        mb(targets[3]),
        targets[4],
        mb(targets[5]),
        targets[6],
        mb(targets[7]),
        targets[8],
        mb(targets[9]),
    );
    tracing::info!(
        "memory let go since the start: {} windows outside buffers {:.0} MB, {} staging buffers \
         {:.0} MB; of the windows alive, {:.0} MB lie between the lowest and highest address \
         asked for in each",
        windows[0],
        mb(windows[1]),
        stagings[0],
        mb(stagings[1]),
        mb(windows[2]),
    );
    tracing::info!(
        "memory: {:.0} MB private ({:.0} MB of it in memory; the PC has {:.0} MB free and {:.0} MB \
         left to commit); host copies of title memory: {} alive {:.0} MB, of them {} windows \
         outside buffers {:.0} MB; windows outside buffers on the card alone, with no RAM side \
         (not counted in those): {} alive {:.0} MB; title buffers on the card alone, with no RAM \
         side (not counted in those either): {} alive {:.0} MB; snapshot buffers kept: {} \
         reserving {:.0} MB; staging of textures: {} alive {:.0} MB, {} kept by their texture; \
         host textures: {} alive {:.0} MB, {} placed in title memory; made so far: {} upload \
         buffers {:.0} MB, {} shared buffers {:.0} MB, {} card buffers {:.0} MB",
        mb(private),
        mb(working),
        mb(free),
        mb(left),
        copies[0],
        mb(copies[1]),
        copies[2],
        mb(copies[3]),
        copies[6],
        mb(copies[7]),
        copies[8],
        mb(copies[9]),
        copies[4],
        mb(copies[5]),
        staged[0],
        mb(staged[1]),
        staged[2],
        textures[0],
        mb(textures[1]),
        crate::resource::placed_textures(),
        made[0],
        mb(made[1]),
        made[2],
        mb(made[3]),
        made[4],
        mb(made[5]),
    );
    tracing::info!(
        "memory, placed textures: {} of them were asked for again with other filler words in their description          (one resource and host copy each since the filler left the key; VICTORY_PLACED_FILLER=1 keeps it)",
        crate::resource::placed_filler_twins()
    );
    // What the line above leaves open: what is alive of the buffers "made
    // so far", what the windows hold and what holds them, and what our own
    // code has allocated.
    let alive: Vec<u64> = crate::host::ALIVE.iter().map(|a| a.load(Relaxed)).collect();
    let window = crate::shadow::window_use();
    let views = crate::descriptor::views_kept();
    let own: Vec<u64> = (0..8).map(owned).collect();
    tracing::info!(
        "memory, what holds it: {} host lists alive; their scratch memory: {} chunks {:.0} MB, of          them {} chunks {:.0} MB spare ({} taken from the spare ones so far); their other upload          buffers: {} alive {:.0} MB; windows outside buffers (grid {} KiB): {:.0} MB of their          pages ever copied, {} shown by descriptor slots {:.0} MB, {} held by lists or the pass          over the heap {:.0} MB, {} asked for without a length {:.0} MB; buffer views of the heap          whose slot showed another copy than the one brought up to date: {}; distinct views          kept: {} ({} free) {:.0} MB; our own allocations: {:.0} MB in {} blocks (under 4 KiB          {:.0} MB in {}, to 64 KiB {:.0} MB in {}, to 1 MiB {:.0} MB in {}, larger {:.0} MB in {})",
        alive[0],
        alive[1],
        mb(alive[2]),
        alive[3],
        mb(alive[4]),
        alive[5],
        alive[6],
        mb(alive[7]),
        window[7] >> 10,
        mb(window[0]),
        window[1],
        mb(window[2]),
        window[3],
        mb(window[4]),
        window[5],
        mb(window[6]),
        crate::draw::HEAP_VIEWS_ELSEWHERE.load(Relaxed),
        views[0],
        views[1],
        mb(views[2]),
        mb(own[..4].iter().sum()),
        own[4..].iter().sum::<u64>(),
        mb(own[0]),
        own[4],
        mb(own[1]),
        own[5],
        mb(own[2]),
        own[6],
        mb(own[3]),
        own[7],
    );
    // What keeps each window copy from the sweep (`shadow::let_go_idle`): a
    // copy may have several holders, so the kinds overlap.
    {
        let (held, idle_ms, unseen) = crate::shadow::window_holders();
        let n = |kind: [u64; 2]| format!("{} ({:.0} MB)", kind[0], mb(kind[1]));
        let [
            all,
            pass,
            buried,
            flying,
            card,
            elsewhere,
            title,
            ours,
            keeps,
            refs,
            recent,
            free,
            alone,
        ] = held.map(n);
        let mut left_out = Vec::new();
        if unseen.heaps {
            left_out.push(
                "the view heaps (a heap was coming or going: no slots, no heap pass)".to_owned(),
            );
        }
        if unseen.passes > 0 {
            left_out.push(format!(
                "the heap pass of {} heaps (running)",
                unseen.passes
            ));
        }
        if unseen.line {
            left_out.push("the line of flights (busy: no buried or flying lists)".to_owned());
        }
        if unseen.lists > 0 {
            left_out.push(format!(
                "{} lists in the line (being recorded into)",
                unseen.lists
            ));
        }
        let left_out = if left_out.is_empty() {
            String::new()
        } else {
            format!("; left out: {}", left_out.join(", "))
        };
        tracing::info!(
            "memory, window holders: of {all} windows outside buffers, clones are held by the heap buffer \
             pass: {pass}, buried lists: {buried}, lists of flights in the line: {flying}, the card's plans \
             and steps: {card}, elsewhere (lists being recorded or queued, their root views): {elsewhere}; \
             their buffers are kept by slots of the title's heap: {title}, our dynamic slots: {ours}, lists \
             in the line: {keeps}, other references (retired, per-thread views): {refs}; asked for within \
             {idle_ms} ms or {} frames: {recent}; free to go: {free}; held by the heap pass and the title's \
             slots alone: {alone}{left_out}",
            crate::shadow::IDLE_FRAMES,
        );
    }
    // Host lists by where they are, and what they recorded (their
    // allocators keep the memory of their largest recording); those open,
    // each holding its allocator.
    let at: Vec<u64> = crate::host::WHERE.iter().map(|w| w.load(Relaxed)).collect();
    let calls = crate::host::CALLS[0].load(Relaxed);
    let recent = [1, 2, 3].map(|i| crate::host::CALLS[i].swap(0, Relaxed));
    let swept = crate::list::SWEPT.each_ref().map(|s| s.load(Relaxed));
    let open = crate::host::rec::OPEN.each_ref().map(|o| o.load(Relaxed));
    let shared = crate::host::shared_allocator_counts();
    tracing::info!(
        "{}",
        host_lists_text(&at, calls, recent, swept, open, shared)
    );
    // Round 2: what the view table still holds and what goes around it,
    // what host lists cost, the card's share that is the layer's own or
    // the title's no more, and which big blocks are ours.
    let lists: Vec<u64> = crate::host::LISTS.iter().map(|l| l.load(Relaxed)).collect();
    tracing::info!(
        "memory, more: views named whole in their records since the start: {} constant buffer \
         views, {} views of placed memory; of the view table's entries {} are constant buffer \
         views and {} views of placed memory; shapes of placed views kept: {}; host lists: {} \
         made by the host, {} preludes made for them, private bytes grew {:.0} MB while \
         lists were made; twins of depth textures: {:.0} MB; host copies of \
         placed textures whose title memory is not mapped any more (estimate): {:.0} MB, of \
         them still shown by a descriptor slot {:.0} MB; the pipeline library's mapped file \
         let go from memory so far: {:.0} MB; our own blocks of 32 MB and more, in MB: {}{}",
        views[6],
        views[7],
        views[3],
        views[4],
        views[5],
        lists[0],
        lists[1],
        lists[2] as i64 as f64 / (1 << 20) as f64,
        mb(census[7]),
        mb(census[8]),
        mb(census[9]),
        mb(kept[6]),
        big_blocks(),
        zeroed_text(crate::resource::ZEROED.each_ref().map(|z| z.load(Relaxed))),
    );
    // Round 3: whether windows hold the same memory more than once (they
    // can, once they are cut finer than 4 MiB), and how many host lists
    // the title made and never used.
    tracing::info!(
        "memory, windows: the {:.0} MB of windows lie over {:.0} MB of title memory (the rest is \
         memory that is in more than one window, and is copied once for each); host lists never \
         reset since they were made: {}",
        mb(copies[3]),
        mb(crate::shadow::window_cover()),
        lists[3],
    );
    if memory_categories() {
        let fields: &[(&str, u64)] = &[
            ("working set", working),
            ("private total", private),
            ("free physical", free),
            ("commit headroom", left),
            ("host lists alive", alive[0]),
            ("lists never reset", lists[3]),
            ("list scratch live", alive[2]),
            ("list scratch spare", alive[4]),
            ("list other uploads", alive[7]),
            ("private growth making lists", lists[2]),
            ("title window copies", copies[1]),
            ("window pages copied", window[0]),
            ("window held by lists", window[4]),
            ("window without a length", window[6]),
            ("texture host copies", census[1]),
            ("texture title-fill copies", census[5]),
            ("texture pool", pool[0] << 20),
            ("staging pool", pool[1] << 20),
            ("live texture staging", staged[1]),
            ("descriptor views", views[2]),
            ("shader containers", kept[1]),
            ("translations", kept[3]),
            ("pipeline library file", kept[4]),
            ("our rust heap", own[..4].iter().sum()),
            ("made upload buffers so far", made[1]),
            ("made shared buffers so far", made[3]),
            ("made card buffers so far", made[5]),
        ];
        tracing::info!(
            "memory by category (VICTORY_MEMORY_CATEGORIES=1, approximate and overlapping, not a sum): {}",
            category_text(fields)
        );
    }
}

// The pressure trace: one `memory, pressure:` line every 250 ms, on a
// thread of its own. The memory lines above come with the frame-rate line,
// every ~5.1 s, and one was missing in each loading burst (runs 10-12): no
// run could say which producer grew first, nor when a band changed. The
// trace reads relaxed atomics and Windows' instant queries only, and takes
// no lock of ours (the window holders' line takes slot locks).

/// What the producers of the loading burst made, for the pressure trace:
/// "so far" counters only grow, and the trace prints their difference over
/// the interval; "now" counters go up and down with what is alive. Each is
/// bumped where its producer makes its bytes. The rest of the trace's
/// figures are counters kept for the memory lines (`host::MADE`,
/// `host::ALIVE`, `resource::HOST_TEXTURES`, `shadow::LIVE`,
/// `draw::HEAP_TEXTURE_BYTES`, `pipeline::making`).
///
/// DirectStorage: bytes of title memory its requests filled so far, and its
/// requests running now (a worker took them and has not finished).
static STREAM_FILLED_SO_FAR: AtomicU64 = AtomicU64::new(0);
static STREAM_RUNNING_NOW: AtomicU64 = AtomicU64::new(0);
/// Host pipelines the workers made so far, and those queued so far, by
/// [`PIPELINE_KINDS`].
static PIPELINES_MADE_SO_FAR: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static PIPELINES_QUEUED_SO_FAR: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Bytes host textures were made with so far (`resource::HostTexture`).
static HOST_TEXTURE_BYTES_SO_FAR: AtomicU64 = AtomicU64::new(0);
/// Bytes of the PC's memory taken for new host copies of title buffers and
/// windows so far (`shadow::took`).
static COPY_BYTES_SO_FAR: AtomicU64 = AtomicU64::new(0);
/// The RAM band each of its two readers chose last ([`BandReader`]): 0
/// before it sampled one, else [`band_code`].
static BANDS_NOW: [std::sync::atomic::AtomicU8; 2] =
    [const { std::sync::atomic::AtomicU8::new(0) }; 2];

/// The kinds of host pipelines on the pressure trace, by the queue a worker
/// takes them from (`pipeline::make`), in the order of its counters.
pub(crate) const PIPELINE_KINDS: [&str; 4] = ["requested", "early", "slow", "screen"];

/// A DirectStorage worker takes a request (through `crate::stream_request_started`).
pub(crate) fn stream_started() {
    STREAM_RUNNING_NOW.fetch_add(1, Relaxed);
}

/// A DirectStorage worker is done with a request that filled `bytes` of
/// title memory (through `crate::stream_request_finished`).
pub(crate) fn stream_finished(bytes: u64) {
    STREAM_FILLED_SO_FAR.fetch_add(bytes, Relaxed);
    // (Never below zero, should a finish come without its start.)
    let _ = STREAM_RUNNING_NOW.fetch_update(Relaxed, Relaxed, |n| Some(n.saturating_sub(1)));
}

/// A host pipeline of kind `kind` ([`PIPELINE_KINDS`]) is queued.
pub(crate) fn pipeline_queued(kind: usize) {
    PIPELINES_QUEUED_SO_FAR[kind.min(3)].fetch_add(1, Relaxed);
}

/// A worker made a host pipeline of kind `kind` ([`PIPELINE_KINDS`]).
pub(crate) fn pipeline_made(kind: usize) {
    PIPELINES_MADE_SO_FAR[kind.min(3)].fetch_add(1, Relaxed);
}

/// A host texture of `bytes` is made.
pub(crate) fn host_texture_made(bytes: u64) {
    HOST_TEXTURE_BYTES_SO_FAR.fetch_add(bytes, Relaxed);
}

/// `bytes` of the PC's memory are taken for a new host copy of title memory.
pub(crate) fn copy_made(bytes: u64) {
    COPY_BYTES_SO_FAR.fetch_add(bytes, Relaxed);
}

/// The two readers that keep a RAM band of their own.
#[derive(Clone, Copy)]
pub(crate) enum BandReader {
    /// The heap buffer pass's copy budget (`draw::pass_band`).
    HeapPass = 0,
    /// The sweep of idle windows (`shadow::let_go_idle`).
    WindowSweep = 1,
}

/// `reader` chose `band`: kept for the pressure trace.
pub(crate) fn band_seen(reader: BandReader, band: crate::host::RamBand) {
    BANDS_NOW[reader as usize].store(band_code(Some(band)), Relaxed);
}

/// A band as [`BANDS_NOW`] keeps it, and back.
fn band_code(band: Option<crate::host::RamBand>) -> u8 {
    use crate::host::RamBand;
    match band {
        None => 0,
        Some(RamBand::Calm) => 1,
        Some(RamBand::Watch) => 2,
        Some(RamBand::High) => 3,
    }
}

fn band_of(code: u8) -> Option<crate::host::RamBand> {
    use crate::host::RamBand;
    match code {
        1 => Some(RamBand::Calm),
        2 => Some(RamBand::Watch),
        3 => Some(RamBand::High),
        _ => None,
    }
}

/// One look of the pressure trace: the PC's memory, the process's, the
/// card's, both RAM bands, and the producers' counters ("so far" ones only
/// grow; "now" ones are what is alive), in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pressure {
    /// Milliseconds since the trace began.
    at_ms: u64,
    /// The PC: physical memory free, and what is left to commit.
    free: u64,
    left: u64,
    /// The process: in physical memory (the working set), and private.
    working: u64,
    private: u64,
    /// The process's page faults so far (Windows counts them in 32 bits).
    faults: u32,
    /// The card's own memory (budget, in use), then the PC's shared with it
    /// (budget, in use); `None` before the device is made.
    card: Option<[u64; 4]>,
    /// The heap buffer pass's band and the window sweep's; `None` before it
    /// sampled one.
    bands: [Option<crate::host::RamBand>; 2],
    /// The process band (`crate::pace`); `None` where it is not kept, or
    /// before its first sample.
    pace: Option<crate::pace::Band>,
    /// The GPU heartbeat (`crate::host::heartbeat`): the last latency and
    /// the largest since the last look, in µs; `None` when none runs.
    heartbeat: Option<(u64, u64)>,
    /// DirectStorage: filled so far, requests running now.
    stream_filled: u64,
    stream_running: u64,
    /// Host pipelines made and queued so far, by [`PIPELINE_KINDS`]; waiting now.
    pipelines_made: [u64; 4],
    pipelines_queued: [u64; 4],
    pipelines_waiting: u64,
    /// Textures picked by index: bytes staged so far.
    picked_staged: u64,
    /// Host textures: bytes made so far, alive now.
    host_texture_bytes: u64,
    host_textures_alive: u64,
    /// Host copies of title buffers and windows: bytes made so far, alive now.
    copy_bytes: u64,
    copies_alive: u64,
    /// Upload buffers: bytes made so far; alive now, of host lists' scratch
    /// chunks (kept spare ones too) and of their other upload buffers.
    upload_bytes: u64,
    scratch_alive: u64,
    uploads_alive: u64,
    /// Host lists alive now.
    lists_alive: u64,
}

/// The pressure trace's line for the interval from `previous` to `now`.
fn pressure_line(previous: &Pressure, now: &Pressure) -> String {
    let mb = |bytes: u64| bytes >> 20;
    let made = |so_far: fn(&Pressure) -> u64| mb(so_far(now).saturating_sub(so_far(previous)));
    let kinds = |so_far: fn(&Pressure) -> [u64; 4]| {
        let counts: Vec<String> = (0..4)
            .map(|k| {
                format!(
                    "{} {}",
                    so_far(now)[k].saturating_sub(so_far(previous)[k]),
                    PIPELINE_KINDS[k]
                )
            })
            .collect();
        counts.join(", ")
    };
    let band = |band: Option<crate::host::RamBand>| {
        band.map_or("unsampled".to_owned(), |b| format!("{b:?}"))
    };
    let pace = now
        .pace
        .map_or("unsampled".to_owned(), |b| format!("{b:?}"));
    let heartbeat = match now.heartbeat {
        Some((last, largest)) => format!(
            "GPU heartbeat: last {:.1} ms, largest {:.1} ms",
            last as f64 / 1000.0,
            largest as f64 / 1000.0
        ),
        None => "GPU heartbeat: none".to_owned(),
    };
    let card = match now.card {
        Some([budget, used, shared_budget, shared]) => format!(
            "the card: {} MB in use of a budget of {} MB, the PC's shared with it: {} MB in use of a \
             budget of {} MB",
            mb(used),
            mb(budget),
            mb(shared),
            mb(shared_budget)
        ),
        None => "the card: no device yet".to_owned(),
    };
    format!(
        "memory, pressure: {} ms since the last look; the PC: {} MB free, {} MB left to commit; the \
         process: {} MB private, {} MB in memory, {} page faults; {card}; RAM bands: process {pace}, \
         heap buffer pass {}, window sweep {}; {heartbeat}; made in the interval: DirectStorage \
         filled {} MB ({} requests running \
         now); host pipelines made: {}; queued: {} ({} waiting now); textures picked by index: {} MB \
         staged; host textures: {} MB ({} MB alive); window and buffer copies: {} MB ({} MB alive); \
         upload buffers: {} MB (alive: {} MB of list scratch, {} MB of other list uploads); {} host \
         lists alive",
        now.at_ms.saturating_sub(previous.at_ms),
        mb(now.free),
        mb(now.left),
        mb(now.private),
        mb(now.working),
        now.faults.wrapping_sub(previous.faults),
        band(now.bands[0]),
        band(now.bands[1]),
        made(|p| p.stream_filled),
        now.stream_running,
        kinds(|p| p.pipelines_made),
        kinds(|p| p.pipelines_queued),
        now.pipelines_waiting,
        made(|p| p.picked_staged),
        made(|p| p.host_texture_bytes),
        mb(now.host_textures_alive),
        made(|p| p.copy_bytes),
        mb(now.copies_alive),
        made(|p| p.upload_bytes),
        mb(now.scratch_alive),
        mb(now.uploads_alive),
        now.lists_alive,
    )
}

/// A look now, `began` being when the trace began. Atomics and Windows'
/// instant queries only: the device if it is made already (never made
/// here), and the card's memory without [`crate::host::Host::video_memory`]'s
/// note of the last look, which says when the budget moved between two looks
/// of the memory line and the sweep.
fn pressure_now(began: std::time::Instant) -> Pressure {
    use crate::host::{ALIVE, MADE};
    let (working, private, free, left) = crate::host::ram_sample()
        .map_or((0, 0, 0, 0), |(working, private, free, left, _, _)| {
            (working, private, free, left)
        });
    let so_far = |counts: &[AtomicU64; 4]| counts.each_ref().map(|c| c.load(Relaxed));
    Pressure {
        at_ms: began.elapsed().as_millis() as u64,
        free,
        left,
        working,
        private,
        faults: page_faults() as u32,
        card: crate::host::made_host()
            .and_then(|host| host.video_memory_groups())
            .map(|[own, shared]| [own[0], own[1], shared[0], shared[1]]),
        bands: BANDS_NOW.each_ref().map(|b| band_of(b.load(Relaxed))),
        pace: crate::pace::traced_band(),
        heartbeat: crate::host::heartbeat::heartbeat_latency_us(),
        stream_filled: STREAM_FILLED_SO_FAR.load(Relaxed),
        stream_running: STREAM_RUNNING_NOW.load(Relaxed),
        pipelines_made: so_far(&PIPELINES_MADE_SO_FAR),
        pipelines_queued: so_far(&PIPELINES_QUEUED_SO_FAR),
        pipelines_waiting: crate::pipeline::making(),
        picked_staged: crate::draw::HEAP_TEXTURE_BYTES.load(Relaxed),
        host_texture_bytes: HOST_TEXTURE_BYTES_SO_FAR.load(Relaxed),
        host_textures_alive: crate::resource::HOST_TEXTURES[1].load(Relaxed),
        copy_bytes: COPY_BYTES_SO_FAR.load(Relaxed),
        copies_alive: crate::shadow::LIVE[1].load(Relaxed),
        upload_bytes: MADE[1].load(Relaxed),
        scratch_alive: ALIVE[2].load(Relaxed),
        uploads_alive: ALIVE[7].load(Relaxed),
        lists_alive: ALIVE[0].load(Relaxed),
    }
}

/// How often the pressure trace looks, from `VICTORY_PRESSURE_TRACE`
/// (`asked`): unset or not a number, every 250 ms; `0`, never (no thread);
/// a number, every that many milliseconds.
fn trace_period(asked: Option<&str>) -> Option<std::time::Duration> {
    match asked.map(|v| v.trim().parse::<u64>()) {
        Some(Ok(0)) => None,
        Some(Ok(ms)) => Some(std::time::Duration::from_millis(ms)),
        None | Some(Err(_)) => Some(std::time::Duration::from_millis(250)),
    }
}

/// Starts the pressure trace's thread, looking every `period`, if there is
/// one; whether a thread started.
fn spawn_trace(period: Option<std::time::Duration>) -> bool {
    let Some(period) = period else {
        return false;
    };
    std::thread::Builder::new()
        .name("victory-pressure-trace".into())
        .spawn(move || {
            tracing::info!(
                period_ms = period.as_millis() as u64,
                "pressure trace: one line a period (VICTORY_PRESSURE_TRACE=0 turns it off, =<ms> sets the period)"
            );
            let began = std::time::Instant::now();
            let mut last = pressure_now(began);
            loop {
                std::thread::sleep(period);
                let now = pressure_now(began);
                tracing::info!("{}", pressure_line(&last, &now));
                last = now;
            }
        })
        .is_ok()
}

/// Starts the pressure trace once, at the first submission (with
/// `VICTORY_PRESSURE_TRACE`, [`trace_period`]).
fn start_pressure_trace() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        spawn_trace(trace_period(
            std::env::var("VICTORY_PRESSURE_TRACE").ok().as_deref(),
        ));
    });
}

#[cfg(test)]
mod pressure_tests {
    use super::*;
    use crate::host::RamBand;
    use std::time::Duration;

    const MB: u64 = 1 << 20;

    /// What each producer made in the interval is the difference of its
    /// "so far" counter; what is alive is shown as it is now; the page
    /// faults are those of the interval, across the 32-bit counter's wrap;
    /// both bands are named.
    #[test]
    fn the_pressure_line_gives_the_interval_and_both_bands() {
        let before = Pressure {
            at_ms: 1_000,
            faults: u32::MAX - 9,
            stream_filled: 100 * MB,
            stream_running: 1,
            pipelines_made: [1, 2, 3, 4],
            pipelines_queued: [5, 6, 7, 8],
            picked_staged: 10 * MB,
            host_texture_bytes: 1_000 * MB,
            copy_bytes: 2_000 * MB,
            upload_bytes: 3_000 * MB,
            ..Default::default()
        };
        let after = Pressure {
            at_ms: 1_250,
            free: 512 * MB,
            left: 1_024 * MB,
            working: 9_000 * MB,
            private: 20_000 * MB,
            faults: 20,
            card: Some([12_000 * MB, 3_000 * MB, 7_900 * MB, 4_500 * MB]),
            bands: [Some(RamBand::High), Some(RamBand::Watch)],
            pace: Some(crate::pace::Band::Floor),
            heartbeat: Some((1_500, 612_000)),
            stream_filled: 164 * MB,
            stream_running: 3,
            pipelines_made: [2, 2, 3, 6],
            pipelines_queued: [5, 9, 7, 8],
            pipelines_waiting: 25,
            picked_staged: 42 * MB,
            host_texture_bytes: 1_128 * MB,
            host_textures_alive: 1_028 * MB,
            copy_bytes: 2_064 * MB,
            copies_alive: 1_564 * MB,
            upload_bytes: 3_300 * MB,
            scratch_alive: 256 * MB,
            uploads_alive: 600 * MB,
            lists_alive: 601,
        };
        let line = pressure_line(&before, &after);
        for want in [
            "memory, pressure: 250 ms since the last look",
            "512 MB free, 1024 MB left to commit",
            "20000 MB private, 9000 MB in memory, 30 page faults",
            "the card: 3000 MB in use of a budget of 12000 MB",
            "the PC's shared with it: 4500 MB in use of a budget of 7900 MB",
            "RAM bands: process Floor, heap buffer pass High, window sweep Watch",
            "GPU heartbeat: last 1.5 ms, largest 612.0 ms",
            "DirectStorage filled 64 MB (3 requests running now)",
            "host pipelines made: 1 requested, 0 early, 0 slow, 2 screen",
            "queued: 0 requested, 3 early, 0 slow, 0 screen (25 waiting now)",
            "textures picked by index: 32 MB staged",
            "host textures: 128 MB (1028 MB alive)",
            "window and buffer copies: 64 MB (1564 MB alive)",
            "upload buffers: 300 MB (alive: 256 MB of list scratch, 600 MB of other list uploads)",
            "601 host lists alive",
        ] {
            assert!(line.contains(want), "{want:?} in {line:?}");
        }
    }

    /// Before the device is made and before a reader has sampled its band
    /// (where little RAM does not limit the budgets they never do), the line
    /// says so instead of showing zeros or a band.
    #[test]
    fn the_pressure_line_names_what_is_not_there_yet() {
        let line = pressure_line(&Pressure::default(), &Pressure::default());
        assert!(line.contains("the card: no device yet"), "{line:?}");
        assert!(
            line.contains("process unsampled, heap buffer pass unsampled, window sweep unsampled"),
            "{line:?}"
        );
        assert!(line.contains("GPU heartbeat: none"), "{line:?}");
    }

    /// `VICTORY_PRESSURE_TRACE=0`: no trace and no thread.
    #[test]
    fn the_switch_at_0_starts_no_trace() {
        assert_eq!(trace_period(Some("0")), None);
        assert!(!spawn_trace(trace_period(Some("0"))));
    }

    /// Unset (or not a number): every 250 ms; a number: that many ms.
    #[test]
    fn the_switch_sets_the_period() {
        assert_eq!(trace_period(None), Some(Duration::from_millis(250)));
        assert_eq!(trace_period(Some("100")), Some(Duration::from_millis(100)));
        assert_eq!(trace_period(Some(" 40 ")), Some(Duration::from_millis(40)));
        assert_eq!(trace_period(Some("fast")), Some(Duration::from_millis(250)));
    }

    /// A look reads each producer's counter where it is bumped, also
    /// DirectStorage's through the crate's public functions, and keeps a
    /// band as it was chosen. (Other tests bump some of them too: at least.)
    #[test]
    fn a_look_reads_the_producers_counters() {
        let began = std::time::Instant::now();
        let before = pressure_now(began);
        crate::stream_request_started();
        let running = pressure_now(began).stream_running;
        crate::stream_request_finished(3 * MB);
        pipeline_queued(1);
        pipeline_made(2);
        host_texture_made(5 * MB);
        copy_made(7 * MB);
        let after = pressure_now(began);
        assert!(running > before.stream_running, "{running} {before:?}");
        assert!(after.stream_filled >= before.stream_filled + 3 * MB);
        assert!(after.pipelines_queued[1] > before.pipelines_queued[1]);
        assert!(after.pipelines_made[2] > before.pipelines_made[2]);
        assert!(after.host_texture_bytes >= before.host_texture_bytes + 5 * MB);
        assert!(after.copy_bytes >= before.copy_bytes + 7 * MB);
        assert!(
            after.private > 0 && after.free > 0 && after.left > 0,
            "{after:?}"
        );
        for band in [
            None,
            Some(RamBand::Calm),
            Some(RamBand::Watch),
            Some(RamBand::High),
        ] {
            assert_eq!(band_of(band_code(band)), band);
        }
    }
}

/// Microseconds since the first call.
fn now_us() -> u64 {
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    EPOCH.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64
}

/// When the last frame was presented and when the last submission returned
/// ([`now_us`]), and whether a list call and a submission followed that
/// present yet.
static PRESENTED_AT: AtomicU64 = AtomicU64::new(0);
static SUBMITTED_AT: AtomicU64 = AtomicU64::new(0);
static RECORDED_SINCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static SUBMITTED_SINCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// What a thread that submits did between its submissions and in them
/// (microseconds; list calls in nanoseconds).
#[derive(Default, Clone, Copy)]
struct Submitter {
    submissions: u64,
    /// From a submission's return to the next one's call: wall time, of it
    /// the thread running (user, kernel), and inside our list calls.
    between: u64,
    between_user: u64,
    between_kernel: u64,
    between_ours: u64,
    /// Waiting for the submission lock; running inside submissions.
    lock: u64,
    inside_user: u64,
    inside_kernel: u64,
}

/// By thread: the submitting threads, and list-call time (nanoseconds,
/// calls) of every recording thread.
static SUBMITTERS: Mutex<Vec<(u32, Submitter)>> = Mutex::new(Vec::new());
static RECORDERS: Mutex<Vec<(u32, u64, u64)>> = Mutex::new(Vec::new());

thread_local! {
    /// This thread's last submission: when it returned ([`now_us`]) and the
    /// thread's processor time then (user, kernel).
    static LEFT: std::cell::Cell<Option<(u64, u64, u64)>> = const { std::cell::Cell::new(None) };
    /// The thread's processor time when its running submission was called.
    static ENTERED: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
    /// List-call nanoseconds of this thread since its last submission.
    static OURS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// List-call time not yet added to `RECORDERS` (nanoseconds, calls).
    static UNSENT: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

/// The calling thread's system id (`GetCurrentThreadId`).
pub(crate) fn thread_id() -> u32 {
    // SAFETY: a plain query.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

/// The calling thread's name (`unnamed` without one: a thread of the
/// runtime or the driver) and its system id, for the lines that say which
/// thread made a call (`Map failed:`, `D3D12 now:`; the 16 GB plan's T17.13).
///
/// The name is the system's thread description, which Rust sets for named
/// threads, not `std::thread::current()`: the debug layer calls back while
/// the process ends, after the thread's local data is gone, where
/// `current()` panics.
pub(crate) fn calling_thread() -> (String, u32) {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadDescription};
    let mut name = std::ptr::null_mut();
    let mut text = String::new();
    // SAFETY: this thread's pseudo handle; the description is the system's,
    // ended by a zero, freed as asked.
    unsafe {
        if GetThreadDescription(GetCurrentThread(), &mut name) >= 0 && !name.is_null() {
            let len = (0..).take_while(|&i| *name.add(i) != 0).count();
            text = String::from_utf16_lossy(std::slice::from_raw_parts(name, len));
            LocalFree(name.cast());
        }
    }
    if text.is_empty() {
        text = "unnamed".into();
    }
    (text, thread_id())
}

fn micros(t: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) / 10
}

/// This thread's processor time so far (user, kernel), in microseconds.
fn thread_times() -> (u64, u64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: our own thread and four valid out pointers.
    unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut exited, &mut kernel, &mut user) };
    (micros(user), micros(kernel))
}

/// The process's processor time so far (user, kernel), in microseconds.
fn process_times() -> (u64, u64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: our own process and four valid out pointers.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    (micros(user), micros(kernel))
}

fn submitter(all: &mut Vec<(u32, Submitter)>, id: u32) -> &mut Submitter {
    let at = match all.iter().position(|s| s.0 == id) {
        Some(at) => at,
        None => {
            all.push((id, Submitter::default()));
            all.len() - 1
        }
    };
    &mut all[at].1
}

/// A list call on this thread that began at `started` has returned.
pub(crate) fn recorded(started: std::time::Instant) {
    let took = started.elapsed();
    let ns = took.as_nanos() as u64;
    crate::timeline::called(took);
    add(C::RecordCalls, 1);
    add(C::RecordNs, ns);
    if !RECORDED_SINCE.load(Relaxed) && !RECORDED_SINCE.swap(true, Relaxed) {
        let began = now_us().saturating_sub(ns / 1000);
        add(C::UntilRecordUs, began.saturating_sub(PRESENTED_AT.load(Relaxed)));
    }
    OURS.with(|o| o.set(o.get() + ns));
    let (unsent, calls) = UNSENT.with(|u| u.get());
    let (unsent, calls) = (unsent + ns, calls + 1);
    // By thread, a couple of milliseconds at a time.
    if unsent < 2_000_000 {
        UNSENT.with(|u| u.set((unsent, calls)));
        return;
    }
    UNSENT.with(|u| u.set((0, 0)));
    let id = thread_id();
    let mut all = RECORDERS.lock().unwrap_or_else(|e| e.into_inner());
    match all.iter_mut().find(|r| r.0 == id) {
        Some(r) => (r.1, r.2) = (r.1 + unsent, r.2 + calls),
        None => all.push((id, unsent, calls)),
    }
}

/// A submission is called on this thread (before it waits for the
/// submission lock).
pub(crate) fn submission_begins() {
    start_pressure_trace();
    let now = now_us();
    INSIDE.fetch_add(1, Relaxed);
    if !SUBMITTED_SINCE.load(Relaxed) && !SUBMITTED_SINCE.swap(true, Relaxed) {
        add(C::UntilSubmitUs, now.saturating_sub(PRESENTED_AT.load(Relaxed)));
    }
    let (user, kernel) = thread_times();
    ENTERED.with(|e| e.set((user, kernel)));
    let ours = OURS.with(|o| o.replace(0));
    if let Some((left, u, k)) = LEFT.with(|l| l.get()) {
        let mut all = SUBMITTERS.lock().unwrap_or_else(|e| e.into_inner());
        let s = submitter(&mut all, thread_id());
        s.between += now.saturating_sub(left);
        s.between_user += user.saturating_sub(u);
        s.between_kernel += kernel.saturating_sub(k);
        s.between_ours += ours;
    }
}

/// The submission returns; it waited `lock` microseconds for the
/// submission lock.
pub(crate) fn submission_ends(lock: u64) {
    let now = now_us();
    INSIDE.fetch_sub(1, Relaxed);
    SUBMITTED_AT.store(now, Relaxed);
    let (user, kernel) = thread_times();
    let (u, k) = ENTERED.with(|e| e.get());
    LEFT.with(|l| l.set(Some((now, user, kernel))));
    OURS.with(|o| o.set(0));
    let mut all = SUBMITTERS.lock().unwrap_or_else(|e| e.into_inner());
    let s = submitter(&mut all, thread_id());
    s.submissions += 1;
    s.lock += lock;
    s.inside_user += user.saturating_sub(u);
    s.inside_kernel += kernel.saturating_sub(k);
}

/// The submissions being prepared now.
static INSIDE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What the frame is at, for the sampling profiler (`VICTORY_PROFILE`): 3
/// in a submission, else 0 after a present until the first list call, 1 until
/// the first submission, 2 behind it.
pub(crate) fn phase() -> u32 {
    if INSIDE.load(Relaxed) > 0 {
        3
    } else if SUBMITTED_SINCE.load(Relaxed) {
        2
    } else {
        u32::from(RECORDED_SINCE.load(Relaxed))
    }
}

/// The title calls its present (before our own copy to the window runs).
pub(crate) fn present_begins() {
    add(C::TailUs, now_us().saturating_sub(SUBMITTED_AT.load(Relaxed)));
}

/// A frame was presented.
pub(crate) fn presented() {
    add(C::Frames, 1);
    PRESENTED_AT.store(now_us(), Relaxed);
    RECORDED_SINCE.store(false, Relaxed);
    SUBMITTED_SINCE.store(false, Relaxed);
}

fn page_faults() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: our own process and a sized structure.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    u64::from(c.PageFaultCount)
}

/// Logs the counters per frame, and the ranges that took most bytes. The
/// counters run from line to line, so they are divided by the frames
/// presented since the last line, not by `frames` (the frames of the last
/// second or more: a 4 s frame after an unlogged 4 s frame showed two
/// frames' counts as one's).
pub(crate) fn log(frames: f64) {
    let counted = taken(C::Frames as usize);
    let frames = if counted > 0 { counted as f64 } else { frames };
    static FAULTS: AtomicU64 = AtomicU64::new(0);
    let faults = page_faults();
    let faults = faults - FAULTS.swap(faults, Relaxed).min(faults);
    let c: Vec<f64> = (0..COUNTERS).map(|i| taken(i) as f64 / frames).collect();
    let mb = |v: f64| v / 1e6;
    let ms = |v: f64| v / 1e3;
    tracing::info!(
        "copies per frame: {:.1} submissions; {:.0} title copies {:.1} MB; {:.0} refreshes {:.1} MB, \
         {:.0} skipped {:.1} MB; {:.0} runs {:.1} ms; {:.0} queries {:.2} ms, moves {:.2} ms, \
         {:.2} MB unmapped; {:.0} page faults; {:.0} watches {:.2} ms, {:.1} MB checked, {:.1} MB \
         unchanged; {:.1} fallbacks; {:.0} guard faults; textures {:.1} MB watched and \
         changed, {:.1} MB hashed, {:.1} MB of them changed, {:.1} changes the guard did not see",
        c[C::Submissions as usize],
        c[C::Copies as usize],
        mb(c[C::CopyBytes as usize]),
        c[C::Refreshes as usize],
        mb(c[C::RefreshBytes as usize]),
        c[C::Skipped as usize],
        mb(c[C::SkippedBytes as usize]),
        c[C::Runs as usize],
        ms(c[C::RunUs as usize]),
        c[C::Queries as usize],
        ms(c[C::QueryUs as usize]),
        ms(c[C::MoveUs as usize]),
        mb(c[C::Unmapped as usize]),
        faults as f64 / frames,
        c[C::Watches as usize],
        ms(c[C::WatchUs as usize]),
        mb(c[C::Checked as usize]),
        mb(c[C::Unchanged as usize]),
        c[C::Fallbacks as usize],
        c[C::GuardFaults as usize],
        mb(c[C::TexWatched as usize]),
        mb(c[C::TexHashed as usize]),
        mb(c[C::TexChanged as usize]),
        c[C::TexHot as usize],
    );
    tracing::info!(
        "recording per frame ({frames:.0} frames): {:.0} list calls {:.1} ms (all recording \
         threads); {:.1} ms waiting for pipelines; dynamic slots: {:.0} tables asked, {:.0} \
         refused, {:.1} ms searching; notes {:.1} ms; shader-written ranges: {:.0} steps in \
         {:.1} submissions, snapshots {:.1} ms, {:.1} MB compared back; sparse reads {:.1} ms; \
         guards {:.1} ms; {:.1} MB copied whole (memory not watched); {:.1} frame waits \
         sleeping {:.1} ms (all threads); ranges of shaders that cannot store to buffers: \
         {:.0} steps {:.1} MB left out",
        c[C::RecordCalls as usize],
        c[C::RecordNs as usize] / 1e6,
        ms(c[C::PipelineWaitUs as usize]),
        c[C::DynamicAsked as usize],
        c[C::DynamicRefused as usize],
        c[C::DynamicNs as usize] / 1e6,
        c[C::NoteNs as usize] / 1e6,
        c[C::GpuWrites as usize],
        c[C::BackSubmissions as usize],
        ms(c[C::SnapshotUs as usize]),
        mb(c[C::BackCompared as usize]),
        ms(c[C::SparseUs as usize]),
        ms(c[C::GuardUs as usize]),
        mb(c[C::WholeBytes as usize]),
        c[C::PaceWaits as usize],
        ms(c[C::PaceUs as usize]),
        c[C::GpuWritesLeftOut as usize],
        mb(c[C::GpuWritesLeftOutBytes as usize]),
    );
    let [together, written, mapped] =
        [0, 1, 2].map(|n| crate::watch::ALIASES[n].load(std::sync::atomic::Ordering::Relaxed));
    tracing::info!(
        "guards over several views of a page, since the start: {together} blocks guarded with their other views, \
         {written} views opened by a write through another, {mapped} ranges opened because a view of them was mapped"
    );
    tracing::info!(
        "waits for the write trackers' locks per frame, all threads (number, time): {}",
        crate::watch::lock_waits(frames)
    );
    let [copies, blocks, opened, stores, unknown, full, stayed, copied_same, records] =
        [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|n| crate::titlewrite::DONE[n].load(std::sync::atomic::Ordering::Relaxed));
    tracing::info!(
        "the title's writes beside the guards, since the start: {copies} copies (VICTORY_COPY_BESIDE=1), {blocks} blocks, {opened} opened; \
         {stores} stores (VICTORY_STORE_BESIDE=1), {unknown} not understood, {full} blocks opened for too many; left out for changing nothing: {stayed} stores, {copied_same} parts of copies, {records} copies of descriptors; \
         the busiest stores (left out/changed): {}",
        crate::titlewrite::busiest()
    );
    // Where the wall clock of a frame goes: the phases of a frame, the
    // processor time of the whole process, and what each submitting and
    // recording thread did.
    static CPU: Mutex<(u64, u64)> = Mutex::new((0, 0));
    let (user, kernel) = process_times();
    let (user, kernel) = {
        let mut last = CPU.lock().unwrap_or_else(|e| e.into_inner());
        let spent = (user.saturating_sub(last.0), kernel.saturating_sub(last.1));
        *last = (user, kernel);
        (spent.0 as f64 / 1e3 / frames, spent.1 as f64 / 1e3 / frames)
    };
    tracing::info!(
        "frame account per frame: after a present {:.1} ms until the first list call and {:.1} ms \
         until the first submission; {:.1} ms from the last submission to the present call; \
         lists reset in {:.1} ms; the process ran {user:.0} ms user + {kernel:.0} ms kernel on \
         all threads; what shaders wrote: {:.1} ms finding {:.0} pieces that differ, {:.1} ms \
         putting them back; texture uploads: {:.0} recorded, {:.0} left out; {:.1} held \
         submissions run at the present with their waits not met; waits for memory values: \
         {:.0} looks {:.1} ms; {:.0} host lists made {:.1} ms; {:.0} parts of held submissions \
         ran alone that the next part could have run with",
        ms(c[C::UntilRecordUs as usize]),
        ms(c[C::UntilSubmitUs as usize]),
        ms(c[C::TailUs as usize]),
        c[C::ResetNs as usize] / 1e6,
        ms(c[C::BackScanUs as usize]),
        c[C::BackDiffer as usize],
        ms(c[C::BackSyncUs as usize]),
        c[C::TexUploads as usize],
        c[C::TexSkipped as usize],
        c[C::Forced as usize],
        c[C::WaitChecks as usize],
        c[C::WaitCheckNs as usize] / 1e6,
        c[C::HostLists as usize],
        c[C::HostListNs as usize] / 1e6,
        c[C::PartsTogether as usize],
    );
    // What is copied whole, largest first: memory nobody tells us about.
    let whole = WHOLE.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut whole: Vec<_> = whole.into_iter().flatten().collect();
    whole.sort_by_key(|&((_, len), (n, _))| std::cmp::Reverse(len as u64 * n));
    tracing::info!(
        "  copied whole (memory not watched): {:.1} ms per frame in {} ranges; the largest follow",
        ms(c[C::WholeUs as usize]),
        whole.len()
    );
    for ((src, len), (n, us)) in whole.into_iter().take(6) {
        tracing::info!(
            "  copied whole from {src:#x}+{len:#x}: {:.1}x/frame, {:.2} MB/frame, {:.2} ms/frame",
            n as f64 / frames,
            (len as u64 * n) as f64 / 1e6 / frames,
            us as f64 / 1e3 / frames
        );
    }
    // The waiting for the card: many short waits or a few long ones, how
    // much of it is for submissions the title gets nothing back from, and
    // the longest one.
    let longest = std::mem::take(&mut *LONGEST.lock().unwrap_or_else(|e| e.into_inner()));
    tracing::info!(
        "  waiting for the card per frame: {:.1} submissions under 2 ms ({:.1} ms), {:.1} of 2-8 ms \
         ({:.1} ms), {:.1} of 8-32 ms ({:.1} ms), {:.1} longer ({:.1} ms); {:.1} submissions hand \
         nothing back to the title ({:.1} ms of the waiting); the longest since the last line: \
         {:.1} ms, {}",
        c[C::CardUnder2 as usize],
        ms(c[C::CardUnder2Us as usize]),
        c[C::Card2To8 as usize],
        ms(c[C::Card2To8Us as usize]),
        c[C::Card8To32 as usize],
        ms(c[C::Card8To32Us as usize]),
        c[C::CardOver32 as usize],
        ms(c[C::CardOver32Us as usize]),
        c[C::NothingBack as usize],
        ms(c[C::NothingBackUs as usize]),
        longest.0 as f64 / 1e3,
        longest.1
    );
    let by = WAITS_BY_WORK.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut by: Vec<_> = by.into_iter().flatten().collect();
    by.sort_by_key(|&(_, (_, us))| std::cmp::Reverse(us));
    for (what, (n, us)) in by.into_iter().take(12) {
        tracing::info!(
            "  the card's time by what ran: {:.1} ms a frame in {:.1} submissions a frame: {}",
            us as f64 / 1e3 / frames,
            n as f64 / frames,
            what.chars().take(700).collect::<String>()
        );
    }
    // The lists of a timing run by kind: the title's, what of their time
    // their commands account for, and ours.
    let (timed, least) = std::mem::replace(&mut *LISTS_TIMED.lock().unwrap_or_else(|e| e.into_inner()), ([[0; 3]; 5], u64::MAX));
    if timed.iter().any(|t| t[0] > 0) {
        let per = |us: u64| us as f64 / 1e3 / frames;
        let n = |c: u64| c as f64 / frames;
        let all: u64 = timed.iter().map(|t| t[1]).sum();
        let lists: u64 = timed.iter().map(|t| t[0]).sum();
        let [prelude, title, steps, compare, other] = timed;
        tracing::info!(
            "  the card's time by list (timing run), per frame, from sending to the signal: {:.1} ms in {:.0} lists; the \
             title's {:.1} ms in {:.0} (their noted commands {:.1}, the rest {:.1}: what of ours is recorded among them, \
             barriers, and the sending); preludes {:.1} ms in {:.0} (refreshes of copies); steps on the card {:.1} ms in \
             {:.0}; compares of copies in the card's memory {:.1} ms in {:.0}; others of ours {:.1} ms in {:.0}; the least \
             a list took {:.0} us ({:.1} ms a frame at that for every list)",
            per(all),
            n(lists),
            per(title[1]),
            n(title[0]),
            per(title[2]),
            per(title[1].saturating_sub(title[2])),
            per(prelude[1]),
            n(prelude[0]),
            per(steps[1]),
            n(steps[0]),
            per(compare[1]),
            n(compare[0]),
            per(other[1]),
            n(other[0]),
            if least == u64::MAX { 0 } else { least },
            if least == u64::MAX { 0.0 } else { per(least * lists) },
        );
    }
    let by = COMMANDS_BY_WORK.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut by: Vec<_> = by.into_iter().flatten().collect();
    by.sort_by_key(|&(_, (_, us, _))| std::cmp::Reverse(us));
    // All of them together, and by their first word: the forty lines below
    // are the heaviest only (100 of 226 ms waited in run 102), and what the
    // commands do not account for is the layer's own lists (the card
    // copies' passes, preludes) and the waits themselves.
    if !by.is_empty() {
        let mut kinds: Vec<(String, u64, u64)> = Vec::new();
        for (what, (n, us, _)) in &by {
            let word = what.split(' ').next().unwrap_or("").to_owned();
            match kinds.iter_mut().find(|k| k.0 == word) {
                Some(k) => (k.1, k.2) = (k.1 + n, k.2 + us),
                None => kinds.push((word, *n, *us)),
            }
        }
        kinds.sort_by_key(|k| std::cmp::Reverse(k.2));
        let all: u64 = kinds.iter().map(|k| k.2).sum();
        let text: Vec<String> =
            kinds.iter().map(|(word, n, us)| format!("{word} {:.1} ms in {:.0}", *us as f64 / 1e3 / frames, *n as f64 / frames)).collect();
        tracing::info!(
            "  the card's time by command (timing run), all {} kinds together: {:.1} ms a frame; by first word: {}",
            by.len(),
            all as f64 / 1e3 / frames,
            text.join(", ")
        );
    }
    for (what, (n, us, longest)) in by.into_iter().take(40) {
        tracing::info!(
            "  the card's time by command (timing run): {:.2} ms a frame in {:.1} commands a frame, the longest {:.2} ms: {what}",
            us as f64 / 1e3 / frames,
            n as f64 / frames,
            longest as f64 / 1e3
        );
    }
    tracing::info!(
        "  waits for every earlier shader write, per frame: {:.0} for the title's barrier groups, {:.0} \
         for its barriers on buffers; {:.0} indirect commands bounded (a dispatch of ours between two \
         such waits each); barrier experiment {}",
        c[C::WaitsForGroups as usize],
        c[C::WaitsForBuffers as usize],
        c[C::IndirectBounded as usize],
        barrier_test()
    );
    // What is compared after submissions, largest first, and how much of
    // it shaders had written.
    let compared = COMPARED.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut compared: Vec<_> = compared.into_iter().flatten().collect();
    compared.sort_by_key(|&((_, len), (n, _))| std::cmp::Reverse(len as u64 * n));
    tracing::info!("  compared after submissions: {} ranges; the largest follow", compared.len());
    for ((src, len), (n, written)) in compared.into_iter().take(8) {
        tracing::info!(
            "  compared {src:#x}+{len:#x}: {:.1}x/frame, {:.2} MB/frame, {:.3} MB/frame of it written back",
            n as f64 / frames,
            (len as u64 * n) as f64 / 1e6 / frames,
            written as f64 / 1e6 / frames
        );
    }
    let mut submitters = std::mem::take(&mut *SUBMITTERS.lock().unwrap_or_else(|e| e.into_inner()));
    submitters.sort_by_key(|s| std::cmp::Reverse(s.1.submissions));
    for (id, s) in submitters.into_iter().take(4) {
        let per = |v: u64| v as f64 / 1e3 / frames;
        tracing::info!(
            "  thread {id} submitted {:.1}x/frame: between its submissions {:.1} ms (running \
             {:.1} ms user + {:.1} ms kernel; {:.1} ms in list calls), in them running {:.1} ms \
             user + {:.1} ms kernel, {:.1} ms waiting for the submission lock",
            s.submissions as f64 / frames,
            per(s.between),
            per(s.between_user),
            per(s.between_kernel),
            s.between_ours as f64 / 1e6 / frames,
            per(s.inside_user),
            per(s.inside_kernel),
            per(s.lock),
        );
    }
    let mut recorders = std::mem::take(&mut *RECORDERS.lock().unwrap_or_else(|e| e.into_inner()));
    recorders.sort_by_key(|r| std::cmp::Reverse(r.1));
    let busiest: Vec<String> = recorders
        .iter()
        .take(6)
        .map(|r| format!("thread {} {:.0} ms in {:.0} calls", r.0, r.1 as f64 / 1e6 / frames, r.2 as f64 / frames))
        .collect();
    tracing::info!("  list calls by thread: {} threads; {}", recorders.len(), busiest.join(", "));
    log_memory();
    #[cfg(feature = "diagnostics")]
    crate::watch::alone_line(frames);
    let ranges = RANGES.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut ranges: Vec<_> = ranges.into_iter().flatten().collect();
    ranges.sort_by_key(|&(_, (_, bytes, _, _))| std::cmp::Reverse(bytes));
    // The kind of memory of each range, asked once per address: a question
    // walks the page tables to the end of the pages alike, up to 10 ms in
    // the title's heaps, and holds the memory map meanwhile (run lane2-0:
    // 10 ms on the submitting thread, when this ran there). A line may name
    // the kind an address had when first seen.
    static KINDS: Mutex<Option<HashMap<usize, u32>>> = Mutex::new(None);
    for ((src, len), (n, bytes, us, _)) in ranges.into_iter().take(10) {
        use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
        let known = KINDS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(&src).copied();
        let kind = known.unwrap_or_else(|| {
            // SAFETY: plain data filled in by the query.
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: a valid out pointer of the right size.
            unsafe { VirtualQuery(src as *const _, &mut info, size_of_val(&info)) };
            KINDS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(src, info.Type);
            info.Type
        });
        tracing::info!(
            "  copied from {src:#x}+{len:#x} (memory {kind:#x}): {:.1}x/frame, {:.2} MB/frame, {:.2} ms/frame",
            n as f64 / frames,
            bytes as f64 / 1e6 / frames,
            us as f64 / 1e3 / frames
        );
    }
}

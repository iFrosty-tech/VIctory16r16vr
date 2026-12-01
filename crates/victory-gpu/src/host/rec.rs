//! A host list's D3D12 list, with barrier calls joined
//! (`VICTORY_JOIN_BARRIERS=1`; off by default; A/B-able with
//! `VICTORY_AB=<s>,VICTORY_JOIN_BARRIERS`).
//!
//! The state changes the host asks for (`crate::list::ensure_state`, the
//! aliasing before a texture's first upload) and the title's own barriers
//! wait here instead of going to the list at once; they go, in the order
//! they were asked for, in one call, at the next use of the list for
//! anything else. Every use goes through [`Rec`]'s `Deref`, so nothing is
//! recorded before a barrier asked for earlier. In a replay of capture
//! replay5 joining the calls that had no work between them saved 2.4 ms of
//! 79.5 (2,490 calls joined, 1,619 of them a texture's state change after
//! its upload followed by the next texture's aliasing).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;

/// Whether barriers are held now (`VICTORY_JOIN_BARRIERS=1`, or its phase
/// of `VICTORY_AB`).
pub(crate) fn on() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_JOIN_BARRIERS") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_JOIN_BARRIERS").is_some_and(|v| v == "1"))
}

/// Barriers held. Their resources are borrowed: the list's states hold the
/// textures (`HostList::transition`), and the title's barriers name what
/// the title keeps alive until the list has run.
struct Held(Vec<D3D12_RESOURCE_BARRIER>);

// SAFETY: borrowed interface pointers of free-threaded objects.
unsafe impl Send for Held {}

/// Since the last frame-rate line: barrier calls asked for while held, and
/// calls made of them.
pub(crate) static STATS: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// Host lists open now (made or reset, and not closed since), and of them
/// those with nothing recorded since they were opened (diagnostics builds,
/// for the memory line). Each host list's allocator keeps its first block
/// of commands, about 1 MiB of the PC's memory shared with the card (part 2
/// of the 16 GB plan, L22), and takes one open list at a time: lists that
/// shared allocators would need one for each list open at once, and none
/// for those with nothing recorded if lists were opened at their first
/// call (L34). The two figures size that gain.
#[cfg(feature = "diagnostics")]
pub(crate) static OPEN: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// Whether a list is open, and open with nothing recorded since, each
/// counted once in [`OPEN`] while it holds, and given back when the list
/// goes.
#[cfg(feature = "diagnostics")]
#[derive(Default)]
struct OpenState {
    open: AtomicBool,
    empty: AtomicBool,
}

#[cfg(feature = "diagnostics")]
impl OpenState {
    fn opened(&self) {
        if !self.open.swap(true, Relaxed) {
            OPEN[0].fetch_add(1, Relaxed);
        }
        if !self.empty.swap(true, Relaxed) {
            OPEN[1].fetch_add(1, Relaxed);
        }
    }

    fn closed(&self) {
        if self.empty.swap(false, Relaxed) {
            OPEN[1].fetch_sub(1, Relaxed);
        }
        if self.open.swap(false, Relaxed) {
            OPEN[0].fetch_sub(1, Relaxed);
        }
    }

    /// A call: one load, and a swap at the first call since it was opened.
    fn used(&self) {
        if self.empty.load(Relaxed) && self.empty.swap(false, Relaxed) {
            OPEN[1].fetch_sub(1, Relaxed);
        }
    }
}

#[cfg(feature = "diagnostics")]
impl Drop for OpenState {
    fn drop(&mut self) {
        self.closed();
    }
}

pub(crate) struct Rec {
    list: ID3D12GraphicsCommandList,
    any: AtomicBool,
    held: Mutex<Held>,
    /// Calls on the list since [`Rec::take_calls`] (diagnostics builds,
    /// for the memory line).
    #[cfg(feature = "diagnostics")]
    calls: std::sync::atomic::AtomicU64,
    #[cfg(feature = "diagnostics")]
    open: OpenState,
}

impl Rec {
    /// `list` is open, as `CreateCommandList` makes it.
    pub(crate) fn new(list: ID3D12GraphicsCommandList) -> Self {
        let rec = Self {
            list,
            any: AtomicBool::new(false),
            held: Mutex::new(Held(Vec::new())),
            #[cfg(feature = "diagnostics")]
            calls: std::sync::atomic::AtomicU64::new(0),
            #[cfg(feature = "diagnostics")]
            open: OpenState::default(),
        };
        rec.opened();
        rec
    }

    /// One more call on the list. One thread records a list at a time, so
    /// a plain load and store does, without a locked add on every call.
    fn called(&self) {
        #[cfg(feature = "diagnostics")]
        {
            self.calls.store(self.calls.load(Relaxed) + 1, Relaxed);
            self.open.used();
        }
    }

    /// The list was opened, made or reset, with nothing recorded yet
    /// ([`OPEN`], diagnostics builds).
    pub(crate) fn opened(&self) {
        #[cfg(feature = "diagnostics")]
        self.open.opened();
    }

    /// The list was closed ([`OPEN`], diagnostics builds).
    pub(crate) fn closed(&self) {
        #[cfg(feature = "diagnostics")]
        self.open.closed();
    }

    /// Closes a list let go while open (shared allocators), without what is
    /// held: what it recorded never runs, and the barriers held may name
    /// resources gone by now. Closed, it no longer keeps its allocator from
    /// a reset or another list. A failure leaves it open; the device is
    /// lost then.
    pub(crate) fn close_unrun(&self) {
        self.held
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0
            .clear();
        self.any.store(false, Relaxed);
        // SAFETY: our list, recording.
        let _ = unsafe { self.list.Close() };
        self.closed();
    }

    /// The calls on the list since the last time this was asked (`Deref`
    /// counts every use, `Close` and `Reset` among them); 0 outside
    /// diagnostics builds.
    pub(crate) fn take_calls(&self) -> u64 {
        #[cfg(feature = "diagnostics")]
        return self.calls.swap(0, Relaxed);
        #[cfg(not(feature = "diagnostics"))]
        0
    }

    /// Whether the list is open, and open with nothing recorded since (tests).
    #[cfg(all(test, feature = "diagnostics"))]
    pub(crate) fn open_state(&self) -> (bool, bool) {
        (self.open.open.load(Relaxed), self.open.empty.load(Relaxed))
    }

    /// Records `barriers` now, or holds them for the next use of the list.
    ///
    /// # Safety
    /// As `ResourceBarrier`'s: an open list, live resources.
    pub(crate) unsafe fn barriers(&self, barriers: &[D3D12_RESOURCE_BARRIER]) {
        if barriers.is_empty() {
            return;
        }
        if !on() {
            // (What was held while it was on goes first.)
            if self.any.load(Relaxed) {
                self.flush();
            }
            // SAFETY: the caller's.
            unsafe { self.list.ResourceBarrier(barriers) };
            self.called();
            return;
        }
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        // A resource whose state changes again: what is held goes first, so
        // that no call holds two changes of one resource.
        if barriers.iter().filter_map(named).any(|r| held.0.iter().filter_map(named).any(|h| h == r)) {
            // SAFETY: as in `flush`.
            unsafe { self.list.ResourceBarrier(&held.0) };
            self.called();
            held.0.clear();
            STATS[1].fetch_add(1, Relaxed);
        }
        // SAFETY: a plain copy of the descriptions; nothing is released
        // through them (their pointers are borrowed, `ManuallyDrop`).
        held.0.extend(barriers.iter().map(|b| unsafe { std::ptr::read(b) }));
        STATS[0].fetch_add(1, Relaxed);
        self.any.store(true, Relaxed);
    }

    /// What is held goes to the list, in one call.
    fn flush(&self) {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        self.any.store(false, Relaxed);
        if held.0.is_empty() {
            return;
        }
        // SAFETY: the barriers were asked for on this open list, in order;
        // their resources are alive (`Held`).
        unsafe { self.list.ResourceBarrier(&held.0) };
        self.called();
        held.0.clear();
        STATS[1].fetch_add(1, Relaxed);
    }
}

/// The resource a state change or aliasing names (its interface pointer).
fn named(b: &D3D12_RESOURCE_BARRIER) -> Option<usize> {
    // SAFETY: the union's member is the one `Type` says; a pointer read.
    unsafe {
        let p: Option<&ID3D12Resource> = match b.Type {
            D3D12_RESOURCE_BARRIER_TYPE_TRANSITION => b.Anonymous.Transition.pResource.as_ref(),
            D3D12_RESOURCE_BARRIER_TYPE_ALIASING => b.Anonymous.Aliasing.pResourceAfter.as_ref(),
            _ => None,
        };
        p.map(|r| windows::core::Interface::as_raw(r) as usize)
    }
}

impl std::ops::Deref for Rec {
    type Target = ID3D12GraphicsCommandList;

    /// The list, with what is held recorded first.
    fn deref(&self) -> &ID3D12GraphicsCommandList {
        if self.any.load(Relaxed) {
            self.flush();
        }
        self.called();
        &self.list
    }
}

/// For the frame-rate line.
pub(crate) fn line(frames: f64) {
    let [asked, made] = [0, 1].map(|i| STATS[i].swap(0, Relaxed) as f64 / frames);
    if asked > 0.0 {
        tracing::info!(
            "barrier calls per frame (VICTORY_JOIN_BARRIERS): {asked:.0} asked for, {made:.0} made of them"
        );
    }
}

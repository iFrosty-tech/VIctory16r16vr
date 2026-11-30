//! The debug layer's messages logged when they are produced (the 16 GB plan's
//! T17.12), as `D3D12 now: <text>`.
//!
//! [`super::Host::log_messages`] reads the queue out only after a submission,
//! a settle or a landed relay batch, or when the run fails, so its
//! `D3D12: <text>` lines carry the time of that read-out. In the device-reset
//! runs the messages that mattered (id 834, a `Map` returning
//! `E_OUTOFMEMORY`) came in the last seconds, when the time is what counts.
//! The read-out stays as it is.

use std::borrow::Cow;
use std::ffi::{CStr, c_void};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_MESSAGE_CALLBACK_FLAG_NONE, D3D12_MESSAGE_CATEGORY, D3D12_MESSAGE_ID,
    D3D12_MESSAGE_SEVERITY, ID3D12InfoQueue, ID3D12InfoQueue1,
};
use windows::core::{Interface, PCSTR};

/// Tests: a message [`arrived`] logged.
#[cfg(test)]
#[derive(Debug)]
struct Arrived {
    id: i32,
    text: String,
    /// The name of the thread the layer called us on.
    thread: String,
    /// Its system id.
    tid: u32,
}

/// Tests: the messages [`arrived`] logged.
#[cfg(test)]
static ARRIVED: std::sync::Mutex<Vec<Arrived>> = std::sync::Mutex::new(Vec::new());

/// Has the debug layer call [`arrived`] for each message it produces. Without
/// `ID3D12InfoQueue1` (an older runtime) messages reach the log at the
/// read-out only, which a warning says.
pub(super) fn log_on_arrival(queue: &ID3D12InfoQueue) {
    let Ok(queue) = queue.cast::<ID3D12InfoQueue1>() else {
        tracing::warn!("debug layer messages logged at the read-out only: no ID3D12InfoQueue1");
        return;
    };
    let mut cookie = 0;
    // SAFETY: a plain function with no context, valid for the whole process;
    // it makes no D3D call.
    let registered = unsafe {
        queue.RegisterMessageCallback(
            Some(arrived),
            D3D12_MESSAGE_CALLBACK_FLAG_NONE,
            std::ptr::null_mut(),
            &mut cookie,
        )
    };
    match registered {
        Ok(()) => tracing::info!("debug layer messages logged when they arrive"),
        Err(e) => tracing::warn!(error = %e, "debug layer messages logged at the read-out only"),
    }
}

/// One message, logged when the debug layer produces it, with the thread it
/// came on. The layer may call this on a thread of its own; it must make no
/// D3D call
/// (https://microsoft.github.io/DirectX-Specs/d3d/MessageCallback.html), so it
/// only logs.
unsafe extern "system" fn arrived(
    _category: D3D12_MESSAGE_CATEGORY,
    severity: D3D12_MESSAGE_SEVERITY,
    id: D3D12_MESSAGE_ID,
    description: PCSTR,
    _context: *mut c_void,
) {
    let text = if description.is_null() {
        Cow::Borrowed("")
    } else {
        // SAFETY: the layer's text, ended by a zero, live for the call.
        unsafe { CStr::from_ptr(description.0.cast()) }.to_string_lossy()
    };
    // Which thread the layer called us on: the one that made the call, or
    // one of its own (`unnamed`).
    let (thread, tid) = crate::copystat::calling_thread();
    tracing::warn!(id = id.0, severity = severity.0, thread = ?thread, tid, "D3D12 now: {text}");
    #[cfg(test)]
    ARRIVED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Arrived {
            id: id.0,
            text: text.into_owned(),
            thread,
            tid,
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::host;

    /// A message reaches the log when it is produced, before any read-out,
    /// and the read-out still has it.
    #[test]
    #[ignore = "wants --features diagnostics, VICTORY_D3D12_DEBUG=1 and a process of its own"]
    fn a_debug_message_is_logged_before_the_read_out_and_kept_for_it() {
        let Some(host) = host() else {
            return;
        };
        assert!(host.messages.is_some(), "the debug layer is on");
        host.messages_seen();
        ARRIVED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let card = host.uav_buffer(256).expect("a buffer in the default heap");
        let mut data = std::ptr::null_mut();
        // SAFETY: a live buffer; mapping it fails, and the layer says why.
        assert!(unsafe { crate::cpumap::map(&card, None, &mut data) }.is_err());
        let arrived = std::mem::take(&mut *ARRIVED.lock().unwrap_or_else(|e| e.into_inner()));
        assert!(!arrived.is_empty(), "a message arrived before the read-out");
        let read_out = host.messages_seen();
        for message in &arrived {
            assert!(
                read_out.contains(&(message.id, message.text.clone())),
                "{message:?} is not in the read-out {read_out:?}"
            );
        }
    }

    /// A message the layer raises for a call on one of our threads names
    /// that thread and its system id (T17.13).
    #[test]
    #[ignore = "wants --features diagnostics, VICTORY_D3D12_DEBUG=1 and a process of its own"]
    fn a_debug_message_names_the_thread_that_made_the_call() {
        let Some(host) = host() else {
            return;
        };
        assert!(host.messages.is_some(), "the debug layer is on");
        host.messages_seen();
        ARRIVED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let tid = std::thread::Builder::new()
            .name("debug-probe".into())
            .spawn(|| {
                let host = crate::host::host().expect("the host GPU");
                let card = host.uav_buffer(256).expect("a buffer in the default heap");
                let mut data = std::ptr::null_mut();
                // SAFETY: a live buffer; mapping it fails, and the layer says why.
                assert!(unsafe { crate::cpumap::map(&card, None, &mut data) }.is_err());
                crate::copystat::thread_id()
            })
            .expect("a thread")
            .join()
            .expect("it ran");
        let arrived = std::mem::take(&mut *ARRIVED.lock().unwrap_or_else(|e| e.into_inner()));
        assert!(
            arrived
                .iter()
                .any(|m| m.thread == "debug-probe" && m.tid == tid),
            "no message names debug-probe (tid {tid}): {arrived:?}"
        );
    }
}

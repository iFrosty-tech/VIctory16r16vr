//! Mapping our buffers for the CPU, with a failed `Map` logged when it fails
//! in diagnostics builds (the 16 GB plan's T17.12).
//!
//! In the device-reset runs the debug layer queued id 834
//! (`D3D12_MESSAGE_ID_MAP_OUTOFMEMORY_RETURN`: a `Map` returned
//! `E_OUTOFMEMORY`) right before each removal. Several of our `Map` calls
//! skipped a failure without a word, so the log could not say which one
//! failed, or when.

use std::ffi::c_void;

use windows::Win32::Graphics::Direct3D12::{D3D12_RANGE, ID3D12Resource};

/// Tests: the lines [`map`] logged.
#[cfg(all(test, feature = "diagnostics"))]
static FAILED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Maps subresource 0 of `resource` (`ID3D12Resource::Map`), reading
/// `range` (`None`: all of it), and returns what `Map` returns. In a
/// diagnostics build a failure is logged first, naming the caller's file
/// and line ([`failed_line`]).
///
/// # Safety
///
/// As `ID3D12Resource::Map`: a live resource the CPU may map.
#[track_caller]
pub(crate) unsafe fn map(
    resource: &ID3D12Resource,
    range: Option<&D3D12_RANGE>,
    data: &mut *mut c_void,
) -> windows::core::Result<()> {
    // SAFETY: the caller's.
    let mapped = unsafe { resource.Map(0, range.map(std::ptr::from_ref), Some(data)) };
    #[cfg(feature = "diagnostics")]
    if let Err(e) = &mapped {
        // When it fails: the log line's own time is the moment.
        let line = failed_line(std::panic::Location::caller(), e);
        tracing::warn!("{line}");
        #[cfg(test)]
        FAILED.lock().unwrap_or_else(|e| e.into_inner()).push(line);
    }
    mapped
}

/// The log line of a failed `Map`: the caller's file and line, the HRESULT,
/// the calling thread's name and system id, and the HRESULT's text.
#[cfg(feature = "diagnostics")]
fn failed_line(site: &std::panic::Location, e: &windows::core::Error) -> String {
    let (thread, tid) = crate::copystat::calling_thread();
    format!(
        "Map failed: site={}:{} hresult={:#010x} thread={thread:?} tid={tid} {}",
        site.file(),
        site.line(),
        e.code().0 as u32,
        e.message().trim_end()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same error as `Map` for a buffer the CPU may not map (the default
    /// heap's), and the same pointer as `Map` for one it may.
    #[test]
    fn map_returns_what_map_returns() {
        let Some(host) = crate::host::host() else {
            return;
        };
        let card = host.uav_buffer(256).expect("a buffer in the default heap");
        let mut data = std::ptr::null_mut();
        // SAFETY: a live buffer; mapping it fails.
        let ours = unsafe { map(&card, None, &mut data) };
        // SAFETY: as above.
        let theirs = unsafe { card.Map(0, None, Some(&mut data)) };
        assert!(theirs.is_err(), "the default heap is not mapped");
        assert_eq!(ours.map_err(|e| e.code()), theirs.map_err(|e| e.code()));

        let (upload, at) = host.upload_buffer(256).expect("an upload buffer");
        // SAFETY: a live upload buffer, mapped once more and unmapped.
        unsafe {
            map(&upload, None, &mut data).expect("mapped");
            upload.Unmap(0, None);
        }
        assert_eq!(data.cast::<u8>(), at);
    }

    /// A failed `map` logs one line with the caller's file and line and the
    /// HRESULT.
    #[cfg(feature = "diagnostics")]
    #[test]
    fn a_failed_map_is_logged_with_its_site_and_hresult() {
        let Some(host) = crate::host::host() else {
            return;
        };
        let card = host.uav_buffer(256).expect("a buffer in the default heap");
        let mut data = std::ptr::null_mut();
        // The line of the `map` call, two lines below.
        let site = format!("{}:{}", file!(), line!() + 2);
        // SAFETY: a live buffer; mapping it fails.
        let failed = unsafe { map(&card, None, &mut data) };
        let code = failed.expect_err("the default heap is not mapped").code();
        let lines: Vec<String> = FAILED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|l| l.contains(&site))
            .cloned()
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        let expected = format!("Map failed: site={site} hresult={:#010x} ", code.0 as u32);
        assert!(
            lines[0].starts_with(&expected),
            "{} does not start with {expected}",
            lines[0]
        );
    }

    /// A failed `map`'s line names the thread that called it, by its name
    /// and its system id (T17.13).
    #[cfg(feature = "diagnostics")]
    #[test]
    fn a_failed_maps_line_names_its_thread() {
        if crate::host::host().is_none() {
            return;
        }
        let (site, tid) = std::thread::Builder::new()
            .name("map-probe".into())
            .spawn(|| {
                let host = crate::host::host().expect("the host GPU");
                let card = host.uav_buffer(256).expect("a buffer in the default heap");
                let mut data = std::ptr::null_mut();
                // The line of the `map` call, two lines below.
                let site = format!("{}:{}", file!(), line!() + 2);
                // SAFETY: a live buffer; mapping it fails.
                let failed = unsafe { map(&card, None, &mut data) };
                assert!(failed.is_err(), "the default heap is not mapped");
                (site, crate::copystat::thread_id())
            })
            .expect("a thread")
            .join()
            .expect("it ran");
        let lines: Vec<String> = FAILED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|l| l.contains(&format!("site={site} ")))
            .cloned()
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        let thread = format!(" thread=\"map-probe\" tid={tid} ");
        assert!(
            lines[0].contains(&thread),
            "{} does not name{thread}",
            lines[0]
        );
    }
}

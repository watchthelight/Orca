// <wtl> project: orca | file: crates/ui/src/clip.rs | author: watchthelight </wtl>
//! The clipboard, as text: what Ctrl+C puts there and Ctrl+V takes from it.
#![allow(unsafe_code)]

use windows_gpu::Win32::Foundation::{HANDLE, HGLOBAL};
use windows_gpu::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_gpu::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_gpu::Win32::System::Ole::CF_UNICODETEXT;

/// The text on the clipboard, if there is any.
pub fn take() -> Option<String> {
    // SAFETY: the clipboard is opened and closed here; the handle it gives is only read while
    // it is locked, up to its terminating zero.
    unsafe {
        OpenClipboard(None).ok()?;
        let text = (|| {
            let handle = GetClipboardData(u32::from(CF_UNICODETEXT.0)).ok()?;
            let global = HGLOBAL(handle.0);
            let at = GlobalLock(global) as *const u16;
            if at.is_null() {
                return None;
            }
            let mut length = 0;
            while *at.add(length) != 0 {
                length += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(at, length));
            let _ = GlobalUnlock(global);
            Some(text)
        })();
        let _ = CloseClipboard();
        text
    }
}

/// Puts text on the clipboard in place of what was there. Whether it got there.
pub fn put(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the memory is allocated for the whole text and its zero, filled while locked,
    // and handed to the clipboard, which owns it from then on.
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let mut kept = false;
        if let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let at = GlobalLock(global) as *mut u16;
            if !at.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), at, wide.len());
                let _ = GlobalUnlock(global);
                kept =
                    SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(global.0))).is_ok();
            }
        }
        let _ = CloseClipboard();
        kept
    }
}

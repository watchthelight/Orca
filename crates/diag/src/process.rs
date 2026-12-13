// <wtl> project: orca | file: crates/diag/src/process.rs | author: watchthelight </wtl>
//! Waiting for another process to end, for the copy of Orca an update starts.
#![allow(unsafe_code)]

use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

pub(crate) fn wait_for_exit(pid: u32, limit: Duration) -> bool {
    let millis = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: the handle is opened with the one right waiting needs, waited on, and closed;
    // nothing else is done with it.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            // No such process any longer, or one this user may not see: nothing to wait for.
            return true;
        };
        let ended = WaitForSingleObject(handle, millis) == WAIT_OBJECT_0;
        let _ = CloseHandle(handle);
        ended
    }
}

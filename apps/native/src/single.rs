// <wtl> project: orca | file: apps/native/src/single.rs | author: watchthelight </wtl>
//! One copy of Orca runs at a time, as the Tauri single-instance plugin made it.
//!
//! The first copy takes a named mutex and keeps a message-only window. A second start finds
//! that window, hands it its arguments in a `WM_COPYDATA` message (a JSON list of strings) and
//! ends. The first copy gives the list to a callback: that is how an `orca:` link opened in a
//! browser or a chat reaches the window.
//!
//! The names are this program's own. They are not the plugin's, so during the time both
//! programs exist a copy of each can run at once, and they then share one data folder. That is
//! the first risk of replacing the WebView program (docs/plans/native-app-2.6.md).
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, GetMessageW, HWND_MESSAGE,
    MSG, RegisterClassW, SendMessageW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_COPYDATA, WNDCLASSW,
};
use windows::core::{PCWSTR, w};

/// The `dwData` tag of the message: a reader that does not know it leaves the message alone.
const TAG: usize = 0x4F52_4341;
/// The longest hand-over taken, in bytes. A link is at most a few hundred.
const MOST_BYTES: usize = 64 * 1024;

/// What a start finds.
#[derive(Debug)]
pub enum Claim {
    /// This is the first copy. It keeps the mutex until the program ends.
    First(Held),
    /// Another copy runs and has been given the arguments.
    Second,
}

/// The mutex of the first copy. The system releases it when the process ends.
#[derive(Debug)]
pub struct Held(());

type Callback = Box<dyn Fn(Vec<String>) + Send + Sync + 'static>;

static CALLBACK: OnceLock<Callback> = OnceLock::new();

/// Claims the one place, or hands `arguments` to the copy that has it. `arguments` are those of
/// this start, the program's own path first, as `App::second_start` takes them.
pub fn claim(arguments: &[String]) -> Claim {
    // SAFETY: a named mutex is made with no security attributes; its handle is kept for the
    // life of the process on purpose.
    let made = unsafe { CreateMutexW(None, true, w!("Local\\org.watchthelight.orca.native")) };
    // SAFETY: reads the thread's last error right after the call above.
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    match made {
        Ok(_) if !existed => Claim::First(Held(())),
        _ => {
            hand_over(arguments);
            Claim::Second
        }
    }
}

/// Sends the arguments to the first copy's window. That copy may still be building it, so a
/// failure to find it is tried again for a few seconds.
fn hand_over(arguments: &[String]) {
    let Ok(text) = serde_json::to_string(arguments) else { return };
    let bytes = text.as_bytes();
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        // SAFETY: looks for a message-only window of the class below.
        let found = unsafe { FindWindowExW(Some(HWND_MESSAGE), None, CLASS, PCWSTR::null()) };
        if let Ok(window) = found {
            let data = COPYDATASTRUCT {
                dwData: TAG,
                cbData: bytes.len() as u32,
                lpData: bytes.as_ptr().cast_mut().cast::<c_void>(),
            };
            // SAFETY: `data` and the bytes it points to outlive the call, which does not return
            // until the other window has handled the message.
            unsafe {
                SendMessageW(
                    window,
                    WM_COPYDATA,
                    Some(WPARAM(0)),
                    Some(LPARAM(std::ptr::from_ref(&data) as isize)),
                );
            }
            return;
        }
        if Instant::now() >= until {
            log::warn!(target: "orca::shell", "another copy runs but its window was not found");
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

const CLASS: PCWSTR = w!("OrcaNativeSingleInstance");

/// Starts listening for second starts, on a thread of its own with its own message loop. Each
/// start's arguments arrive at `on_start`.
pub fn listen(on_start: impl Fn(Vec<String>) + Send + Sync + 'static) -> std::io::Result<()> {
    let _ = CALLBACK.set(Box::new(on_start));
    std::thread::Builder::new().name("orca-single".into()).spawn(|| {
        // SAFETY: the window and its loop belong to this thread alone.
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return };
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            };
            if RegisterClassW(&class) == 0 {
                log::warn!(target: "orca::shell", "the single-instance window class was refused");
                return;
            }
            let made = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                w!("Orca"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(module.into()),
                None,
            );
            if made.is_err() {
                log::warn!(target: "orca::shell", "the single-instance window was refused");
                return;
            }
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    })?;
    Ok(())
}

/// The arguments in a hand-over, if the bytes are a JSON list of strings.
pub fn arguments_of(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() > MOST_BYTES {
        return None;
    }
    serde_json::from_slice::<Vec<String>>(bytes).ok()
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA && lparam.0 != 0 {
        // SAFETY: a WM_COPYDATA message carries a pointer to a COPYDATASTRUCT that is valid for
        // the duration of this call.
        let data = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
        if data.dwData == TAG
            && !data.lpData.is_null()
            && (data.cbData as usize) <= MOST_BYTES
            // SAFETY: the sender gave `cbData` readable bytes at `lpData`.
            && let Some(arguments) = arguments_of(unsafe {
                std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize)
            })
            && let Some(callback) = CALLBACK.get()
        {
            callback(arguments);
            return LRESULT(1);
        }
        return LRESULT(0);
    }
    // SAFETY: the default handling of a message this window does not take.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::arguments_of;

    #[test]
    fn a_hand_over_is_a_list_of_strings_and_nothing_else() {
        let list = arguments_of(br#"["C:\\Orca\\orca.exe","orca://join/K7VX4P"]"#);
        assert_eq!(
            list.as_deref(),
            Some(&["C:\\Orca\\orca.exe".to_owned(), "orca://join/K7VX4P".to_owned()][..])
        );
        assert_eq!(arguments_of(b"{}"), None);
        assert_eq!(arguments_of(b"[1]"), None);
        assert_eq!(arguments_of(b"not json"), None);
        assert_eq!(arguments_of(&vec![b' '; 70_000]), None);
    }
}

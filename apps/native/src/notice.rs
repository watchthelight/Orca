// <wtl> project: orca | file: apps/native/src/notice.rs | author: watchthelight </wtl>
//! The loading window's other two screens (apps/desktop/src/splash/view.ts): startup that
//! stalls and startup that fails, in the same words (strings/startup.ts).
//!
//! This program has no loading window: its window shows itself when its first frame is drawn.
//! What the loading window said when that does not happen is said in a message box, which
//! needs neither the window nor the graphics card. "Still loading" comes once, when startup has
//! waited ten seconds for a step before the first picture, and offers to close Orca or to keep
//! waiting; it goes by itself if the step ends meanwhile. "Loading stopped" comes when startup
//! failed, or when the window could not be made at all, and closes Orca (the Tauri program's
//! `quit_app`). A message box has no button labelled "Close Orca": OK stands for it, and the
//! text says so.
//!
//! Nothing here runs on a start where all is well: the event it reads comes a few times in a
//! start and a message box is only made for a stall or a failure.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};

use orca_app::Event;
use orca_app::startup::{Failure, Snapshot, Stall};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::Debug::{GetErrorMode, SEM_NOGPFAULTERRORBOX};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, IDOK, MB_ICONERROR, MB_ICONINFORMATION, MB_OK,
    MB_OKCANCEL, MESSAGEBOX_STYLE, MessageBoxW, PostMessageW, WM_CLOSE,
};
use windows::core::{HSTRING, w};

/// How the window's own part in startup is worded (strings/startup.ts, `stages` and
/// `failures`).
fn waiting_for(stage: &str) -> String {
    match stage {
        "shell" => "Orca's window to start".to_owned(),
        "request" => "the main window to begin loading".to_owned(),
        "page" => "the interface to load".to_owned(),
        "interface" => "the interface to draw itself".to_owned(),
        "sky" => "the night sky to download, once".to_owned(),
        other => format!("the startup step \"{other}\""),
    }
}

fn failure_words(step: &str) -> String {
    match step {
        "open_main" => "the main window couldn't be opened".to_owned(),
        "show_main" => "the main window couldn't be shown".to_owned(),
        other => format!("the startup step \"{other}\" failed"),
    }
}

fn seconds(count: u64) -> String {
    if count == 1 { "1 second".to_owned() } else { format!("{count} seconds") }
}

/// What the loading window would say for a stall: its label and the sentence under the bar.
pub fn stalled(stall: &Stall) -> (String, String) {
    let waited = seconds((stall.after_ms as f64 / 1000.0).round() as u64);
    (
        "Still loading".to_owned(),
        format!("Startup has taken {waited}. It is waiting for {}.", waiting_for(stall.stage)),
    )
}

/// The same for a failed start.
pub fn failed(failure: &Failure) -> (String, String) {
    (
        "Loading stopped".to_owned(),
        format!("Orca couldn't start: {} ({}).", failure_words(failure.step), failure.detail),
    )
}

/// The same for a window that could not be made.
pub fn no_window(reason: &str) -> (String, String) {
    (
        "Loading stopped".to_owned(),
        format!("Orca couldn't start: {} ({reason}).", failure_words("open_main")),
    )
}

/// Which notice a report calls for, if any. A stall while the window is up and waits for the
/// night sky is no notice: the window is there and works.
fn wanted(snapshot: &Snapshot) -> Option<Kind> {
    if let Some(failure) = &snapshot.failed {
        return Some(Kind::Failed(failed(failure)));
    }
    match &snapshot.stalled {
        Some(stall) if stall.stage != "sky" => Some(Kind::Stalled(stalled(stall))),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Stalled((String, String)),
    Failed((String, String)),
}

static SHOWN: AtomicBool = AtomicBool::new(false);
static STALL_UP: AtomicBool = AtomicBool::new(false);

/// Reads the shell's events for a stall or a failure. Called for every event, on the thread
/// that raised it, and does nothing for any but a report that calls for a notice.
pub fn watch(event: &Event) {
    let Event::StartupProgress(snapshot) = event else { return };
    match wanted(snapshot) {
        Some(kind) => {
            // One notice for a start, and a failure may follow a stall: it is shown too.
            let failure = matches!(kind, Kind::Failed(_));
            let first = !SHOWN.swap(true, Ordering::SeqCst);
            if !first && !failure {
                return;
            }
            if failure && STALL_UP.swap(false, Ordering::SeqCst) {
                close_stalled();
            }
            let spawned =
                std::thread::Builder::new().name("orca-notice".into()).spawn(move || match kind {
                    Kind::Stalled((label, detail)) => {
                        STALL_UP.store(true, Ordering::SeqCst);
                        let quit = ask(&label, &detail, true);
                        STALL_UP.store(false, Ordering::SeqCst);
                        if quit {
                            std::process::exit(0);
                        }
                    }
                    Kind::Failed((label, detail)) => {
                        ask(&label, &detail, false);
                        std::process::exit(1);
                    }
                });
            if let Err(error) = spawned {
                log::warn!(target: "orca::shell", "could not show a startup notice: {error}");
            }
        }
        None => {
            if STALL_UP.swap(false, Ordering::SeqCst) {
                close_stalled();
            }
        }
    }
}

/// The notice for a window that could not be made. Returns when it is answered.
pub fn window_failed(reason: &str) {
    let (label, detail) = no_window(reason);
    ask(&label, &detail, false);
}

/// Whether the person is not at the computer: a run that asks for no error boxes.
fn unattended() -> bool {
    // SAFETY: reads this process's error mode.
    let mode = unsafe { GetErrorMode() };
    mode & SEM_NOGPFAULTERRORBOX.0 != 0
}

/// Shows the label and the sentence, and gives back whether the answer was to close Orca. A
/// stall may also be waited out (Cancel); a failure has only OK.
fn ask(label: &str, detail: &str, can_wait: bool) -> bool {
    if unattended() {
        eprintln!("orca: {label}: {detail}");
        return !can_wait;
    }
    let (text, style): (String, MESSAGEBOX_STYLE) = if can_wait {
        (
            format!("{label}\n\n{detail}\n\nOK closes Orca. Cancel keeps waiting."),
            MB_OKCANCEL | MB_ICONINFORMATION,
        )
    } else {
        (format!("{label}\n\n{detail}\n\nOK closes Orca."), MB_OK | MB_ICONERROR)
    };
    // SAFETY: both strings live through the call, and no window of ours is its owner.
    let answer = unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Orca"), style) };
    answer == IDOK
}

/// Closes the stall's box when the step it waited for ended: a close of a box with a Cancel
/// button answers Cancel.
fn close_stalled() {
    // SAFETY: finds a top-level dialog by class and title, and posts it a close only when it
    // belongs to this process.
    unsafe {
        let Ok(found) = FindWindowW(w!("#32770"), w!("Orca")) else { return };
        let mut process = 0u32;
        GetWindowThreadProcessId(found, Some(&mut process));
        if process == GetCurrentProcessId() {
            let _ = PostMessageW(Some(found), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use orca_app::startup::{Failure, Snapshot, Stall};

    use super::{Kind, failed, no_window, stalled, wanted};

    fn report(stalled: Option<Stall>, failed: Option<Failure>) -> Snapshot {
        Snapshot {
            revision: 1,
            completed: 0,
            total: 5,
            stages: Vec::new(),
            stalled,
            failed,
            splash_painted_ms: None,
            revealed_ms: None,
        }
    }

    #[test]
    fn the_words_are_the_loading_windows() {
        let (label, detail) = stalled(&Stall { stage: "page", after_ms: 10_400 });
        assert_eq!(label, "Still loading");
        assert_eq!(
            detail,
            "Startup has taken 10 seconds. It is waiting for the interface to load."
        );
        let (_, one) = stalled(&Stall { stage: "interface", after_ms: 1_000 });
        assert!(one.starts_with("Startup has taken 1 second. "), "{one}");
        let (label, detail) = failed(&Failure { step: "open_main", detail: "no card".to_owned() });
        assert_eq!(label, "Loading stopped");
        assert_eq!(detail, "Orca couldn't start: the main window couldn't be opened (no card).");
        assert_eq!(
            no_window("no Direct3D 12").1,
            "Orca couldn't start: the main window couldn't be opened (no Direct3D 12)."
        );
        let (_, other) = stalled(&Stall { stage: "later", after_ms: 2_000 });
        assert!(other.ends_with("waiting for the startup step \"later\"."), "{other}");
    }

    #[test]
    fn a_stall_for_the_night_sky_is_no_notice_and_a_failure_is_first() {
        assert_eq!(wanted(&report(None, None)), None);
        assert_eq!(wanted(&report(Some(Stall { stage: "sky", after_ms: 10_000 }), None)), None);
        let page = Stall { stage: "page", after_ms: 10_000 };
        assert!(matches!(wanted(&report(Some(page.clone()), None)), Some(Kind::Stalled(_))));
        let failure = Failure { step: "show_main", detail: "x".into() };
        assert!(matches!(wanted(&report(Some(page), Some(failure))), Some(Kind::Failed(_))));
    }
}

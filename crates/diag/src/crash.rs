// <wtl> project: orca | file: crates/diag/src/crash.rs | author: watchthelight </wtl>
//! Notes about the way Orca ended, when it ended badly, and what the next start does with them.
//!
//! Two ways are caught. A panic, which in a release build ends the process at once, runs the
//! hook installed here first: it writes the message, the place in the code and the stack. An
//! exception that nothing handles, an access violation for example, reaches the filter in
//! `native.rs`, which writes the exception code and the module and offset it happened at.
//! Nothing leaves the computer here. At the next start the window asks the listener about the
//! oldest note ([`pending`]); they send it with [`crate::report`] or throw it away ([`forget`]).
//!
//! Not caught: the browser's own processes, which WebView2 runs and restarts by itself, and an
//! end by the task manager or a power cut.

use std::fmt::Write as _;
use std::path::PathBuf;

use serde::Serialize;

use crate::scrub::scrub;

/// At most this many notes are kept. The oldest go first.
const KEEP: usize = 5;
/// The stack is kept to this many lines.
const STACK_LINES: usize = 60;

/// The folder of the notes, in the data folder.
pub fn folder() -> Option<PathBuf> {
    crate::data_dir().map(|dir| dir.join("crashes"))
}

/// One note, as the crash window shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Note {
    /// The file's name, which is how the window names it back.
    pub id: String,
    /// When Orca ended, in milliseconds since 1970.
    pub when_ms: u64,
    /// `panic` or `native`.
    pub kind: &'static str,
    /// The note itself, scrubbed.
    pub text: String,
}

fn valid(id: &str) -> bool {
    id.starts_with("crash-")
        && id.ends_with(".txt")
        && id.len() < 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// Installs the panic hook and, on Windows, the exception filter. Call once, first thing.
pub fn install() {
    let Some(folder) = folder() else { return };
    let _ = std::fs::create_dir_all(&folder);
    #[cfg(windows)]
    crate::native::install(&folder);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let when = crate::unix_ms();
        let mut text = String::new();
        let _ = writeln!(text, "Orca {} ended by a panic", crate::VERSION);
        let _ = writeln!(text, "time: {}", crate::utc(when));
        let _ = writeln!(text, "thread: {}", std::thread::current().name().unwrap_or("unnamed"));
        if let Some(place) = info.location() {
            let _ = writeln!(text, "where: {}:{}", place.file(), place.line());
        }
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".to_owned());
        let _ = writeln!(text, "message: {message}");
        let _ = writeln!(text, "stack:");
        let stack = std::backtrace::Backtrace::force_capture().to_string();
        for line in stack.lines().take(STACK_LINES) {
            let _ = writeln!(text, "{line}");
        }
        // Thread names and source locations can carry private data too.
        let _ = std::fs::write(folder.join(format!("crash-{when}.txt")), scrub(&text));
        log::error!(target: "orca::crash", "panic: {}", scrub(&message));
        log::logger().flush();
        previous(info);
    }));
}

fn when_of(id: &str) -> u64 {
    id.trim_start_matches("crash-")
        .split(['-', '.'])
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0)
}

/// The notes on disk, oldest first. Beyond [`KEEP`] the oldest are removed.
fn notes() -> Vec<String> {
    let Some(folder) = folder() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&folder) else { return Vec::new() };
    let mut ids: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|id| valid(id))
        .collect();
    ids.sort_by_key(|id| when_of(id));
    while ids.len() > KEEP {
        let id = ids.remove(0);
        let _ = std::fs::remove_file(folder.join(id));
    }
    ids
}

/// The oldest note nobody has decided about yet.
pub fn pending() -> Option<Note> {
    let folder = folder()?;
    let id = notes().into_iter().next()?;
    let text = std::fs::read_to_string(folder.join(&id)).ok()?;
    let kind = if id.ends_with("-native.txt") { "native" } else { "panic" };
    Some(Note { when_ms: when_of(&id), kind, text: scrub(&text), id })
}

/// The note with this id, scrubbed, for a report.
pub fn read(id: &str) -> Option<Note> {
    if !valid(id) {
        return None;
    }
    let text = std::fs::read_to_string(folder()?.join(id)).ok()?;
    let kind = if id.ends_with("-native.txt") { "native" } else { "panic" };
    Some(Note { id: id.to_owned(), when_ms: when_of(id), kind, text: scrub(&text) })
}

/// Throws a note away. An id that is not one of the notes' names does nothing.
pub fn forget(id: &str) {
    if valid(id)
        && let Some(folder) = folder()
    {
        let _ = std::fs::remove_file(folder.join(id));
    }
}

/// Ends the process the way a fault in native code would, to try the filter. Debug builds only.
#[cfg(all(windows, debug_assertions))]
pub fn dev_native_fault() {
    crate::native::fault();
}

#[cfg(test)]
mod tests {
    use super::{valid, when_of};

    #[test]
    fn only_note_names_are_ids() {
        assert!(valid("crash-1797183714508.txt"));
        assert!(valid("crash-1797183714508-native.txt"));
        for not_one in
            ["../x.txt", "crash-1\\..\\a.txt", "crash-1.exe", "notes.txt", "crash-1/.txt"]
        {
            assert!(!valid(not_one), "{not_one}");
        }
        assert_eq!(when_of("crash-1797183714508-native.txt"), 1_797_183_714_508);
    }
}

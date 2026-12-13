// <wtl> project: orca | file: apps/desktop/src-tauri/src/diag.rs | author: watchthelight </wtl>
//! The commands behind "Send logs", the crash window and the usage counts, on top of
//! `orca_diag`. Every report is built here from what the window showed and is sent only when
//! the listener presses Send. The usage report, once switched on, goes at most once a day by
//! itself.

use std::time::Duration;

use orca_diag::{crash, logfile, report, usage};
use serde::{Deserialize, Serialize};

/// The end of the log a "Send logs" report carries.
const LOG_BYTES: usize = 256 * 1024;
/// The end of the log a crash report carries, when the listener leaves it in.
const CRASH_LOG_BYTES: usize = 64 * 1024;
/// The most a listener's own words in a report may hold.
const MAX_NOTE: usize = 4000;
/// How long after a start the usage report waits, so that it never slows a start down.
const USAGE_AFTER: Duration = Duration::from_secs(90);

/// Starts the log and the crash notes. First thing at start.
pub fn start() {
    logfile::start();
    crash::install();
    log::info!(target: "orca::shell", "Orca {} starting on Windows build {}", orca_diag::VERSION, windows_build());
}

/// The Windows build, for example `26200`, from the registry. Empty when it cannot be read.
pub fn windows_build() -> String {
    windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuild"))
        .unwrap_or_default()
}

fn cut(text: &str, limit: usize) -> String {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// A reply address the listener typed, when it looks like one. Anything else is dropped.
fn reply_to(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let looks = typed.len() <= 254
        && typed.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty() && host.contains('.') && !typed.contains(char::is_whitespace)
        });
    looks.then(|| typed.to_owned())
}

#[derive(Debug, Serialize)]
struct LogsReport {
    version: &'static str,
    windows_build: String,
    note: String,
    reply_to: Option<String>,
    log: String,
}

#[derive(Debug, Serialize)]
struct CrashReport {
    version: &'static str,
    windows_build: String,
    kind: &'static str,
    when: String,
    crash: String,
    note: String,
    reply_to: Option<String>,
    log: Option<String>,
}

/// What "Send logs" would send, for the window to show before anything goes.
#[derive(Debug, Serialize)]
pub struct LogsPreview {
    pub log: String,
    pub windows_build: String,
    pub version: &'static str,
}

pub fn logs_preview() -> LogsPreview {
    LogsPreview {
        log: logfile::recent(LOG_BYTES),
        windows_build: windows_build(),
        version: orca_diag::VERSION,
    }
}

/// What the listener filled in, from the window.
#[derive(Debug, Deserialize)]
pub struct Typed {
    pub note: String,
    pub reply_to: String,
}

pub async fn logs_send(typed: Typed) -> Result<String, String> {
    let body = LogsReport {
        version: orca_diag::VERSION,
        windows_build: windows_build(),
        note: cut(&typed.note, MAX_NOTE),
        reply_to: reply_to(&typed.reply_to),
        log: logfile::recent(LOG_BYTES),
    };
    let reference = report::send(report::Kind::Logs, &body).await.map_err(|e| e.to_string())?;
    log::info!(target: "orca::shell", "logs sent, reference {reference}");
    Ok(reference)
}

pub fn crash_pending() -> Option<crash::Note> {
    crash::pending()
}

pub async fn crash_send(id: String, typed: Typed, with_log: bool) -> Result<String, String> {
    let note = crash::read(&id).ok_or("that crash note is gone")?;
    let body = CrashReport {
        version: orca_diag::VERSION,
        windows_build: windows_build(),
        kind: note.kind,
        when: orca_diag::utc(note.when_ms),
        crash: note.text,
        note: cut(&typed.note, MAX_NOTE),
        reply_to: reply_to(&typed.reply_to),
        log: with_log.then(|| logfile::recent(CRASH_LOG_BYTES)),
    };
    let reference = report::send(report::Kind::Crash, &body).await.map_err(|e| e.to_string())?;
    crash::forget(&id);
    usage::count(|counts| counts.crashes += 1);
    log::info!(target: "orca::shell", "crash note sent, reference {reference}");
    Ok(reference)
}

pub fn crash_forget(id: &str) {
    crash::forget(id);
    usage::count(|counts| counts.crashes += 1);
}

/// Whether the usage counts are on, and what the next report would hold.
#[derive(Debug, Serialize)]
pub struct UsageState {
    pub enabled: bool,
    pub preview: usage::Counts,
}

pub fn usage_state() -> UsageState {
    UsageState { enabled: usage::enabled(), preview: usage::preview(&windows_build()) }
}

pub fn usage_set(on: bool) {
    usage::set_enabled(on);
    log::info!(target: "orca::shell", "usage counts switched {}", if on { "on" } else { "off" });
}

/// Sends the usage report when one is due, a while after the start. Does nothing while the
/// counts are off.
pub fn send_usage_later() {
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(USAGE_AFTER).await;
        let Some(counts) = usage::due(&windows_build(), orca_diag::unix_ms()) else { return };
        match report::send(report::Kind::Usage, &counts).await {
            Ok(_) => usage::sent(orca_diag::unix_ms()),
            Err(error) => log::info!(target: "orca::shell", "usage report not sent: {error}"),
        }
    });
}

/// `ORCA_DEV_CRASH=panic` or `native`: end this copy that way a few seconds after the start, to
/// try the crash window on the next one. Debug builds only.
#[cfg(debug_assertions)]
pub fn dev_crash() {
    let Ok(how) = std::env::var("ORCA_DEV_CRASH") else { return };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        match how.as_str() {
            "native" => crash::dev_native_fault(),
            _ => panic!("ORCA_DEV_CRASH asked for a panic"),
        }
    });
}

#[cfg(not(debug_assertions))]
pub fn dev_crash() {}

#[cfg(test)]
mod tests {
    use super::reply_to;

    #[test]
    fn only_an_address_is_kept_as_one() {
        assert_eq!(reply_to(" you@example.com ").as_deref(), Some("you@example.com"));
        assert_eq!(reply_to("no address"), None);
        assert_eq!(reply_to("a@b"), None);
        assert_eq!(reply_to("a you@example.com"), None);
    }
}

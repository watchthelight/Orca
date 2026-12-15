// <wtl> project: orca | file: crates/diag/src/lib.rs | author: watchthelight </wtl>
//! What Orca keeps about its own running, and what a listener may choose to send about it.
//!
//! - [`logfile`]: Orca's log. Only Orca's own crates write to it, never the network stack under
//!   it, and every line goes through [`scrub`] first. Two files of at most 1 MiB each, in the
//!   data folder, and nothing leaves the computer from here.
//! - [`crash`]: a note on disk when Orca ends by a panic or by an exception Windows would end it
//!   for. The next start offers it to the listener, who may send it or throw it away.
//! - [`report`]: the one way anything here leaves the computer: a report the listener sends
//!   from the crash window, from "Send logs", or the usage counts they switched on. Each goes to
//!   Orca's report service, `api.orca.watchthelight.org`, and nowhere else.
//! - [`usage`]: the counts the usage report is made of.

pub mod crash;
pub mod logfile;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod process;
pub mod report;
pub mod scrub;
pub mod usage;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The identifier in tauri.conf.json, which names the data folder.
pub const IDENTIFIER: &str = "org.watchthelight.orca";

/// The version this program was built as.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Orca's data folder, `%LOCALAPPDATA%\org.watchthelight.orca`: the same folder Tauri gives the
/// shell, worked out here so that the log can start before Tauri does.
pub fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let folder = PathBuf::from(base).join(IDENTIFIER);
    // A development build keeps its log, crash notes and usage counts apart, in `dev`: a test
    // copy that fails must never put its crash note in front of the Orca the person uses.
    Some(if cfg!(debug_assertions) { folder.join("dev") } else { folder })
}

/// Waits until the process `pid` has ended, for at most `limit`. True when it has, or when there
/// is no such process. A copy of Orca started by an update waits for the copy it replaces, so
/// the two never hold the window's browser at the same time.
#[cfg(windows)]
pub fn wait_for_exit(pid: u32, limit: std::time::Duration) -> bool {
    process::wait_for_exit(pid, limit)
}

#[cfg(not(windows))]
pub fn wait_for_exit(_pid: u32, _limit: std::time::Duration) -> bool {
    true
}

/// Puts the calling thread behind everything else on the computer, in processor time and in its
/// reads and writes of the disk, for work nobody waits on. True when Windows took it.
#[cfg(windows)]
pub fn behind_everything() -> bool {
    process::behind_everything()
}

#[cfg(not(windows))]
pub fn behind_everything() -> bool {
    false
}

/// Milliseconds since 1970, or 0 on a clock before it.
pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// `2026-12-13T17:04:05.123Z` for a time in milliseconds since 1970.
pub fn utc(ms: u64) -> String {
    let seconds = ms / 1000;
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let rest = seconds % 86_400;
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::utc;

    #[test]
    fn times_read_as_utc_dates() {
        assert_eq!(utc(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(utc(1_797_183_714_508), "2026-12-13T17:41:54.508Z");
        assert_eq!(utc(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }
}

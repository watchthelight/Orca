// <wtl> project: orca | file: crates/diag/src/usage.rs | author: watchthelight </wtl>
//! The usage counts, for a listener who switched them on. Off until they do.
//!
//! While off, nothing is counted and nothing is kept. While on, a few counts are kept in
//! `usage.json` in the data folder, and at most once a day they are sent as one report and set
//! back to zero. A report carries no id of any kind: two reports from one computer cannot be
//! told apart from two reports from two computers. What a report holds is [`Counts`], and the
//! settings show it as it is before anything is sent.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// A day, the least time between two reports.
pub const EVERY_MS: u64 = 24 * 60 * 60 * 1000;

/// One Pod, as it is counted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PodCount {
    /// `host` or `guest`.
    pub role: String,
    /// This side's service and the other side's, for example `tidal-spotify`.
    pub services: String,
    /// How long it lasted, rounded up to 5 minutes.
    pub minutes: u32,
    /// How many times this side corrected its player to keep in step.
    pub corrections: u32,
    /// The middle of the drift readings, in milliseconds, rounded to 5.
    pub median_drift_ms: u32,
}

/// What a usage report holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Counts {
    pub version: String,
    /// The Windows build, for example `26200`.
    pub windows_build: String,
    pub pods: Vec<PodCount>,
    pub searches: u32,
    pub links_pasted: u32,
    pub compact_player: u32,
    pub crashes: u32,
}

impl Counts {
    fn is_empty(&self) -> bool {
        self.pods.is_empty()
            && self.searches == 0
            && self.links_pasted == 0
            && self.compact_player == 0
            && self.crashes == 0
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    enabled: bool,
    last_sent_ms: u64,
    counts: Counts,
}

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> Option<PathBuf> {
    crate::data_dir().map(|dir| dir.join("usage.json"))
}

fn load() -> Kept {
    file()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(kept: &Kept) {
    if let Some(path) = file()
        && let Ok(bytes) = serde_json::to_vec_pretty(kept)
    {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, bytes);
    }
}

/// Whether the listener switched the counts on.
pub fn enabled() -> bool {
    let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    load().enabled
}

/// Switches the counts on or off. Off throws away whatever was counted and not sent.
pub fn set_enabled(on: bool) {
    let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kept = load();
    kept.enabled = on;
    if !on {
        kept.counts = Counts::default();
    }
    if on || file().is_some_and(|path| path.exists()) {
        save(&kept);
    }
}

/// Counts something, when the counts are on. Does nothing at all while they are off.
pub fn count(change: impl FnOnce(&mut Counts)) {
    let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kept = load();
    if !kept.enabled {
        return;
    }
    change(&mut kept.counts);
    save(&kept);
}

/// What the next report would hold, for the settings to show.
pub fn preview(windows_build: &str) -> Counts {
    let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut counts = load().counts;
    counts.version = crate::VERSION.to_owned();
    counts.windows_build = windows_build.to_owned();
    counts
}

/// The report that is due, if the counts are on, a day has passed since the last one and
/// something was counted. [`sent`] is called once it went out.
pub fn due(windows_build: &str, now_ms: u64) -> Option<Counts> {
    let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = load();
    if !kept.enabled
        || now_ms.saturating_sub(kept.last_sent_ms) < EVERY_MS
        || kept.counts.is_empty()
    {
        return None;
    }
    let mut counts = kept.counts;
    counts.version = crate::VERSION.to_owned();
    counts.windows_build = windows_build.to_owned();
    Some(counts)
}

/// The report went out: the counts start again from zero.
pub fn sent(now_ms: u64) {
    let _held = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kept = load();
    kept.last_sent_ms = now_ms;
    kept.counts = Counts::default();
    save(&kept);
}

/// Rounds a Pod's length up to 5 minutes, so a report does not tell when somebody stopped.
pub fn minutes(ms: u64) -> u32 {
    let minutes = ms.div_ceil(60_000);
    u32::try_from(minutes.div_ceil(5) * 5).unwrap_or(u32::MAX)
}

/// The middle of the drift readings, in whole milliseconds rounded to 5.
pub fn median_drift(readings: &mut [f64]) -> u32 {
    if readings.is_empty() {
        return 0;
    }
    for reading in readings.iter_mut() {
        *reading = reading.abs();
    }
    readings.sort_by(f64::total_cmp);
    let middle = readings[readings.len() / 2];
    // Readings are milliseconds; a cast of a rounded, clamped value.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ms = (middle.min(60_000.0) / 5.0).round() as u32 * 5;
    ms
}

#[cfg(test)]
mod tests {
    use super::{median_drift, minutes};

    #[test]
    fn lengths_and_drift_are_rounded() {
        assert_eq!(minutes(1), 5);
        assert_eq!(minutes(5 * 60_000), 5);
        assert_eq!(minutes(5 * 60_000 + 1), 10);
        assert_eq!(median_drift(&mut [12.0, -3.0, 40.0]), 10);
        assert_eq!(median_drift(&mut []), 0);
    }
}

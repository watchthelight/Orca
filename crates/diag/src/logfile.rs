// <wtl> project: orca | file: crates/diag/src/logfile.rs | author: watchthelight </wtl>
//! Orca's log: `logs\orca.log` in the data folder, and `logs\orca.1.log` with what came before.
//!
//! A file that would pass 1 MiB becomes `orca.1.log`, so the two hold at most 2 MiB. Only
//! messages whose target starts with `orca` are kept: Orca's own crates and the page. The
//! network stack under the Pods logs through another facade and is not heard here at all; its
//! lines name addresses. Each line is scrubbed ([`crate::scrub`]) before it is written.
//!
//! The file stays on the computer. "Send logs" reads the end of it into a report the listener
//! sees before it is sent ([`recent`]).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::scrub::scrub;

/// The size at which the log moves on to a fresh file.
pub const MAX_BYTES: u64 = 1024 * 1024;
/// The longest a single message is kept.
const MAX_LINE: usize = 2000;
const CURRENT: &str = "orca.log";
const OLDER: &str = "orca.1.log";

/// The folder of the log, in the data folder.
pub fn folder() -> Option<PathBuf> {
    crate::data_dir().map(|dir| dir.join("logs"))
}

#[derive(Debug)]
struct Open {
    file: File,
    size: u64,
}

#[derive(Debug)]
struct FileLog {
    folder: PathBuf,
    open: Mutex<Option<Open>>,
    mirror: bool,
}

impl FileLog {
    fn open(&self) -> Option<Open> {
        std::fs::create_dir_all(&self.folder).ok()?;
        let path = self.folder.join(CURRENT);
        let file = OpenOptions::new().create(true).append(true).open(&path).ok()?;
        let size = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        Some(Open { file, size })
    }

    fn write(&self, line: &str) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if open.is_none() {
            *open = self.open();
        }
        let Some(current) = open.as_mut() else { return };
        if current.size + line.len() as u64 > MAX_BYTES {
            *open = None;
            let _ = std::fs::rename(self.folder.join(CURRENT), self.folder.join(OLDER));
            *open = self.open();
        }
        if let Some(current) = open.as_mut()
            && current.file.write_all(line.as_bytes()).is_ok()
        {
            current.size += line.len() as u64;
        }
    }
}

impl Log for FileLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().starts_with("orca")
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let mut message = scrub(&record.args().to_string());
        if message.len() > MAX_LINE {
            let mut cut = MAX_LINE;
            while !message.is_char_boundary(cut) {
                cut -= 1;
            }
            message.truncate(cut);
            message.push_str(" [cut]");
        }
        let message = message.replace(['\r', '\n'], " ");
        let line = format!(
            "{} {:<5} {}: {}\n",
            crate::utc(crate::unix_ms()),
            record.level(),
            record.target(),
            message
        );
        if self.mirror {
            eprint!("{line}");
        }
        self.write(&line);
    }

    fn flush(&self) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(current) = open.as_mut() {
            let _ = current.file.flush();
        }
    }
}

/// Starts the log. Release builds keep Info and above, debug builds Debug and above and write
/// each line to the console too. A second call does nothing.
pub fn start() {
    let Some(folder) = folder() else { return };
    let debug = cfg!(debug_assertions);
    let logger = FileLog { folder, open: Mutex::new(None), mirror: debug };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(if debug { LevelFilter::Debug } else { LevelFilter::Info });
    }
}

/// A line from the page, kept under the target `orca::page`.
pub fn page(level: &str, message: &str) {
    let level = match level {
        "error" => Level::Error,
        "warn" => Level::Warn,
        "debug" => Level::Debug,
        _ => Level::Info,
    };
    log::log!(target: "orca::page", level, "{message}");
}

fn tail(path: &Path, limit: usize) -> String {
    let Ok(bytes) = std::fs::read(path) else { return String::new() };
    // Files from older builds can predate a scrub rule. Apply today's rules to reports,
    // then enforce the byte limit again in case a replacement was longer than its input.
    let text = scrub(&String::from_utf8_lossy(whole_lines(&bytes, limit)));
    if text.len() <= limit {
        return text;
    }
    String::from_utf8_lossy(whole_lines(text.as_bytes(), limit)).into_owned()
}

fn whole_lines(bytes: &[u8], limit: usize) -> &[u8] {
    let start = bytes.len().saturating_sub(limit);
    // Start at a whole line.
    let start = if start == 0 {
        0
    } else {
        bytes[start..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |at| start + at + 1)
    };
    &bytes[start..]
}

/// The last `limit` bytes of the log, older file first, cut at whole lines. Every line in it
/// was scrubbed when it was written.
pub fn recent(limit: usize) -> String {
    let Some(folder) = folder() else { return String::new() };
    log::logger().flush();
    let newer = tail(&folder.join(CURRENT), limit);
    if newer.len() >= limit {
        return newer;
    }
    let mut text = tail(&folder.join(OLDER), limit - newer.len());
    text.push_str(&newer);
    text
}

#[cfg(test)]
mod tests {
    use super::{FileLog, MAX_BYTES, OLDER, tail};
    use std::sync::Mutex;

    #[test]
    fn report_tails_scrub_lines_from_older_versions() {
        let path = std::env::temp_dir().join(format!("orca-old-log-{}.txt", std::process::id()));
        std::fs::write(&path, "old orca://join/K7VX4P\nauthorization=small.key\nnew event\n")
            .expect("old log");
        let report = tail(&path, 1024);
        std::fs::write(&path, "token=x\nnext\n").expect("short value");
        assert_eq!(tail(&path, 13), "next\n", "longer replacement still fits the budget");
        std::fs::remove_file(path).expect("remove old log");
        assert_eq!(report, "old [link]\nauthorization= [removed]\nnew event\n");
    }

    #[test]
    fn a_full_file_moves_aside_and_the_tail_starts_at_a_line() {
        let folder = std::env::temp_dir().join(format!("orca-diag-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let log = FileLog { folder: folder.clone(), open: Mutex::new(None), mirror: false };
        let line = format!("{}\n", "xx ".repeat(333));
        for _ in 0..=(MAX_BYTES / 1000) {
            log.write(&line);
        }
        assert!(folder.join(OLDER).exists());
        let end = tail(&folder.join(OLDER), 2500);
        assert!(end.starts_with('x') && end.len() <= 2500 && end.ends_with('\n'));
        let _ = std::fs::remove_dir_all(&folder);
    }
}

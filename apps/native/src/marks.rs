// <wtl> project: orca | file: apps/native/src/marks.rs | author: watchthelight </wtl>
//! The program's own record of its start, for whoever measures it.
//!
//! Each mark is a line on standard output that starts with `orca: startup ` and holds one JSON
//! object with every mark so far, in milliseconds since the program began:
//! `{"window_created_ms":120,"first_frame_ms":210}`. `scripts/probes/window-capture.ps1` reads
//! the last such line. A mark is made once; asking again keeps the first time.

use std::io::Write;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use serde_json::{Map, Value};

/// The marks made so far.
#[derive(Debug)]
pub struct Marks {
    launched: Instant,
    made: Mutex<Map<String, Value>>,
}

impl Marks {
    pub fn new(launched: Instant) -> Self {
        Self { launched, made: Mutex::new(Map::new()) }
    }

    /// Records that `name` happened now, and prints the line.
    pub fn mark(&self, name: &str) {
        let line = self.record(name, self.launched.elapsed().as_millis() as u64);
        if let Some(line) = line {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        }
    }

    /// Adds a mark at a time and gives the line to print, unless it was made already.
    pub fn record(&self, name: &str, at_ms: u64) -> Option<String> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        let key = format!("{name}_ms");
        if made.contains_key(&key) {
            return None;
        }
        made.insert(key, Value::from(at_ms));
        Some(format!("orca: startup {}", Value::Object(made.clone())))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::Marks;

    #[test]
    fn each_line_holds_every_mark_so_far_and_a_mark_is_made_once() {
        let marks = Marks::new(Instant::now());
        assert_eq!(
            marks.record("window_created", 120).as_deref(),
            Some(r#"orca: startup {"window_created_ms":120}"#)
        );
        assert_eq!(
            marks.record("first_frame", 210).as_deref(),
            Some(r#"orca: startup {"first_frame_ms":210,"window_created_ms":120}"#)
        );
        assert_eq!(marks.record("first_frame", 999), None);
    }
}

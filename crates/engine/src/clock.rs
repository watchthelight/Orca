// <wtl> project: orca | file: crates/engine/src/clock.rs | author: watchthelight </wtl>
//! The one clock an engine reads.
//!
//! The session crates take time as a number of microseconds. Here it is counted from the moment
//! the engine was made, on tokio's monotonic clock, so a test that pauses tokio's time controls
//! it. On the host this number is host time: it is zero when the Pod is created.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::time::Instant;

/// Microseconds since the engine was made.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    start: Instant,
    start_unix_ms: u64,
}

impl Clock {
    /// A clock that reads zero now.
    pub fn start() -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let start_unix_ms = u64::try_from(since.as_millis()).unwrap_or(u64::MAX);
        Self { start: Instant::now(), start_unix_ms }
    }

    /// What this machine's wall clock read when this clock read zero, in milliseconds since
    /// 1970. It is only for saying times and clock offsets in familiar terms. Nothing is
    /// scheduled by it.
    pub fn started_unix_ms(&self) -> u64 {
        self.start_unix_ms
    }

    /// The time now.
    pub fn micros(&self) -> u64 {
        self.at(Instant::now())
    }

    /// The time now, in milliseconds.
    pub fn millis(&self) -> u64 {
        self.micros() / 1000
    }

    /// What this clock read at `instant`. An instant from before the clock was made reads zero.
    pub fn at(&self, instant: Instant) -> u64 {
        u64::try_from(instant.saturating_duration_since(self.start).as_micros()).unwrap_or(u64::MAX)
    }

    /// The instant at which this clock reads `micros`.
    pub fn instant(&self, micros: u64) -> Instant {
        self.start + Duration::from_micros(micros)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn counts_from_its_start_and_back_again() {
        let before = Instant::now();
        tokio::time::advance(Duration::from_millis(5)).await;
        let clock = Clock::start();
        assert_eq!(clock.micros(), 0);
        tokio::time::advance(Duration::from_micros(1_234_567)).await;
        assert_eq!(clock.micros(), 1_234_567);
        assert_eq!(clock.millis(), 1_234);
        assert_eq!(clock.at(before), 0);
        assert_eq!(clock.at(clock.instant(42_000)), 42_000);
    }
}

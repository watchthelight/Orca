// <wtl> project: orca | file: crates/sync/src/latency.rs | author: watchthelight </wtl>
//! A running estimate of how long a player takes to do what it is told.

/// A smoothed time in milliseconds, learned from what was measured and kept inside fixed bounds.
///
/// Each new measurement moves the estimate a part of the way toward itself, so one slow answer
/// does not throw it off and a lasting change is followed within a few measurements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Latency {
    value_ms: f32,
    least_ms: f32,
    most_ms: f32,
    measured: u32,
}

/// The share of the way the estimate moves toward a new measurement.
const WEIGHT: f32 = 0.3;

impl Latency {
    /// An estimate that starts at `start_ms` and stays between the two bounds.
    pub fn new(start_ms: i32, least_ms: i32, most_ms: i32) -> Self {
        let (least_ms, most_ms) = (least_ms.min(most_ms) as f32, most_ms.max(least_ms) as f32);
        Self {
            value_ms: (start_ms as f32).clamp(least_ms, most_ms),
            least_ms,
            most_ms,
            measured: 0,
        }
    }

    /// Take one measurement.
    pub fn record(&mut self, measured_ms: i32) {
        let measured = (measured_ms as f32).clamp(self.least_ms, self.most_ms);
        // The first measurement replaces the starting guess outright.
        let weight = if self.measured == 0 { 1.0 } else { WEIGHT };
        self.value_ms += weight * (measured - self.value_ms);
        self.measured = self.measured.saturating_add(1);
    }

    /// Move the estimate by a part of an error that was seen after acting on it.
    pub fn adjust(&mut self, error_ms: i32) {
        self.value_ms =
            (self.value_ms + WEIGHT * error_ms as f32).clamp(self.least_ms, self.most_ms);
        self.measured = self.measured.saturating_add(1);
    }

    /// Take a value outright, for when it is known better than by one measurement among many.
    pub fn replace(&mut self, value_ms: i32) {
        self.value_ms = (value_ms as f32).clamp(self.least_ms, self.most_ms);
        self.measured = self.measured.saturating_add(1);
    }

    /// Start from another guess. It is ignored once anything was measured.
    pub fn guess(&mut self, start_ms: i32) {
        if self.measured == 0 {
            self.value_ms = (start_ms as f32).clamp(self.least_ms, self.most_ms);
        }
    }

    /// The estimate, rounded to a millisecond.
    pub fn ms(&self) -> i32 {
        self.value_ms.round() as i32
    }

    /// How many measurements went into it. Zero means it is still the starting guess.
    pub const fn measured(&self) -> u32 {
        self.measured
    }
}

#[cfg(test)]
mod tests {
    use super::Latency;

    #[test]
    fn the_first_measurement_replaces_the_guess_and_later_ones_pull() {
        let mut latency = Latency::new(100, 0, 1000);
        assert_eq!((latency.ms(), latency.measured()), (100, 0));
        latency.record(300);
        assert_eq!(latency.ms(), 300);
        latency.record(400);
        assert_eq!(latency.ms(), 330);
        latency.record(5000);
        assert_eq!(latency.ms(), 531);
    }

    #[test]
    fn an_adjustment_moves_part_of_the_way_and_stays_in_bounds() {
        let mut latency = Latency::new(100, -200, 200);
        latency.adjust(-100);
        assert_eq!(latency.ms(), 70);
        for _ in 0..40 {
            latency.adjust(500);
        }
        assert_eq!(latency.ms(), 200);
    }

    #[test]
    fn a_guess_counts_only_until_something_was_measured() {
        let mut latency = Latency::new(30, -300, 1500);
        latency.guess(220);
        assert_eq!((latency.ms(), latency.measured()), (220, 0));
        latency.replace(260);
        latency.guess(30);
        assert_eq!((latency.ms(), latency.measured()), (260, 1));
    }
}

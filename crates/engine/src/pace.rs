// <wtl> project: orca | file: crates/engine/src/pace.rs | author: watchthelight </wtl>
//! A limit on how often something is done: so many a second, and a few at once after a pause.

/// A token bucket on the engine's clock. It starts full.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bucket {
    /// What one use costs, in microseconds of saved-up time.
    cost: u64,
    /// The most that can be saved up.
    full: u64,
    saved: u64,
    at: u64,
}

impl Bucket {
    /// At most `per_second` uses a second in the long run, and `burst` in one go.
    pub(crate) const fn new(per_second: u32, burst: u32) -> Self {
        let cost = 1_000_000 / per_second as u64;
        let full = cost * burst as u64;
        Self { cost, full, saved: full, at: 0 }
    }

    fn fill(&mut self, now: u64) {
        self.saved = self.saved.saturating_add(now.saturating_sub(self.at)).min(self.full);
        self.at = self.at.max(now);
    }

    /// Uses one, if one is there.
    pub(crate) fn take(&mut self, now: u64) -> bool {
        self.fill(now);
        if self.saved >= self.cost {
            self.saved -= self.cost;
            true
        } else {
            false
        }
    }

    /// When the next one is there.
    pub(crate) fn ready_at(&mut self, now: u64) -> u64 {
        self.fill(now);
        now.saturating_add(self.cost.saturating_sub(self.saved))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_then_a_steady_pace() {
        let mut bucket = Bucket::new(10, 3);
        assert!(bucket.take(0) && bucket.take(0) && bucket.take(0));
        assert!(!bucket.take(0));
        assert_eq!(bucket.ready_at(0), 100_000);
        assert!(!bucket.take(99_999));
        assert!(bucket.take(100_000));
        assert!(!bucket.take(100_000));
        // A long pause saves up no more than the burst.
        assert!(bucket.take(60_000_000) && bucket.take(60_000_000) && bucket.take(60_000_000));
        assert!(!bucket.take(60_000_000));
    }
}

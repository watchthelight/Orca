// <wtl> project: orca | file: crates/transport/src/gate.rs | author: watchthelight </wtl>
//! The two limits on new connections: how many arrive in a window of time, and how many are
//! unadmitted at once.

use std::{collections::VecDeque, time::Duration};

use tokio::time::Instant;

/// Why a connection was turned away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Denied {
    /// Too many connections in the window.
    Rate,
    /// Too many unadmitted connections at once.
    Busy,
}

#[derive(Debug)]
pub(crate) struct Gate {
    window: Duration,
    per_window: usize,
    max_active: usize,
    recent: VecDeque<Instant>,
    active: usize,
}

impl Gate {
    pub(crate) const fn new(window: Duration, per_window: usize, max_active: usize) -> Self {
        Self { window, per_window, max_active, recent: VecDeque::new(), active: 0 }
    }

    /// Asks to let one more connection in. When `rate_limited` is false the window is not
    /// applied (and the connection is not counted in it): only the number at once is.
    pub(crate) fn try_enter(&mut self, now: Instant, rate_limited: bool) -> Result<(), Denied> {
        while self.recent.front().is_some_and(|at| now.duration_since(*at) >= self.window) {
            self.recent.pop_front();
        }
        if self.active >= self.max_active {
            return Err(Denied::Busy);
        }
        if rate_limited {
            if self.recent.len() >= self.per_window {
                return Err(Denied::Rate);
            }
            self.recent.push_back(now);
        }
        self.active += 1;
        Ok(())
    }

    /// A connection that was let in is admitted, or gone.
    pub(crate) const fn leave(&mut self) {
        self.active = self.active.saturating_sub(1);
    }

    #[cfg(test)]
    pub(crate) const fn active(&self) -> usize {
        self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate() -> Gate {
        Gate::new(Duration::from_secs(10), 10, 4)
    }

    #[test]
    fn at_most_four_at_once() {
        let now = Instant::now();
        let mut gate = gate();
        for _ in 0..4 {
            assert_eq!(gate.try_enter(now, true), Ok(()));
        }
        assert_eq!(gate.try_enter(now, true), Err(Denied::Busy));
        gate.leave();
        assert_eq!(gate.try_enter(now, true), Ok(()));
        assert_eq!(gate.active(), 4);
    }

    #[test]
    fn ten_in_any_ten_seconds() {
        let start = Instant::now();
        let mut gate = gate();
        for i in 0..10u64 {
            assert_eq!(gate.try_enter(start + Duration::from_millis(i * 100), true), Ok(()));
            gate.leave();
        }
        assert_eq!(
            gate.try_enter(start + Duration::from_secs(5), true),
            Err(Denied::Rate),
            "the eleventh within ten seconds"
        );
        // The first one is ten seconds old at 10.0 s and drops out of the window.
        assert_eq!(gate.try_enter(start + Duration::from_secs(10), true), Ok(()));
        gate.leave();
        // Now the window holds the entries from 0.1 s to 0.9 s and the one at 10.0 s.
        assert_eq!(gate.try_enter(start + Duration::from_millis(10_050), true), Err(Denied::Rate));
        assert_eq!(gate.try_enter(start + Duration::from_millis(10_100), true), Ok(()));
    }

    #[test]
    fn the_window_can_be_skipped() {
        let now = Instant::now();
        let mut gate = gate();
        for _ in 0..50 {
            assert_eq!(gate.try_enter(now, false), Ok(()));
            gate.leave();
        }
        assert_eq!(gate.try_enter(now, true), Ok(()), "unlimited entries were not counted");
    }

    #[test]
    fn a_refused_connection_does_not_count() {
        let now = Instant::now();
        let mut gate = Gate::new(Duration::from_secs(10), 2, 1);
        assert_eq!(gate.try_enter(now, true), Ok(()));
        assert_eq!(gate.try_enter(now, true), Err(Denied::Busy));
        assert_eq!(gate.try_enter(now, true), Err(Denied::Busy));
        gate.leave();
        assert_eq!(gate.try_enter(now, true), Ok(()), "the busy refusals were not counted");
    }
}

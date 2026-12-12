// <wtl> project: orca | file: crates/session/src/ops.rs | author: watchthelight </wtl>
//! Small parts of the host's bookkeeping: the memory of answered intents, the rate limit for the
//! guest's intents, and the numbers a shuffle draws.

use std::collections::{HashMap, VecDeque};

use orca_protocol::{HostMicros, OpId, Outcome, RejectReason};

/// How many answers the host remembers.
pub const REMEMBERED_OPS: usize = 1024;

/// Intents the guest may send per second in the long run.
pub const INTENTS_PER_SECOND: u64 = 20;

/// Intents the guest may send at once after a quiet time.
pub const INTENT_BURST: u64 = 40;

/// The answer an intent got.
pub(crate) type Answer = (Outcome, Option<RejectReason>);

/// The answers to the last intents, by operation id. An intent that arrives a second time, which
/// happens when the guest sends it again after a reconnect, gets its first answer and changes
/// nothing.
#[derive(Clone, Debug, Default)]
pub(crate) struct OpMemory {
    order: VecDeque<OpId>,
    answers: HashMap<OpId, Answer>,
}

impl OpMemory {
    pub(crate) fn get(&self, op: OpId) -> Option<Answer> {
        self.answers.get(&op).copied()
    }

    pub(crate) fn put(&mut self, op: OpId, answer: Answer) {
        if self.answers.insert(op, answer).is_some() {
            return;
        }
        self.order.push_back(op);
        if self.order.len() > REMEMBERED_OPS
            && let Some(oldest) = self.order.pop_front()
        {
            self.answers.remove(&oldest);
        }
    }
}

/// One token is a thousand of these, so that the refill can be counted in whole numbers.
const PARTS: u64 = 1000;

/// Microseconds in which one part of a token comes back.
const MICROS_PER_PART: u64 = 1_000_000 / (INTENTS_PER_SECOND * PARTS);

/// A token bucket on host time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bucket {
    parts: u64,
    filled_at: HostMicros,
}

impl Bucket {
    pub(crate) const fn new(now: HostMicros) -> Self {
        Self { parts: INTENT_BURST * PARTS, filled_at: now }
    }

    /// Takes one token if there is one.
    pub(crate) fn take(&mut self, now: HostMicros) -> bool {
        let gained = now.saturating_sub(self.filled_at) / MICROS_PER_PART;
        self.filled_at += gained * MICROS_PER_PART;
        self.parts = self.parts.saturating_add(gained);
        if self.parts >= INTENT_BURST * PARTS {
            self.parts = INTENT_BURST * PARTS;
            self.filled_at = now;
        }
        if self.parts < PARTS {
            return false;
        }
        self.parts -= PARTS;
        true
    }
}

/// SplitMix64. A shuffle needs numbers nobody can call unfair, not numbers nobody can guess.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `n`. Zero when `n` is zero.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        let Ok(bound) = u64::try_from(n) else {
            return 0;
        };
        if bound == 0 {
            return 0;
        }
        usize::try_from(self.next() % bound).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bucket_gives_a_burst_and_then_the_steady_rate() {
        let mut bucket = Bucket::new(0);
        let burst = (0..100).filter(|_| bucket.take(0)).count();
        assert_eq!(burst, 40);
        // One second later twenty more have come back, and no more than that.
        let later = (0..100).filter(|_| bucket.take(1_000_000)).count();
        assert_eq!(later, 20);
        // A long quiet time fills it to the burst, not beyond.
        let after_a_minute = (0..100).filter(|_| bucket.take(61_000_000)).count();
        assert_eq!(after_a_minute, 40);
    }

    #[test]
    fn the_memory_forgets_the_oldest_answer_first() {
        let mut memory = OpMemory::default();
        for n in 0..=REMEMBERED_OPS {
            memory.put(OpId::from_u128(n as u128 + 1), (Outcome::Applied, None));
        }
        assert!(memory.get(OpId::from_u128(1)).is_none());
        assert!(memory.get(OpId::from_u128(2)).is_some());
        assert_eq!(memory.order.len(), REMEMBERED_OPS);
    }

    #[test]
    fn a_draw_stays_below_its_bound() {
        let mut rng = Rng::new(7);
        assert_eq!(rng.below(0), 0);
        assert!((0..1000).all(|_| rng.below(5) < 5));
    }
}

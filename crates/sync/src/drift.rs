// <wtl> project: orca | file: crates/sync/src/drift.rs | author: watchthelight </wtl>
//! The controller that keeps one player on the Pod's timeline.
//!
//! Both sides run one, the host for its own player too. It is fed the difference between the
//! position the player reports and the position the timeline expects, and it answers with at
//! most one thing: seek now. A player's speed cannot be changed through the interfaces Orca
//! uses, so a seek is the only correction there is, and a seek can be heard. The controller's
//! whole job is to make few of them.
//!
//! What it compares are positions that players report. It knows nothing about the sound.

use std::collections::VecDeque;

use orca_protocol::LockState;

use crate::{latency::Latency, tuning::Tuning};

/// Time a player is given to show its new position after a start, a seek or a correction, in
/// microseconds. Readings inside it are not used.
const SETTLE_US: u64 = 1_500_000;
/// The window the correction rate is counted in, in microseconds.
const MINUTE_US: u64 = 60_000_000;
/// Readings that differ by more than this among themselves are not acted on: twice the
/// threshold, and at least this many milliseconds.
const LEAST_SPREAD_MS: i64 = 300;
/// The most the cooldown is multiplied by while corrections keep being needed.
const MOST_BACKOFF: u32 = 4;
/// Where a seek is aimed ahead of the expected position before anything was learned, and the
/// bounds of what can be learned, in milliseconds. A correction is a seek in a playing player,
/// and that took 21 ms (TIDAL) and 30 ms (Spotify) to show in G0. The 129 ms that Spotify took
/// was for a paused player, which a correction never is.
const LEAD_START_MS: i32 = 30;
const LEAD_LEAST_MS: i32 = -300;
const LEAD_MOST_MS: i32 = 1500;

/// One comparison of the player with the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// Reported position minus expected position in milliseconds. Positive: the player is ahead.
    pub error_ms: i64,
    /// False when the numbers behind it cannot be relied on: the player's last report is old,
    /// or the clock estimate is stale or too wide.
    pub trusted: bool,
}

/// What the controller wants done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    /// Nothing.
    Keep,
    /// Seek to the expected position plus `lead_ms`, then call [`Controller::corrected`]. The
    /// lead makes up for the time the player takes to act.
    Seek {
        /// How far ahead of the expected position to aim, in milliseconds.
        lead_ms: i32,
    },
}

/// The drift controller of one player.
#[derive(Clone, Debug)]
pub struct Controller {
    tuning: Tuning,
    lock: LockState,
    recent: VecDeque<i64>,
    error_ms: Option<i64>,
    settle_until_us: u64,
    cooldown_until_us: u64,
    backoff: u32,
    wanted: bool,
    learning: bool,
    limited: bool,
    lead: Latency,
    corrected_at: VecDeque<u64>,
    corrections: u32,
}

impl Controller {
    /// A controller that is not following anything yet.
    pub fn new(tuning: Tuning) -> Self {
        Self {
            tuning: tuning.clamped(),
            lock: LockState::Idle,
            recent: VecDeque::new(),
            error_ms: None,
            settle_until_us: 0,
            cooldown_until_us: 0,
            backoff: 1,
            wanted: false,
            learning: false,
            limited: false,
            lead: Latency::new(LEAD_START_MS, LEAD_LEAST_MS, LEAD_MOST_MS),
            corrected_at: VecDeque::new(),
            corrections: 0,
        }
    }

    /// Change the values the controller works with. What it has learned stays.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning.clamped();
        self.recent.clear();
    }

    /// The values in use.
    pub const fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// The timeline is not playing. There is nothing to hold the player to.
    pub fn stop(&mut self) {
        self.lock = LockState::Idle;
        self.recent.clear();
        self.error_ms = None;
        self.wanted = false;
        self.learning = false;
    }

    /// The timeline started to play, or jumped: a new track, a seek, a resume, a reconnect. The
    /// player gets time to settle and may then be corrected at once.
    pub fn restart(&mut self, now_us: u64) {
        self.lock = LockState::Stabilizing;
        self.recent.clear();
        self.error_ms = None;
        self.wanted = false;
        self.learning = false;
        self.settle_until_us = now_us.saturating_add(SETTLE_US);
        self.cooldown_until_us = 0;
    }

    /// Take one comparison and say what to do.
    pub fn observe(&mut self, now_us: u64, reading: Reading) -> Advice {
        if self.lock == LockState::Idle {
            return Advice::Keep;
        }
        if !reading.trusted {
            self.lock = LockState::Holding;
            self.recent.clear();
            return Advice::Keep;
        }
        if now_us < self.settle_until_us {
            if self.lock != LockState::Correcting {
                self.lock = LockState::Stabilizing;
            }
            return Advice::Keep;
        }

        let needed = self.tuning.confirmations();
        while self.recent.len() >= needed {
            self.recent.pop_front();
        }
        self.recent.push_back(reading.error_ms);
        if self.recent.len() < needed {
            self.lock = LockState::Acquiring;
            return Advice::Keep;
        }

        let mut sorted: Vec<i64> = self.recent.iter().copied().collect();
        sorted.sort_unstable();
        let spread = sorted[sorted.len() - 1] - sorted[0];
        if spread > (2 * i64::from(self.tuning.threshold_ms)).max(LEAST_SPREAD_MS) {
            // The readings do not agree with each other. Wait for ones that do.
            self.lock = LockState::Acquiring;
            return Advice::Keep;
        }
        // The middle reading. With an even count, the one of the two middles nearer to zero, so
        // that a doubt is settled in favor of leaving the player alone.
        let upper = sorted[sorted.len() / 2];
        let error = if sorted.len() % 2 == 1 {
            upper
        } else {
            let lower = sorted[sorted.len() / 2 - 1];
            if lower.abs() < upper.abs() { lower } else { upper }
        };
        self.error_ms = Some(error);
        let size = error.unsigned_abs();

        if self.learning {
            // The first settled error after a correction is what the correction missed by.
            self.learning = false;
            if size > u64::from(self.tuning.deadband_ms) {
                self.lead.adjust(i32::try_from(-error).unwrap_or(0));
            }
        }

        let limit = if self.wanted { self.tuning.deadband_ms } else { self.tuning.threshold_ms };
        self.wanted = size > u64::from(limit);
        while self.corrected_at.front().is_some_and(|at| now_us.saturating_sub(*at) > MINUTE_US) {
            self.corrected_at.pop_front();
        }
        if !self.wanted {
            self.lock = LockState::Locked;
            self.limited = false;
            if self.corrected_at.is_empty() {
                self.backoff = 1;
            }
            return Advice::Keep;
        }
        if now_us < self.cooldown_until_us {
            self.lock = LockState::Cooldown;
            return Advice::Keep;
        }
        if self.corrected_at.len() >= self.tuning.corrections_per_minute as usize {
            self.lock = LockState::Cooldown;
            self.limited = true;
            return Advice::Keep;
        }
        self.lock = LockState::Correcting;
        Advice::Seek { lead_ms: self.lead.ms() }
    }

    /// The advised seek was sent to the player.
    pub fn corrected(&mut self, now_us: u64) {
        self.corrections = self.corrections.saturating_add(1);
        self.corrected_at.push_back(now_us);
        self.settle_until_us = now_us.saturating_add(SETTLE_US);
        self.cooldown_until_us = now_us
            .saturating_add(u64::from(self.tuning.cooldown_ms) * 1000 * u64::from(self.backoff));
        self.backoff = (self.backoff * 2).min(MOST_BACKOFF);
        self.recent.clear();
        self.wanted = false;
        self.learning = true;
        self.lock = LockState::Correcting;
    }

    /// The advised seek could not be sent. The player is left alone for a cooldown, and nothing
    /// is counted as a correction.
    pub fn failed(&mut self, now_us: u64) {
        self.cooldown_until_us = now_us.saturating_add(u64::from(self.tuning.cooldown_ms) * 1000);
        self.recent.clear();
        self.lock = LockState::Cooldown;
    }

    /// The state to show.
    pub const fn lock(&self) -> LockState {
        self.lock
    }

    /// The error the last decision rested on, in milliseconds. Positive: the player is ahead.
    pub const fn error_ms(&self) -> Option<i64> {
        self.error_ms
    }

    /// Corrections made since the controller was created.
    pub const fn corrections(&self) -> u32 {
        self.corrections
    }

    /// When the last correction was made.
    pub fn last_correction_us(&self) -> Option<u64> {
        self.corrected_at.back().copied()
    }

    /// True while a correction is wanted but the rate limit holds it back.
    pub const fn limited(&self) -> bool {
        self.limited
    }

    /// Where the next seek would be aimed ahead of the expected position, in milliseconds.
    pub fn lead_ms(&self) -> i32 {
        self.lead.ms()
    }
}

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
/// An error above this is acted on by what one report of the player says, in milliseconds. A
/// smaller one needs a second report that agrees. A single report can be off by itself: in 45
/// seconds of Spotify on 2026-12-25 one moved by 125 ms, more than the balanced threshold.
const LARGE_MS: u64 = 300;
/// A report that no later one has taken back for this long counts as agreed with, in
/// microseconds. TIDAL and the web players publish only when something changes, so a second
/// report may never come. Spotify's come about every 4.5 seconds.
const STANDS_US: u64 = 5_000_000;
/// After this many corrections in a row that did not bring the error down by half, the player
/// is left alone for `REST_US` microseconds. Another seek is one more jump and helps no more.
const MOST_USELESS: u32 = 2;
const REST_US: u64 = 60_000_000;
/// A seek that leaves the player this close did what a seek can, in milliseconds. Spotify takes
/// 114 to 240 ms over one, so where it lands scatters by about 60 either way. With Discord
/// Sync the threshold is finer than that.
const SCATTER_MS: u64 = 120;
/// The most the cooldown is multiplied by while corrections keep being needed.
const MOST_BACKOFF: u32 = 4;
/// Where a seek is aimed ahead of the expected position before anything was learned, and the
/// bounds of what can be learned, in milliseconds. A correction is a seek in a playing player.
/// TIDAL's reports say that one takes 19 to 43 ms, 30 in the middle. Spotify reports the new
/// position at once and then, 114 to 240 ms after the seek, says again where it is: by that
/// second report a seek took about 180 ms (scripts/probes/seek-lag-probe.ps1, 2026-12-12).
/// The start here fits TIDAL, and the shell passes a guess for Spotify.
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
    /// When the player published the position behind it, in microseconds on the clock the
    /// controller is given. Several readings can rest on one report.
    pub reported_us: u64,
    /// That position less the time it was published, in milliseconds: the same number for
    /// every report of a player that runs on without a jump, whatever the timeline does.
    pub place_ms: i64,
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
    /// What the last aimed seek showed the player to take, in milliseconds.
    last_took_ms: Option<i32>,
    corrected_at: VecDeque<u64>,
    corrections: u32,
    /// When the player was last told to start or to move. A report from before that says
    /// nothing about what came of it.
    moved_us: u64,
    /// The last report since then, as the time it was made and its place.
    report: Option<(u64, i64)>,
    /// The place in the report before that one.
    earlier: Option<i64>,
    /// The size of the error the last correction was made for, until it is judged.
    corrected_ms: Option<u64>,
    /// Corrections in a row that did not help.
    useless: u32,
    /// The player is left alone until this time, and the size of the error when that began.
    rest: Option<(u64, u64)>,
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
            last_took_ms: None,
            corrected_at: VecDeque::new(),
            corrections: 0,
            moved_us: 0,
            report: None,
            earlier: None,
            corrected_ms: None,
            useless: 0,
            rest: None,
        }
    }

    /// Change the values the controller works with. What it has learned stays.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning.clamped();
        self.recent.clear();
    }

    /// The local target shifted while playback continued. Comparisons and
    /// seek measurements against the previous target are no longer valid.
    /// Keep the correction budget, cooldown and learned command latency.
    pub fn retarget(&mut self) {
        // What the reports say about the player itself still holds.
        self.recent.clear();
        self.corrected_ms = None;
        self.error_ms = None;
        self.wanted = false;
        self.learning = false;
    }

    /// The values in use.
    pub const fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// How long this player is expected to take to act on a seek while it plays, in
    /// milliseconds, for as long as no seek was judged. Players differ by far more than the
    /// threshold here, so the first seek of a Pod misses without it.
    pub fn set_lead_guess(&mut self, ms: i32) {
        self.lead.guess(ms);
    }

    /// The timeline is not playing. There is nothing to hold the player to.
    pub fn stop(&mut self) {
        self.lock = LockState::Idle;
        self.forget_reports();
        self.error_ms = None;
        self.wanted = false;
        self.learning = false;
    }

    /// The timeline started to play, or jumped: a new track, a seek, a resume, a reconnect. The
    /// player gets time to settle and may then be corrected at once.
    pub fn restart(&mut self, now_us: u64) {
        self.lock = LockState::Stabilizing;
        self.forget_reports();
        self.useless = 0;
        self.rest = None;
        self.error_ms = None;
        self.wanted = false;
        self.learning = false;
        self.settle_until_us = now_us.saturating_add(SETTLE_US);
        self.cooldown_until_us = 0;
    }

    /// The running player was moved with a seek aimed with [`Controller::lead_ms`], because the
    /// timeline jumped under it or the listener asked for it. The same as a restart, and the
    /// first settled error afterwards is taken for what that seek missed by.
    pub fn aligned(&mut self, now_us: u64) {
        self.restart(now_us);
        self.learning = true;
    }

    /// The player was told to start or to move at this time. Call it before
    /// [`Controller::restart`], [`Controller::aligned`], [`Controller::corrected`] or
    /// [`Controller::unsure`], which are called when the player has answered.
    pub fn moved(&mut self, asked_us: u64) {
        self.moved_us = asked_us;
    }

    fn forget_reports(&mut self) {
        self.recent.clear();
        self.report = None;
        self.earlier = None;
        self.corrected_ms = None;
    }

    /// Notes which report a settled reading rests on.
    fn note_report(&mut self, reading: Reading) {
        if reading.reported_us <= self.moved_us {
            return;
        }
        match self.report {
            Some((at, _)) if at == reading.reported_us => return,
            Some((_, before)) => self.earlier = Some(before),
            // The first since the player was told to move. The readings so far rest on one from
            // before that.
            None => self.recent.clear(),
        }
        self.report = Some((reading.reported_us, reading.place_ms));
    }

    /// Whether the player's reports bear out an error of this size well enough to act on it.
    fn borne_out(&self, now_us: u64, reading: Reading, size: u64) -> bool {
        if reading.reported_us <= self.moved_us {
            // Nothing was published since the player was told to move. Once that has lasted,
            // the old report is all there is to go by.
            return now_us.saturating_sub(self.moved_us) >= STANDS_US;
        }
        let agreed = self.earlier.is_some_and(|before| {
            // What the report before would say about the timeline as it is now.
            let error = reading.error_ms.saturating_add(before.saturating_sub(reading.place_ms));
            let over = |error: i64| error.unsigned_abs() > u64::from(self.tuning.threshold_ms);
            before.abs_diff(reading.place_ms) <= u64::from(self.tuning.deadband_ms)
                || (error.signum() == reading.error_ms.signum()
                    && over(error)
                    && over(reading.error_ms))
        });
        size > LARGE_MS || agreed || now_us.saturating_sub(reading.reported_us) >= STANDS_US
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

        self.note_report(reading);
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

        // A report from before the seek says nothing about how the seek went.
        let answered = reading.reported_us > self.moved_us;
        // When none came for this long, none will: the seek did not move the player.
        let silent = !answered && now_us.saturating_sub(self.moved_us) >= STANDS_US;
        let mut understood = false;
        if answered && self.learning {
            // The first settled error after an aimed seek is what the seek missed by, and the
            // lead it was aimed with less that error is what the player took to act.
            self.learning = false;
            let missed = i32::try_from(error).unwrap_or(0);
            let took = self.lead.ms().saturating_sub(missed);
            if size > u64::from(self.tuning.deadband_ms) {
                match self.last_took_ms {
                    // Two in a row that took the same time are believed.
                    Some(last) if last.abs_diff(took) <= self.tuning.deadband_ms => {
                        self.lead.replace(i32::midpoint(last, took));
                        understood = true;
                    }
                    // The first seek of all, and far off: the starting value does not fit this
                    // player, and what the seek showed is a better start.
                    None if size > u64::from(self.tuning.threshold_ms) && size <= LARGE_MS => {
                        self.lead.replace(took);
                    }
                    // One seek that took far longer than thought says that the computer was
                    // busy, not what the player is like. The next one aimed by it would miss
                    // the other way. It counts when a second one is like it.
                    _ if size > LARGE_MS => {}
                    // Seeks differ from one to the next (Spotify's by 60 ms either way), so
                    // one miss moves the lead a part of the way.
                    _ => self.lead.adjust(-missed),
                }
            }
            self.last_took_ms = Some(took);
        }
        if (answered || silent)
            && let Some(before) = self.corrected_ms.take()
        {
            let near = SCATTER_MS.max(u64::from(self.tuning.threshold_ms));
            if answered && (size <= near || size * 2 <= before) {
                self.useless = 0;
            } else if understood {
                // The next seek is aimed by what two that missed alike have shown. It is worth
                // one more try, and soon.
                self.cooldown_until_us = self
                    .cooldown_until_us
                    .min(now_us.saturating_add(u64::from(self.tuning.cooldown_ms) * 1000));
            } else {
                self.useless += 1;
            }
            if self.useless >= MOST_USELESS {
                self.rest = Some((now_us.saturating_add(REST_US), size));
            }
            if silent {
                self.learning = false;
            }
        }
        if self.rest.is_some_and(|(until, then)| now_us >= until || size > then.max(LARGE_MS) * 2) {
            // Time is up, or something new happened to the player.
            self.rest = None;
        }

        let limit = if self.wanted { self.tuning.deadband_ms } else { self.tuning.threshold_ms };
        let over = size > u64::from(limit);
        // A correction is owed until the error is back inside the deadband, so one odd report
        // must not make it owed.
        let borne_out = self.borne_out(now_us, reading, size);
        self.wanted = over && (self.wanted || borne_out);
        while self.corrected_at.front().is_some_and(|at| now_us.saturating_sub(*at) > MINUTE_US) {
            self.corrected_at.pop_front();
        }
        if over && !borne_out {
            self.lock = LockState::Acquiring;
            return Advice::Keep;
        }
        if !self.wanted {
            self.lock = LockState::Locked;
            self.limited = false;
            if self.corrected_at.is_empty() {
                self.backoff = 1;
            }
            return Advice::Keep;
        }
        if now_us < self.cooldown_until_us || self.rest.is_some() {
            self.lock = LockState::Cooldown;
            self.limited = self.rest.is_some();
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

    /// The advised seek was sent and the player never showed where it went. It may have been
    /// heard, so it counts like any other, and nothing is learned from it.
    pub fn unsure(&mut self, now_us: u64) {
        self.corrected(now_us);
        self.learning = false;
    }

    /// The advised seek was carried out by the player.
    pub fn corrected(&mut self, now_us: u64) {
        let size = self.error_ms.map(i64::unsigned_abs);
        self.corrections = self.corrections.saturating_add(1);
        self.corrected_at.push_back(now_us);
        self.settle_until_us = now_us.saturating_add(SETTLE_US);
        self.cooldown_until_us = now_us
            .saturating_add(u64::from(self.tuning.cooldown_ms) * 1000 * u64::from(self.backoff));
        self.backoff = (self.backoff * 2).min(MOST_BACKOFF);
        self.forget_reports();
        self.corrected_ms = size;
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

// <wtl> project: orca | file: crates/session/src/follow.rs | author: watchthelight </wtl>
//! Keeps one player on the Pod's timeline, and notices what the listener does in the player.
//!
//! Each side runs one follower for its own player, the host too. It is told three things: what
//! the Pod wants (the timeline, and whether this side can play the current item), what the
//! player shows, and how its own commands went. From that it works out the next command, one at
//! a time: load, hold, start at the right moment, correct.
//!
//! It also has to tell two kinds of change in the player apart. A change that follows one of its
//! own commands is that command taking effect. A change it did not ask for is the listener
//! pressing something in the player, and that is passed into the Pod as an intent, so that a
//! pause in Spotify pauses the Pod. Every command opens a short time in which the player's
//! reports are not read as the listener's doing. Without it the two players would answer each
//! other for ever.
//!
//! Times are the local monotonic clock in microseconds. The host's clock comes in through
//! [`Follower::set_clock`]. The reasoning is in `docs/architecture/synchronization.md`.

use std::collections::VecDeque;

use orca_protocol::{
    Action, FollowMode, ItemId, LoadFailure, LockState, PlayState, PlayerState, Ready,
    ReadyOutcome, Timeline,
};
use orca_sync::{Advice, Controller, Latency, Reading, Tuning};

/// After a command the player's reports are not read as the listener's doing for this long, in
/// microseconds. Pause took up to 266 ms to show in the measurements, play up to 305 ms.
const QUIET_US: u64 = 1_200_000;
/// A command that shows no effect within this time did not take, in microseconds.
const CONFIRM_US: u64 = 2_500_000;
/// The player has to show something else for this long before it counts as having left the
/// Pod's track, in microseconds. Title and length do not change in the same report.
const AWAY_US: u64 = 700_000;
/// How long the player is left as the listener put it while the Pod decides, in microseconds.
const ASK_US: u64 = 2_500_000;
/// After this many commands in a row without effect the player is left alone for a while. The
/// while doubles each time, up to sixteen times its first length.
const MOST_INEFFECTIVE: u32 = 3;
const STUCK_US: u64 = 5_000_000;
const MOST_BACKOFF: u32 = 4;
/// The most times one item is loaded in one generation.
const MOST_LOADS: u8 = 3;
/// A load that failed is tried once more by itself, this long after (2.1.2). Only when that
/// fails too does the Pod hear of it.
const RETRY_US: u64 = 3_000_000;
const AUTO_RETRIES: u8 = 1;
/// A player that went off the end of its track is given the track again once, when the Pod
/// still stands at least this far before the end of the player's own copy (2.1.2).
const RELOAD_ROOM_MS: i64 = 5_000;
/// A track that stops or changes this close to its end did that by itself, in milliseconds.
const NEAR_END_MS: i64 = 2_500;
/// The player is paused this long before its own end of the track, in milliseconds, so that it
/// does not go on to whatever it has next. Pause took up to 266 ms to show in the measurements.
/// The host ends an item 600 ms before its end, which is before this in the usual case.
const PARK_MS: i64 = 450;
/// A paused player this close to the wanted position is left there, in milliseconds. Moving a
/// paused player makes no sound, so this is small: what is left over here is what the side
/// starts off by when the Pod resumes.
const PAUSED_TOLERANCE_MS: u32 = 50;
/// A playing position that moves this far ahead of the clock between two reports was moved by
/// the listener, in milliseconds. Backward needs more, because a player that stalls falls back
/// too and that is for the drift controller.
const FORWARD_JUMP_MS: i64 = 1_500;
const BACKWARD_JUMP_MS: i64 = 3_000;
/// A paused position that moves this far was moved by the listener, in milliseconds.
const PAUSED_JUMP_MS: u32 = 500;
/// Room between the end of a seek and the moment to press play, in milliseconds.
const MARGIN_MS: i64 = 120;
/// A start further away than this is not waited for, in microseconds. The player is moved.
const MOST_WAIT_US: i128 = 4_000_000;
/// Attempts to get a paused player into place before it is started where it is.
const MOST_TRIES: u8 = 3;
/// Time after a start before the start is judged, in microseconds.
const JUDGE_US: u64 = 1_500_000;
/// A player that stands further into its track than this was not loaded to start the track.
const INSIDE_MS: u32 = 2_000;
/// A start that was further off than this says nothing about how long play takes, in
/// milliseconds.
const JUDGE_MOST_MS: i64 = 1_000;
/// Starts that the estimate of how long play takes rests on.
const STARTS_KEPT: usize = 5;

/// Whether this side can play the Pod's current item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playable {
    /// Not known yet: the catalog is still being asked.
    Unknown,
    /// Yes, and the engine knows what to load.
    Yes,
    /// No. This side's service does not have it.
    No,
}

/// What the Pod wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// The timeline.
    pub timeline: Timeline,
    /// The length of the current item as the Pod has it, in milliseconds.
    pub duration_ms: u32,
    /// Whether this side can play it.
    pub playable: Playable,
}

/// Which track the player shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// None.
    Nothing,
    /// The track of the last load that worked. The engine compares what the player shows with
    /// what that load left in the player, and from the moment a load is answered it compares
    /// with the new track.
    Loaded,
    /// Something else.
    Other,
}

/// What the player shows at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// Its state.
    pub state: PlayerState,
    /// Which track it shows.
    pub shows: Shows,
    /// The position the player last published, in milliseconds, and when it did.
    pub position: Option<(u32, u64)>,
}

impl Seen {
    /// No player.
    pub const ABSENT: Self =
        Self { state: PlayerState::Absent, shows: Shows::Nothing, position: None };
}

/// A command for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Load the item and hold it paused at `start_ms`.
    Load {
        /// The queue item.
        item: ItemId,
        /// Where to hold it.
        start_ms: u32,
    },
    /// Play.
    Play,
    /// Pause.
    Pause,
    /// Move to a position.
    Seek {
        /// The position in milliseconds.
        position_ms: u32,
    },
}

/// How a command went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The load worked. The player holds the track paused.
    Loaded {
        /// How long it took, in milliseconds.
        took_ms: u32,
        /// Where the player holds the track.
        position_ms: u32,
        /// The length of the track as the player reports it, in milliseconds. Zero when it
        /// does not say.
        duration_ms: u32,
        /// The player has only an excerpt of the track.
        preview: bool,
    },
    /// The load failed.
    LoadFailed(LoadFailure),
    /// Play, pause or seek was carried out.
    Ok,
    /// A seek was accepted, and the player never showed where it went.
    Unsure,
    /// Play, pause or seek failed.
    Failed,
}

/// Something the engine has to do for the follower.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowOutput {
    /// Give the player this command, then call [`Follower::done`] with the same id. Nothing
    /// else is asked for until then.
    Do {
        /// Names the command in the answer.
        id: u64,
        /// The command.
        command: Command,
    },
    /// Report to the session that this side holds the item of a generation, or cannot.
    Ready(Ready),
    /// The listener did this in the player. Pass it to the session as an intent, and call
    /// [`Follower::answered`] when the session rejects it.
    Intend {
        /// The generation it was seen in.
        generation: u64,
        /// What the listener did.
        action: Action,
    },
}

/// What the inspector shows about one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowStatus {
    /// Following the Pod, or listening on their own.
    pub follow: FollowMode,
    /// The player's state. `Loading` while a load runs.
    pub player: PlayerState,
    /// The generation the numbers are about.
    pub generation: u64,
    /// The position the player last published on the Pod's track, in milliseconds, and when.
    pub position: Option<(u32, u64)>,
    /// Reported position minus expected position, in milliseconds. Positive is ahead. Absent
    /// unless the player reports that it plays the Pod's track.
    pub error_ms: Option<i32>,
    /// The drift controller's state.
    pub lock: LockState,
    /// Corrections made.
    pub corrections: u32,
    /// When the last correction was made.
    pub last_correction: Option<u64>,
    /// A correction is wanted but the rate limit holds it back.
    pub limited: bool,
    /// The player holds an excerpt, not the whole track.
    pub preview: bool,
    /// The timeline is past what the player has of the track.
    pub parked: bool,
    /// The estimated time between pressing play and the player running, in milliseconds.
    pub play_latency_ms: i32,
    /// How far ahead of the expected position a correction is aimed, in milliseconds.
    pub seek_lead_ms: i32,
    /// How long the last load took, in milliseconds.
    pub load_ms: Option<u32>,
}

/// How long the player takes from play being pressed until it runs: the middle of the last few
/// starts that were measured, so that one slow start does not move the next one.
#[derive(Clone, Debug)]
struct StartDelay {
    guess_ms: i32,
    measured: VecDeque<i32>,
}

impl StartDelay {
    const LEAST_MS: i32 = 0;
    const MOST_MS: i32 = 2_000;

    fn new(guess_ms: i32) -> Self {
        Self { guess_ms: guess_ms.clamp(Self::LEAST_MS, Self::MOST_MS), measured: VecDeque::new() }
    }

    fn record(&mut self, measured_ms: i64) {
        let measured = measured_ms.clamp(i64::from(Self::LEAST_MS), i64::from(Self::MOST_MS));
        while self.measured.len() >= STARTS_KEPT {
            self.measured.pop_front();
        }
        self.measured.push_back(i32::try_from(measured).unwrap_or(Self::MOST_MS));
    }

    fn ms(&self) -> i32 {
        let mut sorted: Vec<i32> = self.measured.iter().copied().collect();
        sorted.sort_unstable();
        match sorted.len() {
            0 => self.guess_ms,
            n if n % 2 == 1 => sorted[n / 2],
            n => i32::midpoint(sorted[n / 2 - 1], sorted[n / 2]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    /// Part of holding or starting the track.
    Place,
    /// The timeline moved while the player was running.
    Align,
    /// The drift controller asked for it.
    Correct,
}

#[derive(Clone, Copy, Debug)]
struct Busy {
    id: u64,
    command: Command,
    purpose: Purpose,
    since: u64,
    generation: u64,
}

/// The follower of one player.
#[derive(Clone, Debug)]
pub struct Follower {
    tuning: Tuning,
    voice_delay_ms: u16,
    voice_adjusted_at: Option<u64>,
    controller: Controller,
    following: bool,
    /// Host time minus local time, and whether it can be relied on.
    clock: Option<(i64, bool)>,
    target: Option<Target>,
    seen: Seen,

    /// The item the player holds from the last load that worked.
    loaded: Option<ItemId>,
    /// The length of that track in this player, in milliseconds.
    track_ms: Option<u32>,
    preview: bool,
    /// Loads asked for in this generation.
    loads: u8,
    /// The player went past its own end of the track. The track is loaded again only when the
    /// Pod is still well inside the player's copy of it, and once; else not until the timeline
    /// changes.
    finished: bool,
    /// The length of the player's copy of the track that it went off the end of.
    finished_ms: Option<u32>,
    /// The track was loaded again after the player went off its end, in this generation.
    reloaded: bool,
    /// Loads of this generation tried again by themselves, and when the next one is due.
    retries: u8,
    retry_at: Option<u64>,
    busy: Option<Busy>,
    next_id: u64,
    /// What the last command left the player doing: playing or not.
    believed: Option<bool>,
    /// The player has shown what `believed` says since the command.
    confirmed: bool,
    commanded_at: u64,
    quiet_until: u64,
    ineffective: u32,
    backoff: u32,
    stuck_until: u64,
    /// Where the paused player stands.
    held: Option<u32>,
    tries: u8,
    /// The timeline moved under a running player: line it up once.
    force: bool,
    parked: bool,
    idle_pause: bool,
    /// An action of the listener went to the Pod. Until the Pod answers, or this runs out, the
    /// player is left as the listener put it.
    asked_until: Option<u64>,
    /// Since when the player shows something that is not the Pod's track.
    away_since: Option<u64>,
    /// The last report of a running player on the Pod's track since the last play or pause.
    last_played: Option<(u32, u64)>,
    /// The same, since the player was last told anything. Two of them show a jump.
    last_running: Option<(u32, u64)>,
    jumped: bool,
    /// A start to judge: when play was pressed.
    started: Option<u64>,
    /// The loaded track has not run yet: the next start is its first.
    fresh: bool,
    /// Whether the start to judge was the first of its track.
    started_fresh: bool,
    /// Whether play was last pressed with the player standing past the beginning of the track.
    pressed_inside: bool,
    /// How long after the right moment play was pressed, in milliseconds.
    pressed_late_ms: i64,
    /// The listener asked for the player to be put in place, whatever it reports.
    realign: bool,
    next_reading: u64,

    reported: Option<(u64, ReadyOutcome, Option<LoadFailure>)>,
    failed: Option<(ItemId, u64)>,
    load_ms: Option<u32>,
    load_unreported: bool,
    /// From play being pressed until the player runs, for a track it stopped in.
    play_latency: StartDelay,
    /// The same for a track it has only just loaded.
    first_latency: StartDelay,
    seek_cost: Latency,
    load_time: Latency,
    wake: Option<u64>,
}

impl Follower {
    /// A follower that has seen neither a Pod nor a player.
    pub fn new(tuning: Tuning) -> Self {
        let tuning = tuning.clamped();
        Self {
            tuning,
            voice_delay_ms: 0,
            voice_adjusted_at: None,
            controller: Controller::new(tuning),
            following: true,
            clock: None,
            target: None,
            seen: Seen::ABSENT,
            loaded: None,
            track_ms: None,
            preview: false,
            loads: 0,
            finished: false,
            finished_ms: None,
            reloaded: false,
            retries: 0,
            retry_at: None,
            busy: None,
            next_id: 1,
            believed: None,
            confirmed: false,
            commanded_at: 0,
            quiet_until: 0,
            ineffective: 0,
            backoff: 0,
            stuck_until: 0,
            held: None,
            tries: 0,
            force: false,
            parked: false,
            idle_pause: false,
            asked_until: None,
            away_since: None,
            last_played: None,
            last_running: None,
            jumped: false,
            started: None,
            fresh: false,
            started_fresh: false,
            pressed_inside: false,
            pressed_late_ms: 0,
            realign: false,
            next_reading: 0,
            reported: None,
            failed: None,
            load_ms: None,
            load_unreported: false,
            // Play took 38 ms to show on Spotify and 305 ms on TIDAL in the G0 measurements.
            play_latency: StartDelay::new(150),
            first_latency: StartDelay::new(150),
            // A seek is answered once the player has published the new position: 21 to 129 ms.
            seek_cost: Latency::new(200, 20, 3_000),
            // A link load took 0.6 to 1.0 s before the track played, plus the hold.
            load_time: Latency::new(1_800, 200, 20_000),
            wake: None,
        }
    }

    // -----------------------------------------------------------------------------------------
    // What comes in
    // -----------------------------------------------------------------------------------------

    /// An additional local offset for Discord. Do not chase ordinary ping jitter.
    pub(crate) fn set_voice_delay(&mut self, now: u64, delay: u16) {
        if self.voice_delay_ms == delay {
            return;
        }
        // Changing roles is immediate. Once listening, give the player time
        // to settle and bound how often a changing estimate can seek.
        let tracking = self.voice_adjusted_at.is_some();
        if delay != 0 && self.voice_delay_ms != 0 {
            let change = self.voice_delay_ms.abs_diff(delay);
            // A sustained large buffer change should reach the drift controller
            // by the next scan. Its seek budget and cooldown still apply.
            let interval = if change > 120 { 3_000_000 } else { 12_000_000 };
            if change < 25
                || self.voice_adjusted_at.is_some_and(|at| now.saturating_sub(at) < interval)
            {
                return;
            }
            self.voice_adjusted_at = Some(now);
        } else {
            self.voice_adjusted_at = None;
        }
        let toggle = (self.voice_delay_ms == 0) != (delay == 0);
        self.voice_delay_ms = delay;
        if toggle {
            self.tune_controller();
        } else if tracking {
            // After the first alignment, route later changes through the
            // drift controller so the normal correction budget still holds.
            self.controller.retarget();
            return;
        }
        if self.target.is_some_and(|t| t.timeline.state == PlayState::Playing) {
            self.realign = true;
        }
    }

    pub fn voice_delay_ms(&self) -> u16 {
        self.voice_delay_ms
    }

    /// Change the values the follower works with.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning.clamped();
        self.tune_controller();
    }

    fn tune_controller(&mut self) {
        let mut tuning = self.tuning;
        if self.voice_delay_ms > 0 {
            // A persistent error below the normal 120 ms threshold is audible
            // against a live voice. Keep the listener's rate and cooldown limits.
            tuning.threshold_ms = tuning.threshold_ms.min(40);
        }
        self.controller.set_tuning(tuning);
    }

    /// The values in use.
    pub const fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// How long this player is expected to take from play being pressed until it runs, in
    /// milliseconds, for as long as no start was measured. The engine passes what an earlier
    /// Pod learned about the same player.
    pub fn set_start_delay_guess(&mut self, ms: i32) {
        self.play_latency.guess_ms = ms.clamp(StartDelay::LEAST_MS, StartDelay::MOST_MS);
        self.first_latency.guess_ms = self.play_latency.guess_ms;
    }

    /// The same for the first start of a track after it was loaded, where that differs: a
    /// player that has only just taken a track can need longer to bring it to sound than one
    /// that goes on with a track it stopped in.
    pub fn set_first_start_delay_guess(&mut self, ms: i32) {
        self.first_latency.guess_ms = ms.clamp(StartDelay::LEAST_MS, StartDelay::MOST_MS);
    }

    /// The start delay that counts for the next start.
    fn start_delay_ms(&self) -> i32 {
        if self.fresh { self.first_latency.ms() } else { self.play_latency.ms() }
    }

    /// How long this player is expected to take to act on a seek while it plays, in
    /// milliseconds, for as long as no seek was judged.
    pub fn set_seek_lead_guess(&mut self, ms: i32) {
        self.controller.set_lead_guess(ms);
    }

    /// Host time minus local time and whether the estimate can be relied on. The host passes
    /// zero and true once.
    pub fn set_clock(&mut self, now: u64, clock: Option<(i64, bool)>) -> Vec<FollowOutput> {
        self.clock = clock;
        self.run(now)
    }

    /// What the Pod wants now. `None` when there is no Pod.
    pub fn set_target(&mut self, now: u64, target: Option<Target>) -> Vec<FollowOutput> {
        let old = std::mem::replace(&mut self.target, target);
        let (before, after) = (old.map(|t| t.timeline), target.map(|t| t.timeline));
        if before != after {
            // The Pod has spoken. Whatever the listener did in the player is settled by it.
            self.asked_until = None;
            self.tries = 0;
            self.finished = false;
            self.realign = false;
            let moved_on =
                before.map(|t| (t.generation, t.item)) != after.map(|t| (t.generation, t.item));
            if moved_on {
                self.parked = false;
                self.force = false;
                self.started = None;
                self.loads = 0;
                self.retries = 0;
                self.retry_at = None;
                self.reloaded = false;
                self.ineffective = 0;
                self.stuck_until = 0;
                self.controller.stop();
                self.idle_pause = before.is_some_and(|t| t.item.is_some())
                    && after.is_some_and(|t| t.item.is_none());
            } else {
                // The same item, somewhere else or in another state.
                self.force = after.is_some_and(|t| t.state == PlayState::Playing);
            }
        }
        self.run(now)
    }

    /// What the player shows now.
    pub fn saw(&mut self, now: u64, seen: Seen) -> Vec<FollowOutput> {
        if seen.state == PlayerState::Absent && self.seen.state != PlayerState::Absent {
            // A player that closed holds nothing when it comes back.
            self.forget();
            self.finished = false;
        }
        self.seen = seen;
        self.confirm();
        if seen.shows == Shows::Loaded && seen.state == PlayerState::Playing {
            if let (Some((p0, t0)), Some((p1, t1))) = (self.last_running, seen.position)
                && t1 > t0
                && self.settled(now)
                && self.confirmed
                && self.believed == Some(true)
            {
                // Two reports of a running player. Between them the position should have moved
                // by the time that passed.
                let played = i64::try_from((t1 - t0) / 1000).unwrap_or(i64::MAX);
                let jump = (i64::from(p1) - i64::from(p0)).saturating_sub(played);
                if jump >= FORWARD_JUMP_MS || jump <= -BACKWARD_JUMP_MS {
                    self.jumped = true;
                }
            }
            self.last_running = seen.position.or(self.last_running);
            self.last_played = seen.position.or(self.last_played);
        } else {
            self.last_running = None;
        }
        self.run(now)
    }

    /// A command was carried out, or failed.
    pub fn done(&mut self, now: u64, id: u64, done: Done) -> Vec<FollowOutput> {
        let mut out = Vec::new();
        let Some(busy) = self.busy.filter(|busy| busy.id == id) else {
            return out;
        };
        self.busy = None;
        self.commanded_at = now;
        self.quiet_until = now.saturating_add(QUIET_US);
        self.jumped = false;
        // An answer of the wrong kind says that the command failed.
        let done = match (busy.command, done) {
            (Command::Load { .. }, Done::Ok | Done::Unsure | Done::Failed) => {
                Done::LoadFailed(LoadFailure::Player)
            }
            // Only a seek in a running player can be left at that. A player that stands is
            // moved again, which is not heard.
            (Command::Play | Command::Pause, Done::Unsure) => Done::Failed,
            (Command::Seek { .. }, Done::Unsure) if self.believed != Some(true) => Done::Failed,
            (
                Command::Play | Command::Pause | Command::Seek { .. },
                Done::Loaded { .. } | Done::LoadFailed(_),
            ) => Done::Failed,
            (_, done) => done,
        };
        match (busy.command, done) {
            (
                Command::Load { item, .. },
                Done::Loaded { took_ms, position_ms, duration_ms, preview },
            ) => {
                self.forget();
                self.loaded = Some(item);
                self.track_ms = Some(duration_ms).filter(|ms| *ms > 0);
                self.preview = preview;
                self.held = Some(position_ms);
                self.believed = Some(false);
                self.confirmed = true;
                self.tries = 0;
                self.failed = None;
                self.finished = false;
                self.load_ms = Some(took_ms);
                self.fresh = true;
                self.load_unreported = true;
                self.load_time.record(i32::try_from(took_ms).unwrap_or(i32::MAX));
                // The load left the player paused on the track. What was seen on the way there
                // was seen against the track before.
                self.seen = Seen {
                    state: PlayerState::Paused,
                    shows: Shows::Loaded,
                    position: Some((position_ms, now)),
                };
            }
            (Command::Load { item, .. }, Done::LoadFailed(reason)) => {
                self.forget();
                self.failed = Some((item, busy.generation));
                let current = self.target.map(|target| target.timeline).filter(|timeline| {
                    timeline.item == Some(item) && timeline.generation == busy.generation
                });
                if let Some(timeline) = current {
                    if self.retries < AUTO_RETRIES {
                        // Tried once more by itself a moment later; the Pod hears of it only if
                        // that fails too.
                        self.retries += 1;
                        self.retry_at = Some(now.saturating_add(RETRY_US));
                    } else {
                        self.retry_at = None;
                        self.report(timeline.generation, Some(reason), &mut out);
                    }
                }
            }
            (Command::Play, Done::Ok) => {
                self.believed = Some(true);
                self.confirmed = false;
                self.tries = 0;
                self.force = false;
                self.last_played = None;
                self.last_running = None;
                self.started = Some(now);
                self.started_fresh = std::mem::take(&mut self.fresh);
                self.controller.moved(busy.since);
                self.controller.restart(now);
                self.next_reading = now;
            }
            (Command::Pause, Done::Ok) => {
                // Where it stopped is published a moment later. Until then, this is the guess.
                self.held = self.player_ms(busy.since).and_then(|ms| u32::try_from(ms).ok());
                self.believed = Some(false);
                self.confirmed = false;
                self.started = None;
                self.last_played = None;
                self.last_running = None;
                self.controller.stop();
            }
            (Command::Seek { position_ms }, Done::Ok | Done::Unsure) => {
                if self.believed == Some(true) {
                    // A report from before the seek says nothing about where the player is now.
                    if self.last_running.is_some_and(|(_, at)| at < busy.since) {
                        self.last_running = None;
                    }
                    if self.last_played.is_some_and(|(_, at)| at < busy.since) {
                        self.last_played = None;
                    }
                    let sure = done == Done::Ok;
                    self.controller.moved(busy.since);
                    match busy.purpose {
                        Purpose::Correct if sure => self.controller.corrected(now),
                        Purpose::Correct => self.controller.unsure(now),
                        Purpose::Align if sure => self.controller.aligned(now),
                        Purpose::Align | Purpose::Place => self.controller.restart(now),
                    }
                    log::info!(
                        target: "orca::sync",
                        "{:?} seek to {position_ms} ms took {} ms, read back: {sure}; correction {} of this Pod",
                        busy.purpose,
                        now.saturating_sub(busy.since) / 1000,
                        self.controller.corrections(),
                    );
                    self.started = None;
                } else {
                    self.held = Some(position_ms);
                    let took = now.saturating_sub(busy.since) / 1000;
                    self.seek_cost.record(i32::try_from(took).unwrap_or(i32::MAX));
                }
            }
            (_, _) => {
                if busy.purpose == Purpose::Correct {
                    self.controller.failed(now);
                }
                self.fruitless(now);
            }
        }
        if self.loaded.is_none() {
            // What a player does that is not on the Pod's track is not followed.
            self.believed = None;
            self.confirmed = false;
        }
        self.confirm();
        out.extend(self.run(now));
        out
    }

    /// The session answered an intent that came from [`FollowOutput::Intend`]. When the answer
    /// is no, the player goes back to what the Pod says.
    pub fn answered(&mut self, now: u64, accepted: bool) -> Vec<FollowOutput> {
        if !accepted {
            self.asked_until = None;
        }
        self.run(now)
    }

    /// Time has passed.
    pub fn tick(&mut self, now: u64) -> Vec<FollowOutput> {
        self.run(now)
    }

    /// Line the player up with the Pod now, and try again what failed. A player that runs is
    /// moved to where the timeline is even when its reports say that it is there already:
    /// the listener asks for this when what they hear disagrees with the reports.
    pub fn resync(&mut self, now: u64) -> Vec<FollowOutput> {
        self.again();
        self.reported = None;
        self.asked_until = None;
        self.realign =
            self.target.is_some_and(|target| target.timeline.state == PlayState::Playing);
        self.run(now)
    }

    /// Follow the Pod, or leave the player to the listener.
    pub fn set_following(&mut self, now: u64, following: bool) -> Vec<FollowOutput> {
        if self.following != following {
            self.following = following;
            self.reported = None;
            self.asked_until = None;
            self.controller.stop();
            if following {
                self.again();
            }
        }
        self.run(now)
    }

    /// The next local time at which [`Follower::tick`] has something to do. It is worked out
    /// anew by every call that takes a time.
    pub const fn deadline(&self) -> Option<u64> {
        self.wake
    }

    // -----------------------------------------------------------------------------------------
    // What the inspector reads
    // -----------------------------------------------------------------------------------------

    /// Whether a load of `item` is still for what the Pod plays, on a player that follows it.
    pub fn wants(&self, item: ItemId) -> bool {
        self.following && self.target.is_some_and(|target| target.timeline.item == Some(item))
    }

    /// Whether the follower steers the player.
    pub const fn following(&self) -> bool {
        self.following
    }

    /// The item the player holds.
    pub const fn loaded(&self) -> Option<ItemId> {
        self.loaded
    }

    /// The numbers for the inspector.
    pub fn status(&self, now: u64) -> FollowStatus {
        let timeline = self.target.map(|target| target.timeline);
        let playing = timeline.is_some_and(|timeline| timeline.state == PlayState::Playing);
        let on_track = self.following
            && self.seen.shows == Shows::Loaded
            && timeline
                .is_some_and(|timeline| timeline.item.is_some() && timeline.item == self.loaded);
        let reported = on_track && playing && self.seen.state == PlayerState::Playing;
        let error_ms = timeline
            .filter(|_| reported && !self.parked)
            .and_then(|timeline| {
                Some(self.player_ms(now)? - self.expected_us(&timeline, now)? / 1000)
            })
            .map(|error| {
                i32::try_from(error).unwrap_or(if error < 0 { i32::MIN } else { i32::MAX })
            });
        let lock = if !self.following || !playing {
            LockState::Idle
        } else if self.parked || self.clock.is_none() || !on_track {
            LockState::Holding
        } else if !reported {
            LockState::Stabilizing
        } else {
            self.controller.lock()
        };
        FollowStatus {
            follow: if self.following { FollowMode::Following } else { FollowMode::Independent },
            player: match self.busy {
                Some(Busy { command: Command::Load { .. }, .. }) => PlayerState::Loading,
                _ => self.seen.state,
            },
            generation: timeline.map_or(0, |timeline| timeline.generation),
            position: self.seen.position.filter(|_| on_track),
            error_ms,
            lock,
            corrections: self.controller.corrections(),
            last_correction: self.controller.last_correction_us(),
            limited: self.controller.limited(),
            preview: self.preview && on_track,
            parked: self.parked,
            play_latency_ms: self.start_delay_ms(),
            seek_lead_ms: self.controller.lead_ms(),
            load_ms: self.load_ms,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Deciding
    // -----------------------------------------------------------------------------------------

    fn run(&mut self, now: u64) -> Vec<FollowOutput> {
        let mut out = Vec::new();
        self.wake = None;
        self.step(now, &mut out);
        out
    }

    fn step(&mut self, now: u64, out: &mut Vec<FollowOutput>) {
        if self.busy.is_some() {
            return;
        }
        self.expire(now);
        let Some(target) = self.target else {
            self.idle_pause = false;
            self.controller.stop();
            return;
        };
        let timeline = target.timeline;
        if !self.following {
            if timeline.item.is_some() {
                self.report(timeline.generation, Some(LoadFailure::Independent), out);
            }
            return;
        }
        if self.seen.state == PlayerState::Absent {
            if timeline.item.is_some() {
                self.report(timeline.generation, Some(LoadFailure::Player), out);
            }
            return;
        }
        self.notice(now, &target, out);
        if self.busy.is_some() {
            return;
        }
        if now < self.stuck_until {
            self.wake_at(self.stuck_until);
            return;
        }
        let Some(item) = timeline.item else {
            self.controller.stop();
            if std::mem::take(&mut self.idle_pause) && self.on_pod_track() && self.is_running(now) {
                self.issue(now, Command::Pause, Purpose::Place, timeline.generation, out);
            }
            return;
        };
        if let Some(until) = self.asked_until {
            // The listener did something and the Pod has not answered yet.
            self.wake_at(until);
            return;
        }
        if self.loaded != Some(item) {
            self.load(now, &target, item, out);
            return;
        }
        if self.seen.shows != Shows::Loaded {
            // The player is on something else. `notice` deals with that once it has lasted.
            return;
        }
        match timeline.state {
            PlayState::Idle => {}
            PlayState::Preparing | PlayState::Paused => self.hold(now, &timeline, out),
            PlayState::Playing => self.play(now, &target, out),
        }
    }

    /// Things that run out with time.
    fn expire(&mut self, now: u64) {
        if self.asked_until.is_some_and(|until| now >= until) {
            self.asked_until = None;
        }
        if self.believed.is_some() && !self.confirmed {
            let limit = self.commanded_at.saturating_add(CONFIRM_US);
            if now < limit {
                self.wake_at(limit);
            } else if let Some(shown) = is_playing(self.seen.state) {
                // The player never showed what the command was for. Believe the player.
                self.believed = Some(shown);
                self.confirmed = true;
                self.fruitless(now);
            }
            // A player that is loading or reports an error is given time. Its next report
            // decides.
        }
        if now < self.quiet_until {
            self.wake_at(self.quiet_until);
        }
    }

    /// A command did nothing.
    fn fruitless(&mut self, now: u64) {
        self.ineffective += 1;
        if self.ineffective >= MOST_INEFFECTIVE {
            self.ineffective = 0;
            let rest = STUCK_US << self.backoff.min(MOST_BACKOFF);
            self.backoff = self.backoff.saturating_add(1);
            self.stuck_until = now.saturating_add(rest);
        }
    }

    /// The player shows what the last command was for.
    fn confirm(&mut self) {
        if let Some(believed) = self.believed
            && !self.confirmed
            && self.seen.shows == Shows::Loaded
            && is_playing(self.seen.state) == Some(believed)
        {
            self.confirmed = true;
            self.ineffective = 0;
            self.backoff = 0;
        }
    }

    /// The player does not hold the Pod's track any more.
    fn forget(&mut self) {
        self.loaded = None;
        self.track_ms = None;
        self.preview = false;
        self.believed = None;
        self.confirmed = false;
        self.held = None;
        self.parked = false;
        self.started = None;
        self.away_since = None;
        self.last_played = None;
        self.last_running = None;
        self.controller.stop();
    }

    /// Start over with whatever went wrong in this generation.
    fn again(&mut self) {
        self.failed = None;
        self.finished = false;
        self.finished_ms = None;
        self.reloaded = false;
        self.retries = 0;
        self.retry_at = None;
        self.loads = 0;
        self.tries = 0;
        self.ineffective = 0;
        self.backoff = 0;
        self.stuck_until = 0;
        self.force = true;
        if self.loaded.is_some() && self.seen.shows == Shows::Loaded {
            self.believed = is_playing(self.seen.state);
            self.confirmed = self.believed.is_some();
        } else {
            self.forget();
        }
    }

    /// Look for what the listener did in the player.
    fn notice(&mut self, now: u64, target: &Target, out: &mut Vec<FollowOutput>) {
        let timeline = target.timeline;
        let Some(item) = timeline.item.filter(|item| self.loaded == Some(*item)) else {
            self.away_since = None;
            return;
        };
        if !self.settled(now) {
            return;
        }
        if self.seen.shows != Shows::Loaded {
            let since = *self.away_since.get_or_insert(now);
            let limit = since.saturating_add(AWAY_US);
            if now < limit {
                self.wake_at(limit);
                return;
            }
            // The player has left the Pod's track. At the end of the track it did that by
            // itself. Anywhere else the listener went on to something, and the Pod goes on
            // too. A player that shows nothing has dropped the track and gets it again.
            let other = self.seen.shows == Shows::Other;
            let by_itself =
                self.parked || (self.believed == Some(true) && self.near_end(target, since));
            let length = self.track_ms;
            log::info!(
                target: "orca::sync",
                "the player left the Pod's track: shows another {other}, {:?}, by itself {by_itself}, last seen at {:?} of {length:?} ms",
                self.seen.state,
                self.last_played.map(|(ms, _)| ms),
            );
            self.forget();
            if by_itself {
                self.finished = true;
                self.finished_ms = length;
                if other && self.seen.state == PlayerState::Playing {
                    self.issue(now, Command::Pause, Purpose::Place, timeline.generation, out);
                }
            } else if other {
                self.ask(now, timeline.generation, Action::Skip { item }, out);
            }
            return;
        }
        self.away_since = None;
        if !self.confirmed {
            return;
        }
        let (Some(believed), Some(shown)) = (self.believed, is_playing(self.seen.state)) else {
            return;
        };
        match (believed, shown) {
            (true, false) => {
                self.believed = Some(false);
                self.held = self.seen.position.map(|(ms, _)| ms).or(self.held);
                self.started = None;
                self.controller.stop();
                if self.near_end(target, now) {
                    // It stopped at its own end of the track.
                    self.parked = true;
                } else if timeline.state == PlayState::Playing {
                    self.ask(now, timeline.generation, Action::Pause, out);
                }
            }
            (false, true) => {
                self.believed = Some(true);
                match timeline.state {
                    PlayState::Paused => self.ask(now, timeline.generation, Action::Play, out),
                    PlayState::Playing => {
                        // Started by hand a moment before the Pod would have. Line it up.
                        self.force = true;
                        self.controller.restart(now);
                    }
                    // Being prepared: it is paused again by `hold`.
                    PlayState::Preparing | PlayState::Idle => {}
                }
            }
            (true, true) => {
                if std::mem::take(&mut self.jumped)
                    && let Some(ms) = self.player_ms(now).and_then(|ms| u32::try_from(ms).ok())
                {
                    self.controller.restart(now);
                    self.started = None;
                    self.ask(now, timeline.generation, Action::Seek { position_ms: ms }, out);
                }
            }
            (false, false) => {
                // Only a report from after the last command says where the player stands now.
                let fresh = self.seen.position.filter(|(_, at)| *at > self.commanded_at);
                if let (Some(held), Some((shown, _))) = (self.held, fresh) {
                    self.held = Some(shown);
                    let standing =
                        matches!(timeline.state, PlayState::Paused | PlayState::Preparing);
                    if held.abs_diff(shown) > PAUSED_JUMP_MS && standing && !self.parked {
                        let action = Action::Seek { position_ms: shown };
                        self.ask(now, timeline.generation, action, out);
                    }
                }
            }
        }
    }

    /// The player does not hold the current item.
    fn load(&mut self, now: u64, target: &Target, item: ItemId, out: &mut Vec<FollowOutput>) {
        let timeline = target.timeline;
        let generation = timeline.generation;
        self.controller.stop();
        let wanted = match target.playable {
            Playable::Unknown => false,
            Playable::No => {
                self.report(generation, Some(LoadFailure::Unavailable), out);
                false
            }
            // A load that failed is tried once more by itself a moment later (2.1.2); after that
            // only `resync` tries it again.
            Playable::Yes if self.failed == Some((item, generation)) => match self.retry_at {
                Some(at) if now >= at => {
                    self.retry_at = None;
                    self.failed = None;
                    true
                }
                Some(at) => {
                    self.wake_at(at);
                    false
                }
                None => false,
            },
            // A track the player went off the end of is loaded again once, when the Pod still
            // stands well inside the player's copy of it: the player ran ahead of the Pod. A
            // copy shorter than the Pod's track is left alone, so this never loops.
            Playable::Yes if self.finished => {
                let room = self
                    .finished_ms
                    .zip(self.expected_us(&timeline, now))
                    .is_some_and(|(length, us)| us / 1000 + RELOAD_ROOM_MS < i64::from(length));
                if room && !self.reloaded {
                    self.reloaded = true;
                    self.finished = false;
                    self.finished_ms = None;
                    true
                } else {
                    false
                }
            }
            Playable::Yes if self.loads >= MOST_LOADS => {
                self.report(generation, Some(LoadFailure::Player), out);
                false
            }
            Playable::Yes => true,
        };
        if !wanted {
            // The Pod has moved on. What the player still plays of it is not the Pod's any
            // more.
            if self.on_pod_track() && self.is_running(now) {
                self.issue(now, Command::Pause, Purpose::Place, generation, out);
            }
            return;
        }
        let start_ms = match timeline.state {
            PlayState::Playing => {
                // Where the timeline will be once the load is done.
                let ahead = i64::from(self.load_time.ms()) + MARGIN_MS;
                let later = now.saturating_add(u64::try_from(ahead).unwrap_or(0) * 1000);
                self.expected_us(&timeline, later)
                    .map(|us| us / 1000)
                    .and_then(|ms| u32::try_from(ms.max(0)).ok())
                    .unwrap_or(timeline.position_ms)
                    .min(target.duration_ms)
            }
            PlayState::Idle | PlayState::Preparing | PlayState::Paused => timeline.position_ms,
        };
        self.loads += 1;
        self.issue(now, Command::Load { item, start_ms }, Purpose::Place, generation, out);
    }

    /// The timeline stands still: the player has to stand at the same place.
    fn hold(&mut self, now: u64, timeline: &Timeline, out: &mut Vec<FollowOutput>) {
        self.controller.stop();
        self.parked = false;
        if self.is_running(now) {
            self.issue(now, Command::Pause, Purpose::Place, timeline.generation, out);
            return;
        }
        if !self.confirmed && now < self.quiet_until {
            // Pause was accepted and the player has not shown yet that it stands, or where. A
            // move now would be worked out from a guess and could reach a player that still
            // runs. It is waited for, though not for long.
            self.wake_at(self.quiet_until);
            return;
        }
        let want = timeline.position_ms;
        let reachable = self.end_ms().is_none_or(|end| i64::from(want) < end - PARK_MS);
        if let Some(held) = self.held
            && held.abs_diff(want) > PAUSED_TOLERANCE_MS
            && reachable
            && self.tries < MOST_TRIES
        {
            self.tries += 1;
            let command = Command::Seek { position_ms: want };
            self.issue(now, command, Purpose::Place, timeline.generation, out);
            return;
        }
        self.report(timeline.generation, None, out);
    }

    /// The timeline runs: start the player at the right moment, then keep it there.
    fn play(&mut self, now: u64, target: &Target, out: &mut Vec<FollowOutput>) {
        let timeline = target.timeline;
        let generation = timeline.generation;
        // The item is loaded, whatever comes of the start.
        self.report(generation, None, out);
        let Some(expected_us) = self.expected_us(&timeline, now) else {
            // The host's clock is not known yet. Nothing can be lined up without it.
            self.controller.stop();
            return;
        };
        let expected_ms = expected_us / 1000;
        let limit_ms = self.end_ms().map(|end| (end - PARK_MS).max(0));
        let running = self.is_running(now);
        if limit_ms.is_some_and(|limit| expected_ms >= limit) {
            // The timeline is past what this player has of the track: the track is shorter
            // here, or the player has only an excerpt.
            self.parked = true;
            self.controller.stop();
            if running {
                self.issue(now, Command::Pause, Purpose::Place, generation, out);
            }
            return;
        }
        let most = limit_ms.unwrap_or(i64::from(target.duration_ms)).max(0);
        let clamp = |ms: i64| u32::try_from(ms.clamp(0, most)).unwrap_or(0);

        if !running {
            // The start puts it in place.
            self.realign = false;
            self.controller.stop();
            let held = self.held.unwrap_or(timeline.position_ms);
            // How long until play has to be pressed, so that the player runs by the time the
            // timeline reaches the place where it stands. Negative: that time has passed.
            let wait = i128::from(held) * 1000
                - i128::from(expected_us)
                - i128::from(self.start_delay_ms()) * 1000;
            let patient = self.tries >= MOST_TRIES;
            let in_time = wait >= 0 && (wait <= MOST_WAIT_US || patient);
            let late_but_close =
                wait < 0 && (-wait <= i128::from(self.tuning.deadband_ms) * 1000 || patient);
            if limit_ms.is_some_and(|limit| i64::from(held) >= limit) && (in_time || late_but_close)
            {
                // The player stands at its own end of the track. Play would send it on to
                // something else.
                self.parked = true;
                return;
            }
            self.parked = false;
            if in_time && wait > 0 {
                let press = i128::from(now) + wait;
                self.wake_at(u64::try_from(press).unwrap_or(u64::MAX));
            } else if in_time || late_but_close {
                self.pressed_late_ms = i64::try_from(-wait / 1000).unwrap_or(0).max(0);
                self.pressed_inside = held > INSIDE_MS;
                self.issue(now, Command::Play, Purpose::Place, generation, out);
            } else {
                // Too late for where the player stands, or much too early. Move it to where
                // the timeline will be once the seek is done and play has taken hold. It is
                // paused, so the move is not heard.
                self.tries += 1;
                let ahead_ms =
                    i64::from(self.seek_cost.ms()) + i64::from(self.start_delay_ms()) + MARGIN_MS;
                let command = Command::Seek { position_ms: clamp(expected_ms + ahead_ms) };
                self.issue(now, command, Purpose::Place, generation, out);
            }
            return;
        }

        self.parked = false;
        if self.seen.state != PlayerState::Playing {
            // Play was pressed and the player does not show it yet, or it is loading. A player
            // that never starts is dealt with in `expire`.
            return;
        }
        let Some(position_ms) = self.player_ms(now) else {
            return;
        };
        if limit_ms.is_some_and(|limit| position_ms >= limit) {
            // The player is at the end of what it has, a little ahead of the timeline.
            self.parked = true;
            self.controller.stop();
            self.issue(now, Command::Pause, Purpose::Place, generation, out);
            return;
        }
        let error_ms = position_ms - expected_ms;
        let moved = std::mem::take(&mut self.force);
        let asked = std::mem::take(&mut self.realign);
        if asked || (moved && error_ms.unsigned_abs() > u64::from(self.tuning.threshold_ms)) {
            let aim = expected_ms + i64::from(self.controller.lead_ms());
            let command = Command::Seek { position_ms: clamp(aim) };
            self.issue(now, command, Purpose::Align, generation, out);
            return;
        }
        if self.controller.lock() == LockState::Idle {
            // The player runs on the track and nothing holds it to the timeline. That is so
            // after the Pod's clock was unknown for a moment while the player went on, as when
            // the Pod goes to a new host (minor 8): no command was needed to put the player
            // in place, and a command is what starts the controller otherwise.
            self.controller.restart(now);
        }
        if let Some(started) = self.started
            && now >= started.saturating_add(JUDGE_US)
        {
            // How far off the start was says how wrong the guess about play was. A player
            // that came in behind took that much longer than was thought. Play that was
            // pressed late came in behind by that much anyway, which says nothing about the
            // player.
            self.started = None;
            let fair_ms = error_ms + self.pressed_late_ms;
            log::info!(
                target: "orca::sync",
                "started {error_ms:+} ms off, pressed {} ms late, first start {}, expected to take {} ms",
                self.pressed_late_ms,
                self.started_fresh,
                if self.started_fresh { self.first_latency.ms() } else { self.play_latency.ms() },
            );
            // A player that joins a track that runs is loaded inside the track and started
            // at once. That start says little about the others: in the same measurement
            // Spotify came in 185 ms behind on it, and the start of the next track, which
            // had learned from it, came in 201 ms ahead.
            let joined = self.started_fresh && self.pressed_inside;
            if fair_ms.abs() <= JUDGE_MOST_MS && !joined {
                // A first start and a later one are learned apart. Measured between two
                // computers on 2026-12-13 (docs/evidence/e2e/two-machines.md): TIDAL took 310
                // to 551 ms to bring a track it had just loaded to sound and 21 to 46 ms to go
                // on with it after a pause. One number for both was wrong for each in turn.
                let delay = if self.started_fresh {
                    &mut self.first_latency
                } else {
                    &mut self.play_latency
                };
                delay.record(i64::from(delay.ms()) - fair_ms);
            }
        }
        if now >= self.next_reading {
            self.next_reading =
                now.saturating_add(u64::from(self.tuning.observe_interval_ms) * 1000);
            let trusted = self.clock.is_some_and(|(_, sure)| sure);
            let (shown_ms, reported_us) = self.seen.position.unwrap_or_default();
            let place_ms = i64::from(shown_ms)
                .saturating_sub(i64::try_from(reported_us / 1000).unwrap_or(i64::MAX));
            let reading = Reading { error_ms, trusted, reported_us, place_ms };
            if let Advice::Seek { lead_ms } = self.controller.observe(now, reading) {
                log::info!(
                    target: "orca::sync",
                    "correcting: {error_ms:+} ms off at {position_ms} ms, by a report {} ms old; aimed {lead_ms} ms ahead",
                    now.saturating_sub(reported_us) / 1000,
                );
                let command =
                    Command::Seek { position_ms: clamp(expected_ms + i64::from(lead_ms)) };
                self.issue(now, command, Purpose::Correct, generation, out);
                return;
            }
        }
        self.wake_at(self.next_reading);
        if let Some(started) = self.started {
            self.wake_at(started.saturating_add(JUDGE_US));
        }
        if let Some(limit) = limit_ms {
            // When the player, or the timeline, gets to the end of what the player has.
            let left_ms = (limit - position_ms.max(expected_ms)).max(1);
            self.wake_at(now.saturating_add(u64::try_from(left_ms).unwrap_or(1) * 1000));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Small parts
    // -----------------------------------------------------------------------------------------

    fn issue(
        &mut self,
        now: u64,
        command: Command,
        purpose: Purpose,
        generation: u64,
        out: &mut Vec<FollowOutput>,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        self.busy = Some(Busy { id, command, purpose, since: now, generation });
        out.push(FollowOutput::Do { id, command });
    }

    fn ask(&mut self, now: u64, generation: u64, action: Action, out: &mut Vec<FollowOutput>) {
        let until = now.saturating_add(ASK_US);
        self.asked_until = Some(until);
        self.wake_at(until);
        let what = match action {
            Action::Skip { .. } => "skip",
            Action::Pause => "pause",
            Action::Play => "play",
            Action::Seek { .. } => "seek",
            _ => "something else",
        };
        log::info!(target: "orca::sync", "the player asks the Pod to {what}");
        // A development build says what the player made the Pod do, where a test can read it.
        #[cfg(debug_assertions)]
        eprintln!(
            "orca: the player asks {action:?} (generation {generation}); it shows {:?} {:?} at {:?}, believed {:?}, parked {}",
            self.seen.shows, self.seen.state, self.seen.position, self.believed, self.parked
        );
        out.push(FollowOutput::Intend { generation, action });
    }

    /// Tell the session where this side stands with the item, once for each thing there is to
    /// say about a generation.
    fn report(
        &mut self,
        generation: u64,
        failure: Option<LoadFailure>,
        out: &mut Vec<FollowOutput>,
    ) {
        let outcome = if failure.is_some() { ReadyOutcome::Failed } else { ReadyOutcome::Ready };
        if self.reported == Some((generation, outcome, failure)) {
            return;
        }
        self.reported = Some((generation, outcome, failure));
        let load_ms =
            self.load_ms.filter(|_| failure.is_none() && std::mem::take(&mut self.load_unreported));
        out.push(FollowOutput::Ready(Ready { generation, outcome, reason: failure, load_ms }));
    }

    fn wake_at(&mut self, at: u64) {
        self.wake = Some(self.wake.map_or(at, |wake| wake.min(at)));
    }

    /// True when no command is under way and none finished a moment ago.
    const fn settled(&self, now: u64) -> bool {
        self.busy.is_none() && now >= self.quiet_until
    }

    /// Whether the player runs: what the last command left it doing until the player has shown
    /// it, and what the player shows after that. A player that is loading is taken to go on
    /// with what it did before.
    fn is_running(&self, now: u64) -> bool {
        let shown = is_playing(self.seen.state);
        match self.believed {
            Some(believed) if !self.confirmed || now < self.quiet_until => believed,
            Some(believed) => shown.unwrap_or(believed),
            None => shown.unwrap_or(false),
        }
    }

    fn on_pod_track(&self) -> bool {
        self.loaded.is_some() && self.seen.shows == Shows::Loaded
    }

    /// The position the timeline expects of this side at a local time, in microseconds. Before
    /// a start that lies ahead it is less than the start position, which is what the moment to
    /// press play is worked out from.
    fn expected_us(&self, timeline: &Timeline, local: u64) -> Option<i64> {
        let (offset, _) = self.clock?;
        let host = i128::from(local) + i128::from(offset);
        let run =
            if timeline.state == PlayState::Playing { host - i128::from(timeline.at) } else { 0 };
        let shift = (i128::from(self.tuning.offset_ms) + i128::from(self.voice_delay_ms)) * 1000;
        i64::try_from(i128::from(timeline.position_ms) * 1000 + run - shift).ok()
    }

    /// Where the player is at a local time, in milliseconds: what it last published, carried
    /// forward while it runs.
    fn player_ms(&self, local: u64) -> Option<i64> {
        let (ms, at) = self.seen.position?;
        let mut position = i64::from(ms);
        if self.seen.state == PlayerState::Playing {
            position += i64::try_from(local.saturating_sub(at) / 1000).unwrap_or(i64::MAX / 2);
        }
        Some(self.end_ms().map_or(position, |end| position.min(end)))
    }

    /// The length of the Pod's track in this player, in milliseconds, as the load reported it.
    fn end_ms(&self) -> Option<i64> {
        self.track_ms.map(i64::from)
    }

    /// The player was close to its own end of the track at a local time, going by its last
    /// report while it ran.
    fn near_end(&self, target: &Target, when: u64) -> bool {
        let Some((ms, at)) = self.last_played else {
            return false;
        };
        let end = self.end_ms().unwrap_or(i64::from(target.duration_ms));
        let carried = i64::try_from(when.saturating_sub(at) / 1000).unwrap_or(i64::MAX / 2);
        i64::from(ms).saturating_add(carried) >= end - NEAR_END_MS
    }
}

const fn is_playing(state: PlayerState) -> Option<bool> {
    match state {
        PlayerState::Playing => Some(true),
        PlayerState::Paused | PlayerState::Idle => Some(false),
        PlayerState::Absent | PlayerState::Loading | PlayerState::Error | PlayerState::Other => {
            None
        }
    }
}

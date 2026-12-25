// <wtl> project: orca | file: crates/session/tests/support/mod.rs | author: watchthelight </wtl>
//! A player for the tests. It lives on a clock that the test moves, takes as long over each
//! command as it is told to, and can be pressed the way a listener presses a real one.
//!
//! The times in [`Manners::LIKE_SPOTIFY`] and [`Manners::LIKE_TIDAL`] for play, pause and seek
//! are the ones measured on the real players in `docs/research/provider-capabilities.md`. The
//! length of a load is set by hand. Nothing here talks to a real player, so a test that passes
//! on these says how the follower behaves and nothing about Spotify or TIDAL.

#![allow(dead_code)]

pub mod world;

use std::collections::HashMap;

use orca_protocol::{Action, ItemId, LoadFailure, PlayState, PlayerState, Ready, Timeline};
use orca_session::{Command, Done, FollowOutput, Follower, Playable, Seen, Shows, Target};
use orca_sync::Tuning;

/// What is in the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    /// A queue item, loaded on the follower's order.
    Item(ItemId),
    /// Something the Pod did not ask for.
    Other(u32),
}

/// How one queue item behaves in this player.
#[derive(Clone, Copy, Debug)]
pub struct Disc {
    /// How much of the track this player has, in milliseconds.
    pub length_ms: u32,
    /// The player has an excerpt only.
    pub preview: bool,
    /// The load fails with this.
    pub fail: Option<LoadFailure>,
    /// Whether a load says how long the track is.
    pub says_length: bool,
}

impl Disc {
    /// A whole track of this length.
    pub const fn of(length_ms: u32) -> Self {
        Self { length_ms, preview: false, fail: None, says_length: true }
    }
}

/// What the player does when its track is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterEnd {
    /// It goes on with something of its own.
    Next,
    /// It stops.
    Stop,
}

/// How long the player takes over things, in microseconds.
#[derive(Clone, Copy, Debug)]
pub struct Manners {
    /// A load, until the track is held paused.
    pub load_us: u64,
    /// From the play command until the player runs and says so.
    pub play_us: u64,
    /// From the pause command until the player stands and says so.
    pub pause_us: u64,
    /// A seek while paused, until the new position is published.
    pub seek_paused_us: u64,
    /// A seek while playing.
    pub seek_playing_us: u64,
    /// Until play or pause is answered.
    pub accept_us: u64,
    /// How often a running player publishes its position. `None`: only when something changes.
    pub publish_every_us: Option<u64>,
    /// What happens at the end of a track.
    pub after_end: AfterEnd,
    /// How much faster than the clock the player runs, in parts per million.
    pub drift_ppm: i64,
}

impl Manners {
    /// Spotify's measured times. It publishes its position now and then while it plays.
    pub const LIKE_SPOTIFY: Self = Self {
        load_us: 1_100_000,
        play_us: 38_000,
        pause_us: 266_000,
        seek_paused_us: 129_000,
        seek_playing_us: 30_000,
        accept_us: 5_000,
        publish_every_us: Some(3_000_000),
        after_end: AfterEnd::Next,
        drift_ppm: 0,
    };

    /// TIDAL's measured times. It publishes on changes only.
    pub const LIKE_TIDAL: Self = Self {
        load_us: 1_600_000,
        play_us: 305_000,
        pause_us: 30_000,
        seek_paused_us: 33_000,
        seek_playing_us: 21_000,
        accept_us: 5_000,
        publish_every_us: None,
        after_end: AfterEnd::Next,
        drift_ppm: 0,
    };
}

/// What a busy computer does to the player. The draws come from `dice`, so a run can be
/// repeated. The sizes are set by hand and are not measurements.
#[derive(Clone, Copy, Debug)]
pub struct Load {
    /// Where the draws start. Not zero.
    pub dice: u64,
    /// Play takes up to this much longer, in microseconds.
    pub play_spread_us: u64,
    /// A seek in a playing player takes up to this much longer, in microseconds.
    pub seek_spread_us: u64,
    /// This many seeks of a hundred in a playing player are answered late, after the player
    /// has published where it is.
    pub late_percent: u64,
    /// This many seeks of a hundred in a playing player are accepted and never happen.
    pub lost_percent: u64,
    /// This many of a hundred of the player's own reports are off by 80 to 280 ms, for that
    /// one report.
    pub odd_percent: u64,
}

/// What the player shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// Its state.
    pub state: PlayerState,
    /// What is in it.
    pub on: Option<On>,
    /// The position it last published, in milliseconds, and when.
    pub position: Option<(u32, u64)>,
}

/// Something the player lets the outside know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    /// It published what it shows.
    Saw(View),
    /// It answered a command.
    Done {
        /// The command.
        id: u64,
        /// How it went.
        done: Done,
    },
}

#[derive(Clone, Copy, Debug)]
enum What {
    Loaded {
        id: u64,
        item: ItemId,
        start_ms: u32,
        asked_at: u64,
    },
    Run,
    Halt,
    Sought {
        id: u64,
        position_ms: u32,
    },
    /// The player moves and publishes it. The answer comes later.
    Jump {
        position_ms: u32,
    },
    Answer {
        id: u64,
        done: Done,
    },
}

/// The length of anything the player picks by itself, in milliseconds.
const OTHER_MS: u32 = 240_000;

/// The player.
#[derive(Clone, Debug)]
pub struct Deck {
    /// How long it takes over things.
    pub manners: Manners,
    discs: HashMap<ItemId, Disc>,
    state: PlayerState,
    on: Option<On>,
    length_ms: u32,
    position_us: i64,
    position_at: u64,
    published: Option<(u32, u64)>,
    next_publish: u64,
    pending: Vec<(u64, u64, What)>,
    order: u64,
    others: u32,
    /// Every command it was given, with the time.
    pub given: Vec<(u64, Command)>,
    /// What a busy computer does to it. `None`: nothing.
    pub load: Option<Load>,
    /// How often its sound jumped because of a command.
    pub jumps: u32,
}

impl Deck {
    /// How often this player was told to load `item`.
    pub fn count_loads(&self, item: ItemId) -> usize {
        let of =
            |command: &Command| matches!(command, Command::Load { item: of, .. } if *of == item);
        self.given.iter().filter(|(_, command)| of(command)).count()
    }

    /// An open player with nothing in it.
    pub fn new(manners: Manners) -> Self {
        Self {
            manners,
            discs: HashMap::new(),
            state: PlayerState::Idle,
            on: None,
            length_ms: 0,
            position_us: 0,
            position_at: 0,
            published: None,
            next_publish: 0,
            pending: Vec::new(),
            order: 0,
            others: 0,
            given: Vec::new(),
            load: None,
            jumps: 0,
        }
    }

    /// A number from zero to `most`.
    fn roll(&mut self, most: u64) -> u64 {
        let Some(load) = self.load.as_mut() else { return 0 };
        load.dice ^= load.dice << 13;
        load.dice ^= load.dice >> 7;
        load.dice ^= load.dice << 17;
        load.dice % (most + 1)
    }

    fn chance(&mut self, percent: impl Fn(&Load) -> u64) -> bool {
        let Some(percent) = self.load.as_ref().map(percent) else { return false };
        self.roll(99) < percent
    }

    /// Say how an item behaves here. Items that are not named are whole tracks of 200 seconds.
    pub fn disc(&mut self, item: ItemId, disc: Disc) {
        self.discs.insert(item, disc);
    }

    /// The state right now.
    pub const fn state(&self) -> PlayerState {
        self.state
    }

    /// What is in the player right now.
    pub const fn on(&self) -> Option<On> {
        self.on
    }

    /// Where the player really is, in microseconds.
    pub fn position_us(&self, now: u64) -> i64 {
        if self.state != PlayerState::Playing {
            return self.position_us;
        }
        let ran = i64::try_from(now.saturating_sub(self.position_at)).unwrap_or(i64::MAX / 4);
        let moved = ran * (1_000_000 + self.manners.drift_ppm) / 1_000_000;
        (self.position_us + moved).min(i64::from(self.length_ms) * 1000)
    }

    /// Where the player really is, in milliseconds.
    pub fn position_ms(&self, now: u64) -> i64 {
        self.position_us(now) / 1000
    }

    /// What the player shows: its state now and the position it last published.
    pub const fn view(&self) -> View {
        View { state: self.state, on: self.on, position: self.published }
    }

    /// The next time something happens in the player by itself.
    pub fn next_at(&self) -> Option<u64> {
        let pending = self.pending.iter().map(|(at, _, _)| *at).min();
        [pending, self.end_at(), self.publish_at()].into_iter().flatten().min()
    }

    fn end_at(&self) -> Option<u64> {
        if self.state != PlayerState::Playing {
            return None;
        }
        let left = (i64::from(self.length_ms) * 1000 - self.position_us).max(0);
        let rate = 1_000_000 + self.manners.drift_ppm;
        let takes = (left * 1_000_000 + rate - 1) / rate;
        Some(self.position_at + u64::try_from(takes).unwrap_or(0))
    }

    fn publish_at(&self) -> Option<u64> {
        (self.state == PlayerState::Playing && self.manners.publish_every_us.is_some())
            .then_some(self.next_publish)
    }

    fn settle(&mut self, now: u64) {
        self.position_us = self.position_us(now);
        self.position_at = now;
    }

    fn publish(&mut self, now: u64) -> Report {
        self.settle(now);
        let ms = u32::try_from(self.position_us / 1000).unwrap_or(0);
        self.published = self.on.map(|_| (ms, now));
        if let Some(every) = self.manners.publish_every_us {
            self.next_publish = now + every;
        }
        Report::Saw(self.view())
    }

    fn later(&mut self, at: u64, what: What) {
        self.order += 1;
        self.pending.push((at, self.order, what));
    }

    /// Give the player a command.
    pub fn command(&mut self, now: u64, id: u64, command: Command) {
        self.given.push((now, command));
        let accept = now + self.manners.accept_us;
        if self.state == PlayerState::Absent {
            let done = match command {
                Command::Load { .. } => Done::LoadFailed(LoadFailure::Player),
                Command::Play | Command::Pause | Command::Seek { .. } => Done::Failed,
            };
            self.later(accept, What::Answer { id, done });
            return;
        }
        match command {
            Command::Load { item, start_ms } => {
                self.settle(now);
                self.state = PlayerState::Loading;
                let at = now + self.manners.load_us;
                self.later(at, What::Loaded { id, item, start_ms, asked_at: now });
            }
            Command::Play => {
                self.later(accept, What::Answer { id, done: Done::Ok });
                let longer = self.roll(self.load.map_or(0, |load| load.play_spread_us));
                self.later(now + self.manners.play_us + longer, What::Run);
            }
            Command::Pause => {
                self.later(accept, What::Answer { id, done: Done::Ok });
                self.later(now + self.manners.pause_us, What::Halt);
            }
            Command::Seek { position_ms } => {
                let takes = if self.state == PlayerState::Playing {
                    self.manners.seek_playing_us
                } else {
                    self.manners.seek_paused_us
                };
                let Some(load) = self.load.filter(|_| self.state == PlayerState::Playing) else {
                    self.later(now + takes, What::Sought { id, position_ms });
                    return;
                };
                let lands = now + takes + self.roll(load.seek_spread_us);
                let lost = self.chance(|load| load.lost_percent);
                let late = self.chance(|load| load.late_percent);
                if lost {
                    self.later(lands + 500_000, What::Answer { id, done: Done::Unsure });
                } else if late {
                    self.later(lands, What::Jump { position_ms });
                    self.later(lands + 150_000, What::Answer { id, done: Done::Ok });
                } else {
                    self.later(lands, What::Sought { id, position_ms });
                }
            }
        }
    }

    /// Let everything happen that is due by `now`, in order.
    pub fn advance(&mut self, now: u64) -> Vec<(u64, Report)> {
        let mut reports = Vec::new();
        loop {
            let pending = self
                .pending
                .iter()
                .enumerate()
                .filter(|(_, (at, _, _))| *at <= now)
                .min_by_key(|(_, (at, order, _))| (*at, *order))
                .map(|(index, (at, _, _))| (index, *at));
            let end = self.end_at().filter(|at| *at <= now);
            let publish = self.publish_at().filter(|at| *at <= now);
            let first = [pending.map(|(_, at)| at), end, publish].into_iter().flatten().min();
            let Some(at) = first else {
                break;
            };
            if let Some((index, _)) = pending.filter(|(_, due)| *due == at) {
                let (_, _, what) = self.pending.remove(index);
                self.happen(at, what, &mut reports);
            } else if end == Some(at) {
                self.settle(at);
                match self.manners.after_end {
                    AfterEnd::Next => self.put_other(at),
                    AfterEnd::Stop => self.state = PlayerState::Paused,
                }
                reports.push((at, self.publish(at)));
            } else {
                let report = self.publish(at);
                let odd = self.chance(|load| load.odd_percent);
                reports.push((at, if odd { self.misreport(report) } else { report }));
            }
        }
        reports
    }

    /// One report that says the player is somewhere it is not. The next one is right again.
    fn misreport(&mut self, report: Report) -> Report {
        let off = u32::try_from(80 + self.roll(200)).unwrap_or(0);
        let ahead = self.roll(1) == 0;
        if let Some((ms, _)) = self.published.as_mut() {
            *ms = if ahead { *ms + off } else { ms.saturating_sub(off) };
            return Report::Saw(self.view());
        }
        report
    }

    fn put_other(&mut self, now: u64) {
        self.others += 1;
        self.on = Some(On::Other(self.others));
        self.length_ms = OTHER_MS;
        self.position_us = 0;
        self.position_at = now;
        self.state = PlayerState::Playing;
    }

    fn jump(&mut self, at: u64, position_ms: u32, reports: &mut Vec<(u64, Report)>) {
        self.settle(at);
        self.position_us = i64::from(position_ms.min(self.length_ms)) * 1000;
        self.jumps += u32::from(self.state == PlayerState::Playing);
        reports.push((at, self.publish(at)));
    }

    fn happen(&mut self, at: u64, what: What, reports: &mut Vec<(u64, Report)>) {
        match what {
            What::Answer { id, done } => reports.push((at, Report::Done { id, done })),
            What::Run => {
                if self.on.is_some() && self.state != PlayerState::Playing {
                    self.state = PlayerState::Playing;
                    self.position_at = at;
                    reports.push((at, self.publish(at)));
                }
            }
            What::Halt => {
                if self.state == PlayerState::Playing {
                    self.settle(at);
                    self.state = PlayerState::Paused;
                    reports.push((at, self.publish(at)));
                }
            }
            What::Sought { id, position_ms } => {
                self.jump(at, position_ms, reports);
                reports.push((at, Report::Done { id, done: Done::Ok }));
            }
            What::Jump { position_ms } => self.jump(at, position_ms, reports),
            What::Loaded { id, item, start_ms, asked_at } => {
                let disc = self.discs.get(&item).copied().unwrap_or(Disc::of(200_000));
                if let Some(reason) = disc.fail {
                    // What was in the player stays there, paused.
                    self.state =
                        if self.on.is_some() { PlayerState::Paused } else { PlayerState::Idle };
                    reports.push((at, self.publish(at)));
                    reports.push((at, Report::Done { id, done: Done::LoadFailed(reason) }));
                    return;
                }
                let position_ms = start_ms.min(disc.length_ms);
                self.on = Some(On::Item(item));
                self.length_ms = disc.length_ms;
                self.position_us = i64::from(position_ms) * 1000;
                self.position_at = at;
                self.state = PlayerState::Paused;
                reports.push((at, self.publish(at)));
                let done = Done::Loaded {
                    took_ms: u32::try_from((at - asked_at) / 1000).unwrap_or(u32::MAX),
                    position_ms,
                    duration_ms: if disc.says_length { disc.length_ms } else { 0 },
                    preview: disc.preview,
                };
                reports.push((at, Report::Done { id, done }));
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // The listener's hands
    // ---------------------------------------------------------------------------------------

    /// The listener presses pause in the player.
    pub fn press_pause(&mut self, now: u64) -> Vec<(u64, Report)> {
        if self.state != PlayerState::Playing {
            return Vec::new();
        }
        self.settle(now);
        self.state = PlayerState::Paused;
        vec![(now, self.publish(now))]
    }

    /// The listener presses play in the player.
    pub fn press_play(&mut self, now: u64) -> Vec<(u64, Report)> {
        if self.on.is_none() || !matches!(self.state, PlayerState::Paused | PlayerState::Idle) {
            return Vec::new();
        }
        self.state = PlayerState::Playing;
        self.position_at = now;
        vec![(now, self.publish(now))]
    }

    /// The listener drags the position.
    pub fn drag(&mut self, now: u64, position_ms: u32) -> Vec<(u64, Report)> {
        self.settle(now);
        self.position_us = i64::from(position_ms.min(self.length_ms)) * 1000;
        vec![(now, self.publish(now))]
    }

    /// The listener starts something else in the player.
    pub fn pick_other(&mut self, now: u64) -> Vec<(u64, Report)> {
        self.put_other(now);
        vec![(now, self.publish(now))]
    }

    /// The listener closes the player. Commands under way fail.
    pub fn close(&mut self, now: u64) -> Vec<(u64, Report)> {
        let accept = now + self.manners.accept_us;
        let pending = std::mem::take(&mut self.pending);
        for (at, _, what) in pending {
            match what {
                What::Loaded { id, .. } => {
                    let done = Done::LoadFailed(LoadFailure::Player);
                    self.later(accept, What::Answer { id, done });
                }
                What::Sought { id, .. } => {
                    self.later(accept, What::Answer { id, done: Done::Failed });
                }
                What::Answer { .. } => self.later(at, what),
                What::Run | What::Halt | What::Jump { .. } => {}
            }
        }
        self.state = PlayerState::Absent;
        self.on = None;
        self.published = None;
        vec![(now, Report::Saw(self.view()))]
    }

    /// The listener opens the player again. It comes up empty.
    pub fn open(&mut self, now: u64) -> Vec<(u64, Report)> {
        if self.state != PlayerState::Absent {
            return Vec::new();
        }
        self.state = PlayerState::Idle;
        vec![(now, Report::Saw(self.view()))]
    }

    /// The player hangs for a moment and falls behind without saying so.
    pub fn stall(&mut self, now: u64, ms: u32) {
        self.settle(now);
        self.position_us = (self.position_us - i64::from(ms) * 1000).max(0);
    }
}

/// Which track a view shows, going by what the last load that worked left in the player.
pub fn seen(view: View, held: Option<On>) -> Seen {
    let shows = match view.on {
        None => Shows::Nothing,
        on if on == held => Shows::Loaded,
        Some(_) => Shows::Other,
    };
    Seen { state: view.state, shows, position: view.position }
}

/// One follower and its player on one clock.
#[derive(Clone, Debug)]
pub struct Rig {
    /// The local clock, in microseconds.
    pub now: u64,
    /// Host time minus local time.
    pub offset: i64,
    /// The follower under test.
    pub follower: Follower,
    /// Its player.
    pub deck: Deck,
    held: Option<On>,
    /// Everything the follower asked for, with the time.
    pub log: Vec<(u64, FollowOutput)>,
}

impl Rig {
    /// A follower that knows the host's clock, and an open, empty player.
    pub fn new(manners: Manners) -> Self {
        let mut rig = Self {
            now: 10_000_000,
            offset: 250_000_000,
            follower: Follower::new(Tuning::BALANCED),
            deck: Deck::new(manners),
            held: None,
            log: Vec::new(),
        };
        let out = rig.follower.set_clock(rig.now, Some((rig.offset, true)));
        rig.feed(out);
        rig.take(vec![(rig.now, Report::Saw(rig.deck.view()))]);
        rig
    }

    /// The host's clock.
    pub fn host(&self) -> u64 {
        self.now.saturating_add_signed(self.offset)
    }

    /// The host's clock in `ms` milliseconds.
    pub fn host_in(&self, ms: u64) -> u64 {
        self.host() + ms * 1000
    }

    /// Tell the follower what the Pod wants.
    pub fn set(&mut self, timeline: Timeline, duration_ms: u32, playable: Playable) {
        let target = Target { timeline, duration_ms, playable };
        let out = self.follower.set_target(self.now, Some(target));
        self.feed(out);
    }

    fn feed(&mut self, outputs: Vec<FollowOutput>) {
        for output in outputs {
            if let FollowOutput::Do { id, command } = &output {
                self.deck.command(self.now, *id, *command);
            }
            self.log.push((self.now, output));
        }
    }

    /// Hand the follower what the player let out, the way the engine does: a load that worked
    /// changes what counts as the Pod's track, and the player is looked at again after it.
    pub fn take(&mut self, reports: Vec<(u64, Report)>) {
        for (at, report) in reports {
            self.now = self.now.max(at);
            match report {
                Report::Saw(view) => {
                    let out = self.follower.saw(self.now, seen(view, self.held));
                    self.feed(out);
                }
                Report::Done { id, done } => {
                    let loaded = matches!(done, Done::Loaded { .. });
                    if loaded {
                        self.held = self.deck.on();
                    }
                    let out = self.follower.done(self.now, id, done);
                    self.feed(out);
                    if loaded {
                        let out = self.follower.saw(self.now, seen(self.deck.view(), self.held));
                        self.feed(out);
                    }
                }
            }
        }
    }

    /// The session answered what the follower passed on.
    pub fn answered(&mut self, accepted: bool) {
        let out = self.follower.answered(self.now, accepted);
        self.feed(out);
    }

    /// The listener asks to be lined up with the Pod again.
    pub fn resync(&mut self) {
        let out = self.follower.resync(self.now);
        self.feed(out);
    }

    /// The listener follows the Pod, or listens on their own.
    pub fn follow(&mut self, following: bool) {
        let out = self.follower.set_following(self.now, following);
        self.feed(out);
    }

    /// Let `ms` milliseconds pass.
    pub fn run(&mut self, ms: u64) {
        let until = self.now + ms * 1000;
        let mut stuck = 0;
        loop {
            let next = [self.deck.next_at(), self.follower.deadline()].into_iter().flatten().min();
            let Some(next) = next.filter(|next| *next <= until) else {
                break;
            };
            if next <= self.now {
                stuck += 1;
                assert!(stuck < 100, "the follower wakes at {} without getting anywhere", self.now);
            } else {
                stuck = 0;
            }
            self.now = self.now.max(next);
            let reports = self.deck.advance(self.now);
            self.take(reports);
            let out = self.follower.tick(self.now);
            self.feed(out);
        }
        self.now = until;
    }

    /// What the listener's actions in the player were read as.
    pub fn intents(&self) -> Vec<Action> {
        self.log
            .iter()
            .filter_map(|(_, output)| match output {
                FollowOutput::Intend { action, .. } => Some(action.clone()),
                _ => None,
            })
            .collect()
    }

    /// The commands the player was given.
    pub fn commands(&self) -> Vec<Command> {
        self.deck.given.iter().map(|(_, command)| *command).collect()
    }

    /// What the follower reported to the session.
    pub fn readies(&self) -> Vec<Ready> {
        self.log
            .iter()
            .filter_map(|(_, output)| match output {
                FollowOutput::Ready(ready) => Some(*ready),
                _ => None,
            })
            .collect()
    }

    /// Start counting commands, intents and reports from here.
    pub fn forget(&mut self) {
        self.log.clear();
        self.deck.given.clear();
    }

    /// Where the player really is, minus where the timeline is, in milliseconds.
    pub fn error_ms(&self, timeline: &Timeline) -> i64 {
        error_ms(&self.deck, self.now, self.host(), timeline)
    }
}

/// Where a player really is at local time `now`, minus where the timeline is at host time
/// `host`, in milliseconds.
pub fn error_ms(deck: &Deck, now: u64, host: u64, timeline: &Timeline) -> i64 {
    let run = if timeline.state == PlayState::Playing {
        i64::try_from(host).unwrap_or(i64::MAX) - i64::try_from(timeline.at).unwrap_or(i64::MAX)
    } else {
        0
    };
    let expected_us = i64::from(timeline.position_ms) * 1000 + run;
    (deck.position_us(now) - expected_us) / 1000
}

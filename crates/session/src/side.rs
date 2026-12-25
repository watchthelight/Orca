// <wtl> project: orca | file: crates/session/src/side.rs | author: watchthelight </wtl>
//! One side of a Pod: that side's session and the follower of its player, joined up.
//!
//! The session knows what the Pod wants. The follower knows what the player does. Here the two
//! meet: the timeline goes to the follower, and what the follower reports, or what the listener
//! does in the player, goes to the session. [`HostSide`] does it for the host and [`GuestSide`]
//! for the guest. Like their parts they do no input or output: the engine calls them with what
//! happened and what time it is, and carries out the effects they hand back, in order.
//!
//! Times are the side's own monotonic clock in microseconds. On the host that clock is host
//! time, and it starts at zero when the Pod is created.

use std::collections::{HashMap, HashSet, VecDeque};

use orca_protocol::{
    Action, GuestMessage, Hello, HostMessage, HostMicros, ItemId, LoadFailure, OpId, Outcome,
    ParticipantId, PeerStatus, Permissions, PlayerState, Proof, RefuseReason, RejectReason,
    Takeover, Timeline,
};
use orca_sync::{ClockConfig, ClockEstimate, Tuning};

use crate::{
    follow::{Command, Done, FollowOutput, FollowStatus, Follower, Playable, Seen, Shows, Target},
    guest::{GuestConfig, GuestOutput, GuestSession},
    host::{HostConfig, HostOutput, HostSession, Key, Knock, Proven, Verdict},
};

/// A load that has no answer after this long has failed, in microseconds.
pub const LOAD_LIMIT_US: u64 = 30_000_000;
/// The same for a load that waits behind an advertisement: as long as the host waits for it,
/// and the usual time after that.
pub const ADVERT_LIMIT_US: u64 = crate::host::ADVERT_MS as u64 * 1_000 + LOAD_LIMIT_US;
/// Play, pause or seek without an answer after this long has failed, in microseconds.
pub const COMMAND_LIMIT_US: u64 = 6_000_000;
/// Time between two reports of a side about itself, in microseconds.
pub const STATUS_EVERY_US: u64 = 1_000_000;
/// The most steps one call takes between session and follower. They settle in two or three.
const MOST_STEPS: usize = 64;

/// Lengths of one track may differ by this much between two reports, in milliseconds. The same
/// tolerance decides whether a load brought the wanted track.
const LENGTH_TOLERANCE_MS: u32 = 2_000;

/// Which track a report is about.
///
/// The length is not part of the name. Players change it while they play one track: Spotify by
/// a millisecond when a loaded track starts, TIDAL and YouTube Music by some more once they
/// know the file. Taken for another track, that made the whole Pod skip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackMark {
    /// A number that is the same for two reports with the same title and artists.
    pub name: u64,
    /// The length the player gives, in milliseconds. Zero when it does not say.
    pub length_ms: u32,
}

impl TrackMark {
    /// Whether two reports are about the same track.
    pub const fn same(self, other: Self) -> bool {
        self.name == other.name
            && (self.length_ms == 0
                || other.length_ms == 0
                || self.length_ms.abs_diff(other.length_ms) <= LENGTH_TOLERANCE_MS)
    }
}

/// What the player shows, as the engine read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observed {
    /// Its state.
    pub state: PlayerState,
    /// Which track it shows. `None` when it shows none.
    pub track: Option<TrackMark>,
    /// The position the player last published, in milliseconds, and when on the local clock.
    pub position: Option<(u32, u64)>,
}

impl Observed {
    /// No player.
    pub const ABSENT: Self = Self { state: PlayerState::Absent, track: None, position: None };
}

/// How a command for the player went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The load worked. The player holds the track paused.
    Loaded {
        /// How long it took, in milliseconds.
        took_ms: u32,
        /// Where the player holds the track.
        position_ms: u32,
        /// The length of the track as the player reports it. Zero when it does not say.
        duration_ms: u32,
        /// The player has only an excerpt of the track.
        preview: bool,
        /// What reports of this track carry in [`Observed::track`].
        track: TrackMark,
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

/// Something to do with the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Give the player this command and report how it went with the same id. There is never
    /// more than one under way: the next comes after the answer, or after `Abandon`.
    Do {
        /// Names the command in the answer.
        id: u64,
        /// The command.
        command: Command,
    },
    /// This command took too long and counts as failed. Stop waiting for it.
    Abandon {
        /// The command.
        id: u64,
    },
}

/// What became of a connection that asked to join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Send `refused` with this reason on that connection and close it.
    Refuse(RefuseReason),
    /// The connection is the guest's from now on. The effects that came with this answer
    /// hold what to send on it.
    Open,
    /// The invitation has to be checked first: the transport looks at the proof and calls
    /// [`HostSide::proof`] with what it found.
    Proof,
    /// The host has to say yes or no. Send `pending` with this wait on that connection, ask
    /// the host, and call [`HostSide::answer`].
    Ask {
        /// How long the host has, in milliseconds.
        wait_ms: u32,
    },
}

fn door(verdict: Verdict) -> (Door, Vec<HostOutput>) {
    match verdict {
        Verdict::Refuse(reason) => (Door::Refuse(reason), Vec::new()),
        Verdict::Admit(out) => (Door::Open, out),
        Verdict::Ask { wait_ms } => (Door::Ask { wait_ms }, Vec::new()),
    }
}

/// Something the engine has to do for the host's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEffect {
    /// What the session wants: send, close, free the seat, refuse a join, the Pod is over.
    Session(HostOutput),
    /// What the follower wants of the player.
    Player(Order),
}

/// Something the engine has to do for the guest's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuestEffect {
    /// What the session wants: send, close, dial again, an answer for the interface, over.
    Session(GuestOutput),
    /// What the follower wants of the player.
    Player(Order),
}

/// The part both sides have: a follower, and what the engine told it about the player.
#[derive(Clone, Debug)]
struct Local {
    follower: Follower,
    utc: Option<orca_protocol::clock::UtcAnchor>,
    voice_buffer: u16,
    voice_target: u16,
    output: crate::voice::Output,
    alignment: crate::voice::Alignment,
    observed: Observed,
    /// The player plays an advertisement now, and when the last one ended.
    advert: bool,
    advert_over: Option<u64>,
    /// The track that the last load that worked left in the player.
    held: Option<TrackMark>,
    playable: HashMap<ItemId, Playable>,
    /// The command under way: its id, what it is and when it was given.
    command: Option<(u64, Command, u64)>,
    next_status: u64,
}

impl Local {
    fn new(tuning: Tuning) -> Self {
        Self {
            follower: Follower::new(tuning),
            utc: None,
            voice_buffer: 40,
            voice_target: 0,
            output: crate::voice::Output::default(),
            alignment: crate::voice::Alignment::default(),
            observed: Observed::ABSENT,
            advert: false,
            advert_over: None,
            held: None,
            playable: HashMap::new(),
            command: None,
            next_status: 0,
        }
    }

    // A group result can be in flight while the local player starts a seek,
    // changes targets or loses its last fresh position.
    fn voice_current(&self, now: u64) -> bool {
        let status = self.follower.status(now);
        let applied = self.follower.voice_delay_ms();
        status.lock == orca_protocol::LockState::Locked
            && status.player == PlayerState::Playing
            && status.position.is_some_and(|(_, at)| now.saturating_sub(at) <= 5_000_000)
            && applied.abs_diff(self.voice_target) < 25
            && status.error_ms.is_some_and(|e| {
                if applied == 0 {
                    e.unsigned_abs() <= 120
                } else {
                    (i64::from(e) + i64::from(self.voice_target) - i64::from(applied)).abs() <= 40
                }
            })
    }

    fn seen(&self) -> Seen {
        let shows = match self.observed.track {
            None => Shows::Nothing,
            Some(track) if self.held.is_some_and(|held| held.same(track)) => Shows::Loaded,
            Some(_) => Shows::Other,
        };
        Seen { state: self.observed.state, shows, position: self.observed.position }
    }

    fn saw(&mut self, now: u64, observed: Observed) -> Vec<FollowOutput> {
        let before = self.seen().shows;
        self.observed = observed;
        let seen = self.seen();
        if before == Shows::Loaded
            && seen.shows == Shows::Other
            && let (Some(held), Some(track)) = (self.held, observed.track)
        {
            // No title goes into the log: whether it changed is enough to tell the cases apart.
            log::info!(
                target: "orca::sync",
                "the player shows another track: same name {}, length {} to {} ms",
                held.name == track.name,
                held.length_ms,
                track.length_ms,
            );
        }
        self.follower.saw(now, seen)
    }

    fn done(&mut self, now: u64, id: u64, answer: Answer) -> Vec<FollowOutput> {
        if self.command.is_none_or(|(under_way, _, _)| under_way != id) {
            // An answer to a command that was given up or replaced.
            return Vec::new();
        }
        self.command = None;
        let done = match answer {
            Answer::Loaded { took_ms, position_ms, duration_ms, preview, track } => {
                // From here on the player is compared with this track.
                self.held = Some(track);
                Done::Loaded { took_ms, position_ms, duration_ms, preview }
            }
            Answer::LoadFailed(reason) => Done::LoadFailed(reason),
            Answer::Ok => Done::Ok,
            Answer::Unsure => Done::Unsure,
            Answer::Failed => Done::Failed,
        };
        let mut out = self.follower.done(now, id, done);
        if matches!(done, Done::Loaded { .. }) {
            // What the player showed on the way was seen against the track before.
            out.extend(self.follower.saw(now, self.seen()));
        }
        out
    }

    fn set_advert(&mut self, now: u64, on: bool) {
        if self.advert && !on {
            self.advert_over = Some(now);
        }
        self.advert = on;
    }

    /// The time a command has, and what to do when it is up. A load waits behind an
    /// advertisement and has its usual time once that is over. One the Pod went on from is not
    /// waited for any longer.
    fn limit(&self) -> Option<u64> {
        self.command.map(|(_, command, since)| match command {
            Command::Load { item, .. } => {
                if self.advert && !self.follower.wants(item) {
                    return since;
                }
                let longest = since.saturating_add(ADVERT_LIMIT_US);
                if self.advert {
                    return longest;
                }
                let from = self.advert_over.map_or(since, |over| over.max(since));
                from.saturating_add(LOAD_LIMIT_US).min(longest)
            }
            Command::Play | Command::Pause | Command::Seek { .. } => {
                since.saturating_add(COMMAND_LIMIT_US)
            }
        })
    }

    fn tick(&mut self, now: u64, orders: &mut Vec<Order>) -> Vec<FollowOutput> {
        let mut out = Vec::new();
        if let (Some((id, command, _)), Some(limit)) = (self.command, self.limit())
            && now >= limit
        {
            self.command = None;
            orders.push(Order::Abandon { id });
            let done = match command {
                Command::Load { .. } => Done::LoadFailed(LoadFailure::Timeout),
                // It may have been carried out and heard.
                Command::Seek { .. } => Done::Unsure,
                Command::Play | Command::Pause => Done::Failed,
            };
            out.extend(self.follower.done(now, id, done));
        }
        out.extend(self.follower.tick(now));
        out
    }

    fn order(&mut self, now: u64, id: u64, command: Command) -> Order {
        self.command = Some((id, command, now));
        Order::Do { id, command }
    }

    fn target(&self, timeline: Timeline, current: Option<(ItemId, u32)>) -> Target {
        let (duration_ms, playable) = current.map_or((0, Playable::Unknown), |(item, length)| {
            (length, self.playable.get(&item).copied().unwrap_or(Playable::Unknown))
        });
        Target { timeline, duration_ms, playable }
    }

    fn deadline(&self) -> Option<u64> {
        [self.follower.deadline(), self.limit()].into_iter().flatten().min()
    }

    /// The report about this side. `host_time` turns a local time into host time.
    fn status(
        &self,
        now: u64,
        seq: u64,
        host_time: impl Fn(u64) -> Option<HostMicros>,
        clock: Option<ClockEstimate>,
    ) -> PeerStatus {
        let status = self.follower.status(now);
        let position = status.position.and_then(|(ms, at)| Some((ms, host_time(at)?)));
        PeerStatus {
            seq,
            generation: status.generation,
            follow: status.follow,
            player: status.player,
            position_ms: position.map(|(ms, _)| ms),
            position_at: position.map(|(_, at)| at),
            error_ms: status.error_ms,
            singer_lead_ms: None,
            voice_timing: None,
            utc_anchor: None,
            lock: status.lock,
            corrections: status.corrections,
            offset_us: clock.map(|clock| clock.offset_us),
            uncertainty_us: clock
                .map(|clock| u32::try_from(clock.uncertainty_us).unwrap_or(u32::MAX)),
            rtt_us: clock.map(|clock| u32::try_from(clock.rtt_us).unwrap_or(u32::MAX)),
            drift_ppb: clock
                .and_then(|clock| clock.drift_ppb)
                .map(|ppb| i32::try_from(ppb).unwrap_or(if ppb < 0 { i32::MIN } else { i32::MAX })),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The host
// ---------------------------------------------------------------------------------------------

/// The host's side of a Pod.
#[derive(Clone, Debug)]
pub struct HostSide {
    session: HostSession,
    local: Local,
}

impl HostSide {
    /// A new Pod. `now` is host time, which starts at zero when the Pod is created.
    pub fn new(config: HostConfig, tuning: Tuning, now: HostMicros) -> Self {
        let mut local = Local::new(tuning);
        // The host's own clock is the Pod's clock.
        let _ = local.follower.set_clock(now, Some((0, true)));
        local.next_status = now.saturating_add(STATUS_EVERY_US);
        Self { session: HostSession::new(config, now), local }
    }

    /// Updated by the nonblocking UTC reader while this host takes part.
    pub fn set_utc(&mut self, anchor: Option<orca_protocol::clock::UtcAnchor>) {
        self.local.utc = anchor;
    }

    /// The session, to read.
    pub const fn session(&self) -> &HostSession {
        &self.session
    }

    /// The guest who was offered the Pod said yes and this side could not get ready to hand
    /// over (minor 8). The host stays the host.
    pub fn offer_failed(&mut self, now: HostMicros) -> Vec<HostEffect> {
        let out = self.session.offer_failed(now);
        self.after(now, out)
    }

    /// Hands the Pod to the guest who said yes (minor 8). `former` is the key this side
    /// connects with as a guest, and `config` what it joins with. Gives what to send to the
    /// guests, with their connections closed after it, and this side as the guest it is from
    /// now on: the same player on the same track, on its way to the new host. This value is
    /// done with after that. `None`: nothing was handed over, and
    /// [`HostSide::offer_failed`] says so.
    pub fn hand_over(
        &mut self,
        now: HostMicros,
        former: Key,
        config: GuestConfig,
        tuning: Tuning,
    ) -> Option<(Vec<HostEffect>, GuestSide)> {
        // Taken before the session is over, so that the player is not told the Pod ended.
        let local = self.local.clone();
        let (out, estate, you) = self.session.hand_over(former)?;
        let session = GuestSession::moved_in(config, estate, you, now)?;
        let mut side = GuestSide { session, local, from_player: HashSet::new() };
        side.pace_clock(tuning.clamped());
        Some((out.into_iter().map(HostEffect::Session).collect(), side))
    }

    /// The first step of a side that took a Pod over: the follower hears that its own clock
    /// is the Pod's clock now, and what the Pod wants by it.
    pub fn begin(&mut self, now: HostMicros) -> Vec<HostEffect> {
        let first = self.local.follower.set_clock(now, Some((0, true)));
        self.local.next_status = now.saturating_add(STATUS_EVERY_US);
        self.route(now, first, Vec::new())
    }

    /// The follower of the host's player, to read.
    pub const fn follower(&self) -> &Follower {
        &self.local.follower
    }

    pub fn set_voice_buffer(&mut self, ms: Option<u16>) {
        self.local.voice_buffer = ms.unwrap_or(40).min(2000);
    }

    /// Local estimate only. Stale output samples expire independently of the call.
    pub fn set_voice_output(&mut self, now: u64, singer_ms: u16, listener_ms: i16) {
        self.local.output = crate::voice::Output::new(now, singer_ms, listener_ms);
    }

    /// The scan is local. Only the combined readiness bit crosses the wire.
    pub fn voice_scan(&mut self, ping: Option<u16>, singer_ready: bool, listener_ready: bool) {
        self.local.output.sampled = true;
        self.local.output.ping = ping;
        self.local.output.singer_ready = singer_ready;
        self.local.output.listener_ready = listener_ready;
    }

    pub fn voice_synced(&self, now: u64) -> Option<bool> {
        let turns = self.session.voices();
        if turns.seats.len() < 2 || !turns.seats.iter().any(|s| s.who == ParticipantId::HOST) {
            return None;
        }
        if turns.seats.iter().any(|s| {
            s.who != ParticipantId::HOST
                && self.session.minor(s.who).is_none_or(|m| m < orca_protocol::MINOR_VOICE_CHECK)
        }) {
            return None;
        }
        self.local.alignment.aggregate(now).map(|t| t.synced && self.local.voice_current(now))
    }

    pub fn voice_complete(&self, now: u64) -> bool {
        self.local.alignment.aggregate(now).and_then(|t| t.check).is_some_and(|c| c.complete)
    }

    /// The numbers about the host's own player.
    pub fn status(&self, now: HostMicros) -> FollowStatus {
        self.local.follower.status(now)
    }

    /// Whether the host's service can play an item, as far as the engine has said.
    pub fn playable(&self, item: ItemId) -> Playable {
        self.local.playable.get(&item).copied().unwrap_or(Playable::Unknown)
    }

    // -----------------------------------------------------------------------------------------
    // Admission and the guest's link
    // -----------------------------------------------------------------------------------------

    /// A connection sent `hello`. See [`HostSession::knock`]. What the session wants sent to
    /// a guest it lets in is in the effects, ahead of anything that follows from it.
    pub fn knock(&mut self, now: HostMicros, key: Key, hello: &Hello) -> (Door, Vec<HostEffect>) {
        let (door, out) = match self.session.knock(now, key, hello) {
            Knock::Refuse(reason) => (Door::Refuse(reason), Vec::new()),
            Knock::Return(out) => (Door::Open, out),
            Knock::Proof => (Door::Proof, Vec::new()),
        };
        (door, self.after(now, out))
    }

    /// The transport checked a proof. See [`HostSession::proof`].
    pub fn proof(
        &mut self,
        now: HostMicros,
        key: Key,
        hello: &Hello,
        proven: Proven,
    ) -> (Door, Vec<HostEffect>) {
        let (door, out) = door(self.session.proof(now, key, hello, proven));
        (door, self.after(now, out))
    }

    /// The host said yes or no to the join that is waiting. See [`HostSession::answer`].
    /// `None`: nobody was waiting any more.
    pub fn answer(&mut self, now: HostMicros, admit: bool) -> (Option<Door>, Vec<HostEffect>) {
        let (door, out) = match self.session.answer(now, admit) {
            Some(verdict) => {
                let (door, out) = door(verdict);
                (Some(door), out)
            }
            None => (None, Vec::new()),
        };
        (door, self.after(now, out))
    }

    /// The connection that was waiting for the host's answer went away.
    pub fn knock_gone(&mut self) {
        self.session.knock_gone();
    }

    /// A message from the guest in seat `who`, already decoded and validated.
    pub fn receive(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        message: GuestMessage,
    ) -> Vec<HostEffect> {
        let report = matches!(message, GuestMessage::Status(_));
        let out = self.session.receive(now, who, message);
        if report
            && self.session.here(who)
            && let Some(status) = self.session.status_of(who)
        {
            let mut report = *status;
            if self.session.minor(who).is_none_or(|m| m < orca_protocol::MINOR_VOICE_TIMING) {
                report.voice_timing = None;
            }
            if self.session.minor(who).is_none_or(|m| m < orca_protocol::MINOR_VOICE_CHECK)
                && let Some(t) = &mut report.voice_timing
            {
                t.check = None;
            }
            self.local.alignment.observe(now, who, &report);
        }
        self.after(now, out)
    }

    /// A guest's connection dropped.
    pub fn link_lost(&mut self, now: HostMicros, who: ParticipantId) -> Vec<HostEffect> {
        let out = self.session.link_lost(now, who);
        self.after(now, out)
    }

    /// A guest sent something that breaks the protocol.
    pub fn violation(&mut self, now: HostMicros, who: ParticipantId) -> Vec<HostEffect> {
        let out = self.session.violation(now, who);
        self.after(now, out)
    }

    // -----------------------------------------------------------------------------------------
    // What the host does in Orca
    // -----------------------------------------------------------------------------------------

    /// The host does something in the Pod.
    pub fn act(
        &mut self,
        now: HostMicros,
        action: Action,
    ) -> (Result<Outcome, RejectReason>, Vec<HostEffect>) {
        let (result, out) = self.session.act(now, action);
        (result, self.after(now, out))
    }

    /// The host says something in the Pod's chat (minor 4).
    pub fn say(
        &mut self,
        now: HostMicros,
        text: String,
    ) -> (Result<(), RejectReason>, Vec<HostEffect>) {
        match self.session.say(now, text) {
            Ok(out) => (Ok(()), self.after(now, out)),
            Err(reason) => (Err(reason), Vec::new()),
        }
    }

    /// Change what the guest may do.
    pub fn set_permissions(
        &mut self,
        now: HostMicros,
        permissions: Permissions,
    ) -> Vec<HostEffect> {
        let out = self.session.set_permissions(now, permissions);
        self.after(now, out)
    }

    /// Change the host's own picture. A guest that is here is told.
    pub fn set_picture(
        &mut self,
        now: HostMicros,
        picture: Option<orca_protocol::PictureBytes>,
    ) -> Vec<HostEffect> {
        let out = self.session.set_picture(picture);
        self.after(now, out)
    }

    /// Whether new guests need approval for both links and codes.
    pub const fn set_confirm_everyone(&mut self, on: bool) {
        self.session.set_confirm_everyone(on);
    }

    /// Take a guest out of the Pod.
    pub fn remove_guest(&mut self, now: HostMicros, who: ParticipantId) -> Vec<HostEffect> {
        let out = self.session.remove_guest(now, who);
        self.after(now, out)
    }

    /// End the Pod. The player is left as it is.
    pub fn end(&mut self, now: HostMicros, reason: orca_protocol::EndReason) -> Vec<HostEffect> {
        let out = self.session.end(reason);
        self.after(now, out)
    }

    /// Change the values the follower works with. The start lead goes to the session.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        let tuning = tuning.clamped();
        self.local.follower.set_tuning(tuning);
        self.session.set_start_lead(tuning.start_lead_ms);
    }

    /// How long the host's player is expected to take from play being pressed until it runs,
    /// in milliseconds, for as long as this side has not measured a start itself: what an
    /// earlier Pod learned about the player, or what was measured for players of its kind.
    pub fn set_start_delay_guess(&mut self, ms: i32) {
        self.local.follower.set_start_delay_guess(ms);
    }

    /// The same for the first start of a track that the player has only just loaded.
    pub fn set_first_start_delay_guess(&mut self, ms: i32) {
        self.local.follower.set_first_start_delay_guess(ms);
    }

    /// How long the host's player is expected to take to act on a seek while it plays, in
    /// milliseconds, for as long as this side has not judged a seek itself.
    pub fn set_seek_lead_guess(&mut self, ms: i32) {
        self.local.follower.set_seek_lead_guess(ms);
    }

    /// Line the host's player up with the Pod now, and try again what failed.
    pub fn resync(&mut self, now: HostMicros) -> Vec<HostEffect> {
        let first = self.local.follower.resync(now);
        self.route(now, first, Vec::new())
    }

    /// Follow the Pod, or leave the player to the host.
    pub fn set_following(&mut self, now: HostMicros, following: bool) -> Vec<HostEffect> {
        let first = self.local.follower.set_following(now, following);
        self.route(now, first, Vec::new())
    }

    // -----------------------------------------------------------------------------------------
    // The host's player
    // -----------------------------------------------------------------------------------------

    /// Whether the player plays an advertisement now. A load that waits behind one has longer.
    /// Told before [`Self::saw`] with what the player shows at that moment.
    pub fn set_advert(&mut self, now: HostMicros, on: bool) {
        self.local.set_advert(now, on);
    }

    /// What the host's player shows now.
    pub fn saw(&mut self, now: HostMicros, observed: Observed) -> Vec<HostEffect> {
        let first = self.local.saw(now, observed);
        self.route(now, first, Vec::new())
    }

    /// A command for the player was carried out, or failed.
    pub fn done(&mut self, now: HostMicros, id: u64, answer: Answer) -> Vec<HostEffect> {
        let first = self.local.done(now, id, answer);
        self.route(now, first, Vec::new())
    }

    /// Whether the host's service can play an item.
    pub fn set_playable(
        &mut self,
        now: HostMicros,
        item: ItemId,
        playable: Playable,
    ) -> Vec<HostEffect> {
        self.local.playable.insert(item, playable);
        self.after(now, Vec::new())
    }

    // -----------------------------------------------------------------------------------------
    // Time
    // -----------------------------------------------------------------------------------------

    /// The next host time at which [`HostSide::tick`] has something to do.
    pub fn deadline(&self) -> Option<HostMicros> {
        if self.session.over().is_some() {
            return None;
        }
        let status = self.session.anyone_here().then_some(self.local.next_status);
        [self.session.deadline(), self.local.deadline(), status].into_iter().flatten().min()
    }

    /// Time has passed.
    pub fn tick(&mut self, now: HostMicros) -> Vec<HostEffect> {
        let mut effects: Vec<HostEffect> =
            self.session.tick(now).into_iter().map(HostEffect::Session).collect();
        let mut orders = Vec::new();
        let first = self.local.tick(now, &mut orders);
        effects.extend(orders.into_iter().map(HostEffect::Player));
        let mut effects = self.route(now, first, effects);
        if now >= self.local.next_status {
            self.local.next_status = now.saturating_add(STATUS_EVERY_US);
            let mut status = self.local.status(now, self.session.seq(), Some, None);
            status.voice_timing = self.local.alignment.local(
                ParticipantId::HOST,
                &status,
                self.local.output.fresh(now),
                &self.local.follower,
                self.local.voice_target,
                self.local.output.buffer(now, self.local.voice_buffer),
            );
            self.local.alignment.observe(now, ParticipantId::HOST, &status);
            status.voice_timing = self.local.alignment.aggregate(now);
            status.singer_lead_ms = self.local.alignment.lead(now);
            status.utc_anchor =
                self.local.utc.filter(|a| now.abs_diff(a.measured_us) <= 75_000_000);
            effects.extend(self.session.report(status).into_iter().map(HostEffect::Session));
        }
        effects
    }

    // -----------------------------------------------------------------------------------------
    // Joining the two
    // -----------------------------------------------------------------------------------------

    fn target(&self) -> Option<Target> {
        if self.session.over().is_some() {
            return None;
        }
        let current = self.session.queue().current().map(|item| (item.id, item.track.duration_ms));
        Some(self.local.target(self.session.timeline(), current))
    }

    fn after(&mut self, now: HostMicros, out: Vec<HostOutput>) -> Vec<HostEffect> {
        let effects = out.into_iter().map(HostEffect::Session).collect();
        self.route(now, Vec::new(), effects)
    }

    /// Hand the follower's outputs to the session and the session's timeline to the follower,
    /// until neither has anything new for the other.
    fn route(
        &mut self,
        now: HostMicros,
        first: Vec<FollowOutput>,
        mut effects: Vec<HostEffect>,
    ) -> Vec<HostEffect> {
        self.forget_old_items();
        let mut todo: VecDeque<FollowOutput> = first.into();
        self.local.alignment.track(Some(self.session.timeline()), self.session.voices());
        let delay = crate::voice::delay(
            self.session.voices(),
            ParticipantId::HOST,
            self.local.output.buffer(now, self.local.voice_buffer),
        );
        self.local.voice_target =
            self.local.alignment.adjust(now, delay, self.local.output.fresh(now));
        self.local.follower.set_voice_delay(now, self.local.voice_target);
        todo.extend(self.local.follower.set_target(now, self.target()));
        let mut steps = 0;
        while let Some(output) = todo.pop_front() {
            steps += 1;
            if steps > MOST_STEPS {
                break;
            }
            match output {
                FollowOutput::Do { id, command } => {
                    effects.push(HostEffect::Player(self.local.order(now, id, command)));
                }
                FollowOutput::Ready(ready) => {
                    let out = self.session.ready(now, ready);
                    effects.extend(out.into_iter().map(HostEffect::Session));
                    todo.extend(self.local.follower.set_target(now, self.target()));
                }
                FollowOutput::Intend { generation, action } => {
                    let mut accepted = false;
                    if generation == self.session.timeline().generation {
                        let (result, out) = self.session.act(now, action);
                        effects.extend(out.into_iter().map(HostEffect::Session));
                        accepted = result == Ok(Outcome::Applied);
                    }
                    todo.extend(self.local.follower.set_target(now, self.target()));
                    if !accepted {
                        todo.extend(self.local.follower.answered(now, false));
                    }
                }
            }
        }
        effects
    }

    /// What is known about items that have left the queue is dropped.
    fn forget_old_items(&mut self) {
        let queue = self.session.queue();
        if self.local.playable.len() > queue.len() {
            self.local.playable.retain(|item, _| queue.item(*item).is_some());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The guest
// ---------------------------------------------------------------------------------------------

/// The guest's side of a Pod.
#[derive(Clone, Debug)]
pub struct GuestSide {
    session: GuestSession,
    local: Local,
    /// Intents that came from the guest's player and have no answer yet.
    from_player: HashSet<OpId>,
}

impl GuestSide {
    /// A guest that has not connected yet. The clock is run at the pace the tuning names.
    pub fn new(config: GuestConfig, tuning: Tuning) -> Self {
        let mut side = Self {
            session: GuestSession::new(config),
            local: Local::new(tuning),
            from_player: HashSet::new(),
        };
        side.pace_clock(tuning.clamped());
        side
    }

    /// The tuning's two values about the clock go to the estimator. The rest of how it is run
    /// stays as it was.
    fn pace_clock(&mut self, tuning: Tuning) {
        let config = ClockConfig {
            interval_ms: tuning.clock_interval_ms,
            window: tuning.clock_window as usize,
            ..self.session.clock_config()
        };
        self.session.set_clock_config(config);
    }

    /// The session, to read.
    pub const fn session(&self) -> &GuestSession {
        &self.session
    }

    /// Takes the Pod over from the host, who handed it to this guest (minor 8). Gives this
    /// side as the host it is from now on: the Pod as this guest held it, its own seat and
    /// the host's swapped, the same player on the same track. The engine calls
    /// [`HostSide::begin`] on it once and is done with this value. `None`: this guest is not
    /// in a Pod.
    pub fn take_over(&self, now: u64, takeover: &Takeover, seed: u64) -> Option<HostSide> {
        let mut estate = self.session.estate(now)?;
        let you = self.session.you();
        for (id, person) in &mut estate.people {
            if *id == you {
                person.key = Some(takeover.former.0);
            } else if let Some(seat) = takeover.seats.iter().find(|seat| seat.who == *id) {
                person.key = Some(seat.key.0);
                person.minor = seat.minor;
            }
        }
        let mut config = HostConfig::new(
            estate.pod,
            self.session.started_unix_ms(),
            self.session.profile().clone(),
            seed,
        );
        config.permissions = estate.permissions;
        config.picture = self.session.picture().cloned();
        let session = HostSession::taking_over(config, estate, now);
        Some(HostSide { session, local: self.local.clone() })
    }

    /// The follower of the guest's player, to read.
    pub const fn follower(&self) -> &Follower {
        &self.local.follower
    }

    pub fn set_voice_buffer(&mut self, ms: Option<u16>) {
        self.local.voice_buffer = ms.unwrap_or(40).min(2000);
    }

    /// Local estimate only. Stale output samples expire independently of the call.
    pub fn set_voice_output(&mut self, now: u64, singer_ms: u16, listener_ms: i16) {
        self.local.output = crate::voice::Output::new(now, singer_ms, listener_ms);
    }

    /// The scan is local. Only the combined readiness bit crosses the wire.
    pub fn voice_scan(&mut self, ping: Option<u16>, singer_ready: bool, listener_ready: bool) {
        self.local.output.sampled = true;
        self.local.output.ping = ping;
        self.local.output.singer_ready = singer_ready;
        self.local.output.listener_ready = listener_ready;
    }

    pub fn voice_synced(&self, now: u64) -> Option<bool> {
        let turns = self.session.voices();
        if turns.seats.len() < 2 || !turns.seats.iter().any(|s| s.who == self.session.you()) {
            return None;
        }
        self.local
            .alignment
            .received(now)
            .filter(|t| t.check.is_some())
            .map(|t| t.synced && self.local.voice_current(now))
    }

    pub fn voice_complete(&self, now: u64) -> bool {
        self.local.alignment.received(now).and_then(|t| t.check).is_some_and(|c| c.complete)
    }

    /// The numbers about the guest's own player.
    pub fn status(&self, now: u64) -> FollowStatus {
        self.local.follower.status(now)
    }

    /// Whether the guest's service can play an item, as far as the engine has said.
    pub fn playable(&self, item: ItemId) -> Playable {
        self.local.playable.get(&item).copied().unwrap_or(Playable::Unknown)
    }

    // -----------------------------------------------------------------------------------------
    // The link
    // -----------------------------------------------------------------------------------------

    /// Refresh the local reference. The guest needs a matching reference from the host.
    pub fn set_utc(&mut self, anchor: Option<orca_protocol::clock::UtcAnchor>) {
        self.session.set_utc(anchor);
    }

    /// A connection to the host is open. See [`GuestSession::connected`].
    pub fn connected(&mut self, now: u64, proof: Option<Proof>) -> Vec<GuestEffect> {
        let out = self.session.connected(now, proof);
        self.after(now, out)
    }

    /// The connection dropped.
    pub fn link_lost(&mut self, now: u64) -> Vec<GuestEffect> {
        let out = self.session.link_lost(now);
        self.after(now, out)
    }

    /// A message from the host, already decoded and validated.
    pub fn receive(&mut self, now: u64, message: HostMessage) -> Vec<GuestEffect> {
        if self.joined()
            && self.session.voice_enabled()
            && let HostMessage::Status(status) = &message
        {
            let minor = self.session.seat().map_or(0, |s| s.minor);
            let mut report = *status;
            if minor < orca_protocol::MINOR_VOICE_TIMING {
                report.voice_timing = None;
            }
            if minor < orca_protocol::MINOR_VOICE_CHECK
                && let Some(t) = &mut report.voice_timing
            {
                t.check = None;
            }
            if minor >= orca_protocol::MINOR_VOICE_LEAD {
                self.local.alignment.receive(now, &report);
            } else {
                if let Some(host_now) = self.session.host_time(now) {
                    self.local.alignment.observe_lead(now, host_now, ParticipantId::HOST, &report);
                }
            }
        }
        let out = self.session.receive(now, message);
        self.after(now, out)
    }

    /// The host sent something that breaks the protocol.
    pub fn violation(&mut self, now: u64) -> Vec<GuestEffect> {
        let out = self.session.violation();
        self.after(now, out)
    }

    /// A datagram from the host.
    pub fn datagram(&mut self, now: u64, bytes: &[u8]) -> Vec<GuestEffect> {
        self.session.datagram(now, bytes);
        self.after(now, Vec::new())
    }

    // -----------------------------------------------------------------------------------------
    // What the guest does in Orca
    // -----------------------------------------------------------------------------------------

    /// Ask the host for something. The answer comes back as [`GuestOutput::Answered`].
    pub fn intend(&mut self, now: u64, op: OpId, action: Action) -> Vec<GuestEffect> {
        let out = self.session.intend(op, action);
        self.after(now, out)
    }

    /// Leave the Pod. The player is left as it is.
    pub fn leave(&mut self, now: u64) -> Vec<GuestEffect> {
        let out = self.session.leave();
        self.after(now, out)
    }

    /// Change the guest's own picture. The host is told.
    pub fn set_picture(
        &mut self,
        now: u64,
        picture: Option<orca_protocol::PictureBytes>,
    ) -> Vec<GuestEffect> {
        let out = self.session.set_picture(picture);
        self.after(now, out)
    }

    /// Ask the host for the whole state again.
    pub fn refetch(&mut self, now: u64) -> Vec<GuestEffect> {
        let out = self.session.resync();
        self.after(now, out)
    }

    /// Forget what was measured about the host's clock and measure again.
    pub fn reset_clock(&mut self, now: u64) -> Vec<GuestEffect> {
        self.session.reset_clock(now);
        self.after(now, Vec::new())
    }

    /// Change how the clock estimator is run.
    pub fn set_clock_config(&mut self, config: ClockConfig) {
        self.session.set_clock_config(config);
    }

    /// Change the values the follower works with, and the pace of the clock exchange.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        let tuning = tuning.clamped();
        self.local.follower.set_tuning(tuning);
        self.pace_clock(tuning);
    }

    /// How long the guest's player is expected to take from play being pressed until it
    /// runs, in milliseconds, for as long as this side has not measured a start itself.
    pub fn set_start_delay_guess(&mut self, ms: i32) {
        self.local.follower.set_start_delay_guess(ms);
    }

    /// The same for the first start of a track that the player has only just loaded.
    pub fn set_first_start_delay_guess(&mut self, ms: i32) {
        self.local.follower.set_first_start_delay_guess(ms);
    }

    /// How long the guest's player is expected to take to act on a seek while it plays, in
    /// milliseconds, for as long as this side has not judged a seek itself.
    pub fn set_seek_lead_guess(&mut self, ms: i32) {
        self.local.follower.set_seek_lead_guess(ms);
    }

    /// Line the guest's player up with the Pod now, and try again what failed.
    pub fn resync(&mut self, now: u64) -> Vec<GuestEffect> {
        let first = self.local.follower.resync(now);
        self.route(now, first, Vec::new())
    }

    /// Follow the Pod, or leave the player to the guest.
    pub fn set_following(&mut self, now: u64, following: bool) -> Vec<GuestEffect> {
        let first = self.local.follower.set_following(now, following);
        self.route(now, first, Vec::new())
    }

    // -----------------------------------------------------------------------------------------
    // The guest's player
    // -----------------------------------------------------------------------------------------

    /// Whether the player plays an advertisement now. A load that waits behind one has longer.
    /// Told before [`Self::saw`] with what the player shows at that moment.
    pub fn set_advert(&mut self, now: u64, on: bool) {
        self.local.set_advert(now, on);
    }

    /// What the guest's player shows now.
    pub fn saw(&mut self, now: u64, observed: Observed) -> Vec<GuestEffect> {
        let first = self.local.saw(now, observed);
        self.route(now, first, Vec::new())
    }

    /// A command for the player was carried out, or failed.
    pub fn done(&mut self, now: u64, id: u64, answer: Answer) -> Vec<GuestEffect> {
        let first = self.local.done(now, id, answer);
        self.route(now, first, Vec::new())
    }

    /// Whether the guest's service can play an item.
    pub fn set_playable(&mut self, now: u64, item: ItemId, playable: Playable) -> Vec<GuestEffect> {
        self.local.playable.insert(item, playable);
        self.after(now, Vec::new())
    }

    // -----------------------------------------------------------------------------------------
    // Time
    // -----------------------------------------------------------------------------------------

    /// The next time on the guest's clock at which [`GuestSide::tick`] has something to do.
    pub fn deadline(&self) -> Option<u64> {
        if self.session.over().is_some() {
            return None;
        }
        let status = self.joined().then_some(self.local.next_status);
        [self.session.deadline(), self.local.deadline(), status].into_iter().flatten().min()
    }

    /// Time has passed.
    pub fn tick(&mut self, now: u64) -> Vec<GuestEffect> {
        let out = self.session.tick(now);
        let mut effects = self.sift(now, out);
        let mut orders = Vec::new();
        let first = self.local.tick(now, &mut orders);
        effects.extend(orders.into_iter().map(GuestEffect::Player));
        let mut effects = self.route(now, first, effects);
        if self.joined() && now >= self.local.next_status {
            self.local.next_status = now.saturating_add(STATUS_EVERY_US);
            let session = &self.session;
            let mut status = self.local.status(
                now,
                session.seq(),
                // Map the position with the same clock estimate that the
                // follower used for this report's projected error.
                |local| local.checked_add_signed(session.clock_offset(now)?.0),
                session.clock_report(now),
            );
            if session.voice_enabled()
                && session
                    .seat()
                    .is_some_and(|seat| seat.minor >= orca_protocol::MINOR_VOICE_TIMING)
            {
                status.voice_timing = self.local.alignment.local(
                    session.you(),
                    &status,
                    self.local.output.fresh(now),
                    &self.local.follower,
                    self.local.voice_target,
                    self.local.output.buffer(now, self.local.voice_buffer),
                );
                if session.seat().is_none_or(|s| s.minor < orca_protocol::MINOR_VOICE_CHECK)
                    && let Some(t) = &mut status.voice_timing
                {
                    t.check = None;
                }
            }
            effects.extend(self.session.report(status).into_iter().map(GuestEffect::Session));
        }
        effects
    }

    // -----------------------------------------------------------------------------------------
    // Joining the two
    // -----------------------------------------------------------------------------------------

    fn joined(&self) -> bool {
        self.session.stage() == crate::guest::Stage::Joined
    }

    /// While the link is down the player goes on with the timeline the guest last knew, so
    /// that a short drop is not heard. Once the Pod is over for the guest nothing is followed.
    fn target(&self) -> Option<Target> {
        if self.session.over().is_some() {
            return None;
        }
        let timeline = self.session.timeline()?;
        let current = self
            .session
            .queue()
            .and_then(|queue| queue.current())
            .map(|item| (item.id, item.track.duration_ms));
        Some(self.local.target(timeline, current))
    }

    fn after(&mut self, now: u64, out: Vec<GuestOutput>) -> Vec<GuestEffect> {
        let effects = self.sift(now, out);
        self.route(now, Vec::new(), effects)
    }

    /// Answers to intents that came from the player go to the follower. Everything else is for
    /// the engine.
    fn sift(&mut self, now: u64, out: Vec<GuestOutput>) -> Vec<GuestEffect> {
        let mut effects = Vec::new();
        let mut first = Vec::new();
        for output in out {
            match output {
                GuestOutput::Answered { op, outcome, .. } if self.from_player.remove(&op) => {
                    // The events an accepted intent caused came before its answer, so the
                    // timeline already says what the Pod made of it.
                    first.extend(self.local.follower.answered(now, outcome == Outcome::Applied));
                }
                other => effects.push(GuestEffect::Session(other)),
            }
        }
        if first.is_empty() { effects } else { self.route(now, first, effects) }
    }

    fn route(
        &mut self,
        now: u64,
        first: Vec<FollowOutput>,
        mut effects: Vec<GuestEffect>,
    ) -> Vec<GuestEffect> {
        self.forget_old_items();
        let mut todo: VecDeque<FollowOutput> = first.into();
        let clock = self.session.clock_offset(now);
        let timeline = self
            .session
            .timeline()
            .filter(|_| self.joined() && clock.is_some_and(|(_, fresh)| fresh));
        self.local.alignment.track(timeline, self.session.voices());
        let delay = if self.session.voice_enabled() {
            crate::voice::delay(
                self.session.voices(),
                self.session.you(),
                self.local.output.buffer(now, self.local.voice_buffer),
            )
        } else {
            0
        };
        self.local.voice_target =
            self.local.alignment.adjust(now, delay, self.local.output.fresh(now));
        self.local.follower.set_voice_delay(now, self.local.voice_target);
        todo.extend(self.local.follower.set_clock(now, clock));
        todo.extend(self.local.follower.set_target(now, self.target()));
        let mut steps = 0;
        while let Some(output) = todo.pop_front() {
            steps += 1;
            if steps > MOST_STEPS {
                break;
            }
            match output {
                FollowOutput::Do { id, command } => {
                    effects.push(GuestEffect::Player(self.local.order(now, id, command)));
                }
                FollowOutput::Ready(ready) => {
                    let out = self.session.ready(ready);
                    effects.extend(out.into_iter().map(GuestEffect::Session));
                }
                FollowOutput::Intend { generation, action } => {
                    let current = self.session.timeline().map(|timeline| timeline.generation);
                    let mut refused = current != Some(generation);
                    if !refused {
                        let op = OpId::random();
                        for output in self.session.intend(op, action) {
                            match output {
                                // Turned down on the spot: not in the Pod, or too many waiting.
                                GuestOutput::Answered { .. } => refused = true,
                                other => effects.push(GuestEffect::Session(other)),
                            }
                        }
                        if !refused {
                            self.from_player.insert(op);
                        }
                    }
                    if refused {
                        todo.extend(self.local.follower.answered(now, false));
                    }
                }
            }
        }
        effects
    }

    fn forget_old_items(&mut self) {
        let Some(queue) = self.session.queue() else {
            return;
        };
        if self.local.playable.len() > queue.len() {
            self.local.playable.retain(|item, _| queue.item(*item).is_some());
        }
    }
}

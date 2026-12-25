// <wtl> project: orca | file: crates/session/src/guest.rs | author: watchthelight </wtl>
//! The guest's side of a Pod: a copy of the host's state, kept current from the host's events.
//!
//! Like the host's side it does no input or output. The engine hands it what arrived and what
//! time it is, and gets back what to send. The guest decides nothing about the Pod. It asks, with
//! intents, and shows what the host answered.
//!
//! Times passed in are the guest's own monotonic clock in microseconds. Host time appears only
//! inside the copied state, and [`GuestSession::host_time`] converts.

use std::collections::{BTreeMap, VecDeque};

use orca_protocol::{
    Action, Admit, EndReason, Event, EventEnvelope, GuestMessage, Hello, HostAt, HostMessage,
    HostMicros, Intent, MIN_MINOR, MINOR, MINOR_HANDOVER, Moved, OfferEnd, OpId, Outcome,
    Participant, ParticipantChange, ParticipantId, PeerStatus, PerPeer, Permissions, Picture,
    PictureBytes, PlayState, PodId, Presence, Profile, Proof, Readiness, Ready, RefuseReason,
    RejectReason, RepeatMode, Snapshot, Takeover, Timeline, Validate,
    clock::{ClockPacket, PING_LEN},
    close,
};
use orca_queue::Queue;
use orca_sync::{Clock, ClockConfig, ClockEstimate, ClockStats};

use crate::handover::{Estate, Person, swap_queue, swap_seats};

/// How long the host may take to answer `hello`, in milliseconds.
pub const HELLO_MS: u32 = 10_000;

/// Added to the time the host said it would take to decide, in milliseconds.
pub const PENDING_SLACK_MS: u32 = 5_000;

/// Intents that may wait for their answer at once. One more is answered here, without the host.
pub const MAX_PENDING: usize = 64;

/// What a guest joins with.
#[derive(Clone, Debug)]
pub struct GuestConfig {
    /// Name and version of this build, for the host's inspector.
    pub app: String,
    /// The guest's own profile.
    pub profile: Profile,
    /// How the clock estimator is run.
    pub clock: ClockConfig,
    /// The guest's wall clock at guest time zero, in milliseconds since 1970. It is used only to
    /// say the clock offset in familiar terms. Nothing is scheduled by it.
    pub started_unix_ms: u64,
    /// The guest's own profile picture, sent once it is in the Pod.
    pub picture: Option<PictureBytes>,
}

/// How the Pod ended for this guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    /// The host did not let the guest in.
    Refused(RefuseReason),
    /// The host ended the Pod, or took the guest out of it.
    Ended(EndReason),
    /// The guest left.
    Left,
    /// The link dropped and the host did not come back in time.
    HostLost,
    /// The host did not answer in time.
    Unanswered,
    /// The host sent something that breaks the protocol.
    Violation,
}

/// Something the engine has to do for the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuestOutput {
    /// Send this to the host.
    Send(GuestMessage),
    /// Send this clock packet as a datagram.
    Datagram([u8; PING_LEN]),
    /// Close the connection with this code, after what was sent before it.
    Close(u32),
    /// The link is gone. Connect to the host again, then call [`GuestSession::connected`].
    Redial,
    /// The Pod has a new host (minor 8). Let go of the connection, connect there, then call
    /// [`GuestSession::connected`]. The seat is the same.
    Move(HostAt),
    /// The host offered the Pod to a guest, or that offer is over (minor 8).
    Offer {
        /// The guest the Pod is offered to now, if any.
        to: Option<ParticipantId>,
        /// Why the offer before it came to nothing.
        end: Option<OfferEnd>,
    },
    /// The host hands the Pod to this guest, who said yes (minor 8). The engine turns this
    /// side into the host with `GuestSide::take_over`.
    Takeover(Box<Takeover>),
    /// An intent got its answer.
    Answered {
        /// The intent.
        op: OpId,
        /// What became of it.
        outcome: Outcome,
        /// Why it was rejected.
        reason: Option<RejectReason>,
    },
    /// The Pod is over for this guest. Nothing more will come.
    Over(Finish),
}

/// Where the guest stands with the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// No connection was made yet.
    New,
    /// `hello` is sent and not answered.
    Greeting,
    /// The host is being asked whether to let the guest in.
    Waiting,
    /// In the Pod.
    Joined,
    /// The link dropped. The seat is kept for a while.
    Away,
    /// Over.
    Over(Finish),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    New,
    Greeting {
        until: u64,
    },
    Waiting {
        until: u64,
    },
    /// `welcome` came, the snapshot has not.
    Syncing {
        until: u64,
    },
    Joined,
    Away,
    Over(Finish),
}

/// What `welcome` said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// The Pod's id.
    pub pod: PodId,
    /// The minor protocol version both sides speak.
    pub minor: u16,
    /// The host's wall clock at host time zero, in milliseconds since 1970.
    pub created_unix_ms: u64,
    /// How long the host keeps the seat of a dropped guest, in milliseconds.
    pub grace_ms: u32,
    /// The seat this guest holds.
    pub you: ParticipantId,
}

/// The guest's copy of the Pod.
#[derive(Clone, Debug)]
struct Replica {
    seq: u64,
    queue: Queue,
    timeline: Timeline,
    readiness: PerPeer<Readiness>,
    host: Participant,
    me: Participant,
    /// The other guests, by seat (docs/decisions/0013-three-person-pods.md and
    /// docs/decisions/0019-eight-person-pods.md).
    others: BTreeMap<ParticipantId, Participant>,
    permissions: Permissions,
    /// The queue revision of the last `reordered` event and who caused it. A copy fetched
    /// whole does not know.
    reordered: Option<(u64, ParticipantId)>,
}

/// The guest's session.
#[derive(Clone, Debug)]
pub struct GuestSession {
    app: String,
    profile: Profile,
    phase: Phase,
    seat: Option<Seat>,
    replica: Option<Replica>,
    /// A snapshot was asked for. Events are not applied until it is here.
    resyncing: bool,
    /// The connection in use came after a drop: when its snapshot is here, intents without an
    /// answer go out again.
    returning: bool,
    /// When the host gives up the seat of this guest.
    away_until: Option<u64>,
    pending: VecDeque<Intent>,
    last_ready: Option<Ready>,
    clock: Clock,
    utc: Option<orca_protocol::clock::UtcAnchor>,
    started_unix_ms: u64,
    next_ping: u64,
    host_status: Option<PeerStatus>,
    picture: Option<PictureBytes>,
    host_picture: Option<PictureBytes>,
    /// The other guests' pictures, by seat.
    others_pictures: BTreeMap<ParticipantId, PictureBytes>,
    resyncs: u64,
    unknown: u64,
    /// The Pod's chat as this guest heard it. Kept outside the replica, so a resync does not
    /// lose it.
    chat: crate::Chat,
    voices: orca_protocol::Voices,
    voice_enabled: bool,
    /// Whose player plays an advertisement now, as the host said.
    adverts: std::collections::BTreeSet<ParticipantId>,
    /// The questions about tracks that are not queued yet, and their answers (minor 7).
    asks: crate::Asks,
    /// The guest the host offers the Pod to, if any (minor 8).
    offer: Option<ParticipantId>,
    /// On the way to a new host (minor 8). That host may need a moment before it knows this
    /// guest's seat, so a no from it is not the end while the seat is kept.
    moving: bool,
}

impl GuestSession {
    /// A guest that has not connected yet.
    pub fn new(config: GuestConfig) -> Self {
        Self {
            app: config.app,
            profile: config.profile,
            phase: Phase::New,
            seat: None,
            replica: None,
            resyncing: false,
            returning: false,
            away_until: None,
            pending: VecDeque::new(),
            last_ready: None,
            clock: Clock::new(config.clock),
            utc: None,
            started_unix_ms: config.started_unix_ms,
            next_ping: 0,
            host_status: None,
            picture: config.picture,
            host_picture: None,
            others_pictures: BTreeMap::new(),
            resyncs: 0,
            unknown: 0,
            chat: crate::Chat::default(),
            voices: orca_protocol::Voices::default(),
            voice_enabled: false,
            adverts: std::collections::BTreeSet::new(),
            asks: crate::Asks::default(),
            offer: None,
            moving: false,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Handing the Pod to a guest (minor 8)
    // -----------------------------------------------------------------------------------------

    /// The guest the host offers the Pod to, if any.
    pub const fn offer(&self) -> Option<ParticipantId> {
        self.offer
    }

    /// Whether the host speaks a version that can hand the Pod over.
    pub fn speaks_handover(&self) -> bool {
        self.seat.as_ref().is_some_and(|seat| seat.minor >= MINOR_HANDOVER)
    }

    /// This side's wall clock at its own time zero, in milliseconds since 1970.
    pub const fn started_unix_ms(&self) -> u64 {
        self.started_unix_ms
    }

    /// This guest's own profile.
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    /// The Pod as this guest carries it into the host's seat: the guest's copy with its own
    /// seat and the host's swapped, and the timeline on the guest's own clock, which is the
    /// Pod's clock from then on. `None` when this guest is not in a Pod.
    pub(crate) fn estate(&self, now: u64) -> Option<Estate> {
        let (seat, replica) = (self.seat.as_ref()?, self.replica.as_ref()?);
        if self.phase != Phase::Joined {
            return None;
        }
        let (a, b) = (ParticipantId::HOST, seat.you);
        let duration_ms = replica.queue.current().map_or(0, |item| item.track.duration_ms);
        // Where the track is now, by the host's clock as this side knows it. Without that
        // clock the track stands where the host last placed it.
        let position_ms = match (replica.timeline.state, self.host_time(now)) {
            (PlayState::Playing, Some(host_now)) => {
                replica.timeline.position_at(host_now, duration_ms)
            }
            _ => replica.timeline.position_ms,
        };
        let timeline = Timeline { position_ms, at: now, ..replica.timeline };
        let mut people = BTreeMap::new();
        // The host that hands over sits where this guest sat. Its key comes with `takeover`.
        people.insert(
            b,
            Person {
                profile: replica.host.profile.clone(),
                picture: self.host_picture.clone(),
                key: None,
                minor: seat.minor,
            },
        );
        for (id, other) in &replica.others {
            let picture = self.others_pictures.get(id).cloned();
            let person = Person { profile: other.profile.clone(), picture, key: None, minor: 0 };
            people.insert(*id, person);
        }
        let mut chat = self.chat.clone();
        chat.swap_seats(a, b);
        Some(Estate {
            pod: seat.pod,
            seq: replica.seq,
            queue: swap_queue(&replica.queue, a, b)?,
            timeline,
            readiness: swap_seats(&replica.readiness, a, b),
            permissions: replica.permissions,
            chat,
            grace_ms: seat.grace_ms,
            people,
        })
    }

    /// The session of a host that handed its Pod over and sits in seat `you` from now on. It
    /// holds the Pod as it was at that moment and is on its way to the new host, like a guest
    /// whose link dropped. `None` when the Pod it was handed has no host in it.
    pub(crate) fn moved_in(
        config: GuestConfig,
        estate: Estate,
        you: ParticipantId,
        now: u64,
    ) -> Option<Self> {
        let mut session = Self::new(config);
        let mut people = estate.people;
        let host = people.remove(&ParticipantId::HOST)?;
        session.seat = Some(Seat {
            pod: estate.pod,
            minor: MINOR,
            // The new host says what its clock read at zero when it lets this side in.
            created_unix_ms: session.started_unix_ms,
            grace_ms: estate.grace_ms,
            you,
        });
        session.host_picture = host.picture;
        let mut others = BTreeMap::new();
        for (id, person) in people {
            if !id.is_guest() || id == you {
                continue;
            }
            if let Some(picture) = person.picture {
                session.others_pictures.insert(id, picture);
            }
            let presence = Presence::Reconnecting;
            others.insert(id, Participant { id, profile: person.profile, presence });
        }
        session.replica = Some(Replica {
            seq: estate.seq,
            queue: estate.queue,
            timeline: estate.timeline,
            readiness: estate.readiness,
            host: Participant {
                id: ParticipantId::HOST,
                profile: host.profile,
                presence: Presence::Here,
            },
            me: Participant {
                id: you,
                profile: session.profile.clone(),
                presence: Presence::Reconnecting,
            },
            others,
            permissions: estate.permissions,
            reordered: None,
        });
        session.chat = estate.chat;
        session.phase = Phase::Away;
        session.away_until = Some(now.saturating_add(micros(estate.grace_ms)));
        session.moving = true;
        Some(session)
    }

    /// The Pod has a new host. This guest keeps its seat and goes there; the host that handed
    /// over and the new host have swapped theirs.
    fn moved(&mut self, now: u64, moved: &Moved) -> Vec<GuestOutput> {
        let Some(seat) = &self.seat else {
            return self.violation();
        };
        // The guest who takes the Pod is told with `takeover`, not with this.
        if moved.was == seat.you {
            return self.violation();
        }
        let (a, b) = (ParticipantId::HOST, moved.was);
        let grace = micros(seat.grace_ms);
        self.chat.swap_seats(a, b);
        let theirs = self.others_pictures.remove(&b);
        if let Some(old) = std::mem::replace(&mut self.host_picture, theirs) {
            self.others_pictures.insert(b, old);
        }
        self.voices = orca_protocol::Voices::default();
        self.voice_enabled = false;
        self.utc = None;
        self.adverts.clear();
        self.asks = crate::Asks::default();
        self.offer = None;
        self.host_status = None;
        if let Some(replica) = &mut self.replica {
            if let Some(queue) = swap_queue(&replica.queue, a, b) {
                replica.queue = queue;
            }
            replica.readiness = swap_seats(&replica.readiness, a, b);
            if let Some(mut next) = replica.others.remove(&b) {
                next.id = a;
                let mut old = std::mem::replace(&mut replica.host, next);
                old.id = b;
                old.presence = Presence::Reconnecting;
                replica.others.insert(b, old);
            }
            replica.me.presence = Presence::Reconnecting;
        }
        // The new host's clock is another one: what was measured about the old is dropped,
        // and nothing is followed by it until the new host has been heard.
        self.clock.reset();
        self.next_ping = now;
        self.resyncing = false;
        self.away_until = Some(now.saturating_add(grace));
        self.phase = Phase::Away;
        self.moving = true;
        vec![GuestOutput::Move(moved.host.clone())]
    }

    // -----------------------------------------------------------------------------------------
    // What the interface and the engine read
    // -----------------------------------------------------------------------------------------

    /// Where the guest stands.
    pub const fn stage(&self) -> Stage {
        match self.phase {
            Phase::New => Stage::New,
            Phase::Greeting { .. } | Phase::Syncing { .. } => Stage::Greeting,
            Phase::Waiting { .. } => Stage::Waiting,
            Phase::Joined => Stage::Joined,
            Phase::Away => Stage::Away,
            Phase::Over(finish) => Stage::Over(finish),
        }
    }

    /// How the Pod ended, once it has.
    pub const fn over(&self) -> Option<Finish> {
        match self.phase {
            Phase::Over(finish) => Some(finish),
            _ => None,
        }
    }

    /// The guest's own picture.
    pub const fn picture(&self) -> Option<&PictureBytes> {
        self.picture.as_ref()
    }

    /// The host's picture, once the host sent one.
    pub const fn host_picture(&self) -> Option<&PictureBytes> {
        self.host_picture.as_ref()
    }

    /// The other guests' pictures with their seats, for those the host passed one on and who
    /// are still in the Pod.
    pub fn others_pictures(&self) -> impl Iterator<Item = (ParticipantId, &PictureBytes)> {
        let others = self.replica.as_ref().map(|replica| &replica.others);
        self.others_pictures
            .iter()
            .filter(move |(of, _)| others.is_some_and(|others| others.contains_key(of)))
            .map(|(of, image)| (*of, image))
    }

    /// The seat this guest holds, once `welcome` said it.
    pub fn you(&self) -> ParticipantId {
        self.seat.as_ref().map_or(ParticipantId::GUEST, |seat| seat.you)
    }

    /// The other guests, in the order of their seats.
    pub fn others(&self) -> impl Iterator<Item = &Participant> {
        self.replica.iter().flat_map(|replica| replica.others.values())
    }

    /// Change the guest's own picture. A host that speaks minor version 1 is told.
    pub fn set_picture(&mut self, picture: Option<PictureBytes>) -> Vec<GuestOutput> {
        self.picture = picture;
        if self.phase == Phase::Joined && self.speaks_pictures() {
            vec![self.picture_message()]
        } else {
            Vec::new()
        }
    }

    fn speaks_pictures(&self) -> bool {
        self.seat.as_ref().is_some_and(|seat| seat.minor >= 1)
    }

    fn picture_message(&self) -> GuestOutput {
        GuestOutput::Send(GuestMessage::Picture(Picture {
            of: self.you(),
            image: self.picture.clone(),
        }))
    }

    /// What `welcome` said, once it came.
    pub const fn seat(&self) -> Option<&Seat> {
        self.seat.as_ref()
    }

    /// The queue as the host last described it.
    pub fn queue(&self) -> Option<&Queue> {
        self.replica.as_ref().map(|replica| &replica.queue)
    }

    /// The queue as it will be if the host accepts every intent that is still waiting. This is
    /// what the interface shows, so that a row stays where it was dropped.
    pub fn view(&self, now: u64) -> Option<Queue> {
        let replica = self.replica.as_ref()?;
        let mut queue = replica.queue.clone();
        let added = self.seat.as_ref().map_or(0, |seat| seat.created_unix_ms)
            + self.host_time(now).unwrap_or(0) / 1000;
        for intent in self.pending.iter().filter(|intent| drawn(&intent.action)) {
            // A step that does not fit is left out. The host's answer will say what happened.
            let _ = match &intent.action {
                Action::Add { items, place } => queue.add(items.clone(), place, self.you(), added),
                Action::Move { item, place } => queue.move_item(*item, place),
                Action::Remove { item } => queue.remove(*item),
                Action::Clear => queue.clear(intent.base_rev),
                Action::Repeat { mode } => queue.set_repeat(*mode),
                _ => continue,
            };
        }
        Some(queue)
    }

    /// Who caused the last `reordered` event, and the queue revision it made. None when the
    /// copy was fetched whole since, or the host's engine decided it.
    pub fn reordered(&self) -> Option<(u64, ParticipantId)> {
        self.replica.as_ref().and_then(|replica| replica.reordered)
    }

    /// The timeline as the host last described it.
    pub fn timeline(&self) -> Option<Timeline> {
        self.replica.as_ref().map(|replica| replica.timeline)
    }

    /// Who holds the current item.
    pub fn readiness(&self) -> Option<PerPeer<Readiness>> {
        self.replica.as_ref().map(|replica| replica.readiness)
    }

    /// The host's seat.
    pub fn host(&self) -> Option<&Participant> {
        self.replica.as_ref().map(|replica| &replica.host)
    }

    /// This guest's seat as the host describes it.
    pub fn me(&self) -> Option<&Participant> {
        self.replica.as_ref().map(|replica| &replica.me)
    }

    /// What the guest may do.
    /// The Pod's chat as this guest heard it.
    pub fn chat(&self) -> &[crate::ChatLine] {
        self.chat.lines()
    }

    pub fn voices(&self) -> &orca_protocol::Voices {
        &self.voices
    }

    pub(crate) fn voice_enabled(&self) -> bool {
        self.voice_enabled
    }

    /// The open questions about tracks that are not queued yet, and their answers.
    #[must_use]
    pub fn asks(&self) -> &crate::Asks {
        &self.asks
    }

    /// Whose player plays an advertisement now, as the host said.
    pub fn adverts(&self) -> Vec<ParticipantId> {
        self.adverts.iter().copied().collect()
    }

    pub fn permissions(&self) -> Option<Permissions> {
        self.replica.as_ref().map(|replica| replica.permissions)
    }

    /// The repeat mode.
    pub fn repeat(&self) -> RepeatMode {
        self.queue().map_or(RepeatMode::Off, Queue::repeat)
    }

    /// The number of the last event that was applied.
    pub fn seq(&self) -> u64 {
        self.replica.as_ref().map_or(0, |replica| replica.seq)
    }

    /// The host's last report about its own side.
    pub const fn host_status(&self) -> Option<&PeerStatus> {
        self.host_status.as_ref()
    }

    /// Intents that have no answer yet.
    pub fn waiting_intents(&self) -> usize {
        self.pending.len()
    }

    /// Intents without an answer that `view` draws into the queue. While this is not zero the
    /// queue of `view` is ahead of the host's. At zero it is the queue as the host last
    /// described it, and the host describes a change before it answers the intent that asked
    /// for it. So the interface can tell what the host agreed to from what was only asked for.
    pub fn drawn_intents(&self) -> usize {
        self.pending.iter().filter(|intent| drawn(&intent.action)).count()
    }

    /// How often the copy had to be fetched again because it no longer matched.
    pub const fn resyncs(&self) -> u64 {
        self.resyncs
    }

    /// Messages of a kind this build does not know, counted for the inspector.
    pub const fn unknown_messages(&self) -> u64 {
        self.unknown
    }

    /// When the host gives up this guest's seat, while the link is down.
    pub const fn away_until(&self) -> Option<u64> {
        self.away_until
    }

    /// The guest's last report about loading an item: the generation it was about, and whether
    /// the player holds the item or why it does not.
    pub const fn last_ready(&self) -> Option<Ready> {
        self.last_ready
    }

    // -----------------------------------------------------------------------------------------
    // The clock
    // -----------------------------------------------------------------------------------------

    /// Both sides have elected to participate and can exchange a reference.
    pub fn wants_utc(&self) -> bool {
        self.voice_enabled
            && self.phase == Phase::Joined
            && self.seat().is_some_and(|seat| seat.minor >= orca_protocol::MINOR_UTC)
            && self.voices.seats.iter().any(|s| s.who == self.you())
            && self.voices.seats.iter().any(|s| s.who == ParticipantId::HOST)
    }

    pub(crate) fn set_utc(&mut self, anchor: Option<orca_protocol::clock::UtcAnchor>) {
        self.utc = anchor;
    }

    /// The estimate of the host's clock.
    pub fn clock_estimate(&self, now: u64) -> Option<ClockEstimate> {
        let direct = self.clock.estimate(now)?;
        if self.wants_utc()
            && let Some(local) = self.utc
            && let Some(host) = self.host_status.and_then(|s| s.utc_anchor)
        {
            return Some(direct.with_utc(now, local, host));
        }
        Some(direct)
    }

    /// The estimate of the host's clock as an inspector shows it and a status report carries
    /// it: the offset is the host's wall clock minus this machine's, not the difference of two
    /// counters that started at different moments. Both sides say when their counter read zero
    /// to the millisecond, so the figure is good to about a millisecond on top of the
    /// uncertainty the estimate names.
    pub fn clock_report(&self, now: u64) -> Option<ClockEstimate> {
        let seat = self.seat.as_ref()?;
        let mut estimate = self.clock_estimate(now)?;
        estimate.offset_us =
            wall_offset(seat.created_unix_ms, self.started_unix_ms, estimate.offset_us);
        Some(estimate)
    }

    /// Counters of the clock exchange.
    pub fn clock_stats(&self) -> ClockStats {
        self.clock.stats()
    }

    /// The host time that belongs to a time on the guest's clock.
    pub fn host_time(&self, local: u64) -> Option<HostMicros> {
        local.checked_add_signed(self.clock_estimate(local)?.offset_us)
    }

    /// Host time minus guest time, and whether the estimate can be relied on.
    pub fn clock_offset(&self, now: u64) -> Option<(i64, bool)> {
        self.clock_estimate(now).map(|estimate| (estimate.offset_us, !estimate.stale))
    }

    /// How the clock estimator is run.
    pub const fn clock_config(&self) -> ClockConfig {
        self.clock.config()
    }

    /// Change how the clock estimator is run.
    pub fn set_clock_config(&mut self, config: ClockConfig) {
        self.clock.set_config(config);
    }

    /// Forget what was measured about the host's clock and measure again.
    pub fn reset_clock(&mut self, now: u64) {
        self.clock.reset();
        self.next_ping = now;
    }

    /// A datagram from the host.
    pub fn datagram(&mut self, now: u64, bytes: &[u8]) {
        match ClockPacket::decode(bytes) {
            Ok(ClockPacket::Pong(pong)) => {
                // A rejected answer is counted by the estimator.
                let _ = self.clock.pong(&pong, now);
            }
            Ok(ClockPacket::Ping(_)) | Err(_) => self.unknown += 1,
        }
    }

    // -----------------------------------------------------------------------------------------
    // The link
    // -----------------------------------------------------------------------------------------

    /// A connection to the host is open. `proof` is what the transport made from the
    /// invitation. Without one the guest asks for the seat it had.
    pub fn connected(&mut self, now: u64, proof: Option<Proof>) -> Vec<GuestOutput> {
        if matches!(self.phase, Phase::Over(_)) {
            return Vec::new();
        }
        let admit = match proof {
            Some(proof) if self.seat.is_none() => Admit::Invitation { proof },
            _ => Admit::Seat,
        };
        self.returning = self.seat.is_some();
        self.resyncing = false;
        self.phase = Phase::Greeting { until: now.saturating_add(micros(HELLO_MS)) };
        vec![GuestOutput::Send(GuestMessage::Hello(Hello {
            minor: MINOR,
            app: self.app.clone(),
            profile: self.profile.clone(),
            admit,
        }))]
    }

    /// The connection dropped.
    pub fn link_lost(&mut self, now: u64) -> Vec<GuestOutput> {
        self.voices = orca_protocol::Voices::default();
        self.voice_enabled = false;
        self.utc = None;
        match self.phase {
            Phase::Over(_) | Phase::New | Phase::Away => Vec::new(),
            _ => match &self.seat {
                None => self.finish(Finish::HostLost),
                Some(seat) => {
                    let until = now.saturating_add(micros(seat.grace_ms));
                    self.away_until.get_or_insert(until);
                    self.phase = Phase::Away;
                    if let Some(replica) = &mut self.replica {
                        replica.me.presence = Presence::Reconnecting;
                    }
                    vec![GuestOutput::Redial]
                }
            },
        }
    }

    /// A message from the host, already decoded and validated.
    pub fn receive(&mut self, now: u64, message: HostMessage) -> Vec<GuestOutput> {
        match (self.phase, message) {
            (Phase::Over(_) | Phase::New | Phase::Away, _) => Vec::new(),
            (_, HostMessage::Unknown) => {
                self.unknown += 1;
                Vec::new()
            }
            (_, HostMessage::Ended(ended)) => self.finish(Finish::Ended(ended.reason)),
            // On the way to a new host, which did not know this seat yet: asked again.
            (Phase::Greeting { .. }, HostMessage::Refused(refused))
                if self.moving
                    && self.away_until.is_some()
                    && matches!(refused.reason, RefuseReason::Expired | RefuseReason::Busy) =>
            {
                self.phase = Phase::Away;
                vec![GuestOutput::Close(close::NORMAL), GuestOutput::Redial]
            }
            (Phase::Greeting { .. } | Phase::Waiting { .. }, HostMessage::Refused(refused)) => {
                self.finish(Finish::Refused(refused.reason))
            }
            (Phase::Joined, HostMessage::Takeover(takeover)) => {
                // Only the guest the Pod was offered to takes it.
                if self.offer == Some(self.you()) {
                    vec![GuestOutput::Takeover(takeover)]
                } else {
                    self.unknown += 1;
                    Vec::new()
                }
            }
            (Phase::Joined | Phase::Syncing { .. }, HostMessage::Moved(moved)) => {
                self.moved(now, &moved)
            }
            (Phase::Greeting { .. }, HostMessage::Pending(pending)) => {
                let wait = micros(pending.wait_ms.saturating_add(PENDING_SLACK_MS));
                self.phase = Phase::Waiting { until: now.saturating_add(wait) };
                Vec::new()
            }
            (Phase::Greeting { .. } | Phase::Waiting { .. }, HostMessage::Welcome(welcome)) => {
                if !welcome.you.is_guest() || welcome.minor > MINOR {
                    return self.violation();
                }
                // A host of an older minor version knows fewer seats (decisions 0013 and 0019).
                if welcome.minor < MIN_MINOR {
                    return self.finish(Finish::Refused(RefuseReason::Version));
                }
                let moved = self
                    .seat
                    .as_ref()
                    .is_some_and(|seat| seat.pod != welcome.pod || seat.you != welcome.you);
                if moved {
                    return self.violation();
                }
                self.seat = Some(Seat {
                    pod: welcome.pod,
                    minor: welcome.minor,
                    created_unix_ms: welcome.created_unix_ms,
                    grace_ms: welcome.grace_ms,
                    you: welcome.you,
                });
                self.phase = Phase::Syncing { until: now.saturating_add(micros(HELLO_MS)) };
                // The host says again whose player plays an advertisement.
                self.adverts.clear();
                Vec::new()
            }
            (Phase::Syncing { .. } | Phase::Joined, HostMessage::Snapshot(snapshot)) => {
                self.snapshot(now, &snapshot)
            }
            (Phase::Joined, HostMessage::Event(envelope)) => self.event(&envelope),
            (Phase::Joined, HostMessage::Ack(ack)) => {
                let Some(at) = self.pending.iter().position(|intent| intent.op == ack.op) else {
                    return Vec::new();
                };
                self.pending.remove(at);
                vec![GuestOutput::Answered { op: ack.op, outcome: ack.outcome, reason: ack.reason }]
            }
            (Phase::Joined, HostMessage::Voices(voices)) => {
                if voices.validate().is_err()
                    || self.seat().is_none_or(|s| s.minor < orca_protocol::MINOR_VOICE)
                {
                    return self.violation();
                }
                // Accept older hosts' turn lists without enabling paired singing.
                self.voices = voices;
                if self.voices.active == 2 {
                    self.voices.active = 0;
                }
                for seat in &mut self.voices.seats {
                    if seat.mode == orca_protocol::VoiceMode::Duet {
                        seat.mode = orca_protocol::VoiceMode::Listen;
                    }
                }
                Vec::new()
            }
            (Phase::Joined, HostMessage::Status(status)) => {
                self.host_status = Some(status);
                Vec::new()
            }
            // The host speaks for its own seat and passes on the other guest's picture, never
            // for this guest's own seat.
            (Phase::Joined, HostMessage::Picture(picture)) => {
                if picture.of == self.you() {
                    return self.violation();
                }
                if picture.of == ParticipantId::HOST {
                    self.host_picture = picture.image;
                } else if let Some(image) = picture.image {
                    self.others_pictures.insert(picture.of, image);
                } else {
                    self.others_pictures.remove(&picture.of);
                }
                Vec::new()
            }
            // Anything else is out of order: an answer to `hello` that was not asked for, or
            // Pod state ahead of `welcome`.
            _ => self.violation(),
        }
    }

    fn snapshot(&mut self, now: u64, snapshot: &Snapshot) -> Vec<GuestOutput> {
        let Some(queue) = Queue::from_snapshot(&snapshot.queue) else {
            return self.violation();
        };
        let you = self.you();
        let find = |id| snapshot.participants.iter().find(|participant| participant.id == id);
        let (Some(host), Some(me)) = (find(ParticipantId::HOST), find(you)) else {
            return self.violation();
        };
        let others = snapshot
            .participants
            .iter()
            .filter(|participant| participant.id.is_guest() && participant.id != you)
            .map(|participant| (participant.id, participant.clone()))
            .collect();
        self.replica = Some(Replica {
            seq: snapshot.seq,
            queue,
            timeline: snapshot.timeline,
            readiness: snapshot.readiness,
            host: host.clone(),
            me: me.clone(),
            others,
            permissions: snapshot.permissions,
            reordered: None,
        });
        self.resyncing = false;
        self.away_until = None;
        self.moving = false;
        let mut out = Vec::new();
        if self.phase != Phase::Joined {
            self.phase = Phase::Joined;
            self.next_ping = now;
            // In the Pod now, and again after every return: say what this side looks like.
            if self.picture.is_some() && self.speaks_pictures() {
                out.push(self.picture_message());
            }
        }
        if std::mem::take(&mut self.returning) {
            // An offer that stood when the link dropped ended with it.
            self.offer = None;
            // A disconnected singer gave up the turn. Never replay its choice on return.
            self.pending.retain(|intent| {
                if matches!(intent.action, Action::Voice { .. }) {
                    out.push(GuestOutput::Answered {
                        op: intent.op,
                        outcome: Outcome::Rejected,
                        reason: Some(RejectReason::Other),
                    });
                    false
                } else {
                    true
                }
            });
            // The host forgot nothing it answered, so an intent it already has changes nothing
            // the second time.
            out.extend(
                self.pending.iter().cloned().map(GuestMessage::Intent).map(GuestOutput::Send),
            );
            let generation = snapshot.timeline.generation;
            if let Some(ready) = self.last_ready.filter(|ready| ready.generation == generation) {
                out.push(GuestOutput::Send(GuestMessage::Ready(ready)));
            }
        }
        out
    }

    fn event(&mut self, envelope: &EventEnvelope) -> Vec<GuestOutput> {
        let Some(replica) = &mut self.replica else {
            return Vec::new();
        };
        if self.resyncing || envelope.seq <= replica.seq {
            return Vec::new();
        }
        let fits = envelope.seq == replica.seq + 1
            && replica.queue.apply(&envelope.ev).is_ok()
            && replica.queue.rev() == envelope.rev
            && replica.queue.check() == envelope.check;
        if !fits {
            return self.resync();
        }
        replica.seq = envelope.seq;
        let mut said = None;
        let mut out = Vec::new();
        match &envelope.ev {
            Event::Transition { timeline, .. } => {
                replica.timeline = *timeline;
                replica.readiness = PerPeer::both(Readiness::Waiting);
            }
            Event::Timeline { timeline, .. } => {
                let same = timeline.generation == replica.timeline.generation
                    && timeline.item == replica.timeline.item;
                if !same {
                    return self.resync();
                }
                replica.timeline = *timeline;
            }
            Event::Readiness { generation, who, state, .. } => {
                if *generation == replica.timeline.generation {
                    *replica.readiness.get_mut(*who) = *state;
                }
            }
            Event::Participant { participant, change } => {
                let you = self.seat.as_ref().map_or(ParticipantId::GUEST, |seat| seat.you);
                if participant.id == ParticipantId::HOST {
                    replica.host = participant.clone();
                } else if participant.id == you {
                    replica.me = participant.clone();
                } else if *change == ParticipantChange::Left {
                    // That guest's seat is free again.
                    replica.others.remove(&participant.id);
                    self.adverts.remove(&participant.id);
                    self.asks.left(participant.id);
                    self.others_pictures.remove(&participant.id);
                } else {
                    replica.others.insert(participant.id, participant.clone());
                }
            }
            Event::Permissions { permissions } => replica.permissions = *permissions,
            Event::Reordered { .. } => {
                replica.reordered = envelope.by.map(|who| (envelope.rev, who));
            }
            Event::Chat { who, text } => said = Some((*who, text.clone())),
            Event::Advert { who, on: true } => {
                self.adverts.insert(*who);
            }
            Event::Advert { who, on: false } => {
                self.adverts.remove(who);
            }
            Event::Asked { who, n, tracks } => self.asks.asked(*who, *n, tracks.clone()),
            Event::Answered { who, asker, n, found } => {
                self.asks.answered(*who, *asker, *n, found.clone());
            }
            Event::Offer { to, end } => {
                self.offer = *to;
                out.push(GuestOutput::Offer { to: *to, end: *end });
            }
            // The queue took these in `apply`, or this build does not know them.
            _ => {}
        }
        if let Some((who, text)) = said {
            self.chat.push(who, text, envelope.at);
        }
        out
    }

    /// Ask the host for the whole state again.
    pub fn resync(&mut self) -> Vec<GuestOutput> {
        if self.phase != Phase::Joined || self.resyncing {
            return Vec::new();
        }
        self.resyncing = true;
        self.resyncs += 1;
        vec![GuestOutput::Send(GuestMessage::Resync)]
    }

    /// The host sent something that breaks the protocol: a frame that does not read as a
    /// message, or a message out of place. The connection is closed and the Pod is over here.
    pub fn violation(&mut self) -> Vec<GuestOutput> {
        if matches!(self.phase, Phase::Over(_)) {
            return Vec::new();
        }
        let mut out = vec![GuestOutput::Close(close::VIOLATION)];
        out.extend(self.finish(Finish::Violation));
        out
    }

    fn finish(&mut self, finish: Finish) -> Vec<GuestOutput> {
        self.phase = Phase::Over(finish);
        self.away_until = None;
        let unanswered = self.pending.drain(..).map(|intent| GuestOutput::Answered {
            op: intent.op,
            outcome: Outcome::Rejected,
            reason: Some(RejectReason::Other),
        });
        let mut out: Vec<GuestOutput> = unanswered.collect();
        out.push(GuestOutput::Over(finish));
        out
    }

    // -----------------------------------------------------------------------------------------
    // What this side does
    // -----------------------------------------------------------------------------------------

    /// Ask the host for something. `op` is a new id the caller made. The answer comes back as
    /// [`GuestOutput::Answered`] with the same id.
    pub fn intend(&mut self, op: OpId, action: Action) -> Vec<GuestOutput> {
        let rejected = |reason| {
            vec![GuestOutput::Answered { op, outcome: Outcome::Rejected, reason: Some(reason) }]
        };
        let (Phase::Joined, Some(replica)) = (self.phase, &self.replica) else {
            return rejected(RejectReason::Other);
        };
        if action.validate().is_err() || matches!(action, Action::Unknown) {
            return rejected(RejectReason::Invalid);
        }
        if self.pending.len() >= MAX_PENDING {
            return rejected(RejectReason::TooFast);
        }
        if let Action::Voice { mode, .. } = &action {
            if self.seat().is_none_or(|s| s.minor < orca_protocol::MINOR_VOICE) {
                return rejected(RejectReason::Invalid);
            }
            if let Some(mode) = mode {
                self.voice_enabled = *mode != orca_protocol::VoiceMode::Off;
                if !self.voice_enabled {
                    self.utc = None;
                }
            }
        }
        let intent = Intent {
            op,
            base_rev: replica.queue.rev(),
            generation: replica.timeline.generation,
            action,
        };
        self.pending.push_back(intent.clone());
        vec![GuestOutput::Send(GuestMessage::Intent(intent))]
    }

    /// The guest's player holds the item of a generation, or could not load it.
    pub fn ready(&mut self, ready: Ready) -> Vec<GuestOutput> {
        self.last_ready = Some(ready);
        if self.phase == Phase::Joined {
            vec![GuestOutput::Send(GuestMessage::Ready(ready))]
        } else {
            Vec::new()
        }
    }

    /// The guest's report about its own side, for the host's inspector.
    pub fn report(&self, status: PeerStatus) -> Vec<GuestOutput> {
        if self.phase == Phase::Joined {
            vec![GuestOutput::Send(GuestMessage::Status(status))]
        } else {
            Vec::new()
        }
    }

    /// Leave the Pod.
    pub fn leave(&mut self) -> Vec<GuestOutput> {
        let mut out = Vec::new();
        match self.phase {
            Phase::Over(_) => return out,
            Phase::Joined | Phase::Syncing { .. } => {
                out.push(GuestOutput::Send(GuestMessage::Leave));
                out.push(GuestOutput::Close(close::NORMAL));
            }
            Phase::Greeting { .. } | Phase::Waiting { .. } => {
                out.push(GuestOutput::Close(close::NORMAL));
            }
            Phase::New | Phase::Away => {}
        }
        out.extend(self.finish(Finish::Left));
        out
    }

    // -----------------------------------------------------------------------------------------
    // Time
    // -----------------------------------------------------------------------------------------

    /// The next time on the guest's clock at which [`GuestSession::tick`] has something to do.
    pub fn deadline(&self) -> Option<u64> {
        let phase = match self.phase {
            Phase::Greeting { until } | Phase::Waiting { until } | Phase::Syncing { until } => {
                Some(until)
            }
            Phase::Joined => Some(self.next_ping),
            Phase::New | Phase::Away | Phase::Over(_) => None,
        };
        [phase, self.away_until].into_iter().flatten().min()
    }

    /// Time has passed.
    pub fn tick(&mut self, now: u64) -> Vec<GuestOutput> {
        if self.away_until.is_some_and(|until| now >= until) {
            let mut out = Vec::new();
            if !matches!(self.phase, Phase::Away) {
                out.push(GuestOutput::Close(close::NORMAL));
            }
            out.extend(self.finish(Finish::HostLost));
            return out;
        }
        match self.phase {
            Phase::Greeting { until } | Phase::Waiting { until } | Phase::Syncing { until }
                if now >= until =>
            {
                let mut out = vec![GuestOutput::Close(close::NORMAL)];
                if self.away_until.is_some() {
                    // A way back that got no answer. The seat is still kept: try again.
                    self.phase = Phase::Away;
                    out.push(GuestOutput::Redial);
                } else {
                    out.extend(self.finish(Finish::Unanswered));
                }
                out
            }
            Phase::Joined if now >= self.next_ping => {
                let ping = self.clock.ping(now);
                self.next_ping = now.saturating_add(micros(self.clock.pace_ms()));
                vec![GuestOutput::Datagram(ping.encode())]
            }
            _ => Vec::new(),
        }
    }
}

fn micros(ms: u32) -> u64 {
    u64::from(ms) * 1000
}

/// The largest offset a status report can carry: integers on the wire stay below 2^53.
const WIDEST_OFFSET_US: i128 = (1 << 53) - 1;

/// The host's wall clock minus the guest's, in microseconds. `offset_us` is host time minus
/// guest time, and the two zeros are what each wall clock read when its side's time was zero.
fn wall_offset(host_zero_unix_ms: u64, guest_zero_unix_ms: u64, offset_us: i64) -> i64 {
    let zeros_ms = i128::from(host_zero_unix_ms) - i128::from(guest_zero_unix_ms);
    let wall = (zeros_ms * 1000 + i128::from(offset_us)).clamp(-WIDEST_OFFSET_US, WIDEST_OFFSET_US);
    i64::try_from(wall).expect("clamped to 53 bits")
}

/// Whether `GuestSession::view` draws an intent into the queue before the host has answered.
const fn drawn(action: &Action) -> bool {
    matches!(
        action,
        Action::Add { .. }
            | Action::Move { .. }
            | Action::Remove { .. }
            | Action::Clear
            | Action::Repeat { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::wall_offset;

    #[test]
    fn two_sides_on_one_wall_clock_are_zero_apart() {
        // The guest started 3.5 s after the Pod was created, so host time leads guest time by
        // that much while the wall clocks agree.
        assert_eq!(wall_offset(1_700_000_000_000, 1_700_000_003_500, 3_500_000), 0);
        // The guest started first.
        assert_eq!(wall_offset(1_700_000_003_500, 1_700_000_000_000, -3_500_000), 0);
    }

    #[test]
    fn a_wall_clock_that_is_ahead_or_behind_shows() {
        // Same moments as above, but the host's wall clock is 12 ms ahead of the guest's.
        assert_eq!(wall_offset(1_700_000_000_012, 1_700_000_003_500, 3_500_000), 12_000);
        assert_eq!(wall_offset(1_700_000_000_000, 1_700_000_003_517, 3_500_250), -16_750);
    }

    #[test]
    fn a_wall_clock_that_was_never_set_stays_sendable() {
        let widest = (1_i64 << 53) - 1;
        assert_eq!(wall_offset(u64::MAX, 0, 0), widest);
        assert_eq!(wall_offset(0, u64::MAX, 0), -widest);
    }
}

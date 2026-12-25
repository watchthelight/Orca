// <wtl> project: orca | file: crates/session/src/host.rs | author: watchthelight </wtl>
//! The host's side of a Pod: the one copy of the session that counts.
//!
//! It does no input or output. The engine tells it what happened (somebody knocked, a message
//! arrived, the listener pressed something, time passed) together with the host time, and gets
//! back what to send and what to do. Who may join, what an intent does and when a track starts
//! are all decided here.

use std::collections::{BTreeMap, HashSet};

use orca_protocol::{
    Ack, Action, Admit, Check, EndReason, Ended, Event, EventEnvelope, GuestMessage, Hello, HostAt,
    HostMessage, HostMicros, Intent, ItemId, LoadFailure, MIN_MINOR, MINOR, MINOR_HANDOVER, Moved,
    OfferEnd, OpId, Outcome, Participant, ParticipantChange, ParticipantId, PeerKey, PeerStatus,
    PerPeer, Permissions, Picture, PictureBytes, Place, PlayState, PodId, Presence, Profile,
    Readiness, Ready, ReadyOutcome, RefuseReason, RejectReason, RepeatMode, SeatKey, Snapshot,
    Takeover, Timeline, TimelineCause, TransitionReason, Validate, Welcome, close,
};
use orca_queue::{Edit, Position, Queue};

use crate::handover::{Estate, OFFER_MS, Person, swap_queue, swap_seats};
use crate::ops::{Bucket, OpMemory, Rng};

/// The public key of a peer's endpoint, as the transport reports it.
pub type Key = [u8; 32];

/// How long the seat of a guest whose link dropped is kept, in milliseconds.
pub const GRACE_MS: u32 = 120_000;

/// How long the host has to answer a join that needs a yes, in milliseconds.
pub const ANSWER_MS: u32 = 60_000;

/// How long a side may take to report that it holds a new item, in milliseconds.
pub const PREPARE_MS: u32 = 15_000;
/// How much longer an item waits for a side whose player plays an advertisement in front of it
/// (YouTube Music without Premium). One of 190 seconds was seen on 2026-12-25, and an
/// advertisement that stands still must not hold the Pod for ever. The host can start without
/// that side before the time is up (`Action::Play`).
pub const ADVERT_MS: u32 = 300_000;

/// Going back within this much of an item's start returns to the item before it. Later than
/// that, the item starts again. In milliseconds.
pub const PREVIOUS_RESTART_MS: u32 = 3_000;

/// How long before its nominal end an item counts as over, in milliseconds. A follower pauses
/// its player 450 ms before the player's own end of the track, so that the player does not go
/// on to something of its own. The host moves on before that, or every track would end with
/// the players standing still.
pub const END_GUARD_MS: u32 = 600;

/// What a Pod is created with.
#[derive(Clone, Debug)]
pub struct HostConfig {
    /// The Pod's id.
    pub pod: PodId,
    /// The host's wall clock at host time zero, in milliseconds since 1970. For display only.
    pub created_unix_ms: u64,
    /// The host's own profile.
    pub profile: Profile,
    /// Where the shuffle starts drawing.
    pub seed: u64,
    /// How long a dropped guest's seat is kept, in milliseconds.
    pub grace_ms: u32,
    /// How long the host has to answer a join, in milliseconds.
    pub answer_ms: u32,
    /// How long a side may take to load a new item, in milliseconds.
    pub prepare_ms: u32,
    /// How far ahead a start is set once the sides are ready, in milliseconds.
    pub start_lead_ms: u32,
    /// How long before its nominal end an item counts as over, in milliseconds. A player that
    /// reaches the end by itself goes on to whatever it has next, and this is the room to get
    /// there first.
    pub end_guard_ms: u32,
    /// The limit between "go to the item before" and "start this one again", in milliseconds.
    pub previous_restart_ms: u32,
    /// Whether new guests need approval for both links and codes.
    pub confirm_everyone: bool,
    /// What the guest may do.
    pub permissions: Permissions,
    /// The host's profile picture, sent to a guest that speaks minor version 1 or later.
    pub picture: Option<PictureBytes>,
}

impl HostConfig {
    /// A configuration with the default times.
    pub fn new(pod: PodId, created_unix_ms: u64, profile: Profile, seed: u64) -> Self {
        Self {
            pod,
            created_unix_ms,
            profile,
            seed,
            grace_ms: GRACE_MS,
            answer_ms: ANSWER_MS,
            prepare_ms: PREPARE_MS,
            start_lead_ms: 600,
            end_guard_ms: END_GUARD_MS,
            previous_restart_ms: PREVIOUS_RESTART_MS,
            confirm_everyone: true,
            permissions: Permissions::default(),
            picture: None,
        }
    }
}

/// What the transport found when it checked the proof in a `hello`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proven {
    /// The secret of an invitation link.
    Link,
    /// A one-time pass that the doorbell gave out for the code.
    Code,
    /// Nothing that is open.
    Invalid,
}

/// The first answer to a connection that sent `hello`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Knock {
    /// Send `refused` with this reason and close.
    Refuse(RefuseReason),
    /// The guest is back at the seat kept for its key. Accept the connection, close an older
    /// one to the same key, and send these.
    Return(Vec<HostOutput>),
    /// Have the transport check the proof, then call [`HostSession::proof`].
    Proof,
}

/// The answer to a connection whose proof was checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Send `refused` with this reason and close.
    Refuse(RefuseReason),
    /// Accept the connection and send these.
    Admit(Vec<HostOutput>),
    /// Send `pending`, show the host the question, and call [`HostSession::answer`].
    Ask {
        /// How long the host has, in milliseconds.
        wait_ms: u32,
    },
}

/// Who a message is for. A message for every guest goes out once per guest who is here when it
/// is made, so that a guest who is being let in gets nothing ahead of `welcome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// One guest.
    One(ParticipantId),
}

/// Something the engine has to do for the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostOutput {
    /// Send this to one guest, or to every guest who is here.
    Send(To, HostMessage),
    /// Close a guest's connection with this code, after what was sent before it.
    Close(ParticipantId, u32),
    /// The seat of the guest with this key is free again: tell the transport, so that new
    /// invitations can be made.
    SeatFree(Key),
    /// Refuse the join that was waiting for the host's answer.
    Refuse(RefuseReason),
    /// The guest the Pod was offered to said yes and listens at `host` (minor 8). The engine
    /// gets this side ready to be a guest and calls `HostSide::hand_over`, or
    /// [`HostSession::offer_failed`] when it cannot.
    HandOver {
        /// The guest who takes the Pod.
        to: ParticipantId,
        /// Where that guest's side listens.
        host: HostAt,
    },
    /// The Pod is over. Nothing more will come.
    Over(EndReason),
}

/// A guest's seat, with what the host keeps about that guest alone.
#[derive(Clone, Debug)]
struct Seat {
    key: Key,
    profile: Profile,
    presence: Presence,
    minor: u16,
    /// When the grace period of a dropped guest ends.
    until: Option<HostMicros>,
    /// The intents of this guest already answered.
    ops: OpMemory,
    /// How fast this guest may send intents and ask for snapshots.
    bucket: Bucket,
    /// This guest's last report about its own side.
    status: Option<PeerStatus>,
    /// The picture this guest sent.
    picture: Option<PictureBytes>,
}

#[derive(Clone, Debug)]
struct Waiting {
    key: Key,
    hello: Hello,
    until: HostMicros,
}

/// The Pod is offered to a guest (minor 8).
#[derive(Clone, Debug)]
struct Offer {
    to: ParticipantId,
    /// When an offer without an answer ends.
    until: HostMicros,
    /// Where the guest listens, once it said yes.
    host: Option<HostAt>,
}

/// The host's session.
#[derive(Clone, Debug)]
pub struct HostSession {
    /// The Pod's chat (minor 4), in memory only.
    chat: crate::Chat,
    voices: orca_protocol::Voices,
    pod: PodId,
    created_unix_ms: u64,
    profile: Profile,
    permissions: Permissions,
    confirm_everyone: bool,
    grace_ms: u32,
    answer_ms: u32,
    prepare_ms: u32,
    start_lead_ms: u32,
    end_guard_ms: u32,
    previous_restart_ms: u32,

    queue: Queue,
    timeline: Timeline,
    readiness: PerPeer<Readiness>,
    failure: PerPeer<Option<LoadFailure>>,
    /// While an item is being prepared: when the host stops waiting for reports.
    prepare_until: Option<HostMicros>,
    /// The latest that wait can end when an advertisement makes it longer.
    advert_until: HostMicros,
    /// Whose player plays an advertisement now, as each side said.
    adverts: PerPeer<bool>,
    /// The questions about tracks that are not queued yet, and their answers (minor 7).
    asks: crate::Asks,
    /// The guest the Pod is offered to, if any (minor 8).
    offer: Option<Offer>,
    /// How many offers came to nothing, and why the last one did.
    offer_ends: u32,
    offer_end: Option<OfferEnd>,
    /// The item is held paused because no player could take it. A late report starts it.
    held: bool,
    /// Items found unplayable since something last played. Stops a repeating queue of such
    /// items from going round forever.
    unplayable: HashSet<ItemId>,
    seq: u64,
    /// The queue revision of the last `reordered` event and who caused it.
    reordered: Option<(u64, ParticipantId)>,

    /// The guests' seats, at most seven (docs/decisions/0019-eight-person-pods.md).
    guests: BTreeMap<ParticipantId, Seat>,
    waiting: Option<Waiting>,
    rng: Rng,
    /// The host's own picture.
    picture: Option<PictureBytes>,
    unknown: u64,
    over: Option<EndReason>,
}

impl HostSession {
    /// A new Pod with an empty queue and nobody in the guest's seat.
    pub fn new(config: HostConfig, now: HostMicros) -> Self {
        Self {
            pod: config.pod,
            created_unix_ms: config.created_unix_ms,
            profile: config.profile,
            permissions: config.permissions,
            confirm_everyone: config.confirm_everyone,
            chat: crate::Chat::default(),
            voices: orca_protocol::Voices::default(),
            grace_ms: config.grace_ms,
            answer_ms: config.answer_ms,
            prepare_ms: config.prepare_ms,
            start_lead_ms: config.start_lead_ms,
            end_guard_ms: config.end_guard_ms,
            previous_restart_ms: config.previous_restart_ms,
            queue: Queue::new(),
            timeline: Timeline::idle(0, now),
            readiness: PerPeer::both(Readiness::Waiting),
            failure: PerPeer::both(None),
            prepare_until: None,
            advert_until: 0,
            adverts: PerPeer::both(false),
            asks: crate::Asks::default(),
            offer: None,
            offer_ends: 0,
            offer_end: None,
            held: false,
            unplayable: HashSet::new(),
            seq: 0,
            reordered: None,
            guests: BTreeMap::new(),
            waiting: None,
            rng: Rng::new(config.seed),
            picture: config.picture,
            unknown: 0,
            over: None,
        }
    }

    /// The host's own picture.
    pub const fn picture(&self) -> Option<&PictureBytes> {
        self.picture.as_ref()
    }

    /// The picture a guest in a seat sent, when it sent one.
    pub fn picture_of(&self, who: ParticipantId) -> Option<&PictureBytes> {
        self.guests.get(&who).and_then(|seat| seat.picture.as_ref())
    }

    /// Change the host's own picture. Every guest who is here is told.
    pub fn set_picture(&mut self, picture: Option<PictureBytes>) -> Vec<HostOutput> {
        self.picture = picture;
        if self.over.is_none() && self.anyone_here() {
            self.to_everyone(&self.picture_message(ParticipantId::HOST))
        } else {
            Vec::new()
        }
    }

    /// The picture of one seat, as a message.
    fn picture_message(&self, of: ParticipantId) -> HostMessage {
        let image = if of == ParticipantId::HOST {
            self.picture.clone()
        } else {
            self.guests.get(&of).and_then(|seat| seat.picture.clone())
        };
        HostMessage::Picture(Picture { of, image })
    }

    // -----------------------------------------------------------------------------------------
    // What the interface and the engine read
    // -----------------------------------------------------------------------------------------

    /// The Pod's id.
    pub const fn pod(&self) -> PodId {
        self.pod
    }

    /// The queue.
    pub const fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The timeline.
    pub const fn timeline(&self) -> Timeline {
        self.timeline
    }

    /// Where the timeline is at `now`, in milliseconds into the current item.
    pub fn position(&self, now: HostMicros) -> u32 {
        self.duration().map_or(0, |duration| self.timeline.position_at(now, duration))
    }

    /// Who holds the current item, for the current generation.
    pub const fn readiness(&self) -> PerPeer<Readiness> {
        self.readiness
    }

    /// Why a side could not load the current item.
    pub const fn failure(&self, who: ParticipantId) -> Option<LoadFailure> {
        *self.failure.get(who)
    }

    /// The host's seat.
    pub fn host(&self) -> Participant {
        Participant {
            id: ParticipantId::HOST,
            profile: self.profile.clone(),
            presence: Presence::Here,
        }
    }

    /// The guests in their seats, in the order of the seats.
    pub fn guests(&self) -> Vec<Participant> {
        self.guests
            .iter()
            .map(|(id, seat)| Participant {
                id: *id,
                profile: seat.profile.clone(),
                presence: seat.presence,
            })
            .collect()
    }

    /// True while the guest in this seat is connected.
    pub fn here(&self, who: ParticipantId) -> bool {
        self.guests.get(&who).is_some_and(|seat| seat.presence == Presence::Here)
    }

    /// True while any guest is connected.
    pub fn anyone_here(&self) -> bool {
        self.guests.values().any(|seat| seat.presence == Presence::Here)
    }

    /// The guests who are connected.
    fn here_now(&self) -> Vec<ParticipantId> {
        self.guests
            .iter()
            .filter(|(_, seat)| seat.presence == Presence::Here)
            .map(|(id, _)| *id)
            .collect()
    }

    /// Whether every guest seat is taken.
    pub fn full(&self) -> bool {
        self.guests.len() >= ParticipantId::GUESTS.len()
    }

    /// The minor protocol version agreed with the guest in this seat.
    pub fn minor(&self, who: ParticipantId) -> Option<u16> {
        self.guests.get(&who).map(|seat| seat.minor)
    }

    /// The seat of the guest with this key.
    pub fn seat_of(&self, key: &Key) -> Option<ParticipantId> {
        self.guests.iter().find(|(_, seat)| seat.key == *key).map(|(id, _)| *id)
    }

    /// Who is asking to join and until when the host can answer.
    pub fn asking(&self) -> Option<(&Profile, HostMicros)> {
        self.waiting.as_ref().map(|waiting| (&waiting.hello.profile, waiting.until))
    }

    /// What the guest may do.
    pub const fn permissions(&self) -> Permissions {
        self.permissions
    }

    /// Whether new guests need approval for both links and codes.
    pub const fn confirm_everyone(&self) -> bool {
        self.confirm_everyone
    }

    /// The number of the last event.
    pub const fn seq(&self) -> u64 {
        self.seq
    }

    /// A guest's last report about its own side.
    pub fn status_of(&self, who: ParticipantId) -> Option<&PeerStatus> {
        self.guests.get(&who).and_then(|seat| seat.status.as_ref())
    }

    /// Messages of a kind this build does not know, counted for the inspector.
    pub const fn unknown_messages(&self) -> u64 {
        self.unknown
    }

    /// Why the Pod ended, once it has.
    pub const fn over(&self) -> Option<EndReason> {
        self.over
    }

    /// The whole state as the guest gets it.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            seq: self.seq,
            participants: std::iter::once(self.host()).chain(self.guests()).collect(),
            queue: self.queue.snapshot(),
            timeline: self.timeline,
            readiness: self.readiness,
            permissions: self.permissions,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Handing the Pod to a guest (minor 8)
    // -----------------------------------------------------------------------------------------

    /// The guest the Pod is offered to, if any.
    pub fn offer(&self) -> Option<ParticipantId> {
        self.offer.as_ref().map(|offer| offer.to)
    }

    /// How many offers of the Pod came to nothing so far.
    pub const fn offer_ends(&self) -> u32 {
        self.offer_ends
    }

    /// Why the last offer that came to nothing did.
    pub const fn offer_end(&self) -> Option<OfferEnd> {
        self.offer_end
    }

    /// Whether the Pod can be offered to a guest: somebody is here, and every seat speaks a
    /// version that follows a Pod to its new host.
    pub fn can_offer(&self) -> bool {
        self.over.is_none()
            && self.anyone_here()
            && self.guests.values().all(|seat| seat.minor >= MINOR_HANDOVER)
    }

    /// Whether some seat speaks a version that cannot follow a Pod to a new host.
    pub fn offer_needs_update(&self) -> bool {
        self.guests.values().any(|seat| seat.minor < MINOR_HANDOVER)
    }

    /// The guest said yes and this side could not get ready to hand over. The host stays.
    pub fn offer_failed(&mut self, now: HostMicros) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_none() && self.offer.take().is_some() {
            let event = Event::Offer { to: None, end: Some(OfferEnd::Failed) };
            self.emit(now, None, None, event, &mut out);
        }
        out
    }

    /// Hands the Pod to the guest who said yes. `former` is the key this side will connect
    /// with as a guest. Gives what to send, with the connections closed after it, the Pod as
    /// this side carries it into its seat as a guest, and that seat. After this the session is
    /// over without having ended: nothing more comes from it. `None`: there was nothing to
    /// hand over, and the offer is over.
    pub(crate) fn hand_over(
        &mut self,
        former: Key,
    ) -> Option<(Vec<HostOutput>, Estate, ParticipantId)> {
        if self.over.is_some() {
            return None;
        }
        let offer = self.offer.as_ref()?;
        let (to, host) = (offer.to, offer.host.clone()?);
        // Somebody with an older Orca may have joined since the offer was made, and would be
        // left behind. The offer stays for `offer_failed` to end, which the engine calls.
        if self.offer_needs_update() || !self.here(to) {
            return None;
        }
        let estate = self.estate_for(to)?;
        self.offer = None;
        let seats = self
            .guests
            .iter()
            .filter(|(id, _)| **id != to)
            .map(|(id, seat)| SeatKey { who: *id, key: PeerKey(seat.key), minor: seat.minor })
            .collect();
        let mut out = Vec::new();
        if self.waiting.take().is_some() {
            out.push(HostOutput::Refuse(RefuseReason::Closed));
        }
        let takeover = Takeover { seats, former: PeerKey(former) };
        out.push(HostOutput::Send(To::One(to), HostMessage::Takeover(Box::new(takeover))));
        out.push(HostOutput::Close(to, close::MOVED));
        for other in self.here_now().into_iter().filter(|other| *other != to) {
            let moved = Moved { host: host.clone(), was: to };
            out.push(HostOutput::Send(To::One(other), HostMessage::Moved(moved)));
            out.push(HostOutput::Close(other, close::MOVED));
        }
        self.over = Some(EndReason::Other);
        Some((out, estate, to))
    }

    /// The Pod as this side carries it into the seat of the guest `to`, who becomes the host.
    fn estate_for(&self, to: ParticipantId) -> Option<Estate> {
        let (a, b) = (ParticipantId::HOST, to);
        let mut people = BTreeMap::new();
        for (id, seat) in &self.guests {
            let person = Person {
                profile: seat.profile.clone(),
                picture: seat.picture.clone(),
                key: (*id != to).then_some(seat.key),
                minor: seat.minor,
            };
            people.insert(if *id == to { ParticipantId::HOST } else { *id }, person);
        }
        let mut chat = self.chat.clone();
        chat.swap_seats(a, b);
        Some(Estate {
            pod: self.pod,
            seq: self.seq,
            queue: swap_queue(&self.queue, a, b)?,
            timeline: self.timeline,
            readiness: swap_seats(&self.readiness, a, b),
            permissions: self.permissions,
            chat,
            grace_ms: self.grace_ms,
            people,
        })
    }

    /// A Pod taken over from its host: the session of the guest who said yes, as the host from
    /// now on. Every other seat is kept for the grace period, as after a drop, and its guest
    /// comes back to it with the key the host handed on.
    pub(crate) fn taking_over(config: HostConfig, estate: Estate, now: HostMicros) -> Self {
        let mut session = Self::new(config, now);
        let until = Some(now.saturating_add(micros(estate.grace_ms)));
        for (id, person) in estate.people {
            let Some(key) = person.key.filter(|_| id.is_guest()) else { continue };
            session.guests.insert(
                id,
                Seat {
                    key,
                    profile: person.profile,
                    presence: Presence::Reconnecting,
                    minor: person.minor,
                    until,
                    ops: OpMemory::default(),
                    bucket: Bucket::new(now),
                    status: None,
                    picture: person.picture,
                },
            );
        }
        session.pod = estate.pod;
        session.seq = estate.seq;
        session.queue = estate.queue;
        session.timeline = estate.timeline;
        session.readiness = estate.readiness;
        session.permissions = estate.permissions;
        session.chat = estate.chat;
        session.grace_ms = estate.grace_ms;
        if session.timeline.state == PlayState::Preparing {
            // The wait for the sides' reports starts over with the new host.
            session.wait_for_players(now);
        }
        session
    }

    // -----------------------------------------------------------------------------------------
    // Admission
    // -----------------------------------------------------------------------------------------

    /// A connection sent `hello`. Applies the rules that come before the proof.
    pub fn knock(&mut self, now: HostMicros, key: Key, hello: &Hello) -> Knock {
        if self.over.is_some() {
            return Knock::Refuse(RefuseReason::Closed);
        }
        // Every side has to know every seat a Pod holds (decisions 0013 and 0019).
        if hello.minor < MIN_MINOR {
            return Knock::Refuse(RefuseReason::Version);
        }
        if let Some(who) = self.seat_of(&key) {
            let change = ParticipantChange::Returned;
            return Knock::Return(self.seat_guest(now, who, key, hello, change));
        }
        if matches!(hello.admit, Admit::Seat) {
            return Knock::Refuse(RefuseReason::Expired);
        }
        if self.full() {
            return Knock::Refuse(RefuseReason::Full);
        }
        if self.waiting.is_some() {
            return Knock::Refuse(RefuseReason::Busy);
        }
        Knock::Proof
    }

    /// The transport checked the proof of a connection that [`HostSession::knock`] sent on.
    pub fn proof(&mut self, now: HostMicros, key: Key, hello: &Hello, proven: Proven) -> Verdict {
        if self.over.is_some() {
            return Verdict::Refuse(RefuseReason::Closed);
        }
        let Some(free) = self.free_seat_id() else {
            return Verdict::Refuse(RefuseReason::Full);
        };
        if self.waiting.is_some() {
            return Verdict::Refuse(RefuseReason::Busy);
        }
        match proven {
            Proven::Invalid => Verdict::Refuse(RefuseReason::Invitation),
            Proven::Link | Proven::Code if !self.confirm_everyone => {
                Verdict::Admit(self.seat_guest(now, free, key, hello, ParticipantChange::Joined))
            }
            Proven::Link | Proven::Code => {
                let until = now.saturating_add(micros(self.answer_ms));
                self.waiting = Some(Waiting { key, hello: hello.clone(), until });
                Verdict::Ask { wait_ms: self.answer_ms }
            }
        }
    }

    /// The host said yes or no to the join that is waiting. `None` when nobody is.
    pub fn answer(&mut self, now: HostMicros, admit: bool) -> Option<Verdict> {
        let waiting = self.waiting.take()?;
        if self.over.is_some() {
            return Some(Verdict::Refuse(RefuseReason::Closed));
        }
        Some(if admit {
            let Some(free) = self.free_seat_id() else {
                return Some(Verdict::Refuse(RefuseReason::Full));
            };
            let change = ParticipantChange::Joined;
            Verdict::Admit(self.seat_guest(now, free, waiting.key, &waiting.hello, change))
        } else {
            Verdict::Refuse(RefuseReason::Declined)
        })
    }

    /// The connection that was waiting for the host's answer went away.
    pub fn knock_gone(&mut self) {
        self.waiting = None;
    }

    /// The first guest seat nobody holds.
    fn free_seat_id(&self) -> Option<ParticipantId> {
        ParticipantId::GUESTS.into_iter().find(|seat| !self.guests.contains_key(seat))
    }

    fn seat_guest(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        key: Key,
        hello: &Hello,
        change: ParticipantChange,
    ) -> Vec<HostOutput> {
        // A returning guest keeps what the host knows about it; a new one starts afresh.
        let kept = self.guests.remove(&who).filter(|_| change == ParticipantChange::Returned);
        let (ops, bucket, status, picture) = match kept {
            Some(seat) => (seat.ops, seat.bucket, seat.status, seat.picture),
            None => (OpMemory::default(), Bucket::new(now), None, None),
        };
        // The seat counts as away while the event is made, so that the event does not reach this
        // guest ahead of `welcome`. The guest reads it out of the snapshot; the others get it.
        self.guests.insert(
            who,
            Seat {
                key,
                profile: hello.profile.clone(),
                presence: Presence::Reconnecting,
                minor: agreed_minor(hello.minor),
                until: None,
                ops,
                bucket,
                status,
                picture,
            },
        );
        *self.readiness.get_mut(who) = Readiness::Waiting;
        *self.failure.get_mut(who) = None;
        let mut out = Vec::new();
        // An advertisement that began or ended while a guest was away was not heard of here. The
        // guest says again how it is.
        if std::mem::take(self.adverts.get_mut(who)) {
            self.emit(now, Some(who), None, Event::Advert { who, on: false }, &mut out);
            self.usual_time_from_here(now, who);
        }
        let participant =
            Participant { id: who, profile: hello.profile.clone(), presence: Presence::Here };
        self.emit(now, None, None, Event::Participant { participant, change }, &mut out);
        if let Some(seat) = self.guests.get_mut(&who) {
            seat.presence = Presence::Here;
        }
        let to = To::One(who);
        out.push(HostOutput::Send(
            to,
            HostMessage::Welcome(Welcome {
                minor: agreed_minor(hello.minor),
                pod: self.pod,
                you: who,
                host: self.profile.clone(),
                created_unix_ms: self.created_unix_ms,
                grace_ms: self.grace_ms,
                permissions: self.permissions,
            }),
        ));
        out.push(HostOutput::Send(to, HostMessage::Snapshot(Box::new(self.snapshot()))));
        // The snapshot has no word for the advertisements that play now.
        for other in self.adverts() {
            self.emit(now, Some(other), None, Event::Advert { who: other, on: true }, &mut out);
        }
        if !self.voices.seats.is_empty() {
            self.send_voices(who, &mut out);
        }
        // The pictures follow the snapshot, so the guest is in the Pod when they arrive: the
        // host's, and the other guest's.
        if self.picture.is_some() {
            out.push(HostOutput::Send(to, self.picture_message(ParticipantId::HOST)));
        }
        let others: Vec<ParticipantId> = self
            .guests
            .iter()
            .filter(|(id, seat)| **id != who && seat.picture.is_some())
            .map(|(id, _)| *id)
            .collect();
        for other in others {
            out.push(HostOutput::Send(to, self.picture_message(other)));
        }
        out
    }

    // -----------------------------------------------------------------------------------------
    // The guest's link
    // -----------------------------------------------------------------------------------------

    /// A message from the guest in seat `who`, already decoded and validated.
    pub fn receive(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        message: GuestMessage,
    ) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() || !self.here(who) {
            return out;
        }
        match message {
            // A second `hello` on an admitted connection has no meaning.
            GuestMessage::Hello(_) => return self.violation(now, who),
            GuestMessage::Intent(intent) => self.intent(now, who, intent, &mut out),
            GuestMessage::Ready(ready) => self.note_ready(now, who, ready, &mut out),
            GuestMessage::Status(status) => {
                if let Some(seat) = self.guests.get_mut(&who) {
                    seat.status = Some(status);
                }
            }
            GuestMessage::Resync => {
                // A snapshot is the largest message there is, so asking for one costs a token.
                if self.guests.get_mut(&who).is_some_and(|seat| seat.bucket.take(now)) {
                    let snapshot = HostMessage::Snapshot(Box::new(self.snapshot()));
                    out.push(HostOutput::Send(To::One(who), snapshot));
                    self.send_voices(who, &mut out);
                }
            }
            GuestMessage::Leave => {
                out.push(HostOutput::Close(who, close::NORMAL));
                self.free_seat(now, who, &mut out);
            }
            // A guest may only speak for its own seat. The other guest is told.
            GuestMessage::Picture(picture) => {
                if picture.of != who {
                    return self.violation(now, who);
                }
                if let Some(seat) = self.guests.get_mut(&who) {
                    seat.picture = picture.image;
                }
                let message = self.picture_message(who);
                for other in self.here_now().into_iter().filter(|other| *other != who) {
                    out.push(HostOutput::Send(To::One(other), message.clone()));
                }
            }
            GuestMessage::Unknown => self.unknown += 1,
        }
        out
    }

    /// A guest's connection dropped without a `leave`. The seat is kept for the grace period.
    pub fn link_lost(&mut self, now: HostMicros, who: ParticipantId) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() {
            return out;
        }
        self.offer_gone(now, who, &mut out);
        let grace = micros(self.grace_ms);
        let Some(seat) = self.guests.get_mut(&who) else {
            return out;
        };
        if seat.presence != Presence::Here {
            return out;
        }
        seat.presence = Presence::Reconnecting;
        seat.until = Some(now.saturating_add(grace));
        let participant = Participant {
            id: who,
            profile: seat.profile.clone(),
            presence: Presence::Reconnecting,
        };
        self.forget_voice(who, &mut out);
        let change = ParticipantChange::Dropped;
        self.emit(now, None, None, Event::Participant { participant, change }, &mut out);
        // An item that was waiting for this guest's report waits no longer.
        self.settle(now, &mut out);
        out
    }

    /// A guest sent something that breaks the protocol. It loses its seat.
    pub fn violation(&mut self, now: HostMicros, who: ParticipantId) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if !self.guests.contains_key(&who) {
            return out;
        }
        if self.here(who) {
            out.push(HostOutput::Close(who, close::VIOLATION));
        }
        self.free_seat(now, who, &mut out);
        out
    }

    fn intent(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        intent: Intent,
        out: &mut Vec<HostOutput>,
    ) {
        let op = intent.op;
        let Some(seat) = self.guests.get_mut(&who) else { return };
        let answer = match seat.ops.get(op) {
            Some(answer) => answer,
            // Not remembered: the same intent may come again later and be taken then.
            None if !seat.bucket.take(now) => (Outcome::Rejected, Some(RejectReason::TooFast)),
            None => {
                let result = if self.allowed(&intent.action) {
                    self.apply(
                        now,
                        who,
                        Some(op),
                        intent.base_rev,
                        intent.generation,
                        intent.action,
                        out,
                    )
                } else {
                    Err(RejectReason::NotAllowed)
                };
                let answer = match result {
                    Ok(outcome) => (outcome, None),
                    Err(reason) => (Outcome::Rejected, Some(reason)),
                };
                if let Some(seat) = self.guests.get_mut(&who) {
                    seat.ops.put(op, answer);
                }
                answer
            }
        };
        let (outcome, reason) = answer;
        let ack = HostMessage::Ack(Ack { op, outcome, reason, seq: self.seq });
        out.push(HostOutput::Send(To::One(who), ack));
    }

    const fn allowed(&self, action: &Action) -> bool {
        match action {
            Action::Add { .. }
            | Action::Move { .. }
            | Action::Remove { .. }
            | Action::Clear
            | Action::Shuffle
            | Action::Balance
            | Action::Repeat { .. } => self.permissions.queue,
            Action::Play
            | Action::Pause
            | Action::Seek { .. }
            | Action::Skip { .. }
            | Action::Previous { .. }
            | Action::Jump { .. } => self.permissions.playback,
            // A reaction or a chat line changes nothing in the queue, so the host's locks leave
            // it alone.
            Action::Availability { .. }
            | Action::Profile { .. }
            | Action::React { .. }
            | Action::Voice { .. }
            | Action::Chat { .. }
            | Action::Advert { .. }
            | Action::Ask { .. }
            | Action::Answer { .. }
            // Who may offer and who may answer is decided where the offer is kept.
            | Action::Offer { .. }
            | Action::OfferAnswer { .. }
            | Action::Unknown => true,
        }
    }

    // -----------------------------------------------------------------------------------------
    // The host's own side
    // -----------------------------------------------------------------------------------------

    /// Something the host's listener did, in the interface or in the player.
    pub fn act(
        &mut self,
        now: HostMicros,
        action: Action,
    ) -> (Result<Outcome, RejectReason>, Vec<HostOutput>) {
        let mut out = Vec::new();
        if self.over.is_some() {
            return (Err(RejectReason::Other), out);
        }
        let (base_rev, generation) = (self.queue.rev(), self.timeline.generation);
        let who = ParticipantId::HOST;
        let result = self.apply(now, who, None, base_rev, generation, action, &mut out);
        (result, out)
    }

    /// The host's own player holds the item of a generation, or could not load it.
    pub fn ready(&mut self, now: HostMicros, ready: Ready) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_none() {
            self.note_ready(now, ParticipantId::HOST, ready, &mut out);
        }
        out
    }

    /// The host's report about its own side, for the guests' inspectors.
    pub fn report(&self, status: PeerStatus) -> Vec<HostOutput> {
        if self.over.is_none() && self.anyone_here() {
            self.here_now()
                .into_iter()
                .map(|who| {
                    let mut report = status;
                    if self.minor(who).is_none_or(|m| m < orca_protocol::MINOR_UTC)
                        || !self.voices.seats.iter().any(|s| s.who == who)
                        || !self.voices.seats.iter().any(|s| s.who == ParticipantId::HOST)
                    {
                        report.utc_anchor = None;
                    }
                    if self.minor(who).is_none_or(|m| m < orca_protocol::MINOR_VOICE_TIMING)
                        || !self.voices.seats.iter().any(|s| s.who == who)
                    {
                        report.voice_timing = None;
                    }
                    if self.minor(who).is_none_or(|m| m < orca_protocol::MINOR_VOICE_CHECK)
                        && let Some(t) = &mut report.voice_timing
                    {
                        t.check = None;
                    }
                    if self.minor(who).is_none_or(|m| m < orca_protocol::MINOR_VOICE_LEAD)
                        || !self
                            .voices
                            .seats
                            .iter()
                            .skip(usize::from(self.voices.active))
                            .any(|s| s.who == who)
                    {
                        report.singer_lead_ms = None;
                        if let Some(t) = &mut report.voice_timing {
                            t.output_ms = 0;
                        }
                    }
                    HostOutput::Send(To::One(who), HostMessage::Status(report))
                })
                .collect()
        } else {
            Vec::new()
        }
    }

    /// Change what the guest may do.
    /// The host says something in the Pod's chat.
    pub fn say(&mut self, now: HostMicros, text: String) -> Result<Vec<HostOutput>, RejectReason> {
        let mut out = Vec::new();
        if self.over.is_some() {
            return Err(RejectReason::Other);
        }
        let action = Action::Chat { text };
        action.validate().map_err(|_| RejectReason::Invalid)?;
        let Action::Chat { text } = action else { return Err(RejectReason::Invalid) };
        self.chat.push(ParticipantId::HOST, text.clone(), now);
        self.emit(
            now,
            Some(ParticipantId::HOST),
            None,
            Event::Chat { who: ParticipantId::HOST, text },
            &mut out,
        );
        Ok(out)
    }

    /// The Pod's chat, as said in this Pod.
    pub fn chat(&self) -> &[crate::ChatLine] {
        self.chat.lines()
    }

    pub fn voices(&self) -> &orca_protocol::Voices {
        &self.voices
    }

    fn send_voices(&self, who: ParticipantId, out: &mut Vec<HostOutput>) {
        if self.minor(who).is_some_and(|v| v >= orca_protocol::MINOR_VOICE) {
            out.push(HostOutput::Send(To::One(who), HostMessage::Voices(self.voices.clone())));
        }
    }

    fn broadcast_voices(&self, out: &mut Vec<HostOutput>) {
        for who in self.here_now() {
            self.send_voices(who, out);
        }
    }

    fn forget_voice(&mut self, who: ParticipantId, out: &mut Vec<HostOutput>) {
        if crate::voice::choose(&mut self.voices, who, Some(orca_protocol::VoiceMode::Off), None) {
            self.broadcast_voices(out);
        }
    }

    pub fn set_permissions(
        &mut self,
        now: HostMicros,
        permissions: Permissions,
    ) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_none() && self.permissions != permissions {
            self.permissions = permissions;
            self.emit(now, None, None, Event::Permissions { permissions }, &mut out);
        }
        out
    }

    /// Whether new guests need approval for both links and codes. Applies to the next join.
    pub const fn set_confirm_everyone(&mut self, on: bool) {
        self.confirm_everyone = on;
    }

    /// How far ahead a start is set. Applies to the next start.
    pub const fn set_start_lead(&mut self, ms: u32) {
        self.start_lead_ms = ms;
    }

    /// Take a guest out of the Pod. The Pod goes on.
    pub fn remove_guest(&mut self, now: HostMicros, who: ParticipantId) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() || !self.guests.contains_key(&who) {
            return out;
        }
        if self.here(who) {
            let reason = EndReason::Removed;
            out.push(HostOutput::Send(To::One(who), HostMessage::Ended(Ended { reason })));
            out.push(HostOutput::Close(who, close::ENDED));
        }
        self.free_seat(now, who, &mut out);
        out
    }

    /// End the Pod.
    pub fn end(&mut self, reason: EndReason) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() {
            return out;
        }
        if self.waiting.take().is_some() {
            out.push(HostOutput::Refuse(RefuseReason::Closed));
        }
        for who in self.here_now() {
            out.push(HostOutput::Send(To::One(who), HostMessage::Ended(Ended { reason })));
            out.push(HostOutput::Close(who, close::ENDED));
        }
        self.over = Some(reason);
        out.push(HostOutput::Over(reason));
        out
    }

    // -----------------------------------------------------------------------------------------
    // Time
    // -----------------------------------------------------------------------------------------

    /// The next host time at which [`HostSession::tick`] has something to do.
    pub fn deadline(&self) -> Option<HostMicros> {
        if self.over.is_some() {
            return None;
        }
        let preparing = (self.timeline.state == PlayState::Preparing)
            .then(|| self.prepare_deadline())
            .flatten();
        [
            self.waiting.as_ref().map(|waiting| waiting.until),
            self.guests.values().filter_map(|seat| seat.until).min(),
            self.offer.as_ref().filter(|offer| offer.host.is_none()).map(|offer| offer.until),
            preparing,
            self.end_at(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Time has passed.
    pub fn tick(&mut self, now: HostMicros) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() {
            return out;
        }
        if self.waiting.as_ref().is_some_and(|waiting| now >= waiting.until) {
            self.waiting = None;
            out.push(HostOutput::Refuse(RefuseReason::NoAnswer));
        }
        let grace_over: Vec<ParticipantId> = self
            .guests
            .iter()
            .filter(|(_, seat)| seat.until.is_some_and(|until| now >= until))
            .map(|(id, _)| *id)
            .collect();
        for who in grace_over {
            self.free_seat(now, who, &mut out);
        }
        if self.offer.as_ref().is_some_and(|offer| offer.host.is_none() && now >= offer.until) {
            self.offer = None;
            let event = Event::Offer { to: None, end: Some(OfferEnd::NoAnswer) };
            self.emit(now, None, None, event, &mut out);
        }
        if self.timeline.state == PlayState::Preparing
            && self.prepare_deadline().is_some_and(|until| now >= until)
        {
            self.settle(now, &mut out);
        }
        if self.end_at().is_some_and(|end| now >= end) {
            self.ended(now, &mut out);
        }
        out
    }

    // -----------------------------------------------------------------------------------------
    // Intents
    // -----------------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn apply(
        &mut self,
        now: HostMicros,
        by: ParticipantId,
        op: Option<OpId>,
        base_rev: u64,
        generation: u64,
        action: Action,
        out: &mut Vec<HostOutput>,
    ) -> Result<Outcome, RejectReason> {
        if action.validate().is_err() {
            return Err(RejectReason::Invalid);
        }
        // Play, pause and seek are about the item the sender saw. If another one is current by
        // now, they are about a track that is over.
        let stale = generation != self.timeline.generation;
        let cause = Some(by);
        match action {
            Action::Add { items, place } => {
                let at = self.created_unix_ms.saturating_add(now / 1000);
                let edit = self.queue.add(items, &place, by, at)?;
                let outcome = self.publish(now, by, op, edit, out);
                if self.timeline.state == PlayState::Idle
                    && let Some(first) = self.queue.next().map(|item| item.id)
                {
                    self.transition(now, Some(first), TransitionReason::Start, cause, op, out);
                }
                Ok(outcome)
            }
            Action::Move { item, place } => {
                let edit = self.queue.move_item(item, &place)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Remove { item } => {
                let edit = self.queue.remove(item)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Clear => {
                let edit = self.queue.clear(base_rev)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Shuffle => {
                let rng = &mut self.rng;
                let edit = self.queue.shuffle(&mut |n| rng.below(n))?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Balance => {
                // The order comes from the host's own queue, so every side ends the same.
                let edit = self.queue.balance()?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Repeat { mode } => {
                let edit = self.queue.set_repeat(mode)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Availability { item, availability } => {
                let edit = self.queue.set_availability(item, by, availability)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Profile { profile } => Ok(self.set_profile(now, by, op, profile, out)),
            Action::React { item, reaction, on } => {
                let edit = self.queue.set_reaction(item, by, reaction, on)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Voice { mode, ping_ms } => {
                if by.is_guest() && self.minor(by).is_none_or(|m| m < orca_protocol::MINOR_VOICE) {
                    return Err(RejectReason::Invalid);
                }
                if !crate::voice::choose(&mut self.voices, by, mode, ping_ms) {
                    return Ok(Outcome::Noop);
                }
                self.broadcast_voices(out);
                Ok(Outcome::Applied)
            }
            Action::Chat { text } => {
                self.chat.push(by, text.clone(), now);
                self.emit(now, Some(by), op, Event::Chat { who: by, text }, out);
                Ok(Outcome::Applied)
            }
            Action::Advert { on } => {
                if *self.adverts.get(by) == on {
                    return Ok(Outcome::Noop);
                }
                *self.adverts.get_mut(by) = on;
                self.emit(now, Some(by), op, Event::Advert { who: by, on }, out);
                if !on {
                    self.usual_time_from_here(now, by);
                }
                // The wait for the item may be longer, or over, now.
                if self.timeline.state == PlayState::Preparing {
                    self.settle(now, out);
                }
                Ok(Outcome::Applied)
            }
            Action::Ask { n, tracks } => {
                self.asks.asked(by, n, tracks.clone());
                self.emit(now, Some(by), op, Event::Asked { who: by, n, tracks }, out);
                Ok(Outcome::Applied)
            }
            Action::Answer { asker, n, found } => {
                // An answer to a question that is gone is not passed on.
                if !self.asks.answered(by, asker, n, found.clone()) {
                    return Ok(Outcome::Noop);
                }
                self.emit(now, Some(by), op, Event::Answered { who: by, asker, n, found }, out);
                Ok(Outcome::Applied)
            }
            Action::Offer { to } => {
                if by != ParticipantId::HOST {
                    return Err(RejectReason::NotAllowed);
                }
                // A guest who said yes is being handed the Pod: that is not taken back.
                if self.offer.as_ref().is_some_and(|offer| offer.host.is_some()) {
                    return Err(RejectReason::Other);
                }
                let Some(to) = to else {
                    if self.offer.take().is_none() {
                        return Ok(Outcome::Noop);
                    }
                    let event = Event::Offer { to: None, end: Some(OfferEnd::Withdrawn) };
                    self.emit(now, Some(by), op, event, out);
                    return Ok(Outcome::Applied);
                };
                if self.offer.as_ref().is_some_and(|offer| offer.to == to) {
                    return Ok(Outcome::Noop);
                }
                if !self.here(to) {
                    return Err(RejectReason::Gone);
                }
                // A side that does not know how a Pod moves would be left behind.
                if !self.can_offer() {
                    return Err(RejectReason::Invalid);
                }
                let end = self.offer.take().map(|_| OfferEnd::Withdrawn);
                let until = now.saturating_add(micros(OFFER_MS));
                self.offer = Some(Offer { to, until, host: None });
                self.emit(now, Some(by), op, Event::Offer { to: Some(to), end }, out);
                Ok(Outcome::Applied)
            }
            Action::OfferAnswer { accept, host } => {
                let open =
                    self.offer.as_ref().is_some_and(|offer| offer.to == by && offer.host.is_none());
                if !open {
                    return Err(RejectReason::Gone);
                }
                match (accept, host) {
                    (true, Some(host)) => {
                        if let Some(offer) = &mut self.offer {
                            offer.host = Some(host.clone());
                        }
                        out.push(HostOutput::HandOver { to: by, host });
                    }
                    (accept, _) => {
                        self.offer = None;
                        let end = if accept { OfferEnd::Failed } else { OfferEnd::Declined };
                        let event = Event::Offer { to: None, end: Some(end) };
                        self.emit(now, Some(by), op, event, out);
                    }
                }
                Ok(Outcome::Applied)
            }
            Action::Play => {
                if stale {
                    return Err(RejectReason::Stale);
                }
                match self.timeline.state {
                    PlayState::Idle => {
                        let Some(first) = self.queue.next().map(|item| item.id) else {
                            return Ok(Outcome::Noop);
                        };
                        let reason = TransitionReason::Start;
                        self.transition(now, Some(first), reason, cause, op, out);
                        Ok(Outcome::Applied)
                    }
                    PlayState::Paused => {
                        self.held = false;
                        let timeline =
                            Timeline { state: PlayState::Playing, at: now, ..self.timeline };
                        self.retime(now, timeline, TimelineCause::Play, cause, op, out);
                        Ok(Outcome::Applied)
                    }
                    // A prepared item starts by itself once the players hold it. Only behind
                    // an advertisement is starting without that side something to ask for.
                    PlayState::Preparing if self.may_start_without() => {
                        self.prepare_until = Some(now);
                        self.advert_until = now;
                        self.settle(now, out);
                        Ok(Outcome::Applied)
                    }
                    PlayState::Preparing | PlayState::Playing => Ok(Outcome::Noop),
                }
            }
            Action::Pause => {
                if stale {
                    return Err(RejectReason::Stale);
                }
                match self.timeline.state {
                    PlayState::Playing | PlayState::Preparing => {
                        self.prepare_until = None;
                        let position_ms = self.position(now);
                        let timeline = Timeline {
                            state: PlayState::Paused,
                            position_ms,
                            at: now,
                            ..self.timeline
                        };
                        self.retime(now, timeline, TimelineCause::Pause, cause, op, out);
                        Ok(Outcome::Applied)
                    }
                    PlayState::Paused | PlayState::Idle => Ok(Outcome::Noop),
                }
            }
            Action::Seek { position_ms } => {
                if stale {
                    return Err(RejectReason::Stale);
                }
                let Some(duration) = self.duration() else {
                    return Ok(Outcome::Noop);
                };
                let timeline =
                    Timeline { position_ms: position_ms.min(duration), at: now, ..self.timeline };
                self.retime(now, timeline, TimelineCause::Seek, cause, op, out);
                Ok(Outcome::Applied)
            }
            Action::Skip { item } => {
                if self.timeline.item != Some(item) {
                    return Ok(Outcome::Noop);
                }
                let next = self.queue.successor();
                self.transition(now, next, TransitionReason::Skip, cause, op, out);
                Ok(Outcome::Applied)
            }
            Action::Previous { item } => {
                let before = self.queue.previous().map(|earlier| earlier.id);
                if self.timeline.item == Some(item) {
                    match before {
                        Some(before) if self.position(now) <= self.previous_restart_ms => {
                            let reason = TransitionReason::Previous;
                            self.transition(now, Some(before), reason, cause, op, out);
                        }
                        _ => {
                            let timeline = Timeline { position_ms: 0, at: now, ..self.timeline };
                            self.retime(now, timeline, TimelineCause::Seek, cause, op, out);
                        }
                    }
                    return Ok(Outcome::Applied);
                }
                // After the last item nothing is current, and going back returns to it.
                if self.timeline.item.is_none() && before == Some(item) {
                    let reason = TransitionReason::Previous;
                    self.transition(now, Some(item), reason, cause, op, out);
                    return Ok(Outcome::Applied);
                }
                Ok(Outcome::Noop)
            }
            Action::Jump { item } => match self.queue.position(item) {
                Some(Position::Upcoming(_)) => {
                    let edit = self.queue.move_item(item, &Place::Next)?;
                    self.publish(now, by, op, edit, out);
                    self.transition(now, Some(item), TransitionReason::Jump, cause, op, out);
                    Ok(Outcome::Applied)
                }
                Some(Position::Current) => Ok(Outcome::Noop),
                Some(Position::History(_)) | None => Err(RejectReason::Gone),
            },
            Action::Unknown => Err(RejectReason::Invalid),
        }
    }

    fn set_profile(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        op: Option<OpId>,
        profile: Profile,
        out: &mut Vec<HostOutput>,
    ) -> Outcome {
        let presence = match who {
            ParticipantId::HOST => {
                if self.profile == profile {
                    return Outcome::Noop;
                }
                self.profile = profile.clone();
                Presence::Here
            }
            _ => {
                let Some(seat) = self.guests.get_mut(&who) else {
                    return Outcome::Noop;
                };
                if seat.profile == profile {
                    return Outcome::Noop;
                }
                seat.profile = profile.clone();
                seat.presence
            }
        };
        let participant = Participant { id: who, profile, presence };
        let change = ParticipantChange::Updated;
        self.emit(now, Some(who), op, Event::Participant { participant, change }, out);
        Outcome::Applied
    }

    // -----------------------------------------------------------------------------------------
    // Playback
    // -----------------------------------------------------------------------------------------

    fn duration(&self) -> Option<u32> {
        self.queue.current().map(|item| item.track.duration_ms)
    }

    /// When the current item is over, if it is playing.
    fn end_at(&self) -> Option<HostMicros> {
        if self.timeline.state != PlayState::Playing {
            return None;
        }
        let left_ms = self
            .duration()?
            .saturating_sub(self.timeline.position_ms)
            .saturating_sub(self.end_guard_ms);
        Some(self.timeline.at.saturating_add(micros(left_ms)))
    }

    /// The sides an item may have to wait for get the usual time from now.
    fn wait_for_players(&mut self, now: HostMicros) {
        let until = now.saturating_add(micros(self.prepare_ms));
        self.prepare_until = Some(until);
        self.advert_until = until.saturating_add(micros(ADVERT_MS));
    }

    /// The player of `who` loads the item only now that its advertisement is over, so it has
    /// the usual time from here.
    fn usual_time_from_here(&mut self, now: u64, who: ParticipantId) {
        if *self.readiness.get(who) == Readiness::Waiting
            && let Some(until) = self.prepare_until
        {
            let from_here = now.saturating_add(micros(self.prepare_ms));
            self.prepare_until = Some(until.max(from_here.min(self.advert_until)));
        }
    }

    /// Whether the item being prepared waits for a side whose player plays an advertisement.
    fn waits_for_advert(&self) -> bool {
        self.needed()
            .into_iter()
            .any(|who| *self.adverts.get(who) && *self.readiness.get(who) == Readiness::Waiting)
    }

    /// Whether the item could start now for the sides that hold it, without the one whose
    /// player plays an advertisement.
    pub fn may_start_without(&self) -> bool {
        self.timeline.state == PlayState::Preparing
            && self.waits_for_advert()
            && self.needed().into_iter().any(|who| *self.readiness.get(who) == Readiness::Ready)
    }

    /// When the host stops waiting for reports on the item being prepared: later, up to
    /// [`ADVERT_MS`], while a side it waits for plays an advertisement.
    fn prepare_deadline(&self) -> Option<HostMicros> {
        let until = self.prepare_until?;
        Some(if self.waits_for_advert() { self.advert_until.max(until) } else { until })
    }

    /// The open questions about tracks that are not queued yet, and their answers.
    #[must_use]
    pub fn asks(&self) -> &crate::Asks {
        &self.asks
    }

    /// Whose player plays an advertisement now.
    pub fn adverts(&self) -> Vec<ParticipantId> {
        self.needed().into_iter().filter(|who| *self.adverts.get(*who)).collect()
    }

    /// The sides whose reports an item waits for: the host, and every guest who is connected.
    fn needed(&self) -> Vec<ParticipantId> {
        std::iter::once(ParticipantId::HOST).chain(self.here_now()).collect()
    }

    fn note_ready(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        ready: Ready,
        out: &mut Vec<HostOutput>,
    ) {
        if ready.generation != self.timeline.generation || self.timeline.item.is_none() {
            return;
        }
        let (state, reason) = match ready.outcome {
            ReadyOutcome::Ready => (Readiness::Ready, None),
            ReadyOutcome::Failed => {
                (Readiness::Failed, Some(ready.reason.unwrap_or(LoadFailure::Other)))
            }
        };
        if *self.readiness.get(who) == state && *self.failure.get(who) == reason {
            return;
        }
        self.mark(now, who, state, reason, out);
        self.settle(now, out);
    }

    fn mark(
        &mut self,
        now: HostMicros,
        who: ParticipantId,
        state: Readiness,
        reason: Option<LoadFailure>,
        out: &mut Vec<HostOutput>,
    ) {
        *self.readiness.get_mut(who) = state;
        *self.failure.get_mut(who) = reason;
        let generation = self.timeline.generation;
        let event = Event::Readiness { generation, who, state, reason };
        self.emit(now, Some(who), None, event, out);
    }

    /// Decide what happens to an item that is being prepared, or that is held because no player
    /// could take it.
    fn settle(&mut self, now: HostMicros, out: &mut Vec<HostOutput>) {
        let needed = self.needed();
        let anyone_ready = |session: &Self| {
            needed.iter().any(|who| *session.readiness.get(*who) == Readiness::Ready)
        };
        match self.timeline.state {
            PlayState::Preparing => {}
            PlayState::Paused if self.held => {
                if anyone_ready(self) {
                    self.held = false;
                    self.start(now, out);
                }
                return;
            }
            PlayState::Idle | PlayState::Playing | PlayState::Paused => return,
        }
        let late = self.prepare_deadline().is_some_and(|until| now >= until);
        let waiting: Vec<ParticipantId> = needed
            .iter()
            .copied()
            .filter(|who| *self.readiness.get(*who) == Readiness::Waiting)
            .collect();
        if !waiting.is_empty() {
            if !late {
                return;
            }
            for who in waiting {
                self.mark(now, who, Readiness::Failed, Some(LoadFailure::Timeout), out);
            }
        }
        if anyone_ready(self) {
            self.start(now, out);
            return;
        }
        // Nobody holds the item. If that is the item's fault on every side, it is passed over.
        // If a player is closed or slow, passing over would only empty the queue, so the item
        // is held until a player takes it.
        let item_at_fault = needed.iter().all(|who| {
            matches!(self.failure.get(*who), Some(LoadFailure::Unavailable | LoadFailure::Mismatch))
        });
        if item_at_fault {
            self.unplayable.extend(self.timeline.item);
            let next = self.queue.successor().filter(|next| !self.unplayable.contains(next));
            self.transition(now, next, TransitionReason::Unplayable, None, None, out);
        } else {
            self.held = true;
            self.prepare_until = None;
            let timeline = Timeline { state: PlayState::Paused, at: now, ..self.timeline };
            self.retime(now, timeline, TimelineCause::Start, None, None, out);
        }
    }

    fn start(&mut self, now: HostMicros, out: &mut Vec<HostOutput>) {
        self.prepare_until = None;
        self.unplayable.clear();
        let at = now.saturating_add(micros(self.start_lead_ms));
        let timeline = Timeline { state: PlayState::Playing, at, ..self.timeline };
        self.retime(now, timeline, TimelineCause::Start, None, None, out);
    }

    /// The current item played to its end.
    fn ended(&mut self, now: HostMicros, out: &mut Vec<HostOutput>) {
        let Some(current) = self.timeline.item else {
            return;
        };
        if self.queue.repeat() == RepeatMode::Track {
            self.transition(now, Some(current), TransitionReason::Repeat, None, None, out);
        } else {
            let next = self.queue.successor();
            self.transition(now, next, TransitionReason::Ended, None, None, out);
        }
    }

    /// Move the mark and start a new generation.
    fn transition(
        &mut self,
        now: HostMicros,
        to: Option<ItemId>,
        reason: TransitionReason,
        by: Option<ParticipantId>,
        op: Option<OpId>,
        out: &mut Vec<HostOutput>,
    ) {
        let rotate = self.timeline.item.is_some() && reason != TransitionReason::Unplayable;
        let generation = self.timeline.generation + 1;
        // A development build says why the Pod changed track, where a test can read it.
        #[cfg(debug_assertions)]
        eprintln!(
            "orca: the Pod goes to generation {generation} because of {reason:?}; it was {:?} at {} ms",
            self.timeline.state, self.timeline.position_ms
        );
        let preparing = |item| Timeline {
            generation,
            item: Some(item),
            state: PlayState::Preparing,
            position_ms: 0,
            at: now,
        };
        let mut timeline = to.map_or(Timeline::idle(generation, now), preparing);
        let mut event = Event::Transition { timeline, reason };
        if self.queue.apply(&event).is_err() {
            // The item is not in the line. The queue names every item this is called with, so
            // this does not happen. If it ever does, playback stops and points at nothing.
            timeline = Timeline::idle(generation, now);
            event = Event::Transition { timeline, reason };
            let _ = self.queue.apply(&event);
        }
        self.timeline = timeline;
        self.readiness = PerPeer::both(Readiness::Waiting);
        self.failure = PerPeer::both(None);
        self.held = false;
        self.prepare_until = None;
        if timeline.item.is_some() {
            self.wait_for_players(now);
        }
        if reason != TransitionReason::Unplayable {
            self.unplayable.clear();
        }
        self.emit(now, by, op, event, out);
        // Guests must see the new track before an offset change. A seek
        // on the outgoing track would delay loading the new one.
        if rotate && crate::voice::advance(&mut self.voices) {
            self.broadcast_voices(out);
        }
    }

    /// Same item, new timeline.
    fn retime(
        &mut self,
        now: HostMicros,
        timeline: Timeline,
        cause: TimelineCause,
        by: Option<ParticipantId>,
        op: Option<OpId>,
        out: &mut Vec<HostOutput>,
    ) {
        self.timeline = timeline;
        self.emit(now, by, op, Event::Timeline { timeline, cause }, out);
    }

    // -----------------------------------------------------------------------------------------
    // Events
    // -----------------------------------------------------------------------------------------

    /// The guest the Pod is offered to left or dropped: the offer is over.
    fn offer_gone(&mut self, now: HostMicros, who: ParticipantId, out: &mut Vec<HostOutput>) {
        if self.offer.as_ref().is_some_and(|offer| offer.to == who) {
            self.offer = None;
            let event = Event::Offer { to: None, end: Some(OfferEnd::Left) };
            self.emit(now, None, None, event, out);
        }
    }

    fn free_seat(&mut self, now: HostMicros, who: ParticipantId, out: &mut Vec<HostOutput>) {
        self.offer_gone(now, who, out);
        let Some(seat) = self.guests.remove(&who) else {
            return;
        };
        *self.readiness.get_mut(who) = Readiness::Waiting;
        *self.failure.get_mut(who) = None;
        if std::mem::take(self.adverts.get_mut(who)) {
            self.emit(now, None, None, Event::Advert { who, on: false }, out);
        }
        self.forget_voice(who, out);
        self.asks.left(who);
        let participant = Participant { id: who, profile: seat.profile, presence: Presence::Gone };
        let change = ParticipantChange::Left;
        self.emit(now, None, None, Event::Participant { participant, change }, out);
        out.push(HostOutput::SeatFree(seat.key));
        self.settle(now, out);
    }

    /// Announce what a queue edit changed.
    fn publish(
        &mut self,
        now: HostMicros,
        by: ParticipantId,
        op: Option<OpId>,
        edit: Edit,
        out: &mut Vec<HostOutput>,
    ) -> Outcome {
        match edit {
            Edit::Noop => Outcome::Noop,
            Edit::Applied(changes) => {
                for change in changes {
                    self.number(now, Some(by), op, change.event, change.rev, change.check, out);
                }
                Outcome::Applied
            }
        }
    }

    /// Who caused the last `reordered` event, and the queue revision it made.
    pub const fn reordered(&self) -> Option<(u64, ParticipantId)> {
        self.reordered
    }

    /// Announce something that leaves the queue's order as it is.
    fn emit(
        &mut self,
        now: HostMicros,
        by: Option<ParticipantId>,
        op: Option<OpId>,
        ev: Event,
        out: &mut Vec<HostOutput>,
    ) {
        let (rev, check) = (self.queue.rev(), self.queue.check());
        self.number(now, by, op, ev, rev, check, out);
    }

    /// The message once for every guest who is here.
    fn to_everyone(&self, message: &HostMessage) -> Vec<HostOutput> {
        self.here_now()
            .into_iter()
            .map(|who| HostOutput::Send(To::One(who), message.clone()))
            .collect()
    }

    /// Give an event its number. It goes to every guest who is connected, and it counts either
    /// way, so that a guest who comes back can tell from the snapshot what it missed.
    #[allow(clippy::too_many_arguments)]
    fn number(
        &mut self,
        now: HostMicros,
        by: Option<ParticipantId>,
        op: Option<OpId>,
        ev: Event,
        rev: u64,
        check: Check,
        out: &mut Vec<HostOutput>,
    ) {
        self.seq += 1;
        if let (Event::Reordered { .. }, Some(who)) = (&ev, by) {
            self.reordered = Some((rev, who));
        }
        if let Event::Offer { end: Some(end), .. } = &ev {
            self.offer_ends += 1;
            self.offer_end = Some(*end);
        }
        if self.anyone_here() {
            let envelope = EventEnvelope { seq: self.seq, at: now, by, op, rev, check, ev };
            out.extend(self.to_everyone(&HostMessage::Event(Box::new(envelope))));
        }
    }
}

fn micros(ms: u32) -> u64 {
    u64::from(ms) * 1000
}

/// The minor version two builds speak with each other: the lower of the two.
fn agreed_minor(theirs: u16) -> u16 {
    theirs.min(MINOR)
}

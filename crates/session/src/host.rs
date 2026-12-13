// <wtl> project: orca | file: crates/session/src/host.rs | author: watchthelight </wtl>
//! The host's side of a Pod: the one copy of the session that counts.
//!
//! It does no input or output. The engine tells it what happened (somebody knocked, a message
//! arrived, the listener pressed something, time passed) together with the host time, and gets
//! back what to send and what to do. Who may join, what an intent does and when a track starts
//! are all decided here.

use std::collections::HashSet;

use orca_protocol::{
    Ack, Action, Admit, Check, EndReason, Ended, Event, EventEnvelope, GuestMessage, Hello,
    HostMessage, HostMicros, Intent, ItemId, LoadFailure, MINOR, OpId, Outcome, Participant,
    ParticipantChange, ParticipantId, PeerStatus, PerPeer, Permissions, Picture, PictureBytes,
    Place, PlayState, PodId, Presence, Profile, Readiness, Ready, ReadyOutcome, RefuseReason,
    RejectReason, RepeatMode, Snapshot, Timeline, TimelineCause, TransitionReason, Validate,
    Welcome, close,
};
use orca_queue::{Edit, Position, Queue};

use crate::ops::{Bucket, OpMemory, Rng};

/// The public key of a peer's endpoint, as the transport reports it.
pub type Key = [u8; 32];

/// How long the seat of a guest whose link dropped is kept, in milliseconds.
pub const GRACE_MS: u32 = 120_000;

/// How long the host has to answer a join that needs a yes, in milliseconds.
pub const ANSWER_MS: u32 = 60_000;

/// How long a side may take to report that it holds a new item, in milliseconds.
pub const PREPARE_MS: u32 = 15_000;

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
    /// Whether a join by link also needs the host's yes.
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
            confirm_everyone: false,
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

/// Something the engine has to do for the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostOutput {
    /// Send this to the guest.
    Send(HostMessage),
    /// Close the guest's connection with this code, after what was sent before it.
    Close(u32),
    /// The seat is free again: tell the transport, so that new invitations can be made.
    SeatFree,
    /// Refuse the join that was waiting for the host's answer.
    Refuse(RefuseReason),
    /// The Pod is over. Nothing more will come.
    Over(EndReason),
}

#[derive(Clone, Debug)]
struct Seat {
    key: Key,
    profile: Profile,
    presence: Presence,
    minor: u16,
    /// When the grace period of a dropped guest ends.
    until: Option<HostMicros>,
}

#[derive(Clone, Debug)]
struct Waiting {
    key: Key,
    hello: Hello,
    until: HostMicros,
}

/// The host's session.
#[derive(Clone, Debug)]
pub struct HostSession {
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
    /// The item is held paused because no player could take it. A late report starts it.
    held: bool,
    /// Items found unplayable since something last played. Stops a repeating queue of such
    /// items from going round forever.
    unplayable: HashSet<ItemId>,
    seq: u64,

    guest: Option<Seat>,
    waiting: Option<Waiting>,
    ops: OpMemory,
    bucket: Bucket,
    rng: Rng,
    guest_status: Option<PeerStatus>,
    /// The host's own picture.
    picture: Option<PictureBytes>,
    /// The picture the guest in the seat sent.
    guest_picture: Option<PictureBytes>,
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
            held: false,
            unplayable: HashSet::new(),
            seq: 0,
            guest: None,
            waiting: None,
            ops: OpMemory::default(),
            bucket: Bucket::new(now),
            rng: Rng::new(config.seed),
            guest_status: None,
            picture: config.picture,
            guest_picture: None,
            unknown: 0,
            over: None,
        }
    }

    /// The host's own picture.
    pub const fn picture(&self) -> Option<&PictureBytes> {
        self.picture.as_ref()
    }

    /// The picture of the guest in the seat, when it sent one.
    pub const fn guest_picture(&self) -> Option<&PictureBytes> {
        if self.guest.is_some() { self.guest_picture.as_ref() } else { None }
    }

    /// Change the host's own picture. A guest that is here and speaks minor version 1 is told.
    pub fn set_picture(&mut self, picture: Option<PictureBytes>) -> Vec<HostOutput> {
        self.picture = picture;
        if self.over.is_none() && self.guest_here() && self.guest_minor().is_some_and(|m| m >= 1) {
            vec![self.picture_message()]
        } else {
            Vec::new()
        }
    }

    fn picture_message(&self) -> HostOutput {
        HostOutput::Send(HostMessage::Picture(Picture {
            of: ParticipantId::Host,
            image: self.picture.clone(),
        }))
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
            id: ParticipantId::Host,
            profile: self.profile.clone(),
            presence: Presence::Here,
        }
    }

    /// The guest's seat, when somebody has it.
    pub fn guest(&self) -> Option<Participant> {
        self.guest.as_ref().map(|seat| Participant {
            id: ParticipantId::Guest,
            profile: seat.profile.clone(),
            presence: seat.presence,
        })
    }

    /// True while the guest is connected.
    pub fn guest_here(&self) -> bool {
        self.guest.as_ref().is_some_and(|seat| seat.presence == Presence::Here)
    }

    /// The minor protocol version agreed with the guest.
    pub fn guest_minor(&self) -> Option<u16> {
        self.guest.as_ref().map(|seat| seat.minor)
    }

    /// Who is asking to join and until when the host can answer.
    pub fn asking(&self) -> Option<(&Profile, HostMicros)> {
        self.waiting.as_ref().map(|waiting| (&waiting.hello.profile, waiting.until))
    }

    /// What the guest may do.
    pub const fn permissions(&self) -> Permissions {
        self.permissions
    }

    /// Whether a join by link also needs the host's yes.
    pub const fn confirm_everyone(&self) -> bool {
        self.confirm_everyone
    }

    /// The number of the last event.
    pub const fn seq(&self) -> u64 {
        self.seq
    }

    /// The guest's last report about its own side.
    pub const fn guest_status(&self) -> Option<&PeerStatus> {
        self.guest_status.as_ref()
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
            participants: std::iter::once(self.host()).chain(self.guest()).collect(),
            queue: self.queue.snapshot(),
            timeline: self.timeline,
            readiness: self.readiness,
            permissions: self.permissions,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Admission
    // -----------------------------------------------------------------------------------------

    /// A connection sent `hello`. Applies the rules that come before the proof.
    pub fn knock(&mut self, now: HostMicros, key: Key, hello: &Hello) -> Knock {
        if self.over.is_some() {
            return Knock::Refuse(RefuseReason::Closed);
        }
        if self.guest.as_ref().is_some_and(|seat| seat.key == key) {
            return Knock::Return(self.seat_guest(now, key, hello, ParticipantChange::Returned));
        }
        if matches!(hello.admit, Admit::Seat) {
            return Knock::Refuse(RefuseReason::Expired);
        }
        if self.guest.is_some() {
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
        if self.guest.is_some() {
            return Verdict::Refuse(RefuseReason::Full);
        }
        if self.waiting.is_some() {
            return Verdict::Refuse(RefuseReason::Busy);
        }
        match proven {
            Proven::Invalid => Verdict::Refuse(RefuseReason::Invitation),
            Proven::Link if !self.confirm_everyone => {
                Verdict::Admit(self.seat_guest(now, key, hello, ParticipantChange::Joined))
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
            let change = ParticipantChange::Joined;
            Verdict::Admit(self.seat_guest(now, waiting.key, &waiting.hello, change))
        } else {
            Verdict::Refuse(RefuseReason::Declined)
        })
    }

    /// The connection that was waiting for the host's answer went away.
    pub fn knock_gone(&mut self) {
        self.waiting = None;
    }

    fn seat_guest(
        &mut self,
        now: HostMicros,
        key: Key,
        hello: &Hello,
        change: ParticipantChange,
    ) -> Vec<HostOutput> {
        if change == ParticipantChange::Joined {
            self.ops = OpMemory::default();
            self.bucket = Bucket::new(now);
            self.guest_status = None;
            self.guest_picture = None;
        }
        // The seat counts as away while the event is made, so that the event is not sent ahead
        // of `welcome`. The guest reads it out of the snapshot.
        self.guest = Some(Seat {
            key,
            profile: hello.profile.clone(),
            presence: Presence::Reconnecting,
            minor: agreed_minor(hello.minor),
            until: None,
        });
        *self.readiness.get_mut(ParticipantId::Guest) = Readiness::Waiting;
        *self.failure.get_mut(ParticipantId::Guest) = None;
        let mut out = Vec::new();
        let participant = Participant {
            id: ParticipantId::Guest,
            profile: hello.profile.clone(),
            presence: Presence::Here,
        };
        self.emit(now, None, None, Event::Participant { participant, change }, &mut out);
        if let Some(seat) = &mut self.guest {
            seat.presence = Presence::Here;
        }
        out.push(HostOutput::Send(HostMessage::Welcome(Welcome {
            minor: agreed_minor(hello.minor),
            pod: self.pod,
            you: ParticipantId::Guest,
            host: self.profile.clone(),
            created_unix_ms: self.created_unix_ms,
            grace_ms: self.grace_ms,
            permissions: self.permissions,
        })));
        out.push(HostOutput::Send(HostMessage::Snapshot(Box::new(self.snapshot()))));
        // The picture follows the snapshot, so the guest is in the Pod when it arrives. A guest
        // of minor version 0 does not know the message, and one with no picture needs none.
        if self.picture.is_some() && agreed_minor(hello.minor) >= 1 {
            out.push(self.picture_message());
        }
        out
    }

    // -----------------------------------------------------------------------------------------
    // The guest's link
    // -----------------------------------------------------------------------------------------

    /// A message from the guest, already decoded and validated.
    pub fn receive(&mut self, now: HostMicros, message: GuestMessage) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() || !self.guest_here() {
            return out;
        }
        match message {
            // A second `hello` on an admitted connection has no meaning.
            GuestMessage::Hello(_) => return self.violation(now),
            GuestMessage::Intent(intent) => self.intent(now, intent, &mut out),
            GuestMessage::Ready(ready) => {
                self.note_ready(now, ParticipantId::Guest, ready, &mut out);
            }
            GuestMessage::Status(status) => self.guest_status = Some(status),
            GuestMessage::Resync => {
                // A snapshot is the largest message there is, so asking for one costs a token.
                if self.bucket.take(now) {
                    out.push(HostOutput::Send(HostMessage::Snapshot(Box::new(self.snapshot()))));
                }
            }
            GuestMessage::Leave => {
                out.push(HostOutput::Close(close::NORMAL));
                self.free_seat(now, &mut out);
            }
            // A guest may only speak for its own seat.
            GuestMessage::Picture(picture) => {
                if picture.of != ParticipantId::Guest {
                    return self.violation(now);
                }
                self.guest_picture = picture.image;
            }
            GuestMessage::Unknown => self.unknown += 1,
        }
        out
    }

    /// The guest's connection dropped without a `leave`. The seat is kept for the grace period.
    pub fn link_lost(&mut self, now: HostMicros) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() {
            return out;
        }
        let Some(seat) = &mut self.guest else {
            return out;
        };
        if seat.presence != Presence::Here {
            return out;
        }
        seat.presence = Presence::Reconnecting;
        seat.until = Some(now.saturating_add(micros(self.grace_ms)));
        let participant = Participant {
            id: ParticipantId::Guest,
            profile: seat.profile.clone(),
            presence: Presence::Reconnecting,
        };
        let change = ParticipantChange::Dropped;
        self.emit(now, None, None, Event::Participant { participant, change }, &mut out);
        // An item that was waiting for the guest's report waits no longer.
        self.settle(now, &mut out);
        out
    }

    /// The guest sent something that breaks the protocol. It loses its seat.
    pub fn violation(&mut self, now: HostMicros) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.guest.is_none() {
            return out;
        }
        if self.guest_here() {
            out.push(HostOutput::Close(close::VIOLATION));
        }
        self.free_seat(now, &mut out);
        out
    }

    fn intent(&mut self, now: HostMicros, intent: Intent, out: &mut Vec<HostOutput>) {
        let op = intent.op;
        let answer = match self.ops.get(op) {
            Some(answer) => answer,
            // Not remembered: the same intent may come again later and be taken then.
            None if !self.bucket.take(now) => (Outcome::Rejected, Some(RejectReason::TooFast)),
            None => {
                let result = if self.allowed(&intent.action) {
                    self.apply(
                        now,
                        ParticipantId::Guest,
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
                self.ops.put(op, answer);
                answer
            }
        };
        let (outcome, reason) = answer;
        out.push(HostOutput::Send(HostMessage::Ack(Ack { op, outcome, reason, seq: self.seq })));
    }

    const fn allowed(&self, action: &Action) -> bool {
        match action {
            Action::Add { .. }
            | Action::Move { .. }
            | Action::Remove { .. }
            | Action::Clear
            | Action::Shuffle
            | Action::Repeat { .. } => self.permissions.queue,
            Action::Play
            | Action::Pause
            | Action::Seek { .. }
            | Action::Skip { .. }
            | Action::Previous { .. }
            | Action::Jump { .. } => self.permissions.playback,
            Action::Availability { .. } | Action::Profile { .. } | Action::Unknown => true,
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
        let who = ParticipantId::Host;
        let result = self.apply(now, who, None, base_rev, generation, action, &mut out);
        (result, out)
    }

    /// The host's own player holds the item of a generation, or could not load it.
    pub fn ready(&mut self, now: HostMicros, ready: Ready) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_none() {
            self.note_ready(now, ParticipantId::Host, ready, &mut out);
        }
        out
    }

    /// The host's report about its own side, for the guest's inspector.
    pub fn report(&self, status: PeerStatus) -> Vec<HostOutput> {
        if self.over.is_none() && self.guest_here() {
            vec![HostOutput::Send(HostMessage::Status(status))]
        } else {
            Vec::new()
        }
    }

    /// Change what the guest may do.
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

    /// Whether a join by link also needs the host's yes. Applies to the next join.
    pub const fn set_confirm_everyone(&mut self, on: bool) {
        self.confirm_everyone = on;
    }

    /// How far ahead a start is set. Applies to the next start.
    pub const fn set_start_lead(&mut self, ms: u32) {
        self.start_lead_ms = ms;
    }

    /// Take the guest out of the Pod. The Pod goes on.
    pub fn remove_guest(&mut self, now: HostMicros) -> Vec<HostOutput> {
        let mut out = Vec::new();
        if self.over.is_some() || self.guest.is_none() {
            return out;
        }
        if self.guest_here() {
            let reason = EndReason::Removed;
            out.push(HostOutput::Send(HostMessage::Ended(Ended { reason })));
            out.push(HostOutput::Close(close::ENDED));
        }
        self.free_seat(now, &mut out);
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
        if self.guest_here() {
            out.push(HostOutput::Send(HostMessage::Ended(Ended { reason })));
            out.push(HostOutput::Close(close::ENDED));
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
        let preparing =
            (self.timeline.state == PlayState::Preparing).then_some(self.prepare_until).flatten();
        [
            self.waiting.as_ref().map(|waiting| waiting.until),
            self.guest.as_ref().and_then(|seat| seat.until),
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
        let grace_over =
            self.guest.as_ref().and_then(|seat| seat.until).is_some_and(|until| now >= until);
        if grace_over {
            self.free_seat(now, &mut out);
        }
        if self.timeline.state == PlayState::Preparing
            && self.prepare_until.is_some_and(|until| now >= until)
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
            Action::Repeat { mode } => {
                let edit = self.queue.set_repeat(mode)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Availability { item, availability } => {
                let edit = self.queue.set_availability(item, by, availability)?;
                Ok(self.publish(now, by, op, edit, out))
            }
            Action::Profile { profile } => Ok(self.set_profile(now, by, op, profile, out)),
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
                    // A prepared item starts by itself once the players hold it.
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
            ParticipantId::Host => {
                if self.profile == profile {
                    return Outcome::Noop;
                }
                self.profile = profile.clone();
                Presence::Here
            }
            ParticipantId::Guest => {
                let Some(seat) = &mut self.guest else {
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

    /// The sides whose reports an item waits for: the host, and the guest while it is connected.
    fn needed(&self) -> Vec<ParticipantId> {
        let mut needed = vec![ParticipantId::Host];
        if self.guest_here() {
            needed.push(ParticipantId::Guest);
        }
        needed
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
        let late = self.prepare_until.is_some_and(|until| now >= until);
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
        self.prepare_until = timeline.item.map(|_| now.saturating_add(micros(self.prepare_ms)));
        if reason != TransitionReason::Unplayable {
            self.unplayable.clear();
        }
        self.emit(now, by, op, event, out);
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

    fn free_seat(&mut self, now: HostMicros, out: &mut Vec<HostOutput>) {
        let Some(seat) = self.guest.take() else {
            return;
        };
        self.guest_status = None;
        *self.readiness.get_mut(ParticipantId::Guest) = Readiness::Waiting;
        *self.failure.get_mut(ParticipantId::Guest) = None;
        let participant = Participant {
            id: ParticipantId::Guest,
            profile: seat.profile,
            presence: Presence::Gone,
        };
        let change = ParticipantChange::Left;
        self.emit(now, None, None, Event::Participant { participant, change }, out);
        out.push(HostOutput::SeatFree);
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

    /// Give an event its number. It goes to the guest if one is connected, and it counts
    /// either way, so that a guest who comes back can tell from the snapshot what it missed.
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
        if self.guest_here() {
            let envelope = EventEnvelope { seq: self.seq, at: now, by, op, rev, check, ev };
            out.push(HostOutput::Send(HostMessage::Event(Box::new(envelope))));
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

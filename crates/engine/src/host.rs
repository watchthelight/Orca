// <wtl> project: orca | file: crates/engine/src/host.rs | author: watchthelight </wtl>
//! The host's side of a Pod as a running task.
//!
//! One loop owns the host's session. Everything that happens reaches it as an event: a request
//! from the interface, a publication of the player, a message from the guest, somebody at the
//! door, time passing. It tells the session, carries out what the session answers, and
//! publishes the Pod for the interface. It decides nothing about the Pod itself.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::Duration,
};

use orca_protocol::{
    Action, EndReason, GuestMessage, HostAt, HostMessage, ItemId, NewItem, ParticipantId, Pending,
    PlayState, RefuseReason, Refused, Validate, close,
    frame::{self, MAX_FRAME_HOST},
    invite::Code,
};
use orca_session::{
    Door, GuestConfig, GuestSide, HostEffect, HostOutput, HostSide, Key, Proven, To,
};
use orca_sync::ClockConfig;
use orca_transport::{Admission, Closed, Notice, TransportError};
use tokio::{
    sync::mpsc,
    task::JoinHandle,
    time::{MissedTickBehavior, interval, timeout},
};

use crate::{
    command::{Command, Refusal},
    core::{Core, Facts, Inbox, Numbers, current, picture, pictures},
    event::{Local, Reply, Request},
    guest::Start,
    library::Step,
    net::{Caller, Dialer, Entrance},
    pod::{Next, Roles, address_of},
    view::{
        AskingView, CanOffer, Happening, InvitationView, InviteNotice, OfferOutcome, Over, Role,
        SeatStatus, Stage,
    },
    wire::{Line, Wire},
};

/// Messages from the guest that may wait for the loop. Behind them the link's own flow control
/// slows the guest down.
const WIRE_QUEUE: usize = 64;
/// Callers and notices that may wait for the loop.
const DOOR_QUEUE: usize = 8;
/// How often the catalog's findings are handed to the session in one go.
const SETTLE_ROUNDS: usize = 3;
/// How long closing the endpoint may take when the Pod ends.
const ENTRANCE_CLOSE: Duration = Duration::from_secs(3);

/// What arrives at the door.
enum DoorEvent {
    /// A connection that sent `hello`.
    Knock(Box<dyn Caller>),
    /// The connection that waits for the host's answer went away.
    AskerGone { line: u64 },
    /// Something happened to the invitations by itself.
    Notice(Notice),
    /// A code was drawn, or could not be.
    Code { result: Result<Code, TransportError>, reply: Option<Reply> },
    /// The endpoint this side dials with as a guest is there, or could not be made: the guest
    /// the Pod was offered to said yes (minor 8).
    Dialer { result: Result<Arc<dyn Dialer>, TransportError>, to: HostAt },
}

/// A Pod handed to a guest: what this side goes on with.
struct Handed {
    side: GuestSide,
    dialer: Arc<dyn Dialer>,
    host: HostAt,
}

/// The connection that waits for the host's yes or no.
struct Asking {
    line: Line,
    key: Key,
    match_number: u16,
    watcher: JoinHandle<()>,
}

struct Host {
    utc: crate::utc::Reference,
    core: Core,
    side: HostSide,
    entrance: Arc<dyn Entrance>,
    wire_tx: mpsc::Sender<Wire<GuestMessage>>,
    door_tx: mpsc::Sender<DoorEvent>,
    /// The guests' connections, by seat.
    lines: BTreeMap<ParticipantId, Line>,
    asking: Option<Asking>,
    invitation: InvitationView,
    code_lifetime: Duration,
    /// A code is being drawn.
    drawing: bool,
    /// The invitations were cancelled while a code was being drawn.
    discard_code: bool,
    roles: Roles,
    /// The guest the Pod is offered to, with the name it had then (minor 8).
    offered: Option<(ParticipantId, String)>,
    /// The offers this side saw end.
    offer_ends: u32,
    /// The Pod was handed to a guest: the loop ends and this side goes on as a guest.
    handed: Option<Handed>,
}

/// Runs the host's side until the Pod is over, or until it is handed to a guest. `taken`: the
/// Pod was taken over from its host a moment ago, and the guests are on their way here.
pub(crate) async fn run(
    core: Core,
    side: HostSide,
    entrance: Arc<dyn Entrance>,
    roles: Roles,
    mut inbox: Inbox,
    taken: bool,
) -> Next {
    let code_lifetime = roles.code_lifetime;
    let (wire_tx, mut wire) = mpsc::channel(WIRE_QUEUE);
    let (door_tx, mut door) = mpsc::channel(DOOR_QUEUE);
    let accepting = tokio::spawn(accept(Arc::clone(&entrance), door_tx.clone()));
    let noticing = tokio::spawn(notices(entrance.notices(), door_tx.clone()));
    let mut host = Host {
        utc: Default::default(),
        core,
        side,
        entrance,
        wire_tx,
        door_tx,
        lines: BTreeMap::new(),
        asking: None,
        invitation: InvitationView::default(),
        code_lifetime,
        drawing: false,
        discard_code: false,
        roles,
        offered: None,
        offer_ends: 0,
        handed: None,
    };
    host.offer_ends = host.side.session().offer_ends();
    if taken {
        // The follower hears that this side's clock is the Pod's clock from here on.
        let now = host.core.now();
        let effects = host.side.begin(now);
        host.carry(now, effects);
    }
    host.invite();
    let mut second = interval(Duration::from_secs(1));
    second.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let now = host.core.now();
        if host.handed.is_some() {
            break;
        }
        host.settle(now);
        if host.side.session().over().is_some() {
            break;
        }
        let wake = [host.side.deadline(), host.core.library.wake(now)]
            .into_iter()
            .flatten()
            .min()
            .map(|at| host.core.clock.instant(at));
        tokio::select! {
            request = inbox.requests.recv() => match request {
                Some(request) => host.request(request),
                // Every handle is gone: nobody can end the Pod any more, so it ends here.
                None => host.end(EndReason::HostQuit),
            },
            Some(event) = inbox.local.recv() => host.local(event),
            Some(event) = wire.recv() => host.wire(event),
            Some(event) = door.recv() => host.door(event),
            () = crate::core::until(wake) => host.tick(),
            _ = second.tick() => host.second(),
        }
    }
    accepting.abort();
    noticing.abort();
    if host.handed.is_some() {
        return host.go_on_as_guest(inbox).await;
    }
    host.close().await;
    Next::Over
}

async fn accept(entrance: Arc<dyn Entrance>, door: mpsc::Sender<DoorEvent>) {
    while let Some(caller) = entrance.accept().await {
        if door.send(DoorEvent::Knock(caller)).await.is_err() {
            return;
        }
    }
}

async fn notices(mut notices: mpsc::UnboundedReceiver<Notice>, door: mpsc::Sender<DoorEvent>) {
    while let Some(notice) = notices.recv().await {
        if door.send(DoorEvent::Notice(notice)).await.is_err() {
            return;
        }
    }
}

/// Queues a message on a line. `false` when the line takes no more.
fn say(line: &Line, message: &HostMessage) -> Option<bool> {
    let bytes = frame::encode(message, MAX_FRAME_HOST).ok()?;
    Some(line.send(bytes))
}

impl Host {
    // -----------------------------------------------------------------------------------------
    // What the session answers
    // -----------------------------------------------------------------------------------------

    fn carry(&mut self, now: u64, effects: Vec<HostEffect>) {
        let mut todo: VecDeque<HostEffect> = effects.into();
        while let Some(effect) = todo.pop_front() {
            match effect {
                HostEffect::Session(HostOutput::Send(to, message)) => {
                    let To::One(who) = to;
                    {
                        let Some(line) = self.lines.get(&who) else { continue };
                        match say(line, &message) {
                            Some(true) => {}
                            Some(false) => {
                                // This guest has stopped reading, or the link is over.
                                if let Some(line) = self.lines.remove(&who) {
                                    self.core.farewell(line.close(close::NORMAL));
                                }
                                self.core.note(Happening::Clogged);
                                todo.extend(self.side.link_lost(now, who));
                            }
                            None => self.core.note(Happening::Unsendable),
                        }
                    }
                }
                HostEffect::Session(HostOutput::Close(who, code)) => {
                    if let Some(line) = self.lines.remove(&who) {
                        self.core.farewell(line.close(code));
                    }
                }
                HostEffect::Session(HostOutput::SeatFree(key)) => {
                    self.entrance.release_seat(key);
                    // A seat is free: an invitation is open for it, unless one already is.
                    if self.invitation.link.is_none() && self.invitation.code.is_none() {
                        self.invite();
                    }
                }
                HostEffect::Session(HostOutput::Refuse(reason)) => self.turn_away(reason),
                HostEffect::Session(HostOutput::HandOver { host, .. }) => {
                    // An endpoint to dial with comes first: its key is what the new host
                    // knows this side by.
                    let Some(maker) = self.roles.dialer.clone() else {
                        todo.extend(self.side.offer_failed(now));
                        continue;
                    };
                    let door = self.door_tx.clone();
                    tokio::spawn(async move {
                        let result = maker.make().await;
                        let _ = door.send(DoorEvent::Dialer { result, to: host }).await;
                    });
                }
                // The loop reads it from the session.
                HostEffect::Session(HostOutput::Over(_)) => {}
                HostEffect::Player(order) => self.core.order(order),
            }
        }
    }

    /// Hands the catalog's findings to the session and publishes the Pod.
    fn settle(&mut self, now: u64) {
        if let Some(profile) = self.core.untold_caps() {
            // The Pod is told what the player can do now. Nobody waits for the answer.
            let _ = self.act(now, Action::Profile { profile });
        }
        let advert = self.core.advert;
        if self.core.told_advert != Some(advert) {
            self.core.told_advert = Some(advert);
            self.side.set_advert(now, advert);
            let _ = self.act(now, Action::Advert { on: advert });
        }
        self.core.library.asked.follow(self.side.session().asks());
        self.offers();
        for _ in 0..SETTLE_ROUNDS {
            let queue = self.side.session().queue();
            let steps = self.core.library.steps(now, queue, ParticipantId::HOST, true);
            if steps.is_empty() {
                break;
            }
            for step in steps {
                match step {
                    Step::Playable { item, playable } => {
                        let effects = self.side.set_playable(now, item, playable);
                        self.carry(now, effects);
                    }
                    Step::Report { item, availability } => {
                        let action = Action::Availability { item, availability };
                        let (_, effects) = self.side.act(now, action);
                        self.core.library.reported(item);
                        self.carry(now, effects);
                    }
                }
            }
        }
        self.publish(now, false);
    }

    fn publish(&mut self, now: u64, again: bool) {
        let session = self.side.session();
        let over = session.over();
        let asking = match (session.asking(), &self.asking) {
            (Some((profile, until)), Some(asking)) => Some(AskingView {
                name: profile.name.clone(),
                avatar: profile.avatar,
                provider: profile.provider,
                match_number: asking.match_number,
                until_ms: until / 1000,
            }),
            _ => None,
        };
        let facts = Facts {
            stage: if over.is_some() { Stage::Over } else { Stage::Open },
            over: over.map(|reason| Over::Ended { reason }),
            pod: Some(session.pod()),
            host: Some(session.host()),
            guests: session.guests(),
            you: ParticipantId::HOST,
            invitation: over.is_none().then(|| self.invitation.clone()),
            asking,
            match_number: None,
            away_until_ms: None,
            permissions: session.permissions(),
            confirm_everyone: session.confirm_everyone(),
            reactions: true,
            chat_on: true,
            chat: session.chat().to_vec(),
            adverts: session.adverts(),
            can_start_without: over.is_none() && session.may_start_without(),
            can_ask: true,
            can_balance: true,
            voices: Some(session.voices().clone()),
            voice_delay_ms: self.side.follower().voice_delay_ms(),
            voice_synced: self.side.voice_synced(now),
            voice_complete: self.side.voice_complete(now),
            who_has: crate::asked::WhoHas::of(session.asks(), ParticipantId::HOST),
            can_offer: if over.is_some() || !session.anyone_here() {
                CanOffer::No
            } else if self.roles.dialer.is_none() {
                CanOffer::Unsupported
            } else if session.offer_needs_update() {
                CanOffer::NeedsUpdate
            } else {
                CanOffer::Yes
            },
            can_host: false,
            offer: session.offer(),
            pictures: pictures(
                session.picture(),
                ParticipantId::GUESTS.map(|who| (who, session.picture_of(who))),
            ),
            queue: Some(session.queue()),
            // The host's queue is the Pod's queue: nothing waits for an answer.
            unanswered: 0,
            reordered: session.reordered(),
            timeline: session.timeline(),
            position_ms: session.position(now),
            readiness: session.readiness(),
            failure: session.failure(ParticipantId::HOST),
            status: self.side.status(now),
        };
        self.core.publish(facts, again);
    }

    // -----------------------------------------------------------------------------------------
    // Events
    // -----------------------------------------------------------------------------------------

    fn local(&mut self, event: Local) {
        let now = self.core.now();
        match event {
            Local::Saw { observation, seen, advert } => {
                self.core.saw(observation);
                self.core.advert = advert;
                self.side.set_advert(now, advert);
                let effects = self.side.saw(now, seen);
                self.carry(now, effects);
            }
            Local::Done { id, answer } => {
                let effects = self.side.done(now, id, answer);
                self.carry(now, effects);
            }
            Local::Resolved { item, stamp, report } => {
                self.core.library.resolved(now, item, stamp, report);
            }
            Local::Attached { item, stamp, link, looked } => {
                self.core.library.attached(item, stamp, link, looked);
            }
            Local::Looked { asker, n, found } => {
                if self.core.library.asked.still(asker, n) {
                    let _ = self.act(now, Action::Answer { asker, n, found });
                }
            }
            Local::Volume(volume) => self.core.heard(volume),
            Local::Muted(muted) => self.core.heard_muted(muted),
        }
    }

    /// The seat whose current connection this line is.
    fn whose(&self, line: u64) -> Option<ParticipantId> {
        self.lines.iter().find(|(_, held)| held.id() == line).map(|(who, _)| *who)
    }

    fn wire(&mut self, event: Wire<GuestMessage>) {
        let now = self.core.now();
        let line = match &event {
            Wire::Message { line, .. } | Wire::Garbage { line } | Wire::Closed { line, .. } => {
                *line
            }
            _ => return,
        };
        // From a link that was replaced since. Datagrams never come this way: the host's link
        // answers the guests' pings itself.
        let Some(who) = self.whose(line) else { return };
        match event {
            Wire::Message { message, .. } => {
                let effects = self.side.receive(now, who, message);
                self.carry(now, effects);
            }
            Wire::Garbage { .. } => {
                self.core.note(Happening::Violation);
                let effects = self.side.violation(now, who);
                self.carry(now, effects);
            }
            Wire::Closed { how, .. } => {
                self.lines.remove(&who);
                self.core.note(match how {
                    Closed::Lost => Happening::LinkDown,
                    Closed::Peer(_) | Closed::Local(_) => Happening::LinkClosed,
                });
                let effects = self.side.link_lost(now, who);
                self.carry(now, effects);
            }
            _ => {}
        }
    }

    fn door(&mut self, event: DoorEvent) {
        let now = self.core.now();
        match event {
            DoorEvent::Knock(caller) => self.knock(now, caller),
            DoorEvent::AskerGone { line } => {
                if self.asking.as_ref().is_some_and(|asking| asking.line.id() == line) {
                    self.asking = None;
                    self.side.knock_gone();
                }
            }
            DoorEvent::Notice(notice) => self.notice(notice),
            DoorEvent::Dialer { result, to } => self.hand_over(now, result, to),
            DoorEvent::Code { result, reply } => {
                let answer = self.drawn(now, result);
                if let Some(reply) = reply {
                    let _ = reply.send(answer);
                }
            }
        }
    }

    fn tick(&mut self) {
        let now = self.core.now();
        let effects = self.side.tick(now);
        self.carry(now, effects);
    }

    /// Once a second: the inspector's numbers, and the position while the Pod plays.
    fn second(&mut self) {
        let now = self.core.now();
        let session = self.side.session();
        let participants = &session.voices().seats;
        let enabled = self.core.profile.provider != orca_protocol::ProviderKind::Simulated
            && participants.iter().any(|s| s.who == ParticipantId::HOST)
            && participants.iter().any(|s| {
                s.who.is_guest()
                    && session.minor(s.who).is_some_and(|m| m >= orca_protocol::MINOR_UTC)
            });
        let anchor = self.utc.update(self.core.clock, enabled);
        self.side.set_utc(anchor);
        let session = self.side.session();
        // The inspector shows the first guest who is connected.
        let shown = self.lines.keys().next().copied();
        let numbers = Numbers {
            expected_ms: session.position(now),
            protocol_minor: shown.and_then(|who| session.minor(who)),
            path: shown.and_then(|who| self.lines.get(&who)).map(|line| line.link().path().into()),
            clock: None,
            utc_checked: anchor.is_some(),
            pings: None,
            status: self.side.status(now),
            theirs: shown.and_then(|who| session.status_of(who)).copied(),
            others: self
                .lines
                .keys()
                .filter_map(|who| {
                    session.status_of(*who).map(|status| SeatStatus { who: *who, status: *status })
                })
                .collect(),
            unknown_messages: session.unknown_messages(),
            refetches: 0,
            relay_ignored: false,
        };
        let playing = session.timeline().state == PlayState::Playing;
        self.core.measure(numbers);
        if playing {
            self.publish(now, true);
        }
    }

    fn end(&mut self, reason: EndReason) {
        let now = self.core.now();
        let effects = self.side.end(now, reason);
        self.carry(now, effects);
    }

    // -----------------------------------------------------------------------------------------
    // Handing the Pod to a guest (minor 8)
    // -----------------------------------------------------------------------------------------

    /// Keeps up with the offer: who it is to, and how the last one came out.
    fn offers(&mut self) {
        let session = self.side.session();
        let (ends, end) = (session.offer_ends(), session.offer_end());
        if ends != self.offer_ends {
            self.offer_ends = ends;
            if let (Some((_, name)), Some(end)) = (self.offered.take(), end) {
                self.core.offer_ended(name, false, OfferOutcome::from(end));
            }
        }
        let to = self.side.session().offer();
        if to != self.offered.as_ref().map(|(who, _)| *who) {
            let guests = self.side.session().guests();
            self.offered = to.map(|who| {
                let name = guests.iter().find(|guest| guest.id == who);
                (who, name.map_or_else(String::new, |guest| guest.profile.name.clone()))
            });
        }
    }

    /// The guest said yes and the endpoint this side dials with is there, or is not. With it
    /// the Pod is handed over: the guests are told, their connections close after that, and
    /// the loop ends.
    fn hand_over(&mut self, now: u64, result: Result<Arc<dyn Dialer>, TransportError>, to: HostAt) {
        let dialer = match result {
            Ok(dialer) => dialer,
            // No endpoint to dial with: the host stays the host, and everybody is told.
            Err(_) => {
                let effects = self.side.offer_failed(now);
                self.carry(now, effects);
                return;
            }
        };
        let config = GuestConfig {
            app: self.roles.app.clone(),
            profile: self.core.profile.clone(),
            clock: ClockConfig::default(),
            started_unix_ms: self.core.clock.started_unix_ms(),
            picture: self.side.session().picture().cloned(),
        };
        let name = self.offered.as_ref().map_or_else(String::new, |(_, name)| name.clone());
        match self.side.hand_over(now, dialer.key(), config, self.core.tuning) {
            Some((effects, side)) => {
                self.carry(now, effects);
                self.core.note(Happening::Moved);
                self.core.offer_ended(name, false, OfferOutcome::Moved);
                self.handed = Some(Handed { side, dialer, host: to });
            }
            None => {
                tokio::spawn(async move { dialer.close().await });
                let effects = self.side.offer_failed(now);
                self.carry(now, effects);
            }
        }
    }

    /// The Pod is another side's now. What was said to the guests goes out, the door closes,
    /// and this side goes on in the same Pod as a guest, with the same player.
    async fn go_on_as_guest(mut self, inbox: Inbox) -> Next {
        let Some(Handed { side, dialer, host }) = self.handed.take() else {
            return Next::Over;
        };
        if let Some(asking) = self.asking.take() {
            asking.watcher.abort();
            self.core.farewell(asking.line.close(close::REFUSED));
        }
        for (_, line) in std::mem::take(&mut self.lines) {
            self.core.farewell(line.close(close::MOVED));
        }
        // Where the Pod went has to be out before the endpoint goes.
        self.core.farewells().await;
        let entrance = Arc::clone(&self.entrance);
        tokio::spawn(async move {
            let _ = timeout(ENTRANCE_CLOSE, entrance.close()).await;
        });
        let mut core = self.core;
        core.become_role(Role::Guest);
        Next::Guest {
            core: Box::new(core),
            side: Box::new(side),
            dialer,
            start: Start::Seat(address_of(&host)),
            inbox,
        }
    }

    async fn close(mut self) {
        if let Some(asking) = self.asking.take() {
            asking.watcher.abort();
            self.core.farewell(asking.line.close(close::REFUSED));
        }
        for (_, line) in std::mem::take(&mut self.lines) {
            self.core.farewell(line.close(close::ENDED));
        }
        // The last `ended` or `refused` has to be out before the endpoint goes.
        self.core.farewells().await;
        let _ = timeout(ENTRANCE_CLOSE, self.entrance.close()).await;
        self.core.shutdown().await;
    }

    // -----------------------------------------------------------------------------------------
    // The door
    // -----------------------------------------------------------------------------------------

    fn knock(&mut self, now: u64, mut caller: Box<dyn Caller>) {
        let key = caller.remote_key();
        let hello = caller.hello().clone();
        let (mut door, mut effects) = self.side.knock(now, key, &hello);
        if matches!(door, Door::Proof) {
            let proven = match caller.check_admission() {
                Admission::Link => Proven::Link,
                Admission::Code => Proven::Code,
                Admission::Invalid => Proven::Invalid,
            };
            (door, effects) = self.side.proof(now, key, &hello, proven);
        }
        match door {
            Door::Open => {
                self.entrance.admitted(key);
                let id = self.core.line_id();
                self.seat(key, Line::open(id, caller.accept()));
            }
            Door::Ask { wait_ms } => {
                let match_number = caller.match_number();
                let id = self.core.line_id();
                let link = caller.accept();
                let line = Line::open(id, link.clone());
                let _ = say(&line, &HostMessage::Pending(Pending { wait_ms }));
                let door_tx = self.door_tx.clone();
                let watcher = tokio::spawn(async move {
                    let _ = link.closed().await;
                    let _ = door_tx.send(DoorEvent::AskerGone { line: id }).await;
                });
                self.asking = Some(Asking { line, key, match_number, watcher });
            }
            Door::Refuse(reason) => self.refuse(caller, reason),
            // The proof was looked at once. A second question about it has no answer.
            Door::Proof => self.refuse(caller, RefuseReason::Other),
        }
        self.carry(now, effects);
    }

    fn refuse(&mut self, caller: Box<dyn Caller>, reason: RefuseReason) {
        self.core.note(Happening::Refused);
        tokio::spawn(caller.refuse(reason));
    }

    /// The connection is the guest's with this key from now on.
    fn seat(&mut self, key: Key, mut line: Line) {
        let Some(who) = self.side.session().seat_of(&key) else {
            // The session gave the key no seat: nothing to talk to.
            self.core.farewell(line.close(close::REFUSED));
            return;
        };
        if let Some(stale) = self.lines.remove(&who) {
            // The guest came back before the host noticed that the old connection was gone.
            self.core.farewell(stale.close(close::NORMAL));
        }
        line.read::<GuestMessage>(self.wire_tx.clone());
        line.answer_pings(self.core.clock);
        self.lines.insert(who, line);
        self.core.note(Happening::LinkUp);
        // The transport forgot the invitations when it was told about the guest. While a seat
        // is still free, a new one is opened for it (docs/decisions/0013-three-person-pods.md).
        self.invitation = InvitationView::default();
        if !self.side.session().full() {
            self.invite();
        }
    }

    fn answer(&mut self, now: u64, admit: bool) -> Result<(), Refusal> {
        let (door, effects) = self.side.answer(now, admit);
        let result = match door {
            None => Err(Refusal::NobodyAsking),
            Some(Door::Open) => {
                if let Some(asking) = self.asking.take() {
                    asking.watcher.abort();
                    self.entrance.admitted(asking.key);
                    self.seat(asking.key, asking.line);
                }
                Ok(())
            }
            Some(Door::Refuse(reason)) => {
                self.turn_away(reason);
                Ok(())
            }
            Some(Door::Proof | Door::Ask { .. }) => {
                self.turn_away(RefuseReason::Other);
                Ok(())
            }
        };
        self.carry(now, effects);
        result
    }

    /// Says no to the connection that waits for the host's answer.
    fn turn_away(&mut self, reason: RefuseReason) {
        let Some(asking) = self.asking.take() else { return };
        asking.watcher.abort();
        let _ = say(&asking.line, &HostMessage::Refused(Refused { reason }));
        self.core.farewell(asking.line.close(close::REFUSED));
        self.core.note(Happening::Refused);
    }

    // -----------------------------------------------------------------------------------------
    // Invitations
    // -----------------------------------------------------------------------------------------

    /// Opens a link and a code for the free seat.
    fn invite(&mut self) {
        self.invitation = InvitationView::default();
        match self.entrance.open_link() {
            Ok(link) => self.invitation.link = Some(link),
            Err(_) => self.invitation.notice = Some(InviteNotice::Failed),
        }
        self.new_code(None);
    }

    fn new_link(&mut self) -> Result<(), Refusal> {
        match self.entrance.open_link() {
            Ok(link) => {
                self.invitation.link = Some(link);
                self.invitation.notice = None;
                Ok(())
            }
            Err(error) => Err(Refusal::Invitation { what: error.to_string() }),
        }
    }

    /// Drawing a code stretches it first, which takes a moment: a task does it.
    fn new_code(&mut self, reply: Option<Reply>) {
        if self.drawing {
            if let Some(reply) = reply {
                let _ = reply.send(Err(Refusal::Busy));
            }
            return;
        }
        self.drawing = true;
        self.discard_code = false;
        let (entrance, door_tx) = (Arc::clone(&self.entrance), self.door_tx.clone());
        let lifetime = self.code_lifetime;
        tokio::spawn(async move {
            let result = entrance.open_code(lifetime).await;
            let _ = door_tx.send(DoorEvent::Code { result, reply }).await;
        });
    }

    fn drawn(&mut self, now: u64, result: Result<Code, TransportError>) -> Result<(), Refusal> {
        self.drawing = false;
        let unwanted = std::mem::take(&mut self.discard_code) || self.side.session().full();
        match result {
            Ok(_) if unwanted => {
                // The invitations were cancelled, or the seat was taken, while the code was
                // drawn. It must not stay open behind the interface's back.
                self.entrance.cancel_invitations();
                if self.invitation.link.take().is_some()
                    && let Ok(link) = self.entrance.open_link()
                {
                    self.invitation.link = Some(link);
                }
                Err(Refusal::Invitation { what: "the code is no longer wanted".into() })
            }
            Ok(code) => {
                let lifetime = u64::try_from(self.code_lifetime.as_millis()).unwrap_or(u64::MAX);
                self.invitation.code = Some(code.as_str().to_owned());
                self.invitation.code_until_ms = Some((now / 1000).saturating_add(lifetime));
                self.invitation.notice = None;
                Ok(())
            }
            Err(error) => {
                if error != TransportError::SeatTaken {
                    self.invitation.notice = Some(InviteNotice::Failed);
                }
                Err(Refusal::Invitation { what: error.to_string() })
            }
        }
    }

    fn cancel_invitations(&mut self) {
        self.entrance.cancel_invitations();
        self.invitation = InvitationView::default();
        self.discard_code = self.drawing;
    }

    fn notice(&mut self, notice: Notice) {
        let invitation = &mut self.invitation;
        invitation.notice = Some(match notice {
            Notice::CodeExpired => {
                invitation.code = None;
                invitation.code_until_ms = None;
                InviteNotice::CodeExpired
            }
            Notice::CodeBurned => {
                invitation.code = None;
                invitation.code_until_ms = None;
                InviteNotice::CodeBurned
            }
            Notice::InvitationsRevoked => {
                invitation.link = None;
                invitation.code = None;
                invitation.code_until_ms = None;
                InviteNotice::Revoked
            }
            Notice::LinkExpired => {
                invitation.link = None;
                InviteNotice::LinkExpired
            }
            Notice::TooManyConnections => InviteNotice::Busy,
        });
    }

    // -----------------------------------------------------------------------------------------
    // Requests
    // -----------------------------------------------------------------------------------------

    fn act(&mut self, now: u64, action: Action) -> Result<(), Refusal> {
        action.validate().map_err(|invalid| Refusal::Invalid { what: invalid.to_string() })?;
        let (result, effects) = self.side.act(now, action);
        self.carry(now, effects);
        result.map(|_| ()).map_err(Refusal::rejected)
    }

    fn request(&mut self, Request { command, reply, addition }: Request) {
        let now = self.core.now();
        let Some((command, reply)) = self.core.shared(command, reply) else { return };
        let result = match command {
            Command::Add { tracks, place, note } => {
                let note = note.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
                let items = tracks
                    .into_iter()
                    .enumerate()
                    .map(|(at, track)| NewItem {
                        id: addition.unwrap_or_else(ItemId::random),
                        track,
                        note: if at == 0 { note.clone() } else { None },
                    })
                    .collect();
                self.act(now, Action::Add { items, place })
            }
            Command::React { item, reaction, on } => {
                self.act(now, Action::React { item, reaction, on })
            }
            Command::Ask { tracks } => {
                let n = self.core.library.asked.next();
                self.act(now, Action::Ask { n, tracks })
            }
            Command::VoiceOutput {
                singer_ms,
                listener_ms,
                ping_ms,
                buffer_ms,
                singer_ready,
                listener_ready,
            } => {
                self.side.set_voice_output(now, singer_ms, listener_ms);
                self.side.voice_scan(ping_ms, singer_ready, listener_ready);
                self.side.set_voice_buffer(buffer_ms);
                Ok(())
            }
            Command::Voice { mode, ping_ms, buffer_ms } => {
                self.side.set_voice_buffer(buffer_ms);
                self.act(now, Action::Voice { mode, ping_ms })
            }
            Command::Chat { text } => {
                let (result, effects) = self.side.say(now, text.trim().to_owned());
                self.carry(now, effects);
                result.map_err(Refusal::rejected)
            }
            Command::Move { item, place } => self.act(now, Action::Move { item, place }),
            Command::Remove { item } => self.act(now, Action::Remove { item }),
            Command::Clear => self.act(now, Action::Clear),
            Command::Shuffle => self.act(now, Action::Shuffle),
            Command::Balance => self.act(now, Action::Balance),
            Command::Repeat { mode } => self.act(now, Action::Repeat { mode }),
            Command::Play => self.act(now, Action::Play),
            Command::Pause => self.act(now, Action::Pause),
            Command::Seek { position_ms } => self.act(now, Action::Seek { position_ms }),
            Command::Next => current(Some(self.side.session().queue()))
                .and_then(|item| self.act(now, Action::Skip { item })),
            Command::Previous => current(Some(self.side.session().queue()))
                .and_then(|item| self.act(now, Action::Previous { item })),
            Command::Jump { item } => self.act(now, Action::Jump { item }),
            Command::Resync => {
                self.core.library.retry();
                let effects = self.side.resync(now);
                self.carry(now, effects);
                Ok(())
            }
            Command::ResetClock => Err(Refusal::GuestOnly),
            Command::Tuning { tuning } => {
                let tuning = tuning.clamped();
                self.side.set_tuning(tuning);
                self.core.tuning = tuning;
                Ok(())
            }
            Command::Follow { on } => {
                let effects = self.side.set_following(now, on);
                self.carry(now, effects);
                Ok(())
            }
            Command::SetPicture { image } => match picture(image) {
                Ok(image) => {
                    let effects = self.side.set_picture(now, image);
                    self.carry(now, effects);
                    Ok(())
                }
                Err(refusal) => Err(refusal),
            },
            Command::Answer { admit } => self.answer(now, admit),
            Command::Permissions { permissions } => {
                let effects = self.side.set_permissions(now, permissions);
                self.carry(now, effects);
                Ok(())
            }
            Command::ConfirmEveryone { on } => {
                self.side.set_confirm_everyone(on);
                Ok(())
            }
            Command::RemoveGuest { who } => {
                let effects = self.side.remove_guest(now, who);
                self.carry(now, effects);
                Ok(())
            }
            Command::NewLink => self.new_link(),
            Command::NewCode => {
                // The answer comes when the code is drawn.
                self.new_code(Some(reply));
                return;
            }
            Command::CancelInvitations => {
                self.cancel_invitations();
                Ok(())
            }
            Command::Rename { name } => match self.core.rename(&name) {
                Ok(profile) => self.act(now, Action::Profile { profile }),
                Err(refusal) => Err(refusal),
            },
            Command::Leave => {
                let effects = self.side.end(now, EndReason::HostEnded);
                self.carry(now, effects);
                Ok(())
            }
            Command::OfferHost { to } => {
                if to.is_some() && self.roles.dialer.is_none() {
                    Err(Refusal::Hosting { what: "this build cannot go on as a guest".into() })
                } else {
                    self.act(now, Action::Offer { to })
                }
            }
            Command::AnswerOffer { .. } => Err(Refusal::GuestOnly),
            // Taken by `Core::shared` above.
            Command::Volume { .. }
            | Command::Mute { .. }
            | Command::AcceptAlternative { .. }
            | Command::Attach { .. } => Ok(()),
        };
        let _ = reply.send(result);
    }
}

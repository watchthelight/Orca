// <wtl> project: orca | file: crates/engine/src/guest.rs | author: watchthelight </wtl>
//! The guest's side of a Pod as a running task.
//!
//! One loop owns the guest's session, the way the host's loop owns the host's. The difference
//! is the link: the guest makes it, and makes it again when it drops, for as long as the session
//! says the host keeps the seat.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::Duration,
};

use orca_protocol::{
    Action, Capability, HostMessage, ItemId, NewItem, OpId, Outcome, ParticipantId, PlayState,
    ReadyOutcome, RejectReason, Takeover, Timeline, Validate, close,
    frame::{self, MAX_FRAME_GUEST},
    invite::Invitation,
};
use orca_session::{GuestEffect, GuestOutput, GuestSide, Stage as Standing};
use orca_transport::{Closed, DialError, Dialed, HostAddress, TransportError};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::{MissedTickBehavior, interval, timeout},
};

use crate::{
    command::{Command, Refusal},
    core::{Core, Facts, Inbox, Numbers, current, picture, pictures, until},
    event::{Local, Reply, Request},
    library::Step,
    net::{Dialer, Entrance},
    pod::{Next, Roles, address_of},
    view::{CanOffer, Happening, OfferOutcome, Over, Role, Stage},
    wire::{Line, Wire},
};

/// How a guest's side begins.
pub(crate) enum Start {
    /// With an invitation, as somebody new to the Pod.
    Invitation(Invitation),
    /// In the seat it already has, at this host: a host that handed its Pod to a guest
    /// (minor 8).
    Seat(HostAddress),
}

/// A door for the others was made, or could not be: the listener said yes to hosting.
type Made = Result<Arc<dyn Entrance>, TransportError>;

/// Messages from the host that may wait for the loop.
const WIRE_QUEUE: usize = 64;
/// How often the catalog's findings are handed to the session in one go.
const SETTLE_ROUNDS: usize = 3;
/// The wait before the second attempt to reach the host again. The first is made at once.
const BACKOFF_FIRST_US: u64 = 250_000;
/// The longest wait between two attempts.
const BACKOFF_MOST_US: u64 = 5_000_000;
/// How long closing the endpoint may take when the Pod ends.
const DIALER_CLOSE: Duration = Duration::from_secs(3);

/// A dial came to its end.
struct DialDone {
    result: Result<Dialed, DialError>,
    first: bool,
}

struct Guest {
    utc: crate::utc::Reference,
    core: Core,
    side: GuestSide,
    dialer: Arc<dyn Dialer>,
    wire_tx: mpsc::Sender<Wire<HostMessage>>,
    dial_tx: mpsc::Sender<DialDone>,
    line: Option<Line>,
    /// Where the host was reached, for the way back.
    host: Option<HostAddress>,
    match_number: Option<u16>,
    /// A dial that got through had to leave out a relay it was told to use.
    relay_ignored: bool,
    /// The dial under way.
    dialing: Option<JoinHandle<()>>,
    /// The host is not dialed again before this time.
    next_dial: u64,
    backoff: u64,
    /// The first connection did not come about. The session has no word for that.
    unreachable: Option<Over>,
    /// Requests that wait for the host's answer.
    waiting: HashMap<OpId, Reply>,
    /// What `hello` says this side's player can do.
    hello_caps: Vec<Capability>,
    joined: bool,
    roles: Roles,
    made_tx: mpsc::Sender<Made>,
    /// The listener said yes to the host's offer and the door is being made: where the
    /// answer to that request goes (minor 8).
    accepting: Option<Reply>,
    /// The door this side listens at since the listener said yes. Nobody is let in through
    /// it before the host hands the Pod over.
    entrance: Option<Arc<dyn Entrance>>,
    /// The guest the Pod is offered to, with the name it had then, and whether it is this
    /// side.
    offered: Option<(ParticipantId, String, bool)>,
    /// The host handed the Pod to this side: the loop ends and this side goes on as the host.
    takeover: Option<Box<Takeover>>,
}

/// Runs the guest's side until the Pod is over for it, or until it takes the Pod over.
pub(crate) async fn run(
    core: Core,
    side: GuestSide,
    dialer: Arc<dyn Dialer>,
    start: Start,
    roles: Roles,
    mut inbox: Inbox,
) -> Next {
    let (wire_tx, mut wire) = mpsc::channel(WIRE_QUEUE);
    let (dial_tx, mut dials) = mpsc::channel(2);
    let (made_tx, mut made) = mpsc::channel(1);
    let hello_caps = core.profile.caps.clone();
    let mut guest = Guest {
        utc: Default::default(),
        core,
        side,
        dialer,
        wire_tx,
        dial_tx,
        line: None,
        host: None,
        match_number: None,
        relay_ignored: false,
        dialing: None,
        next_dial: 0,
        backoff: BACKOFF_FIRST_US,
        unreachable: None,
        waiting: HashMap::new(),
        hello_caps,
        joined: false,
        roles,
        made_tx,
        accepting: None,
        entrance: None,
        offered: None,
        takeover: None,
    };
    match start {
        Start::Invitation(invitation) => guest.dial(Some(invitation)),
        Start::Seat(host) => {
            guest.host = Some(host);
            guest.dial(None);
        }
    }
    let mut second = interval(Duration::from_secs(1));
    second.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let now = guest.core.now();
        if guest.takeover.is_some() {
            break;
        }
        guest.settle(now);
        if guest.over().is_some() {
            break;
        }
        let wake = [guest.side.deadline(), guest.core.library.wake(now), guest.redial_at()]
            .into_iter()
            .flatten()
            .min()
            .map(|at| guest.core.clock.instant(at));
        tokio::select! {
            request = inbox.requests.recv() => match request {
                Some(request) => guest.request(request),
                // Every handle is gone: nobody listens any more.
                None => guest.leave(),
            },
            Some(event) = inbox.local.recv() => guest.local(event),
            Some(event) = wire.recv() => guest.wire(event),
            Some(done) = dials.recv() => guest.dialed(done),
            Some(result) = made.recv() => guest.made(result),
            () = until(wake) => guest.tick(),
            _ = second.tick() => guest.second(),
        }
    }
    if guest.takeover.is_some() {
        return guest.go_on_as_host(inbox).await;
    }
    guest.close().await;
    Next::Over
}

/// A reply nobody waits for.
fn unheard() -> Reply {
    oneshot::channel().0
}

impl Guest {
    /// How the Pod ended for this side, once it has.
    fn over(&self) -> Option<Over> {
        self.unreachable.or_else(|| self.side.session().over().map(Over::from))
    }

    // -----------------------------------------------------------------------------------------
    // The link
    // -----------------------------------------------------------------------------------------

    /// Dials the host in a task: with the invitation the first time, by its address after that.
    fn dial(&mut self, invitation: Option<Invitation>) {
        let (dialer, done) = (Arc::clone(&self.dialer), self.dial_tx.clone());
        let host = self.host.clone();
        self.dialing = Some(tokio::spawn(async move {
            let (result, first) = match (invitation, host) {
                (Some(invitation), _) => (dialer.dial(&invitation).await, true),
                (None, Some(host)) => (dialer.redial(&host).await, false),
                (None, None) => return,
            };
            let _ = done.send(DialDone { result, first }).await;
        }));
    }

    /// When the host is to be dialed again, while that is what the guest waits for.
    fn redial_at(&self) -> Option<u64> {
        let away = self.side.session().stage() == Standing::Away;
        (away && self.line.is_none() && self.dialing.is_none() && self.host.is_some())
            .then_some(self.next_dial)
    }

    fn redial(&mut self, now: u64) {
        if self.redial_at().is_some_and(|at| now >= at) {
            self.dial(None);
        }
    }

    fn dialed(&mut self, DialDone { result, first }: DialDone) {
        let now = self.core.now();
        self.dialing = None;
        match result {
            Ok(dialed) => {
                if self.over().is_some() {
                    dialed.link.close(close::NORMAL);
                    return;
                }
                let id = self.core.line_id();
                let mut line = Line::open(id, dialed.link);
                line.read::<HostMessage>(self.wire_tx.clone());
                line.read_datagrams(self.core.clock, self.wire_tx.clone());
                if let Some(stale) = self.line.replace(line) {
                    self.core.farewell(stale.close(close::NORMAL));
                }
                self.host = Some(dialed.host);
                self.match_number = Some(dialed.match_number);
                self.relay_ignored |= dialed.relay_ignored;
                self.backoff = BACKOFF_FIRST_US;
                self.next_dial = now;
                self.core.note(Happening::LinkUp);
                let effects = self.side.connected(now, dialed.proof);
                self.carry(now, effects);
            }
            Err(error) => {
                self.core.note(Happening::DialFailed);
                if first {
                    self.unreachable = Some(Over::Unreachable { reason: (&error).into() });
                } else {
                    // The session ends the waiting when the host no longer keeps the seat.
                    self.next_dial = now.saturating_add(self.backoff);
                    self.backoff = self.backoff.saturating_mul(2).min(BACKOFF_MOST_US);
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // What the session answers
    // -----------------------------------------------------------------------------------------

    fn carry(&mut self, now: u64, effects: Vec<GuestEffect>) {
        let mut todo: VecDeque<GuestEffect> = effects.into();
        while let Some(effect) = todo.pop_front() {
            match effect {
                GuestEffect::Session(GuestOutput::Send(message)) => {
                    let Some(line) = &self.line else { continue };
                    match frame::encode(&message, MAX_FRAME_GUEST).map(|bytes| line.send(bytes)) {
                        Ok(true) => {}
                        Ok(false) => {
                            // The host has stopped reading, or the link is over.
                            if let Some(line) = self.line.take() {
                                self.core.farewell(line.close(close::NORMAL));
                            }
                            self.core.note(Happening::Clogged);
                            todo.extend(self.side.link_lost(now));
                        }
                        Err(_) => self.core.note(Happening::Unsendable),
                    }
                }
                GuestEffect::Session(GuestOutput::Datagram(bytes)) => {
                    if let Some(line) = &self.line {
                        // A ping that does not go out counts as lost, like one that got lost.
                        let _ = line.link().send_datagram(&bytes);
                    }
                }
                GuestEffect::Session(GuestOutput::Close(code)) => {
                    if let Some(line) = self.line.take() {
                        self.core.farewell(line.close(code));
                    }
                }
                GuestEffect::Session(GuestOutput::Redial) => {
                    self.core.note(Happening::Redial);
                    self.backoff = BACKOFF_FIRST_US;
                    self.next_dial = now;
                }
                GuestEffect::Session(GuestOutput::Answered { op, outcome, reason }) => {
                    if self.core.library.answered(op) {
                        continue;
                    }
                    if let Some(reply) = self.waiting.remove(&op) {
                        let _ = reply.send(match outcome {
                            Outcome::Applied | Outcome::Noop => Ok(()),
                            Outcome::Rejected => {
                                Err(Refusal::rejected(reason.unwrap_or(RejectReason::Other)))
                            }
                        });
                    }
                }
                GuestEffect::Session(GuestOutput::Offer { to, end }) => {
                    if let (Some(end), Some((_, name, yours))) = (end, self.offered.take()) {
                        self.core.offer_ended(name, yours, OfferOutcome::from(end));
                    }
                    let you = self.side.session().you();
                    self.offered = to.map(|who| (who, self.name_of(who), who == you));
                    if to != Some(you) {
                        // A door made for an offer that is over is closed again.
                        self.drop_entrance();
                    }
                }
                GuestEffect::Session(GuestOutput::Takeover(takeover)) => {
                    // Without a door there is nothing to take the Pod with: the listener
                    // never said yes here.
                    if self.entrance.is_some() {
                        self.takeover = Some(takeover);
                    }
                }
                GuestEffect::Session(GuestOutput::Move(host)) => {
                    if let Some(line) = self.line.take() {
                        self.core.farewell(line.close(close::MOVED));
                    }
                    if let Some(dialing) = self.dialing.take() {
                        dialing.abort();
                    }
                    self.drop_entrance();
                    self.offered = None;
                    // The session has swapped the seats: its host is the new one.
                    let name = self.name_of(ParticipantId::HOST);
                    self.core.offer_ended(name, false, OfferOutcome::Moved);
                    self.core.note(Happening::Moved);
                    self.host = Some(address_of(&host));
                    self.backoff = BACKOFF_FIRST_US;
                    self.next_dial = now;
                }
                // The loop reads it from the session.
                GuestEffect::Session(GuestOutput::Over(_)) => {}
                GuestEffect::Player(order) => self.core.order(order),
            }
        }
    }

    /// Hands the catalog's findings to the session, dials when it is time and publishes the Pod.
    fn settle(&mut self, now: u64) {
        let joined = self.side.session().stage() == Standing::Joined;
        if joined && !self.joined {
            // The host knows what `hello` said, and nothing this side told it before the link
            // dropped is certain to have arrived.
            self.core.told_caps.clone_from(&self.hello_caps);
            self.core.library.rejoined();
            self.core.told_advert = None;
        }
        self.joined = joined;
        // Only a host of minor 6 (Orca 2.2) knows the word; an older one would refuse it.
        let knows = joined && self.side.session().seat().is_some_and(|seat| seat.minor >= 6);
        let advert = self.core.advert;
        if knows && self.core.told_advert != Some(advert) {
            self.core.told_advert = Some(advert);
            self.side.set_advert(now, advert);
            // Nobody waits for the answer.
            let (reply, _) = tokio::sync::oneshot::channel();
            self.intend(now, Action::Advert { on: advert }, reply);
        }
        if joined && let Some(profile) = self.core.untold_caps() {
            let effects = self.side.intend(now, OpId::random(), Action::Profile { profile });
            self.carry(now, effects);
        }
        // Questions are answered only while this side is in the Pod.
        if self.side.session().stage() == Standing::Joined {
            self.core.library.asked.follow(self.side.session().asks());
        } else {
            self.core.library.asked.stop();
        }
        for _ in 0..SETTLE_ROUNDS {
            let session = self.side.session();
            let Some(queue) = session.queue() else { break };
            let reporting = session.stage() == Standing::Joined;
            let steps = self.core.library.steps(now, queue, session.you(), reporting);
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
                        let op = OpId::random();
                        self.core.library.sent(item, op);
                        let action = Action::Availability { item, availability };
                        let effects = self.side.intend(now, op, action);
                        self.carry(now, effects);
                    }
                }
            }
        }
        self.redial(now);
        self.publish(now, false);
    }

    /// Where the Pod's timeline is now, in milliseconds into the current item.
    fn position(&self, now: u64) -> u32 {
        let session = self.side.session();
        let Some(timeline) = session.timeline() else { return 0 };
        let duration = session
            .queue()
            .and_then(|queue| queue.current())
            .map_or(u32::MAX, |item| item.track.duration_ms);
        match session.host_time(now) {
            Some(host_now) => timeline.position_at(host_now, duration),
            // The host's clock is not known yet: the position is where the host anchored it.
            None => timeline.position_ms.min(duration),
        }
    }

    fn publish(&mut self, now: u64, again: bool) {
        let over = self.over();
        let session = self.side.session();
        let timeline = session.timeline().unwrap_or(Timeline::idle(0, 0));
        let stage = match session.stage() {
            _ if over.is_some() => Stage::Over,
            Standing::Joined => Stage::Open,
            Standing::Waiting => Stage::Waiting,
            Standing::Away => Stage::Away,
            // On the way back the seat is still held: that is not a first connection.
            Standing::New | Standing::Greeting if session.away_until().is_some() => Stage::Away,
            Standing::New | Standing::Greeting => Stage::Connecting,
            Standing::Over(_) => Stage::Over,
        };
        let failure = session
            .last_ready()
            .filter(|ready| {
                ready.generation == timeline.generation && ready.outcome == ReadyOutcome::Failed
            })
            .and_then(|ready| ready.reason);
        // The queue with this side's unanswered requests applied: what the listener asked for
        // shows at once, and falls back to the host's order if the host says no.
        let queue = session.view(now);
        let facts = Facts {
            stage,
            over,
            pod: session.seat().map(|seat| seat.pod),
            host: session.host().cloned(),
            // This guest and the others, in the order of their seats.
            guests: {
                let mut guests: Vec<_> =
                    session.me().into_iter().chain(session.others()).cloned().collect();
                guests.sort_by_key(|participant| participant.id);
                guests
            },
            you: session.you(),
            invitation: None,
            asking: None,
            match_number: matches!(stage, Stage::Connecting | Stage::Waiting)
                .then_some(self.match_number)
                .flatten(),
            away_until_ms: session.away_until().map(|until| until / 1000),
            permissions: session.permissions().unwrap_or_default(),
            confirm_everyone: false,
            // Reactions and notes need a host of minor 4 (Orca 2.1).
            reactions: session.seat().is_some_and(|seat| seat.minor >= 4),
            chat_on: session.seat().is_some_and(|seat| seat.minor >= 5),
            chat: session.chat().to_vec(),
            adverts: session.adverts(),
            can_start_without: false,
            can_ask: session.seat().is_some_and(|seat| seat.minor >= 7),
            voices: session
                .seat()
                .filter(|s| s.minor >= orca_protocol::MINOR_VOICE)
                .map(|_| session.voices().clone()),
            voice_delay_ms: self.side.follower().voice_delay_ms(),
            voice_synced: self.side.voice_synced(now),
            voice_complete: self.side.voice_complete(now),
            can_balance: session
                .seat()
                .is_some_and(|seat| orca_protocol::knows_balance(seat.minor)),
            who_has: crate::asked::WhoHas::of(session.asks(), session.you()),
            can_offer: CanOffer::No,
            can_host: self.roles.entrance.is_some() && session.speaks_handover(),
            offer: session.offer(),
            pictures: pictures(
                session.host_picture(),
                [(session.you(), session.picture())]
                    .into_iter()
                    .chain(session.others_pictures().map(|(of, image)| (of, Some(image)))),
            ),
            queue: queue.as_ref(),
            unanswered: session.drawn_intents(),
            reordered: session.reordered(),
            timeline,
            position_ms: self.position(now),
            readiness: session.readiness().unwrap_or_default(),
            failure,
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
                    // Nobody waits for the answer.
                    let (reply, _) = tokio::sync::oneshot::channel();
                    self.intend(now, Action::Answer { asker, n, found }, reply);
                }
            }
            Local::Volume(volume) => self.core.heard(volume),
            Local::Muted(muted) => self.core.heard_muted(muted),
        }
    }

    fn wire(&mut self, event: Wire<HostMessage>) {
        let current = self.line.as_ref().map(Line::id);
        match event {
            Wire::Message { line, message } if Some(line) == current => {
                let now = self.core.now();
                let effects = self.side.receive(now, message);
                self.carry(now, effects);
            }
            Wire::Garbage { line } if Some(line) == current => {
                let now = self.core.now();
                self.core.note(Happening::Violation);
                let effects = self.side.violation(now);
                self.carry(now, effects);
            }
            Wire::Datagram { line, bytes, at } if Some(line) == current => {
                // The answer to a clock ping counts from when it arrived, not from when the
                // loop got to it.
                let at = self.core.not_before(at);
                let effects = self.side.datagram(at, &bytes);
                self.carry(at, effects);
            }
            Wire::Closed { line, how } if Some(line) == current => {
                let now = self.core.now();
                self.line = None;
                self.core.note(match how {
                    Closed::Lost => Happening::LinkDown,
                    Closed::Peer(_) | Closed::Local(_) => Happening::LinkClosed,
                });
                let effects = self.side.link_lost(now);
                self.carry(now, effects);
            }
            // From a link that was replaced since.
            _ => {}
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
        let enabled = self.core.profile.provider != orca_protocol::ProviderKind::Simulated
            && self.side.session().wants_utc();
        self.side.set_utc(self.utc.update(self.core.clock, enabled));
        let session = self.side.session();
        let clock = session.clock_report(now);
        let numbers = Numbers {
            expected_ms: self.position(now),
            protocol_minor: session.seat().map(|seat| seat.minor),
            path: self.line.as_ref().map(|line| line.link().path().into()),
            clock: clock.map(Into::into),
            utc_checked: clock.is_some_and(|c| c.utc_checked),
            pings: Some(session.clock_stats().into()),
            status: self.side.status(now),
            theirs: session.host_status().copied(),
            others: Vec::new(),
            unknown_messages: session.unknown_messages(),
            refetches: session.resyncs(),
            relay_ignored: self.relay_ignored,
        };
        let playing =
            session.timeline().is_some_and(|timeline| timeline.state == PlayState::Playing);
        self.core.measure(numbers);
        if playing {
            self.publish(now, true);
        }
    }

    fn leave(&mut self) {
        let now = self.core.now();
        let effects = self.side.leave(now);
        self.carry(now, effects);
    }

    // -----------------------------------------------------------------------------------------
    // Taking the Pod over (minor 8)
    // -----------------------------------------------------------------------------------------

    /// The name of whoever sits in a seat now, as this side knows it.
    fn name_of(&self, who: ParticipantId) -> String {
        let session = self.side.session();
        let person = if who == ParticipantId::HOST {
            session.host()
        } else if who == session.you() {
            session.me()
        } else {
            session.others().find(|other| other.id == who)
        };
        person.map_or_else(String::new, |person| person.profile.name.clone())
    }

    /// Closes a door that was made for an offer and is not needed.
    fn drop_entrance(&mut self) {
        if let Some(entrance) = self.entrance.take() {
            tokio::spawn(async move {
                let _ = timeout(DIALER_CLOSE, entrance.close()).await;
            });
        }
    }

    /// The listener said yes or no to the host's offer of the Pod. A yes makes this side
    /// listen for the others first, and only then tells the host where; nothing listened
    /// before it.
    fn answer_offer(&mut self, now: u64, accept: bool, reply: Reply) {
        let session = self.side.session();
        let open = session.offer() == Some(session.you()) && session.stage() == Standing::Joined;
        if !open {
            let _ = reply.send(Err(Refusal::NoOffer));
            return;
        }
        if !accept {
            self.drop_entrance();
            self.intend(now, Action::OfferAnswer { accept: false, host: None }, reply);
            return;
        }
        if self.accepting.is_some() || self.entrance.is_some() {
            let _ = reply.send(Err(Refusal::Busy));
            return;
        }
        let Some(maker) = self.roles.entrance.clone() else {
            // The host hears that it cannot be done, and stays the host.
            self.intend(now, Action::OfferAnswer { accept: true, host: None }, unheard());
            let what = "this build cannot host a Pod".to_owned();
            let _ = reply.send(Err(Refusal::Hosting { what }));
            return;
        };
        self.accepting = Some(reply);
        let made = self.made_tx.clone();
        tokio::spawn(async move {
            let result = maker.make().await;
            let _ = made.send(result).await;
        });
    }

    /// The door is there, or could not be made. With it the host is told yes and where.
    fn made(&mut self, result: Made) {
        let now = self.core.now();
        let reply = self.accepting.take().unwrap_or_else(unheard);
        let session = self.side.session();
        let open = session.offer() == Some(session.you()) && session.stage() == Standing::Joined;
        match result {
            Ok(entrance) if open => {
                let host = entrance.address();
                self.entrance = Some(entrance);
                self.intend(now, Action::OfferAnswer { accept: true, host: Some(host) }, reply);
            }
            Ok(entrance) => {
                // The offer ended while the door was made.
                self.entrance = Some(entrance);
                self.drop_entrance();
                let _ = reply.send(Err(Refusal::NoOffer));
            }
            Err(error) => {
                if open {
                    let action = Action::OfferAnswer { accept: true, host: None };
                    self.intend(now, action, unheard());
                }
                let _ = reply.send(Err(Refusal::Hosting { what: error.to_string() }));
            }
        }
    }

    /// The host handed the Pod to this side. It goes on as the host: the same player on the
    /// same track, the Pod as this side held it, and the others on their way to the door that
    /// was made when the listener said yes.
    async fn go_on_as_host(mut self, inbox: Inbox) -> Next {
        let now = self.core.now();
        let (Some(takeover), Some(entrance)) = (self.takeover.take(), self.entrance.take()) else {
            self.close().await;
            return Next::Over;
        };
        let Some(side) = self.side.take_over(now, &takeover, self.roles.seed) else {
            let _ = timeout(DIALER_CLOSE, entrance.close()).await;
            self.close().await;
            return Next::Over;
        };
        // The others come with the keys the host knew them by, and the host itself with the
        // one it named: they have their seats, and nobody has to be asked.
        for seat in &takeover.seats {
            entrance.admitted(seat.key.0);
        }
        entrance.admitted(takeover.former.0);
        if let Some(dialing) = self.dialing.take() {
            dialing.abort();
        }
        if let Some(line) = self.line.take() {
            self.core.farewell(line.close(close::MOVED));
        }
        // What was asked of the old host and not answered is not carried over.
        for (_, reply) in self.waiting.drain() {
            let _ = reply.send(Err(Refusal::rejected(RejectReason::Other)));
        }
        let dialer = Arc::clone(&self.dialer);
        tokio::spawn(async move {
            let _ = timeout(DIALER_CLOSE, dialer.close()).await;
        });
        let name = self.core.profile.name.clone();
        let mut core = self.core;
        core.offer_ended(name, true, OfferOutcome::Moved);
        core.note(Happening::Moved);
        core.become_role(Role::Host);
        Next::Host { core: Box::new(core), side: Box::new(side), entrance, inbox, taken: true }
    }

    async fn close(mut self) {
        self.drop_entrance();
        if let Some(dialing) = self.dialing.take() {
            dialing.abort();
        }
        if let Some(line) = self.line.take() {
            self.core.farewell(line.close(close::NORMAL));
        }
        // Whoever still waits for the host's answer gets none.
        for (_, reply) in self.waiting.drain() {
            let _ = reply.send(Err(Refusal::Over));
        }
        // A last `leave` has to be out before the endpoint goes.
        self.core.farewells().await;
        let _ = timeout(DIALER_CLOSE, self.dialer.close()).await;
        self.core.shutdown().await;
    }

    // -----------------------------------------------------------------------------------------
    // Requests
    // -----------------------------------------------------------------------------------------

    /// Asks the host. The answer to the request comes with the host's answer.
    fn intend(&mut self, now: u64, action: Action, reply: Reply) {
        if let Err(invalid) = action.validate() {
            let _ = reply.send(Err(Refusal::Invalid { what: invalid.to_string() }));
            return;
        }
        let op = OpId::random();
        self.waiting.insert(op, reply);
        let effects = self.side.intend(now, op, action);
        self.carry(now, effects);
    }

    fn request(&mut self, Request { command, reply, addition }: Request) {
        let now = self.core.now();
        let Some((command, reply)) = self.core.shared(command, reply) else { return };
        let action = match command {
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
                Action::Add { items, place }
            }
            Command::Ask { tracks } => {
                // A host before 2.5 does not know the question and would call it invalid.
                if self.side.session().seat().is_some_and(|seat| seat.minor < 7) {
                    let what = "the host's Orca does not pass questions on".to_owned();
                    let _ = reply.send(Err(Refusal::Invalid { what }));
                    return;
                }
                Action::Ask { n: self.core.library.asked.next(), tracks }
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
                let _ = reply.send(Ok(()));
                return;
            }
            Command::Voice { mode, ping_ms, buffer_ms } => {
                if self.side.session().seat().is_none_or(|s| s.minor < orca_protocol::MINOR_VOICE) {
                    let _ = reply.send(Err(Refusal::Invalid {
                        what: "The host needs to update Orca for Discord Sync.".into(),
                    }));
                    return;
                }
                self.side.set_voice_buffer(buffer_ms);
                Action::Voice { mode, ping_ms }
            }
            Command::Chat { text } => {
                if self.side.session().seat().is_some_and(|seat| seat.minor < 5) {
                    let what = "the host's Orca does not have chat".to_owned();
                    let _ = reply.send(Err(Refusal::Invalid { what }));
                    return;
                }
                Action::Chat { text: text.trim().to_owned() }
            }
            Command::React { item, reaction, on } => {
                // A host before 2.1 does not know reactions and would call them invalid.
                if self.side.session().seat().is_some_and(|seat| seat.minor < 4) {
                    let what = "the host's Orca does not have reactions".to_owned();
                    let _ = reply.send(Err(Refusal::Invalid { what }));
                    return;
                }
                Action::React { item, reaction, on }
            }
            Command::Move { item, place } => Action::Move { item, place },
            Command::Remove { item } => Action::Remove { item },
            Command::Clear => Action::Clear,
            Command::Shuffle => Action::Shuffle,
            Command::Balance => {
                // A host before 3.0 does not know the word and would call it invalid. Several
                // moves in its place would not be one step: other edits could come between them,
                // and a lock could stop them half way (docs/decisions/0028-queue-balance.md).
                if self
                    .side
                    .session()
                    .seat()
                    .is_some_and(|seat| !orca_protocol::knows_balance(seat.minor))
                {
                    let what = "the host's Orca cannot balance the queue".to_owned();
                    let _ = reply.send(Err(Refusal::Invalid { what }));
                    return;
                }
                Action::Balance
            }
            Command::Repeat { mode } => Action::Repeat { mode },
            Command::Play => Action::Play,
            Command::Pause => Action::Pause,
            Command::Seek { position_ms } => Action::Seek { position_ms },
            Command::Jump { item } => Action::Jump { item },
            // The host answers it, and every side shows the new name with the answer.
            Command::Rename { name } => match self.core.rename(&name) {
                Ok(profile) => Action::Profile { profile },
                Err(refusal) => {
                    let _ = reply.send(Err(refusal));
                    return;
                }
            },
            Command::Next | Command::Previous => {
                // The item this side shows at the mark, so that asking twice in a row moves on
                // twice.
                let shown = self.side.session().view(now);
                match current(shown.as_ref()) {
                    Ok(item) if command == Command::Next => Action::Skip { item },
                    Ok(item) => Action::Previous { item },
                    Err(refusal) => {
                        let _ = reply.send(Err(refusal));
                        return;
                    }
                }
            }
            Command::OfferHost { .. } => {
                let _ = reply.send(Err(Refusal::HostOnly));
                return;
            }
            Command::AnswerOffer { accept } => {
                self.answer_offer(now, accept, reply);
                return;
            }
            other => {
                let _ = reply.send(self.local_request(now, other));
                return;
            }
        };
        self.intend(now, action, reply);
    }

    /// The requests that the host has no say in.
    fn local_request(&mut self, now: u64, command: Command) -> Result<(), Refusal> {
        let effects = match command {
            Command::Resync => {
                self.core.library.retry();
                let mut effects = self.side.refetch(now);
                effects.extend(self.side.resync(now));
                effects
            }
            Command::ResetClock => self.side.reset_clock(now),
            Command::Tuning { tuning } => {
                let tuning = tuning.clamped();
                self.side.set_tuning(tuning);
                self.core.tuning = tuning;
                Vec::new()
            }
            Command::Follow { on } => self.side.set_following(now, on),
            Command::SetPicture { image } => self.side.set_picture(now, picture(image)?),
            Command::Leave => self.side.leave(now),
            Command::Answer { .. }
            | Command::Permissions { .. }
            | Command::ConfirmEveryone { .. }
            | Command::RemoveGuest { .. }
            | Command::NewLink
            | Command::NewCode
            | Command::CancelInvitations => return Err(Refusal::HostOnly),
            // Asked of the host in `request`, or taken by `Core::shared`.
            _ => return Ok(()),
        };
        self.carry(now, effects);
        Ok(())
    }
}

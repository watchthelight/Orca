// <wtl> project: orca | file: crates/session/tests/support/world.rs | author: watchthelight </wtl>
//! A whole Pod in one test: the host's side and the guest's side, a player for each, and a link
//! between them that takes time. Everything runs on one clock that the test moves.
//!
//! The guest's own clock runs ahead of the host's by a fixed amount, and the guest learns host
//! time from its pings and, when supplied, a simulated UTC reference. Messages are written
//! as frames and read back, so a message that breaks a rule of the protocol fails the test.
//!
//! What is not modelled: the transport (dialling, encryption, the relay), the catalog (every
//! item is known to be playable or not at once), and whatever lies between a player's reported
//! position and the sound.

use std::collections::HashSet;

use orca_protocol::{
    Action, Avatar, GuestMessage, Hello, HostMessage, ItemId, NewItem, OpId, Outcome,
    ParticipantId, Pending, Place, PodId, Profile, Proof, ProviderKind, RefuseReason, Refused,
    RejectReason, Timeline, Track,
    clock::{ClockPacket, PING_LEN, PONG_LEN},
    frame::{self, HEADER_LEN, MAX_FRAME_GUEST, MAX_FRAME_HOST, MAX_FRAME_UNADMITTED},
};
use orca_session::{
    Answer, Done, Door, GuestConfig, GuestEffect, GuestOutput, GuestSide, HostConfig, HostEffect,
    HostOutput, HostSide, Key, Observed, Order, Playable, Proven, TrackMark,
};
use orca_sync::{ClockConfig, Tuning};

use super::{Deck, Manners, On, Report, View, error_ms};

const KEY: Key = [7; 32];

/// How long the link takes, in microseconds.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    /// From the guest to the host.
    pub up_us: u64,
    /// From the host to the guest.
    pub down_us: u64,
    /// Each message takes up to this much longer.
    pub jitter_us: u64,
}

impl Link {
    /// 19 ms each way, as in a round trip of 38 ms, and up to 4 ms more for each message.
    pub const ORDINARY: Self = Self { up_us: 19_000, down_us: 19_000, jitter_us: 4_000 };
}

#[derive(Clone, Debug)]
enum Wire {
    Down(Vec<u8>),
    Up(Vec<u8>),
    Ping([u8; PING_LEN]),
    Pong([u8; PONG_LEN]),
    /// The host closed the connection after what it sent before.
    DownClosed,
    /// The guest did.
    UpClosed,
}

#[derive(Clone, Debug)]
struct Sent {
    at: u64,
    order: u64,
    connection: u64,
    what: Wire,
}

/// A track for the queue.
pub fn track(title: &str, duration_ms: u32) -> Track {
    Track {
        artwork: None,
        isrc: None,
        title: title.to_owned(),
        artists: vec!["Somebody".to_owned()],
        album: None,
        version: None,
        duration_ms,
        explicit: None,
        year: None,
        refs: Vec::new(),
    }
}

/// The number the engine would give a track in the player, so that two reports can be compared.
pub fn print(on: On) -> TrackMark {
    let name = match on {
        On::Item(item) => {
            let bytes = item.as_bytes();
            let mut low = [0u8; 8];
            low.copy_from_slice(&bytes[8..]);
            u64::from_be_bytes(low) >> 1
        }
        On::Other(number) => (1 << 63) | u64::from(number),
    };
    TrackMark { name, length_ms: 200_000 }
}

fn observed(view: View) -> Observed {
    Observed { state: view.state, track: view.on.map(print), position: view.position }
}

fn answer(done: Done, on: Option<On>) -> Answer {
    match done {
        Done::Loaded { took_ms, position_ms, duration_ms, preview } => Answer::Loaded {
            took_ms,
            position_ms,
            duration_ms,
            preview,
            track: on.map_or(TrackMark { name: 0, length_ms: 0 }, print),
        },
        Done::LoadFailed(reason) => Answer::LoadFailed(reason),
        Done::Ok => Answer::Ok,
        Done::Unsure => Answer::Unsure,
        Done::Failed => Answer::Failed,
    }
}

/// Both sides of a Pod and what lies between them.
#[derive(Clone, Debug)]
pub struct World {
    /// Host time, in microseconds. The Pod was created at zero.
    pub now: u64,
    /// The guest's clock minus the host's.
    pub ahead: u64,
    /// The link.
    pub link: Link,
    /// The host's side.
    pub host: HostSide,
    /// The guest's side.
    pub guest: GuestSide,
    /// The host's player.
    pub host_deck: Deck,
    /// The guest's player.
    pub guest_deck: Deck,
    /// Timers fire up to this much late, in microseconds.
    pub late_us: u64,
    /// Compare listener timing without reports of the singer's player.
    pub hide_voice_timing: bool,
    /// Simulation control. Give the guest an exact offset without moving packet arrivals.
    pub exact_clock: bool,
    /// Items the host's service does not have.
    pub host_cannot: HashSet<ItemId>,
    /// Items the guest's service does not have.
    pub guest_cannot: HashSet<ItemId>,
    /// What the transport finds when it checks the guest's proof.
    pub proven: Proven,
    /// How long the guest's transport takes to get a new connection after `Redial`, in
    /// milliseconds. `None`: it does not come back.
    pub redial_ms: Option<u64>,
    /// The answers to the guest's own intents.
    pub answers: Vec<(OpId, Outcome, Option<RejectReason>)>,
    /// What the host's session asked for, other than sending.
    pub host_log: Vec<HostOutput>,
    /// What the guest's session asked for, other than sending.
    pub guest_log: Vec<GuestOutput>,
    /// Every message the host sent.
    pub sent_down: Vec<HostMessage>,
    /// Every message the guest sent.
    pub sent_up: Vec<GuestMessage>,
    /// Commands that were given up because the player did not answer.
    pub abandoned: u32,
    /// This many of the host's next events go missing on the way. A stream does not lose
    /// anything, so this stands for a fault that should not happen.
    pub lose_events: u32,

    wire: Vec<Sent>,
    order: u64,
    connection: u64,
    host_open: bool,
    guest_open: bool,
    admitted: bool,
    asking: bool,
    last_down: u64,
    last_up: u64,
    redial_at: Option<u64>,
    dice: u64,
    host_known: HashSet<ItemId>,
    guest_known: HashSet<ItemId>,
}

impl World {
    /// A new Pod with nobody in the guest's seat, and a guest that has not dialled yet. Both
    /// players are open and empty.
    pub fn new(host_manners: Manners, guest_manners: Manners) -> Self {
        let profile = |name: &str| Profile {
            name: name.to_owned(),
            avatar: Avatar { hue: 30 },
            provider: ProviderKind::Simulated,
            caps: Vec::new(),
            orca_id: None,
        };
        let pod = PodId::from_u128(0x0009_000D);
        let mut config = HostConfig::new(pod, 1_700_000_000_000, profile("Host"), 7);
        // Most scenarios dial directly without a human to answer.
        config.confirm_everyone = false;
        let guest = GuestConfig {
            app: "orca-test".to_owned(),
            profile: profile("Guest"),
            clock: ClockConfig::default(),
            // The guest's clock runs an hour ahead of host time and both wall clocks agree, so
            // the guest's read zero an hour before the Pod was created.
            started_unix_ms: 1_700_000_000_000 - 3_600_000,
            picture: None,
        };
        let mut world = Self {
            now: 0,
            ahead: 3_600_000_000,
            link: Link::ORDINARY,
            host: HostSide::new(config, Tuning::BALANCED, 0),
            guest: GuestSide::new(guest, Tuning::BALANCED),
            host_deck: Deck::new(host_manners),
            guest_deck: Deck::new(guest_manners),
            late_us: 0,
            hide_voice_timing: false,
            exact_clock: false,
            host_cannot: HashSet::new(),
            guest_cannot: HashSet::new(),
            proven: Proven::Link,
            redial_ms: Some(300),
            answers: Vec::new(),
            host_log: Vec::new(),
            guest_log: Vec::new(),
            sent_down: Vec::new(),
            sent_up: Vec::new(),
            abandoned: 0,
            lose_events: 0,
            wire: Vec::new(),
            order: 0,
            connection: 0,
            host_open: false,
            guest_open: false,
            admitted: false,
            asking: false,
            last_down: 0,
            last_up: 0,
            redial_at: None,
            dice: 0x9E37_79B9_7F4A_7C15,
            host_known: HashSet::new(),
            guest_known: HashSet::new(),
        };
        // Each side looks at its player once.
        world.at_host(vec![(0, Report::Saw(world.host_deck.view()))]);
        world.at_guest(vec![(world.guest_now(), Report::Saw(world.guest_deck.view()))]);
        world
    }

    /// The guest's clock.
    pub const fn guest_now(&self) -> u64 {
        self.now + self.ahead
    }

    /// The Pod's timeline, as the host has it.
    pub fn timeline(&self) -> Timeline {
        self.host.session().timeline()
    }

    /// Where the host's player really is, minus where the timeline is, in milliseconds.
    pub fn host_error_ms(&self) -> i64 {
        error_ms(&self.host_deck, self.now, self.now, &self.timeline())
    }

    /// The same for the guest's player.
    pub fn guest_error_ms(&self) -> i64 {
        error_ms(&self.guest_deck, self.guest_now(), self.now, &self.timeline())
    }

    /// Where the host's player really is, minus where the guest's is, in milliseconds.
    pub fn apart_ms(&self) -> i64 {
        let host = self.host_deck.position_us(self.now);
        let guest = self.guest_deck.position_us(self.guest_now());
        (host - guest) / 1000
    }

    /// True when both players have this item in them.
    pub fn both_on(&self, item: ItemId) -> bool {
        self.host_deck.on() == Some(On::Item(item)) && self.guest_deck.on() == Some(On::Item(item))
    }

    /// Let time pass and note how far apart the two players are, every `every_ms`.
    pub fn watch(&mut self, ms: u64, every_ms: u64) -> Vec<i64> {
        let mut apart = Vec::new();
        let mut passed = 0;
        while passed < ms {
            self.run(every_ms);
            passed += every_ms;
            apart.push(self.apart_ms());
        }
        apart
    }

    // -----------------------------------------------------------------------------------------
    // What people do
    // -----------------------------------------------------------------------------------------

    /// The guest dials with an invitation and is let in. Runs until it has the Pod's state.
    pub fn join(&mut self) {
        self.dial(Some(Proof([3; 32])));
        for _ in 0..100 {
            if self.guest.session().queue().is_some() {
                return;
            }
            self.run(50);
        }
        panic!("the guest did not get in: {:?}", self.guest.session().stage());
    }

    /// The guest's transport has a connection to the host.
    pub fn dial(&mut self, proof: Option<Proof>) {
        self.connection += 1;
        self.host_open = true;
        self.guest_open = true;
        self.admitted = false;
        self.asking = false;
        self.last_down = 0;
        self.last_up = 0;
        let effects = self.guest.connected(self.guest_now(), proof);
        self.guest_effects(effects);
    }

    /// The network between the two goes away. Both ends notice at once.
    pub fn cut(&mut self) {
        self.wire.clear();
        let was_admitted = std::mem::take(&mut self.admitted);
        let (host_open, guest_open) = (self.host_open, self.guest_open);
        self.host_open = false;
        self.guest_open = false;
        if host_open {
            self.host_lost(was_admitted);
        }
        if guest_open {
            let effects = self.guest.link_lost(self.guest_now());
            self.guest_effects(effects);
        }
    }

    /// The host says yes or no to the join that is waiting.
    pub fn answer(&mut self, admit: bool) {
        let (door, effects) = self.host.answer(self.now, admit);
        self.asking = false;
        if let Some(door) = door {
            self.door(door);
        }
        self.host_effects(effects);
    }

    /// The host does something in Orca.
    pub fn host_act(&mut self, action: Action) -> Result<Outcome, RejectReason> {
        let (result, effects) = self.host.act(self.now, action);
        self.host_effects(effects);
        result
    }

    /// The guest does something in Orca. The answer turns up in `answers`.
    pub fn guest_act(&mut self, action: Action) -> OpId {
        let op = OpId::random();
        let effects = self.guest.intend(self.guest_now(), op, action);
        self.guest_effects(effects);
        op
    }

    /// The host adds tracks to the end of the queue.
    pub fn add(&mut self, items: &[(ItemId, u32)]) {
        let items = items
            .iter()
            .map(|(id, duration_ms)| NewItem {
                id: *id,
                track: track("A track", *duration_ms),
                note: None,
            })
            .collect();
        let result = self.host_act(Action::Add { items, place: Place::End });
        assert_eq!(result, Ok(Outcome::Applied));
    }

    /// Hand the host's side what its player let out.
    pub fn at_host(&mut self, reports: Vec<(u64, Report)>) {
        for (_, report) in reports {
            let effects = match report {
                Report::Saw(view) => self.host.saw(self.now, observed(view)),
                Report::Done { id, done } => {
                    self.host.done(self.now, id, answer(done, self.host_deck.on()))
                }
            };
            self.host_effects(effects);
        }
    }

    /// Hand the guest's side what its player let out.
    pub fn at_guest(&mut self, reports: Vec<(u64, Report)>) {
        for (_, report) in reports {
            let now = self.guest_now();
            let effects = match report {
                Report::Saw(view) => self.guest.saw(now, observed(view)),
                Report::Done { id, done } => {
                    self.guest.done(now, id, answer(done, self.guest_deck.on()))
                }
            };
            self.guest_effects(effects);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Time
    // -----------------------------------------------------------------------------------------

    /// Let `ms` milliseconds pass.
    pub fn run(&mut self, ms: u64) {
        let until = self.now + ms * 1000;
        let mut stuck = 0;
        while let Some(next) = self.next_at().filter(|next| *next <= until) {
            if next <= self.now {
                stuck += 1;
                assert!(stuck < 200, "something is due at {} and never gets done", self.now);
            } else {
                stuck = 0;
            }
            self.now = self.now.max(next);
            self.step();
        }
        self.now = until;
    }

    fn host_timer(&self) -> Option<u64> {
        self.host.deadline().map(|at| at + self.late(at))
    }

    fn guest_timer(&self) -> Option<u64> {
        self.guest.deadline().map(|at| at.saturating_sub(self.ahead)).map(|at| at + self.late(at))
    }

    fn next_at(&self) -> Option<u64> {
        [
            self.wire.iter().map(|sent| sent.at).min(),
            self.host_timer(),
            self.guest_timer(),
            self.host_deck.next_at(),
            self.guest_deck.next_at().map(|at| at.saturating_sub(self.ahead)),
            self.redial_at,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn step(&mut self) {
        loop {
            let due = self
                .wire
                .iter()
                .enumerate()
                .filter(|(_, sent)| sent.at <= self.now)
                .min_by_key(|(_, sent)| (sent.at, sent.order))
                .map(|(index, _)| index);
            let Some(index) = due else {
                break;
            };
            let sent = self.wire.remove(index);
            if sent.connection == self.connection {
                self.arrive(sent.what);
            }
        }
        let reports = self.host_deck.advance(self.now);
        self.at_host(reports);
        let reports = self.guest_deck.advance(self.guest_now());
        self.at_guest(reports);
        if self.host_timer().is_some_and(|at| at <= self.now) {
            let effects = self.host.tick(self.now);
            self.host_effects(effects);
        }
        if self.guest_timer().is_some_and(|at| at <= self.now) {
            let effects = self.guest.tick(self.guest_now());
            self.guest_effects(effects);
        }
        if self.redial_at.is_some_and(|at| at <= self.now) {
            self.redial_at = None;
            self.dial(None);
        }
    }

    /// How late the timer set for `at` fires. The same timer is always as late.
    fn late(&self, at: u64) -> u64 {
        if self.late_us == 0 {
            return 0;
        }
        let mut mixed = at ^ 0xD6E8_FEB8_6659_FD93;
        mixed = (mixed ^ (mixed >> 32)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        mixed ^= mixed >> 29;
        mixed % (self.late_us + 1)
    }

    fn roll(&mut self, most: u64) -> u64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        if most == 0 { 0 } else { self.dice % (most + 1) }
    }

    // -----------------------------------------------------------------------------------------
    // The link
    // -----------------------------------------------------------------------------------------

    fn push(&mut self, at: u64, what: Wire) {
        self.order += 1;
        self.wire.push(Sent { at, order: self.order, connection: self.connection, what });
    }

    /// A stream keeps its order: nothing arrives before what was sent ahead of it.
    fn down_at(&mut self) -> u64 {
        let jitter = self.roll(self.link.jitter_us);
        let at = (self.now + self.link.down_us + jitter).max(self.last_down);
        self.last_down = at;
        at
    }

    fn up_at(&mut self) -> u64 {
        let jitter = self.roll(self.link.jitter_us);
        let at = (self.now + self.link.up_us + jitter).max(self.last_up);
        self.last_up = at;
        at
    }

    fn down(&mut self, message: HostMessage) {
        if !self.host_open {
            return;
        }
        let bytes = frame::encode(&message, MAX_FRAME_HOST).expect("the host sends valid frames");
        if self.lose_events > 0 && matches!(message, HostMessage::Event(_)) {
            self.lose_events -= 1;
            return;
        }
        self.sent_down.push(message);
        let at = self.down_at();
        self.push(at, Wire::Down(bytes));
    }

    fn up(&mut self, message: GuestMessage) {
        if !self.guest_open {
            return;
        }
        let limit = if matches!(message, GuestMessage::Hello(_)) {
            MAX_FRAME_UNADMITTED
        } else {
            MAX_FRAME_GUEST
        };
        let bytes = frame::encode(&message, limit).expect("the guest sends valid frames");
        self.sent_up.push(message);
        let at = self.up_at();
        self.push(at, Wire::Up(bytes));
    }

    fn arrive(&mut self, what: Wire) {
        match what {
            Wire::Down(bytes) => {
                if !self.guest_open {
                    return;
                }
                let mut message: HostMessage =
                    frame::decode(&bytes[HEADER_LEN..]).expect("what the host sent reads back");
                if self.hide_voice_timing
                    && let HostMessage::Status(status) = &mut message
                {
                    status.singer_lead_ms = None;
                }
                let effects = self.guest.receive(self.guest_now(), message);
                self.guest_effects(effects);
            }
            Wire::Up(bytes) => {
                if !self.host_open {
                    return;
                }
                let mut message: GuestMessage =
                    frame::decode(&bytes[HEADER_LEN..]).expect("what the guest sent reads back");
                if self.admitted {
                    if self.hide_voice_timing
                        && let GuestMessage::Status(status) = &mut message
                    {
                        status.error_ms = None;
                    }
                    let effects = self.host.receive(self.now, ParticipantId::GUEST, message);
                    self.host_effects(effects);
                } else if let GuestMessage::Hello(hello) = message {
                    self.knock(&hello);
                }
            }
            Wire::Ping(bytes) => {
                // The host's transport answers a ping by itself, with the time it came in.
                if self.host_open
                    && self.admitted
                    && let Ok(ClockPacket::Ping(ping)) = ClockPacket::decode(&bytes)
                {
                    let pong = ping.answer(self.now, self.now).encode();
                    let jitter = self.roll(self.link.jitter_us);
                    let at = self.now + self.link.down_us + jitter;
                    self.push(at, Wire::Pong(pong));
                }
            }
            Wire::Pong(mut bytes) => {
                if self.guest_open {
                    if self.exact_clock {
                        // Center the simulated answer on the known host midpoint. This keeps
                        // the real delivery schedule and all but at most 1 us of measured RTT.
                        let Ok(ClockPacket::Pong(mut pong)) = ClockPacket::decode(&bytes) else {
                            panic!("expected a clock reply")
                        };
                        let sent = pong.t0 - self.ahead;
                        pong.t1 = u64::midpoint(sent, self.now);
                        pong.t2 = self.now - (pong.t1 - sent);
                        bytes = pong.encode();
                    }
                    let effects = self.guest.datagram(self.guest_now(), &bytes);
                    self.guest_effects(effects);
                }
            }
            Wire::DownClosed => {
                if std::mem::take(&mut self.guest_open) {
                    let effects = self.guest.link_lost(self.guest_now());
                    self.guest_effects(effects);
                }
            }
            Wire::UpClosed => {
                if std::mem::take(&mut self.host_open) {
                    let was_admitted = std::mem::take(&mut self.admitted);
                    self.host_lost(was_admitted);
                }
            }
        }
    }

    fn host_lost(&mut self, was_admitted: bool) {
        if was_admitted {
            let effects = self.host.link_lost(self.now, ParticipantId::GUEST);
            self.host_effects(effects);
        } else if std::mem::take(&mut self.asking) {
            self.host.knock_gone();
        }
    }

    fn knock(&mut self, hello: &Hello) {
        let (door, effects) = self.host.knock(self.now, KEY, hello);
        self.door(door);
        self.host_effects(effects);
        if door == Door::Proof {
            let (door, effects) = self.host.proof(self.now, KEY, hello, self.proven);
            self.door(door);
            self.host_effects(effects);
        }
    }

    fn door(&mut self, door: Door) {
        match door {
            Door::Refuse(reason) => self.refuse(reason),
            Door::Open => self.admitted = true,
            Door::Proof => {}
            Door::Ask { wait_ms } => {
                self.asking = true;
                self.down(HostMessage::Pending(Pending { wait_ms }));
            }
        }
    }

    fn refuse(&mut self, reason: RefuseReason) {
        self.asking = false;
        self.down(HostMessage::Refused(Refused { reason }));
        self.host_hangs_up();
    }

    fn host_hangs_up(&mut self) {
        if std::mem::take(&mut self.host_open) {
            self.admitted = false;
            let at = self.down_at();
            self.push(at, Wire::DownClosed);
        }
    }

    fn guest_hangs_up(&mut self) {
        if std::mem::take(&mut self.guest_open) {
            let at = self.up_at();
            self.push(at, Wire::UpClosed);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Carrying out what the sides ask for
    // -----------------------------------------------------------------------------------------

    /// Carry out what the host's side asked for.
    pub fn host_effects(&mut self, effects: Vec<HostEffect>) {
        for effect in effects {
            match effect {
                HostEffect::Session(HostOutput::Send(_, message)) => self.down(message),
                HostEffect::Session(HostOutput::Close(_, _)) => self.host_hangs_up(),
                HostEffect::Session(HostOutput::Refuse(reason)) => {
                    self.host_log.push(HostOutput::Refuse(reason));
                    self.refuse(reason);
                }
                HostEffect::Session(other) => self.host_log.push(other),
                HostEffect::Player(Order::Do { id, command }) => {
                    self.host_deck.command(self.now, id, command);
                }
                HostEffect::Player(Order::Abandon { .. }) => self.abandoned += 1,
            }
        }
        // The catalog answers at once in this world.
        let new: Vec<ItemId> = self
            .host
            .session()
            .queue()
            .line()
            .map(|item| item.id)
            .filter(|item| !self.host_known.contains(item))
            .collect();
        for item in new {
            self.host_known.insert(item);
            let playable =
                if self.host_cannot.contains(&item) { Playable::No } else { Playable::Yes };
            let effects = self.host.set_playable(self.now, item, playable);
            self.host_effects(effects);
        }
    }

    /// Carry out what the guest's side asked for.
    pub fn guest_effects(&mut self, effects: Vec<GuestEffect>) {
        for effect in effects {
            match effect {
                GuestEffect::Session(GuestOutput::Send(message)) => self.up(message),
                GuestEffect::Session(GuestOutput::Datagram(bytes)) => {
                    if self.guest_open {
                        let jitter = self.roll(self.link.jitter_us);
                        let at = self.now + self.link.up_us + jitter;
                        self.push(at, Wire::Ping(bytes));
                    }
                }
                GuestEffect::Session(GuestOutput::Close(_)) => self.guest_hangs_up(),
                GuestEffect::Session(GuestOutput::Redial) => {
                    self.guest_open = false;
                    self.redial_at = self.redial_ms.map(|ms| self.now + ms * 1000);
                    self.guest_log.push(GuestOutput::Redial);
                }
                GuestEffect::Session(GuestOutput::Answered { op, outcome, reason }) => {
                    self.answers.push((op, outcome, reason));
                }
                GuestEffect::Session(other) => self.guest_log.push(other),
                GuestEffect::Player(Order::Do { id, command }) => {
                    self.guest_deck.command(self.guest_now(), id, command);
                }
                GuestEffect::Player(Order::Abandon { .. }) => self.abandoned += 1,
            }
        }
        let new: Vec<ItemId> = self
            .guest
            .session()
            .queue()
            .map(|queue| {
                queue
                    .line()
                    .map(|item| item.id)
                    .filter(|item| !self.guest_known.contains(item))
                    .collect()
            })
            .unwrap_or_default();
        for item in new {
            self.guest_known.insert(item);
            let playable =
                if self.guest_cannot.contains(&item) { Playable::No } else { Playable::Yes };
            let effects = self.guest.set_playable(self.guest_now(), item, playable);
            self.guest_effects(effects);
        }
    }
}

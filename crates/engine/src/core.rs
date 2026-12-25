// <wtl> project: orca | file: crates/engine/src/core.rs | author: watchthelight </wtl>
//! What the host's loop and the guest's loop have in common: the clock, the player, the catalog
//! and what is published for the interface.

use std::{collections::VecDeque, sync::Arc, time::Duration};

use orca_players::{Observation, Player};
use orca_protocol::{
    Capability, FollowMode, ItemId, LoadFailure, Participant, ParticipantId, PeerStatus, PerPeer,
    Permissions, PictureBytes, PlayerState, PodId, Profile, Readiness, Timeline,
};
use orca_queue::Queue;
use orca_session::{Answer, Command as PlayerCommand, FollowStatus, Order};
use orca_sync::Tuning;
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{Instant, sleep_until, timeout},
};

use crate::{
    clock::Clock,
    command::{Command, Refusal},
    deck::{Deck, Work},
    event::{Local, Reply, Request, Sink},
    library::Library,
    view::{
        AskingView, ClockView, FollowView, Happening, HistoryEntry, InvitationView, ItemView,
        OfferOutcome, Over, PathView, PictureView, PingView, PlaybackView, PlayerView, PodState,
        PodView, QueueView, Role, SeatStatus, Showing, Stage, Telemetry,
    },
    wire::Farewell,
};

/// Lines of the inspector's history that are kept.
const HISTORY: usize = 64;
/// How long the last frames of closed links get to arrive when the Pod ends.
const FAREWELL: Duration = Duration::from_millis(2500);

/// What reaches a loop from this machine and from the interface.
#[derive(Debug)]
pub(crate) struct Inbox {
    pub(crate) requests: mpsc::UnboundedReceiver<Request>,
    pub(crate) local: mpsc::UnboundedReceiver<Local>,
}

/// What a loop knows about the Pod when it publishes.
pub(crate) struct Facts<'a> {
    pub(crate) stage: Stage,
    pub(crate) over: Option<Over>,
    pub(crate) pod: Option<PodId>,
    pub(crate) host: Option<Participant>,
    /// The guests, in the order of their seats.
    pub(crate) guests: Vec<Participant>,
    /// The seat this side holds.
    pub(crate) you: ParticipantId,
    pub(crate) invitation: Option<InvitationView>,
    pub(crate) asking: Option<AskingView>,
    pub(crate) match_number: Option<u16>,
    pub(crate) away_until_ms: Option<u64>,
    pub(crate) permissions: Permissions,
    pub(crate) confirm_everyone: bool,
    pub(crate) reactions: bool,
    pub(crate) chat_on: bool,
    pub(crate) chat: Vec<orca_session::ChatLine>,
    /// Whose player plays an advertisement now (minor 6).
    pub(crate) adverts: Vec<ParticipantId>,
    /// Whether the track can start without the side whose advertisement it waits for (host).
    pub(crate) can_start_without: bool,
    /// Whether this side can ask who has a track (minor 7), and what its question came to.
    pub(crate) can_ask: bool,
    /// Whether this side can ask for the queue to be balanced (minor 9).
    pub(crate) can_balance: bool,
    pub(crate) voices: Option<orca_protocol::Voices>,
    pub(crate) voice_delay_ms: u16,
    pub(crate) voice_synced: Option<bool>,
    pub(crate) voice_complete: bool,
    pub(crate) who_has: Option<crate::asked::WhoHas>,
    /// Handing the Pod to a guest (minor 8).
    pub(crate) can_offer: crate::view::CanOffer,
    pub(crate) can_host: bool,
    pub(crate) offer: Option<ParticipantId>,
    pub(crate) pictures: Vec<PictureView>,
    pub(crate) queue: Option<&'a Queue>,
    /// Changes of this side that `queue` shows without the host's answer.
    pub(crate) unanswered: usize,
    /// The queue revision of the last `reordered` event and who caused it.
    pub(crate) reordered: Option<(u64, ParticipantId)>,
    pub(crate) timeline: Timeline,
    pub(crate) position_ms: u32,
    pub(crate) readiness: PerPeer<Readiness>,
    pub(crate) failure: Option<LoadFailure>,
    pub(crate) status: FollowStatus,
}

/// What a loop reads for the inspector.
pub(crate) struct Numbers {
    pub(crate) expected_ms: u32,
    pub(crate) protocol_minor: Option<u16>,
    pub(crate) path: Option<PathView>,
    pub(crate) clock: Option<ClockView>,
    pub(crate) utc_checked: bool,
    pub(crate) pings: Option<PingView>,
    pub(crate) status: FollowStatus,
    pub(crate) theirs: Option<PeerStatus>,
    pub(crate) others: Vec<SeatStatus>,
    pub(crate) unknown_messages: u64,
    pub(crate) refetches: u64,
    pub(crate) relay_ignored: bool,
}

/// The part of an engine that is the same on both sides.
pub(crate) struct Core {
    pub(crate) clock: Clock,
    pub(crate) role: Role,
    pub(crate) profile: Profile,
    pub(crate) library: Library,
    pub(crate) tuning: Tuning,
    /// What the Pod was last told that this side's player can do.
    pub(crate) told_caps: Vec<Capability>,
    /// Whether this side's player plays an advertisement, and what the Pod was last told of it.
    /// Nothing, after a way into a Pod or with another host.
    pub(crate) advert: bool,
    pub(crate) told_advert: Option<bool>,
    player: Arc<dyn Player>,
    deck: Deck,
    sink: Sink,
    view: watch::Sender<PodView>,
    telemetry: watch::Sender<Telemetry>,
    history: VecDeque<HistoryEntry>,
    observation: Observation,
    volume: Option<f32>,
    /// The listener holds the player muted on this computer.
    muted: bool,
    farewells: Vec<JoinHandle<()>>,
    /// The last time a loop saw. Time never goes back for the session.
    last: u64,
    lines: u64,
    /// How the last offer of the Pod came out (minor 8). Kept across a change of role.
    offer_past: Option<crate::view::OfferPast>,
}

/// The two channels of one engine and what the tasks send into.
pub(crate) fn channels() -> (Sink, mpsc::UnboundedSender<Request>, Inbox) {
    let (local_tx, local) = mpsc::unbounded_channel();
    let (requests_tx, requests) = mpsc::unbounded_channel();
    let sink: Sink = Arc::new(move |event| {
        // Nobody listens once the loop has ended.
        let _ = local_tx.send(event);
    });
    (sink, requests_tx, Inbox { requests, local })
}

impl Core {
    /// Starts the tasks around the player. `profile.caps` is what the player can do right now.
    pub(crate) fn start(
        role: Role,
        profile: Profile,
        player: Arc<dyn Player>,
        library: Library,
        tuning: Tuning,
        sink: Sink,
    ) -> (Self, watch::Receiver<PodView>, watch::Receiver<Telemetry>) {
        let clock = Clock::start();
        let deck = Deck::start(Arc::clone(&player), clock, Arc::clone(&sink));
        let (view, view_rx) = watch::channel(PodView::empty(role, profile.provider));
        let status = FollowStatus {
            follow: FollowMode::Following,
            player: PlayerState::Absent,
            generation: 0,
            position: None,
            error_ms: None,
            lock: orca_protocol::LockState::Idle,
            corrections: 0,
            last_correction: None,
            limited: false,
            preview: false,
            parked: false,
            play_latency_ms: 0,
            seek_lead_ms: 0,
            load_ms: None,
        };
        let (telemetry, telemetry_rx) = watch::channel(Telemetry {
            now_ms: 0,
            expected_ms: 0,
            role,
            protocol_major: orca_protocol::MAJOR,
            protocol_minor: None,
            path: None,
            clock: None,
            utc_checked: false,
            pings: None,
            mine: FollowView::of(&status, 0),
            theirs: None,
            others: Vec::new(),
            tuning,
            unknown_messages: 0,
            refetches: 0,
            relay_ignored: false,
            history: Vec::new(),
        });
        let core = Self {
            clock,
            role,
            library,
            tuning,
            // The profile went to the Pod as it is: in the host's configuration or in `hello`.
            told_caps: profile.caps.clone(),
            advert: false,
            told_advert: None,
            profile,
            observation: player.observe(),
            muted: player.muted(),
            player,
            deck,
            sink,
            view,
            telemetry,
            history: VecDeque::new(),
            volume: None,
            farewells: Vec::new(),
            last: 0,
            lines: 0,
            offer_past: None,
        };
        core.read_volume();
        (core, view_rx, telemetry_rx)
    }

    /// An offer of the Pod came out: the interface is told once.
    pub(crate) fn offer_ended(&mut self, name: String, yours: bool, outcome: OfferOutcome) {
        let n = self.offer_past.as_ref().map_or(0, |past| past.n) + 1;
        self.offer_past = Some(crate::view::OfferPast { n, name, yours, outcome });
    }

    /// This side holds another role in the same Pod from now on: its player, its catalog and
    /// what it publishes stay.
    pub(crate) fn become_role(&mut self, role: Role) {
        self.role = role;
        self.told_advert = None;
        self.library.set_paced(role == Role::Guest);
    }

    /// The time now. It never goes back.
    pub(crate) fn now(&mut self) -> u64 {
        self.last = self.clock.micros().max(self.last);
        self.last
    }

    /// A time a task read on the same clock a moment ago, moved up to the last time the session
    /// has seen when it lies before that.
    pub(crate) fn not_before(&mut self, at: u64) -> u64 {
        self.last = at.max(self.last);
        self.last
    }

    /// A number for the next link.
    pub(crate) fn line_id(&mut self) -> u64 {
        self.lines += 1;
        self.lines
    }

    /// Writes a line into the inspector's history.
    pub(crate) fn note(&mut self, what: Happening) {
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(HistoryEntry { at_ms: self.last / 1000, what });
    }

    /// Carries out what the follower wants of the player.
    pub(crate) fn order(&mut self, order: Order) {
        match order {
            Order::Do { id, command } => match command {
                PlayerCommand::Load { item, start_ms } => {
                    match self.library.request(item, start_ms) {
                        Some(request) => self.deck.give(id, Work::Load(request)),
                        // Nothing is known that the player could load. The answer goes the way
                        // every answer goes, so the session sees it after this call returns.
                        None => (self.sink)(Local::Done {
                            id,
                            answer: Answer::LoadFailed(LoadFailure::Unavailable),
                        }),
                    }
                }
                PlayerCommand::Play => self.deck.give(id, Work::Play),
                PlayerCommand::Pause => self.deck.give(id, Work::Pause),
                PlayerCommand::Seek { position_ms } => self.deck.give(id, Work::Seek(position_ms)),
            },
            Order::Abandon { id } => {
                self.deck.abandon(id);
                self.note(Happening::Abandoned);
            }
        }
    }

    /// The player published.
    pub(crate) fn saw(&mut self, observation: Observation) {
        let appeared = self.observation.state == PlayerState::Absent
            && observation.state != PlayerState::Absent;
        self.observation = observation;
        if appeared {
            self.read_volume();
        }
        self.profile.caps = self.player.capabilities();
    }

    /// The profile to tell the Pod, when the player can do something else than the Pod was last
    /// told. Each state of the player is told once: a Pod that says no is not asked again.
    pub(crate) fn untold_caps(&mut self) -> Option<Profile> {
        if self.told_caps == self.profile.caps {
            return None;
        }
        self.told_caps.clone_from(&self.profile.caps);
        Some(self.profile.clone())
    }

    /// This side's profile with a new name, kept, for the `profile` intent. Refused when the
    /// name breaks the rules (orca_protocol's profile validation), and nothing is kept then.
    pub(crate) fn rename(&mut self, name: &str) -> Result<Profile, Refusal> {
        let mut profile = self.profile.clone();
        profile.name = name.trim().to_owned();
        orca_protocol::Validate::validate(&profile)
            .map_err(|invalid| Refusal::Invalid { what: invalid.to_string() })?;
        self.profile.clone_from(&profile);
        Ok(profile)
    }

    /// The player's volume was read.
    pub(crate) fn heard(&mut self, volume: Option<f32>) {
        self.volume = volume;
    }

    /// Whether the player is held muted, as the player said after a mute or unmute.
    pub(crate) fn heard_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    fn read_volume(&self) {
        let (player, sink) = (Arc::clone(&self.player), Arc::clone(&self.sink));
        tokio::spawn(async move {
            sink(Local::Volume(player.volume().await));
        });
    }

    /// The requests both sides carry out the same way. Gives back what is left to the role.
    pub(crate) fn shared(&mut self, command: Command, reply: Reply) -> Option<(Command, Reply)> {
        match command {
            Command::Volume { level } => {
                let (player, sink) = (Arc::clone(&self.player), Arc::clone(&self.sink));
                tokio::spawn(async move {
                    let result = player.set_volume(level).await;
                    let _ = reply
                        .send(result.map_err(|error| Refusal::Player { what: error.to_string() }));
                    sink(Local::Volume(player.volume().await));
                });
                None
            }
            Command::Mute { muted } => {
                let (player, sink) = (Arc::clone(&self.player), Arc::clone(&self.sink));
                tokio::spawn(async move {
                    let result = player.set_muted(muted).await;
                    let _ = reply
                        .send(result.map_err(|error| Refusal::Player { what: error.to_string() }));
                    sink(Local::Muted(player.muted()));
                });
                None
            }
            Command::AcceptAlternative { item } => {
                let _ = reply.send(self.library.accept(item));
                None
            }
            Command::Attach { item, link } => {
                self.library.attach(item, link, reply);
                None
            }
            other => Some((other, reply)),
        }
    }

    /// A link was closed. Its last frames get time to arrive before the endpoint goes.
    pub(crate) fn farewell(&mut self, farewell: Farewell) {
        self.farewells.retain(|task| !task.is_finished());
        self.farewells.push(tokio::spawn(farewell.delivered()));
    }

    /// Waits for the last frames of every closed link, for a limited time.
    pub(crate) async fn farewells(&mut self) {
        let tasks = std::mem::take(&mut self.farewells);
        let all = async {
            for task in tasks {
                let _ = task.await;
            }
        };
        let _ = timeout(FAREWELL, all).await;
    }

    /// Ends the tasks around the player.
    pub(crate) async fn shutdown(self) {
        // The listener's mute was for this Pod: the player is not left silent after it.
        if self.player.muted() {
            let _ = self.player.set_muted(false).await;
        }
        self.deck.shutdown().await;
    }

    fn item(&self, item: &orca_protocol::QueueItem) -> ItemView {
        ItemView {
            id: item.id,
            added_by: item.added_by,
            track: item.track.clone(),
            availability: item.availability,
            mine: self.library.mine(item.id),
            note: item.note.clone(),
            reactions: item.reactions.clone(),
        }
    }

    fn queue(
        &self,
        queue: &Queue,
        unanswered: usize,
        reordered: Option<(u64, ParticipantId)>,
    ) -> QueueView {
        QueueView {
            // Said only of the revision that the reorder made.
            reordered_by: reordered.filter(|(rev, _)| *rev == queue.rev()).map(|(_, who)| who),
            unanswered: u32::try_from(unanswered).unwrap_or(u32::MAX),
            rev: queue.rev(),
            repeat: queue.repeat(),
            history: queue.history().map(|item| self.item(item)).collect(),
            current: queue.current().map(|item| self.item(item)),
            upcoming: queue.upcoming().map(|item| self.item(item)).collect(),
            upcoming_ms: queue.upcoming_ms(),
        }
    }

    /// Publishes the Pod for the interface when something about it changed, or when `again`
    /// asks for the position to be published anew.
    pub(crate) fn publish(&mut self, facts: Facts<'_>, again: bool) {
        let current = facts.queue.and_then(Queue::current);
        let state = PodState {
            role: self.role,
            stage: facts.stage,
            over: facts.over,
            pod: facts.pod,
            host: facts.host,
            guests: facts.guests,
            you: facts.you,
            invitation: facts.invitation,
            asking: facts.asking,
            match_number: facts.match_number,
            away_until_ms: facts.away_until_ms,
            permissions: facts.permissions,
            confirm_everyone: facts.confirm_everyone,
            reactions: facts.reactions,
            chat_on: facts.chat_on,
            chat: facts.chat,
            adverts: facts.adverts,
            can_start_without: facts.can_start_without,
            can_ask: facts.can_ask,
            can_balance: facts.can_balance,
            voice_delay_ms: facts.voice_delay_ms,
            voice_synced: facts.voice_synced,
            voice_complete: facts.voice_complete,
            voice_error_ms: facts
                .voices
                .as_ref()
                .filter(|v| v.seats.iter().any(|s| s.who == facts.you))
                .and(facts.status.error_ms),
            voices: facts.voices,
            who_has: facts.who_has,
            can_offer: facts.can_offer,
            can_host: facts.can_host,
            offer: facts.offer,
            offer_past: self.offer_past.clone(),
            pictures: facts.pictures,
            queue: facts
                .queue
                .map(|queue| self.queue(queue, facts.unanswered, facts.reordered))
                .unwrap_or_default(),
            playback: PlaybackView {
                timeline: facts.timeline,
                duration_ms: current.map_or(0, |item| item.track.duration_ms),
                readiness: facts.readiness,
                failure: facts.failure,
            },
            player: PlayerView {
                provider: self.profile.provider,
                state: facts.status.player,
                caps: self.profile.caps.clone(),
                follow: facts.status.follow,
                preview: facts.status.preview,
                parked: facts.status.parked,
                volume: self.volume,
                muted: self.muted,
                showing: self.observation.track.as_ref().map(|track| Showing {
                    title: track.title.clone(),
                    artists: track.artists.clone(),
                }),
            },
        };
        let (now_ms, position_ms) = (self.last / 1000, facts.position_ms);
        self.view.send_if_modified(|view| {
            if !again && view.state == state {
                return false;
            }
            *view = PodView { now_ms, position_ms, state };
            true
        });
    }

    /// Publishes the inspector's numbers.
    pub(crate) fn measure(&mut self, numbers: Numbers) {
        self.telemetry.send_replace(Telemetry {
            now_ms: self.last / 1000,
            expected_ms: numbers.expected_ms,
            role: self.role,
            protocol_major: orca_protocol::MAJOR,
            protocol_minor: numbers.protocol_minor,
            path: numbers.path,
            clock: numbers.clock,
            utc_checked: numbers.utc_checked,
            pings: numbers.pings,
            mine: FollowView::of(&numbers.status, self.last),
            theirs: numbers.theirs,
            others: numbers.others,
            tuning: self.tuning,
            unknown_messages: numbers.unknown_messages,
            refetches: numbers.refetches,
            relay_ignored: numbers.relay_ignored,
            history: self.history.iter().copied().collect(),
        });
    }
}

/// Sleeps until `wake`, and for good without one.
pub(crate) async fn until(wake: Option<Instant>) {
    match wake {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// The id of the item at the mark, for requests that are about it.
pub(crate) fn current(queue: Option<&Queue>) -> Result<ItemId, Refusal> {
    queue.and_then(Queue::current).map(|item| item.id).ok_or(Refusal::NothingCurrent)
}

/// The bytes of a picture as the interface gave them, checked against the protocol rules.
pub(crate) fn picture(image: Option<Vec<u8>>) -> Result<Option<PictureBytes>, Refusal> {
    image
        .map(PictureBytes::new)
        .transpose()
        .map_err(|invalid| Refusal::Invalid { what: invalid.to_string() })
}

/// The list the interface shows: the host's picture, then the guests' in the order of their
/// seats, for those that have one.
pub(crate) fn pictures<'a>(
    host: Option<&'a PictureBytes>,
    guests: impl IntoIterator<Item = (ParticipantId, Option<&'a PictureBytes>)>,
) -> Vec<PictureView> {
    std::iter::once((ParticipantId::HOST, host))
        .chain(guests)
        .filter_map(|(of, image)| {
            image.map(|image| PictureView {
                of,
                webp_base64: data_encoding::BASE64.encode(image.as_slice()),
            })
        })
        .collect()
}

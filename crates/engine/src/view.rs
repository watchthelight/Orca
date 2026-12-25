// <wtl> project: orca | file: crates/engine/src/view.rs | author: watchthelight </wtl>
//! What the interface is shown of a Pod.
//!
//! Two things are published. [`PodView`] changes when something about the Pod changes: who is
//! here, the queue, what plays. [`Telemetry`] is read about once a second and holds the numbers
//! of the inspector. Every number in either is counted or measured by the session, the clock
//! filter, the player adapter or the connection. Nothing is made up or smoothed for show.

use orca_protocol::{
    Availability, Avatar, Capability, EndReason, FollowMode, ItemId, LoadFailure, LockState,
    Participant, ParticipantId, PeerStatus, PerPeer, Permissions, PlayerState, PodId, ProviderKind,
    Readiness, RefuseReason, RepeatMode, Timeline, Track,
};
use orca_session::{Finish, FollowStatus};
use orca_sync::{ClockEstimate, ClockStats, Tuning};
use orca_transport::{DialError, PathKind, PathReport};
use serde::Serialize;

/// Which side of the Pod this engine is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The side that created the Pod and decides.
    Host,
    /// The side that joined.
    Guest,
}

/// How far this side is into the Pod.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Guest: finding the host and saying hello.
    Connecting,
    /// Guest: the host has to say yes.
    Waiting,
    /// In the Pod.
    Open,
    /// Guest: the connection dropped and is being made again.
    Away,
    /// The Pod is over for this side.
    Over,
}

/// Why the first connection to the host did not come about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DialFailure {
    /// The invitation's relay failed HTTPS and the other routes failed too.
    NoSharedRelay,
    /// The host could not be found or reached.
    Unreachable,
    /// The host did not answer in time.
    Timeout,
    /// No Pod answers to this code.
    CodeRejected,
    /// The host's endpoint closed the connection at once.
    Refused,
    /// Something on this machine failed.
    Local,
}

impl From<&DialError> for DialFailure {
    fn from(error: &DialError) -> Self {
        match error {
            DialError::NoSharedRelay => Self::NoSharedRelay,
            DialError::Unreachable(_) => Self::Unreachable,
            DialError::Timeout => Self::Timeout,
            DialError::CodeRejected => Self::CodeRejected,
            DialError::Refused => Self::Refused,
            DialError::Local(_) => Self::Local,
        }
    }
}

/// How the Pod ended for this side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Over {
    /// The host ended the Pod, quit, or took the guest out.
    Ended {
        /// Which of these.
        reason: EndReason,
    },
    /// The host did not let the guest in.
    Refused {
        /// Why.
        reason: RefuseReason,
    },
    /// The guest left.
    Left,
    /// The connection dropped and the host could not be reached again in time.
    HostLost,
    /// The host never answered the hello.
    Unanswered,
    /// The other side broke the protocol.
    Violation,
    /// The first connection did not come about.
    Unreachable {
        /// Why.
        reason: DialFailure,
    },
}

impl From<Finish> for Over {
    fn from(finish: Finish) -> Self {
        match finish {
            Finish::Refused(reason) => Self::Refused { reason },
            Finish::Ended(reason) => Self::Ended { reason },
            Finish::Left => Self::Left,
            Finish::HostLost => Self::HostLost,
            Finish::Unanswered => Self::Unanswered,
            Finish::Violation => Self::Violation,
        }
    }
}

/// Something that happened to the invitations without the host asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InviteNotice {
    /// The code's time ran out.
    CodeExpired,
    /// The code was closed after wrong attempts.
    CodeBurned,
    /// Every invitation was closed after failed attempts to get in.
    Revoked,
    /// The link's time ran out.
    LinkExpired,
    /// More connections arrived at once than the Pod takes.
    Busy,
    /// A new invitation could not be made.
    Failed,
}

/// The host's open invitations.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct InvitationView {
    /// The invitation link, while one is open.
    pub link: Option<String>,
    /// The Pod code, while one is open: six symbols without a separator.
    pub code: Option<String>,
    /// When the code stops working, on the engine's clock in milliseconds.
    pub code_until_ms: Option<u64>,
    /// The last thing that happened to the invitations by itself.
    pub notice: Option<InviteNotice>,
}

/// Somebody the host has to say yes or no to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AskingView {
    /// The name they gave.
    pub name: String,
    /// Their avatar.
    pub avatar: Avatar,
    /// Their music service.
    pub provider: ProviderKind,
    /// Four digits that both sides can compare. Computed from the connection, never sent.
    pub match_number: u16,
    /// When the question runs out, on the engine's clock in milliseconds.
    pub until_ms: u64,
}

/// What this side found in its own catalog for a queue item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lookup {
    /// The catalog is still being asked.
    Looking,
    /// This side can play the item.
    Ready,
    /// Another recording was found. It plays once the listener accepts it.
    Offered,
    /// Nothing was found.
    Unavailable,
}

/// Another recording than the one the Pod names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OtherRecording {
    /// Its title.
    pub title: String,
    /// Its artists.
    pub artists: Vec<String>,
    /// What sets it apart, as the catalog says: "Live", "Remastered 2011".
    pub version: Option<String>,
    /// Its length in milliseconds.
    pub duration_ms: u32,
}

/// This side's own knowledge about a queue item. It never crosses the link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Mine {
    /// What the catalog found.
    pub lookup: Lookup,
    /// The listener named the track by hand.
    pub by_hand: bool,
    /// The other recording, when what was found is not the one the Pod names.
    pub other: Option<OtherRecording>,
    /// The address of the cover in this side's catalog.
    pub artwork: Option<String>,
    /// The track's id in this side's catalog, for liking it on the listener's own account.
    pub id: Option<String>,
}

/// One queue item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemView {
    /// Its id.
    pub id: ItemId,
    /// Who added it.
    pub added_by: ParticipantId,
    /// The track as the Pod has it.
    pub track: Track,
    /// Whether each side's service has it, as the Pod has it.
    pub availability: PerPeer<Availability>,
    /// What this side found for it.
    pub mine: Mine,
    /// The note of whoever added it, shown when it starts (minor 4).
    pub note: Option<String>,
    /// Who reacted to it, and how (minor 4).
    pub reactions: Vec<orca_protocol::Reacted>,
}

/// The queue: one line with a mark.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct QueueView {
    /// How many edits the queue has seen.
    pub rev: u64,
    /// The repeat mode.
    pub repeat: RepeatMode,
    /// Items already played, oldest first.
    pub history: Vec<ItemView>,
    /// The item at the mark.
    pub current: Option<ItemView>,
    /// Items still to come, next first.
    pub upcoming: Vec<ItemView>,
    /// The length of everything still to come, in milliseconds.
    pub upcoming_ms: u64,
    /// How many changes this side asked for are drawn into this queue without the host's
    /// answer. At zero the queue is the host's own. A host has none.
    pub unanswered: u32,
    /// Who caused the reorder (a shuffle, a balance) that made this revision, when it is the
    /// last change and this side heard it as an event.
    pub reordered_by: Option<ParticipantId>,
}

/// What the Pod plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PlaybackView {
    /// The Pod's timeline as the host committed it: the current item, what is done with it,
    /// and the position at the anchor. The anchor `at` is host time, which only means
    /// something to the engine. The interface shows `position_ms` of the view instead.
    pub timeline: Timeline,
    /// The length of the current item as the Pod has it, in milliseconds. Zero without one.
    pub duration_ms: u32,
    /// Whether each side's player holds the current item.
    pub readiness: PerPeer<Readiness>,
    /// Why this side's player does not hold the current item, when it does not.
    pub failure: Option<LoadFailure>,
}

/// What this side's player shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Showing {
    /// The title.
    pub title: String,
    /// The artists.
    pub artists: Vec<String>,
}

/// This side's player.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlayerView {
    /// The music service.
    pub provider: ProviderKind,
    /// Its state. `Loading` while a load runs.
    pub state: PlayerState,
    /// What it can do through the interfaces Orca uses.
    pub caps: Vec<Capability>,
    /// Following the Pod, or left to the listener.
    pub follow: FollowMode,
    /// The player holds an excerpt, not the whole track.
    pub preview: bool,
    /// The Pod is past what the player has of the track.
    pub parked: bool,
    /// The player's volume, 0.0 to 1.0, as last read: its own slider, or its mixer level.
    pub volume: Option<f32>,
    /// The listener holds the player muted on this computer. It goes on playing in time.
    pub muted: bool,
    /// The track the player shows.
    pub showing: Option<Showing>,
}

/// One participant's picture, ready to put in an `img` element as
/// `data:image/webp;base64,` followed by `webp_base64`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PictureView {
    /// Whose picture.
    pub of: ParticipantId,
    /// The WebP file in standard base64.
    pub webp_base64: String,
}

/// Everything about the Pod that does not change by time passing alone.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PodState {
    /// Which side this is.
    pub role: Role,
    /// How far this side is into the Pod.
    pub stage: Stage,
    /// How the Pod ended, once it has.
    pub over: Option<Over>,
    /// The Pod's id, once known.
    pub pod: Option<PodId>,
    /// The host.
    pub host: Option<Participant>,
    /// The guests, in the order of their seats: up to seven (docs/decisions/0019-eight-person-pods.md).
    pub guests: Vec<Participant>,
    /// The seat this side holds: the host's, or the one `welcome` gave this guest.
    pub you: ParticipantId,
    /// Host: the open invitations.
    pub invitation: Option<InvitationView>,
    /// Host: somebody waits for a yes or no.
    pub asking: Option<AskingView>,
    /// Guest: four digits to compare with the host while waiting to be let in.
    pub match_number: Option<u16>,
    /// Guest: until when the host keeps the seat while the connection is down, on the engine's
    /// clock in milliseconds.
    pub away_until_ms: Option<u64>,
    /// What the guest may do.
    pub permissions: Permissions,
    /// Host: new guests need approval for both links and codes.
    pub confirm_everyone: bool,
    /// Whether this side may react and add notes: always on the host, and on a guest whose host
    /// speaks protocol minor 4 (Orca 2.1).
    pub reactions: bool,
    /// Whether this side may use the Pod's chat (Orca 2.1.2): the host, or a guest of a host
    /// that speaks minor 5.
    pub chat_on: bool,
    /// The Pod's chat as this side heard it, oldest first (minor 4). In memory only, and gone
    /// with the Pod.
    pub chat: Vec<orca_session::ChatLine>,
    /// Whose player plays an advertisement now, which the Pod waits for (minor 6).
    pub adverts: Vec<ParticipantId>,
    /// Host: `play` starts the track now, without the side whose advertisement it waits for.
    pub can_start_without: bool,
    /// Whether this side can ask who has a track before it is queued (Orca 2.5): the host, or
    /// a guest of a host that speaks minor 7.
    pub can_ask: bool,
    /// Whether this side can ask for the queue to be balanced (Orca 3.0): the host, or a guest
    /// of a host that speaks minor 9.
    pub can_balance: bool,
    pub voices: Option<orca_protocol::Voices>,
    pub voice_delay_ms: u16,
    pub voice_synced: Option<bool>,
    pub voice_complete: bool,
    pub voice_error_ms: Option<i32>,
    /// This side's open question about tracks that are not queued, and the answers so far.
    pub who_has: Option<crate::asked::WhoHas>,
    /// Whether this side can offer the Pod to a guest, and what stands in the way (Orca 2.5.5).
    pub can_offer: CanOffer,
    /// Whether this side could take the Pod over when it is offered: a guest of a host that
    /// speaks minor 8, in a build that can listen for the others.
    pub can_host: bool,
    /// The guest the host offers the Pod to, if any (minor 8).
    pub offer: Option<ParticipantId>,
    /// How the last offer of the Pod came out, for as long as this side is in the Pod.
    pub offer_past: Option<OfferPast>,
    /// The pictures of the people in the Pod, this side's own included. Somebody with no picture
    /// is not in the list.
    pub pictures: Vec<PictureView>,
    /// The queue.
    pub queue: QueueView,
    /// What plays.
    pub playback: PlaybackView,
    /// This side's player.
    pub player: PlayerView,
}

/// The Pod as the interface shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PodView {
    /// The engine's clock when this was made, in milliseconds since the engine started.
    pub now_ms: u64,
    /// Where the Pod's timeline was at `now_ms`, in milliseconds into the current item. While
    /// the Pod plays, the interface carries it forward with its own clock, and the engine
    /// publishes it again every second.
    pub position_ms: u32,
    /// The rest.
    #[serde(flatten)]
    pub state: PodState,
}

impl PodView {
    /// What is published before the engine has looked at anything.
    pub(crate) fn empty(role: Role, provider: ProviderKind) -> Self {
        Self {
            now_ms: 0,
            position_ms: 0,
            state: PodState {
                role,
                stage: match role {
                    Role::Host => Stage::Open,
                    Role::Guest => Stage::Connecting,
                },
                over: None,
                pod: None,
                host: None,
                guests: Vec::new(),
                you: match role {
                    Role::Host => ParticipantId::HOST,
                    Role::Guest => ParticipantId::GUEST,
                },
                invitation: None,
                asking: None,
                match_number: None,
                away_until_ms: None,
                permissions: Permissions::default(),
                confirm_everyone: false,
                reactions: false,
                chat_on: false,
                chat: Vec::new(),
                adverts: Vec::new(),
                can_start_without: false,
                can_ask: false,
                can_balance: false,
                voices: None,
                voice_delay_ms: 0,
                voice_synced: None,
                voice_complete: false,
                voice_error_ms: None,
                who_has: None,
                can_offer: CanOffer::No,
                can_host: false,
                offer: None,
                offer_past: None,
                pictures: Vec::new(),
                queue: QueueView::default(),
                playback: PlaybackView {
                    timeline: Timeline::idle(0, 0),
                    duration_ms: 0,
                    readiness: PerPeer::default(),
                    failure: None,
                },
                player: PlayerView {
                    provider,
                    state: PlayerState::Absent,
                    caps: Vec::new(),
                    follow: FollowMode::Following,
                    preview: false,
                    parked: false,
                    volume: None,
                    muted: false,
                    showing: None,
                },
            },
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Telemetry
// ---------------------------------------------------------------------------------------------

/// The kind of path the link uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PathKindView {
    /// Straight to a public address.
    Direct,
    /// Inside the local network.
    Local,
    /// Through a relay.
    Relayed,
    /// No path.
    Unavailable,
}

/// The link's path, as the connection reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PathView {
    /// The kind of path.
    pub kind: PathKindView,
    /// The connection's own round-trip estimate, in microseconds.
    pub rtt_us: Option<u64>,
}

impl From<PathReport> for PathView {
    fn from(report: PathReport) -> Self {
        let kind = match report.kind {
            PathKind::Direct => PathKindView::Direct,
            PathKind::Local => PathKindView::Local,
            PathKind::Relayed => PathKindView::Relayed,
            PathKind::Unavailable => PathKindView::Unavailable,
        };
        let rtt_us = report.rtt.map(|rtt| u64::try_from(rtt.as_micros()).unwrap_or(u64::MAX));
        Self { kind, rtt_us }
    }
}

/// What the guest believes about the host's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ClockView {
    /// The host's wall clock minus this machine's, in microseconds, from the clock exchange.
    /// Not a playback error.
    pub offset_us: i64,
    /// Half the width of the interval the true offset lies in, in microseconds.
    pub uncertainty_us: u64,
    /// The median round trip over recent exchanges, in microseconds.
    pub rtt_us: u64,
    /// How fast the two clocks move apart, in parts per billion, once it can be told.
    pub drift_ppb: Option<i64>,
    /// The age of the newest exchange in the estimate, in microseconds.
    pub age_us: u64,
    /// The estimate is older than it should be.
    pub stale: bool,
}

impl From<ClockEstimate> for ClockView {
    fn from(estimate: ClockEstimate) -> Self {
        Self {
            offset_us: estimate.offset_us,
            uncertainty_us: estimate.uncertainty_us,
            rtt_us: estimate.rtt_us,
            drift_ppb: estimate.drift_ppb,
            age_us: estimate.age_us,
            stale: estimate.stale,
        }
    }
}

/// Counters and spreads of the guest's clock exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PingView {
    /// Pings sent.
    pub sent: u64,
    /// Answers that became samples.
    pub accepted: u64,
    /// Pings that got no answer in time.
    pub lost: u64,
    /// Answers that were thrown away.
    pub rejected: u64,
    /// How often the estimator started over.
    pub resets: u64,
    /// The smallest round trip in the window, in microseconds.
    pub rtt_min_us: Option<u64>,
    /// The median round trip in the window, in microseconds.
    pub rtt_median_us: Option<u64>,
    /// The largest round trip in the window, in microseconds.
    pub rtt_max_us: Option<u64>,
    /// The newest round trip, in microseconds.
    pub rtt_last_us: Option<u64>,
    /// How much the round trip varies from one exchange to the next, in microseconds.
    pub jitter_us: Option<u64>,
    /// Highest minus lowest accepted clock offset in the window, in microseconds.
    pub offset_span_us: Option<u64>,
}

impl From<ClockStats> for PingView {
    fn from(stats: ClockStats) -> Self {
        Self {
            sent: stats.sent,
            accepted: stats.accepted,
            lost: stats.lost,
            rejected: stats.rejected,
            resets: stats.resets,
            rtt_min_us: stats.rtt_min_us,
            rtt_median_us: stats.rtt_median_us,
            rtt_max_us: stats.rtt_max_us,
            rtt_last_us: stats.rtt_last_us,
            jitter_us: stats.jitter_us,
            offset_span_us: stats.offset_span_us,
        }
    }
}

/// How this side's player follows the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FollowView {
    /// Following the Pod, or left to the listener.
    pub follow: FollowMode,
    /// The player's state.
    pub player: PlayerState,
    /// The generation the numbers are about.
    pub generation: u64,
    /// The position the player last published on the Pod's track, in milliseconds.
    pub position_ms: Option<u32>,
    /// How old that publication is, in milliseconds.
    pub position_age_ms: Option<u64>,
    /// Reported position minus expected position, in milliseconds. Positive is ahead. It
    /// compares what the player reports with the timeline. It is not a measurement of the sound.
    pub error_ms: Option<i32>,
    /// The drift controller's state.
    pub lock: LockState,
    /// Corrections made.
    pub corrections: u32,
    /// How long ago the last correction was made, in milliseconds.
    pub last_correction_ago_ms: Option<u64>,
    /// A correction is wanted but the rate limit holds it back.
    pub limited: bool,
    /// The estimated time between pressing play and the player running, in milliseconds.
    pub play_latency_ms: i32,
    /// How far ahead of the expected position a correction is aimed, in milliseconds.
    pub seek_lead_ms: i32,
    /// How long the last load took, in milliseconds.
    pub load_ms: Option<u32>,
}

impl FollowView {
    /// The numbers of `status`, with ages counted back from `now` in microseconds.
    pub(crate) fn of(status: &FollowStatus, now: u64) -> Self {
        let ago = |at: u64| now.saturating_sub(at) / 1000;
        Self {
            follow: status.follow,
            player: status.player,
            generation: status.generation,
            position_ms: status.position.map(|(ms, _)| ms),
            position_age_ms: status.position.map(|(_, at)| ago(at)),
            error_ms: status.error_ms,
            lock: status.lock,
            corrections: status.corrections,
            last_correction_ago_ms: status.last_correction.map(ago),
            limited: status.limited,
            play_latency_ms: status.play_latency_ms,
            seek_lead_ms: status.seek_lead_ms,
            load_ms: status.load_ms,
        }
    }
}

/// Something that happened to the link, for the inspector's history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Happening {
    /// A connection to the other side is up.
    LinkUp,
    /// The connection dropped.
    LinkDown,
    /// The other side closed the connection.
    LinkClosed,
    /// Guest: dialing the host again.
    Redial,
    /// Guest: a dial failed.
    DialFailed,
    /// The other side broke the protocol.
    Violation,
    /// A message could not be sent because it broke a rule or a size limit.
    Unsendable,
    /// The other side stopped reading and the connection was given up.
    Clogged,
    /// A command for the player took too long and was given up.
    Abandoned,
    /// Host: somebody was refused at the door.
    Refused,
    /// The Pod went to a new host (minor 8).
    Moved,
}

/// Whether this side can offer the Pod to a guest (minor 8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CanOffer {
    /// Yes.
    Yes,
    /// No: this side is not the host, or nobody else is here.
    #[default]
    No,
    /// Somebody in the Pod runs an Orca before 2.5.5 and would be left behind.
    NeedsUpdate,
    /// This build cannot go on as a guest.
    Unsupported,
}

/// How an offer of the Pod came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferOutcome {
    /// The guest said no.
    Declined,
    /// The guest did not answer in time.
    NoAnswer,
    /// The host took it back.
    Withdrawn,
    /// The guest left or lost the connection.
    Left,
    /// The guest said yes and it could not be done.
    Failed,
    /// The guest said yes and is the host now.
    Moved,
}

impl From<orca_protocol::OfferEnd> for OfferOutcome {
    fn from(end: orca_protocol::OfferEnd) -> Self {
        use orca_protocol::OfferEnd;
        match end {
            OfferEnd::Declined => Self::Declined,
            OfferEnd::NoAnswer => Self::NoAnswer,
            OfferEnd::Withdrawn => Self::Withdrawn,
            OfferEnd::Left => Self::Left,
            OfferEnd::Failed | OfferEnd::Other => Self::Failed,
        }
    }
}

/// The last offer of the Pod and how it came out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OfferPast {
    /// Counts the offers this side saw end, so that the interface tells a new one.
    pub n: u32,
    /// The name of the guest the Pod was offered to.
    pub name: String,
    /// Whether that guest is this side.
    pub yours: bool,
    /// How it came out.
    pub outcome: OfferOutcome,
}

/// One line of the inspector's history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HistoryEntry {
    /// When, on the engine's clock in milliseconds.
    pub at_ms: u64,
    /// What.
    pub what: Happening,
}

/// One guest's last report about itself.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SeatStatus {
    pub who: ParticipantId,
    pub status: PeerStatus,
}

/// The numbers of the inspector, read about once a second.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Telemetry {
    /// The engine's clock when this was read, in milliseconds since the engine started. On the
    /// host that is the age of the Pod, on the guest the time since joining began.
    pub now_ms: u64,
    /// Where the Pod's timeline was at `now_ms`, in milliseconds into the current item: the
    /// position this side's player is expected at.
    pub expected_ms: u32,
    /// Which side this is.
    pub role: Role,
    /// The protocol's major version.
    pub protocol_major: u8,
    /// The minor version both sides speak, once known.
    pub protocol_minor: Option<u16>,
    /// The link's path, while there is a link.
    pub path: Option<PathView>,
    /// Guest: the estimate of the host's clock. The host's clock is the reference and has none.
    pub clock: Option<ClockView>,
    /// Host has a checked UTC reference, or guest corroborated it with a local reading.
    pub utc_checked: bool,
    /// Guest: counters of the clock exchange.
    pub pings: Option<PingView>,
    /// How this side's player follows the timeline.
    pub mine: FollowView,
    /// The other side's last report about itself, as it sent it.
    pub theirs: Option<PeerStatus>,
    /// Host: every guest's last report, by seat. A guest's own Pod holds the host only, in
    /// `theirs`. The interface calls a Pod in sync only when every report says so.
    pub others: Vec<SeatStatus>,
    /// The values this side's follower works with.
    pub tuning: Tuning,
    /// Messages of a kind this build does not know.
    pub unknown_messages: u64,
    /// Guest: how often the whole state was fetched again.
    pub refetches: u64,
    /// Guest: the invitation or the host's address named a relay this build does not use, and
    /// the host was reached another way.
    pub relay_ignored: bool,
    /// What happened to the link, newest last.
    pub history: Vec<HistoryEntry>,
}

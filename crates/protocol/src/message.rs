// <wtl> project: orca | file: crates/protocol/src/message.rs | author: watchthelight </wtl>
//! The messages of the control stream.
//!
//! The host is the only writer of session state. A guest sends intents and reports, the host
//! answers every intent with one `ack` and announces every change as a numbered `event`.
//!
//! Enumerations that only label something for display carry an `Other` or `Unknown` variant, so
//! that a value from a newer peer is shown as "something else" and does not break the link.
//! Enumerations that drive state (`PlayState`, `RepeatMode`, `Presence`, `Readiness`, `Outcome`)
//! are closed: an unknown value there is a protocol violation.

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::HostMicros;
use crate::check::Check;
use crate::ids::{ItemId, OpId, ParticipantId, PerPeer, PodId};
use crate::track::{Availability, AvailabilityState, ProviderKind, QueueItem, Reaction, Track};
use crate::validate::{
    self, Invalid, MAX_ADD_ITEMS, MAX_APP_BYTES, MAX_ARTIST_BYTES, MAX_ARTISTS, MAX_CAPS,
    MAX_DURATION_MS, MAX_PICTURE_BYTES, MAX_QUEUE_ITEMS, MAX_REFS, MAX_TITLE_BYTES,
    MAX_VERSION_BYTES, Validate, ensure, safe_integer,
};

// ---------------------------------------------------------------------------------------------
// Proofs and profiles
// ---------------------------------------------------------------------------------------------

/// Thirty-two bytes that prove knowledge of an invitation secret on this very connection.
/// Written as 64 lower-case hex characters. Compared in constant time.
#[derive(Clone, Copy)]
pub struct Proof(pub [u8; 32]);

impl PartialEq for Proof {
    fn eq(&self, other: &Self) -> bool {
        // blake3's hash type compares in constant time.
        blake3::Hash::from_bytes(self.0) == blake3::Hash::from_bytes(other.0)
    }
}

impl Eq for Proof {}

impl fmt::Debug for Proof {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Proof(..)")
    }
}

impl Serialize for Proof {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&data_encoding::HEXLOWER.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Proof {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let mut out = [0u8; 32];
        let ok = text.len() == 64
            && data_encoding::HEXLOWER.decode_mut(text.as_bytes(), &mut out).is_ok_and(|n| n == 32);
        if ok {
            Ok(Self(out))
        } else {
            Err(serde::de::Error::custom("a proof is 64 lower-case hex characters"))
        }
    }
}

/// A participant's color, a hue every build draws. An image, when there is one, comes later in a
/// `picture` message (minor version 1), never in the profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Avatar {
    /// Hue in degrees, 0 to 359.
    pub hue: u16,
}

/// A small WebP image. On the wire: standard base64 with padding. At most `MAX_PICTURE_BYTES`
/// decoded, and the bytes start with a WebP RIFF header.
#[derive(Clone, PartialEq, Eq)]
pub struct PictureBytes(Vec<u8>);

impl PictureBytes {
    /// Takes the bytes when they pass the picture rules.
    pub fn new(bytes: Vec<u8>) -> Result<Self, Invalid> {
        check_picture(&bytes)?;
        Ok(Self(bytes))
    }

    /// The WebP file.
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    /// The WebP file, given up.
    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

impl fmt::Debug for PictureBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PictureBytes({} bytes)", self.0.len())
    }
}

impl Serialize for PictureBytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&data_encoding::BASE64.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for PictureBytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        // Refuse before decoding what could never fit.
        if text.len() > MAX_PICTURE_BYTES.div_ceil(3) * 4 {
            return Err(serde::de::Error::custom("a picture is at most 32 KiB"));
        }
        let bytes = data_encoding::BASE64
            .decode(text.as_bytes())
            .map_err(|_| serde::de::Error::custom("a picture is standard base64"))?;
        Self::new(bytes).map_err(serde::de::Error::custom)
    }
}

/// The picture rules for raw bytes: at most 32 KiB and a WebP RIFF header.
pub fn check_picture(bytes: &[u8]) -> Result<(), Invalid> {
    ensure(bytes.len() <= MAX_PICTURE_BYTES, "picture.image", "larger than 32 KiB")?;
    let webp = bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    ensure(webp, "picture.image", "not a WebP file")
}

/// A participant's profile picture, sent once after admission (minor version 1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// Whose picture. The sender's own seat and nobody else's.
    pub of: ParticipantId,
    /// The image, or `null` for no picture or a removed one.
    pub image: Option<PictureBytes>,
}

/// Something a participant's player can do through permitted interfaces right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Tell which track is loaded.
    ObserveTrack,
    /// Show artwork for the loaded track.
    Artwork,
    /// Report the playback position.
    Position,
    /// Start playback.
    Play,
    /// Pause playback.
    Pause,
    /// Move to a position.
    Seek,
    /// Go to the player's next track.
    Next,
    /// Go to the player's previous track.
    Previous,
    /// Load a specific track.
    LoadTrack,
    /// Search the catalog.
    Search,
    /// Read the player's own queue.
    ObserveQueue,
    /// Change the player's own queue.
    ModifyQueue,
    /// Be told about changes without polling.
    Events,
    /// A capability this build does not know.
    #[serde(other)]
    Other,
}

/// What one participant tells the other about themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Display name, typed by the person.
    pub name: String,
    /// Their picture.
    pub avatar: Avatar,
    /// The music service they listen with.
    pub provider: ProviderKind,
    /// What their player can do.
    #[serde(default)]
    pub caps: Vec<Capability>,
    /// Their Orca id, 64 lowercase hex characters, when they use friends
    /// (docs/decisions/0014-friends-presence-and-listed-pods.md). A 1.4 copy leaves it out and
    /// ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orca_id: Option<String>,
}

/// What the guest may do in the Pod. The host can change it at any time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permissions {
    /// Add, move, remove, clear, shuffle, set repeat.
    pub queue: bool,
    /// Play, pause, seek, skip, previous, jump.
    pub playback: bool,
}

impl Default for Permissions {
    /// Both participants are equal unless the host says otherwise.
    fn default() -> Self {
        Self { queue: true, playback: true }
    }
}

/// Whether a seat's occupant is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// Connected.
    Here,
    /// The link dropped and the seat is being held.
    Reconnecting,
    /// Left, or did not return in time. The seat is free.
    Gone,
}

/// One seat and who sits in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Participant {
    /// Which seat.
    pub id: ParticipantId,
    /// Who.
    #[serde(flatten)]
    pub profile: Profile,
    /// Connected or not.
    pub presence: Presence,
}

// ---------------------------------------------------------------------------------------------
// Handshake
// ---------------------------------------------------------------------------------------------

/// How the guest asks to be let in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "via", rename_all = "snake_case")]
pub enum Admit {
    /// With a proof made from an invitation secret or a one-time pass.
    Invitation {
        /// The admission proof, bound to this connection.
        proof: Proof,
    },
    /// As the participant already admitted under this connection's key.
    Seat,
    /// A way this build does not know. The host refuses it.
    #[serde(other)]
    Unknown,
}

/// First message of the guest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Highest minor protocol version the guest speaks.
    pub minor: u16,
    /// Version of the guest's application, for the inspector.
    pub app: String,
    /// Who the guest is.
    #[serde(flatten)]
    pub profile: Profile,
    /// How it asks to be let in.
    pub admit: Admit,
}

/// The host's yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    /// Minor version both sides will use: the lower of the two.
    pub minor: u16,
    /// The Pod.
    pub pod: PodId,
    /// The seat the receiver got.
    pub you: ParticipantId,
    /// Who the host is.
    pub host: Profile,
    /// The host's wall clock at host time zero, in milliseconds since 1970. Used only to show
    /// clock offsets in familiar terms. Nothing is scheduled by it.
    pub created_unix_ms: u64,
    /// How long the host keeps a seat for a participant whose link dropped.
    pub grace_ms: u32,
    /// What the guest may do.
    pub permissions: Permissions,
}

/// The host has to say yes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// How long the host has to answer before the guest is refused.
    pub wait_ms: u32,
}

/// Why a guest was not let in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefuseReason {
    /// The Pod already has its two participants.
    Full,
    /// Someone else is waiting for the host's answer.
    Busy,
    /// The proof matches no open invitation.
    Invitation,
    /// The host said no.
    Declined,
    /// The host did not answer in time.
    NoAnswer,
    /// The two builds share no protocol version.
    Version,
    /// The Pod is ending.
    Closed,
    /// The seat was held for a while and then given up.
    Expired,
    /// A reason this build does not know.
    #[serde(other)]
    Other,
}

/// The host's no.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    /// Why.
    pub reason: RefuseReason,
}

/// Why a Pod is over for the receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndReason {
    /// The host chose End Pod.
    HostEnded,
    /// The host quit Orca.
    HostQuit,
    /// The host removed the guest.
    Removed,
    /// A reason this build does not know.
    #[serde(other)]
    Other,
}

/// The Pod is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    /// Why.
    pub reason: EndReason,
}

// ---------------------------------------------------------------------------------------------
// Playback
// ---------------------------------------------------------------------------------------------

/// What the Pod is doing with the current item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayState {
    /// Nothing is loaded.
    Idle,
    /// Both sides are loading the item and holding it at the start position.
    Preparing,
    /// The item runs from the anchor.
    Playing,
    /// The item is held at the position.
    Paused,
}

/// Where playback is, as a rule that both sides can evaluate at any moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeline {
    /// Counts changes of the current item.
    pub generation: u64,
    /// The current item, absent when idle.
    pub item: Option<ItemId>,
    /// What is being done with it.
    pub state: PlayState,
    /// Position at the anchor time.
    pub position_ms: u32,
    /// The anchor, in host time. It may lie slightly in the future: that schedules a start.
    pub at: HostMicros,
}

impl Timeline {
    /// Nothing loaded, at the given generation and host time.
    pub const fn idle(generation: u64, at: HostMicros) -> Self {
        Self { generation, item: None, state: PlayState::Idle, position_ms: 0, at }
    }

    /// Expected position at host time `now`, in microseconds, not limited by the track length.
    pub fn position_micros_at(&self, now: HostMicros) -> u64 {
        let anchor = u64::from(self.position_ms) * 1000;
        match self.state {
            PlayState::Playing => anchor.saturating_add(now.saturating_sub(self.at)),
            PlayState::Idle | PlayState::Preparing | PlayState::Paused => anchor,
        }
    }

    /// Expected position at host time `now`, in milliseconds, never past the end of the track.
    pub fn position_at(&self, now: HostMicros, duration_ms: u32) -> u32 {
        let position = self.position_micros_at(now) / 1000;
        u32::try_from(position).unwrap_or(u32::MAX).min(duration_ms)
    }
}

/// What happens when the queue reaches its end, or a track its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    /// Play through once.
    #[default]
    Off,
    /// Play the current item again when it ends.
    Track,
    /// Start over from the first item when the last one ends.
    Queue,
}

/// Why the current item changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionReason {
    /// Nothing was playing and an item became available.
    Start,
    /// The previous item played to its end.
    Ended,
    /// Someone skipped.
    Skip,
    /// Someone chose an item from the queue.
    Jump,
    /// Someone went back.
    Previous,
    /// The item is repeating.
    Repeat,
    /// The previous item could not be played by anyone.
    Unplayable,
    /// A reason this build does not know.
    #[serde(other)]
    Other,
}

/// Why the timeline of the current item changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimelineCause {
    /// Someone pressed play.
    Play,
    /// Someone pressed pause.
    Pause,
    /// Someone moved the position.
    Seek,
    /// Both sides were ready, or the wait ran out, and the host set the start.
    Start,
    /// Someone asked for a fresh common start.
    Resync,
    /// A cause this build does not know.
    #[serde(other)]
    Other,
}

/// Where one side stands with loading the current item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    /// No report yet.
    #[default]
    Waiting,
    /// Loaded and held at the start position.
    Ready,
    /// Could not load it.
    Failed,
}

/// Why a side could not load an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadFailure {
    /// The side's service does not have the recording.
    Unavailable,
    /// The player is closed or cannot be controlled.
    Player,
    /// The player did not load the item in time.
    Timeout,
    /// The player loaded something else.
    Mismatch,
    /// The participant is listening on their own.
    Independent,
    /// A reason this build does not know.
    #[serde(other)]
    Other,
}

/// The outcome a side reports for a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadyOutcome {
    /// Loaded and held at the start position.
    Ready,
    /// Could not load it.
    Failed,
}

/// A side's answer to a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ready {
    /// The generation the report is about.
    pub generation: u64,
    /// Loaded or not.
    pub outcome: ReadyOutcome,
    /// Why not, when it failed.
    #[serde(default)]
    pub reason: Option<LoadFailure>,
    /// How long loading took on this side, when it worked.
    #[serde(default)]
    pub load_ms: Option<u32>,
}

// ---------------------------------------------------------------------------------------------
// Intents
// ---------------------------------------------------------------------------------------------

/// Where in the upcoming part of the queue something should go. Places name neighbors by id,
/// never positions by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Place {
    /// Directly after the current item.
    Next,
    /// After everything else.
    End,
    /// Directly after the named item, which is upcoming or current.
    After {
        /// The neighbor above.
        item: ItemId,
    },
    /// Directly before the named upcoming item.
    Before {
        /// The neighbor below.
        item: ItemId,
    },
    /// Between two neighbors, as seen when the person dropped the item. If the upper neighbor is
    /// gone the lower one decides, so a concurrent removal does not spoil the move.
    Between {
        /// The neighbor above.
        after: ItemId,
        /// The neighbor below.
        before: ItemId,
    },
    /// A place this build does not know. The host rejects the intent as invalid.
    #[serde(other)]
    Unknown,
}

/// A track someone wants to add, with the id its queue item will have.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewItem {
    /// Chosen by the sender, so that a retransmission cannot add the item twice.
    pub id: ItemId,
    /// The recording.
    pub track: Track,
    /// A note for everyone, shown when the item starts (minor 4). A host before 2.1 drops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Handing the Pod to a guest (minor 8)
// ---------------------------------------------------------------------------------------------

/// The public key of somebody's endpoint: thirty-two bytes, written as 64 lower-case hex
/// characters. It names a connection and is no secret.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeerKey(pub [u8; 32]);

impl fmt::Debug for PeerKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PeerKey(..)")
    }
}

impl Serialize for PeerKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&data_encoding::HEXLOWER.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for PeerKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let mut out = [0u8; 32];
        let ok = text.len() == 64
            && data_encoding::HEXLOWER.decode_mut(text.as_bytes(), &mut out).is_ok_and(|n| n == 32);
        if ok { Ok(Self(out)) } else { Err(serde::de::Error::custom("not 64 hex characters")) }
    }
}

/// Where a Pod's host is reached: the key of its Pod endpoint, and the relay to try first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAt {
    /// The public key of the Pod endpoint.
    pub key: PeerKey,
    /// The relay to try first, as an address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}

/// Why an offer to hand the Pod over came to nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferEnd {
    /// The guest said no.
    Declined,
    /// The guest did not answer in time.
    NoAnswer,
    /// The host took the offer back.
    Withdrawn,
    /// The guest left the Pod or lost the connection.
    Left,
    /// The guest said yes and could not start hosting, or the host could not hand over.
    Failed,
    /// A reason this build does not know.
    #[serde(other)]
    Other,
}

/// A guest's seat with the key of its endpoint, as the host hands it on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatKey {
    /// The seat.
    pub who: ParticipantId,
    /// The key its guest connects with.
    pub key: PeerKey,
    /// The minor protocol version agreed with that guest.
    pub minor: u16,
}

/// The host hands the Pod to the guest who said yes (minor 8). What the Pod holds, the queue,
/// the timeline, the people, that guest has already: this adds what only the host knew.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Takeover {
    /// The other guests' seats and the keys they will connect with.
    pub seats: Vec<SeatKey>,
    /// The key the host that hands over will connect with, as a guest in the seat the new
    /// host leaves.
    pub former: PeerKey,
}

/// The Pod has a new host (minor 8): connect there and keep the seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// Where the new host is reached.
    pub host: HostAt,
    /// The seat the new host held. The host that handed over sits there now.
    pub was: ParticipantId,
}

impl Validate for HostAt {
    fn validate(&self) -> Result<(), Invalid> {
        if let Some(relay) = &self.relay {
            ensure(relay.len() <= crate::invite::MAX_RELAY_URL, "host.relay", "too long")?;
            ensure(relay.is_ascii(), "host.relay", "not ASCII")?;
        }
        Ok(())
    }
}

impl Validate for Takeover {
    fn validate(&self) -> Result<(), Invalid> {
        ensure(self.seats.len() < crate::SEATS, "takeover.seats", "too many")?;
        let mut seen = HashSet::with_capacity(self.seats.len());
        ensure(
            self.seats.iter().all(|seat| seen.insert(seat.who)),
            "takeover.seats",
            "the same seat twice",
        )?;
        ensure(
            self.seats.iter().all(|seat| seat.who != ParticipantId::HOST),
            "takeover.seats",
            "names the host's seat",
        )
    }
}

impl Validate for Moved {
    fn validate(&self) -> Result<(), Invalid> {
        ensure(self.was != ParticipantId::HOST, "moved.was", "the host's seat")?;
        self.host.validate()
    }
}

/// What a participant asks the host to do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Action {
    /// A missing mode updates only the timing of an existing choice.
    Voice { mode: Option<crate::VoiceMode>, ping_ms: Option<u16> },
    /// Put new items into the upcoming part of the queue.
    Add {
        /// One to fifty items, kept together in this order.
        items: Vec<NewItem>,
        /// Where.
        place: Place,
    },
    /// Move an upcoming item.
    Move {
        /// Which.
        item: ItemId,
        /// Where to.
        place: Place,
    },
    /// Take an upcoming item out.
    Remove {
        /// Which.
        item: ItemId,
    },
    /// Take out every upcoming item that existed at the intent's base revision.
    Clear,
    /// Put the upcoming items into a random order, once.
    Shuffle,
    /// Put the upcoming items in the order that gives each person who added one equal turns
    /// (minor 9). The host works the order out from its own queue and answers with a
    /// `reordered` event, so a host before minor 9 would call the word unknown.
    Balance,
    /// Set the repeat mode.
    Repeat {
        /// The new mode.
        mode: RepeatMode,
    },
    /// Resume, or start the first upcoming item when nothing is loaded.
    Play,
    /// Hold.
    Pause,
    /// Move the position within the current item.
    Seek {
        /// Where to.
        position_ms: u32,
    },
    /// End the named item early, if it is still the current one.
    Skip {
        /// The item the sender saw as current.
        item: ItemId,
    },
    /// Restart the named item, or go back to the one before it.
    Previous {
        /// The item the sender saw as current.
        item: ItemId,
    },
    /// Make an upcoming item the current one now.
    Jump {
        /// Which.
        item: ItemId,
    },
    /// Report what the sender's service can do with an item.
    Availability {
        /// Which.
        item: ItemId,
        /// What was found.
        availability: Availability,
    },
    /// Change the sender's own name, picture, service or capabilities.
    Profile {
        /// The new profile.
        profile: Profile,
    },
    /// Say something in the Pod's chat (minor 4). The host passes it to everyone; nobody
    /// keeps it after the Pod.
    Chat {
        /// One line, at most 500 characters.
        text: String,
    },
    /// Give or take back one of the sender's reactions to an item (minor 4).
    React {
        /// Which.
        item: ItemId,
        /// Which reaction.
        reaction: Reaction,
        /// Given, or taken back.
        on: bool,
    },
    /// The sender's player started or stopped playing an advertisement in front of the track
    /// (minor 6). YouTube Music without Premium does that; the Pod waits for it and says so.
    Advert {
        /// Playing one now, or done.
        on: bool,
    },
    /// Ask everyone in the Pod whether their service has these tracks, before any of them is
    /// queued (minor 7). The newest question of a sender takes the place of its older one, and
    /// one without tracks takes the question back.
    Ask {
        /// Chosen by the sender and growing, so an answer can name its question.
        n: u32,
        /// At most [`ASK_MOST`] tracks.
        tracks: Vec<Track>,
    },
    /// Answer someone's question from the sender's own catalog (minor 7).
    Answer {
        /// Whose question.
        asker: ParticipantId,
        /// Which of their questions.
        n: u32,
        /// One state for each track of the question, in its order.
        found: Vec<AvailabilityState>,
    },
    /// The host offers to hand the Pod to a guest, or takes the offer back (minor 8). Only the
    /// host's own side does this; from a guest it is not allowed.
    Offer {
        /// The guest, or nobody to take the offer back.
        #[serde(default)]
        to: Option<ParticipantId>,
    },
    /// The guest the Pod was offered to says yes or no (minor 8). A yes comes after that
    /// guest's side has started to listen for the others, and says where.
    OfferAnswer {
        /// Yes or no.
        accept: bool,
        /// Where this side is reached as the Pod's host. A yes without it says that this side
        /// wanted to and could not start.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host: Option<HostAt>,
    },
    /// An action this build does not know. The host rejects it as invalid.
    #[serde(other)]
    Unknown,
}

/// The most tracks one question may name ([`Action::Ask`]).
pub const ASK_MOST: usize = 10;

/// A request to the host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intent {
    /// Unique per request. The same id sent again gets the first answer again.
    pub op: OpId,
    /// The queue revision the sender had applied when it decided.
    pub base_rev: u64,
    /// The playback generation the sender saw.
    pub generation: u64,
    /// What to do.
    pub action: Action,
}

/// How the host dealt with an intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Done. The events it caused came before this answer.
    Applied,
    /// Nothing to do: the state already was what the intent wanted.
    Noop,
    /// Not done.
    Rejected,
}

/// Why an intent was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    /// The host has switched this off for the guest.
    NotAllowed,
    /// The item is no longer where the intent needs it.
    Gone,
    /// None of the named neighbors is in the queue any more.
    AnchorGone,
    /// The queue is full.
    Full,
    /// The intent is about a track that is no longer the current one.
    Stale,
    /// The intent makes no sense: an unknown action, an id that already exists.
    Invalid,
    /// Too many intents in a short time.
    TooFast,
    /// A reason this build does not know.
    #[serde(other)]
    Other,
}

/// The host's answer to one intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ack {
    /// Which intent.
    pub op: OpId,
    /// What happened.
    pub outcome: Outcome,
    /// Why not, when rejected.
    #[serde(default)]
    pub reason: Option<RejectReason>,
    /// The host's event counter when it answered. Every event the intent caused has a number
    /// up to this one.
    pub seq: u64,
}

// ---------------------------------------------------------------------------------------------
// Events and snapshots
// ---------------------------------------------------------------------------------------------

/// What happened to a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantChange {
    /// Admitted.
    Joined,
    /// The link dropped.
    Dropped,
    /// Came back within the grace period.
    Returned,
    /// Left, was removed, or did not come back.
    Left,
    /// Changed name, picture, service or capabilities.
    Updated,
    /// A change this build does not know.
    #[serde(other)]
    Other,
}

/// One committed change of session state.
///
/// Queue positions are named by neighbor. `after: null` means "first of the upcoming items".
/// A transition never reorders anything: the queue is one line of items and the current item is
/// a mark on it. Everything before the mark is history, everything after it is upcoming.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "e", rename_all = "snake_case")]
pub enum Event {
    /// Items entered the upcoming part, together and in this order.
    Added {
        /// The new items.
        items: Vec<QueueItem>,
        /// The upcoming item they now follow.
        after: Option<ItemId>,
    },
    /// An upcoming item moved.
    Moved {
        /// Which.
        item: ItemId,
        /// The upcoming item it now follows.
        after: Option<ItemId>,
    },
    /// Items left the queue.
    Removed {
        /// Which.
        items: Vec<ItemId>,
    },
    /// The upcoming part has a new order.
    Reordered {
        /// Every upcoming item, in the new order.
        order: Vec<ItemId>,
    },
    /// The repeat mode changed.
    Repeat {
        /// The new mode.
        mode: RepeatMode,
    },
    /// One side reported what its service can do with an item.
    Availability {
        /// Which item.
        item: ItemId,
        /// Whose service.
        who: ParticipantId,
        /// What was found.
        availability: Availability,
    },
    /// The current item changed. The mark moves to `timeline.item`, or past the last item when
    /// that is absent.
    Transition {
        /// The new timeline, with a new generation.
        timeline: Timeline,
        /// Why.
        reason: TransitionReason,
    },
    /// The current item stays and its timeline changed.
    Timeline {
        /// The new timeline, same generation.
        timeline: Timeline,
        /// Why.
        cause: TimelineCause,
    },
    /// One side reported on loading the current item.
    Readiness {
        /// The generation the report is about.
        generation: u64,
        /// Which side.
        who: ParticipantId,
        /// Loaded or not.
        state: Readiness,
        /// Why not, when it failed.
        #[serde(default)]
        reason: Option<LoadFailure>,
    },
    /// Something about a seat changed.
    Participant {
        /// The seat as it is now.
        participant: Participant,
        /// What happened.
        change: ParticipantChange,
    },
    /// The host changed what the guest may do.
    Permissions {
        /// The new permissions.
        permissions: Permissions,
    },
    /// Someone said something in the Pod's chat (minor 4). A version before 2.1 skips it.
    Chat {
        /// Who.
        who: ParticipantId,
        /// What, one line.
        text: String,
    },
    /// Someone gave or took back a reaction to an item (minor 4). A version before 2.1 skips
    /// it; the queue check does not cover reactions, so that changes nothing for it.
    Reacted {
        /// Which item.
        item: ItemId,
        /// Who.
        who: ParticipantId,
        /// Which reaction.
        reaction: Reaction,
        /// Given, or taken back.
        on: bool,
    },
    /// Someone's player started or stopped playing an advertisement (minor 6). A version before
    /// 2.2 skips it; it changes nothing in the queue or the timeline.
    Advert {
        /// Whose player.
        who: ParticipantId,
        /// Playing one now, or done.
        on: bool,
    },
    /// Someone asks who can play these tracks (minor 7). A version before 2.5 skips it and
    /// never answers; it changes nothing in the queue or the timeline.
    Asked {
        /// Who asks.
        who: ParticipantId,
        /// Which of their questions.
        n: u32,
        /// The tracks, none when the question was taken back.
        tracks: Vec<Track>,
    },
    /// Someone answered a question from their own catalog (minor 7).
    Answered {
        /// Who answers.
        who: ParticipantId,
        /// Whose question.
        asker: ParticipantId,
        /// Which of their questions.
        n: u32,
        /// One state for each track of the question, in its order.
        found: Vec<AvailabilityState>,
    },
    /// The host offered to hand the Pod to a guest, or that offer is over (minor 8). A version
    /// before 2.5.5 skips it; it changes nothing in the queue or the timeline.
    Offer {
        /// The guest the Pod is offered to now, if any.
        #[serde(default)]
        to: Option<ParticipantId>,
        /// Why the offer before this is over, when it came to nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<OfferEnd>,
    },
    /// An event this build does not know. It is skipped, and the queue check tells whether that
    /// mattered.
    #[serde(other)]
    Unknown,
}

/// An event with its place in the Pod's history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEnvelope {
    /// Event number: one more than the event before, never reused within a Pod.
    pub seq: u64,
    /// Host time when the host committed it.
    pub at: HostMicros,
    /// Who caused it. Absent for things the host's engine decided, such as a track ending.
    #[serde(default)]
    pub by: Option<ParticipantId>,
    /// The intent that caused it, so its sender can settle an optimistic change.
    #[serde(default)]
    pub op: Option<OpId>,
    /// Queue revision after the event.
    pub rev: u64,
    /// Queue check after the event.
    pub check: Check,
    /// What happened.
    pub ev: Event,
}

/// The queue in full.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueSnapshot {
    /// Counts changes to the queue.
    pub rev: u64,
    /// Repeat mode.
    pub repeat: RepeatMode,
    /// Items before the current one, oldest first.
    pub history: Vec<QueueItem>,
    /// The item the timeline is about.
    #[serde(default)]
    pub current: Option<QueueItem>,
    /// Items after the current one, next first.
    pub upcoming: Vec<QueueItem>,
}

impl QueueSnapshot {
    /// The queue check of this snapshot.
    pub fn check(&self) -> Check {
        Check::of(
            self.history.iter().map(|item| &item.id),
            self.current.as_ref().map(|item| &item.id),
            self.upcoming.iter().map(|item| &item.id),
            self.repeat,
        )
    }

    /// Number of items in all three parts.
    pub fn len(&self) -> usize {
        self.history.len() + usize::from(self.current.is_some()) + self.upcoming.len()
    }

    /// True when the queue holds no item at all.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The whole session state at one event number. The receiver replaces what it has with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The last event included.
    pub seq: u64,
    /// The occupied seats.
    pub participants: Vec<Participant>,
    /// The queue.
    pub queue: QueueSnapshot,
    /// Where playback is.
    pub timeline: Timeline,
    /// Who has the current item loaded.
    pub readiness: PerPeer<Readiness>,
    /// What the guest may do.
    pub permissions: Permissions,
}

// ---------------------------------------------------------------------------------------------
// Reports
// ---------------------------------------------------------------------------------------------

/// Whether a participant's player follows the Pod.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowMode {
    /// Orca steers the player.
    Following,
    /// The participant listens on their own for now. Orca leaves the player alone.
    Independent,
    /// A mode this build does not know.
    #[serde(other)]
    Other,
}

/// What a participant's player is doing, as far as its side can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerState {
    /// No player is running or reachable.
    Absent,
    /// Running, nothing loaded.
    Idle,
    /// Loading a track.
    Loading,
    /// Playing.
    Playing,
    /// Paused.
    Paused,
    /// The player reported an error.
    Error,
    /// A state this build does not know.
    #[serde(other)]
    Other,
}

/// What the drift controller of one side is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockState {
    /// Nothing to align: nothing plays, or the side listens on its own.
    Idle,
    /// Not enough measurements yet.
    Acquiring,
    /// Within the deadband.
    Locked,
    /// A correction is being carried out.
    Correcting,
    /// Waiting after a correction before judging again.
    Cooldown,
    /// Waiting for the player to settle after a start, a seek or a track change.
    Stabilizing,
    /// Measurements are missing or stale. Nothing is corrected on a guess.
    Holding,
    /// A state this build does not know.
    #[serde(other)]
    Other,
}

/// What one side reports about itself, about once a second. A report never changes session
/// state. Every number in it was measured by the sender. A number that is not known is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerStatus {
    /// The last event the sender has applied.
    pub seq: u64,
    /// The generation the playback numbers are about.
    pub generation: u64,
    /// Whether the sender's player follows the Pod.
    pub follow: FollowMode,
    /// What the player is doing.
    pub player: PlayerState,
    /// The position the player last reported.
    #[serde(default)]
    pub position_ms: Option<u32>,
    /// Host time of that reading.
    #[serde(default)]
    pub position_at: Option<HostMicros>,
    /// Reported position minus expected position, in milliseconds. Positive means ahead. This is
    /// alignment of reported positions, not of what is heard.
    #[serde(default)]
    pub error_ms: Option<i32>,
    /// Host to opted-in listeners. Positive when the current singers are ahead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singer_lead_ms: Option<i16>,
    /// Only exchanged with participating clients on minor 12.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_timing: Option<crate::VoiceTiming>,
    /// Host reference for Discord Sync, minor 13.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utc_anchor: Option<crate::clock::UtcAnchor>,
    /// What the drift controller is doing.
    pub lock: LockState,
    /// Corrections made since the sender joined.
    pub corrections: u32,
    /// Host wall clock minus the sender's wall clock, in microseconds, as estimated from the
    /// clock exchange. Not a playback error.
    #[serde(default)]
    pub offset_us: Option<i64>,
    /// Half-width of the interval the offset lies in, in microseconds.
    #[serde(default)]
    pub uncertainty_us: Option<u32>,
    /// Round-trip time of the clock exchange, in microseconds.
    #[serde(default)]
    pub rtt_us: Option<u32>,
    /// Estimated rate at which the two clocks move apart, in parts per billion.
    #[serde(default)]
    pub drift_ppb: Option<i32>,
}

// ---------------------------------------------------------------------------------------------
// The two directions
// ---------------------------------------------------------------------------------------------

/// Everything a guest can send on the control stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum GuestMessage {
    /// First message: who I am and why I may come in.
    Hello(Hello),
    /// A request.
    Intent(Intent),
    /// An answer to a transition.
    Ready(Ready),
    /// A report about the sender's side.
    Status(PeerStatus),
    /// Please send a snapshot.
    Resync,
    /// I am leaving. Free my seat.
    Leave,
    /// My profile picture (minor version 1 and later).
    Picture(Picture),
    /// A message this build does not know. It is counted and ignored.
    #[serde(other)]
    Unknown,
}

/// Everything a host can send on the control stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum HostMessage {
    /// Latest turn list. Sent only to peers of minor 10 or later.
    Voices(crate::Voices),
    /// Come in.
    Welcome(Welcome),
    /// Wait for the host's answer.
    Pending(Pending),
    /// No.
    Refused(Refused),
    /// The whole session state.
    Snapshot(Box<Snapshot>),
    /// One change of session state.
    Event(Box<EventEnvelope>),
    /// The answer to an intent.
    Ack(Ack),
    /// A report about the host's side.
    Status(PeerStatus),
    /// The Pod is over.
    Ended(Ended),
    /// The host's profile picture (minor version 1 and later).
    Picture(Picture),
    /// The Pod is handed to this guest, who said yes to the host's offer (minor 8).
    Takeover(Box<Takeover>),
    /// The Pod has a new host: connect there (minor 8).
    Moved(Moved),
    /// A message this build does not know. It is counted and ignored.
    #[serde(other)]
    Unknown,
}

// ---------------------------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------------------------

impl Validate for Avatar {
    fn validate(&self) -> Result<(), Invalid> {
        ensure(self.hue < 360, "avatar.hue", "not below 360")
    }
}

impl Validate for Picture {
    fn validate(&self) -> Result<(), Invalid> {
        // The bytes were checked when they were made. A `PictureBytes` cannot break the rules.
        Ok(())
    }
}

impl Validate for Profile {
    fn validate(&self) -> Result<(), Invalid> {
        validate::display_name(&self.name, "name")?;
        self.avatar.validate()?;
        let id_ok = self.orca_id.as_deref().is_none_or(|id| {
            id.len() == 64 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        });
        ensure(id_ok, "orca_id", "not 64 lowercase hex characters")?;
        ensure(self.caps.len() <= MAX_CAPS, "caps", "too many")
    }
}

impl Validate for Participant {
    fn validate(&self) -> Result<(), Invalid> {
        self.profile.validate()
    }
}

impl Validate for Hello {
    fn validate(&self) -> Result<(), Invalid> {
        validate::text(&self.app, MAX_APP_BYTES, "app")?;
        self.profile.validate()
    }
}

impl Validate for Welcome {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.created_unix_ms, "created_unix_ms")?;
        self.host.validate()
    }
}

impl Validate for Track {
    fn validate(&self) -> Result<(), Invalid> {
        if let Some(isrc) = &self.isrc {
            validate::isrc(isrc, "track.isrc")?;
        }
        validate::text(&self.title, MAX_TITLE_BYTES, "track.title")?;
        ensure(!self.artists.is_empty(), "track.artists", "empty")?;
        ensure(self.artists.len() <= MAX_ARTISTS, "track.artists", "too many")?;
        for artist in &self.artists {
            validate::text(artist, MAX_ARTIST_BYTES, "track.artists")?;
        }
        if let Some(album) = &self.album {
            validate::text(album, MAX_TITLE_BYTES, "track.album")?;
        }
        if let Some(version) = &self.version {
            validate::text(version, MAX_VERSION_BYTES, "track.version")?;
        }
        ensure(self.duration_ms >= 1, "track.duration_ms", "zero")?;
        ensure(self.duration_ms <= MAX_DURATION_MS, "track.duration_ms", "longer than a day")?;
        if let Some(year) = self.year {
            ensure((1..=9999).contains(&year), "track.year", "not a year")?;
        }
        if let Some(artwork) = &self.artwork {
            ensure(artwork.len() <= validate::MAX_ARTWORK_BYTES, "track.artwork", "too long")?;
            ensure(artwork.starts_with("https://"), "track.artwork", "not https")?;
            // Printable ASCII that JSON writes as it is, so an address never grows on the wire.
            let plain = |c: char| c.is_ascii_graphic() && c != '"' && c != '\\';
            ensure(artwork.chars().all(plain), "track.artwork", "not a plain address")?;
        }
        ensure(self.refs.len() <= MAX_REFS, "track.refs", "too many")?;
        for reference in &self.refs {
            ensure(reference.provider != ProviderKind::None, "track.refs", "no provider")?;
            validate::provider_id(&reference.id, "track.refs.id")?;
        }
        Ok(())
    }
}

impl Validate for Availability {
    fn validate(&self) -> Result<(), Invalid> {
        match (self.state, self.confidence) {
            (_, Some(confidence)) if confidence > 100 => {
                Err(Invalid::new("availability.confidence", "over 100"))
            }
            (AvailabilityState::Matched | AvailabilityState::Alternative, None) => {
                Err(Invalid::new("availability.confidence", "missing for a found recording"))
            }
            _ => Ok(()),
        }
    }
}

impl Validate for QueueItem {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.added_unix_ms, "added_unix_ms")?;
        self.track.validate()?;
        if let Some(note) = &self.note {
            validate::note(note, "note")?;
        }
        ensure(
            self.reactions.len() <= crate::SEATS * Reaction::ALL.len(),
            "reactions",
            "too many",
        )?;
        self.availability.0.iter().try_for_each(Validate::validate)
    }
}

impl Validate for Timeline {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.generation, "timeline.generation")?;
        safe_integer(self.at, "timeline.at")?;
        ensure(
            self.position_ms <= MAX_DURATION_MS,
            "timeline.position_ms",
            "past the longest track",
        )?;
        ensure(
            (self.state == PlayState::Idle) == self.item.is_none(),
            "timeline.item",
            "idle with an item, or an item without a state",
        )
    }
}

impl Validate for Place {
    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Self::Between { after, before } if after == before => {
                Err(Invalid::new("action.place", "both neighbors are the same item"))
            }
            _ => Ok(()),
        }
    }
}

impl Place {
    /// True when the place names `item` as its own neighbor.
    fn names(&self, item: ItemId) -> bool {
        match self {
            Self::After { item: other } | Self::Before { item: other } => *other == item,
            Self::Between { after, before } => *after == item || *before == item,
            Self::Next | Self::End | Self::Unknown => false,
        }
    }
}

impl Validate for Action {
    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Self::Add { items, place } => {
                ensure(!items.is_empty(), "action.items", "empty")?;
                ensure(items.len() <= MAX_ADD_ITEMS, "action.items", "too many")?;
                // A note belongs to one song: an add carries at most one.
                let notes = items.iter().filter(|item| item.note.is_some()).count();
                ensure(notes <= 1, "action.items.note", "more than one")?;
                let mut seen = HashSet::with_capacity(items.len());
                for item in items {
                    ensure(seen.insert(item.id), "action.items", "the same id twice")?;
                    ensure(!place.names(item.id), "action.place", "names a new item")?;
                    item.track.validate()?;
                    if let Some(note) = &item.note {
                        validate::note(note, "action.items.note")?;
                    }
                }
                place.validate()
            }
            Self::Move { item, place } => {
                ensure(!place.names(*item), "action.place", "names the moved item")?;
                place.validate()
            }
            Self::Seek { position_ms } => ensure(
                *position_ms <= MAX_DURATION_MS,
                "action.position_ms",
                "past the longest track",
            ),
            Self::Availability { availability, .. } => availability.validate(),
            Self::Profile { profile } => profile.validate(),
            Self::Remove { .. }
            | Self::Clear
            | Self::Shuffle
            | Self::Balance
            | Self::Repeat { .. }
            | Self::Play
            | Self::Pause
            | Self::Skip { .. }
            | Self::Previous { .. }
            | Self::Jump { .. }
            | Self::React { .. }
            | Self::Advert { .. }
            | Self::Unknown => Ok(()),
            Self::Voice { ping_ms, .. } => {
                ensure(ping_ms.unwrap_or(0) <= 1000, "voice.ping_ms", "too large")
            }
            Self::Chat { text } => validate::chat(text, "action.text"),
            Self::Ask { tracks, .. } => {
                ensure(
                    tracks.len() <= ASK_MOST,
                    "action.tracks",
                    "too many tracks in one question",
                )?;
                tracks.iter().try_for_each(Validate::validate)
            }
            Self::Answer { found, .. } => ensure(
                found.len() <= ASK_MOST,
                "action.found",
                "more answers than a question holds",
            ),
            Self::Offer { to } => {
                ensure(*to != Some(ParticipantId::HOST), "action.to", "the host's own seat")
            }
            Self::OfferAnswer { host, .. } => host.as_ref().map_or(Ok(()), Validate::validate),
        }
    }
}

impl Validate for Intent {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.base_rev, "base_rev")?;
        safe_integer(self.generation, "generation")?;
        self.action.validate()
    }
}

impl Validate for Ready {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.generation, "generation")?;
        ensure(
            (self.outcome == ReadyOutcome::Failed) == self.reason.is_some(),
            "reason",
            "a failure needs a reason and a success has none",
        )
    }
}

impl Validate for Ack {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.seq, "seq")?;
        ensure(
            (self.outcome == Outcome::Rejected) == self.reason.is_some(),
            "reason",
            "a rejection needs a reason and nothing else has one",
        )
    }
}

impl Validate for PeerStatus {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.seq, "seq")?;
        safe_integer(self.generation, "generation")?;
        if let Some(utc) = self.utc_anchor {
            safe_integer(utc.unix_zero_us, "utc_anchor.unix_zero_us")?;
            safe_integer(utc.measured_us, "utc_anchor.measured_us")?;
            ensure(
                (1..=300_000).contains(&utc.uncertainty_us),
                "utc_anchor",
                "invalid uncertainty",
            )?;
        }
        ensure(
            self.voice_timing.is_none_or(|t| {
                t.output_ms <= 200
                    && t.check.is_none_or(|c| {
                        c.manual_ms.unsigned_abs() <= 1000
                            && c.applied_ms <= 2000
                            && (-200..=2200).contains(&c.receiver_ms)
                    })
            }),
            "voice_timing",
            "outside the timing range",
        )?;
        ensure(
            self.singer_lead_ms.is_none_or(|ms| ms.unsigned_abs() <= 120),
            "singer_lead_ms",
            "outside the correction range",
        )?;
        if let Some(at) = self.position_at {
            safe_integer(at, "position_at")?;
        }
        ensure(
            self.position_ms.is_some() == self.position_at.is_some(),
            "position_at",
            "a position needs the time of its reading",
        )?;
        ensure(
            self.position_ms.is_none_or(|position| position <= MAX_DURATION_MS),
            "position_ms",
            "past the longest track",
        )?;
        ensure(
            self.offset_us.is_none_or(|offset| offset.unsigned_abs() <= validate::MAX_SAFE_INTEGER),
            "offset_us",
            "larger than 2^53 - 1",
        )
    }
}

/// Checks that no id appears twice.
fn distinct<'a>(
    ids: impl IntoIterator<Item = &'a ItemId>,
    field: &'static str,
) -> Result<(), Invalid> {
    let mut seen = HashSet::new();
    for id in ids {
        ensure(seen.insert(*id), field, "the same item id twice")?;
    }
    Ok(())
}

impl Validate for Event {
    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Self::Added { items, after } => {
                ensure(!items.is_empty(), "ev.items", "empty")?;
                ensure(items.len() <= MAX_ADD_ITEMS, "ev.items", "too many")?;
                distinct(items.iter().map(|item| &item.id), "ev.items")?;
                for item in items {
                    ensure(Some(item.id) != *after, "ev.after", "names a new item")?;
                    item.validate()?;
                }
                Ok(())
            }
            Self::Moved { item, after } => {
                ensure(Some(*item) != *after, "ev.after", "names the moved item")
            }
            Self::Removed { items } => {
                ensure(!items.is_empty(), "ev.items", "empty")?;
                ensure(items.len() <= MAX_QUEUE_ITEMS, "ev.items", "too many")?;
                distinct(items, "ev.items")
            }
            Self::Reordered { order } => {
                ensure(order.len() <= MAX_QUEUE_ITEMS, "ev.order", "too many")?;
                distinct(order, "ev.order")
            }
            Self::Availability { availability, .. } => availability.validate(),
            Self::Transition { timeline, .. } | Self::Timeline { timeline, .. } => {
                timeline.validate()
            }
            Self::Readiness { generation, state, reason, .. } => {
                safe_integer(*generation, "ev.generation")?;
                ensure(
                    reason.is_none() || *state == Readiness::Failed,
                    "ev.reason",
                    "a reason without a failure",
                )
            }
            Self::Participant { participant, .. } => participant.validate(),
            Self::Repeat { .. }
            | Self::Permissions { .. }
            | Self::Reacted { .. }
            | Self::Advert { .. }
            | Self::Unknown => Ok(()),
            Self::Chat { text, .. } => validate::chat(text, "ev.text"),
            Self::Asked { tracks, .. } => {
                ensure(tracks.len() <= ASK_MOST, "ev.tracks", "too many tracks in one question")?;
                tracks.iter().try_for_each(Validate::validate)
            }
            Self::Answered { found, .. } => {
                ensure(found.len() <= ASK_MOST, "ev.found", "more answers than a question holds")
            }
            Self::Offer { to, .. } => {
                ensure(*to != Some(ParticipantId::HOST), "ev.to", "the host's own seat")
            }
        }
    }
}

impl Validate for EventEnvelope {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.seq, "seq")?;
        safe_integer(self.at, "at")?;
        safe_integer(self.rev, "rev")?;
        self.ev.validate()
    }
}

impl Validate for QueueSnapshot {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.rev, "queue.rev")?;
        ensure(self.len() <= MAX_QUEUE_ITEMS, "queue", "too many items")?;
        let all = || self.history.iter().chain(&self.current).chain(&self.upcoming);
        distinct(all().map(|item| &item.id), "queue")?;
        for item in all() {
            item.validate()?;
        }
        Ok(())
    }
}

impl Validate for Snapshot {
    fn validate(&self) -> Result<(), Invalid> {
        safe_integer(self.seq, "seq")?;
        ensure(!self.participants.is_empty(), "participants", "empty")?;
        ensure(
            self.participants.len() <= crate::ids::SEATS,
            "participants",
            "more than a Pod holds",
        )?;
        for (at, seat) in self.participants.iter().enumerate() {
            let twice = self.participants[..at].iter().any(|earlier| earlier.id == seat.id);
            ensure(!twice, "participants", "the same seat twice")?;
        }
        let host = self.participants.iter().any(|seat| seat.id == ParticipantId::HOST);
        ensure(host, "participants", "no host")?;
        for participant in &self.participants {
            participant.validate()?;
        }
        self.queue.validate()?;
        self.timeline.validate()?;
        ensure(
            self.timeline.item == self.queue.current.as_ref().map(|item| item.id),
            "timeline.item",
            "not the current item of the queue",
        )
    }
}

impl Validate for GuestMessage {
    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Self::Hello(hello) => hello.validate(),
            Self::Intent(intent) => intent.validate(),
            Self::Ready(ready) => ready.validate(),
            Self::Status(status) => status.validate(),
            Self::Picture(picture) => picture.validate(),
            Self::Resync | Self::Leave | Self::Unknown => Ok(()),
        }
    }
}

impl Validate for HostMessage {
    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Self::Voices(voices) => voices.validate(),
            Self::Welcome(welcome) => welcome.validate(),
            Self::Snapshot(snapshot) => snapshot.validate(),
            Self::Event(event) => event.validate(),
            Self::Ack(ack) => ack.validate(),
            Self::Status(status) => status.validate(),
            Self::Picture(picture) => picture.validate(),
            Self::Takeover(takeover) => takeover.validate(),
            Self::Moved(moved) => moved.validate(),
            Self::Pending(_) | Self::Refused(_) | Self::Ended(_) | Self::Unknown => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_track() -> Track {
        Track {
            isrc: None,
            title: "Blind Spots".into(),
            artists: vec!["C418".into()],
            album: None,
            version: None,
            duration_ms: 332_500,
            explicit: None,
            year: None,
            refs: Vec::new(),
            artwork: None,
        }
    }

    #[test]
    fn a_track_without_a_cover_reads_and_writes_as_before() {
        let written = serde_json::to_string(&plain_track()).expect("write");
        assert!(!written.contains("artwork"), "an unknown cover is left out: {written}");
        let old = r#"{"title":"Blind Spots","artists":["C418"],"duration_ms":332500,"refs":[]}"#;
        let read: Track = serde_json::from_str(old).expect("a track from before 1.5.2 reads");
        assert_eq!(read.artwork, None);
    }

    #[test]
    fn a_cover_is_an_https_address_of_a_bounded_length() {
        let mut track = plain_track();
        track.artwork = Some("https://i.scdn.co/image/ab67616d0000b273".into());
        assert!(track.validate().is_ok());
        track.artwork = Some("http://i.scdn.co/image/x".into());
        assert!(track.validate().is_err());
        track.artwork = Some(format!("https://i.scdn.co/{}", "a".repeat(400)));
        assert!(track.validate().is_err());
        track.artwork = Some("https://i.scdn.co/image/\"x".into());
        assert!(track.validate().is_err());
        track.artwork = Some("https://i.scdn.co/image/a b".into());
        assert!(track.validate().is_err());
    }
    fn timeline(state: PlayState, position_ms: u32, at: HostMicros) -> Timeline {
        let item = (state != PlayState::Idle).then(|| ItemId::from_u128(1));
        Timeline { generation: 1, item, state, position_ms, at }
    }

    #[test]
    fn a_playing_timeline_advances_from_its_anchor() {
        let t = timeline(PlayState::Playing, 10_000, 5_000_000);
        assert_eq!(t.position_at(5_000_000, 200_000), 10_000);
        assert_eq!(t.position_at(6_500_000, 200_000), 11_500);
        assert_eq!(t.position_micros_at(6_500_250), 11_500_250);
    }

    #[test]
    fn before_a_scheduled_start_the_position_holds() {
        let t = timeline(PlayState::Playing, 0, 5_000_000);
        assert_eq!(t.position_at(4_700_000, 200_000), 0);
        assert_eq!(t.position_at(5_000_000, 200_000), 0);
        assert_eq!(t.position_at(5_001_000, 200_000), 1);
    }

    #[test]
    fn a_position_never_passes_the_end() {
        let t = timeline(PlayState::Playing, 199_000, 0);
        assert_eq!(t.position_at(10_000_000, 200_000), 200_000);
        assert_eq!(t.position_at(u64::MAX, 200_000), 200_000);
    }

    #[test]
    fn paused_and_preparing_timelines_hold() {
        for state in [PlayState::Paused, PlayState::Preparing] {
            let t = timeline(state, 42_000, 1_000_000);
            assert_eq!(t.position_at(900_000_000, 200_000), 42_000);
        }
    }

    #[test]
    fn idle_goes_with_no_item() {
        assert!(Timeline::idle(3, 10).validate().is_ok());
        let mut t = timeline(PlayState::Playing, 0, 0);
        t.item = None;
        assert!(t.validate().is_err());
        let mut t = Timeline::idle(3, 10);
        t.item = Some(ItemId::from_u128(9));
        assert!(t.validate().is_err());
    }

    #[test]
    fn proofs_compare_by_content() {
        assert_eq!(Proof([7; 32]), Proof([7; 32]));
        assert_ne!(Proof([7; 32]), Proof([8; 32]));
        assert_eq!(format!("{:?}", Proof([7; 32])), "Proof(..)");
    }

    #[test]
    fn proofs_are_strict_hex() {
        let good = format!("\"{}\"", "0a".repeat(32));
        assert_eq!(serde_json::from_str::<Proof>(&good).expect("parse"), Proof([0x0a; 32]));
        assert_eq!(serde_json::to_string(&Proof([0x0a; 32])).expect("serialize"), good);
        for bad in ["0A".repeat(32), "0a".repeat(31), "0a".repeat(33), "zz".repeat(32)] {
            assert!(serde_json::from_str::<Proof>(&format!("\"{bad}\"")).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_move_cannot_name_itself() {
        let item = ItemId::from_u128(1);
        let other = ItemId::from_u128(2);
        let ok = Action::Move { item, place: Place::After { item: other } };
        assert!(ok.validate().is_ok());
        for place in [
            Place::After { item },
            Place::Before { item },
            Place::Between { after: item, before: other },
            Place::Between { after: other, before: item },
            Place::Between { after: other, before: other },
        ] {
            assert!(Action::Move { item, place }.validate().is_err(), "{place:?}");
        }
    }
}

// <wtl> project: orca | file: crates/protocol/src/track.rs | author: watchthelight </wtl>
//! Tracks and queue items as they cross between peers.
//!
//! Only plain text, an ISRC, opaque provider ids and numbers are here. No artwork and no audio
//! ever cross the link (`docs/decisions/0003-each-peer-renders-its-own-provider.md`).

use serde::{Deserialize, Serialize};

use crate::ids::{ItemId, ParticipantId, PerPeer};

/// A music service, or a stand-in for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// Spotify.
    Spotify,
    /// TIDAL.
    Tidal,
    /// YouTube Music. A peer older than 2.2 reads it as `Other` and finds the track by its text.
    YoutubeMusic,
    /// Qobuz. A peer older than 2.5 reads it as `Other` and finds the track by its text.
    Qobuz,
    /// Apple Music, in its web player. A peer older than 2.5 reads it as `Other` and finds the
    /// track by its text.
    AppleMusic,
    /// SoundCloud, in its web player. A peer older than 3.0 reads it as `Other` and finds the
    /// track by its text.
    #[serde(rename = "soundcloud")]
    SoundCloud,
    /// The deterministic test provider. Never shown as a real service.
    Simulated,
    /// The participant has no player connected.
    None,
    /// A provider this build does not know, named by a newer peer.
    #[serde(other)]
    Other,
}

/// A track id inside one provider's catalog. Opaque to everyone but that provider's adapter.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProviderRef {
    /// Whose catalog the id belongs to.
    pub provider: ProviderKind,
    /// The id as that provider writes it.
    pub id: String,
}

/// What identifies a recording across services.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    /// International Standard Recording Code, when the adding side knows it.
    #[serde(default)]
    pub isrc: Option<String>,
    /// Title as the adding side's provider shows it.
    pub title: String,
    /// Main and featured artists, in the provider's order.
    pub artists: Vec<String>,
    /// Album or release title.
    #[serde(default)]
    pub album: Option<String>,
    /// What sets this recording apart from others of the same song: "Live", "2011 Remaster".
    #[serde(default)]
    pub version: Option<String>,
    /// Length of the recording.
    pub duration_ms: u32,
    /// Whether the provider marks it explicit.
    #[serde(default)]
    pub explicit: Option<bool>,
    /// Year of the release.
    #[serde(default)]
    pub year: Option<u16>,
    /// Ids in the catalogs the adding side knows.
    pub refs: Vec<ProviderRef>,
    /// The cover the adding side shows for it. The other sides show it, where it is on a host they
    /// fetch covers from, until their own catalog has been asked, so a row is never a blank tile
    /// while that runs. Left out when unknown; versions before 1.5.2 neither send nor read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork: Option<String>,
}

/// What one side's provider can do with a queue item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    /// Not looked up yet.
    Pending,
    /// The same recording was found.
    Matched,
    /// A different release of the same song was found. It is offered, never substituted quietly.
    Alternative,
    /// Nothing usable was found.
    Unavailable,
    /// A state this build does not know.
    #[serde(other)]
    Other,
}

/// Availability of one item for one participant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Availability {
    /// The outcome of the lookup.
    pub state: AvailabilityState,
    /// How sure the resolver is, 0 to 100. Absent while pending or unavailable.
    #[serde(default)]
    pub confidence: Option<u8>,
}

impl Availability {
    /// Not looked up yet.
    pub const PENDING: Self = Self { state: AvailabilityState::Pending, confidence: None };

    /// Found as the same recording with full confidence.
    pub const CERTAIN: Self = Self { state: AvailabilityState::Matched, confidence: Some(100) };
}

/// One entry of the Pod queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    /// Unique per entry. The same song added twice is two items with two ids.
    pub id: ItemId,
    /// Who added it.
    pub added_by: ParticipantId,
    /// When the host committed the addition, on the host's wall clock.
    pub added_unix_ms: u64,
    /// The recording.
    pub track: Track,
    /// What each side's provider can do with it.
    pub availability: PerPeer<Availability>,
    /// A note from whoever added it, shown to everyone when it starts (minor 4). Versions
    /// before 2.1 neither send nor read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Who reacted to it, and how (minor 4). Not part of the queue check.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reacted>,
}

/// A reaction to a track that plays (minor 4). Drawn as icons in the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reaction {
    Love,
    Fire,
    Laugh,
    Wow,
}

impl Reaction {
    /// All of them, in the order the interface shows them.
    pub const ALL: [Self; 4] = [Self::Love, Self::Fire, Self::Laugh, Self::Wow];
}

/// One person's reaction to an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Reacted {
    pub who: ParticipantId,
    pub reaction: Reaction,
}

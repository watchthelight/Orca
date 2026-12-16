// <wtl> project: orca | file: crates/protocol/src/lib.rs | author: watchthelight </wtl>
//! What host and guest say to each other.
//!
//! This crate is the single definition of Orca's wire format, version 1. The prose specification
//! is `docs/architecture/protocol.md` and `docs/architecture/invitations.md`. The files under
//! `fixtures/v1/` are the reference encoding, and `tests/fixtures.rs` holds this code to them.
//!
//! Nothing here touches the network or the clock. Callers pass bytes and timestamps in.

pub mod check;
pub mod clock;
pub mod frame;
pub mod ids;
pub mod invite;
pub mod message;
pub mod track;
pub mod validate;

pub use check::Check;
pub use ids::{ItemId, OpId, ParticipantId, PerPeer, PodId, SEATS};
pub use message::{
    ASK_MOST, Ack, Action, Admit, Avatar, Capability, EndReason, Ended, Event, EventEnvelope,
    FollowMode, GuestMessage, Hello, HostAt, HostMessage, Intent, LoadFailure, LockState, Moved,
    NewItem, OfferEnd, Outcome, Participant, ParticipantChange, PeerKey, PeerStatus, Pending,
    Permissions, Picture, PictureBytes, Place, PlayState, PlayerState, Presence, Profile, Proof,
    QueueSnapshot, Readiness, Ready, ReadyOutcome, RefuseReason, Refused, RejectReason, RepeatMode,
    SeatKey, Snapshot, Takeover, Timeline, TimelineCause, TransitionReason, Welcome,
};
pub use track::{
    Availability, AvailabilityState, ProviderKind, ProviderRef, QueueItem, Reacted, Reaction, Track,
};
pub use validate::{Invalid, Validate};

/// ALPN of the Pod endpoint. The trailing number is the major protocol version.
pub const ALPN_POD: &[u8] = b"orca/pod/1";
/// ALPN of the doorbell endpoint that answers under a code-derived key.
pub const ALPN_DOORBELL: &[u8] = b"orca/doorbell/1";
/// The major protocol version: the number at the end of the two ALPNs.
pub const MAJOR: u8 = 1;
/// Highest minor version this build speaks within major version 1. Minor 3 is the Pod of eight
/// (docs/decisions/0019-eight-person-pods.md): its seats and per-seat arrays are not the ones a
/// minor 2 side reads, so the two refuse each other with `version`. Minor 4 (Orca 2.1) adds
/// reactions and notes on queued tracks; a minor 3 side skips them, and they are used only
/// when both sides speak minor 4. Minor 5 (Orca 2.1.2) adds the Pod's chat: a 2.1.0 side speaks
/// minor 4 and does not know it, so a guest offers chat only when the host speaks minor 5.
/// Minor 6 (Orca 2.2) adds YouTube Music's advertisements: a side says when its player plays
/// one, the host tells everyone and waits for it. A guest says so only to a host of minor 6.
/// Minor 7 (Orca 2.5) adds the question before a track is queued: a side asks who can play a
/// few tracks it is looking at, the host passes the question on, and every side of minor 7
/// answers from its own catalog. A side asks only a host of minor 7; an older side never
/// answers, and nothing is said about it. Minor 8 (Orca 2.5.5) lets the host hand the Pod to a
/// guest who says yes (docs/decisions/0024-handing-the-pod-to-a-guest.md): the offer, the
/// answer, and the two messages that move everyone to the new host. A side before it would be
/// left behind, so the host offers only when every seat speaks minor 8.
pub const MINOR: u16 = 8;
/// The first minor version that can hand a Pod over and follow one that moves.
pub const MINOR_HANDOVER: u16 = 8;
/// The lowest minor version this build lets into a Pod: the Pod of eight. A minor 3 side (Orca
/// 2.0) and a minor 4 side agree on 3, and reactions and notes are left out between them.
pub const MIN_MINOR: u16 = 3;

/// Close codes for the QUIC connection.
pub mod close {
    /// Either side is done.
    pub const NORMAL: u32 = 0;
    /// The other side broke a rule of this protocol.
    pub const VIOLATION: u32 = 1;
    /// The host refused the guest.
    pub const REFUSED: u32 = 2;
    /// The Pod is over.
    pub const ENDED: u32 = 3;
    /// The Pod has a new host and goes on there (minor 8).
    pub const MOVED: u32 = 4;
}

/// Host time: microseconds on the host's monotonic clock, zero when the Pod was created.
pub type HostMicros = u64;

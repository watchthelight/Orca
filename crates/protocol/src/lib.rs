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
pub use ids::{ItemId, OpId, ParticipantId, PerPeer, PodId};
pub use message::{
    Ack, Action, Admit, Avatar, Capability, EndReason, Ended, Event, EventEnvelope, FollowMode,
    GuestMessage, Hello, HostMessage, Intent, LoadFailure, LockState, NewItem, Outcome,
    Participant, ParticipantChange, PeerStatus, Pending, Permissions, Picture, PictureBytes, Place,
    PlayState, PlayerState, Presence, Profile, Proof, QueueSnapshot, Readiness, Ready,
    ReadyOutcome, RefuseReason, Refused, RejectReason, RepeatMode, Snapshot, Timeline,
    TimelineCause, TransitionReason, Welcome,
};
pub use track::{Availability, AvailabilityState, ProviderKind, ProviderRef, QueueItem, Track};
pub use validate::{Invalid, Validate};

/// ALPN of the Pod endpoint. The trailing number is the major protocol version.
pub const ALPN_POD: &[u8] = b"orca/pod/1";
/// ALPN of the doorbell endpoint that answers under a code-derived key.
pub const ALPN_DOORBELL: &[u8] = b"orca/doorbell/1";
/// The major protocol version: the number at the end of the two ALPNs.
pub const MAJOR: u8 = 1;
/// Highest minor version this build speaks within major version 1.
pub const MINOR: u16 = 1;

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
}

/// Host time: microseconds on the host's monotonic clock, zero when the Pod was created.
pub type HostMicros = u64;

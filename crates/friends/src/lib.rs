// <wtl> project: orca | file: crates/friends/src/lib.rs | author: watchthelight </wtl>
//! Friends, online status and listed Pods (docs/decisions/0014-friends-presence-and-listed-pods.md):
//! - [`Identity`] is this computer's Orca id, kept by a [`KeyStore`];
//! - [`Service`] talks to the report service's routes for friends, signed with the id;
//! - [`Ledger`] counts time together, on this computer only.

mod id;
mod service;
mod together;

use thiserror::Error;

#[cfg(windows)]
pub use id::WindowsKeyStore;
pub use id::{Identity, KeyStore, MemoryKeyStore, OrcaId, load_or_make};
pub use service::{
    Asked, Friend, FriendCode, Friends, HOST, Hosting, ListedPod, Listing, MAX_PICTURE, Me,
    MostWith, Person, Service, SharedStats, Summary, TopArtist, TopTrack,
};
pub use together::{
    IMPORT_AT_ONCE, ImportRow, Ledger, LedgerFile, PairTally, PodTally, Together, TrackTally,
    pod_key, streaks, track_key,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FriendsError {
    #[error("the operating system gave no random numbers")]
    Random,
    #[error("the id could not be kept: {0}")]
    Store(String),
    #[error("the service could not be reached")]
    Network,
    #[error("the service said no ({status}): {error}")]
    Refused { status: u16, error: String },
    #[error("the service's answer was not understood")]
    BadAnswer,
}

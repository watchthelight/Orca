// <wtl> project: orca | file: crates/players/src/lib.rs | author: watchthelight </wtl>
//! The music players Orca can watch and steer, and a simulated one for tests.
//!
//! The contract is in `docs/architecture/engine.md`, section "Player contract". [`SimPlayer`] is
//! the deterministic stand-in. On Windows, [`WinMediaPlayer`] drives the Spotify and TIDAL desktop
//! players through the system media controls, their registered link schemes and the Core Audio
//! session API, and nothing else (`docs/decisions/0002-published-interfaces-only.md`).
//!
//! No audio is captured, sent or stored. Only the player's session volume and mute are touched.

mod matching;
mod sim;
mod types;

#[cfg(windows)]
mod win;

pub use matching::{Verdict, normalize_title, valid_track_id, verify};
pub use sim::{SimConfig, SimPlayer};
pub use types::{
    CommandError, Expect, LoadError, LoadRequest, Loaded, Observation, ObservedTrack, Player,
    Position,
};

#[cfg(windows)]
pub use win::{
    AudioState, LaunchError, Presence, PresenceState, StartError, WinConfig, WinMediaPlayer,
    WinStats, discover, foreground_window, launch, undo_leftover_mutes,
};

// <wtl> project: orca | file: crates/players/src/lib.rs | author: watchthelight </wtl>
//! The music players Orca can watch and steer, and a simulated one for tests.
//!
//! The contract is in `docs/architecture/engine.md`, section "Player contract". [`SimPlayer`] is
//! the deterministic stand-in. On Windows, [`WinMediaPlayer`] drives the Spotify and TIDAL desktop
//! players through the system media controls, their registered link schemes and the Core Audio
//! session API. A player that Orca started with a debugging port is also asked, through its own
//! page, to load an exact track (`docs/decisions/0007-attach-to-the-players.md`), to search its
//! catalog (`0009-the-players-own-catalogs.md`), and to play, pause, seek and set its own volume
//! (`0011-the-players-own-controls.md`). Without the page, the media controls and the mixer do it.
//!
//! No audio is captured, sent or stored. Of the sound, only the player's own volume, its session
//! volume and its mute are touched.

pub mod attach;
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
    AudioState, LaunchError, Output, Outputs, Presence, PresenceState, QobuzPlayer, StartError,
    Transport, WebPlayer, WinConfig, WinMediaPlayer, WinStats, discord_windows, discover,
    foreground_window, launch, open_liminal_window, render_outputs, restart, undo_leftover_mutes,
};

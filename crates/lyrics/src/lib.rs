// <wtl> project: orca | file: crates/lyrics/src/lib.rs | author: watchthelight </wtl>
//! Synced lyrics (docs/decisions/0029-synced-lyrics-from-lrclib.md): the lines of a track with
//! the time each begins at, which line a position falls on, and the questions and answers of the
//! lookup at lrclib.net. No network and no window: the shell sends the requests
//! (`orca_app::lyrics`) and the interface draws the lines (`orca_interface::screens::lyrics`).

pub mod lrc;
pub mod lrclib;

pub use lrc::{Line, Lines, carried};
pub use lrclib::{Query, Record};

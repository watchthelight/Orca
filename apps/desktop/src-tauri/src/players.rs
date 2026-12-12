// <wtl> project: orca | file: apps/desktop/src-tauri/src/players.rs | author: watchthelight </wtl>
//! Which music players are open on this machine, read from two lists Windows publishes.
//!
//! - The system media controls list every program that has registered a media session. A player
//!   on that list can be observed and driven (docs/research/provider-capabilities.md).
//! - The list of running programs says whether a player is open at all.
//!
//! Nothing is read from the players themselves, and nothing here makes a player do anything
//! except [`open`], which asks Windows to open the link scheme the player registered.

use serde::{Deserialize, Serialize};
use windows::Foundation::Uri;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as MediaSessions;
use windows::System::Diagnostics::ProcessDiagnosticInfo;
use windows::System::Launcher;
use windows::core::HSTRING;

/// A music player Orca can work with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Player {
    Spotify,
    Tidal,
}

impl Player {
    pub const ALL: [Self; 2] = [Self::Spotify, Self::Tidal];

    /// File name of the player's program.
    const fn program(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify.exe",
            Self::Tidal => "TIDAL.exe",
        }
    }

    /// Whether `id` is the name this player's media session is listed under. The first form of
    /// each was read on the development machine on 2026-12-11 (Spotify 1.3.13 from the win32
    /// installer, TIDAL 2.48.0). The second Spotify form is the documented name of the Microsoft
    /// Store package and has not been seen there.
    pub(crate) fn owns_session(self, id: &str) -> bool {
        match self {
            Self::Spotify => id == "Spotify.exe" || id.starts_with("SpotifyAB.SpotifyMusic_"),
            Self::Tidal => id == "com.squirrel.TIDAL.TIDAL",
        }
    }

    /// The link scheme the player registered with Windows. Opening it brings the player up
    /// without loading a track.
    const fn link(self) -> &'static str {
        match self {
            Self::Spotify => "spotify:",
            Self::Tidal => "tidal://",
        }
    }
}

/// How far a player is within reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// No program of that name is running.
    NotRunning,
    /// The program runs, but Windows lists no media session for it.
    Running,
    /// Windows lists a media session for it.
    Connected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PlayerStatus {
    pub player: Player,
    pub presence: Presence,
}

/// Where a player stands, given the two lists.
fn presence(player: Player, programs: &[String], sessions: &[String]) -> Presence {
    if sessions.iter().any(|id| player.owns_session(id)) {
        Presence::Connected
    } else if programs.iter().any(|name| name.eq_ignore_ascii_case(player.program())) {
        Presence::Running
    } else {
        Presence::NotRunning
    }
}

fn media_sessions() -> windows::core::Result<Vec<String>> {
    let manager = MediaSessions::RequestAsync()?.join()?;
    let mut ids = Vec::new();
    for session in manager.GetSessions()? {
        ids.push(session.SourceAppUserModelId()?.to_string());
    }
    Ok(ids)
}

fn running_programs() -> windows::core::Result<Vec<String>> {
    let mut names = Vec::new();
    for process in ProcessDiagnosticInfo::GetForProcesses()? {
        // A process that ended between the listing and this call has no name to give.
        if let Ok(name) = process.ExecutableFileName() {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// Every player with its presence at this moment. Blocks for a few milliseconds, so it is
/// called off the main thread.
pub fn status() -> Result<Vec<PlayerStatus>, String> {
    let sessions = media_sessions().map_err(|error| format!("media sessions: {error}"))?;
    let programs = running_programs().map_err(|error| format!("running programs: {error}"))?;
    Ok(Player::ALL
        .into_iter()
        .map(|player| PlayerStatus { player, presence: presence(player, &programs, &sessions) })
        .collect())
}

/// Ask Windows to open the player through its link scheme.
pub fn open(player: Player) -> Result<(), String> {
    let launched = Uri::CreateUri(&HSTRING::from(player.link()))
        .and_then(|link| Launcher::LaunchUriAsync(&link))
        .and_then(|launch| launch.join())
        .map_err(|error| error.to_string())?;
    if launched { Ok(()) } else { Err("Windows did not open the link".into()) }
}

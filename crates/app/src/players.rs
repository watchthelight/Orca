// <wtl> project: orca | file: crates/app/src/players.rs | author: watchthelight </wtl>
//! Which music players are open on this machine, read from two lists Windows publishes.
//!
//! - The system media controls list every program that has registered a media session. A player
//!   on that list can be observed and driven (docs/research/provider-capabilities.md).
//! - The list of running programs says whether a player is open at all.
//!
//! A third reading asks the player's debugging port, on the loopback address, whether the
//! player's own page is there. Orca can load an exact track only through that page
//! (docs/decisions/0007-attach-to-the-players.md).
//!
//! Nothing here makes a player do anything except [`open`] and [`restart`].

use orca_protocol::ProviderKind;
use serde::{Deserialize, Serialize};
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as MediaSessions;
use windows::System::Diagnostics::ProcessDiagnosticInfo;

/// A music player Orca can work with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Player {
    Spotify,
    Tidal,
    YoutubeMusic,
    Qobuz,
    AppleMusic,
    #[serde(rename = "soundcloud")]
    SoundCloud,
}

impl Player {
    pub const ALL: [Self; 6] = [
        Self::Spotify,
        Self::Tidal,
        Self::YoutubeMusic,
        Self::Qobuz,
        Self::AppleMusic,
        Self::SoundCloud,
    ];

    /// File name of the player's program. YouTube Music, Apple Music and SoundCloud have none of their own:
    /// each runs in a browser window, and is known by its page.
    const fn program(self) -> Option<&'static str> {
        match self {
            Self::Spotify => Some("Spotify.exe"),
            Self::Tidal => Some("TIDAL.exe"),
            Self::YoutubeMusic | Self::AppleMusic | Self::SoundCloud => None,
            Self::Qobuz => Some("Qobuz.exe"),
        }
    }

    /// Whether the player is watched through its page alone, so that it is within reach only
    /// when the page answers. Windows lists no media session for the Qobuz app.
    const fn known_by_page(self) -> bool {
        matches!(self, Self::YoutubeMusic | Self::Qobuz | Self::AppleMusic | Self::SoundCloud)
    }

    /// Whether `id` is the name this player's media session is listed under. The first form of
    /// each was read on the development machine on 2026-12-11 (Spotify 1.3.13 from the win32
    /// installer, TIDAL 2.48.0). The second Spotify form is the documented name of the Microsoft
    /// Store package and has not been seen there.
    pub(crate) fn owns_session(self, id: &str) -> bool {
        match self {
            Self::Spotify => id == "Spotify.exe" || id.starts_with("SpotifyAB.SpotifyMusic_"),
            // Windows 11 names the TIDAL app by its shortcut, Windows 10 by its program file.
            Self::Tidal => id == "com.squirrel.TIDAL.TIDAL" || id.eq_ignore_ascii_case("TIDAL.exe"),
            // Edge names a page opened as an app by its address: "MSEdge.music.youtube.com_/"
            // and the profile, read in the test machine on 2026-12-15 with Edge 159. Only the
            // cover is read through it; state and track come from the page.
            Self::YoutubeMusic => id.starts_with("MSEdge.music.youtube.com_"),
            // The same form for Apple Music's page, by its address. Not read on a machine yet:
            // a name that does not fit only means no cover is read through the session, and the
            // page's own cover address is used.
            Self::AppleMusic => id.starts_with("MSEdge.music.apple.com_"),
            // And SoundCloud's, by its address. Not read on a machine yet either.
            Self::SoundCloud => id.starts_with("MSEdge.soundcloud.com_"),
            // The Qobuz app lists no session (Qobuz 8.3.0, read on 2026-12-15).
            Self::Qobuz => false,
        }
    }

    /// The same player, as the protocol names it.
    pub(crate) const fn kind(self) -> ProviderKind {
        match self {
            Self::Spotify => ProviderKind::Spotify,
            Self::Tidal => ProviderKind::Tidal,
            Self::YoutubeMusic => ProviderKind::YoutubeMusic,
            Self::Qobuz => ProviderKind::Qobuz,
            Self::AppleMusic => ProviderKind::AppleMusic,
            Self::SoundCloud => ProviderKind::SoundCloud,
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
    /// The player runs with its debugging port, so Orca can ask its page for an exact track.
    pub direct: bool,
}

/// Where a player stands, given the two lists.
fn presence(player: Player, programs: &[String], sessions: &[String]) -> Presence {
    let Some(program) = player.program() else {
        // Read from its page in `status_with_ports`.
        return Presence::NotRunning;
    };
    if sessions.iter().any(|id| player.owns_session(id)) {
        Presence::Connected
    } else if programs.iter().any(|name| name.eq_ignore_ascii_case(program)) {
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
        .map(|player| PlayerStatus {
            player,
            presence: presence(player, &programs, &sessions),
            direct: false,
        })
        .collect())
}

/// The same, with the reading of each running player's debugging port.
pub async fn status_with_ports() -> Result<Vec<PlayerStatus>, String> {
    if crate::pod::dev_sim() {
        return Ok(simulated_statuses());
    }
    let mut statuses = tokio::task::spawn_blocking(status)
        .await
        .map_err(|error| format!("the reading stopped: {error}"))??;
    for status in &mut statuses {
        if status.player.known_by_page() {
            // The page is the player: it answers, or the player cannot be steered. A Qobuz
            // that runs without its port stays "running", and Orca offers to start it again.
            status.direct = orca_players::attach::reachable(status.player.kind()).await;
            if status.direct {
                status.presence = Presence::Connected;
            }
        } else if status.presence != Presence::NotRunning {
            status.direct = orca_players::attach::reachable(status.player.kind()).await;
        }
    }
    Ok(statuses)
}

// The simulated Pod can use any selection without starting a desktop application.
// Keep the Home and Settings controls independent of the listener's running players.
fn simulated_statuses() -> Vec<PlayerStatus> {
    Player::ALL
        .into_iter()
        .map(|player| PlayerStatus { player, presence: Presence::Connected, direct: true })
        .collect()
}

// A stale button press can still reach here, including from an isolated test desktop.
async fn run_action(
    simulated: bool,
    action: impl Future<Output = Result<(), orca_players::LaunchError>>,
) -> Result<(), String> {
    if simulated {
        return Err("Player simulation is on. Desktop players are left alone.".into());
    }
    action.await.map_err(|error| error.to_string())
}

/// Start the player. Where its program is found it is started with its debugging port on the
/// loopback address (`orca_players::attach`), otherwise through its link scheme.
pub async fn open(player: Player) -> Result<(), String> {
    run_action(crate::pod::dev_sim(), orca_players::launch(player.kind())).await
}

/// Close the player and start it again with its debugging port. This stops what it plays.
pub async fn restart(player: Player) -> Result<(), String> {
    run_action(crate::pod::dev_sim(), orca_players::restart(player.kind())).await
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[tokio::test]
    async fn simulation_never_runs_a_desktop_player_action() {
        let statuses = simulated_statuses();
        assert_eq!(statuses.len(), Player::ALL.len());
        for (status, player) in statuses.iter().zip(Player::ALL) {
            assert_eq!(status.player, player);
            assert_eq!(status.presence, Presence::Connected);
            assert!(status.direct);
        }
        let action = async { panic!("a simulated press reached the desktop player") };
        assert!(run_action(true, action).await.is_err());
        assert!(run_action(false, async { Ok(()) }).await.is_ok());
    }

    #[test]
    fn every_player_has_the_name_the_interface_reads() {
        let names = ["spotify", "tidal", "youtube_music", "qobuz", "apple_music", "soundcloud"];
        for (player, name) in Player::ALL.into_iter().zip(names) {
            assert_eq!(serde_json::to_value(player).expect("serializes"), name);
            assert_eq!(serde_json::to_value(player.kind()).expect("serializes"), name);
        }
    }
}

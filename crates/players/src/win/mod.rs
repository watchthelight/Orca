// <wtl> project: orca | file: crates/players/src/win/mod.rs | author: watchthelight </wtl>
//! The Windows side: Spotify and TIDAL through the system media controls, their link schemes and
//! the Core Audio session API.

mod discover;
mod held;
mod player;
// The Core Audio session API and the foreground window calls are COM and Win32 and need `unsafe`.
// This is the one module that has it: the crate denies unsafe code everywhere else.
#[allow(unsafe_code)]
mod raw;
mod watch;

pub use discover::{LaunchError, Presence, PresenceState, discover, launch, restart};
pub use held::undo_leftover_mutes;
pub use player::{AudioState, StartError, WinConfig, WinMediaPlayer, WinStats};

/// The window that has the keyboard focus now, as a number. Zero when there is none.
pub fn foreground_window() -> isize {
    raw::foreground_window()
}

/// The link scheme each player registered with Windows.
fn link_scheme(provider: orca_protocol::ProviderKind) -> Option<&'static str> {
    match provider {
        orca_protocol::ProviderKind::Spotify => Some("spotify:"),
        orca_protocol::ProviderKind::Tidal => Some("tidal://"),
        _ => None,
    }
}

/// File name of the player's program.
fn program(provider: orca_protocol::ProviderKind) -> Option<&'static str> {
    match provider {
        orca_protocol::ProviderKind::Spotify => Some("Spotify.exe"),
        orca_protocol::ProviderKind::Tidal => Some("TIDAL.exe"),
        _ => None,
    }
}

/// Whether `id` is the name this player's media session is listed under. The first form of each
/// was read on the development machine on 2026-12-11 (Spotify 1.3.13 from the win32 installer,
/// TIDAL 2.48.0). The second Spotify form is the documented name of the Microsoft Store package
/// and has not been seen there.
fn owns_session(provider: orca_protocol::ProviderKind, id: &str) -> bool {
    match provider {
        orca_protocol::ProviderKind::Spotify => {
            id == "Spotify.exe" || id.starts_with("SpotifyAB.SpotifyMusic_")
        }
        orca_protocol::ProviderKind::Tidal => id == "com.squirrel.TIDAL.TIDAL",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::raw::plays_for;

    #[test]
    fn tidals_helper_plays_tidals_sound_and_nobody_elses() {
        assert!(plays_for("TIDAL.exe", "TIDAL.exe"));
        assert!(plays_for("TIDAL.exe", "tidalplayer.exe"));
        assert!(plays_for("Spotify.exe", "spotify.exe"));
        assert!(!plays_for("Spotify.exe", "TIDALPlayer.exe"));
        assert!(!plays_for("TIDAL.exe", "Spotify.exe"));
    }
}

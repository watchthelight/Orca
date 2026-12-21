// <wtl> project: orca | file: crates/players/src/win/mod.rs | author: watchthelight </wtl>
//! The Windows side: Spotify and TIDAL through the system media controls, their link schemes and
//! the Core Audio session API, YouTube Music through its page alone, and Qobuz through its page
//! and the Core Audio session API.

mod discover;
mod held;
mod player;
mod qobuz;
// The Core Audio session API and the foreground window calls are COM and Win32 and need `unsafe`.
// This is the one module that has it: the crate denies unsafe code everywhere else.
#[allow(unsafe_code)]
mod raw;
pub(crate) use raw::file_major;
pub use raw::{Output, Outputs, Transport, discord_windows, render_outputs};
mod watch;
mod web;

pub use discover::{
    LaunchError, Presence, PresenceState, discover, launch, open_liminal_window, restart,
};
pub use held::undo_leftover_mutes;
pub use player::{AudioState, StartError, WinConfig, WinMediaPlayer, WinStats};
pub use qobuz::QobuzPlayer;
pub use web::WebPlayer;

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
        orca_protocol::ProviderKind::Qobuz => Some("Qobuz.exe"),
        // YouTube Music runs in a browser whose program name other windows share: it is told
        // apart by its page, never by its program.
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
        // The TIDAL app from tidal.com is named by its shortcut on Windows 11. On Windows 10 the
        // same app is named by its program file (seen on a friend's PC on 2026-12-14).
        orca_protocol::ProviderKind::Tidal => {
            id == "com.squirrel.TIDAL.TIDAL" || id.eq_ignore_ascii_case("TIDAL.exe")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::owns_session;
    use super::raw::plays_for;
    use orca_protocol::ProviderKind;

    #[test]
    fn tidal_is_known_by_its_windows_10_and_windows_11_names() {
        assert!(owns_session(ProviderKind::Tidal, "com.squirrel.TIDAL.TIDAL"));
        assert!(owns_session(ProviderKind::Tidal, "TIDAL.exe"));
        assert!(owns_session(ProviderKind::Tidal, "tidal.exe"));
        assert!(!owns_session(ProviderKind::Tidal, "TIDALPlayer.exe"));
        assert!(!owns_session(ProviderKind::Tidal, "chrome.exe"));
        assert!(!owns_session(ProviderKind::Spotify, "TIDAL.exe"));
    }

    #[test]
    fn tidals_helper_plays_tidals_sound_and_nobody_elses() {
        assert!(plays_for("TIDAL.exe", "TIDAL.exe"));
        assert!(plays_for("TIDAL.exe", "tidalplayer.exe"));
        assert!(plays_for("Spotify.exe", "spotify.exe"));
        assert!(!plays_for("Spotify.exe", "TIDALPlayer.exe"));
        assert!(!plays_for("TIDAL.exe", "Spotify.exe"));
    }
}

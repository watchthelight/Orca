// <wtl> project: orca | file: crates/players/src/win/held.rs | author: watchthelight </wtl>
//! A note on disk for as long as a load holds a player muted.
//!
//! A load mutes the player and takes the mute off when it is over. When the load is cut short,
//! dropping the guard takes it off. A process that is ended in between drops nothing, and the
//! player stays muted in the Windows volume mixer, which keeps the mute of a program's audio
//! session for the program's next start. The note is how the next start of Orca knows.

use std::path::{Path, PathBuf};

use orca_protocol::ProviderKind;

use super::{program, raw};

const AUDIBLE: &str = "audible";
const MUTED: &str = "muted";

fn path(folder: &Path, program: &str) -> PathBuf {
    let stem = program.strip_suffix(".exe").unwrap_or(program).to_ascii_lowercase();
    folder.join(format!("load-mute-{stem}.txt"))
}

/// Says that a load holds the program muted, and whether it could be heard before.
pub(super) fn write(folder: &Path, program: &str, audible: bool) {
    let _ = std::fs::write(path(folder, program), if audible { AUDIBLE } else { MUTED });
}

pub(super) fn clear(folder: &Path, program: &str) {
    let _ = std::fs::remove_file(path(folder, program));
}

/// What a note says: whether the program could be heard before the load muted it. `None` when
/// there is no note.
fn read(folder: &Path, program: &str) -> Option<bool> {
    let text = std::fs::read_to_string(path(folder, program)).ok()?;
    Some(text.trim() == AUDIBLE)
}

/// Takes off the mute a note speaks of. Returns whether a player was unmuted.
///
/// The note of a player that is not open stays, because the mute comes back with the player and
/// a later call can take it off then. A player that was muted before the load is left muted.
pub(super) fn undo(folder: &Path, program: &str) -> bool {
    match read(folder, program) {
        None => false,
        Some(false) => {
            clear(folder, program);
            false
        }
        Some(true) => {
            let reached = raw::unmute(program).unwrap_or(0);
            if reached > 0 {
                clear(folder, program);
            }
            reached > 0
        }
    }
}

fn own_path(folder: &Path, program: &str) -> PathBuf {
    let stem = program.strip_suffix(".exe").unwrap_or(program).to_ascii_lowercase();
    folder.join(format!("own-mute-{stem}.txt"))
}

/// Says that the listener muted the program through Orca. Orca takes that mute off when the Pod
/// ends; the note covers a run that was ended before it could.
pub(super) fn write_own(folder: &Path, program: &str) {
    let _ = std::fs::write(own_path(folder, program), MUTED);
}

pub(super) fn clear_own(folder: &Path, program: &str) {
    let _ = std::fs::remove_file(own_path(folder, program));
}

/// Takes off a mute the listener set through Orca in a run that ended without taking it off.
fn undo_own(folder: &Path, program: &str) -> bool {
    if !own_path(folder, program).exists() {
        return false;
    }
    let reached = raw::set_mute(program, false).unwrap_or(0);
    if reached > 0 {
        clear_own(folder, program);
    }
    reached > 0
}

/// Takes off the mutes that an earlier run of Orca left on Spotify, TIDAL or Qobuz because it was ended
/// in the middle of a load, or while the listener had muted the player through Orca. `folder`
/// is the one given as [`super::WinConfig::mute_notes`]. Returns the players it unmuted. Call
/// it once at startup, before any load.
///
/// It cannot tell a mute the listener set after that run from the one the load left, and takes
/// off both.
pub fn undo_leftover_mutes(folder: &Path) -> Vec<ProviderKind> {
    [ProviderKind::Spotify, ProviderKind::Tidal, ProviderKind::Qobuz]
        .into_iter()
        .filter(|provider| {
            program(*provider).is_some_and(|program| {
                let own = undo_own(folder, program);
                undo(folder, program) || own
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_says_what_was_written_and_is_gone_when_cleared() {
        let folder = std::env::temp_dir().join(format!("orca-held-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder under the temp folder can be made");
        assert_eq!(read(&folder, "Spotify.exe"), None);
        write(&folder, "Spotify.exe", true);
        assert_eq!(read(&folder, "Spotify.exe"), Some(true));
        assert_eq!(read(&folder, "TIDAL.exe"), None);
        write(&folder, "Spotify.exe", false);
        assert_eq!(read(&folder, "Spotify.exe"), Some(false));
        // A player that was muted before the load has nothing to undo, and the note goes.
        assert!(!undo(&folder, "Spotify.exe"));
        assert_eq!(read(&folder, "Spotify.exe"), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}

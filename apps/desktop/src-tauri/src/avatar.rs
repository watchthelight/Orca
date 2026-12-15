// <wtl> project: orca | file: apps/desktop/src-tauri/src/avatar.rs | author: watchthelight </wtl>
//! The picture a person chose to be shown as in Orca.
//!
//! The page shrinks the chosen picture to a small WebP and hands the bytes over. They are kept in
//! the app's local data folder as `avatar.webp`, with `avatar.json` next to it that says which
//! service the picture came from (`{"source": "spotify"}` or `{"source": "tidal"}`), so that the
//! settings can say so. Nothing here reads the network.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::pod::cache_folder;

/// The picture file.
const PICTURE: &str = "avatar.webp";
/// The note about where the picture came from.
const SOURCE: &str = "avatar.json";
/// The largest picture that is kept.
pub const MAX_AVATAR_BYTES: usize = 32 * 1024;

/// The service a picture came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Spotify,
    Tidal,
    /// The listener's Discord picture, which they asked to follow (Profile, "Refresh").
    Discord,
}

impl Source {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "spotify" => Some(Self::Spotify),
            "tidal" => Some(Self::Tidal),
            "discord" => Some(Self::Discord),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Note {
    source: Source,
}

/// What `avatar_get` hands to the page.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Saved {
    /// `None` when the note is missing or unreadable.
    pub source: Option<Source>,
    pub bytes: Vec<u8>,
}

/// Whether `bytes` are a WebP file of an allowed size: `RIFF`, four size bytes, `WEBP`.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_AVATAR_BYTES {
        return Err(format!("the picture is larger than {MAX_AVATAR_BYTES} bytes"));
    }
    if bytes.len() < 16 || !bytes.starts_with(b"RIFF") || &bytes[8..12] != b"WEBP" {
        return Err("the picture is not a WebP file".to_owned());
    }
    Ok(())
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    cache_folder(app).ok_or_else(|| "the data folder cannot be had".to_owned())
}

/// Writes `contents` to `place` through a neighbour file, so a failed write leaves the old one.
fn write_whole(place: &Path, contents: &[u8]) -> io::Result<()> {
    let part = place.with_extension("part");
    fs::write(&part, contents)?;
    fs::rename(&part, place).inspect_err(|_| {
        let _ = fs::remove_file(&part);
    })
}

fn save_in(folder: &Path, source: Source, bytes: &[u8]) -> Result<(), String> {
    check(bytes)?;
    let note = serde_json::to_vec(&Note { source }).map_err(|error| error.to_string())?;
    write_whole(&folder.join(SOURCE), &note).map_err(|error| error.to_string())?;
    write_whole(&folder.join(PICTURE), bytes).map_err(|error| error.to_string())
}

fn picture_in(folder: &Path) -> Option<Vec<u8>> {
    let facts = fs::metadata(folder.join(PICTURE)).ok()?;
    if !facts.is_file() || facts.len() > MAX_AVATAR_BYTES as u64 {
        return None;
    }
    let bytes = fs::read(folder.join(PICTURE)).ok()?;
    check(&bytes).ok().map(|()| bytes)
}

fn get_in(folder: &Path) -> Option<Saved> {
    let bytes = picture_in(folder)?;
    let source = fs::read(folder.join(SOURCE))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Note>(&raw).ok())
        .map(|note| note.source);
    Some(Saved { source, bytes })
}

fn clear_in(folder: &Path) -> io::Result<()> {
    for name in [PICTURE, SOURCE] {
        match fs::remove_file(folder.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Keeps the chosen picture and where it came from.
pub fn save(app: &AppHandle, source: Source, bytes: &[u8]) -> Result<(), String> {
    save_in(&folder(app)?, source, bytes)
}

/// The kept picture and its source, or `None` when there is none.
pub fn get(app: &AppHandle) -> Option<Saved> {
    get_in(&cache_folder(app)?)
}

/// Removes the kept picture and the note.
pub fn clear(app: &AppHandle) -> Result<(), String> {
    clear_in(&folder(app)?).map_err(|error| error.to_string())
}

/// The kept picture alone, for a Pod to show as its person. `None` when none is kept.
pub fn saved_avatar(app: &AppHandle) -> Option<Vec<u8>> {
    picture_in(&cache_folder(app)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn webp(len: usize) -> Vec<u8> {
        let mut bytes = b"RIFF\x00\x00\x00\x00WEBPVP8 ".to_vec();
        bytes.resize(len, 0);
        bytes
    }

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("orca-avatar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a scratch folder");
        folder
    }

    #[test]
    fn only_a_small_webp_passes() {
        assert!(check(&webp(100)).is_ok());
        assert!(check(&webp(MAX_AVATAR_BYTES)).is_ok());
        assert!(check(&webp(MAX_AVATAR_BYTES + 1)).is_err());
        assert!(check(b"").is_err());
        assert!(check(b"\x89PNG\r\n\x1a\n.........").is_err());
        assert!(check(b"RIFF\x00\x00\x00\x00WAVEfmt ....").is_err());
        assert!(check(b"RIFF\x00\x00\x00\x00WEBP").is_err());
    }

    #[test]
    fn a_saved_picture_comes_back_with_its_source() {
        let folder = scratch("roundtrip");
        assert_eq!(get_in(&folder), None);
        save_in(&folder, Source::Tidal, &webp(200)).expect("saved");
        let saved = get_in(&folder).expect("kept");
        assert_eq!(saved.source, Some(Source::Tidal));
        assert_eq!(saved.bytes, webp(200));
        assert_eq!(fs::read_to_string(folder.join(SOURCE)).expect("note"), r#"{"source":"tidal"}"#);
        save_in(&folder, Source::Spotify, &webp(300)).expect("replaced");
        assert_eq!(get_in(&folder).expect("kept").source, Some(Source::Spotify));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_bad_picture_is_refused_and_the_old_one_stays() {
        let folder = scratch("refused");
        save_in(&folder, Source::Spotify, &webp(200)).expect("saved");
        assert!(save_in(&folder, Source::Tidal, b"not a picture at all").is_err());
        assert_eq!(get_in(&folder).expect("kept").source, Some(Source::Spotify));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_missing_note_leaves_the_picture() {
        let folder = scratch("nonote");
        save_in(&folder, Source::Spotify, &webp(200)).expect("saved");
        fs::remove_file(folder.join(SOURCE)).expect("removed");
        let saved = get_in(&folder).expect("kept");
        assert_eq!(saved.source, None);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn clearing_removes_both_files_and_is_fine_twice() {
        let folder = scratch("clear");
        save_in(&folder, Source::Spotify, &webp(200)).expect("saved");
        clear_in(&folder).expect("cleared");
        assert!(!folder.join(PICTURE).exists() && !folder.join(SOURCE).exists());
        clear_in(&folder).expect("cleared again");
        assert_eq!(get_in(&folder), None);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_planted_oversized_file_is_not_read() {
        let folder = scratch("big");
        fs::write(folder.join(PICTURE), webp(MAX_AVATAR_BYTES + 10)).expect("planted");
        assert_eq!(picture_in(&folder), None);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn sources_are_named_by_the_two_services() {
        assert_eq!(Source::parse("spotify"), Some(Source::Spotify));
        assert_eq!(Source::parse("tidal"), Some(Source::Tidal));
        assert_eq!(Source::parse("discord"), Some(Source::Discord));
        assert_eq!(Source::parse("facebook"), None);
    }
}

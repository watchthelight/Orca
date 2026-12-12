// <wtl> project: orca | file: apps/desktop/src-tauri/src/cover.rs | author: watchthelight </wtl>
//! The cover a player shows, read from the system media controls.
//!
//! A player hands Windows a small picture with the title it publishes. That picture is the one
//! cover both players give without any catalog. It is read here and handed to the page as
//! bytes. Nothing is written to disk.

use orca_catalog::looks_like_picture;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as MediaSessions;
use windows::Storage::Streams::DataReader;

use crate::players::Player;

/// The largest picture that is read.
const MAX_BYTES: u32 = 4 * 1024 * 1024;

/// The picture the player shows while its title is `title`. `None` when the player shows
/// another title by now, has no picture, or is not open.
pub fn shown(player: Player, title: &str) -> Result<Option<Vec<u8>>, String> {
    read(player, title).map_err(|error| error.to_string())
}

fn read(player: Player, title: &str) -> windows::core::Result<Option<Vec<u8>>> {
    let manager = MediaSessions::RequestAsync()?.join()?;
    for session in manager.GetSessions()? {
        if !player.owns_session(&session.SourceAppUserModelId()?.to_string()) {
            continue;
        }
        // Title and picture come out of one answer, so they belong together.
        let properties = session.TryGetMediaPropertiesAsync()?.join()?;
        if properties.Title()? != title {
            return Ok(None);
        }
        let Ok(picture) = properties.Thumbnail() else { return Ok(None) };
        let stream = picture.OpenReadAsync()?.join()?;
        let Ok(size) = u32::try_from(stream.Size()?) else { return Ok(None) };
        if size == 0 || size > MAX_BYTES {
            return Ok(None);
        }
        let reader = DataReader::CreateDataReader(&stream)?;
        let loaded = reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; loaded.min(size) as usize];
        reader.ReadBytes(&mut bytes)?;
        return Ok(looks_like_picture(&bytes).then_some(bytes));
    }
    Ok(None)
}

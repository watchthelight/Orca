// <wtl> project: orca | file: crates/catalog/src/page_library.rs | author: watchthelight </wtl>
//! The Spotify listener's own library as the Spotify app answers for it
//! (docs/decisions/0015-spotify-through-its-own-app.md).
//!
//! The app is asked through its debugging port. This crate does not open that port: the shell
//! hands in a function that does, and [`PageLibrary`] checks every field the app sends back as
//! it checks a Web API answer. No sign-in in Orca is needed, and no place on the list of
//! accounts the Web API answers in development mode: only a Spotify that Orca started.

use std::collections::HashSet;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use orca_protocol::ProviderKind;
use serde_json::{Value, json};

use crate::error::CatalogError;
use crate::library::{ArtistPage, ArtistRef, Found, Library, Page, Shelf, ShelfKind, find_text};
use crate::page::convert;
use crate::sanitize::{clean_text, safe_artwork};
use crate::{CatalogTrack, is_spotify_id};

/// Where Spotify's pictures may come from. Anything else is left out: the shell fetches only
/// these hosts.
const ARTWORK_HOSTS: [&str; 7] = [
    "i.scdn.co",
    "mosaic.scdn.co",
    "pickasso.spotifycdn.com",
    "daylist.spotifycdn.com",
    "seed-mix-image.spotifycdn.com",
    "blend-playlist-covers.spotifycdn.com",
    "lexicon-assets.spotifycdn.com",
];
/// Rows one page asks for.
const PAGE_SIZE: u32 = 50;
/// Most ids one call reads or changes.
const MAX_IDS: usize = 50;

/// What the app answered, unchecked. `Err(CatalogError::NotReady)` when Spotify does not run
/// with the port Orca opens.
pub type LibraryAnswer = Pin<Box<dyn Future<Output = Result<Value, CatalogError>> + Send>>;
/// Asks the Spotify app one library request (`spotify-library.js`): its name and arguments.
pub type AskLibrary = Arc<dyn Fn(&'static str, Value) -> LibraryAnswer + Send + Sync>;

/// The listener's Spotify library, through the Spotify app.
#[derive(Clone)]
pub struct PageLibrary {
    ask: AskLibrary,
}

impl fmt::Debug for PageLibrary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageLibrary").finish_non_exhaustive()
    }
}

/// The listener as the Spotify app names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageProfile {
    pub name: Option<String>,
    /// The address of their picture on Spotify's image host.
    pub picture: Option<String>,
}

fn text(value: &Value, key: &str, max: usize) -> Option<String> {
    value.get(key).and_then(Value::as_str).and_then(|raw| clean_text(raw, max))
}

fn artwork(value: &Value) -> Option<String> {
    value.get("cover").and_then(Value::as_str).and_then(|raw| safe_artwork(raw, &ARTWORK_HOSTS))
}

fn shelf(value: &Value, kind: ShelfKind) -> Option<Shelf> {
    let id = value.get("id").and_then(Value::as_str).filter(|id| is_spotify_id(id))?.to_owned();
    Some(Shelf {
        kind,
        id,
        name: text(value, "name", 400)?,
        by: text(value, "by", 400),
        count: value.get("count").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
        artwork: artwork(value),
        editable: kind == ShelfKind::Playlist
            && value.get("editable").and_then(Value::as_bool) == Some(true),
    })
}

fn artist(value: &Value) -> Option<ArtistRef> {
    let id = value.get("id").and_then(Value::as_str).filter(|id| is_spotify_id(id))?.to_owned();
    Some(ArtistRef { id, name: text(value, "name", 400)?, artwork: artwork(value) })
}

fn tracks(value: &Value, key: &str) -> Vec<CatalogTrack> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| convert(ProviderKind::Spotify, row))
        .collect()
}

fn shelves(value: &Value, key: &str, kind: ShelfKind) -> Vec<Shelf> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| shelf(row, kind))
        .collect()
}

/// The next page's place, when the app named one: an offset, nothing else.
fn next(value: &Value, place: Option<&str>) -> Option<String> {
    let current = offset(place.unwrap_or("0"))?;
    let next = offset(value.get("next")?.as_str()?)?;
    (next > current).then(|| next.to_string())
}

// The desktop reader clamps larger offsets to 100000. Following one
// would fetch the same rows repeatedly, including during Add all.
fn offset(raw: &str) -> Option<u32> {
    if raw.len() > 6 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|n| *n <= 100_000)
}

/// A place in a list as the caller gave it back: an offset, or the start.
fn from(place: Option<&str>) -> Result<String, CatalogError> {
    match place {
        None => Ok("0".into()),
        Some(place) if offset(place).is_some() => Ok(place.to_owned()),
        Some(_) => Err(CatalogError::InvalidInput("not a place in the list".into())),
    }
}

fn spotify_ids(ids: &[String]) -> Result<(), CatalogError> {
    if ids.len() > MAX_IDS || ids.iter().any(|id| !is_spotify_id(id)) {
        return Err(CatalogError::InvalidInput("not Spotify track ids".into()));
    }
    Ok(())
}

impl PageLibrary {
    pub fn new(ask: AskLibrary) -> Self {
        Self { ask }
    }

    /// The listener's Spotify name and picture, as the app has them.
    pub async fn profile(&self) -> Result<PageProfile, CatalogError> {
        let answer = (self.ask)("me", json!({})).await?;
        Ok(PageProfile {
            name: text(&answer, "name", 400),
            picture: answer
                .get("picture")
                .and_then(Value::as_str)
                .and_then(|raw| safe_artwork(raw, &ARTWORK_HOSTS)),
        })
    }
}

#[async_trait]
impl Library for PageLibrary {
    fn provider(&self) -> ProviderKind {
        ProviderKind::Spotify
    }

    async fn playlists(&self, place: Option<&str>) -> Result<Page<Shelf>, CatalogError> {
        let args = json!({ "from": from(place)?, "limit": PAGE_SIZE });
        let answer = (self.ask)("playlists", args).await?;
        Ok(Page {
            items: shelves(&answer, "items", ShelfKind::Playlist),
            next: next(&answer, place),
        })
    }

    async fn albums(&self, place: Option<&str>) -> Result<Page<Shelf>, CatalogError> {
        let args = json!({ "from": from(place)?, "limit": PAGE_SIZE });
        let answer = (self.ask)("albums", args).await?;
        Ok(Page { items: shelves(&answer, "items", ShelfKind::Album), next: next(&answer, place) })
    }

    async fn tracks(
        &self,
        kind: ShelfKind,
        id: &str,
        place: Option<&str>,
    ) -> Result<Page<CatalogTrack>, CatalogError> {
        let kind = match kind {
            ShelfKind::Liked => "liked",
            ShelfKind::Playlist => "playlist",
            ShelfKind::Album => "album",
        };
        if kind != "liked" && !is_spotify_id(id) {
            return Err(CatalogError::InvalidInput("not a Spotify list".into()));
        }
        let args = json!({ "kind": kind, "id": id, "from": from(place)?, "limit": PAGE_SIZE });
        let answer = (self.ask)("tracks", args).await?;
        Ok(Page { items: tracks(&answer, "items"), next: next(&answer, place) })
    }

    async fn find(&self, query: &str) -> Result<Found, CatalogError> {
        let answer = (self.ask)("find", json!({ "text": find_text(query)? })).await?;
        let mut seen = HashSet::new();
        let mut albums = HashSet::new();
        let mut artists = HashSet::new();
        Ok(Found {
            tracks: tracks(&answer, "tracks")
                .into_iter()
                .filter(|t| {
                    t.id_in(ProviderKind::Spotify).is_some_and(|id| seen.insert(id.to_owned()))
                })
                .collect(),
            albums: shelves(&answer, "albums", ShelfKind::Album)
                .into_iter()
                .filter(|s| albums.insert(s.id.clone()))
                .collect(),
            artists: answer
                .get("artists")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(artist)
                .filter(|a| artists.insert(a.id.clone()))
                .collect(),
        })
    }

    async fn artist(&self, id: &str) -> Result<ArtistPage, CatalogError> {
        if !is_spotify_id(id) {
            return Err(CatalogError::InvalidInput("not a Spotify artist".into()));
        }
        let answer = (self.ask)("artist", json!({ "id": id })).await?;
        let page = answer
            .get("artist")
            .and_then(artist)
            .ok_or_else(|| CatalogError::BadResponse("the app named no artist".into()))?;
        Ok(ArtistPage {
            artist: page,
            top: tracks(&answer, "top"),
            albums: shelves(&answer, "albums", ShelfKind::Album),
        })
    }

    async fn liked(&self, ids: &[String]) -> Result<Vec<bool>, CatalogError> {
        spotify_ids(ids)?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let answer = (self.ask)("liked", json!({ "ids": ids })).await?;
        let liked: Vec<bool> = answer
            .get("liked")
            .and_then(Value::as_array)
            .map(|list| list.iter().map(|v| v.as_bool() == Some(true)).collect())
            .unwrap_or_default();
        if liked.len() != ids.len() {
            return Err(CatalogError::BadResponse("the app answered for other tracks".into()));
        }
        Ok(liked)
    }

    async fn like(&self, id: &str, on: bool) -> Result<(), CatalogError> {
        spotify_ids(std::slice::from_ref(&id.to_owned()))?;
        let answer = (self.ask)("like", json!({ "ids": [id], "on": on })).await?;
        // The app's own read after the change must agree, or the like did not hold.
        let now = answer.get("liked").and_then(Value::as_array).and_then(|list| list.first());
        if now.and_then(Value::as_bool) == Some(on) {
            Ok(())
        } else {
            Err(CatalogError::BadResponse("Spotify did not keep the change".into()))
        }
    }

    async fn add_to_playlist(&self, playlist: &str, ids: &[String]) -> Result<(), CatalogError> {
        if !is_spotify_id(playlist) {
            return Err(CatalogError::InvalidInput("not a Spotify playlist".into()));
        }
        spotify_ids(ids)?;
        if ids.is_empty() {
            return Ok(());
        }
        (self.ask)("add", json!({ "playlist": playlist, "ids": ids })).await.map(drop)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const TRACK: &str = "6Dc23uTvKTKbyDfZ3WAzEO";
    const LIST: &str = "4sLlCQl6mutXahxLLHum58";

    /// What the stand-in app was asked: each request and its arguments.
    type Asked = Arc<Mutex<Vec<(String, Value)>>>;

    /// A library whose app gives `answer` and keeps what it was asked.
    fn library(answer: Value) -> (PageLibrary, Asked) {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&asked);
        let ask: AskLibrary = Arc::new(move |op, args| {
            kept.lock().expect("lock").push((op.to_owned(), args));
            let answer = answer.clone();
            Box::pin(async move { Ok(answer) })
        });
        (PageLibrary::new(ask), asked)
    }

    fn row(id: &str) -> Value {
        json!({ "id": id, "title": "Blind Spots", "artists": ["C418"], "album": "Minecraft - Volume Beta",
                "albumId": "0cJydohrKIIwzRLJqZUfxK", "durationMs": 333000, "explicit": false,
                "cover": "https://i.scdn.co/image/ab67616d0000b273c918a500a7d16e0cc57bc068" })
    }

    #[tokio::test]
    async fn rows_are_checked_like_any_other_answer() {
        let answer = json!({ "items": [row(TRACK), row("not-an-id"),
            { "id": TRACK, "artists": ["no title"] }], "next": "50" });
        let (lib, asked) = library(answer);
        let page = lib.tracks(ShelfKind::Liked, "", None).await.expect("tracks");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.next.as_deref(), Some("50"));
        assert_eq!(asked.lock().expect("lock")[0].1["kind"], "liked");
    }

    #[tokio::test]
    async fn a_cover_off_spotifys_image_host_is_left_out() {
        let answer = json!({ "items": [
            { "id": LIST, "name": "Mine", "editable": true, "cover": "https://evil.example/a.jpg" },
            { "id": LIST, "name": "Theirs", "editable": false, "cover": "https://i.scdn.co/image/x" },
            { "id": LIST, "name": "Square", "editable": true, "cover": "https://mosaic.scdn.co/300/ab" },
            { "id": LIST, "name": "Made", "editable": false, "cover": "https://pickasso.spotifycdn.com/image/x" }] });
        let (lib, _) = library(answer);
        let page = lib.playlists(None).await.expect("playlists");
        assert_eq!(page.items[0].artwork, None);
        assert!(page.items[0].editable);
        assert_eq!(page.items[1].artwork.as_deref(), Some("https://i.scdn.co/image/x"));
        assert_eq!(page.items[2].artwork.as_deref(), Some("https://mosaic.scdn.co/300/ab"));
        assert_eq!(
            page.items[3].artwork.as_deref(),
            Some("https://pickasso.spotifycdn.com/image/x")
        );
    }

    #[tokio::test]
    async fn a_place_in_a_list_is_only_ever_an_offset() {
        let (lib, _) = library(json!({ "items": [], "next": "<script>" }));
        assert!(lib.playlists(Some("abc")).await.is_err());
        assert_eq!(lib.playlists(Some("50")).await.expect("page").next, None);
    }

    #[tokio::test]
    async fn spotify_offsets_must_advance_and_fit_the_desktop_reader() {
        for invalid in ["", "49", "050", "100001"] {
            let (lib, _) = library(json!({"items": [], "next": invalid}));
            assert_eq!(lib.albums(Some("50")).await.expect("page").next, None, "{invalid}");
        }
        let (lib, asked) = library(json!({"items": [], "next": "100"}));
        for bad in ["", "100001"] {
            assert!(lib.playlists(Some(bad)).await.is_err());
        }
        assert!(asked.lock().expect("calls").is_empty());
        assert_eq!(
            lib.tracks(ShelfKind::Liked, "", Some("50")).await.expect("page").next.as_deref(),
            Some("100")
        );
    }

    #[tokio::test]
    async fn spotify_search_keeps_distinct_recordings_and_filters_bad_rows() {
        let mut local = row("0123456789012345678901");
        local["isLocal"] = json!(true);
        let mut unavailable = row("0123456789012345678902");
        unavailable["isPlayable"] = json!(false);
        let rows = vec![row(TRACK), local, unavailable, row(TRACK), row(LIST)];
        let (lib, _) = library(json!({
            "items":rows, "tracks":rows, "albums":[{"id":LIST,"name":"A"},{"id":LIST,"name":"A"}],
            "artists":[{"id":TRACK,"name":"X"},{"id":TRACK,"name":"X"}]
        }));
        let found = lib.find("C418").await.expect("search");
        assert_eq!((found.tracks.len(), found.albums.len(), found.artists.len()), (2, 1, 1));
        assert_eq!(found.tracks[1].track.refs[0].id, LIST);
        let tracks = lib.tracks(ShelfKind::Playlist, LIST, None).await.expect("tracks");
        assert_eq!(
            tracks.items.iter().map(|h| h.track.refs[0].id.as_str()).collect::<Vec<_>>(),
            [TRACK, TRACK, LIST]
        );
    }

    #[tokio::test]
    async fn a_like_holds_only_when_the_app_reads_it_back() {
        let (lib, _) = library(json!({ "liked": [true] }));
        assert!(lib.like(TRACK, true).await.is_ok());
        assert!(lib.like(TRACK, false).await.is_err());
        assert!(lib.like("../x", true).await.is_err());
    }

    #[tokio::test]
    async fn adding_names_a_playlist_and_tracks_by_id() {
        let (lib, asked) = library(json!({ "ok": true }));
        lib.add_to_playlist(LIST, &[TRACK.to_owned()]).await.expect("add");
        assert!(lib.add_to_playlist("x", &[TRACK.to_owned()]).await.is_err());
        let first = &asked.lock().expect("lock")[0];
        assert_eq!(first.0, "add");
        assert_eq!(first.1["playlist"], LIST);
    }
}

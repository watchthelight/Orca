// <wtl> project: orca | file: crates/catalog/src/spotify.rs | author: watchthelight </wtl>
//! The Spotify catalog through the Web API (`https://api.spotify.com/v1`).
//!
//! Limits that shape this client, from the current official docs (see the crate report):
//! - search takes `limit` 1 to 10 (the February 2026 change cut it from 50),
//! - `GET /tracks` for several ids is gone, so every id costs one `GET /tracks/{id}`,
//! - a search without `market` treats content as unavailable, so `market` is always sent,
//! - `q` is at most 250 characters.

use std::sync::Arc;

use async_trait::async_trait;
use orca_protocol::ProviderKind;
use serde_json::Value;
use url::Url;

use crate::error::CatalogError;
use crate::http::{Api, Http, Method};
use crate::library::find_text;
use crate::sanitize::{RawTrack, build_track, clean_text, normalize_isrc, safe_artwork, year_of};
use crate::token::{ClientCredentials, TokenSource};
use crate::{
    ArtistPage, ArtistRef, Catalog, CatalogTrack, Found, Library, Page, Shelf, ShelfKind,
    is_spotify_id,
};

const BASE: &str = "https://api.spotify.com/v1";
const MEDIA_TYPE: &str = "application/json";
/// The host Spotify serves cover art from.
const ARTWORK_HOSTS: [&str; 1] = ["i.scdn.co"];
/// Largest `limit` the search endpoint accepts.
const MAX_LIMIT: usize = 10;
/// Longest `q` the search endpoint accepts, in characters.
const MAX_QUERY_CHARS: usize = 250;
/// The marker Spotify puts in the body of a 429 that means a used-up quota, not a rate limit.
const QUOTA_MARKER: &str = "QUOTA_EXCEEDED";
/// The cover width asked for first.
const ARTWORK_WIDTH: u32 = 640;

/// The Spotify catalog.
#[derive(Clone, Debug)]
pub struct SpotifyCatalog {
    api: Api,
    base: Url,
    market: String,
}

impl SpotifyCatalog {
    /// A catalog that gets its tokens from `tokens`. The market is `US` until changed.
    pub fn new(tokens: Arc<dyn TokenSource>) -> Result<Self, CatalogError> {
        let base = Url::parse(BASE).map_err(|_| CatalogError::InvalidInput("bad base".into()))?;
        Ok(Self {
            api: Api::new(Http::new()?, tokens, Some(QUOTA_MARKER)),
            base,
            market: "US".into(),
        })
    }

    /// A catalog on development credentials (`ORCA_SPOTIFY_CLIENT_ID` and
    /// `ORCA_SPOTIFY_CLIENT_SECRET`). `None` when they are not set.
    pub fn from_env() -> Option<Self> {
        let tokens: Arc<dyn TokenSource> = Arc::new(ClientCredentials::spotify_from_env()?);
        Self::new(tokens).ok()
    }

    /// Sets the market (ISO 3166-1 alpha-2) that decides which tracks count as available.
    pub fn with_market(mut self, code: &str) -> Result<Self, CatalogError> {
        let ok = code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase());
        if !ok {
            return Err(CatalogError::InvalidInput("a market is two capital letters".into()));
        }
        self.market = code.to_owned();
        Ok(self)
    }

    /// Points the catalog at a mock server. Test builds only.
    #[cfg(test)]
    pub(crate) fn for_tests(tokens: Arc<dyn TokenSource>, base: &str, max_body: usize) -> Self {
        Self {
            api: Api::new(Http::for_tests(max_body), tokens, Some(QUOTA_MARKER)),
            base: Url::parse(&format!("{base}/v1")).expect("mock base"),
            market: "US".into(),
        }
    }

    fn url(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, CatalogError> {
        let mut url = Url::parse(&format!("{}{path}", self.base.as_str().trim_end_matches('/')))
            .map_err(|_| CatalogError::InvalidInput("bad path".into()))?;
        {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
            pairs.append_pair("market", &self.market);
        }
        Ok(url)
    }

    async fn run_search(&self, q: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError> {
        let limit = limit.clamp(1, MAX_LIMIT).to_string();
        let url = self.url("/search", &[("q", q), ("type", "track"), ("limit", &limit)])?;
        let response = self.api.get(&url, MEDIA_TYPE).await?;
        if response.status == 404 {
            return Ok(Vec::new());
        }
        let doc = parse(&response.body)?;
        let items = doc.pointer("/tracks/items").and_then(Value::as_array);
        Ok(items.map(|list| search_tracks(list)).unwrap_or_default())
    }
}

fn parse(body: &[u8]) -> Result<Value, CatalogError> {
    serde_json::from_slice(body)
        .map_err(|_| CatalogError::BadResponse("the answer is not JSON".into()))
}

#[async_trait]
impl Catalog for SpotifyCatalog {
    fn provider(&self) -> ProviderKind {
        ProviderKind::Spotify
    }

    fn ready(&self) -> bool {
        self.api.tokens().ready()
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let text = clean_text(query, MAX_QUERY_CHARS * 4)
            .ok_or_else(|| CatalogError::InvalidInput("the search text is empty".into()))?;
        let text: String = text.chars().take(MAX_QUERY_CHARS).collect();
        let mut found = self.run_search(&text, limit).await?;
        found.truncate(limit);
        Ok(found)
    }

    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError> {
        let Some(code) = normalize_isrc(isrc) else { return Ok(Vec::new()) };
        let mut found = self.run_search(&format!("isrc:{code}"), MAX_LIMIT).await?;
        // Keep what carries this code. A hit without any code is kept: the search matched on it.
        found.retain(|t| t.track.isrc.as_deref().is_none_or(|have| have == code));
        Ok(found)
    }

    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError> {
        if !is_spotify_id(id) {
            return Ok(None);
        }
        let url = self.url(&format!("/tracks/{id}"), &[])?;
        let response = self.api.get(&url, MEDIA_TYPE).await?;
        if response.status == 404 {
            return Ok(None);
        }
        Ok(convert_track(&parse(&response.body)?))
    }
}

// Search may return a recording twice. Playlists can intentionally repeat it.
fn search_tracks(items: &[Value]) -> Vec<CatalogTrack> {
    let mut seen = std::collections::HashSet::new();
    items
        .iter()
        .filter_map(convert_track)
        .filter(|t| t.id_in(ProviderKind::Spotify).is_some_and(|id| seen.insert(id.to_owned())))
        .collect()
}

fn convert_track(item: &Value) -> Option<CatalogTrack> {
    if item.get("is_playable").and_then(Value::as_bool) == Some(false)
        || item.get("is_local").and_then(Value::as_bool) == Some(true)
        || item.pointer("/restrictions/reason").and_then(Value::as_str).is_some()
    {
        return None;
    }
    let id = item.get("id")?.as_str()?;
    if !is_spotify_id(id) {
        return None;
    }
    let artists: Vec<String> = item
        .get("artists")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|a| a.get("name").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let album = item.get("album");
    let album_id = album.and_then(|a| a.get("id")).and_then(Value::as_str).map(str::to_owned);
    let raw = RawTrack {
        isrc: item.pointer("/external_ids/isrc").and_then(Value::as_str).map(str::to_owned),
        title: item.get("name")?.as_str()?.to_owned(),
        version: None,
        artists,
        album: album.and_then(|a| a.get("name")).and_then(Value::as_str).map(str::to_owned),
        duration_ms: item
            .get("duration_ms")
            .and_then(Value::as_u64)
            .and_then(|ms| u32::try_from(ms).ok()),
        explicit: item.get("explicit").and_then(Value::as_bool),
        year: album.and_then(|a| a.get("release_date")).and_then(Value::as_str).and_then(year_of),
    };
    let track = build_track(raw, ProviderKind::Spotify, id)?;
    let artwork =
        album.and_then(|a| a.get("images")).and_then(Value::as_array).and_then(|images| {
            let mut sized: Vec<(u32, &str)> = images
                .iter()
                .filter_map(|img| {
                    let url = img.get("url")?.as_str()?;
                    let width = u32::try_from(img.get("width")?.as_u64()?).ok()?;
                    Some((width, url))
                })
                .collect();
            sized.sort_by_key(|(width, _)| *width);
            let pick = sized.iter().find(|(w, _)| *w >= ARTWORK_WIDTH).or_else(|| sized.last())?;
            safe_artwork(pick.1, &ARTWORK_HOSTS)
        });
    Some(CatalogTrack { track, album_id, steps: None, artwork })
}

// ---------------------------------------------------------------------------------------------
// The listener's library (crate::library). Paths and limits from the official reference as of
// December 2026: playlist entries live under `/items` with the track in `item`; saving goes
// through `/me/library` with URIs, 40 at most; `/artists/{id}/top-tracks` is not open to apps
// in the Personal tier, so an artist page shows a search for the artist's tracks instead.
// ---------------------------------------------------------------------------------------------

/// Page size of the list endpoints.
const LIST_LIMIT: usize = 50;
/// Page size of a playlist's entries.
const PLAYLIST_LIMIT: usize = 100;
/// Largest number of URIs `/me/library` takes in one call.
const LIBRARY_URIS: usize = 40;
/// Largest number of URIs one call adds to a playlist.
const PLAYLIST_URIS: usize = 100;
/// Albums an artist page shows: the most `/artists/{id}/albums` gives at once.
const ARTIST_ALBUMS: usize = 10;

impl SpotifyCatalog {
    async fn read(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<Value>, CatalogError> {
        let url = self.url(path, query)?;
        let response = self.api.get(&url, MEDIA_TYPE).await?;
        if response.status == 404 {
            return Ok(None);
        }
        parse(&response.body).map(Some)
    }

    async fn change(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        json: Option<Value>,
    ) -> Result<(), CatalogError> {
        let url = self.url(path, query)?;
        let body = json.map(|value| (MEDIA_TYPE, value.to_string().into_bytes()));
        let response = self.api.write(method, &url, MEDIA_TYPE, body).await?;
        if response.status == 404 {
            return Err(CatalogError::Status(404));
        }
        Ok(())
    }
}

/// The offset a page asked with `from` starts at.
fn offset_of(from: Option<&str>) -> Result<usize, CatalogError> {
    from.map_or(Ok(0), |text| {
        text.parse().map_err(|_| CatalogError::InvalidInput("not a place in the list".into()))
    })
}

/// Where the page after this one starts, from a Spotify paging object.
fn next_of(paging: &Value, offset: usize, got: usize) -> Option<String> {
    let total = paging.get("total").and_then(Value::as_u64)?;
    let next = offset.checked_add(got)?;
    (paging.get("next").is_some_and(|n| !n.is_null()) && (next as u64) < total && got > 0)
        .then(|| next.to_string())
}

fn picture_of(item: &Value) -> Option<String> {
    let images = item.get("images").and_then(Value::as_array)?;
    let mut sized: Vec<(u32, &str)> = images
        .iter()
        .filter_map(|img| {
            let url = img.get("url")?.as_str()?;
            let width = img.get("width").and_then(Value::as_u64).map_or(0, |w| w as u32);
            Some((width, url))
        })
        .collect();
    sized.sort_by_key(|(width, _)| *width);
    let pick = sized.iter().find(|(w, _)| *w >= 300).or_else(|| sized.last())?;
    safe_artwork(pick.1, &ARTWORK_HOSTS)
}

fn names_of(list: Option<&Value>) -> Option<String> {
    let names: Vec<&str> =
        list?.as_array()?.iter().filter_map(|a| a.get("name").and_then(Value::as_str)).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn playlist_shelf(item: &Value, me: Option<&str>) -> Option<Shelf> {
    let id = item.get("id")?.as_str()?;
    if !is_spotify_id(id) {
        return None;
    }
    let owner = item.get("owner");
    let owner_id = owner.and_then(|o| o.get("id")).and_then(Value::as_str);
    let collaborative = item.get("collaborative").and_then(Value::as_bool).unwrap_or(false);
    let count = item
        .pointer("/items/total")
        .or_else(|| item.pointer("/tracks/total"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    Some(Shelf {
        kind: ShelfKind::Playlist,
        id: id.to_owned(),
        name: clean_text(item.get("name")?.as_str()?, 200)?,
        by: owner
            .and_then(|o| o.get("display_name"))
            .and_then(Value::as_str)
            .and_then(|n| clean_text(n, 100)),
        count,
        artwork: picture_of(item),
        editable: collaborative || (me.is_some() && owner_id == me),
    })
}

fn album_shelf(item: &Value) -> Option<Shelf> {
    let id = item.get("id")?.as_str()?;
    if !is_spotify_id(id) {
        return None;
    }
    Some(Shelf {
        kind: ShelfKind::Album,
        id: id.to_owned(),
        name: clean_text(item.get("name")?.as_str()?, 200)?,
        by: names_of(item.get("artists")).and_then(|n| clean_text(&n, 200)),
        count: item.get("total_tracks").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
        artwork: picture_of(item),
        editable: false,
    })
}

fn artist_ref(item: &Value) -> Option<ArtistRef> {
    let id = item.get("id")?.as_str()?;
    if !is_spotify_id(id) {
        return None;
    }
    Some(ArtistRef {
        id: id.to_owned(),
        name: clean_text(item.get("name")?.as_str()?, 200)?,
        artwork: picture_of(item),
    })
}

/// Who the signed-in listener is, to tell their own playlists from ones they follow.
async fn my_id(catalog: &SpotifyCatalog) -> Option<String> {
    let me = catalog.read("/me", &[]).await.ok()??;
    me.get("id").and_then(Value::as_str).map(str::to_owned)
}

fn track_uris(ids: &[String]) -> Result<Vec<String>, CatalogError> {
    ids.iter()
        .map(|id| {
            is_spotify_id(id)
                .then(|| format!("spotify:track:{id}"))
                .ok_or_else(|| CatalogError::InvalidInput("not a Spotify track id".into()))
        })
        .collect()
}

#[async_trait]
impl Library for SpotifyCatalog {
    fn provider(&self) -> ProviderKind {
        ProviderKind::Spotify
    }

    async fn playlists(&self, from: Option<&str>) -> Result<Page<Shelf>, CatalogError> {
        let offset = offset_of(from)?;
        let (limit, at) = (LIST_LIMIT.to_string(), offset.to_string());
        let Some(doc) = self.read("/me/playlists", &[("limit", &limit), ("offset", &at)]).await?
        else {
            return Ok(Page::last(Vec::new()));
        };
        let me = my_id(self).await;
        let raw = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        let items: Vec<Shelf> =
            raw.iter().filter_map(|item| playlist_shelf(item, me.as_deref())).collect();
        Ok(Page { next: next_of(&doc, offset, raw.len()), items })
    }

    async fn albums(&self, from: Option<&str>) -> Result<Page<Shelf>, CatalogError> {
        let offset = offset_of(from)?;
        let (limit, at) = (LIST_LIMIT.to_string(), offset.to_string());
        let Some(doc) = self.read("/me/albums", &[("limit", &limit), ("offset", &at)]).await?
        else {
            return Ok(Page::last(Vec::new()));
        };
        let raw = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        let items = raw.iter().filter_map(|entry| album_shelf(entry.get("album")?)).collect();
        Ok(Page { next: next_of(&doc, offset, raw.len()), items })
    }

    async fn tracks(
        &self,
        kind: ShelfKind,
        id: &str,
        from: Option<&str>,
    ) -> Result<Page<CatalogTrack>, CatalogError> {
        let offset = offset_of(from)?;
        let at = offset.to_string();
        if kind != ShelfKind::Liked && !is_spotify_id(id) {
            return Err(CatalogError::InvalidInput("not a Spotify id".into()));
        }
        match kind {
            ShelfKind::Liked => {
                let limit = LIST_LIMIT.to_string();
                let Some(doc) =
                    self.read("/me/tracks", &[("limit", &limit), ("offset", &at)]).await?
                else {
                    return Ok(Page::last(Vec::new()));
                };
                let raw = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                let items =
                    raw.iter().filter_map(|entry| convert_track(entry.get("track")?)).collect();
                Ok(Page { next: next_of(&doc, offset, raw.len()), items })
            }
            ShelfKind::Playlist => {
                let limit = PLAYLIST_LIMIT.to_string();
                let path = format!("/playlists/{id}/items");
                let Some(doc) = self.read(&path, &[("limit", &limit), ("offset", &at)]).await?
                else {
                    return Ok(Page::last(Vec::new()));
                };
                let raw = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                // Episodes and local files are left out: Orca plays catalog tracks.
                let items = raw
                    .iter()
                    .filter_map(|entry| entry.get("item").or_else(|| entry.get("track")))
                    .filter(|item| {
                        item.get("type").and_then(Value::as_str).is_none_or(|t| t == "track")
                    })
                    .filter_map(convert_track)
                    .collect();
                Ok(Page { next: next_of(&doc, offset, raw.len()), items })
            }
            ShelfKind::Album => {
                // The album's own tracks leave the album out; it is read once and put back in,
                // so that each track carries its cover and year.
                let Some(album) = self.read(&format!("/albums/{id}"), &[]).await? else {
                    return Ok(Page::last(Vec::new()));
                };
                let limit = LIST_LIMIT.to_string();
                let path = format!("/albums/{id}/tracks");
                let Some(doc) = self.read(&path, &[("limit", &limit), ("offset", &at)]).await?
                else {
                    return Ok(Page::last(Vec::new()));
                };
                let mut bare = album.clone();
                if let Some(object) = bare.as_object_mut() {
                    object.remove("tracks");
                }
                let raw = doc.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                let items = raw
                    .into_iter()
                    .filter_map(|mut item| {
                        item.as_object_mut()?.insert("album".into(), bare.clone());
                        convert_track(&item)
                    })
                    .collect::<Vec<_>>();
                let got = doc.get("items").and_then(Value::as_array).map_or(0, Vec::len);
                Ok(Page { next: next_of(&doc, offset, got), items })
            }
        }
    }

    async fn find(&self, query: &str) -> Result<Found, CatalogError> {
        let text = find_text(query)?;
        let limit = MAX_LIMIT.to_string();
        let doc = self
            .read("/search", &[("q", &text), ("type", "track,album,artist"), ("limit", &limit)])
            .await?
            .unwrap_or(Value::Null);
        let list = |pointer: &str| {
            doc.pointer(pointer).and_then(Value::as_array).cloned().unwrap_or_default()
        };
        Ok(Found {
            tracks: search_tracks(&list("/tracks/items")),
            albums: list("/albums/items").iter().filter_map(album_shelf).collect(),
            artists: list("/artists/items").iter().filter_map(artist_ref).collect(),
        })
    }

    async fn artist(&self, id: &str) -> Result<ArtistPage, CatalogError> {
        if !is_spotify_id(id) {
            return Err(CatalogError::InvalidInput("not a Spotify id".into()));
        }
        let artist = self
            .read(&format!("/artists/{id}"), &[])
            .await?
            .and_then(|doc| artist_ref(&doc))
            .ok_or(CatalogError::Status(404))?;
        let limit = ARTIST_ALBUMS.to_string();
        let albums = self
            .read(
                &format!("/artists/{id}/albums"),
                &[("include_groups", "album,single"), ("limit", &limit)],
            )
            .await?
            .and_then(|doc| doc.get("items").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(album_shelf)
            .collect();
        // Top tracks are not open to this app; the artist's tracks by search stand in, kept to
        // the ones that name this artist.
        let quoted = format!("artist:\"{}\"", artist.name.replace('"', ""));
        let mut top = self.run_search(&quoted, MAX_LIMIT).await.unwrap_or_default();
        top.retain(|t| t.track.artists.iter().any(|name| name == &artist.name));
        Ok(ArtistPage { artist, top, albums })
    }

    async fn liked(&self, ids: &[String]) -> Result<Vec<bool>, CatalogError> {
        let mut answers = Vec::with_capacity(ids.len());
        for chunk in track_uris(ids)?.chunks(LIBRARY_URIS) {
            let uris = chunk.join(",");
            let doc = self.read("/me/library/contains", &[("uris", &uris)]).await?;
            let list = doc.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
            answers.extend(
                (0..chunk.len()).map(|at| list.get(at).and_then(Value::as_bool).unwrap_or(false)),
            );
        }
        Ok(answers)
    }

    async fn like(&self, id: &str, on: bool) -> Result<(), CatalogError> {
        let uris = track_uris(&[id.to_owned()])?.join(",");
        let method = if on { Method::Put } else { Method::Delete };
        self.change(method, "/me/library", &[("uris", &uris)], None).await
    }

    async fn add_to_playlist(&self, playlist: &str, ids: &[String]) -> Result<(), CatalogError> {
        if !is_spotify_id(playlist) {
            return Err(CatalogError::InvalidInput("not a Spotify playlist id".into()));
        }
        for chunk in track_uris(ids)?.chunks(PLAYLIST_URIS) {
            let body = serde_json::json!({ "uris": chunk });
            self.change(Method::Post, &format!("/playlists/{playlist}/items"), &[], Some(body))
                .await?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use orca_protocol::Validate;

    use super::*;
    use crate::testutil::{MockReply, MockServer, Recorded, StaticToken};

    const LULLABY: &str = "2hLRXbh7TwezpksciMibG1";
    const OTHER: &str = "4cCoZML1dPIQxNjOwDmJGf";

    fn item(id: &str, name: &str, isrc: Option<&str>, ms: u64) -> String {
        let ids =
            isrc.map(|i| format!("\"external_ids\":{{\"isrc\":\"{i}\"}},")).unwrap_or_default();
        format!(
            "{{\"id\":\"{id}\",\"name\":\"{name}\",\"duration_ms\":{ms},\"explicit\":false,{ids}\
             \"artists\":[{{\"id\":\"x\",\"name\":\"C418\"}}],\
             \"album\":{{\"id\":\"alb1\",\"name\":\"Minecraft - Volume Alpha\",\"release_date\":\"2011-03-04\",\
             \"images\":[{{\"url\":\"https://i.scdn.co/image/big\",\"width\":640,\"height\":640}},\
             {{\"url\":\"https://i.scdn.co/image/small\",\"width\":64,\"height\":64}}]}}}}"
        )
    }

    fn search_doc(items: &[String]) -> String {
        format!("{{\"tracks\":{{\"items\":[{}],\"total\":{}}}}}", items.join(","), items.len())
    }

    fn catalog(server: &MockServer) -> SpotifyCatalog {
        SpotifyCatalog::for_tests(StaticToken::new("tok"), &server.base(), 64 * 1024)
    }

    #[tokio::test]
    async fn search_reads_every_field_and_sends_market_and_limit() {
        let server = MockServer::start(|_| {
            MockReply::json(
                200,
                &search_doc(&[
                    item(LULLABY, "Subwoofer Lullaby", Some("TCAAW1157071"), 208_562),
                    "null".into(),
                ]),
            )
        })
        .await;
        let found = catalog(&server).search("Subwoofer Lullaby C418", 50).await.expect("search");
        assert_eq!(found.len(), 1);
        let t = &found[0];
        assert_eq!(t.id_in(ProviderKind::Spotify), Some(LULLABY));
        assert_eq!(t.track.title, "Subwoofer Lullaby");
        assert_eq!(t.track.artists, ["C418"]);
        assert_eq!(t.track.isrc.as_deref(), Some("TCAAW1157071"));
        assert_eq!(t.track.duration_ms, 208_562);
        assert_eq!(t.track.year, Some(2011));
        assert_eq!(t.album_id.as_deref(), Some("alb1"));
        assert_eq!(t.steps, None);
        assert_eq!(t.artwork.as_deref(), Some("https://i.scdn.co/image/big"));
        assert!(t.track.validate().is_ok());

        let seen = server.requests();
        assert_eq!(seen[0].path(), "/v1/search");
        assert_eq!(seen[0].query("q").as_deref(), Some("Subwoofer Lullaby C418"));
        assert_eq!(seen[0].query("type").as_deref(), Some("track"));
        assert_eq!(seen[0].query("limit").as_deref(), Some("10"));
        assert_eq!(seen[0].query("market").as_deref(), Some("US"));
        assert_eq!(seen[0].header("authorization").as_deref(), Some("Bearer tok-1"));
    }

    #[tokio::test]
    async fn long_queries_are_cut_to_250_characters() {
        let server = MockServer::start(|_| MockReply::json(200, &search_doc(&[]))).await;
        catalog(&server).search(&"a".repeat(400), 3).await.expect("search");
        assert_eq!(server.requests()[0].query("q").map(|q| q.chars().count()), Some(250));
        assert_eq!(server.requests()[0].query("limit").as_deref(), Some("3"));
    }

    #[tokio::test]
    async fn empty_text_and_zero_limit_make_no_call() {
        let server = MockServer::start(|_| MockReply::json(200, &search_doc(&[]))).await;
        let spotify = catalog(&server);
        assert!(matches!(spotify.search("   ", 3).await, Err(CatalogError::InvalidInput(_))));
        assert!(spotify.search("x", 0).await.expect("search").is_empty());
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn isrc_search_uses_the_filter_and_keeps_matching_codes() {
        let server = MockServer::start(|_| {
            MockReply::json(
                200,
                &search_doc(&[
                    item(LULLABY, "Subwoofer Lullaby", Some("TCAAW1157071"), 208_562),
                    item(OTHER, "Other", Some("TCAAW1157099"), 100_000),
                ]),
            )
        })
        .await;
        let found = catalog(&server).by_isrc("tcaaw1157071").await.expect("lookup");
        assert_eq!(found.len(), 1);
        assert_eq!(server.requests()[0].query("q").as_deref(), Some("isrc:TCAAW1157071"));
        let spotify = catalog(&server);
        assert!(spotify.by_isrc("nope").await.expect("lookup").is_empty());
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn by_id_reads_one_track_and_refuses_bad_ids() {
        let server = MockServer::start(|request| {
            if request.path() == format!("/v1/tracks/{LULLABY}") {
                MockReply::json(
                    200,
                    &item(LULLABY, "Subwoofer Lullaby", Some("TCAAW1157071"), 208_562),
                )
            } else {
                MockReply::json(404, "{}")
            }
        })
        .await;
        let spotify = catalog(&server);
        let found = spotify.by_id(LULLABY).await.expect("lookup").expect("found");
        assert_eq!(found.track.title, "Subwoofer Lullaby");
        assert!(spotify.by_id(OTHER).await.expect("lookup").is_none());
        let calls = server.requests().len();
        for bad in ["", "short", "../etc/passwd", "2hLRXbh7TwezpksciMibG1/extra"] {
            assert!(spotify.by_id(bad).await.expect("no error").is_none(), "{bad:?}");
        }
        assert_eq!(server.requests().len(), calls);
    }

    #[tokio::test]
    async fn hostile_items_are_dropped() {
        let server = MockServer::start(|_| {
            let no_duration = item(LULLABY, "No duration", None, 0);
            let bad_id = item("../x", "Bad id", None, 1000);
            let bad_art =
                item(OTHER, "Art", None, 1000).replace("https://i.scdn.co", "https://evil.example");
            MockReply::json(200, &search_doc(&[no_duration, bad_id, bad_art]))
        })
        .await;
        let found = catalog(&server).search("x", 5).await.expect("search");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].track.title, "Art");
        assert_eq!(found[0].artwork, None);
    }

    #[tokio::test]
    async fn the_market_is_a_parameter() {
        let server = MockServer::start(|_| MockReply::json(200, &search_doc(&[]))).await;
        let spotify = catalog(&server).with_market("DE").expect("valid");
        spotify.search("x", 1).await.expect("search");
        assert_eq!(server.requests()[0].query("market").as_deref(), Some("DE"));
        assert!(catalog(&server).with_market("de").is_err());
    }

    #[tokio::test]
    async fn a_401_refreshes_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let server = MockServer::start(move |request| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                return MockReply::json(401, "{}");
            }
            assert_eq!(request.header("authorization").as_deref(), Some("Bearer tok-2"));
            MockReply::json(200, &search_doc(&[]))
        })
        .await;
        catalog(&server).search("x", 1).await.expect("search");
    }

    #[tokio::test(start_paused = true)]
    async fn a_429_with_a_short_retry_after_is_waited_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let server = MockServer::start(move |_| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                MockReply::json(429, "{}").with_header("Retry-After", "2")
            } else {
                MockReply::json(200, &search_doc(&[]))
            }
        })
        .await;
        catalog(&server).search("x", 1).await.expect("search");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_quota_429_is_not_retried() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let server = MockServer::start(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            MockReply::json(429, "{\"error\":{\"status\":429,\"reason\":\"QUOTA_EXCEEDED\"}}")
                .with_header("Retry-After", "86400")
        })
        .await;
        let error = catalog(&server).search("x", 1).await.expect_err("quota");
        assert_eq!(error, CatalogError::QuotaExceeded { retry_after_secs: Some(86_400) });
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_oversized_answer_is_refused() {
        let server = MockServer::start(|_| {
            MockReply::json(200, &format!("{{\"pad\":\"{}\"}}", "x".repeat(5000)))
        })
        .await;
        let spotify = SpotifyCatalog::for_tests(StaticToken::new("tok"), &server.base(), 1024);
        assert_eq!(
            spotify.search("x", 1).await.expect_err("too large"),
            CatalogError::TooLarge(1024)
        );
    }

    #[test]
    fn ready_follows_the_token_source() {
        let spotify = SpotifyCatalog::new(StaticToken::new("t")).expect("catalog");
        assert!(spotify.ready());
        assert_eq!(Catalog::provider(&spotify), ProviderKind::Spotify);
        assert_eq!(Library::provider(&spotify), ProviderKind::Spotify);
    }
    // --- the listener's library ---

    const LIST: &str = "37i9dQZF1DXcBWIGoYBM5M";
    const MINE: &str = "1A2B3C4D5E6F7G8H9I0J1K";

    #[tokio::test]
    async fn library_pages_skip_unavailable_tracks_but_count_their_offsets() {
        use serde_json::json;
        let server = MockServer::start(|request| {
            let track = |id, name| {
                serde_json::from_str::<Value>(&item(id, name, None, 211_000)).expect("fixture")
            };
            let first = track(LULLABY, "First");
            let second = track(OTHER, "Second");
            if request.path() == format!("/v1/albums/{LIST}") {
                return MockReply::json(200, &json!({"id":LIST, "name":"Record"}).to_string());
            }
            let wrap = |song: Value| match request.path() {
                "/v1/me/tracks" => json!({"track":song}),
                path if path.ends_with("/items") => json!({"item":song}),
                _ => song,
            };
            let mut blocked = second.clone();
            blocked["is_playable"] = json!(false);
            let mut local = first.clone();
            local["is_local"] = json!(true);
            let page = match request.query("offset").as_deref() {
                Some("0") => {
                    json!({"items":[wrap(first), wrap(blocked), wrap(local), wrap(Value::Null)],
                    "total":5, "next":"more"})
                }
                Some("4") => json!({"items":[wrap(second)], "total":5, "next":null}),
                _ => return MockReply::json(400, "{}"),
            };
            MockReply::json(200, &page.to_string())
        })
        .await;
        let library = catalog(&server);
        for kind in [ShelfKind::Liked, ShelfKind::Playlist, ShelfKind::Album] {
            let a = library.tracks(kind, LIST, None).await.expect("first page");
            assert_eq!(a.items.len(), 1);
            assert_eq!(a.items[0].track.title, "First");
            assert_eq!(a.next.as_deref(), Some("4"));
            let b = library.tracks(kind, LIST, a.next.as_deref()).await.expect("second page");
            assert_eq!(b.items.len(), 1);
            assert_eq!(b.items[0].track.title, "Second");
            if kind == ShelfKind::Album {
                assert_eq!(b.items[0].track.album.as_deref(), Some("Record"));
            }
            assert_eq!(b.next, None);
        }
    }

    #[tokio::test]
    async fn library_search_keeps_distinct_recordings_and_playlists_keep_repeats() {
        let server = MockServer::start(|request| {
            let one = item(LULLABY, "Same", None, 222_000);
            let two = item(OTHER, "Same", None, 222_000);
            if request.path() == "/v1/search" {
                MockReply::json(200, &search_doc(&[one.clone(), one, two]))
            } else {
                MockReply::json(
                    200,
                    &format!(r#"{{"items":[{{"item":{one}}},{{"item":{one}}}],"next":null}}"#),
                )
            }
        })
        .await;
        let library = catalog(&server);
        let found = library.find("Same").await.expect("search");
        let ids: Vec<_> =
            found.tracks.iter().filter_map(|t| t.id_in(ProviderKind::Spotify)).collect();
        assert_eq!(ids, [LULLABY, OTHER]);
        let playlist = library.tracks(ShelfKind::Playlist, LIST, None).await.expect("playlist");
        assert_eq!(playlist.items.len(), 2);
    }

    fn library_router(request: &Recorded) -> MockReply {
        match request.path() {
            "/v1/me" => MockReply::json(200, "{\"id\":\"me-user\"}"),
            "/v1/me/playlists" => MockReply::json(
                200,
                &format!(
                    "{{\"items\":[\
                     {{\"id\":\"{MINE}\",\"name\":\"Mine\",\"collaborative\":false,\"owner\":{{\"id\":\"me-user\",\"display_name\":\"Me\"}},\"items\":{{\"total\":3}},\"images\":[]}},\
                     {{\"id\":\"{LIST}\",\"name\":\"Followed\",\"collaborative\":false,\"owner\":{{\"id\":\"someone\",\"display_name\":\"Someone\"}},\"tracks\":{{\"total\":40}},\
                     \"images\":[{{\"url\":\"https://i.scdn.co/image/p\",\"width\":300}}]}},\
                     {{\"id\":\"../bad\",\"name\":\"Bad\"}}],\
                     \"total\":120,\"next\":\"https://api.spotify.com/v1/me/playlists?offset=50\"}}"
                ),
            ),
            path if path == format!("/v1/playlists/{LIST}/items") => MockReply::json(
                200,
                &format!(
                    "{{\"items\":[{{\"item\":{}}},{{\"item\":{{\"type\":\"episode\",\"id\":\"{OTHER}\"}}}}],\"total\":2,\"next\":null}}",
                    item(LULLABY, "Subwoofer Lullaby", Some("TCAAW1157071"), 208_562)
                ),
            ),
            "/v1/me/library/contains" => MockReply::json(200, "[true,false]"),
            _ => MockReply::json(200, "{\"snapshot_id\":\"s\"}"),
        }
    }

    #[tokio::test]
    async fn playlists_tell_own_from_followed_and_page_by_offset() {
        let server = MockServer::start(library_router).await;
        let page = catalog(&server).playlists(None).await.expect("playlists");
        assert_eq!(page.items.len(), 2);
        assert_eq!((page.items[0].name.as_str(), page.items[0].editable), ("Mine", true));
        assert_eq!(page.items[0].count, Some(3));
        assert_eq!((page.items[1].name.as_str(), page.items[1].editable), ("Followed", false));
        assert_eq!(page.items[1].count, Some(40));
        assert_eq!(page.items[1].artwork.as_deref(), Some("https://i.scdn.co/image/p"));
        assert_eq!(page.next.as_deref(), Some("3"));
        let seen = server.requests();
        assert_eq!(seen[0].query("limit").as_deref(), Some("50"));
        assert_eq!(seen[0].query("offset").as_deref(), Some("0"));
    }

    #[tokio::test]
    async fn playlist_entries_read_item_and_leave_out_episodes() {
        let server = MockServer::start(library_router).await;
        let page = catalog(&server).tracks(ShelfKind::Playlist, LIST, None).await.expect("tracks");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].track.title, "Subwoofer Lullaby");
        assert_eq!(page.next, None);
        assert!(catalog(&server).tracks(ShelfKind::Playlist, "../x", None).await.is_err());
    }

    #[tokio::test]
    async fn likes_and_playlist_additions_send_uris() {
        let server = MockServer::start(library_router).await;
        let spotify = catalog(&server);
        let ids = vec![LULLABY.to_owned(), OTHER.to_owned()];
        assert_eq!(spotify.liked(&ids).await.expect("contains"), [true, false]);
        spotify.like(LULLABY, true).await.expect("like");
        spotify.like(LULLABY, false).await.expect("unlike");
        spotify.add_to_playlist(MINE, &ids).await.expect("add");
        let seen = server.requests();
        let uris = format!("spotify:track:{LULLABY},spotify:track:{OTHER}");
        assert_eq!(seen[0].query("uris").as_deref(), Some(uris.as_str()));
        assert_eq!((seen[1].method.as_str(), seen[1].path()), ("PUT", "/v1/me/library"));
        assert_eq!(seen[1].query("uris"), Some(format!("spotify:track:{LULLABY}")));
        assert_eq!((seen[2].method.as_str(), seen[2].path()), ("DELETE", "/v1/me/library"));
        assert_eq!(seen[3].method, "POST");
        assert_eq!(seen[3].path(), format!("/v1/playlists/{MINE}/items"));
        let body: Value = serde_json::from_str(&seen[3].body).expect("json body");
        assert_eq!(body["uris"][1], format!("spotify:track:{OTHER}"));
        // A bad id is refused before anything is sent.
        let before = server.requests().len();
        assert!(spotify.like("../x", true).await.is_err());
        assert_eq!(server.requests().len(), before);
    }
}

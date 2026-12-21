// <wtl> project: orca | file: crates/catalog/src/tidal.rs | author: watchthelight </wtl>
//! The TIDAL catalog through the official API (`https://openapi.tidal.com/v2`, JSON:API).
//!
//! Calls used, all measured live in `docs/research/provider-capabilities.md`:
//! - `GET /searchResults?filter[query]=...&include=tracks` for the relevance order,
//! - `GET /tracks?filter[id]=...` and `GET /tracks?filter[isrc]=...` with artists and albums,
//! - `GET /albums/{id}/relationships/items` for the play order inside an album.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use orca_protocol::ProviderKind;
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::error::CatalogError;
use crate::http::{Api, Http, Method, Response};
use crate::library::find_text;
use crate::sanitize::{
    RawTrack, build_track, clean_text, normalize_isrc, parse_iso_duration_ms, safe_artwork,
    safe_id, year_of,
};
use crate::token::{ClientCredentials, TokenSource};
use crate::{ArtistPage, ArtistRef, Catalog, CatalogTrack, Found, Library, Page, Shelf, ShelfKind};

const BASE: &str = "https://openapi.tidal.com/v2";
const MEDIA_TYPE: &str = "application/vnd.api+json";
/// The hosts TIDAL serves cover art from.
const ARTWORK_HOSTS: [&str; 1] = ["resources.tidal.com"];
/// The cover width asked for first: the smallest file that is at least this wide.
const ARTWORK_WIDTH: u32 = 640;
/// Most ids one `filter[id]` call takes (from the OpenAPI document, version 2026.12.10.1).
const MAX_IDS_PER_CALL: usize = 20;
/// Longest search text the API takes.
const MAX_QUERY_CHARS: usize = 256;
/// Pages of one ISRC lookup that are read.
const ISRC_PAGES: usize = 2;
/// Tracks of one ISRC lookup that get an album position.
const ISRC_CANDIDATES: usize = 10;
/// Pages of one album that are read while looking for a track.
const ALBUM_PAGES: usize = 25;
const TRACK_INCLUDE: &str = "artists,albums,albums.coverArt";

/// The TIDAL catalog.
#[derive(Clone, Debug)]
pub struct TidalCatalog {
    api: Api,
    base: Url,
    country: String,
}

impl TidalCatalog {
    /// A catalog that gets its tokens from `tokens`. The country code is `US` until changed.
    pub fn new(tokens: Arc<dyn TokenSource>) -> Result<Self, CatalogError> {
        let base = Url::parse(BASE).map_err(|_| CatalogError::InvalidInput("bad base".into()))?;
        Ok(Self { api: Api::new(Http::new()?, tokens, None), base, country: "US".to_owned() })
    }

    /// A catalog on the development credentials in `ORCA_TIDAL_CLIENT_ID` and
    /// `ORCA_TIDAL_CLIENT_SECRET`. `None` when they are not set.
    pub fn from_env() -> Option<Self> {
        let tokens: Arc<dyn TokenSource> = Arc::new(ClientCredentials::tidal_from_env()?);
        Self::new(tokens).ok()
    }

    /// Sets the country code (ISO 3166-1 alpha-2). The API takes it as `countryCode` and decides
    /// from it which tracks exist. Nothing else in this crate depends on it.
    pub fn with_country(mut self, code: &str) -> Result<Self, CatalogError> {
        let ok = code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase());
        if !ok {
            return Err(CatalogError::InvalidInput("a country code is two capital letters".into()));
        }
        self.country = code.to_owned();
        Ok(self)
    }

    /// Points the catalog at a mock server. Test builds only.
    #[cfg(test)]
    pub(crate) fn for_tests(tokens: Arc<dyn TokenSource>, base: &str, max_body: usize) -> Self {
        Self {
            api: Api::new(Http::for_tests(max_body), tokens, None),
            base: Url::parse(&format!("{base}/v2")).expect("mock base"),
            country: "US".to_owned(),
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
            pairs.append_pair("countryCode", &self.country);
        }
        Ok(url)
    }

    /// Resolves a `links.next` value, which the API gives as a path.
    fn next_page(&self, next: &str) -> Option<Url> {
        if !next.starts_with('/') || next.starts_with("//") {
            return None;
        }
        let prefix = self.base.path().trim_end_matches('/');
        let joined = if next.starts_with(&format!("{prefix}/")) {
            let mut origin = self.base.clone();
            origin.set_path("");
            format!("{}{next}", origin.as_str().trim_end_matches('/'))
        } else {
            format!("{}{next}", self.base.as_str().trim_end_matches('/'))
        };
        let url = Url::parse(&joined).ok()?;
        (url.host_str() == self.base.host_str() && url.scheme() == self.base.scheme())
            .then_some(url)
    }

    async fn get_doc(&self, url: &Url) -> Result<Option<Doc>, CatalogError> {
        let response = self.api.get(url, MEDIA_TYPE).await?;
        if response.status == 404 {
            return Ok(None);
        }
        parse_doc(&response).map(Some)
    }

    /// Fetches full track records for ids, in the order given.
    async fn tracks_by_ids(&self, ids: &[String]) -> Result<Vec<CatalogTrack>, CatalogError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let joined = ids.join(",");
        let url = self.url("/tracks", &[("filter[id]", &joined), ("include", TRACK_INCLUDE)])?;
        let Some(doc) = self.get_doc(&url).await? else { return Ok(Vec::new()) };
        // The API can return the records in any order and only once per
        // ID. A relationship may name the same recording more than once.
        let found = convert_tracks(&doc);
        Ok(ids
            .iter()
            .filter_map(|id| {
                found.iter().find(|t| t.id_in(ProviderKind::Tidal) == Some(id.as_str())).cloned()
            })
            .collect())
    }

    /// The play order of one album: `(volume, track number, track id)` for every item.
    async fn album_items(&self, album_id: &str) -> Result<Vec<(u32, u32, String)>, CatalogError> {
        let Some(album_id) = safe_id(album_id) else { return Ok(Vec::new()) };
        let mut url = self.url(&format!("/albums/{album_id}/relationships/items"), &[])?;
        let mut items = Vec::new();
        let mut positions = std::collections::HashSet::new();
        for _ in 0..ALBUM_PAGES {
            let Some(doc) = self.get_doc(&url).await? else { return Ok(Vec::new()) };
            for entry in as_list(&doc.data) {
                let Some((volume, track)) = album_position(&entry) else {
                    return Ok(Vec::new());
                };
                let Some(id) = entry.get("id").and_then(Value::as_str).and_then(safe_id) else {
                    return Ok(Vec::new());
                };
                // A missing item or overlapping pages can shift every later skip.
                if !positions.insert((volume, track)) {
                    return Ok(Vec::new());
                }
                items.push((volume, track, id));
            }
            let Some(next) = doc.links.and_then(|l| l.next) else { return Ok(items) };
            let Some(page) = self.next_page(&next) else { return Ok(Vec::new()) };
            url = page;
        }
        // The page limit was reached with more of the album still missing.
        Ok(Vec::new())
    }

    /// Fills in `steps` from the album's play order. Errors leave `steps` empty, since the track
    /// itself is still valid.
    async fn add_steps(
        &self,
        tracks: &mut [CatalogTrack],
        cache: &mut HashMap<String, Vec<(u32, u32, String)>>,
    ) {
        for track in tracks {
            let (Some(album), Some(id)) =
                (track.album_id.clone(), track.id_in(ProviderKind::Tidal).map(str::to_owned))
            else {
                continue;
            };
            if !cache.contains_key(&album) {
                match self.album_items(&album).await {
                    Ok(items) => {
                        cache.insert(album.clone(), items);
                    }
                    Err(_) => continue,
                }
            }
            track.steps = cache.get(&album).and_then(|items| steps_of(items, &id));
        }
    }
}

/// Album positions are one-based. A non-track item makes a skip count unsafe.
fn album_position(entry: &Value) -> Option<(u32, u32)> {
    if entry.get("type")?.as_str()? != "tracks" {
        return None;
    }
    let meta = entry.get("meta")?;
    let number = |key: &str| u32::try_from(meta.get(key)?.as_u64()?).ok().filter(|n| *n > 0);
    Some((number("volumeNumber")?, number("trackNumber")?))
}

/// The place of `track_id` in the play order, counted from 0. A gap
/// after the target cannot change how many presses it takes to get there.
fn steps_of(items: &[(u32, u32, String)], track_id: &str) -> Option<u32> {
    let mut matches = items.iter().filter(|(_, _, id)| id == track_id);
    let (volume, number, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let mut preceding: Vec<_> =
        items.iter().map(|(v, n, _)| (*v, *n)).filter(|pos| *pos <= (*volume, *number)).collect();
    preceding.sort_unstable();
    let mut previous = (1u32, 0u32);
    for &(disc, track) in &preceding {
        let next = disc == previous.0 && previous.1.checked_add(1) == Some(track);
        let new_disc = previous.1 > 0 && previous.0.checked_add(1) == Some(disc) && track == 1;
        if !next && !new_disc {
            return None;
        }
        previous = (disc, track);
    }
    u32::try_from(preceding.len() - 1).ok()
}

#[async_trait]
impl Catalog for TidalCatalog {
    fn provider(&self) -> ProviderKind {
        ProviderKind::Tidal
    }

    fn ready(&self) -> bool {
        self.api.tokens().ready()
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError> {
        let text: String = query.chars().take(MAX_QUERY_CHARS).collect();
        let text = clean_text(&text, MAX_QUERY_CHARS * 4)
            .ok_or_else(|| CatalogError::InvalidInput("the search text is empty".into()))?;
        if limit == 0 {
            return Ok(Vec::new());
        }
        let url = self.url("/searchResults", &[("filter[query]", &text), ("include", "tracks")])?;
        let Some(doc) = self.get_doc(&url).await? else { return Ok(Vec::new()) };
        // The relevance order is in the relationship linkage, not in `included`.
        let ranked: Vec<String> = as_list(&doc.data)
            .first()
            .and_then(|hit| hit.pointer("/relationships/tracks/data"))
            .map(as_list)
            .unwrap_or_default()
            .iter()
            .filter_map(|entry| entry.get("id").and_then(Value::as_str))
            .filter_map(safe_id)
            .take(limit.min(MAX_IDS_PER_CALL))
            .collect();
        let mut tracks = self.tracks_by_ids(&ranked).await?;
        tracks.truncate(limit);
        Ok(tracks)
    }

    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError> {
        let Some(code) = normalize_isrc(isrc) else { return Ok(Vec::new()) };
        let mut url =
            Some(self.url("/tracks", &[("filter[isrc]", &code), ("include", TRACK_INCLUDE)])?);
        let mut found: Vec<CatalogTrack> = Vec::new();
        for _ in 0..ISRC_PAGES {
            let Some(page) = url.take() else { break };
            let Some(doc) = self.get_doc(&page).await? else { break };
            found.extend(convert_tracks(&doc));
            url = doc.links.and_then(|l| l.next).and_then(|n| self.next_page(&n));
        }
        found.retain(|t| t.track.isrc.as_deref().is_none_or(|have| have == code));
        found.truncate(ISRC_CANDIDATES);
        let mut cache = HashMap::new();
        self.add_steps(&mut found, &mut cache).await;
        // The recording that sits earliest in its album comes first. That is the cheapest one to
        // reach by pressing "next", and it is usually the album release rather than a compilation.
        found.sort_by_key(|t| t.steps.unwrap_or(u32::MAX));
        Ok(found)
    }

    fn isrcs_at_once(&self) -> usize {
        MAX_IDS_PER_CALL
    }

    /// One call for up to twenty codes, and no album is read: the place in the album only
    /// matters for a track that is going to be played. For several codes the API gives one
    /// track for each (its reference, read on 2026-12-15: "When multiple ISRCs are provided,
    /// one track per ISRC is returned without pagination").
    async fn by_isrcs(&self, isrcs: &[String]) -> Result<Vec<CatalogTrack>, CatalogError> {
        let codes: Vec<String> =
            isrcs.iter().filter_map(|isrc| normalize_isrc(isrc)).take(MAX_IDS_PER_CALL).collect();
        if codes.is_empty() {
            return Ok(Vec::new());
        }
        let joined = codes.join(",");
        let url = self.url("/tracks", &[("filter[isrc]", &joined), ("include", TRACK_INCLUDE)])?;
        let Some(doc) = self.get_doc(&url).await? else { return Ok(Vec::new()) };
        let mut found = convert_tracks(&doc);
        found.retain(|t| {
            t.track.isrc.as_deref().is_some_and(|have| codes.iter().any(|c| c == have))
        });
        Ok(found)
    }

    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError> {
        let Some(id) = safe_id(id) else { return Ok(None) };
        let mut found = self.tracks_by_ids(std::slice::from_ref(&id)).await?;
        found.retain(|t| t.id_in(ProviderKind::Tidal) == Some(id.as_str()));
        let Some(track) = found.pop() else { return Ok(None) };
        let mut one = [track];
        let mut cache = HashMap::new();
        self.add_steps(&mut one, &mut cache).await;
        let [track] = one;
        Ok(Some(track))
    }
}

// ---------------------------------------------------------------------------------------------
// JSON:API documents
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct Doc {
    #[serde(default)]
    data: Value,
    #[serde(default)]
    included: Vec<Value>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Deserialize)]
struct Links {
    #[serde(default)]
    next: Option<String>,
}

fn parse_doc(response: &Response) -> Result<Doc, CatalogError> {
    serde_json::from_slice(&response.body)
        .map_err(|_| CatalogError::BadResponse("the answer is not a JSON:API document".into()))
}

/// `data` is an array, a single object or null. Always a list here.
fn as_list(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(list) => list.clone(),
        Value::Object(_) => vec![value.clone()],
        _ => Vec::new(),
    }
}

/// `included` resources by type and id.
struct Included<'a> {
    by_key: HashMap<(&'a str, &'a str), &'a Value>,
}

impl<'a> Included<'a> {
    fn new(doc: &'a Doc) -> Self {
        let mut by_key = HashMap::new();
        for resource in &doc.included {
            if let (Some(kind), Some(id)) = (
                resource.get("type").and_then(Value::as_str),
                resource.get("id").and_then(Value::as_str),
            ) {
                by_key.insert((kind, id), resource);
            }
        }
        Self { by_key }
    }

    fn get(&self, kind: &str, id: &str) -> Option<&'a Value> {
        self.by_key.get(&(kind, id)).copied()
    }
}

/// The ids in a relationship, in order.
fn linkage(resource: &Value, relationship: &str) -> Vec<String> {
    resource
        .pointer(&format!("/relationships/{relationship}/data"))
        .map(as_list)
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| entry.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect()
}

fn convert_tracks(doc: &Doc) -> Vec<CatalogTrack> {
    let included = Included::new(doc);
    as_list(&doc.data)
        .iter()
        .filter(|r| r.get("type").and_then(Value::as_str) == Some("tracks"))
        .filter_map(|r| convert_track(r, &included))
        .collect()
}

fn convert_track(resource: &Value, included: &Included<'_>) -> Option<CatalogTrack> {
    let id = resource.get("id").and_then(Value::as_str)?;
    let attrs = resource.get("attributes")?;
    let text = |name: &str| attrs.get(name).and_then(Value::as_str).map(str::to_owned);

    let artists: Vec<String> = linkage(resource, "artists")
        .iter()
        .filter_map(|artist| included.get("artists", artist))
        .filter_map(|artist| artist.pointer("/attributes/name").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();

    let album_id = linkage(resource, "albums").into_iter().next().and_then(|a| safe_id(&a));
    let album = album_id.as_deref().and_then(|a| included.get("albums", a));
    let album_title = album.and_then(|a| a.pointer("/attributes/title")).and_then(Value::as_str);
    let year = album
        .and_then(|a| a.pointer("/attributes/releaseDate"))
        .and_then(Value::as_str)
        .and_then(year_of);
    let artwork = album.and_then(|a| artwork_of(a, included));

    let raw = RawTrack {
        isrc: text("isrc"),
        title: text("title")?,
        version: text("version"),
        artists,
        album: album_title.map(str::to_owned),
        duration_ms: attrs.get("duration").and_then(Value::as_str).and_then(parse_iso_duration_ms),
        explicit: attrs.get("explicit").and_then(Value::as_bool),
        year,
    };
    let track = build_track(raw, ProviderKind::Tidal, id)?;
    Some(CatalogTrack { track, album_id, steps: None, artwork })
}

/// The cover of an album: the smallest file at least [`ARTWORK_WIDTH`] wide, else the widest one.
fn artwork_of(album: &Value, included: &Included<'_>) -> Option<String> {
    let art_id = linkage(album, "coverArt").into_iter().next()?;
    let art = included.get("artworks", &art_id)?;
    let files = art.pointer("/attributes/files")?.as_array()?;
    let mut sized: Vec<(u32, &str)> = files
        .iter()
        .filter_map(|file| {
            let href = file.get("href")?.as_str()?;
            let width = file.pointer("/meta/width")?.as_u64()?;
            Some((u32::try_from(width).ok()?, href))
        })
        .collect();
    sized.sort_by_key(|(width, _)| *width);
    let pick = sized.iter().find(|(width, _)| *width >= ARTWORK_WIDTH).or_else(|| sized.last())?;
    safe_artwork(pick.1, &ARTWORK_HOSTS)
}

// ---------------------------------------------------------------------------------------------
// The listener's library (crate::library), from the official OpenAPI document of December 2026.
// Lists come as relationship linkage (type and id only); the tracks are then read 20 at a time
// through `/tracks`, the same way search reads them, so that every list carries artists,
// album and cover alike. The collection endpoints take no `countryCode`.
// ---------------------------------------------------------------------------------------------

/// Largest number of resources one change sends.
const CHANGE_BATCH: usize = 50;
/// Pages of the favorites that are read to tell whether tracks are liked.
const LIKED_PAGES: usize = 10;
/// Tracks an artist page shows.
const ARTIST_TRACKS: usize = 10;
/// Albums an artist page shows.
const ARTIST_ALBUMS: usize = 20;
const ALBUM_INCLUDE: &str = "items,items.artists,items.coverArt";
const FIND_INCLUDE: &str = "tracks,albums,albums.coverArt,artists,artists.profileArt";

impl TidalCatalog {
    /// An address on the API without the country, for the listener's own collection.
    fn url_plain(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, CatalogError> {
        let mut url = Url::parse(&format!("{}{path}", self.base.as_str().trim_end_matches('/')))
            .map_err(|_| CatalogError::InvalidInput("bad path".into()))?;
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }
        Ok(url)
    }

    /// The page to read: the first one at `first`, or the one a cursor names.
    fn page_url(&self, first: Url, from: Option<&str>) -> Result<Url, CatalogError> {
        match from {
            None => Ok(first),
            Some(next) => self
                .next_page(next)
                .ok_or_else(|| CatalogError::InvalidInput("not a place in the list".into())),
        }
    }

    /// One page of a relationship, as track ids in order, and the next page.
    async fn track_ids(
        &self,
        url: &Url,
        album: bool,
    ) -> Result<(Vec<String>, Option<String>), CatalogError> {
        let Some(doc) = self.get_doc(url).await? else { return Ok((Vec::new(), None)) };
        let mut entries = as_list(&doc.data);
        // Other lists have their own sequence. Preserve it, and preserve the
        // supplied order on an album page without reliable positions.
        if album && entries.iter().all(|e| album_position(e).is_some()) {
            entries.sort_by_key(album_position);
        }
        let ids = entries
            .iter()
            .filter(|entry| entry.get("type").and_then(Value::as_str) == Some("tracks"))
            .filter_map(|entry| entry.get("id").and_then(Value::as_str))
            .filter_map(safe_id)
            .collect();
        let next = doc.links.and_then(|l| l.next).filter(|n| self.next_page(n).is_some());
        Ok((ids, next))
    }

    /// Full tracks for ids, 20 at a time, in the order given.
    async fn tracks_in_order(&self, ids: &[String]) -> Result<Vec<CatalogTrack>, CatalogError> {
        let mut out = Vec::with_capacity(ids.len());
        for chunk in ids.chunks(MAX_IDS_PER_CALL) {
            out.extend(self.tracks_by_ids(chunk).await?);
        }
        Ok(out)
    }

    async fn change(&self, post: bool, url: &Url, ids: &[String]) -> Result<(), CatalogError> {
        let method = if post { Method::Post } else { Method::Delete };
        for chunk in ids.chunks(CHANGE_BATCH) {
            let data: Vec<Value> =
                chunk.iter().map(|id| serde_json::json!({ "type": "tracks", "id": id })).collect();
            let body = serde_json::json!({ "data": data }).to_string().into_bytes();
            let response =
                self.api.write(method, url, MEDIA_TYPE, Some((MEDIA_TYPE, body))).await?;
            if response.status == 404 {
                return Err(CatalogError::Status(404));
            }
        }
        Ok(())
    }
}

fn checked_ids(ids: &[String]) -> Result<Vec<String>, CatalogError> {
    ids.iter()
        .map(|id| safe_id(id).ok_or_else(|| CatalogError::InvalidInput("not a TIDAL id".into())))
        .collect()
}

/// A picture through a relationship to `artworks` (`coverArt` or `profileArt`).
fn picture_through(
    resource: &Value,
    relationship: &str,
    included: &Included<'_>,
) -> Option<String> {
    let art_id = linkage(resource, relationship).into_iter().next()?;
    let art = included.get("artworks", &art_id)?;
    let files = art.pointer("/attributes/files")?.as_array()?;
    let mut sized: Vec<(u32, &str)> = files
        .iter()
        .filter_map(|file| {
            let href = file.get("href")?.as_str()?;
            let width = file.pointer("/meta/width").and_then(Value::as_u64).unwrap_or(0);
            Some((u32::try_from(width).ok()?, href))
        })
        .collect();
    sized.sort_by_key(|(width, _)| *width);
    let pick = sized.iter().find(|(width, _)| *width >= 300).or_else(|| sized.last())?;
    safe_artwork(pick.1, &ARTWORK_HOSTS)
}

fn count_of(attrs: &Value) -> Option<u32> {
    attrs.get("numberOfItems").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok())
}

fn album_shelf(resource: &Value, included: &Included<'_>) -> Option<Shelf> {
    let id = safe_id(resource.get("id")?.as_str()?)?;
    let attrs = resource.get("attributes")?;
    let artists: Vec<&str> = linkage(resource, "artists")
        .iter()
        .filter_map(|artist| included.get("artists", artist))
        .filter_map(|artist| artist.pointer("/attributes/name").and_then(Value::as_str))
        .collect();
    Some(Shelf {
        kind: ShelfKind::Album,
        id,
        name: clean_text(attrs.get("title")?.as_str()?, 200)?,
        by: (!artists.is_empty()).then(|| artists.join(", ")).and_then(|n| clean_text(&n, 200)),
        count: count_of(attrs),
        artwork: picture_through(resource, "coverArt", included),
        editable: false,
    })
}

fn playlist_shelf(resource: &Value, included: &Included<'_>) -> Option<Shelf> {
    let id = safe_id(resource.get("id")?.as_str()?)?;
    let attrs = resource.get("attributes")?;
    Some(Shelf {
        kind: ShelfKind::Playlist,
        id,
        name: clean_text(attrs.get("name")?.as_str()?, 200)?,
        by: None,
        count: count_of(attrs),
        artwork: picture_through(resource, "coverArt", included),
        // Only the listener's own playlists are listed.
        editable: true,
    })
}

fn artist_ref(resource: &Value, included: &Included<'_>) -> Option<ArtistRef> {
    Some(ArtistRef {
        id: safe_id(resource.get("id")?.as_str()?)?,
        name: clean_text(resource.pointer("/attributes/name")?.as_str()?, 200)?,
        artwork: picture_through(resource, "profileArt", included),
    })
}

/// The resources of one type that a relationship of the first `data` entry names, in order.
fn related<'a>(
    doc: &'a Doc,
    relationship: &str,
    kind: &str,
    included: &Included<'a>,
) -> Vec<&'a Value> {
    as_list(&doc.data)
        .first()
        .map(|first| linkage(first, relationship))
        .unwrap_or_default()
        .iter()
        .filter_map(|id| included.get(kind, id))
        .collect()
}

#[async_trait]
impl Library for TidalCatalog {
    fn provider(&self) -> ProviderKind {
        ProviderKind::Tidal
    }

    async fn playlists(&self, from: Option<&str>) -> Result<Page<Shelf>, CatalogError> {
        let first =
            self.url("/playlists", &[("filter[owners.id]", "me"), ("include", "coverArt")])?;
        let Some(doc) = self.get_doc(&self.page_url(first, from)?).await? else {
            return Ok(Page::last(Vec::new()));
        };
        let included = Included::new(&doc);
        let items =
            as_list(&doc.data).iter().filter_map(|r| playlist_shelf(r, &included)).collect();
        let next =
            doc.links.as_ref().and_then(|l| l.next.clone()).filter(|n| self.next_page(n).is_some());
        Ok(Page { items, next })
    }

    async fn albums(&self, from: Option<&str>) -> Result<Page<Shelf>, CatalogError> {
        let first = self.url_plain(
            "/userCollectionAlbums/me/relationships/items",
            &[("include", ALBUM_INCLUDE)],
        )?;
        let Some(doc) = self.get_doc(&self.page_url(first, from)?).await? else {
            return Ok(Page::last(Vec::new()));
        };
        let included = Included::new(&doc);
        let items = as_list(&doc.data)
            .iter()
            .filter_map(|entry| included.get("albums", entry.get("id")?.as_str()?))
            .filter_map(|album| album_shelf(album, &included))
            .collect();
        let next =
            doc.links.as_ref().and_then(|l| l.next.clone()).filter(|n| self.next_page(n).is_some());
        Ok(Page { items, next })
    }

    async fn tracks(
        &self,
        kind: ShelfKind,
        id: &str,
        from: Option<&str>,
    ) -> Result<Page<CatalogTrack>, CatalogError> {
        let first = match kind {
            ShelfKind::Liked => {
                self.url_plain("/userCollectionTracks/me/relationships/items", &[])?
            }
            ShelfKind::Playlist | ShelfKind::Album => {
                let id = safe_id(id)
                    .ok_or_else(|| CatalogError::InvalidInput("not a TIDAL id".into()))?;
                let what = if kind == ShelfKind::Playlist { "playlists" } else { "albums" };
                self.url(&format!("/{what}/{id}/relationships/items"), &[])?
            }
        };
        let (ids, next) =
            self.track_ids(&self.page_url(first, from)?, kind == ShelfKind::Album).await?;
        Ok(Page { items: self.tracks_in_order(&ids).await?, next })
    }

    async fn find(&self, query: &str) -> Result<Found, CatalogError> {
        let text: String = find_text(query)?.chars().take(MAX_QUERY_CHARS).collect();
        let url = self.url(
            "/searchResults",
            &[
                ("filter[query]", &text),
                // The covers and pictures come along, or albums and artists show without them.
                ("include", FIND_INCLUDE),
            ],
        )?;
        let Some(doc) = self.get_doc(&url).await? else { return Ok(Found::default()) };
        let included = Included::new(&doc);
        let ranked: Vec<String> = as_list(&doc.data)
            .first()
            .map(|hit| linkage(hit, "tracks"))
            .unwrap_or_default()
            .iter()
            .filter_map(|id| safe_id(id))
            .take(MAX_IDS_PER_CALL)
            .collect();
        let albums = related(&doc, "albums", "albums", &included)
            .into_iter()
            .filter_map(|album| album_shelf(album, &included))
            .take(10)
            .collect();
        let artists = related(&doc, "artists", "artists", &included)
            .into_iter()
            .filter_map(|artist| artist_ref(artist, &included))
            .take(10)
            .collect();
        Ok(Found { tracks: self.tracks_by_ids(&ranked).await?, albums, artists })
    }

    async fn artist(&self, id: &str) -> Result<ArtistPage, CatalogError> {
        let id = safe_id(id).ok_or_else(|| CatalogError::InvalidInput("not a TIDAL id".into()))?;
        let url = self.url(
            &format!("/artists/{id}"),
            &[("include", "profileArt,albums,albums.coverArt,albums.artists")],
        )?;
        let doc = self.get_doc(&url).await?.ok_or(CatalogError::Status(404))?;
        let included = Included::new(&doc);
        let resource = as_list(&doc.data).into_iter().next().ok_or(CatalogError::Status(404))?;
        let artist = artist_ref(&resource, &included).ok_or(CatalogError::Status(404))?;
        let albums = linkage(&resource, "albums")
            .iter()
            .filter_map(|album| included.get("albums", album))
            .filter_map(|album| album_shelf(album, &included))
            .take(ARTIST_ALBUMS)
            .collect();
        let tracks_url = self.url(
            &format!("/artists/{id}/relationships/tracks"),
            &[("collapseBy", "FINGERPRINT")],
        )?;
        let (mut ids, _) = self.track_ids(&tracks_url, false).await.unwrap_or_default();
        ids.truncate(ARTIST_TRACKS);
        let top = self.tracks_in_order(&ids).await.unwrap_or_default();
        Ok(ArtistPage { artist, top, albums })
    }

    async fn liked(&self, ids: &[String]) -> Result<Vec<bool>, CatalogError> {
        let wanted = checked_ids(ids)?;
        let mut seen = std::collections::HashSet::new();
        let mut url = Some(self.url_plain("/userCollectionTracks/me/relationships/items", &[])?);
        for _ in 0..LIKED_PAGES {
            let Some(page) = url.take() else { break };
            let (found, next) = self.track_ids(&page, false).await?;
            seen.extend(found);
            if wanted.iter().all(|id| seen.contains(id)) {
                break;
            }
            url = next.and_then(|n| self.next_page(&n));
        }
        Ok(wanted.iter().map(|id| seen.contains(id)).collect())
    }

    async fn like(&self, id: &str, on: bool) -> Result<(), CatalogError> {
        let ids = checked_ids(&[id.to_owned()])?;
        let url = self.url_plain("/userCollectionTracks/me/relationships/items", &[])?;
        self.change(on, &url, &ids).await
    }

    async fn add_to_playlist(&self, playlist: &str, ids: &[String]) -> Result<(), CatalogError> {
        let playlist =
            safe_id(playlist).ok_or_else(|| CatalogError::InvalidInput("not a TIDAL id".into()))?;
        let ids = checked_ids(ids)?;
        let url = self.url_plain(&format!("/playlists/{playlist}/relationships/items"), &[])?;
        self.change(true, &url, &ids).await
    }
}
#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use orca_protocol::Validate;

    use super::*;
    use crate::testutil::{MockReply, MockServer, Recorded, StaticToken};

    fn track_json(
        id: &str,
        title: &str,
        isrc: &str,
        duration: &str,
        album: &str,
        artists: &[&str],
    ) -> String {
        let artist_links: Vec<String> =
            artists.iter().map(|a| format!("{{\"id\":\"{a}\",\"type\":\"artists\"}}")).collect();
        format!(
            "{{\"id\":\"{id}\",\"type\":\"tracks\",\"attributes\":{{\"title\":\"{title}\",\"isrc\":\"{isrc}\",\"duration\":\"{duration}\",\"explicit\":false,\"popularity\":0.4,\"mediaTags\":[\"LOSSLESS\"]}},\"relationships\":{{\"artists\":{{\"data\":[{}]}},\"albums\":{{\"data\":[{{\"id\":\"{album}\",\"type\":\"albums\"}}]}}}}}}",
            artist_links.join(",")
        )
    }

    const INCLUDED: &str = r#"[
      {"id":"a1","type":"artists","attributes":{"name":"C418"}},
      {"id":"a2","type":"artists","attributes":{"name":"Someone Else"}},
      {"id":"b1","type":"albums","attributes":{"title":"Minecraft - Volume Alpha","releaseDate":"2011-03-04"},
       "relationships":{"coverArt":{"data":[{"id":"c1","type":"artworks"}]}}},
      {"id":"b2","type":"albums","attributes":{"title":"Compilation","releaseDate":"2015"}},
      {"id":"c1","type":"artworks","attributes":{"mediaType":"IMAGE","files":[
        {"href":"https://resources.tidal.com/images/aa/bb/1280x1280.jpg","meta":{"width":1280,"height":1280}},
        {"href":"https://resources.tidal.com/images/aa/bb/640x640.jpg","meta":{"width":640,"height":640}},
        {"href":"https://resources.tidal.com/images/aa/bb/80x80.jpg","meta":{"width":80,"height":80}}]}}
    ]"#;

    fn tracks_doc(tracks: &[String]) -> String {
        format!(
            "{{\"data\":[{}],\"included\":{INCLUDED},\"links\":{{\"self\":\"/tracks\"}}}}",
            tracks.join(",")
        )
    }

    fn album_items(entries: &[(&str, u32, u32)], next: Option<&str>) -> String {
        let items: Vec<String> = entries
            .iter()
            .map(|(id, volume, number)| {
                format!("{{\"id\":\"{id}\",\"type\":\"tracks\",\"meta\":{{\"volumeNumber\":{volume},\"trackNumber\":{number}}}}}")
            })
            .collect();
        let next = next.map(|n| format!(",\"next\":\"{n}\"")).unwrap_or_default();
        format!(
            "{{\"data\":[{}],\"links\":{{\"self\":\"/albums/x/relationships/items\"{next}}}}}",
            items.join(",")
        )
    }

    fn catalog(server: &MockServer) -> TidalCatalog {
        TidalCatalog::for_tests(StaticToken::new("tok"), &server.base(), 64 * 1024)
    }

    fn router(request: &Recorded) -> MockReply {
        match request.path() {
            "/v2/searchResults" => MockReply::json(
                200,
                r#"{"data":[{"id":"q","type":"searchResults","relationships":{"tracks":{"data":[
                    {"id":"488529246","type":"tracks"},{"id":"488529245","type":"tracks"}]}}}],
                   "included":[]}"#,
            ),
            "/v2/tracks" => {
                let first = track_json(
                    "488529245",
                    "Subwoofer Lullaby",
                    "TCAAW1157071",
                    "PT3M29S",
                    "b1",
                    &["a1"],
                );
                let second = track_json(
                    "488529246",
                    "Wet Hands",
                    "TCAAW1157072",
                    "PT1M30S",
                    "b1",
                    &["a1", "a2"],
                );
                MockReply::json(200, &tracks_doc(&[first, second]))
            }
            "/v2/albums/b1/relationships/items" => MockReply::json(
                200,
                &album_items(
                    &[("488529246", 1, 9), ("488529245", 1, 3), ("999", 1, 1), ("998", 1, 2)],
                    None,
                ),
            ),
            _ => MockReply::json(404, "{}"),
        }
    }

    #[tokio::test]
    async fn search_keeps_the_relevance_order_and_reads_every_field() {
        let server = MockServer::start(router).await;
        let tidal = catalog(&server);
        let found = tidal.search("Subwoofer Lullaby C418", 5).await.expect("search");
        // The search ranked 488529246 first, so it comes first although /tracks listed it second.
        let ids: Vec<_> = found.iter().filter_map(|t| t.id_in(ProviderKind::Tidal)).collect();
        assert_eq!(ids, ["488529246", "488529245"]);

        let lullaby = &found[1];
        assert_eq!(lullaby.track.title, "Subwoofer Lullaby");
        assert_eq!(lullaby.track.artists, ["C418"]);
        assert_eq!(lullaby.track.isrc.as_deref(), Some("TCAAW1157071"));
        assert_eq!(lullaby.track.duration_ms, 209_000);
        assert_eq!(lullaby.track.album.as_deref(), Some("Minecraft - Volume Alpha"));
        assert_eq!(lullaby.track.year, Some(2011));
        assert_eq!(lullaby.track.explicit, Some(false));
        assert_eq!(lullaby.album_id.as_deref(), Some("b1"));
        assert_eq!(
            lullaby.artwork.as_deref(),
            Some("https://resources.tidal.com/images/aa/bb/640x640.jpg")
        );
        assert_eq!(found[0].track.artists, ["C418", "Someone Else"]);
        assert!(found.iter().all(|t| t.track.validate().is_ok()));

        let seen = server.requests();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].query("filter[query]").as_deref(), Some("Subwoofer Lullaby C418"));
        assert_eq!(seen[0].query("include").as_deref(), Some("tracks"));
        assert_eq!(seen[0].query("countryCode").as_deref(), Some("US"));
        assert_eq!(seen[1].query("filter[id]").as_deref(), Some("488529246,488529245"));
        assert_eq!(seen[1].query("include").as_deref(), Some("artists,albums,albums.coverArt"));
        assert_eq!(seen[1].header("accept").as_deref(), Some("application/vnd.api+json"));
        assert_eq!(seen[1].header("authorization").as_deref(), Some("Bearer tok-1"));
    }

    #[tokio::test]
    async fn search_with_no_hits_makes_one_call() {
        let server = MockServer::start(|_| {
            MockReply::json(200, r#"{"data":[{"id":"q","type":"searchResults","relationships":{"tracks":{"data":[]}}}]}"#)
        })
        .await;
        let found = catalog(&server).search("nothing", 5).await.expect("search");
        assert!(found.is_empty());
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn search_refuses_empty_text_and_zero_limit_without_a_call() {
        let server = MockServer::start(router).await;
        let tidal = catalog(&server);
        assert!(matches!(tidal.search("  \n ", 5).await, Err(CatalogError::InvalidInput(_))));
        assert!(tidal.search("x", 0).await.expect("search").is_empty());
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn the_country_code_is_a_parameter() {
        let server = MockServer::start(router).await;
        let tidal = catalog(&server).with_country("DE").expect("valid");
        tidal.search("x", 1).await.expect("search");
        assert_eq!(server.requests()[0].query("countryCode").as_deref(), Some("DE"));
        assert!(catalog(&server).with_country("de").is_err());
        assert!(catalog(&server).with_country("USA").is_err());
    }

    #[tokio::test]
    async fn by_id_adds_the_album_position() {
        let server = MockServer::start(router).await;
        let found = catalog(&server).by_id("488529245").await.expect("lookup").expect("found");
        // Items sorted by volume and track number: 999 (1), 998 (2), 488529245 (3).
        assert_eq!(found.steps, Some(2));
        assert_eq!(found.id_in(ProviderKind::Tidal), Some("488529245"));
        let paths: Vec<_> = server.requests().iter().map(|r| r.path().to_owned()).collect();
        assert_eq!(paths, ["/v2/tracks", "/v2/albums/b1/relationships/items"]);
    }

    #[tokio::test]
    async fn steps_count_volumes_in_order() {
        let items = vec![
            (2, 1, "d2t1".to_owned()),
            (1, 2, "d1t2".to_owned()),
            (1, 1, "d1t1".to_owned()),
            (2, 2, "d2t2".to_owned()),
        ];
        assert_eq!(steps_of(&items, "d1t1"), Some(0));
        assert_eq!(steps_of(&items, "d1t2"), Some(1));
        assert_eq!(steps_of(&items, "d2t1"), Some(2));
        assert_eq!(steps_of(&items, "d2t2"), Some(3));
        assert_eq!(steps_of(&items, "nope"), None);
    }

    #[tokio::test]
    async fn by_id_for_an_unknown_track_is_none() {
        let server = MockServer::start(|_| {
            MockReply::json(200, r#"{"data":[],"links":{"self":"/tracks"}}"#)
        })
        .await;
        assert!(catalog(&server).by_id("123").await.expect("lookup").is_none());
        let server = MockServer::start(|_| MockReply::json(404, "{}")).await;
        assert!(catalog(&server).by_id("123").await.expect("lookup").is_none());
    }

    #[tokio::test]
    async fn by_id_refuses_ids_that_could_change_the_path() {
        let server = MockServer::start(router).await;
        let tidal = catalog(&server);
        for bad in ["", "../x", "12/34", "1?x=2", "a b"] {
            assert!(tidal.by_id(bad).await.expect("no error").is_none(), "{bad:?}");
        }
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn by_isrc_orders_by_steps() {
        let server = MockServer::start(|request| match request.path() {
            "/v2/tracks" => {
                let late = track_json("300", "Song", "TCAAW1157071", "PT3M29S", "b2", &["a1"]);
                let early = track_json("100", "Song", "TCAAW1157071", "PT3M29S", "b1", &["a1"]);
                let middle = track_json("200", "Song", "TCAAW1157071", "PT3M29S", "b1", &["a1"]);
                MockReply::json(200, &tracks_doc(&[late, early, middle]))
            }
            "/v2/albums/b1/relationships/items" => MockReply::json(
                200,
                &album_items(&[("100", 1, 1), ("x", 1, 2), ("200", 1, 3)], None),
            ),
            "/v2/albums/b2/relationships/items" => MockReply::json(
                200,
                &album_items(&[("a", 1, 1), ("b", 1, 2), ("c", 1, 3), ("300", 1, 4)], None),
            ),
            _ => MockReply::json(404, "{}"),
        })
        .await;
        let found = catalog(&server).by_isrc("tcaaw1157071").await.expect("lookup");
        let ids: Vec<_> = found.iter().filter_map(|t| t.id_in(ProviderKind::Tidal)).collect();
        assert_eq!(ids, ["100", "200", "300"]);
        assert_eq!(found.iter().map(|t| t.steps).collect::<Vec<_>>(), [Some(0), Some(2), Some(3)]);
        let first = &server.requests()[0];
        assert_eq!(first.query("filter[isrc]").as_deref(), Some("TCAAW1157071"));
        // Albums b1 and b2 are each read once.
        assert_eq!(server.requests().len(), 3);
    }

    #[tokio::test]
    async fn by_isrc_drops_tracks_with_another_isrc_and_bad_codes_make_no_call() {
        let server = MockServer::start(|request| match request.path() {
            "/v2/tracks" => {
                let same = track_json("1", "Song", "TCAAW1157071", "PT3M29S", "b1", &["a1"]);
                let other = track_json("2", "Song", "TCAAW1157099", "PT3M29S", "b1", &["a1"]);
                MockReply::json(200, &tracks_doc(&[same, other]))
            }
            _ => MockReply::json(200, &album_items(&[("1", 1, 1)], None)),
        })
        .await;
        let tidal = catalog(&server);
        let found = tidal.by_isrc("TCAAW1157071").await.expect("lookup");
        assert_eq!(found.len(), 1);
        let calls = server.requests().len();
        assert!(tidal.by_isrc("not an isrc").await.expect("lookup").is_empty());
        assert_eq!(server.requests().len(), calls);
    }

    #[tokio::test]
    async fn album_positions_must_be_complete_and_unambiguous() {
        for body in [
            album_items(&[("1", 1, 1), ("1", 1, 1), ("500", 1, 2)], None),
            album_items(&[("1", 1, 1), ("500", 1, 1)], None),
            album_items(&[("1", 1, 1), ("500", 1, 2)], None)
                .replace("\"trackNumber\":1", "\"trackNumber\":null"),
            album_items(&[("500", 1, 2)], Some("/albums/b1/relationships/items?page[cursor]=lost")),
        ] {
            let server = MockServer::start(move |request| match request.path() {
                "/v2/tracks" => MockReply::json(
                    200,
                    &tracks_doc(&[track_json(
                        "500",
                        "Song",
                        "TCAAW1157071",
                        "PT3M29S",
                        "b1",
                        &["a1"],
                    )]),
                ),
                "/v2/albums/b1/relationships/items" if request.query("page[cursor]").is_none() => {
                    MockReply::json(200, &body)
                }
                _ => MockReply::json(404, "{}"),
            })
            .await;
            let found = catalog(&server).by_id("500").await.expect("lookup").expect("track");
            assert_eq!(found.id_in(ProviderKind::Tidal), Some("500"));
            assert_eq!(found.steps, None);
        }
    }

    #[tokio::test]
    async fn tidal_album_order_uses_disc_and_track_even_when_the_page_is_shuffled() {
        let server = MockServer::start(|request| match request.path() {
            "/v2/albums/b1/relationships/items" => MockReply::json(
                200,
                &album_items(&[("488529246", 2, 1), ("488529245", 1, 1)], None),
            ),
            _ => router(request),
        })
        .await;
        let tidal = catalog(&server);
        let page = tidal.tracks(ShelfKind::Album, "b1", None).await.expect("album");
        let ids: Vec<_> = page.items.iter().filter_map(|t| t.id_in(ProviderKind::Tidal)).collect();
        assert_eq!(ids, ["488529245", "488529246"]);
        let exact = tidal.by_id("488529246").await.expect("lookup").expect("one");
        assert_eq!(exact.id_in(ProviderKind::Tidal), Some("488529246"));
        assert_eq!(exact.steps, Some(1));
    }

    #[tokio::test]
    async fn tidal_playlist_preserves_repeats_and_ignores_album_positions() {
        let server = MockServer::start(|request| match request.path() {
            "/v2/playlists/p1/relationships/items" => MockReply::json(
                200,
                &album_items(
                    &[("488529246", 2, 1), ("488529245", 1, 1), ("488529246", 2, 1)],
                    None,
                ),
            ),
            _ => router(request),
        })
        .await;
        let page = catalog(&server).tracks(ShelfKind::Playlist, "p1", None).await.expect("list");
        let ids: Vec<_> = page.items.iter().filter_map(|t| t.id_in(ProviderKind::Tidal)).collect();
        assert_eq!(ids, ["488529246", "488529245", "488529246"]);
    }

    #[tokio::test]
    async fn tidal_album_positions_do_not_guess_past_gaps_or_repeated_ids() {
        for body in [
            album_items(&[("a", 1, 1), ("488529245", 1, 3)], None),
            album_items(&[("a", 1, 1), ("488529245", 3, 1)], None),
            album_items(&[("488529245", 1, 1), ("488529245", 1, 2)], None),
            album_items(&[("488529245", 1, 0)], None),
            album_items(&[("a", 1, 1), ("488529245", 1, 2)], None).replacen(
                "\"tracks\"",
                "\"videos\"",
                1,
            ),
        ] {
            let server = MockServer::start(move |request| match request.path() {
                "/v2/albums/b1/relationships/items" => MockReply::json(200, &body),
                _ => router(request),
            })
            .await;
            let found = catalog(&server).by_id("488529245").await.expect("lookup").expect("track");
            assert_eq!(found.id_in(ProviderKind::Tidal), Some("488529245"));
            assert_eq!(found.steps, None);
        }
    }

    #[tokio::test]
    async fn album_pages_are_followed() {
        let page = Arc::new(AtomicUsize::new(0));
        let counter = page.clone();
        let server = MockServer::start(move |request| match request.path() {
            "/v2/tracks" => {
                let one = track_json("500", "Song", "TCAAW1157071", "PT3M29S", "b1", &["a1"]);
                MockReply::json(200, &tracks_doc(&[one]))
            }
            "/v2/albums/b1/relationships/items" => {
                if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                    MockReply::json(
                        200,
                        &album_items(
                            &[("1", 1, 1), ("2", 1, 2)],
                            Some("/albums/b1/relationships/items?page[cursor]=abc"),
                        ),
                    )
                } else {
                    assert_eq!(request.query("page[cursor]").as_deref(), Some("abc"));
                    MockReply::json(200, &album_items(&[("3", 1, 3), ("500", 1, 4)], None))
                }
            }
            _ => MockReply::json(404, "{}"),
        })
        .await;
        let found = catalog(&server).by_id("500").await.expect("lookup").expect("found");
        assert_eq!(found.steps, Some(3));
    }

    #[tokio::test]
    async fn a_failing_album_call_leaves_steps_empty_but_keeps_the_track() {
        let server = MockServer::start(|request| match request.path() {
            "/v2/tracks" => MockReply::json(
                200,
                &tracks_doc(&[track_json("500", "Song", "TCAAW1157071", "PT3M29S", "b1", &["a1"])]),
            ),
            _ => MockReply::json(500, "{}"),
        })
        .await;
        let found = catalog(&server).by_id("500").await.expect("lookup").expect("found");
        assert_eq!(found.steps, None);
    }

    #[tokio::test]
    async fn hostile_answers_are_cut_down_or_dropped() {
        let server = MockServer::start(|_| {
            let evil_title = format!("Ti\\u0007tle {}", "x".repeat(2000));
            let good = track_json("1", &evil_title, "TCAAW1157071", "PT3M29S", "b1", &["a1"]);
            let no_duration =
                track_json("2", "No duration", "TCAAW1157072", "garbage", "b1", &["a1"]);
            let no_artist = track_json("3", "No artist", "TCAAW1157073", "PT3M29S", "b1", &[]);
            let bad_id = track_json("../4", "Bad id", "TCAAW1157074", "PT3M29S", "b1", &["a1"]);
            let bad_isrc = track_json("5", "Bad isrc", "not-an-isrc", "PT3M29S", "b1", &["a1"]);
            MockReply::json(200, &tracks_doc(&[good, no_duration, no_artist, bad_id, bad_isrc]))
        })
        .await;
        let found = catalog(&server).by_isrc("TCAAW1157071").await.expect("lookup");
        // The track with another ISRC is filtered by code; the rest by validation.
        for track in &found {
            assert!(track.track.validate().is_ok());
        }
        let titles: Vec<_> = found.iter().map(|t| t.track.title.clone()).collect();
        assert!(titles.iter().all(|t| !t.chars().any(char::is_control)), "{titles:?}");
        assert!(found.iter().all(|t| t.id_in(ProviderKind::Tidal) != Some("../4")));
        assert!(
            found.iter().all(|t| t.track.title != "No duration" && t.track.title != "No artist")
        );
    }

    #[tokio::test]
    async fn artwork_from_another_host_is_dropped() {
        let server = MockServer::start(|_| {
            let doc = r#"{"data":[{"id":"1","type":"tracks","attributes":{"title":"Song","duration":"PT1M"},
              "relationships":{"artists":{"data":[{"id":"a1","type":"artists"}]},"albums":{"data":[{"id":"b1","type":"albums"}]}}}],
              "included":[{"id":"a1","type":"artists","attributes":{"name":"A"}},
              {"id":"b1","type":"albums","attributes":{"title":"T"},"relationships":{"coverArt":{"data":[{"id":"c1","type":"artworks"}]}}},
              {"id":"c1","type":"artworks","attributes":{"files":[{"href":"https://evil.example/x.jpg","meta":{"width":640,"height":640}},
              {"href":"http://resources.tidal.com/x.jpg","meta":{"width":1280,"height":1280}}]}}]}"#;
            MockReply::json(200, doc)
        })
        .await;
        let found = catalog(&server).by_id("1").await.expect("lookup").expect("found");
        assert_eq!(found.artwork, None);
    }

    #[tokio::test]
    async fn an_oversized_answer_is_refused() {
        let server = MockServer::start(|_| {
            MockReply::json(200, &format!("{{\"data\":[],\"pad\":\"{}\"}}", "x".repeat(5000)))
        })
        .await;
        let tidal = TidalCatalog::for_tests(StaticToken::new("tok"), &server.base(), 1024);
        assert_eq!(tidal.by_id("1").await.expect_err("too large"), CatalogError::TooLarge(1024));
    }

    #[tokio::test]
    async fn a_body_that_is_not_json_is_a_bad_response() {
        let server = MockServer::start(|_| MockReply::json(200, "<html>")).await;
        let error = catalog(&server).by_id("1").await.expect_err("bad");
        assert!(matches!(error, CatalogError::BadResponse(_)));
    }

    #[tokio::test]
    async fn a_401_refreshes_the_token_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let server = MockServer::start(move |request| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                return MockReply::json(401, "{}");
            }
            assert_eq!(request.header("authorization").as_deref(), Some("Bearer tok-2"));
            MockReply::json(200, r#"{"data":[]}"#)
        })
        .await;
        assert!(catalog(&server).by_id("1").await.expect("lookup").is_none());
    }

    #[test]
    fn next_links_stay_on_the_same_host() {
        let tidal = TidalCatalog::new(StaticToken::new("t")).expect("catalog");
        let ok = tidal.next_page("/albums/1/relationships/items?page[cursor]=x").expect("url");
        assert_eq!(ok.host_str(), Some("openapi.tidal.com"));
        assert_eq!(ok.path(), "/v2/albums/1/relationships/items");
        let with_prefix = tidal.next_page("/v2/albums/1/relationships/items").expect("url");
        assert_eq!(with_prefix.path(), "/v2/albums/1/relationships/items");
        assert!(tidal.next_page("//evil.example/x").is_none());
        assert!(tidal.next_page("https://evil.example/x").is_none());
        assert!(tidal.next_page("relative").is_none());
    }

    #[test]
    fn ready_follows_the_token_source() {
        let tidal = TidalCatalog::new(StaticToken::new("t")).expect("catalog");
        assert!(tidal.ready());
        assert_eq!(Catalog::provider(&tidal), ProviderKind::Tidal);
        assert_eq!(Library::provider(&tidal), ProviderKind::Tidal);
    }
    // --- the listener's library ---

    fn library_router(request: &Recorded) -> MockReply {
        match request.path() {
            "/v2/userCollectionTracks/me/relationships/items" if request.method == "GET" => {
                if request.query("page[cursor]").as_deref() == Some("two") {
                    MockReply::json(200, &album_items(&[("488529245", 1, 1)], None))
                } else {
                    MockReply::json(
                        200,
                        &album_items(
                            &[("488529246", 1, 1)],
                            Some(
                                "/v2/userCollectionTracks/me/relationships/items?page%5Bcursor%5D=two",
                            ),
                        ),
                    )
                }
            }
            "/v2/searchResults" => MockReply::json(
                200,
                r#"{"data":[{"id":"q","type":"searchResults","relationships":{
                    "tracks":{"data":[{"id":"488529245","type":"tracks"}]},
                    "albums":{"data":[{"id":"b1","type":"albums"}]},
                    "artists":{"data":[{"id":"a1","type":"artists"}]}}}],
                   "included":[
                    {"id":"a1","type":"artists","attributes":{"name":"C418"}},
                    {"id":"b1","type":"albums","attributes":{"title":"Minecraft - Volume Alpha","numberOfItems":24},
                     "relationships":{"artists":{"data":[{"id":"a1","type":"artists"}]}}}]}"#,
            ),
            "/v2/playlists" => MockReply::json(
                200,
                r#"{"data":[{"id":"p-1","type":"playlists","attributes":{"name":"Mine","numberOfItems":7}}],
                   "links":{"next":"/v2/playlists?page%5Bcursor%5D=p2"}}"#,
            ),
            _ => router(request),
        }
    }

    #[tokio::test]
    async fn favorites_are_read_page_by_page_until_every_track_is_found() {
        let server = MockServer::start(library_router).await;
        let ids = vec!["488529245".to_owned(), "488529246".to_owned(), "1".to_owned()];
        assert_eq!(catalog(&server).liked(&ids).await.expect("liked"), [true, true, false]);
        let seen = server.requests();
        assert_eq!(seen.len(), 2);
        // The collection takes no country.
        assert_eq!(seen[0].query("countryCode"), None);
    }

    #[tokio::test]
    async fn the_liked_shelf_reads_full_tracks_and_gives_the_next_cursor() {
        let server = MockServer::start(library_router).await;
        let tidal = catalog(&server);
        let page = tidal.tracks(ShelfKind::Liked, "", None).await.expect("liked");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].track.title, "Wet Hands");
        let next = page.next.expect("a second page");
        let more = tidal.tracks(ShelfKind::Liked, "", Some(&next)).await.expect("page two");
        assert_eq!(more.items[0].track.title, "Subwoofer Lullaby");
        assert_eq!(more.next, None);
        // A cursor that leaves the API is refused.
        let away = tidal.tracks(ShelfKind::Liked, "", Some("https://evil.example/x")).await;
        assert!(away.is_err());
    }

    #[tokio::test]
    async fn find_returns_tracks_albums_and_artists() {
        let server = MockServer::start(library_router).await;
        let found = catalog(&server).find("c418").await.expect("find");
        assert_eq!(found.tracks.len(), 1);
        assert_eq!(found.albums.len(), 1);
        assert_eq!(found.albums[0].name, "Minecraft - Volume Alpha");
        assert_eq!(found.albums[0].by.as_deref(), Some("C418"));
        assert_eq!(found.albums[0].count, Some(24));
        assert_eq!(found.artists[0].name, "C418");
        let seen = server.requests();
        assert_eq!(seen[0].query("include").as_deref(), Some(FIND_INCLUDE));
    }

    #[tokio::test]
    async fn own_playlists_are_asked_for_and_are_editable() {
        let server = MockServer::start(library_router).await;
        let page = catalog(&server).playlists(None).await.expect("playlists");
        assert_eq!(page.items.len(), 1);
        assert!(page.items[0].editable);
        assert_eq!(page.items[0].count, Some(7));
        assert!(page.next.is_some());
        assert_eq!(server.requests()[0].query("filter[owners.id]").as_deref(), Some("me"));
    }

    #[tokio::test]
    async fn likes_and_playlist_additions_send_json_api_bodies() {
        let server = MockServer::start(|request| {
            if request.method == "GET" {
                MockReply::json(404, "{}")
            } else {
                MockReply::json(201, "")
            }
        })
        .await;
        let tidal = catalog(&server);
        tidal.like("488529245", true).await.expect("like");
        tidal.like("488529245", false).await.expect("unlike");
        tidal.add_to_playlist("p-1", &["488529245".to_owned()]).await.expect("add");
        let seen = server.requests();
        assert_eq!(seen[0].method, "POST");
        assert_eq!(seen[0].path(), "/v2/userCollectionTracks/me/relationships/items");
        assert_eq!(seen[1].method, "DELETE");
        assert_eq!(seen[2].path(), "/v2/playlists/p-1/relationships/items");
        assert_eq!(seen[2].header("content-type").as_deref(), Some(MEDIA_TYPE));
        let body: Value = serde_json::from_str(&seen[0].body).expect("json");
        assert_eq!(body["data"][0]["type"], "tracks");
        assert_eq!(body["data"][0]["id"], "488529245");
        assert!(tidal.add_to_playlist("../x", &[]).await.is_err());
        assert_eq!(server.requests().len(), 3);
    }
}

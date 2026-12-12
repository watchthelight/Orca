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
use crate::http::{Api, Http, Response};
use crate::sanitize::{
    RawTrack, build_track, clean_text, normalize_isrc, parse_iso_duration_ms, safe_artwork,
    safe_id, year_of,
};
use crate::token::{ClientCredentials, TokenSource};
use crate::{Catalog, CatalogTrack};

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
        let mut found = convert_tracks(&doc);
        found.sort_by_key(|t| {
            let id = t.id_in(ProviderKind::Tidal).unwrap_or_default();
            ids.iter().position(|wanted| wanted == id).unwrap_or(usize::MAX)
        });
        Ok(found)
    }

    /// The play order of one album: `(volume, track number, track id)` for every item.
    async fn album_items(&self, album_id: &str) -> Result<Vec<(u32, u32, String)>, CatalogError> {
        let Some(album_id) = safe_id(album_id) else { return Ok(Vec::new()) };
        let mut url = Some(self.url(&format!("/albums/{album_id}/relationships/items"), &[])?);
        let mut items = Vec::new();
        for _ in 0..ALBUM_PAGES {
            let Some(page) = url.take() else { break };
            let Some(doc) = self.get_doc(&page).await? else { break };
            for entry in as_list(&doc.data) {
                let meta = entry.get("meta");
                let number = |name: &str| {
                    meta.and_then(|m| m.get(name))
                        .and_then(Value::as_u64)
                        .and_then(|n| u32::try_from(n).ok())
                };
                let id = entry.get("id").and_then(Value::as_str);
                if let (Some(id), Some(volume), Some(track)) =
                    (id, number("volumeNumber"), number("trackNumber"))
                {
                    items.push((volume, track, id.to_owned()));
                }
            }
            url = doc.links.and_then(|l| l.next).and_then(|n| self.next_page(&n));
        }
        Ok(items)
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

/// The place of `track_id` in the play order, counted from 0.
fn steps_of(items: &[(u32, u32, String)], track_id: &str) -> Option<u32> {
    let (volume, number, _) = items.iter().find(|(_, _, id)| id == track_id)?;
    let before = items.iter().filter(|(v, n, _)| (*v, *n) < (*volume, *number)).count();
    u32::try_from(before).ok()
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
        assert_eq!(tidal.provider(), ProviderKind::Tidal);
    }
}

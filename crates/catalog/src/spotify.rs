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
use crate::http::{Api, Http};
use crate::sanitize::{RawTrack, build_track, clean_text, normalize_isrc, safe_artwork, year_of};
use crate::token::{ClientCredentials, TokenSource};
use crate::{Catalog, CatalogTrack, is_spotify_id};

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
        Ok(items.map(|list| list.iter().filter_map(convert_track).collect()).unwrap_or_default())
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

fn convert_track(item: &Value) -> Option<CatalogTrack> {
    if item.is_null() {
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use orca_protocol::Validate;

    use super::*;
    use crate::testutil::{MockReply, MockServer, StaticToken};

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
        assert_eq!(spotify.provider(), ProviderKind::Spotify);
    }
}

// <wtl> project: orca | file: crates/catalog/src/page.rs | author: watchthelight </wtl>
//! A provider's catalog as the listener's own player answers for it.
//!
//! The player's page is asked through its debugging port on the loopback address
//! (docs/decisions/0009-the-players-own-catalogs.md). This crate does not open that port: the
//! shell hands in a function that does, and [`PageCatalog`] checks every row the page sends
//! back like any other provider data. A listener needs no sign-in in Orca for this catalog,
//! only a player that Orca started.
//!
//! What the two pages can answer differs. Spotify's search finds a track by `isrc:` and the
//! code, and its rows carry no ISRC. TIDAL's search does not find a code, and its rows carry
//! one, so [`Catalog::by_isrc`] for TIDAL is empty and the text search does the matching.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use orca_protocol::ProviderKind;
use serde_json::Value;

use crate::error::CatalogError;
use crate::sanitize::{
    RawTrack, build_track, clean_text, normalize_isrc, safe_artwork, safe_id, year_of,
};
use crate::{
    Catalog, CatalogTrack, is_apple_music_id, is_qobuz_id, is_soundcloud_compound,
    is_soundcloud_id, is_soundcloud_number, is_spotify_id, is_tidal_id, is_youtube_music_id,
    soundcloud_number_of,
};

/// Most hits one search brings back.
const MAX_LIMIT: usize = 20;
const MAX_QUERY_CHARS: usize = 250;

/// A question to the player's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageQuestion {
    /// A text search, best hit first.
    Search {
        /// What to search for.
        text: String,
        /// Most rows wanted.
        limit: usize,
    },
    /// One track by its id in this catalog.
    Id(String),
}

/// The rows the page sent back, unchecked. `Err(CatalogError::NotReady)` when the player does
/// not run with its port.
pub type PageAnswer = Pin<Box<dyn Future<Output = Result<Vec<Value>, CatalogError>> + Send>>;
/// Asks the player's page.
pub type AskPage = Arc<dyn Fn(PageQuestion) -> PageAnswer + Send + Sync>;

/// Lookup through the player's own page.
#[derive(Clone)]
pub struct PageCatalog {
    provider: ProviderKind,
    ask: AskPage,
}

impl fmt::Debug for PageCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageCatalog").field("provider", &self.provider).finish_non_exhaustive()
    }
}

impl PageCatalog {
    /// A catalog for Spotify, TIDAL, YouTube Music, Qobuz, Apple Music or SoundCloud. `None` for any other
    /// provider.
    pub fn new(provider: ProviderKind, ask: AskPage) -> Option<Self> {
        matches!(
            provider,
            ProviderKind::Spotify
                | ProviderKind::Tidal
                | ProviderKind::YoutubeMusic
                | ProviderKind::Qobuz
                | ProviderKind::AppleMusic
                | ProviderKind::SoundCloud
        )
        .then_some(Self { provider, ask })
    }

    async fn rows(&self, question: PageQuestion) -> Result<Vec<CatalogTrack>, CatalogError> {
        let rows = (self.ask)(question).await?;
        Ok(rows.iter().filter_map(|row| convert(self.provider, row)).collect())
    }

    fn knows(&self, id: &str) -> bool {
        match self.provider {
            ProviderKind::Spotify => is_spotify_id(id),
            ProviderKind::Tidal => is_tidal_id(id),
            ProviderKind::YoutubeMusic => is_youtube_music_id(id),
            ProviderKind::Qobuz => is_qobuz_id(id),
            ProviderKind::AppleMusic => is_apple_music_id(id),
            ProviderKind::SoundCloud => is_soundcloud_id(id),
            _ => false,
        }
    }
}

#[async_trait]
impl Catalog for PageCatalog {
    fn provider(&self) -> ProviderKind {
        self.provider
    }

    /// Always worth asking: whether the player runs with its port is known only by asking, and
    /// a closed port answers [`CatalogError::NotReady`].
    fn ready(&self) -> bool {
        true
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let text = clean_text(query, MAX_QUERY_CHARS * 4)
            .ok_or_else(|| CatalogError::InvalidInput("the search text is empty".into()))?;
        let text: String = text.chars().take(MAX_QUERY_CHARS).collect();
        let limit = limit.min(MAX_LIMIT);
        let mut found = self.rows(PageQuestion::Search { text, limit }).await?;
        found.truncate(limit);
        Ok(found)
    }

    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError> {
        let Some(code) = normalize_isrc(isrc) else { return Ok(Vec::new()) };
        if matches!(self.provider, ProviderKind::Qobuz | ProviderKind::AppleMusic) {
            // Qobuz's search finds a recording by its code written out, and its rows carry
            // their code (read on Qobuz 8.3.0 on 2026-12-15): only rows with this code count.
            // Apple Music's catalog is asked for the code as such by the page's script when the
            // search text is one (read on music.apple.com on 2026-12-15), and its rows carry
            // their code too.
            let question = PageQuestion::Search { text: code.clone(), limit: MAX_LIMIT };
            let mut found = self.rows(question).await?;
            found.retain(|hit| hit.track.isrc.as_deref() == Some(code.as_str()));
            return Ok(found);
        }
        if self.provider != ProviderKind::Spotify {
            return Ok(Vec::new());
        }
        let text = format!("isrc:{code}");
        let mut found = self.rows(PageQuestion::Search { text, limit: MAX_LIMIT }).await?;
        // The rows carry no code. The search matched on it, and it finds nothing for a code
        // Spotify does not have, so every hit is a recording with this code.
        for hit in &mut found {
            hit.track.isrc = Some(code.clone());
        }
        Ok(found)
    }

    fn isrcs_at_once(&self) -> usize {
        // Apple's catalog takes several codes in one question. The page's script gives two rows
        // a code at most then, and a question carries twenty rows at most.
        if self.provider == ProviderKind::AppleMusic { MAX_LIMIT / 2 } else { 1 }
    }

    async fn by_isrcs(&self, isrcs: &[String]) -> Result<Vec<CatalogTrack>, CatalogError> {
        let codes: Vec<String> =
            isrcs.iter().filter_map(|isrc| normalize_isrc(isrc)).take(MAX_LIMIT / 2).collect();
        if self.provider != ProviderKind::AppleMusic || codes.len() < 2 {
            let mut found = Vec::new();
            for code in &codes {
                found.extend(self.by_isrc(code).await?);
            }
            return Ok(found);
        }
        // Codes with commas between them are asked of Apple's catalog in one request by the
        // page's script (read on music.apple.com on 2026-12-16).
        let question = PageQuestion::Search { text: codes.join(","), limit: MAX_LIMIT };
        let mut found = self.rows(question).await?;
        found.retain(|hit| {
            hit.track.isrc.as_deref().is_some_and(|have| codes.iter().any(|code| code == have))
        });
        Ok(found)
    }

    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError> {
        if !self.knows(id) {
            return Ok(None);
        }
        let found = self.rows(PageQuestion::Id(id.to_owned())).await?;
        if self.provider == ProviderKind::SoundCloud {
            return Ok(match soundcloud_number_of(id) {
                // The track is named by its number: the row with that number, whether the id
                // had the address beside it or not.
                Some(number) => found.into_iter().find(|track| {
                    track.id_in(self.provider).and_then(soundcloud_number_of) == Some(number)
                }),
                // A link names its track by address, or by the code of a share link. The page's
                // script followed it to the one track it names, and its row carries the number.
                None => found.into_iter().next(),
            });
        }
        Ok(found.into_iter().find(|track| track.id_in(self.provider) == Some(id)))
    }
}

/// One row of the page as a checked track. `None` when the row cannot make a valid track.
pub(crate) fn convert(provider: ProviderKind, row: &Value) -> Option<CatalogTrack> {
    let text = |key: &str| row.get(key).and_then(Value::as_str).map(str::to_owned);
    if provider == ProviderKind::Spotify
        && (row.get("isLocal").and_then(Value::as_bool) == Some(true)
            || row.get("isPlayable").and_then(Value::as_bool) == Some(false))
    {
        return None;
    }
    let id = text("id")?;
    let ok = match provider {
        ProviderKind::Spotify => is_spotify_id(&id),
        ProviderKind::Tidal => is_tidal_id(&id),
        ProviderKind::YoutubeMusic => is_youtube_music_id(&id),
        ProviderKind::Qobuz => is_qobuz_id(&id),
        ProviderKind::AppleMusic => is_apple_music_id(&id),
        // A row names its track by number, with its address when both fit the id.
        ProviderKind::SoundCloud => is_soundcloud_number(&id) || is_soundcloud_compound(&id),
        _ => false,
    };
    if !ok {
        return None;
    }
    let artists = row
        .get("artists")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let raw = RawTrack {
        isrc: text("isrc"),
        title: text("title")?,
        version: text("version"),
        artists,
        album: text("album"),
        duration_ms: row
            .get("durationMs")
            .and_then(Value::as_u64)
            .and_then(|ms| ms.try_into().ok()),
        explicit: row.get("explicit").and_then(Value::as_bool),
        year: text("year").as_deref().and_then(year_of),
    };
    let track = build_track(raw, provider, &id)?;
    let artwork = text("cover").and_then(|cover| match provider {
        ProviderKind::Spotify => safe_artwork(&cover, &["i.scdn.co"]),
        ProviderKind::Tidal => tidal_cover(&cover),
        ProviderKind::YoutubeMusic => safe_artwork(
            &cover,
            &["yt3.googleusercontent.com", "lh3.googleusercontent.com", "i.ytimg.com"],
        ),
        ProviderKind::Qobuz => safe_artwork(&cover, &["static.qobuz.com"]),
        ProviderKind::SoundCloud => safe_artwork(&cover, &["i1.sndcdn.com"]),
        ProviderKind::AppleMusic => safe_artwork(
            &cover,
            &[
                "is1-ssl.mzstatic.com",
                "is2-ssl.mzstatic.com",
                "is3-ssl.mzstatic.com",
                "is4-ssl.mzstatic.com",
                "is5-ssl.mzstatic.com",
            ],
        ),
        _ => None,
    });
    let album_id = text("albumId").as_deref().and_then(safe_id);
    Some(CatalogTrack { track, album_id, steps: None, artwork })
}

/// TIDAL's page names a cover by an identifier of five groups of hexadecimal digits. The
/// picture lives on TIDAL's image host under those groups.
fn tidal_cover(cover: &str) -> Option<String> {
    let groups: Vec<&str> = cover.split('-').collect();
    let plain = groups.len() == 5
        && cover.len() == 36
        && groups
            .iter()
            .all(|group| !group.is_empty() && group.bytes().all(|b| b.is_ascii_hexdigit()));
    if !plain {
        return None;
    }
    let address = format!("https://resources.tidal.com/images/{}/640x640.jpg", groups.join("/"));
    safe_artwork(&address, &["resources.tidal.com"])
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::json;

    use super::*;

    fn page(
        provider: ProviderKind,
        rows: Vec<Value>,
    ) -> (PageCatalog, Arc<Mutex<Vec<PageQuestion>>>) {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        let ask: AskPage = Arc::new(move |question| {
            seen.lock().expect("lock").push(question);
            let rows = rows.clone();
            Box::pin(async move { Ok(rows) })
        });
        (PageCatalog::new(provider, ask).expect("a real provider"), asked)
    }

    fn tidal_row() -> Value {
        json!({
            "id": "488529262", "title": "Dog", "version": null, "artists": ["C418"],
            "album": "Minecraft - Volume Alpha", "albumId": "488529240", "durationMs": 146_000,
            "isrc": "TCAAW1157089", "explicit": false, "year": "2011",
            "cover": "9a1adc74-cabf-4773-84b8-baad520a98ca"
        })
    }

    fn spotify_row() -> Value {
        json!({
            "id": "7yJFsHn1OOpV9Q7b0Uofd0", "title": "Dog", "version": null, "artists": ["C418"],
            "album": "Minecraft - Volume Alpha", "albumId": "1TtdtRpeNYliHviOnhWdL7",
            "durationMs": 145_750, "isrc": null, "explicit": false, "year": null,
            "cover": "https://i.scdn.co/image/ab67616d0000b273a6f6056c9ded5242ca245c56"
        })
    }

    #[tokio::test]
    async fn a_tidal_row_becomes_a_checked_track_with_its_cover() {
        let (catalog, _) = page(ProviderKind::Tidal, vec![tidal_row()]);
        let found = catalog.search("C418 Dog", 5).await.expect("search");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].track.isrc.as_deref(), Some("TCAAW1157089"));
        assert_eq!(found[0].track.duration_ms, 146_000);
        assert_eq!(found[0].track.year, Some(2011));
        assert_eq!(found[0].album_id.as_deref(), Some("488529240"));
        assert_eq!(
            found[0].artwork.as_deref(),
            Some(
                "https://resources.tidal.com/images/9a1adc74/cabf/4773/84b8/baad520a98ca/640x640.jpg"
            )
        );
    }

    #[tokio::test]
    async fn rows_the_page_made_up_are_dropped() {
        let mut bad_id = tidal_row();
        bad_id["id"] = json!("../../etc");
        let mut no_title = tidal_row();
        no_title["title"] = json!(null);
        let mut bad_cover = tidal_row();
        bad_cover["cover"] = json!("9a1adc74-cabf-4773-84b8-baad520a98ca/../../x");
        let (catalog, _) = page(ProviderKind::Tidal, vec![bad_id, no_title, bad_cover, json!(7)]);
        let found = catalog.search("anything", 5).await.expect("search");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].artwork, None);

        let mut elsewhere = spotify_row();
        elsewhere["cover"] = json!("https://example.org/picture.jpg");
        let (catalog, _) = page(ProviderKind::Spotify, vec![elsewhere]);
        assert_eq!(catalog.search("anything", 5).await.expect("search")[0].artwork, None);
    }

    #[tokio::test]
    async fn spotify_is_asked_for_a_code_and_its_hits_carry_it() {
        let (catalog, asked) = page(ProviderKind::Spotify, vec![spotify_row()]);
        let found = catalog.by_isrc("tcaaw1157089").await.expect("lookup");
        assert_eq!(found[0].track.isrc.as_deref(), Some("TCAAW1157089"));
        let asked = asked.lock().expect("lock");
        assert_eq!(
            asked.as_slice(),
            [PageQuestion::Search { text: "isrc:TCAAW1157089".into(), limit: MAX_LIMIT }]
        );
    }

    fn apple_music_row() -> Value {
        json!({
            "id": "1514721178", "title": "Twinklestar", "version": null,
            "artists": ["Snail's House"], "album": "Twinklestar - Single", "durationMs": 203_793,
            "isrc": "TCJPL2055648", "explicit": null, "year": "2020",
            "cover": "https://is1-ssl.mzstatic.com/image/thumb/Music113/v4/81/d3/d2/cover.png/300x300bb.jpg"
        })
    }

    #[tokio::test]
    async fn an_apple_music_row_becomes_a_checked_track_and_is_found_by_its_code() {
        let mut other = apple_music_row();
        other["id"] = json!("1514721999");
        other["isrc"] = json!("USAAA2600001");
        let mut elsewhere = apple_music_row();
        elsewhere["id"] = json!("1514721000");
        elsewhere["cover"] = json!("https://example.com/cover.jpg");
        let rows = vec![apple_music_row(), other, elsewhere];
        let (catalog, asked) = page(ProviderKind::AppleMusic, rows);
        let found = catalog.by_isrc("tc-jpl-20-55648").await.expect("answers");
        // The page is asked for the code as text, and only rows that carry it count.
        assert_eq!(
            asked.lock().expect("lock").as_slice(),
            [PageQuestion::Search { text: "TCJPL2055648".into(), limit: MAX_LIMIT }]
        );
        assert_eq!(found.len(), 2);
        let first = &found[0];
        assert_eq!(first.id_in(ProviderKind::AppleMusic), Some("1514721178"));
        assert_eq!(first.track.isrc.as_deref(), Some("TCJPL2055648"));
        assert_eq!(first.track.year, Some(2020));
        assert!(
            first
                .artwork
                .as_deref()
                .is_some_and(|at| at.starts_with("https://is1-ssl.mzstatic.com/"))
        );
        // A cover on a host that is not Apple's is dropped, the track stays.
        assert_eq!(found[1].artwork, None);
        // An id that is not a song's in the catalog is not asked about.
        assert_eq!(catalog.by_id("i.AbCd1234").await.expect("answers"), None);
    }

    fn soundcloud_row() -> Value {
        json!({
            "id": "2302601423.c418:minecraft", "title": "Minecraft", "version": null,
            "artists": ["C418"], "album": null, "durationMs": 254_046,
            "isrc": "TCAAW1157077", "explicit": null, "year": "2011",
            "cover": "https://i1.sndcdn.com/artworks-nA2nFgusTK0Y-0-large.jpg"
        })
    }

    #[tokio::test]
    async fn a_soundcloud_row_is_a_track_by_number_and_a_link_is_followed_by_the_page() {
        let mut elsewhere = soundcloud_row();
        elsewhere["id"] = json!("2302601424.c418:other");
        elsewhere["cover"] = json!("https://example.com/cover.jpg");
        let (catalog, asked) = page(ProviderKind::SoundCloud, vec![soundcloud_row(), elsewhere]);
        // By number, the row with that number.
        let one = catalog.by_id("2302601423").await.expect("answers").expect("found");
        assert_eq!(one.id_in(ProviderKind::SoundCloud), Some("2302601423.c418:minecraft"));
        assert_eq!(one.track.isrc.as_deref(), Some("TCAAW1157077"));
        assert!(one.artwork.as_deref().is_some_and(|at| at.starts_with("https://i1.sndcdn.com/")));
        // By address, the first row the page answered: the page followed the address.
        let by_link = catalog.by_id("c418:minecraft").await.expect("answers").expect("found");
        assert_eq!(by_link.id_in(ProviderKind::SoundCloud), Some("2302601423.c418:minecraft"));
        // A cover on another host is dropped, the track stays.
        let rows = catalog.search("c418 minecraft", 5).await.expect("search");
        assert_eq!(rows[1].artwork, None);
        // Not an id of this service: no question reaches the page.
        let before = asked.lock().expect("lock").len();
        assert_eq!(catalog.by_id("1/2/3").await.expect("answers"), None);
        assert_eq!(catalog.by_id("0123").await.expect("answers"), None);
        assert_eq!(asked.lock().expect("lock").len(), before);
        // No code search: SoundCloud does not search its catalog by code.
        assert!(catalog.by_isrc("TCAAW1157077").await.expect("lookup").is_empty());
        assert_eq!(asked.lock().expect("lock").len(), before);
    }

    #[tokio::test]
    async fn tidal_is_not_asked_for_a_code_and_bad_input_makes_no_call() {
        let (catalog, asked) = page(ProviderKind::Tidal, vec![tidal_row()]);
        assert!(catalog.by_isrc("TCAAW1157089").await.expect("lookup").is_empty());
        assert!(catalog.by_id("not an id").await.expect("lookup").is_none());
        assert!(catalog.search("   ", 5).await.is_err());
        assert!(catalog.search("x", 0).await.expect("search").is_empty());
        assert!(asked.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn by_id_takes_only_the_row_with_that_id() {
        let (catalog, _) = page(ProviderKind::Tidal, vec![tidal_row()]);
        assert!(catalog.by_id("488529262").await.expect("lookup").is_some());
        assert!(catalog.by_id("1").await.expect("lookup").is_none());
    }

    #[test]
    fn only_spotify_and_tidal_have_a_page() {
        let ask: AskPage = Arc::new(|_| Box::pin(async { Ok(Vec::new()) }));
        assert!(PageCatalog::new(ProviderKind::Simulated, ask).is_none());
    }
}

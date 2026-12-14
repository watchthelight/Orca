// <wtl> project: orca | file: crates/catalog/src/sim.rs | author: watchthelight </wtl>
//! An in-memory catalog for tests. A result obtained from it is "Passed simulation", never a live
//! integration.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use async_trait::async_trait;
use orca_protocol::{ProviderKind, ProviderRef, Track};

use crate::matching::normalize_text;
use crate::sanitize::normalize_isrc;
use crate::{Catalog, CatalogError, CatalogTrack};

/// How often each lookup was called.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimCalls {
    /// Calls to `search`.
    pub search: usize,
    /// Calls to `by_isrc`.
    pub by_isrc: usize,
    /// Calls to `by_id`.
    pub by_id: usize,
}

/// A catalog that holds its tracks in memory.
#[derive(Debug)]
pub struct SimCatalog {
    provider: ProviderKind,
    ready: AtomicBool,
    tracks: Vec<CatalogTrack>,
    failure: Mutex<Option<CatalogError>>,
    search: AtomicUsize,
    by_isrc: AtomicUsize,
    by_id: AtomicUsize,
}

impl SimCatalog {
    /// Starts a catalog for `provider`.
    pub fn builder(provider: ProviderKind) -> SimCatalogBuilder {
        SimCatalogBuilder { provider, ready: true, tracks: Vec::new(), failure: None }
    }

    /// How often each lookup was called so far.
    pub fn calls(&self) -> SimCalls {
        SimCalls {
            search: self.search.load(Ordering::SeqCst),
            by_isrc: self.by_isrc.load(Ordering::SeqCst),
            by_id: self.by_id.load(Ordering::SeqCst),
        }
    }

    /// Changes whether the catalog says it is ready.
    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::SeqCst);
    }

    /// Makes every lookup fail with `error`, or work again with `None`.
    pub fn set_failure(&self, error: Option<CatalogError>) {
        if let Ok(mut slot) = self.failure.lock() {
            *slot = error;
        }
    }

    fn check(&self) -> Result<(), CatalogError> {
        if !self.ready.load(Ordering::SeqCst) {
            return Err(CatalogError::NotReady);
        }
        match self.failure.lock() {
            Ok(slot) => slot.clone().map_or(Ok(()), Err),
            Err(_) => Ok(()),
        }
    }
}

/// Builds a [`SimCatalog`].
#[derive(Debug)]
pub struct SimCatalogBuilder {
    provider: ProviderKind,
    ready: bool,
    tracks: Vec<CatalogTrack>,
    failure: Option<CatalogError>,
}

impl SimCatalogBuilder {
    /// Adds a finished catalog track.
    pub fn track(mut self, track: CatalogTrack) -> Self {
        self.tracks.push(track);
        self
    }

    /// Adds a plain track: an id, a title, the artists and a length. `isrc` may be empty.
    pub fn entry(
        mut self,
        id: &str,
        title: &str,
        artists: &[&str],
        duration_ms: u32,
        isrc: Option<&str>,
    ) -> Self {
        let track = Track {
            artwork: None,
            isrc: isrc.and_then(normalize_isrc),
            title: title.to_owned(),
            artists: artists.iter().map(|a| (*a).to_owned()).collect(),
            album: None,
            version: None,
            duration_ms,
            explicit: None,
            year: None,
            refs: vec![ProviderRef { provider: self.provider, id: id.to_owned() }],
        };
        self.tracks.push(CatalogTrack { track, album_id: None, steps: None, artwork: None });
        self
    }

    /// Sets the album position of the track added last.
    pub fn steps(mut self, steps: u32) -> Self {
        if let Some(last) = self.tracks.last_mut() {
            last.steps = Some(steps);
        }
        self
    }

    /// Whether the catalog starts out ready. The default is yes.
    pub fn ready(mut self, ready: bool) -> Self {
        self.ready = ready;
        self
    }

    /// Makes every lookup fail with `error`.
    pub fn failing(mut self, error: CatalogError) -> Self {
        self.failure = Some(error);
        self
    }

    /// The catalog.
    pub fn build(self) -> SimCatalog {
        SimCatalog {
            provider: self.provider,
            ready: AtomicBool::new(self.ready),
            tracks: self.tracks,
            failure: Mutex::new(self.failure),
            search: AtomicUsize::new(0),
            by_isrc: AtomicUsize::new(0),
            by_id: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl Catalog for SimCatalog {
    fn provider(&self) -> ProviderKind {
        self.provider
    }

    fn ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError> {
        self.search.fetch_add(1, Ordering::SeqCst);
        self.check()?;
        let wanted = normalize_text(query);
        let words: Vec<&str> = wanted.split(' ').filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .tracks
            .iter()
            .filter(|t| {
                let text =
                    normalize_text(&format!("{} {}", t.track.title, t.track.artists.join(" ")));
                words.iter().all(|w| text.split(' ').any(|have| have == *w))
            })
            .take(limit)
            .cloned()
            .collect())
    }

    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError> {
        self.by_isrc.fetch_add(1, Ordering::SeqCst);
        self.check()?;
        let Some(code) = normalize_isrc(isrc) else { return Ok(Vec::new()) };
        let mut found: Vec<CatalogTrack> = self
            .tracks
            .iter()
            .filter(|t| t.track.isrc.as_deref() == Some(code.as_str()))
            .cloned()
            .collect();
        found.sort_by_key(|t| t.steps.unwrap_or(u32::MAX));
        Ok(found)
    }

    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError> {
        self.by_id.fetch_add(1, Ordering::SeqCst);
        self.check()?;
        Ok(self.tracks.iter().find(|t| t.id_in(self.provider) == Some(id)).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> SimCatalog {
        SimCatalog::builder(ProviderKind::Tidal)
            .entry("1", "Subwoofer Lullaby", &["C418"], 209_000, Some("TCAAW1157071"))
            .steps(7)
            .entry("2", "Subwoofer Lullaby", &["C418"], 209_000, Some("TCAAW1157071"))
            .steps(2)
            .entry("3", "Wet Hands", &["C418"], 90_000, None)
            .build()
    }

    #[tokio::test]
    async fn search_matches_words_of_title_and_artist() {
        let c = catalog();
        assert_eq!(c.search("subwoofer lullaby c418", 10).await.expect("search").len(), 2);
        assert_eq!(c.search("c418", 2).await.expect("search").len(), 2);
        assert_eq!(c.search("nothing here", 10).await.expect("search").len(), 0);
        assert_eq!(c.search("", 10).await.expect("search").len(), 0);
        assert_eq!(c.calls().search, 4);
    }

    #[tokio::test]
    async fn isrc_lookup_puts_the_fewest_steps_first() {
        let c = catalog();
        let found = c.by_isrc("tcaaw1157071").await.expect("lookup");
        let ids: Vec<_> = found.iter().filter_map(|t| t.id_in(ProviderKind::Tidal)).collect();
        assert_eq!(ids, ["2", "1"]);
        assert!(c.by_isrc("bad").await.expect("lookup").is_empty());
    }

    #[tokio::test]
    async fn id_lookup_and_failures() {
        let c = catalog();
        assert!(c.by_id("3").await.expect("lookup").is_some());
        assert!(c.by_id("99").await.expect("lookup").is_none());
        c.set_failure(Some(CatalogError::Status(500)));
        assert_eq!(c.by_id("3").await.expect_err("fails"), CatalogError::Status(500));
        c.set_failure(None);
        c.set_ready(false);
        assert_eq!(c.by_id("3").await.expect_err("not ready"), CatalogError::NotReady);
        assert!(!c.ready());
    }
}

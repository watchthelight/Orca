// <wtl> project: orca | file: crates/catalog/src/chain.rs | author: watchthelight </wtl>
//! Several catalogs of one provider, asked in order.
//!
//! The first one that finds something answers. One that cannot be asked right now, or that
//! fails, hands the question to the next.

use std::sync::Arc;

use async_trait::async_trait;
use orca_protocol::ProviderKind;

use crate::error::CatalogError;
use crate::{Catalog, CatalogTrack};

/// Catalogs of one provider, in the order they are asked.
#[derive(Clone, Debug)]
pub struct Chain {
    links: Vec<Arc<dyn Catalog>>,
}

/// What the links said so far when none of them found anything.
#[derive(Default)]
struct Nothing {
    answered: bool,
    failure: Option<CatalogError>,
}

impl Nothing {
    fn failed(&mut self, error: CatalogError) {
        // "Cannot be asked" says the least, so any other failure replaces it.
        if self.failure.as_ref().is_none_or(|kept| *kept == CatalogError::NotReady) {
            self.failure = Some(error);
        }
    }

    fn end<T: Default>(self) -> Result<T, CatalogError> {
        if self.answered {
            return Ok(T::default());
        }
        Err(self.failure.unwrap_or(CatalogError::NotReady))
    }
}

impl Chain {
    /// `None` when there is no catalog, or when they are not all of one provider.
    pub fn new(links: Vec<Arc<dyn Catalog>>) -> Option<Self> {
        let provider = links.first()?.provider();
        links.iter().all(|link| link.provider() == provider).then_some(Self { links })
    }

    fn ready_links(&self) -> impl Iterator<Item = &Arc<dyn Catalog>> {
        self.links.iter().filter(|link| link.ready())
    }
}

#[async_trait]
impl Catalog for Chain {
    fn provider(&self) -> ProviderKind {
        self.links.first().map_or(ProviderKind::Simulated, |link| link.provider())
    }

    fn ready(&self) -> bool {
        self.links.iter().any(|link| link.ready())
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError> {
        let mut nothing = Nothing::default();
        for link in self.ready_links() {
            match link.search(query, limit).await {
                Ok(found) if !found.is_empty() => return Ok(found),
                Ok(_) => nothing.answered = true,
                Err(error) => nothing.failed(error),
            }
        }
        nothing.end()
    }

    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError> {
        let mut nothing = Nothing::default();
        for link in self.ready_links() {
            match link.by_isrc(isrc).await {
                Ok(found) if !found.is_empty() => return Ok(found),
                Ok(_) => nothing.answered = true,
                Err(error) => nothing.failed(error),
            }
        }
        nothing.end()
    }

    fn isrcs_at_once(&self) -> usize {
        self.ready_links().map(|link| link.isrcs_at_once()).max().unwrap_or(1).max(1)
    }

    /// Each catalog in turn is asked about the codes the ones before it had nothing for.
    async fn by_isrcs(&self, isrcs: &[String]) -> Result<Vec<CatalogTrack>, CatalogError> {
        let mut nothing = Nothing::default();
        let mut found: Vec<CatalogTrack> = Vec::new();
        let mut open: Vec<String> = isrcs.to_vec();
        for link in self.ready_links() {
            if open.is_empty() {
                break;
            }
            for some in open.clone().chunks(link.isrcs_at_once().max(1)) {
                match link.by_isrcs(some).await {
                    Ok(tracks) => {
                        nothing.answered = true;
                        for track in tracks {
                            open.retain(|code| track.track.isrc.as_deref() != Some(code.as_str()));
                            found.push(track);
                        }
                    }
                    Err(error) => nothing.failed(error),
                }
            }
        }
        if found.is_empty() { nothing.end() } else { Ok(found) }
    }

    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError> {
        let mut nothing = Nothing::default();
        for link in self.ready_links() {
            match link.by_id(id).await {
                Ok(Some(found)) => return Ok(Some(found)),
                Ok(None) => nothing.answered = true,
                Err(error) => nothing.failed(error),
            }
        }
        nothing.end()
    }
}

#[cfg(test)]
mod tests {
    use orca_protocol::{ProviderRef, Track};

    use super::*;
    use crate::SimCatalog;

    fn track(id: &str, title: &str) -> CatalogTrack {
        let track = Track {
            artwork: None,
            isrc: Some("TCAAW1157089".into()),
            title: title.into(),
            artists: vec!["C418".into()],
            album: None,
            version: None,
            duration_ms: 146_000,
            explicit: None,
            year: None,
            refs: vec![ProviderRef { provider: ProviderKind::Tidal, id: id.into() }],
        };
        CatalogTrack { track, album_id: None, steps: None, artwork: None }
    }

    fn catalog(tracks: &[CatalogTrack], ready: bool) -> Arc<SimCatalog> {
        let mut builder = SimCatalog::builder(ProviderKind::Tidal).ready(ready);
        for one in tracks {
            builder = builder.track(one.clone());
        }
        Arc::new(builder.build())
    }

    #[tokio::test]
    async fn the_first_catalog_that_finds_something_answers() {
        let first = catalog(&[], true);
        let second = catalog(&[track("2", "Dog")], true);
        let chain = Chain::new(vec![first.clone(), second.clone()]).expect("one provider");
        assert_eq!(chain.search("Dog", 5).await.expect("search").len(), 1);
        assert_eq!(chain.by_isrc("TCAAW1157089").await.expect("lookup").len(), 1);
        assert!(chain.by_id("2").await.expect("lookup").is_some());
        assert_eq!((first.calls().search, second.calls().search), (1, 1));

        let chain = Chain::new(vec![second.clone(), first.clone()]).expect("one provider");
        assert_eq!(chain.search("Dog", 5).await.expect("search").len(), 1);
        assert_eq!(first.calls().search, 1);
    }

    #[tokio::test]
    async fn nothing_found_is_an_answer_and_nobody_to_ask_is_not() {
        let empty = Chain::new(vec![catalog(&[], true)]).expect("one provider");
        assert!(empty.search("Dog", 5).await.expect("search").is_empty());
        assert!(empty.by_id("2").await.expect("lookup").is_none());

        let closed = Chain::new(vec![catalog(&[track("2", "Dog")], false)]).expect("one provider");
        assert!(!closed.ready());
        assert_eq!(closed.search("Dog", 5).await, Err(CatalogError::NotReady));
    }

    #[test]
    fn catalogs_of_two_providers_make_no_chain() {
        let other: Arc<dyn Catalog> = Arc::new(SimCatalog::builder(ProviderKind::Spotify).build());
        assert!(Chain::new(vec![catalog(&[], true), other]).is_none());
        assert!(Chain::new(Vec::new()).is_none());
    }
}

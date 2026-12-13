// <wtl> project: orca | file: crates/catalog/src/library.rs | author: watchthelight </wtl>
//! The listener's own library at a service, through its official web API on their sign-in:
//! playlists, liked songs, saved albums, an album's or an artist's tracks, and search results
//! that are albums and artists as well as tracks. Liking a track and adding tracks to a playlist
//! change the listener's account and are only done when they ask for it.
//!
//! The players' own pages are not used for any of this: decision 0009 allows them search and one
//! track's details only.

use async_trait::async_trait;
use orca_protocol::ProviderKind;
use serde::{Deserialize, Serialize};

use crate::{CatalogError, CatalogTrack};

/// What kind of list a [`Shelf`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShelfKind {
    /// A playlist, the listener's own or one they follow.
    Playlist,
    /// An album.
    Album,
    /// The listener's liked songs (Spotify) or favorite tracks (TIDAL).
    Liked,
}

/// A list of tracks the listener can open: a playlist, an album, or their liked songs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shelf {
    pub kind: ShelfKind,
    /// The service's id. Empty for the liked songs.
    pub id: String,
    pub name: String,
    /// Who made it: the playlist's owner or the album's artists.
    pub by: Option<String>,
    /// How many tracks it holds, when the service says.
    pub count: Option<u32>,
    /// Address of its picture on the service's image host.
    pub artwork: Option<String>,
    /// Whether the listener may add tracks to it.
    pub editable: bool,
}

/// An artist as a search or a track names them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
    pub artwork: Option<String>,
}

/// What an artist page shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtistPage {
    pub artist: ArtistRef,
    /// Their most played tracks, when the service gives them.
    pub top: Vec<CatalogTrack>,
    /// Their albums, newest first as the service orders them.
    pub albums: Vec<Shelf>,
}

/// One page of a longer list, and where the next one starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// What to pass to get the next page. `None` on the last one.
    pub next: Option<String>,
}

impl<T> Page<T> {
    /// A page with nothing after it.
    pub fn last(items: Vec<T>) -> Self {
        Self { items, next: None }
    }
}

/// What a search found, of every kind asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub tracks: Vec<CatalogTrack>,
    pub albums: Vec<Shelf>,
    pub artists: Vec<ArtistRef>,
}

/// The listener's library at one service.
#[async_trait]
pub trait Library: Send + Sync + std::fmt::Debug {
    fn provider(&self) -> ProviderKind;

    /// The listener's playlists, their own and the ones they follow.
    async fn playlists(&self, from: Option<&str>) -> Result<Page<Shelf>, CatalogError>;

    /// The albums the listener saved.
    async fn albums(&self, from: Option<&str>) -> Result<Page<Shelf>, CatalogError>;

    /// The tracks of a playlist, an album, or the liked songs.
    async fn tracks(
        &self,
        kind: ShelfKind,
        id: &str,
        from: Option<&str>,
    ) -> Result<Page<CatalogTrack>, CatalogError>;

    /// Tracks, albums and artists for a search text.
    async fn find(&self, query: &str) -> Result<Found, CatalogError>;

    /// An artist's page.
    async fn artist(&self, id: &str) -> Result<ArtistPage, CatalogError>;

    /// Which of these tracks the listener liked, in the same order.
    async fn liked(&self, ids: &[String]) -> Result<Vec<bool>, CatalogError>;

    /// Likes a track, or takes the like back.
    async fn like(&self, id: &str, on: bool) -> Result<(), CatalogError>;

    /// Adds tracks to the end of one of the listener's playlists.
    async fn add_to_playlist(&self, playlist: &str, ids: &[String]) -> Result<(), CatalogError>;
}

/// Longest search text the library sends, in characters.
pub(crate) const MAX_FIND_CHARS: usize = 250;

/// The search text as it is sent: trimmed and cut, or an error when nothing is left.
pub(crate) fn find_text(query: &str) -> Result<String, CatalogError> {
    let text = crate::sanitize::clean_text(query, MAX_FIND_CHARS * 4)
        .ok_or_else(|| CatalogError::InvalidInput("the search text is empty".into()))?;
    Ok(text.chars().take(MAX_FIND_CHARS).collect())
}

// <wtl> project: orca | file: apps/desktop/src-tauri/src/library.rs | author: watchthelight </wtl>
//! The listener's own library at their service, for the Add tracks panel: playlists, liked songs,
//! saved albums, albums and artists in search, and the two changes the listener can ask for (a
//! like, tracks added to one of their playlists). Everything goes through the service's official
//! web API on the listener's own sign-in (`orca_catalog::Library`), never through the player's
//! page.

use std::sync::Arc;

use orca_catalog::{CatalogError, CatalogTrack, Library, Shelf, ShelfKind, TokenSource};
use serde::Serialize;

use crate::accounts::Accounts;
use crate::players::Player;
use crate::pod::Hit;

/// Why the library cannot be shown or changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LibraryFailure {
    /// Not signed in to this service in Orca.
    NotSignedIn,
    /// The player app was not started by Orca, so its page cannot be asked.
    PlayerClosed,
    /// Signed in before Orca asked for the library: a new sign-in grants it.
    SignInAgain,
    /// The service refused (status 401 or 403).
    Refused,
    /// The service has no such list or artist.
    Missing,
    /// The service did not answer.
    Failed {
        /// What went wrong, without anything the service sent back in full.
        detail: String,
    },
}

impl From<CatalogError> for LibraryFailure {
    fn from(error: CatalogError) -> Self {
        match error {
            CatalogError::NotReady => Self::NotSignedIn,
            CatalogError::Auth(_) | CatalogError::Status(401 | 403) => Self::Refused,
            CatalogError::Status(404) => Self::Missing,
            other => Self::Failed { detail: other.to_string() },
        }
    }
}

/// Where the library of one service stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LibraryState {
    pub signed_in: bool,
    /// The kept sign-in lacks permissions this version asks for.
    pub sign_in_again: bool,
    /// The library is reached through the player app itself, not a sign-in: then `signed_in`
    /// says whether the app runs with the port Orca opens (Spotify, decision 0015).
    pub through_player: bool,
}

/// One page of tracks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrackPage {
    pub items: Vec<Hit>,
    pub next: Option<String>,
}

/// One page of playlists or albums.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShelfPage {
    pub items: Vec<Shelf>,
    pub next: Option<String>,
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub tracks: Vec<Hit>,
    pub albums: Vec<Shelf>,
    pub artists: Vec<orca_catalog::ArtistRef>,
}

/// An artist page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Artist {
    pub artist: orca_catalog::ArtistRef,
    pub top: Vec<Hit>,
    pub albums: Vec<Shelf>,
}

fn hits(tracks: Vec<CatalogTrack>) -> Vec<Hit> {
    tracks.into_iter().map(|entry| Hit { track: entry.track, artwork: entry.artwork }).collect()
}

/// Spotify's Liked Songs through the app's own library service, with `like` changing one
/// track first (decision 0015).
async fn spotify_liked(ids: &[String], like: Option<bool>) -> Result<Vec<bool>, LibraryFailure> {
    if ids.iter().any(|id| !orca_catalog::is_spotify_id(id)) {
        return Err(LibraryFailure::Missing);
    }
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    orca_players::attach::spotify_liked(ids, like).await.map_err(|error| match error {
        orca_players::attach::AttachError::Closed | orca_players::attach::AttachError::Wrong(_) => {
            LibraryFailure::PlayerClosed
        }
        other => LibraryFailure::Failed { detail: other.to_string() },
    })
}

/// Longest search text that is sent.
const MAX_QUERY_CHARS: usize = 200;
/// Most tracks one call checks or adds.
const MAX_IDS: usize = 200;

impl Accounts {
    /// Whether the library of `player` can be shown, and whether a new sign-in is needed first.
    pub async fn library_state(&self, player: Player) -> LibraryState {
        if player == Player::Spotify {
            // Spotify's library goes through the app (decision 0015): no sign-in, no dashboard.
            let reachable =
                orca_players::attach::reachable(orca_protocol::ProviderKind::Spotify).await;
            return LibraryState {
                signed_in: reachable,
                sign_in_again: false,
                through_player: true,
            };
        }
        let Some(source) = self.signed_in_source(player) else {
            return LibraryState { signed_in: false, sign_in_again: false, through_player: false };
        };
        // The token answer says which scopes the kept sign-in has.
        let _ = source.access_token().await;
        LibraryState {
            signed_in: source.is_signed_in(),
            sign_in_again: !source.missing_scopes().await.is_empty(),
            through_player: false,
        }
    }

    /// The library of `player` on the listener's own sign-in.
    async fn library(&self, player: Player) -> Result<Arc<dyn Library>, LibraryFailure> {
        let state = self.library_state(player).await;
        if !state.signed_in {
            return Err(LibraryFailure::NotSignedIn);
        }
        if state.sign_in_again {
            return Err(LibraryFailure::SignInAgain);
        }
        self.library_of(player).ok_or(LibraryFailure::NotSignedIn)
    }

    pub async fn playlists(
        &self,
        player: Player,
        from: Option<String>,
    ) -> Result<ShelfPage, LibraryFailure> {
        let page = self.library(player).await?.playlists(from.as_deref()).await?;
        Ok(ShelfPage { items: page.items, next: page.next })
    }

    pub async fn albums(
        &self,
        player: Player,
        from: Option<String>,
    ) -> Result<ShelfPage, LibraryFailure> {
        let page = self.library(player).await?.albums(from.as_deref()).await?;
        Ok(ShelfPage { items: page.items, next: page.next })
    }

    pub async fn shelf_tracks(
        &self,
        player: Player,
        kind: ShelfKind,
        id: String,
        from: Option<String>,
    ) -> Result<TrackPage, LibraryFailure> {
        let page = self.library(player).await?.tracks(kind, &id, from.as_deref()).await?;
        Ok(TrackPage { items: hits(page.items), next: page.next })
    }

    pub async fn find(&self, player: Player, query: String) -> Result<Found, LibraryFailure> {
        let query: String = query.trim().chars().take(MAX_QUERY_CHARS).collect();
        if query.is_empty() {
            return Ok(Found { tracks: Vec::new(), albums: Vec::new(), artists: Vec::new() });
        }
        let found = self.library(player).await?.find(&query).await?;
        Ok(Found { tracks: hits(found.tracks), albums: found.albums, artists: found.artists })
    }

    pub async fn artist(&self, player: Player, id: String) -> Result<Artist, LibraryFailure> {
        let page = self.library(player).await?.artist(&id).await?;
        Ok(Artist { artist: page.artist, top: hits(page.top), albums: page.albums })
    }

    pub async fn liked(
        &self,
        player: Player,
        ids: Vec<String>,
    ) -> Result<Vec<bool>, LibraryFailure> {
        let ids: Vec<String> = ids.into_iter().take(MAX_IDS).collect();
        if player == Player::Spotify {
            return spotify_liked(&ids, None).await;
        }
        Ok(self.library(player).await?.liked(&ids).await?)
    }

    pub async fn like(&self, player: Player, id: String, on: bool) -> Result<(), LibraryFailure> {
        if player == Player::Spotify {
            let now = spotify_liked(std::slice::from_ref(&id), Some(on)).await?;
            // The app's own read after the change must agree, or the like did not hold.
            return if now.first() == Some(&on) {
                Ok(())
            } else {
                Err(LibraryFailure::Failed { detail: "Spotify did not keep the change".into() })
            };
        }
        Ok(self.library(player).await?.like(&id, on).await?)
    }

    pub async fn add_to_playlist(
        &self,
        player: Player,
        playlist: String,
        ids: Vec<String>,
    ) -> Result<(), LibraryFailure> {
        let ids: Vec<String> = ids.into_iter().take(MAX_IDS).collect();
        Ok(self.library(player).await?.add_to_playlist(&playlist, &ids).await?)
    }
}

// <wtl> project: orca | file: crates/catalog/src/lib.rs | author: watchthelight </wtl>
//! Track lookup in the providers' catalogs and matching of one recording across services.
//!
//! What is here:
//! - [`parse_track_link`] reads a pasted Spotify or TIDAL track link. It never fetches anything.
//! - [`Catalog`] is the lookup trait. [`TidalCatalog`] and [`SpotifyCatalog`] implement it against
//!   the providers' official web APIs, [`SimCatalog`] is the in-memory stand-in for tests.
//!   [`PageCatalog`] asks the listener's own player through its page, and [`Chain`] asks
//!   several catalogs of one provider in order.
//! - [`TokenSource`] hands out access tokens: [`ClientCredentials`] for development builds and
//!   [`AuthCodeSource`] (authorization code with PKCE, loopback redirect) for listeners, with a
//!   [`TokenStore`] for the refresh token.
//! - [`Library`] is the listener's own library at a service: playlists, liked songs, albums,
//!   artists, and the two changes Orca makes on request (a like, tracks added to a playlist).
//! - [`matching`] scores one catalog entry against a wanted track.
//! - [`Resolver`] finds this side's version of a track: own id, then ISRC, then text.
//!
//! Everything a provider sends back is untrusted. Tracks leave this crate only after they pass the
//! protocol's own validation, artwork only from the providers' image hosts.

mod artwork;
mod chain;
mod error;
mod http;
mod library;
mod link;
mod loopback;
pub mod matching;
mod page;
mod page_library;
mod picture;
mod pkce;
mod resolver;
mod sanitize;
mod secret;
mod sim;
mod spotify;
mod store;
mod tidal;
mod token;

#[cfg(test)]
mod live;
#[cfg(test)]
mod testutil;

use async_trait::async_trait;
use orca_protocol::{ProviderKind, Track};

pub use artwork::{ARTWORK_HOSTS, Artwork, MAX_ARTWORK_BYTES, cover_address, looks_like_picture};
pub use chain::Chain;
pub use error::CatalogError;
pub use http::ALLOWED_HOSTS;
pub use library::{ArtistPage, ArtistRef, Found, Library, Page, Shelf, ShelfKind};
pub use link::{
    is_apple_music_id, is_qobuz_id, is_soundcloud_address, is_soundcloud_compound,
    is_soundcloud_id, is_soundcloud_number, is_soundcloud_short, is_spotify_id, is_tidal_id,
    is_youtube_music_id, parse_track_link, soundcloud_number_of,
};
pub use page::{AskPage, PageAnswer, PageCatalog, PageQuestion};
pub use page_library::{AskLibrary, LibraryAnswer, PageLibrary, PageProfile};
pub use picture::{
    MAX_PICTURE_BYTES, PictureError, discord_picture, discord_picture_stand_in, fetch_picture,
    spotify_picture_url, tidal_picture_url,
};
pub use resolver::{FAILURE_TTL, Resolution, ResolveReport, Resolver, Source};
pub use sanitize::normalize_isrc;
pub use secret::Secret;
pub use sim::{SimCalls, SimCatalog, SimCatalogBuilder};
pub use spotify::SpotifyCatalog;
#[cfg(windows)]
pub use store::WindowsCredentialStore;
pub use store::{MemoryTokenStore, TokenStore};
pub use tidal::TidalCatalog;
pub use token::{
    AuthCodeSource, AuthConfig, ClientCredentials, DEFAULT_SIGN_IN_WAIT, DISCORD_HOSTS,
    DISCORD_REDIRECT_PORT, DISCORD_SCOPES, EXPIRY_MARGIN, SPOTIFY_REDIRECT_PORT, SPOTIFY_SCOPES,
    SignIn, TIDAL_REDIRECT_PORT, TIDAL_SCOPES, TokenSource,
};

/// One track as a provider's catalog knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogTrack {
    /// The protocol track, with this provider's id in `refs`.
    pub track: Track,
    /// The id of the album the track was found on.
    pub album_id: Option<String>,
    /// TIDAL: the place of the track in its album's play order, counted from 0. `None` when it
    /// is unknown, and always `None` for Spotify.
    pub steps: Option<u32>,
    /// The `https` address of the cover, on the provider's own image host.
    pub artwork: Option<String>,
}

impl CatalogTrack {
    /// The id this track has in the catalog of `provider`.
    pub fn id_in(&self, provider: ProviderKind) -> Option<&str> {
        self.track.refs.iter().find(|r| r.provider == provider).map(|r| r.id.as_str())
    }
}

/// Lookup in one provider's catalog.
#[async_trait]
pub trait Catalog: Send + Sync + std::fmt::Debug {
    /// Which provider this catalog belongs to.
    fn provider(&self) -> ProviderKind;
    /// Whether lookups can work right now: signed in, or development credentials present. A
    /// catalog behind the player's page always says yes and answers `NotReady` when asked.
    fn ready(&self) -> bool;
    /// Text search, best hit first.
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<CatalogTrack>, CatalogError>;
    /// Every track that carries this ISRC. For TIDAL the one with the fewest steps comes first.
    async fn by_isrc(&self, isrc: &str) -> Result<Vec<CatalogTrack>, CatalogError>;
    /// One track by its id in this catalog. `None` when the catalog does not know it.
    async fn by_id(&self, id: &str) -> Result<Option<CatalogTrack>, CatalogError>;
    /// How many ISRCs one call of [`Catalog::by_isrcs`] takes. 1 for a catalog that is asked
    /// about one recording at a time.
    fn isrcs_at_once(&self) -> usize {
        1
    }
    /// The tracks that carry any of these ISRCs, found the cheapest way the catalog has: in one
    /// call where it takes several codes, in no order, and with nothing a yes or no does not
    /// need (no place in the album). It is for saying whether a track is there before it is
    /// queued; what is queued is looked up with [`Catalog::by_isrc`]. At most
    /// [`Catalog::isrcs_at_once`] codes.
    async fn by_isrcs(&self, isrcs: &[String]) -> Result<Vec<CatalogTrack>, CatalogError> {
        let mut found = Vec::new();
        for isrc in isrcs {
            found.extend(self.by_isrc(isrc).await?);
        }
        Ok(found)
    }
}

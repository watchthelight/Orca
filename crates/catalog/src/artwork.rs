// <wtl> project: orca | file: crates/catalog/src/artwork.rs | author: watchthelight </wtl>
//! Fetching a cover picture from a provider's image host.
//!
//! The address comes out of a catalog answer and is treated as untrusted. Only `https`, only the
//! image hosts below, no redirect, a size cap, and the bytes have to start like a picture.

use url::Url;

use crate::error::CatalogError;
use crate::http::{Http, Request};

/// The hosts covers are fetched from: TIDAL's and Spotify's image hosts. Spotify draws the
/// square of four covers of a playlist without its own picture at mosaic.scdn.co, and the covers
/// of the playlists it makes (Top Songs, daylist, mixes, Blends) on hosts of spotifycdn.com.
/// YouTube Music's covers are on Google's image hosts, and a video's picture on i.ytimg.com.
/// Qobuz's covers are on static.qobuz.com, and Apple Music's on the five image hosts of
/// mzstatic.com. SoundCloud's are on i1.sndcdn.com.
pub const ARTWORK_HOSTS: [&str; 18] = [
    "resources.tidal.com",
    "i.scdn.co",
    "mosaic.scdn.co",
    "pickasso.spotifycdn.com",
    "daylist.spotifycdn.com",
    "seed-mix-image.spotifycdn.com",
    "blend-playlist-covers.spotifycdn.com",
    "lexicon-assets.spotifycdn.com",
    "yt3.googleusercontent.com",
    "lh3.googleusercontent.com",
    "i.ytimg.com",
    "static.qobuz.com",
    "is1-ssl.mzstatic.com",
    "is2-ssl.mzstatic.com",
    "is3-ssl.mzstatic.com",
    "is4-ssl.mzstatic.com",
    "is5-ssl.mzstatic.com",
    "i1.sndcdn.com",
];
/// A cover address another side sent, kept when it is a plain https address on one of the hosts
/// covers are fetched from, and refused otherwise.
pub fn cover_address(raw: &str) -> Option<String> {
    crate::sanitize::safe_artwork(raw, &ARTWORK_HOSTS)
}

/// The largest cover that is read.
pub const MAX_ARTWORK_BYTES: usize = 4 * 1024 * 1024;

/// Whether `bytes` start like a JPEG, PNG or WebP picture.
pub fn looks_like_picture(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || (bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP")
}

/// Fetches covers.
#[derive(Clone, Debug)]
pub struct Artwork {
    http: Http,
}

impl Artwork {
    /// A fetcher with its own HTTP client.
    pub fn new() -> Result<Self, CatalogError> {
        Ok(Self { http: Http::for_hosts(&ARTWORK_HOSTS, MAX_ARTWORK_BYTES)? })
    }

    /// The bytes of the picture at `address`.
    pub async fn fetch(&self, address: &str) -> Result<Vec<u8>, CatalogError> {
        let url =
            Url::parse(address).map_err(|_| CatalogError::InvalidInput("not an address".into()))?;
        let answer = self.http.send(Request::get(url, "image/*")).await?;
        if answer.status != 200 {
            return Err(CatalogError::Status(answer.status));
        }
        if !looks_like_picture(&answer.body) {
            return Err(CatalogError::BadResponse("not a picture".into()));
        }
        Ok(answer.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sent_cover_is_kept_only_on_a_cover_host() {
        let spotify = "https://i.scdn.co/image/ab67616d0000b273";
        assert_eq!(cover_address(spotify).as_deref(), Some(spotify));
        let tidal = "https://resources.tidal.com/images/a/b/c/d/e/320x320.jpg";
        assert_eq!(cover_address(tidal).as_deref(), Some(tidal));
        assert_eq!(cover_address("https://evil.example/a.jpg"), None);
        assert_eq!(cover_address("http://i.scdn.co/image/x"), None);
    }

    #[tokio::test]
    async fn only_the_image_hosts_are_called() {
        let artwork = Artwork::new().expect("a client");
        for address in [
            "http://resources.tidal.com/images/a/640x640.jpg",
            "https://resources.tidal.com.example.org/a.jpg",
            "https://openapi.tidal.com/v2/tracks/1",
            "https://resources.tidal.com:8443/a.jpg",
        ] {
            let refused = artwork.fetch(address).await;
            assert!(matches!(refused, Err(CatalogError::Blocked(_))), "{address}: {refused:?}");
        }
        assert!(matches!(artwork.fetch("cover").await, Err(CatalogError::InvalidInput(_))));
    }

    #[test]
    fn a_picture_is_told_by_its_first_bytes() {
        assert!(looks_like_picture(&[0xff, 0xd8, 0xff, 0xe0]));
        assert!(looks_like_picture(b"\x89PNG\r\n\x1a\n...."));
        assert!(looks_like_picture(b"RIFF\x00\x00\x00\x00WEBPVP8 "));
        assert!(!looks_like_picture(b"<html>"));
        assert!(!looks_like_picture(b""));
    }
}

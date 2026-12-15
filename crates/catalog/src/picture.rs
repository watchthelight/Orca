// <wtl> project: orca | file: crates/catalog/src/picture.rs | author: watchthelight </wtl>
//! The profile picture of the signed-in account at Spotify or TIDAL.
//!
//! Spotify: `GET /v1/me` answers with `images` and needs no scope. Its `email` and
//! `display_name` fields are not read here.
//!
//! TIDAL: the user resource has no picture. `GET /v2/users/me?include=artist` (scope
//! `user.read`) names the user's artist resource, and `GET /v2/artists/{id}?include=profileArt`
//! holds the picture as `artworks` with `files: [{href, meta: {width, height}}]`
//! (OpenAPI document 2026.12.10.1).
//!
//! Every address comes out of an answer and is untrusted: only `https`, only the image hosts of
//! [`ARTWORK_HOSTS`]. A picture on any other host, such as the Facebook hosts that Spotify
//! accounts linked to Facebook point to, counts as no picture and is never contacted.

use std::sync::Arc;

use serde_json::Value;
use thiserror::Error;
use url::Url;

use crate::artwork::{ARTWORK_HOSTS, looks_like_picture};
use crate::error::CatalogError;
use crate::http::{Api, Http, Request};
use crate::sanitize::{safe_artwork, safe_id};
use crate::token::TokenSource;

const SPOTIFY_BASE: &str = "https://api.spotify.com/v1";
const TIDAL_BASE: &str = "https://openapi.tidal.com/v2";
const TIDAL_MEDIA_TYPE: &str = "application/vnd.api+json";
const QUOTA_MARKER: &str = "QUOTA_EXCEEDED";
/// The smallest width that is good enough, in pixels. A smaller picture is taken only when
/// nothing wider exists.
const WANTED_WIDTH: u64 = 128;
/// The largest picture that is read.
pub const MAX_PICTURE_BYTES: usize = 2 * 1024 * 1024;

/// Why no picture came back.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PictureError {
    /// Nobody is signed in at the service.
    #[error("not signed in")]
    NotSignedIn,
    /// The kept sign-in lacks the scope the picture needs: the listener signs in again.
    #[error("sign in again to use the picture")]
    NeedsSignInAgain,
    /// The player app the picture is read from was not started by Orca (Spotify, decision 0015).
    #[error("open the player from Orca")]
    PlayerClosed,
    /// The account has no picture, or it is on a host this crate does not contact.
    #[error("no picture")]
    NoPicture,
    /// The connection or the answer failed.
    #[error("network: {0}")]
    Network(String),
}

fn network(error: CatalogError) -> PictureError {
    PictureError::Network(error.to_string())
}

/// The address of the picture of the Spotify account behind `tokens`.
pub async fn spotify_picture_url(tokens: Arc<dyn TokenSource>) -> Result<String, PictureError> {
    let api = Api::new(Http::new().map_err(network)?, tokens, Some(QUOTA_MARKER));
    spotify_at(&api, SPOTIFY_BASE).await
}

/// The address of the picture of the TIDAL account behind `tokens`. A sign-in made before
/// Orca asked for `user.read` answers [`PictureError::NeedsSignInAgain`].
pub async fn tidal_picture_url(tokens: Arc<dyn TokenSource>) -> Result<String, PictureError> {
    let api = Api::new(Http::new().map_err(network)?, tokens, None);
    tidal_at(&api, TIDAL_BASE).await
}

/// Discord's API and image hosts, the only ones the Discord picture uses.
const DISCORD_API: &str = "https://discord.com/api/v10";
const DISCORD_API_HOSTS: [&str; 1] = ["discord.com"];
const DISCORD_CDN_HOSTS: [&str; 1] = ["cdn.discordapp.com"];

/// The Discord profile picture of the account behind `tokens` (the `identify` scope), as a PNG
/// of 256 pixels. An account with no picture of its own gets Discord's default one, as Discord
/// shows it.
pub async fn discord_picture(tokens: Arc<dyn TokenSource>) -> Result<Vec<u8>, PictureError> {
    let api = Api::new(
        Http::for_hosts(&DISCORD_API_HOSTS, MAX_PICTURE_BYTES).map_err(network)?,
        tokens,
        None,
    );
    let cdn = Http::for_hosts(&DISCORD_CDN_HOSTS, MAX_PICTURE_BYTES).map_err(network)?;
    discord_picture_with(&api, DISCORD_API, &cdn, None).await
}

/// The same against a stand-in at `base` on this computer (`http://127.0.0.1:...`), for test
/// machines: `base/api/v10/users/@me`, and the picture at the same place under `base/cdn`.
pub async fn discord_picture_stand_in(
    tokens: Arc<dyn TokenSource>,
    base: &str,
) -> Result<Vec<u8>, PictureError> {
    let base = base.trim_end_matches('/');
    let api = Api::new(Http::loopback_only(MAX_PICTURE_BYTES).map_err(network)?, tokens, None);
    let cdn = Http::loopback_only(MAX_PICTURE_BYTES).map_err(network)?;
    discord_picture_with(&api, &format!("{base}/api/v10"), &cdn, Some(&format!("{base}/cdn"))).await
}

async fn discord_picture_with(
    api: &Api,
    api_base: &str,
    cdn: &Http,
    cdn_base: Option<&str>,
) -> Result<Vec<u8>, PictureError> {
    require_token(api).await?;
    let url = url_at(api_base, "/users/@me", &[])?;
    let answer = match api.get(&url, "application/json").await {
        Ok(answer) => answer,
        Err(CatalogError::Auth(_)) => return Err(PictureError::NotSignedIn),
        Err(other) => return Err(network(other)),
    };
    let mut address = discord_picture_from(&parse(&answer.body)?).ok_or(PictureError::NoPicture)?;
    if let Some(base) = cdn_base {
        address = address.replacen("https://cdn.discordapp.com", base, 1);
    }
    fetch_with(cdn, &address).await
}

/// The picture address out of a `/users/@me` answer. The id is digits and the hash letters,
/// digits and `_`, or the address is not made.
fn discord_picture_from(doc: &Value) -> Option<String> {
    let id = doc.get("id")?.as_str()?;
    if id.is_empty() || id.len() > 24 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match doc.get("avatar").and_then(Value::as_str) {
        Some(hash)
            if !hash.is_empty()
                && hash.len() <= 64
                && hash.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
        {
            Some(format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=256"))
        }
        Some(_) => None,
        None => {
            // Discord's own default for an account without a picture: (id >> 22) % 6.
            let index = id.parse::<u64>().ok()? >> 22;
            Some(format!("https://cdn.discordapp.com/embed/avatars/{}.png", index % 6))
        }
    }
}

/// The bytes of the picture at `address`, at most 2 MiB, from an image host only.
pub async fn fetch_picture(address: &str) -> Result<Vec<u8>, PictureError> {
    let http = Http::for_hosts(&ARTWORK_HOSTS, MAX_PICTURE_BYTES).map_err(network)?;
    fetch_with(&http, address).await
}

async fn fetch_with(http: &Http, address: &str) -> Result<Vec<u8>, PictureError> {
    let url = Url::parse(address).map_err(|_| PictureError::NoPicture)?;
    let answer = match http.send(Request::get(url, "image/*")).await {
        Ok(answer) => answer,
        Err(CatalogError::Blocked(_)) => return Err(PictureError::NoPicture),
        Err(other) => return Err(network(other)),
    };
    match answer.status {
        200 if looks_like_picture(&answer.body) => Ok(answer.body),
        200 => Err(PictureError::Network("the answer is not a picture".into())),
        404 => Err(PictureError::NoPicture),
        other => Err(PictureError::Network(format!("the image host answered {other}"))),
    }
}

/// Fails with `NotSignedIn` before any request when no token can be had.
async fn require_token(api: &Api) -> Result<(), PictureError> {
    if !api.tokens().ready() {
        return Err(PictureError::NotSignedIn);
    }
    match api.tokens().access_token().await {
        Ok(_) => Ok(()),
        Err(CatalogError::NotReady | CatalogError::Auth(_)) => Err(PictureError::NotSignedIn),
        Err(other) => Err(network(other)),
    }
}

fn parse(body: &[u8]) -> Result<Value, PictureError> {
    serde_json::from_slice(body)
        .map_err(|_| PictureError::Network("the answer is not valid JSON".into()))
}

fn url_at(base: &str, path: &str, query: &[(&str, &str)]) -> Result<Url, PictureError> {
    let mut url = Url::parse(&format!("{}{path}", base.trim_end_matches('/')))
        .map_err(|_| PictureError::Network("bad address".into()))?;
    if !query.is_empty() {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in query {
            pairs.append_pair(key, value);
        }
    }
    Ok(url)
}

async fn spotify_at(api: &Api, base: &str) -> Result<String, PictureError> {
    require_token(api).await?;
    let url = url_at(base, "/me", &[])?;
    let answer = match api.get(&url, "application/json").await {
        Ok(answer) => answer,
        Err(CatalogError::Auth(_)) => return Err(PictureError::NotSignedIn),
        Err(other) => return Err(network(other)),
    };
    if answer.status == 404 {
        return Err(PictureError::NoPicture);
    }
    spotify_picture_from(&parse(&answer.body)?).ok_or(PictureError::NoPicture)
}

/// The picture address out of a `/v1/me` answer.
fn spotify_picture_from(doc: &Value) -> Option<String> {
    let candidates = doc
        .get("images")?
        .as_array()?
        .iter()
        .filter_map(|image| Some((image.get("url")?.as_str()?, image.get("width"))))
        .map(|(url, width)| (url, width.and_then(Value::as_u64)));
    pick(candidates)
}

async fn tidal_at(api: &Api, base: &str) -> Result<String, PictureError> {
    require_token(api).await?;
    let again = |error: CatalogError| match error {
        CatalogError::Status(403) | CatalogError::Auth(_) => PictureError::NeedsSignInAgain,
        other => network(other),
    };
    let me = url_at(base, "/users/me", &[("include", "artist")])?;
    let answer = api.get(&me, TIDAL_MEDIA_TYPE).await.map_err(again)?;
    if answer.status == 404 {
        return Err(PictureError::NoPicture);
    }
    let (artist, country) =
        tidal_artist_from(&parse(&answer.body)?).ok_or(PictureError::NoPicture)?;
    let mut query = vec![("include", "profileArt")];
    if let Some(country) = country.as_deref() {
        query.push(("countryCode", country));
    }
    let profile = url_at(base, &format!("/artists/{artist}"), &query)?;
    let answer = api.get(&profile, TIDAL_MEDIA_TYPE).await.map_err(again)?;
    if answer.status == 404 {
        return Err(PictureError::NoPicture);
    }
    tidal_picture_from(&parse(&answer.body)?).ok_or(PictureError::NoPicture)
}

/// The id of the user's artist resource and the user's country, out of a `/v2/users/me`
/// answer. Nothing else in the answer is read.
fn tidal_artist_from(doc: &Value) -> Option<(String, Option<String>)> {
    let data = doc.get("data")?;
    let artist = safe_id(data.pointer("/relationships/artist/data/id")?.as_str()?)?;
    let country = data
        .pointer("/attributes/country")
        .and_then(Value::as_str)
        .filter(|code| code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()))
        .map(str::to_owned);
    Some((artist, country))
}

/// The picture address out of a `/v2/artists/{id}?include=profileArt` answer.
fn tidal_picture_from(doc: &Value) -> Option<String> {
    let linked = doc.pointer("/data/relationships/profileArt/data")?;
    let ids: Vec<&str> = match linked {
        Value::Array(list) => list.iter().filter_map(|e| e.get("id")?.as_str()).collect(),
        one => one.get("id").and_then(Value::as_str).into_iter().collect(),
    };
    let included = doc.get("included")?.as_array()?;
    let candidates = included
        .iter()
        .filter(|r| r.get("type").and_then(Value::as_str) == Some("artworks"))
        .filter(|r| r.get("id").and_then(Value::as_str).is_some_and(|id| ids.contains(&id)))
        .filter_map(|r| r.pointer("/attributes/files")?.as_array())
        .flatten()
        .filter_map(|file| Some((file.get("href")?.as_str()?, file.pointer("/meta/width"))))
        .map(|(href, width)| (href, width.and_then(Value::as_u64)));
    pick(candidates)
}

/// The smallest picture at least [`WANTED_WIDTH`] wide, else the widest one, among those on an
/// image host. Pictures with no stated width count only when no picture states one.
fn pick<'a>(candidates: impl Iterator<Item = (&'a str, Option<u64>)>) -> Option<String> {
    let safe: Vec<(String, Option<u64>)> = candidates
        .filter_map(|(address, width)| Some((safe_artwork(address, &ARTWORK_HOSTS)?, width)))
        .collect();
    let known = || safe.iter().filter_map(|(address, width)| Some((address, (*width)?)));
    let wanted =
        known().filter(|(_, width)| *width >= WANTED_WIDTH).min_by_key(|(_, width)| *width);
    wanted
        .or_else(|| known().max_by_key(|(_, width)| *width))
        .map(|(address, _)| address.clone())
        .or_else(|| safe.first().map(|(address, _)| address.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_discord_picture_address_is_made_only_from_a_plain_id_and_hash() {
        let doc = serde_json::json!({ "id": "4194304001234", "avatar": "8342729096ea3675442027381ff50dfe" });
        assert_eq!(
            discord_picture_from(&doc).as_deref(),
            Some(
                "https://cdn.discordapp.com/avatars/4194304001234/8342729096ea3675442027381ff50dfe.png?size=256"
            )
        );
        // No picture of their own: Discord's default for the id.
        let plain = serde_json::json!({ "id": "4194304001234", "avatar": null });
        let index = (4_194_304_001_234_u64 >> 22) % 6;
        assert_eq!(
            discord_picture_from(&plain),
            Some(format!("https://cdn.discordapp.com/embed/avatars/{index}.png"))
        );
        // Anything that could change the address is refused.
        assert_eq!(
            discord_picture_from(&serde_json::json!({ "id": "1/../2", "avatar": "ab" })),
            None
        );
        assert_eq!(
            discord_picture_from(&serde_json::json!({ "id": "1", "avatar": "ab/../c" })),
            None
        );
        assert_eq!(discord_picture_from(&serde_json::json!({ "avatar": "ab" })), None);
    }
    use crate::testutil::{MockReply, MockServer, StaticToken};

    /// Handwritten in the shape of the Web API reference. The first image is on a Facebook
    /// host and must never be chosen.
    const SPOTIFY_ME: &str = r#"{"id":"someone","images":[
        {"url":"https://platform-lookaside.fbsbx.com/platform/profilepic/?asid=1","height":null,"width":null},
        {"url":"https://i.scdn.co/image/ab6775700000ee85big","height":640,"width":640},
        {"url":"https://i.scdn.co/image/ab67757000003b82mid","height":300,"width":300},
        {"url":"https://i.scdn.co/image/ab6775700000ee85tiny","height":64,"width":64}]}"#;

    /// Handwritten in the shape of the JSON:API documents in the OpenAPI file.
    const TIDAL_ME: &str = r#"{"data":{"id":"123","type":"users",
        "attributes":{"username":"x","country":"DE","developerAccessTier":"THIRD_PARTY"},
        "relationships":{"artist":{"data":{"id":"777","type":"artists"},
        "links":{"self":"/users/me/relationships/artist"}}}},
        "included":[{"id":"777","type":"artists","attributes":{"name":"x"}}],
        "links":{"self":"/users/me?include=artist"}}"#;

    const TIDAL_ARTIST: &str = r#"{"data":{"id":"777","type":"artists",
        "relationships":{"profileArt":{"data":[{"id":"p1","type":"artworks"}]}}},
        "included":[
        {"id":"other","type":"artworks","attributes":{"mediaType":"IMAGE","files":[
          {"href":"https://resources.tidal.com/images/zz/zz/1280x1280.jpg","meta":{"width":1280,"height":1280}}]}},
        {"id":"p1","type":"artworks","attributes":{"mediaType":"IMAGE","files":[
          {"href":"https://resources.tidal.com/images/aa/bb/750x750.jpg","meta":{"width":750,"height":750}},
          {"href":"https://resources.tidal.com/images/aa/bb/160x160.jpg","meta":{"width":160,"height":160}},
          {"href":"https://resources.tidal.com/images/aa/bb/80x80.jpg","meta":{"width":80,"height":80}}]}}],
        "links":{"self":"/artists/777"}}"#;

    fn api(server: &MockServer) -> (Api, String) {
        let api = Api::new(Http::for_tests(64 * 1024), StaticToken::new("tok"), None);
        (api, format!("{}/v2", server.base()))
    }

    #[test]
    fn spotify_takes_the_smallest_wide_enough_image_on_an_image_host() {
        let doc: Value = serde_json::from_str(SPOTIFY_ME).expect("fixture");
        assert_eq!(
            spotify_picture_from(&doc).as_deref(),
            Some("https://i.scdn.co/image/ab67757000003b82mid")
        );
    }

    #[test]
    fn the_widest_is_taken_when_none_is_wide_enough() {
        let doc = serde_json::json!({"images":[
            {"url":"https://i.scdn.co/a","width":40},{"url":"https://i.scdn.co/b","width":64}]});
        assert_eq!(spotify_picture_from(&doc).as_deref(), Some("https://i.scdn.co/b"));
    }

    #[test]
    fn an_image_without_a_width_counts_when_nothing_states_one() {
        let doc = serde_json::json!({"images":[
            {"url":"https://i.scdn.co/a","width":null,"height":null}]});
        assert_eq!(spotify_picture_from(&doc).as_deref(), Some("https://i.scdn.co/a"));
    }

    #[test]
    fn a_picture_on_a_facebook_host_is_no_picture() {
        for host in [
            "https://platform-lookaside.fbsbx.com/a.jpg",
            "https://scontent.xx.fbcdn.net/a.jpg",
            "http://i.scdn.co/a.jpg",
            "https://i.scdn.co.example.org/a.jpg",
        ] {
            let doc = serde_json::json!({"images":[{"url":host,"width":300,"height":300}]});
            assert_eq!(spotify_picture_from(&doc), None, "{host}");
        }
        assert_eq!(spotify_picture_from(&serde_json::json!({"images":[]})), None);
        assert_eq!(spotify_picture_from(&serde_json::json!({})), None);
    }

    #[test]
    fn tidal_reads_the_artist_and_country_from_the_user() {
        let doc: Value = serde_json::from_str(TIDAL_ME).expect("fixture");
        assert_eq!(tidal_artist_from(&doc), Some(("777".into(), Some("DE".into()))));
        let none = serde_json::json!({"data":{"id":"1","type":"users",
            "relationships":{"artist":{"data":null}}}});
        assert_eq!(tidal_artist_from(&none), None);
        let odd = serde_json::json!({"data":{"relationships":{"artist":{"data":{"id":"../x"}}}}});
        assert_eq!(tidal_artist_from(&odd), None);
    }

    #[test]
    fn tidal_takes_the_smallest_wide_enough_file_of_the_linked_artwork_only() {
        let doc: Value = serde_json::from_str(TIDAL_ARTIST).expect("fixture");
        assert_eq!(
            tidal_picture_from(&doc).as_deref(),
            Some("https://resources.tidal.com/images/aa/bb/160x160.jpg")
        );
        let empty =
            serde_json::json!({"data":{"relationships":{"profileArt":{"data":[]}}},"included":[]});
        assert_eq!(tidal_picture_from(&empty), None);
    }

    #[tokio::test]
    async fn spotify_asks_for_me_with_the_bearer_and_nothing_else() {
        let server = MockServer::start(|_| MockReply::json(200, SPOTIFY_ME)).await;
        let (api, _) = api(&server);
        let found = spotify_at(&api, &format!("{}/v1", server.base())).await;
        assert_eq!(found.as_deref(), Ok("https://i.scdn.co/image/ab67757000003b82mid"));
        let seen = server.requests();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].target, "/v1/me");
        assert_eq!(seen[0].header("authorization").as_deref(), Some("Bearer tok-1"));
    }

    #[tokio::test]
    async fn tidal_makes_two_calls_with_the_documented_parameters() {
        let server = MockServer::start(|request| {
            if request.path() == "/v2/users/me" {
                MockReply::json(200, TIDAL_ME)
            } else {
                MockReply::json(200, TIDAL_ARTIST)
            }
        })
        .await;
        let (api, base) = api(&server);
        let found = tidal_at(&api, &base).await;
        assert_eq!(found.as_deref(), Ok("https://resources.tidal.com/images/aa/bb/160x160.jpg"));
        let seen = server.requests();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].path(), "/v2/users/me");
        assert_eq!(seen[0].query("include").as_deref(), Some("artist"));
        assert_eq!(seen[1].path(), "/v2/artists/777");
        assert_eq!(seen[1].query("include").as_deref(), Some("profileArt"));
        assert_eq!(seen[1].query("countryCode").as_deref(), Some("DE"));
        assert_eq!(seen[1].header("accept").as_deref(), Some(TIDAL_MEDIA_TYPE));
    }

    #[tokio::test]
    async fn a_403_from_tidal_asks_for_a_new_sign_in() {
        let server = MockServer::start(|_| MockReply::json(403, r#"{"errors":[]}"#)).await;
        let (api, base) = api(&server);
        assert_eq!(tidal_at(&api, &base).await, Err(PictureError::NeedsSignInAgain));
    }

    #[tokio::test]
    async fn a_tidal_user_with_no_artist_has_no_picture() {
        let server = MockServer::start(|_| {
            MockReply::json(
                200,
                r#"{"data":{"id":"1","type":"users","relationships":{"artist":{"data":null}}}}"#,
            )
        })
        .await;
        let (api, base) = api(&server);
        assert_eq!(tidal_at(&api, &base).await, Err(PictureError::NoPicture));
        assert_eq!(server.requests().len(), 1);
    }

    #[derive(Debug)]
    struct Nobody;

    #[async_trait::async_trait]
    impl TokenSource for Nobody {
        fn ready(&self) -> bool {
            false
        }
        async fn access_token(&self) -> Result<crate::Secret, CatalogError> {
            Err(CatalogError::NotReady)
        }
        async fn invalidate(&self) {}
    }

    #[tokio::test]
    async fn nobody_signed_in_makes_no_request() {
        let server = MockServer::start(|_| MockReply::json(200, "{}")).await;
        let api = Api::new(Http::for_tests(1024), Arc::new(Nobody), None);
        assert_eq!(spotify_at(&api, &server.base()).await, Err(PictureError::NotSignedIn));
        assert_eq!(tidal_at(&api, &server.base()).await, Err(PictureError::NotSignedIn));
        assert!(server.requests().is_empty());
    }

    #[tokio::test]
    async fn the_production_fetch_refuses_other_hosts() {
        for address in [
            "https://platform-lookaside.fbsbx.com/a.jpg",
            "http://i.scdn.co/a.jpg",
            "https://resources.tidal.com:8443/a.jpg",
        ] {
            assert_eq!(fetch_picture(address).await, Err(PictureError::NoPicture), "{address}");
        }
        assert_eq!(fetch_picture("not an address").await, Err(PictureError::NoPicture));
    }

    #[tokio::test]
    async fn a_fetch_returns_a_picture_and_refuses_the_rest() {
        let server = MockServer::start(|request| match request.path() {
            "/ok" => MockReply::json(200, "RIFF\u{0}\u{0}\u{0}\u{0}WEBPVP8 "),
            "/big" => MockReply::json(200, &"x".repeat(5000)),
            "/html" => MockReply::json(200, "<html></html>"),
            _ => MockReply::json(404, "{}"),
        })
        .await;
        let http = Http::for_tests(4096);
        let at = |path: &str| server.url(path).to_string();
        assert!(fetch_with(&http, &at("/ok")).await.expect("a picture").starts_with(b"RIFF"));
        assert!(matches!(fetch_with(&http, &at("/big")).await, Err(PictureError::Network(_))));
        assert!(matches!(fetch_with(&http, &at("/html")).await, Err(PictureError::Network(_))));
        assert_eq!(fetch_with(&http, &at("/none")).await, Err(PictureError::NoPicture));
    }
}

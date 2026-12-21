// <wtl> project: orca | file: crates/catalog/src/token.rs | author: watchthelight </wtl>
//! Where access tokens come from.
//!
//! Two sources exist. [`ClientCredentials`] is for development only: it reads the app's client id
//! and secret from environment variables and asks for an app token. [`AuthCodeSource`] is what a
//! released build uses: the listener signs in with the authorization-code flow and PKCE, the
//! refresh token goes to a [`TokenStore`], and the client secret is not needed.
//!
//! No token, secret, code or verifier appears in a `Debug` output or in an error text.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use orca_protocol::ProviderKind;
use serde::Deserialize;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use url::Url;

use crate::error::CatalogError;
use crate::http::{Http, Request, json_error_code};
use crate::loopback::{self, CALLBACK_PATH};
use crate::pkce::{Pkce, random_state};
use crate::secret::Secret;
use crate::store::TokenStore;

/// Port of the loopback redirect for Spotify. Register `http://127.0.0.1:43117/callback`.
pub const SPOTIFY_REDIRECT_PORT: u16 = 43117;
/// Port of the loopback redirect for TIDAL. Register `http://127.0.0.1:43118/callback`.
pub const TIDAL_REDIRECT_PORT: u16 = 43118;
/// Port of the loopback redirect for Discord. Register `http://127.0.0.1:43119/callback`.
pub const DISCORD_REDIRECT_PORT: u16 = 43119;
/// Discord's sign-in and token addresses. The token call carries the client id and the PKCE
/// verifier and no secret: Discord takes that from an app set up as a public client.
const DISCORD_AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
const DISCORD_TOKEN: &str = "https://discord.com/api/oauth2/token";
/// The only host the Discord sign-in talks to.
pub const DISCORD_HOSTS: [&str; 1] = ["discord.com"];
/// What Orca asks Discord for: who the listener is, which is the user id, name and picture.
/// Nothing else: no email, no servers, no messages.
pub const DISCORD_SCOPES: [&str; 1] = ["identify"];

/// A token is renewed this long before it runs out, so that a call that starts with a fresh token
/// does not fail halfway because of the clock.
pub const EXPIRY_MARGIN: Duration = Duration::from_secs(60);
/// Lifetime assumed when the provider does not say.
const DEFAULT_LIFETIME: Duration = Duration::from_secs(300);
/// Longest lifetime believed. A larger claim is cut down.
const MAX_LIFETIME: Duration = Duration::from_secs(24 * 3600);
/// How long the listener waits for the browser by default.
pub const DEFAULT_SIGN_IN_WAIT: Duration = Duration::from_secs(180);

const SPOTIFY_AUTHORIZE: &str = "https://accounts.spotify.com/authorize";
const SPOTIFY_TOKEN: &str = "https://accounts.spotify.com/api/token";
const TIDAL_AUTHORIZE: &str = "https://login.tidal.com/authorize";
const TIDAL_TOKEN: &str = "https://auth.tidal.com/v1/oauth2/token";

/// Hands out access tokens.
#[async_trait]
pub trait TokenSource: Send + Sync + fmt::Debug {
    /// Whether a token can be had without the listener doing anything: credentials are present, or
    /// somebody is signed in. It says nothing about the network.
    fn ready(&self) -> bool;
    /// A token that is valid now and for at least [`EXPIRY_MARGIN`].
    async fn access_token(&self) -> Result<Secret, CatalogError>;
    /// Says that the provider rejected the last token. The next call to `access_token` gets a new
    /// one.
    async fn invalidate(&self);
}

/// Time, so that tests can move it.
pub(crate) trait Clock: Send + Sync + fmt::Debug {
    fn now(&self) -> Instant;
}

#[derive(Debug)]
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// An access token and when it stops being good.
#[derive(Debug)]
struct Cached {
    token: Secret,
    expires_at: Instant,
}

impl Cached {
    fn usable(&self, now: Instant) -> bool {
        now + EXPIRY_MARGIN < self.expires_at
    }
}

/// The body of a token answer.
#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
    #[serde(default)]
    refresh_token: Option<String>,
    /// The scopes granted, separated by spaces. Both services send it with every token.
    #[serde(default)]
    scope: Option<String>,
}

struct Granted {
    access: Cached,
    refresh: Option<Secret>,
    scopes: Option<Vec<String>>,
}

fn read_answer(body: &[u8], now: Instant) -> Result<Granted, CatalogError> {
    let answer: TokenAnswer = serde_json::from_slice(body)
        .map_err(|_| CatalogError::BadResponse("the token answer is not understood".into()))?;
    if answer.access_token.is_empty() {
        return Err(CatalogError::BadResponse("the token answer has no token".into()));
    }
    let lifetime =
        answer.expires_in.map_or(DEFAULT_LIFETIME, Duration::from_secs).min(MAX_LIFETIME);
    Ok(Granted {
        access: Cached { token: Secret::new(answer.access_token), expires_at: now + lifetime },
        refresh: answer.refresh_token.filter(|t| !t.is_empty()).map(Secret::new),
        scopes: answer.scope.map(|scope| scope.split_whitespace().map(str::to_owned).collect()),
    })
}

/// Turns a refused token request into an error that carries only the provider's short error code.
fn token_error(status: u16, body: &[u8]) -> CatalogError {
    match json_error_code(body) {
        Some(code) => CatalogError::Auth(format!("the provider refused the request: {code}")),
        None => CatalogError::Auth(format!("the provider refused the request (status {status})")),
    }
}

// ---------------------------------------------------------------------------------------------
// Client credentials, for development
// ---------------------------------------------------------------------------------------------

/// The app's own token, from the client-credentials grant. For development builds only: it needs
/// the client secret, which never ships.
pub struct ClientCredentials {
    token_url: Url,
    client_id: String,
    client_secret: Secret,
    http: Http,
    clock: Arc<dyn Clock>,
    cached: Mutex<Option<Cached>>,
}

impl fmt::Debug for ClientCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientCredentials")
            .field("token_url", &self.token_url.as_str())
            .field("client_id", &"<hidden>")
            .field("client_secret", &self.client_secret)
            .finish_non_exhaustive()
    }
}

impl ClientCredentials {
    /// TIDAL development credentials from `ORCA_TIDAL_CLIENT_ID` and `ORCA_TIDAL_CLIENT_SECRET`.
    /// `None` when either is missing or empty.
    pub fn tidal_from_env() -> Option<Self> {
        Self::from_env("ORCA_TIDAL_CLIENT_ID", "ORCA_TIDAL_CLIENT_SECRET", TIDAL_TOKEN)
    }

    /// Spotify development credentials from `ORCA_SPOTIFY_CLIENT_ID` and
    /// `ORCA_SPOTIFY_CLIENT_SECRET`. `None` when either is missing or empty.
    pub fn spotify_from_env() -> Option<Self> {
        Self::from_env("ORCA_SPOTIFY_CLIENT_ID", "ORCA_SPOTIFY_CLIENT_SECRET", SPOTIFY_TOKEN)
    }

    fn from_env(id_var: &str, secret_var: &str, token_url: &str) -> Option<Self> {
        let id = std::env::var(id_var).ok()?.trim().to_owned();
        let secret = std::env::var(secret_var).ok()?.trim().to_owned();
        if id.is_empty() || secret.is_empty() {
            return None;
        }
        let url = Url::parse(token_url).ok()?;
        Some(Self::with_parts(url, id, secret, Http::new().ok()?, Arc::new(SystemClock)))
    }

    fn with_parts(
        token_url: Url,
        client_id: String,
        secret: String,
        http: Http,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            token_url,
            client_id,
            client_secret: Secret::new(secret),
            http,
            clock,
            cached: Mutex::new(None),
        }
    }
}

#[async_trait]
impl TokenSource for ClientCredentials {
    fn ready(&self) -> bool {
        true
    }

    async fn access_token(&self) -> Result<Secret, CatalogError> {
        let mut cached = self.cached.lock().await;
        let now = self.clock.now();
        if let Some(current) = cached.as_ref().filter(|c| c.usable(now)) {
            return Ok(current.token.clone());
        }
        let mut request = Request::post_form(
            self.token_url.clone(),
            vec![("grant_type", Secret::new("client_credentials"))],
        );
        request.basic = Some((self.client_id.clone(), self.client_secret.clone()));
        let response = self.http.send(request).await?;
        if response.status != 200 {
            return Err(token_error(response.status, &response.body));
        }
        let granted = read_answer(&response.body, self.clock.now())?;
        let token = granted.access.token.clone();
        *cached = Some(granted.access);
        Ok(token)
    }

    async fn invalidate(&self) {
        *self.cached.lock().await = None;
    }
}

// ---------------------------------------------------------------------------------------------
// Authorization code with PKCE, for listeners
// ---------------------------------------------------------------------------------------------

/// What the sign-in flow needs to know. The client id comes from the caller's configuration.
#[derive(Clone, Debug)]
pub struct AuthConfig {
    /// Which service this is for.
    pub provider: ProviderKind,
    /// The app's client id. It is not a secret.
    pub client_id: String,
    /// Scopes to ask for.
    pub scopes: Vec<String>,
    /// Port of the loopback redirect. Defaults to the fixed port of the provider.
    pub redirect_port: u16,
}

/// What Orca asks Spotify for: the listener's playlists, also collaborative ones, their saved
/// music, saving and removing a like, and adding tracks to their playlists.
pub const SPOTIFY_SCOPES: [&str; 6] = [
    "playlist-read-private",
    "playlist-read-collaborative",
    "user-library-read",
    "user-library-modify",
    "playlist-modify-private",
    "playlist-modify-public",
];

/// What Orca asks TIDAL for: search, the profile picture, the favorites and the playlists.
pub const TIDAL_SCOPES: [&str; 6] = [
    "search.read",
    "user.read",
    "collection.read",
    "collection.write",
    "playlists.read",
    "playlists.write",
];

impl AuthConfig {
    /// Spotify, with the scopes of the listener's library (`crate::library`) and port 43117:
    /// reading their playlists and saved music, liking a track, adding tracks to a playlist.
    pub fn spotify(client_id: impl Into<String>) -> Self {
        Self {
            provider: ProviderKind::Spotify,
            client_id: client_id.into(),
            // Spotify takes any of its scopes without a change on the app's dashboard. The heart on
            // the track that plays (1.5.0) is the first thing that needs them.
            scopes: SPOTIFY_SCOPES.iter().map(|scope| (*scope).to_owned()).collect(),
            redirect_port: SPOTIFY_REDIRECT_PORT,
        }
    }

    /// TIDAL, with search, the profile picture (`user.read`) and the listener's library, and
    /// port 43118. A sign-in kept from before a scope was added lacks it and needs a new one.
    pub fn tidal(client_id: impl Into<String>) -> Self {
        Self {
            provider: ProviderKind::Tidal,
            client_id: client_id.into(),
            // TIDAL refuses a sign-in that asks for a scope its dashboard has not enabled for the
            // app. All six are enabled for Orca (checked by the owner 2026-12-13).
            scopes: TIDAL_SCOPES.iter().map(|scope| (*scope).to_owned()).collect(),
            redirect_port: TIDAL_REDIRECT_PORT,
        }
    }
}

impl AuthConfig {
    /// Discord, for the listener's profile picture only (`identify`), on port 43119. It is not a
    /// music service: `provider` is `None`, and the source is made with
    /// [`AuthCodeSource::discord`].
    pub fn discord(client_id: impl Into<String>) -> Self {
        Self {
            provider: ProviderKind::None,
            client_id: client_id.into(),
            scopes: DISCORD_SCOPES.iter().map(|scope| (*scope).to_owned()).collect(),
            redirect_port: DISCORD_REDIRECT_PORT,
        }
    }
}

#[derive(Debug, Default)]
struct Tokens {
    access: Option<Cached>,
    refresh: Option<Secret>,
    /// What the last token answer said was granted. `None` until one came.
    scopes: Option<Vec<String>>,
}

struct Inner {
    config: AuthConfig,
    authorize_url: Url,
    token_url: Url,
    http: Http,
    clock: Arc<dyn Clock>,
    store: Arc<dyn TokenStore>,
    tokens: Mutex<Tokens>,
    signed_in: AtomicBool,
    /// A browser or token response that predates sign-out cannot sign the listener back in.
    sign_outs: AtomicU64,
}

impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthCodeSource")
            .field("provider", &self.config.provider)
            .field("signed_in", &self.signed_in.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

/// Signs a listener in with the authorization-code flow and PKCE, and keeps the access token
/// fresh from the stored refresh token.
#[derive(Clone, Debug)]
pub struct AuthCodeSource {
    inner: Arc<Inner>,
}

impl AuthCodeSource {
    /// A source for the provider named in `config`. A refresh token already in `store` counts as
    /// being signed in.
    pub fn new(config: AuthConfig, store: Arc<dyn TokenStore>) -> Result<Self, CatalogError> {
        let (authorize, token) = match config.provider {
            ProviderKind::Spotify => (SPOTIFY_AUTHORIZE, SPOTIFY_TOKEN),
            ProviderKind::Tidal => (TIDAL_AUTHORIZE, TIDAL_TOKEN),
            _ => return Err(CatalogError::InvalidInput("no sign-in for this provider".into())),
        };
        let urls = (parse(authorize)?, parse(token)?);
        Self::with_parts(config, urls.0, urls.1, Http::new()?, Arc::new(SystemClock), store)
    }

    /// A Discord sign-in (`AuthConfig::discord`), which may call only discord.com.
    pub fn discord(config: AuthConfig, store: Arc<dyn TokenStore>) -> Result<Self, CatalogError> {
        let http = Http::for_hosts(&DISCORD_HOSTS, crate::http::MAX_BODY_BYTES)?;
        Self::with_parts(
            config,
            parse(DISCORD_AUTHORIZE)?,
            parse(DISCORD_TOKEN)?,
            http,
            Arc::new(SystemClock),
            store,
        )
    }

    /// A Discord sign-in against a stand-in at `base` on this computer (`http://127.0.0.1:...`),
    /// for test machines: `base/oauth2/authorize` and `base/api/oauth2/token`. Nothing else is
    /// reachable through it.
    pub fn discord_stand_in(
        config: AuthConfig,
        base: &str,
        store: Arc<dyn TokenStore>,
    ) -> Result<Self, CatalogError> {
        let base = base.trim_end_matches('/');
        let http = Http::loopback_only(crate::http::MAX_BODY_BYTES)?;
        let (authorize, token) = (
            parse(&format!("{base}/oauth2/authorize"))?,
            parse(&format!("{base}/api/oauth2/token"))?,
        );
        Self::with_parts(config, authorize, token, http, Arc::new(SystemClock), store)
    }

    fn with_parts(
        config: AuthConfig,
        authorize_url: Url,
        token_url: Url,
        http: Http,
        clock: Arc<dyn Clock>,
        store: Arc<dyn TokenStore>,
    ) -> Result<Self, CatalogError> {
        if config.client_id.trim().is_empty() {
            return Err(CatalogError::InvalidInput("the client id is empty".into()));
        }
        let refresh = store.load()?;
        let signed_in = AtomicBool::new(refresh.is_some());
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                authorize_url,
                token_url,
                http,
                clock,
                store,
                tokens: Mutex::new(Tokens { access: None, refresh, scopes: None }),
                signed_in,
                sign_outs: AtomicU64::new(0),
            }),
        })
    }

    /// The scopes this build asks for that the kept sign-in was not granted, once a token answer
    /// said what was granted. A sign-in from an older build lacks the ones added since, and has
    /// to be made again (the interface says so). Empty while nothing is known yet.
    pub async fn missing_scopes(&self) -> Vec<String> {
        let tokens = self.inner.tokens.lock().await;
        let Some(granted) = &tokens.scopes else { return Vec::new() };
        self.inner
            .config
            .scopes
            .iter()
            .filter(|wanted| !granted.contains(wanted))
            .cloned()
            .collect()
    }

    /// Whether a refresh token is held.
    pub fn is_signed_in(&self) -> bool {
        self.inner.signed_in.load(Ordering::SeqCst)
    }

    /// Forgets the listener: the access token in memory and the stored refresh token.
    pub async fn sign_out(&self) -> Result<(), CatalogError> {
        let mut tokens = self.inner.tokens.lock().await;
        self.inner.sign_outs.fetch_add(1, Ordering::SeqCst);
        *tokens = Tokens::default();
        self.inner.signed_in.store(false, Ordering::SeqCst);
        self.inner.store.clear()
    }

    /// Starts a sign-in: opens the loopback listener and builds the address the browser must open.
    /// The caller opens `SignIn::authorize_url` and then awaits `SignIn::finish`.
    pub async fn begin_sign_in(&self) -> Result<SignIn, CatalogError> {
        let inner = &self.inner;
        let sign_outs = inner.sign_outs.load(Ordering::SeqCst);
        let pkce = Pkce::generate()?;
        let state = random_state()?;
        let listener = TcpListener::bind(("127.0.0.1", inner.config.redirect_port))
            .await
            .map_err(|_| CatalogError::Auth("the sign-in port is in use".into()))?;
        let port = listener
            .local_addr()
            .map_err(|_| CatalogError::Auth("the sign-in listener has no address".into()))?
            .port();
        let redirect_uri = format!("http://127.0.0.1:{port}{CALLBACK_PATH}");
        let mut url = inner.authorize_url.clone();
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("response_type", "code")
                .append_pair("client_id", &inner.config.client_id)
                .append_pair("redirect_uri", &redirect_uri)
                .append_pair("code_challenge_method", "S256")
                .append_pair("code_challenge", &pkce.challenge)
                .append_pair("state", &state);
            if !inner.config.scopes.is_empty() {
                query.append_pair("scope", &inner.config.scopes.join(" "));
            }
        }
        Ok(SignIn {
            inner: inner.clone(),
            sign_outs,
            listener,
            authorize_url: url.to_string(),
            redirect_uri,
            verifier: pkce.verifier,
            state,
        })
    }
}

fn parse(text: &str) -> Result<Url, CatalogError> {
    Url::parse(text).map_err(|_| CatalogError::InvalidInput("bad endpoint address".into()))
}

/// A sign-in that has started: the listener is open and waits for the browser.
pub struct SignIn {
    inner: Arc<Inner>,
    sign_outs: u64,
    listener: TcpListener,
    authorize_url: String,
    redirect_uri: String,
    verifier: Secret,
    state: String,
}

impl fmt::Debug for SignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignIn").field("redirect_uri", &self.redirect_uri).finish_non_exhaustive()
    }
}

impl SignIn {
    /// The address to open in the listener's browser.
    pub fn authorize_url(&self) -> &str {
        &self.authorize_url
    }

    /// The redirect address this sign-in uses.
    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    /// Waits for the browser to come back, checks it, trades the code for tokens and stores the
    /// refresh token. The listener closes before the trade starts.
    pub async fn finish(self, wait: Duration) -> Result<(), CatalogError> {
        let Self { inner, sign_outs, listener, redirect_uri, verifier, state, .. } = self;
        let code = loopback::receive_code(listener, &state, wait).await?;
        if inner.sign_outs.load(Ordering::SeqCst) != sign_outs {
            return Err(CatalogError::NotReady);
        }
        let request = Request::post_form(
            inner.token_url.clone(),
            vec![
                ("grant_type", Secret::new("authorization_code")),
                ("code", Secret::new(code)),
                ("redirect_uri", Secret::new(redirect_uri)),
                ("client_id", Secret::new(inner.config.client_id.clone())),
                ("code_verifier", verifier),
            ],
        );
        let response = inner.http.send(request).await?;
        if response.status != 200 {
            return Err(token_error(response.status, &response.body));
        }
        let granted = read_answer(&response.body, inner.clock.now())?;
        let Some(refresh) = granted.refresh else {
            return Err(CatalogError::Auth("the provider gave no refresh token".into()));
        };
        // Sign-out can also happen during the exchange. Check and save under its lock.
        let mut tokens = inner.tokens.lock().await;
        if inner.sign_outs.load(Ordering::SeqCst) != sign_outs {
            return Err(CatalogError::NotReady);
        }
        inner.store.save(&refresh)?;
        tokens.access = Some(granted.access);
        tokens.refresh = Some(refresh);
        tokens.scopes = granted.scopes;
        inner.signed_in.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[async_trait]
impl TokenSource for AuthCodeSource {
    fn ready(&self) -> bool {
        self.is_signed_in()
    }

    async fn access_token(&self) -> Result<Secret, CatalogError> {
        let inner = &self.inner;
        let mut tokens = inner.tokens.lock().await;
        let now = inner.clock.now();
        if let Some(current) = tokens.access.as_ref().filter(|c| c.usable(now)) {
            return Ok(current.token.clone());
        }
        let Some(refresh) = tokens.refresh.clone() else {
            return Err(CatalogError::NotReady);
        };
        let request = Request::post_form(
            inner.token_url.clone(),
            vec![
                ("grant_type", Secret::new("refresh_token")),
                ("refresh_token", refresh),
                ("client_id", Secret::new(inner.config.client_id.clone())),
            ],
        );
        let response = inner.http.send(request).await?;
        if response.status != 200 {
            let error = token_error(response.status, &response.body);
            let rejected = matches!(response.status, 400 | 401)
                && json_error_code(&response.body).as_deref() == Some("invalid_grant");
            if rejected {
                // The refresh token is dead. Drop it so that the interface asks to sign in again.
                *tokens = Tokens::default();
                inner.signed_in.store(false, Ordering::SeqCst);
                let _ = inner.store.clear();
                return Err(CatalogError::Auth("the sign-in has expired".into()));
            }
            return Err(error);
        }
        let granted = read_answer(&response.body, inner.clock.now())?;
        if let Some(new_refresh) = granted.refresh {
            // A new refresh token replaces the old one, which stops working.
            inner.store.save(&new_refresh)?;
            tokens.refresh = Some(new_refresh);
        }
        let token = granted.access.token.clone();
        tokens.access = Some(granted.access);
        if granted.scopes.is_some() {
            tokens.scopes = granted.scopes;
        }
        Ok(token)
    }

    async fn invalidate(&self) {
        self.inner.tokens.lock().await.access = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;
    use std::sync::atomic::AtomicUsize;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    use super::*;
    use crate::store::MemoryTokenStore;
    use crate::testutil::{MockReply, MockServer, Recorded};

    /// A clock that only moves when a test says so.
    #[derive(Debug)]
    struct ManualClock {
        base: Instant,
        offset: StdMutex<Duration>,
    }

    impl ManualClock {
        fn new() -> Arc<Self> {
            Arc::new(Self { base: Instant::now(), offset: StdMutex::new(Duration::ZERO) })
        }

        fn advance(&self, by: Duration) {
            *self.offset.lock().expect("clock lock") += by;
        }
    }

    impl Clock for ManualClock {
        fn now(&self) -> Instant {
            self.base + *self.offset.lock().expect("clock lock")
        }
    }

    fn token_body(access: &str, expires_in: u64, refresh: Option<&str>) -> String {
        let refresh = refresh.map(|r| format!(",\"refresh_token\":\"{r}\"")).unwrap_or_default();
        format!(
            "{{\"access_token\":\"{access}\",\"token_type\":\"Bearer\",\"expires_in\":{expires_in}{refresh}}}"
        )
    }

    fn client_credentials(server: &MockServer, clock: Arc<ManualClock>) -> ClientCredentials {
        ClientCredentials::with_parts(
            server.url("/v1/oauth2/token"),
            "the-id".into(),
            "the-secret".into(),
            Http::for_tests(4096),
            clock,
        )
    }

    #[tokio::test]
    async fn client_credentials_ask_with_basic_auth_and_cache_the_token() {
        let server =
            MockServer::start(|_| MockReply::json(200, &token_body("app-1", 3600, None))).await;
        let source = client_credentials(&server, ManualClock::new());
        assert!(source.ready());
        assert_eq!(source.access_token().await.expect("token").expose(), "app-1");
        assert_eq!(source.access_token().await.expect("cached").expose(), "app-1");
        let seen = server.requests();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].method, "POST");
        assert_eq!(seen[0].form("grant_type").as_deref(), Some("client_credentials"));
        // "the-id:the-secret" in base64.
        assert_eq!(
            seen[0].header("authorization").as_deref(),
            Some("Basic dGhlLWlkOnRoZS1zZWNyZXQ=")
        );
    }

    #[tokio::test]
    async fn client_credentials_renew_before_expiry_with_a_margin() {
        let server =
            MockServer::start(|_| MockReply::json(200, &token_body("app-1", 3600, None))).await;
        let clock = ManualClock::new();
        let source = client_credentials(&server, clock.clone());
        source.access_token().await.expect("first");
        clock.advance(Duration::from_secs(3600 - 61));
        source.access_token().await.expect("still outside the margin");
        assert_eq!(server.requests().len(), 1);
        clock.advance(Duration::from_secs(2));
        source.access_token().await.expect("renewed");
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn invalidate_forces_a_new_token() {
        let server =
            MockServer::start(|_| MockReply::json(200, &token_body("app-1", 3600, None))).await;
        let source = client_credentials(&server, ManualClock::new());
        source.access_token().await.expect("first");
        source.invalidate().await;
        source.access_token().await.expect("second");
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_refused_request_shows_only_the_error_code() {
        let server = MockServer::start(|_| {
            MockReply::json(401, "{\"error\":\"invalid_client\",\"x\":\"the-secret\"}")
        })
        .await;
        let source = client_credentials(&server, ManualClock::new());
        let text = source.access_token().await.expect_err("refused").to_string();
        assert!(text.contains("invalid_client"), "{text}");
        assert!(!text.contains("the-secret"));
    }

    #[test]
    fn debug_output_hides_credentials() {
        let source = ClientCredentials::with_parts(
            Url::parse("https://auth.tidal.com/v1/oauth2/token").expect("url"),
            "client-id-value".into(),
            "client-secret-value".into(),
            Http::for_tests(10),
            Arc::new(SystemClock),
        );
        let shown = format!("{source:?}");
        assert!(!shown.contains("client-id-value"));
        assert!(!shown.contains("client-secret-value"));
    }

    #[test]
    fn env_credentials_need_both_values() {
        // Names that no real run sets keep the test independent of the machine's environment.
        let none = ClientCredentials::from_env(
            "ORCA_TEST_NO_SUCH_ID",
            "ORCA_TEST_NO_SUCH_SECRET",
            TIDAL_TOKEN,
        );
        assert!(none.is_none());
    }

    // --- authorization code flow -------------------------------------------------------------

    struct Flow {
        server: MockServer,
        clock: Arc<ManualClock>,
        store: Arc<MemoryTokenStore>,
        source: AuthCodeSource,
    }

    async fn flow(handler: impl Fn(&Recorded) -> MockReply + Send + Sync + 'static) -> Flow {
        flow_with_store(handler, Arc::new(MemoryTokenStore::new())).await
    }

    async fn flow_with_store(
        handler: impl Fn(&Recorded) -> MockReply + Send + Sync + 'static,
        store: Arc<MemoryTokenStore>,
    ) -> Flow {
        let server = MockServer::start(handler).await;
        let clock = ManualClock::new();
        let mut config = AuthConfig::tidal("client-xyz");
        config.redirect_port = 0;
        let source = AuthCodeSource::with_parts(
            config,
            server.url("/authorize"),
            server.url("/token"),
            Http::for_tests(4096),
            clock.clone(),
            store.clone(),
        )
        .expect("source");
        Flow { server, clock, store, source }
    }

    fn port_of(sign_in: &SignIn) -> u16 {
        Url::parse(sign_in.redirect_uri()).expect("redirect").port().expect("port")
    }

    /// Plays the browser: opens the redirect with a state and a code.
    fn browser_returns(sign_in: &SignIn, code: &str, state: &str) {
        let port = port_of(sign_in);
        let request =
            format!("GET /callback?code={code}&state={state} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        tokio::spawn(async move {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).await.expect("connect");
            stream.write_all(request.as_bytes()).await.expect("write");
            let mut sink = String::new();
            let _ = stream.read_to_string(&mut sink).await;
        });
    }

    fn state_of(sign_in: &SignIn) -> String {
        let url = Url::parse(sign_in.authorize_url()).expect("authorize url");
        url.query_pairs().find(|(k, _)| k == "state").expect("state").1.into_owned()
    }

    #[tokio::test]
    async fn sign_in_builds_a_pkce_address_and_stores_the_refresh_token() {
        let f = flow(|_| MockReply::json(200, &token_body("acc-1", 3600, Some("ref-1")))).await;
        assert!(!f.source.ready());
        let sign_in = f.source.begin_sign_in().await.expect("begin");
        let url = Url::parse(sign_in.authorize_url()).expect("url");
        let q =
            |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
        assert_eq!(url.path(), "/authorize");
        assert_eq!(q("response_type").as_deref(), Some("code"));
        assert_eq!(q("client_id").as_deref(), Some("client-xyz"));
        assert_eq!(q("code_challenge_method").as_deref(), Some("S256"));
        assert_eq!(
            q("scope").as_deref(),
            Some(
                "search.read user.read collection.read collection.write playlists.read playlists.write"
            )
        );
        assert_eq!(q("code_challenge").expect("challenge").len(), 43);
        let redirect = q("redirect_uri").expect("redirect");
        assert!(redirect.starts_with("http://127.0.0.1:"));
        assert!(redirect.ends_with("/callback"));
        assert!(q("state").expect("state").len() >= 32);

        let challenge = q("code_challenge").expect("challenge");
        browser_returns(&sign_in, "the-code", &state_of(&sign_in));
        sign_in.finish(Duration::from_secs(5)).await.expect("finished");

        assert!(f.source.ready());
        assert_eq!(f.store.load().expect("load").expect("stored").expose(), "ref-1");
        let seen = f.server.requests();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].form("grant_type").as_deref(), Some("authorization_code"));
        assert_eq!(seen[0].form("code").as_deref(), Some("the-code"));
        assert_eq!(seen[0].form("client_id").as_deref(), Some("client-xyz"));
        assert!(seen[0].header("authorization").is_none());
        let verifier = seen[0].form("code_verifier").expect("verifier");
        assert_eq!(crate::pkce::challenge_for(&verifier), challenge);
        assert_eq!(seen[0].form("redirect_uri").as_deref(), Some(redirect.as_str()));
        // The access token from the trade is used without asking again.
        assert_eq!(f.source.access_token().await.expect("token").expose(), "acc-1");
        assert_eq!(f.server.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_wrong_state_never_reaches_the_token_endpoint() {
        let f = flow(|_| MockReply::json(200, &token_body("acc-1", 3600, Some("ref-1")))).await;
        let sign_in = f.source.begin_sign_in().await.expect("begin");
        browser_returns(&sign_in, "evil", "forged");
        let error = sign_in.finish(Duration::from_secs(5)).await.expect_err("refused");
        assert!(matches!(error, CatalogError::Auth(_)));
        assert!(f.server.requests().is_empty());
        assert!(!f.source.ready());
    }

    #[tokio::test]
    async fn a_missing_refresh_token_in_the_trade_is_an_error() {
        let f = flow(|_| MockReply::json(200, &token_body("acc-1", 3600, None))).await;
        let sign_in = f.source.begin_sign_in().await.expect("begin");
        browser_returns(&sign_in, "c", &state_of(&sign_in));
        assert!(sign_in.finish(Duration::from_secs(5)).await.is_err());
        assert!(!f.source.ready());
    }

    #[tokio::test]
    async fn refresh_runs_near_expiry_and_keeps_a_rotated_refresh_token() {
        let step = Arc::new(AtomicUsize::new(0));
        let counter = step.clone();
        let store = Arc::new(MemoryTokenStore::new());
        store.save(&Secret::new("ref-0")).expect("seed");
        let f = flow_with_store(
            move |_| match counter.fetch_add(1, Ordering::SeqCst) {
                0 => MockReply::json(200, &token_body("acc-1", 3600, Some("ref-1"))),
                _ => MockReply::json(200, &token_body("acc-2", 3600, None)),
            },
            store,
        )
        .await;
        // The seeded refresh token counts as being signed in.
        assert!(f.source.ready());
        assert_eq!(f.source.access_token().await.expect("first").expose(), "acc-1");
        assert_eq!(f.store.load().expect("load").expect("stored").expose(), "ref-1");
        assert_eq!(f.source.access_token().await.expect("cached").expose(), "acc-1");
        assert_eq!(f.server.requests().len(), 1);

        f.clock.advance(Duration::from_secs(3600 - 30));
        assert_eq!(f.source.access_token().await.expect("renewed").expose(), "acc-2");
        let seen = f.server.requests();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].form("grant_type").as_deref(), Some("refresh_token"));
        assert_eq!(seen[0].form("refresh_token").as_deref(), Some("ref-0"));
        assert_eq!(seen[1].form("refresh_token").as_deref(), Some("ref-1"));
        assert_eq!(seen[1].form("client_id").as_deref(), Some("client-xyz"));
        // No new refresh token came back, so the old one stays.
        assert_eq!(f.store.load().expect("load").expect("stored").expose(), "ref-1");
    }

    #[tokio::test]
    async fn invalidate_makes_the_next_call_refresh() {
        let store = Arc::new(MemoryTokenStore::new());
        store.save(&Secret::new("ref-0")).expect("seed");
        let f =
            flow_with_store(|_| MockReply::json(200, &token_body("acc", 3600, None)), store).await;
        f.source.access_token().await.expect("first");
        f.source.invalidate().await;
        f.source.access_token().await.expect("second");
        assert_eq!(f.server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_dead_refresh_token_signs_the_listener_out() {
        let store = Arc::new(MemoryTokenStore::new());
        store.save(&Secret::new("ref-0")).expect("seed");
        let f =
            flow_with_store(|_| MockReply::json(400, "{\"error\":\"invalid_grant\"}"), store).await;
        let error = f.source.access_token().await.expect_err("expired");
        assert_eq!(error, CatalogError::Auth("the sign-in has expired".into()));
        assert!(!f.source.ready());
        assert_eq!(f.store.load().expect("load"), None);
        assert_eq!(f.source.access_token().await.expect_err("not ready"), CatalogError::NotReady);
    }

    #[tokio::test]
    async fn a_server_error_keeps_the_refresh_token() {
        let store = Arc::new(MemoryTokenStore::new());
        store.save(&Secret::new("ref-0")).expect("seed");
        let f = flow_with_store(|_| MockReply::json(503, "{}"), store).await;
        assert!(f.source.access_token().await.is_err());
        assert!(f.source.ready());
        assert!(f.store.load().expect("load").is_some());
    }

    #[tokio::test]
    async fn without_a_sign_in_there_is_no_token() {
        let f = flow(|_| MockReply::json(200, "{}")).await;
        assert_eq!(f.source.access_token().await.expect_err("none"), CatalogError::NotReady);
        assert!(f.server.requests().is_empty());
    }

    #[tokio::test]
    async fn signing_out_while_waiting_for_tokens_keeps_the_store_empty() {
        let asked = Arc::new(tokio::sync::Notify::new());
        let sent = asked.clone();
        let f = flow(move |_| {
            sent.notify_one();
            MockReply::json(200, &token_body("acc", 3600, Some("ref")))
        })
        .await;
        let pending = f.source.begin_sign_in().await.expect("begin");
        browser_returns(&pending, "early", &state_of(&pending));
        let mut finish = std::pin::pin!(pending.finish(Duration::from_secs(5)));
        tokio::select! {
            biased;
            () = asked.notified() => {}
            _ = &mut finish => panic!("expected a pending response"),
        }
        f.source.sign_out().await.expect("out");
        assert!(finish.await.is_err());
        assert!(f.store.load().expect("load").is_none());
        assert!(!f.source.ready());
    }

    #[tokio::test]
    async fn signing_out_retires_an_unfinished_sign_in() {
        let f = flow(|_| MockReply::json(200, &token_body("acc", 3600, Some("ref")))).await;
        let pending = f.source.begin_sign_in().await.expect("begin");
        f.source.sign_out().await.expect("out");
        browser_returns(&pending, "late", &state_of(&pending));
        let result = pending.finish(Duration::from_secs(5)).await;
        assert!(f.store.load().expect("load").is_none(), "sign-out must leave the store empty");
        assert!(!f.source.ready());
        assert!(result.is_err());
        assert!(f.server.requests().is_empty());

        let next = f.source.begin_sign_in().await.expect("begin again");
        browser_returns(&next, "new", &state_of(&next));
        next.finish(Duration::from_secs(5)).await.expect("new sign-in");
        assert!(f.source.ready());
    }

    #[tokio::test]
    async fn sign_out_clears_everything() {
        let store = Arc::new(MemoryTokenStore::new());
        store.save(&Secret::new("ref-0")).expect("seed");
        let f =
            flow_with_store(|_| MockReply::json(200, &token_body("acc", 3600, None)), store).await;
        f.source.access_token().await.expect("token");
        f.source.sign_out().await.expect("out");
        assert!(!f.source.ready());
        assert_eq!(f.store.load().expect("load"), None);
        assert_eq!(f.source.access_token().await.expect_err("none"), CatalogError::NotReady);
    }

    #[tokio::test]
    async fn debug_output_of_the_flow_hides_tokens() {
        let store = Arc::new(MemoryTokenStore::new());
        store.save(&Secret::new("ref-secret-value")).expect("seed");
        let f = flow_with_store(
            |_| MockReply::json(200, &token_body("acc-secret-value", 3600, None)),
            store,
        )
        .await;
        f.source.access_token().await.expect("token");
        let sign_in = f.source.begin_sign_in().await.expect("begin");
        let shown = format!("{:?} {:?} {:?}", f.source, sign_in, f.store);
        assert!(!shown.contains("secret-value"), "{shown}");
        assert!(!shown.contains(sign_in.verifier.expose()), "{shown}");
    }

    #[test]
    fn config_defaults_use_the_fixed_ports() {
        assert_eq!(AuthConfig::spotify("x").redirect_port, 43117);
        assert_eq!(AuthConfig::tidal("x").redirect_port, 43118);
        let store: Arc<dyn TokenStore> = Arc::new(MemoryTokenStore::new());
        assert!(AuthCodeSource::new(AuthConfig::spotify(" "), store.clone()).is_err());
        let mut other = AuthConfig::spotify("x");
        other.provider = ProviderKind::Simulated;
        assert!(AuthCodeSource::new(other, store).is_err());
    }
}

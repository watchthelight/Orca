// <wtl> project: orca | file: crates/catalog/src/http.rs | author: watchthelight </wtl>
//! The one place that talks to the network.
//!
//! Rules enforced here for every request: `https` only, a fixed list of hosts, no redirects, a
//! connect timeout and a total timeout, and a cap on the size of an answer. The retry rules for
//! authorized calls (one refresh after a 401, one bounded wait after a 429, one retry after a 5xx)
//! live in [`Api`].

use std::sync::{Arc, Once};
use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER, USER_AGENT};
use url::Url;

use crate::error::CatalogError;
use crate::secret::Secret;
use crate::token::TokenSource;

/// The only hosts this crate talks to.
pub const ALLOWED_HOSTS: [&str; 5] = [
    "openapi.tidal.com",
    "auth.tidal.com",
    "login.tidal.com",
    "api.spotify.com",
    "accounts.spotify.com",
];

/// Time allowed to open a connection.
pub(crate) const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Time allowed for one whole request, answer included.
pub(crate) const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);
/// Largest answer that is read. Larger answers are refused.
pub(crate) const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
/// Longest `Retry-After` that is waited out. A longer one becomes an error.
pub(crate) const MAX_RETRY_WAIT_SECS: u64 = 10;
/// Pause before the single retry after a 5xx answer.
const SERVER_RETRY_DELAY: Duration = Duration::from_millis(500);

/// The HTTP methods this crate sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Get,
    Post,
    Put,
    Delete,
}

/// A request, before it is sent.
#[derive(Debug)]
pub(crate) struct Request {
    pub method: Method,
    pub url: Url,
    pub accept: &'static str,
    pub bearer: Option<Secret>,
    pub basic: Option<(String, Secret)>,
    /// Form fields. Sent as `application/x-www-form-urlencoded`.
    pub form: Vec<(&'static str, Secret)>,
    /// A JSON body and its media type.
    pub json: Option<(&'static str, Vec<u8>)>,
}

impl Request {
    pub(crate) fn get(url: Url, accept: &'static str) -> Self {
        Self {
            method: Method::Get,
            url,
            accept,
            bearer: None,
            basic: None,
            form: Vec::new(),
            json: None,
        }
    }

    pub(crate) fn post_form(url: Url, form: Vec<(&'static str, Secret)>) -> Self {
        Self {
            method: Method::Post,
            url,
            accept: "application/json",
            bearer: None,
            basic: None,
            form,
            json: None,
        }
    }
}

/// An answer, with the body already read and capped.
#[derive(Debug)]
pub(crate) struct Response {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after_secs: Option<u64>,
}

/// The HTTP client with this crate's rules.
#[derive(Clone, Debug)]
pub(crate) struct Http {
    client: reqwest::Client,
    max_body: usize,
    /// The hosts this client may call.
    hosts: &'static [&'static str],
    /// Test builds can point the client at a mock server on loopback. The field and the code that
    /// reads it do not exist in any other build.
    #[cfg(test)]
    loopback_http: bool,
}

/// Installs the ring crypto provider for rustls, once per process. An error means another part of
/// the program installed a provider first, which is fine.
fn install_crypto_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // The ring provider has no post-quantum groups, which is why rustls marks it deprecated.
        // It is chosen on purpose: it builds without a C compiler.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

impl Http {
    pub(crate) fn new() -> Result<Self, CatalogError> {
        Self::build(MAX_BODY_BYTES, &ALLOWED_HOSTS, false)
    }

    /// A client that may call only `hosts`, and reads answers up to `max_body` bytes.
    pub(crate) fn for_hosts(
        hosts: &'static [&'static str],
        max_body: usize,
    ) -> Result<Self, CatalogError> {
        Self::build(max_body, hosts, false)
    }

    /// A client for tests: plain `http` to `127.0.0.1` is allowed, and only that.
    #[cfg(test)]
    pub(crate) fn for_tests(max_body: usize) -> Self {
        Self::build(max_body, &ALLOWED_HOSTS, true).expect("the test client builds")
    }

    /// A client for a stand-in service on this computer: plain `http` to `127.0.0.1` only.
    pub(crate) fn loopback_only(max_body: usize) -> Result<Self, CatalogError> {
        Self::build(max_body, &[], true)
    }

    fn build(
        max_body: usize,
        hosts: &'static [&'static str],
        loopback_http: bool,
    ) -> Result<Self, CatalogError> {
        install_crypto_provider();
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TOTAL_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|_| CatalogError::Network("the HTTP client could not be built".into()))?;
        #[cfg(not(test))]
        let _ = loopback_http;
        Ok(Self {
            client,
            max_body,
            hosts,
            #[cfg(test)]
            loopback_http,
        })
    }

    /// Whether a request to `url` is allowed.
    fn check(&self, url: &Url) -> Result<(), CatalogError> {
        #[cfg(test)]
        if self.loopback_http {
            let local = url.host_str() == Some("127.0.0.1") && matches!(url.scheme(), "http");
            return if local { Ok(()) } else { Err(CatalogError::Blocked("not loopback".into())) };
        }
        if url.scheme() != "https" {
            return Err(CatalogError::Blocked("only https is allowed".into()));
        }
        if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
            return Err(CatalogError::Blocked("credentials or a port in the address".into()));
        }
        let host = url.host_str().unwrap_or_default();
        if self.hosts.iter().any(|allowed| host.eq_ignore_ascii_case(allowed)) {
            Ok(())
        } else {
            Err(CatalogError::Blocked(format!("host {host} is not on the list")))
        }
    }

    pub(crate) async fn send(&self, request: Request) -> Result<Response, CatalogError> {
        self.check(&request.url)?;
        let mut builder = match request.method {
            Method::Get => self.client.get(request.url.clone()),
            Method::Post => self.client.post(request.url.clone()),
            Method::Put => self.client.put(request.url.clone()),
            Method::Delete => self.client.delete(request.url.clone()),
        };
        builder = builder
            .header(USER_AGENT, concat!("Orca/", env!("CARGO_PKG_VERSION")))
            .header(ACCEPT, request.accept);
        if let Some(token) = &request.bearer {
            builder = builder.header(AUTHORIZATION, format!("Bearer {}", token.expose()));
        }
        if let Some((user, password)) = &request.basic {
            builder = builder.basic_auth(user, Some(password.expose()));
        }
        if !request.form.is_empty() {
            let mut body = url::form_urlencoded::Serializer::new(String::new());
            for (name, value) in &request.form {
                body.append_pair(name, value.expose());
            }
            builder = builder
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(body.finish());
        }
        if let Some((media, body)) = &request.json {
            builder = builder.header(CONTENT_TYPE, *media).body(body.clone());
        }
        let mut response = builder.send().await.map_err(classify)?;
        let status = response.status().as_u16();
        let retry_after_secs = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        if response.content_length().is_some_and(|len| len > self.max_body as u64) {
            return Err(CatalogError::TooLarge(self.max_body));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(classify)? {
            if body.len() + chunk.len() > self.max_body {
                return Err(CatalogError::TooLarge(self.max_body));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Response { status, body, retry_after_secs })
    }
}

/// Maps a transport error to an error without text. The text of a `reqwest` error can hold the
/// address that was called, and nothing about the call is needed to explain a failure.
fn classify(error: reqwest::Error) -> CatalogError {
    let what = if error.is_timeout() {
        "the request timed out"
    } else if error.is_connect() {
        "the connection failed"
    } else if error.is_redirect() {
        "the provider sent a redirect"
    } else {
        "the request failed"
    };
    CatalogError::Network(what.into())
}

/// Authorized calls against one provider's API, with the retry rules.
#[derive(Clone, Debug)]
pub(crate) struct Api {
    http: Http,
    tokens: Arc<dyn TokenSource>,
    /// A text that marks a 429 as a used-up quota rather than a rate limit.
    quota_marker: Option<&'static str>,
}

impl Api {
    pub(crate) fn new(
        http: Http,
        tokens: Arc<dyn TokenSource>,
        quota_marker: Option<&'static str>,
    ) -> Self {
        Self { http, tokens, quota_marker }
    }

    pub(crate) fn tokens(&self) -> &Arc<dyn TokenSource> {
        &self.tokens
    }

    /// GET with a bearer token. Returns the answer for any 2xx status and for 404. Other statuses
    /// become errors after at most one token refresh, one bounded wait and one retry.
    pub(crate) async fn get(
        &self,
        url: &Url,
        accept: &'static str,
    ) -> Result<Response, CatalogError> {
        self.send(Method::Get, url, accept, None).await
    }

    /// A change on the person's account: PUT, POST or DELETE with an optional JSON body, by the
    /// same rules as `get`, except that a POST is not sent again after a server error, since
    /// it may have been carried out.
    pub(crate) async fn write(
        &self,
        method: Method,
        url: &Url,
        accept: &'static str,
        json: Option<(&'static str, Vec<u8>)>,
    ) -> Result<Response, CatalogError> {
        self.send(method, url, accept, json).await
    }

    async fn send(
        &self,
        method: Method,
        url: &Url,
        accept: &'static str,
        json: Option<(&'static str, Vec<u8>)>,
    ) -> Result<Response, CatalogError> {
        let mut refreshed = false;
        let mut waited = false;
        let mut retried_server = false;
        loop {
            let token = self.tokens.access_token().await?;
            let mut request = Request::get(url.clone(), accept);
            request.method = method;
            request.json.clone_from(&json);
            request.bearer = Some(token);
            let response = self.http.send(request).await?;
            match response.status {
                200..=299 | 404 => return Ok(response),
                401 if !refreshed => {
                    refreshed = true;
                    self.tokens.invalidate().await;
                }
                401 => return Err(CatalogError::Auth("the provider rejected the token".into())),
                429 => {
                    let secs = response.retry_after_secs;
                    if self.is_quota(&response.body) {
                        return Err(CatalogError::QuotaExceeded { retry_after_secs: secs });
                    }
                    match secs {
                        Some(s) if !waited && s <= MAX_RETRY_WAIT_SECS => {
                            waited = true;
                            tokio::time::sleep(Duration::from_secs(s)).await;
                        }
                        _ => return Err(CatalogError::RateLimited { retry_after_secs: secs }),
                    }
                }
                500..=599 if !retried_server && method != Method::Post => {
                    retried_server = true;
                    tokio::time::sleep(SERVER_RETRY_DELAY).await;
                }
                other => return Err(CatalogError::Status(other)),
            }
        }
    }

    fn is_quota(&self, body: &[u8]) -> bool {
        let Some(marker) = self.quota_marker else { return false };
        std::str::from_utf8(body).is_ok_and(|text| text.contains(marker))
    }
}

/// Plain text of an answer, for error messages that must not echo a whole body.
pub(crate) fn json_error_code(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let code = value.get("error")?.as_str()?;
    crate::sanitize::clean_text(code, 64)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::testutil::{MockReply, MockServer, StaticToken};

    fn api(server: &MockServer, tokens: Arc<dyn TokenSource>) -> (Api, Url) {
        let api = Api::new(Http::for_tests(1024), tokens, Some("QUOTA_EXCEEDED"));
        (api, server.url("/v2/tracks"))
    }

    #[test]
    fn production_client_refuses_other_hosts_and_schemes() {
        let http = Http::new().expect("client builds");
        for bad in [
            "http://openapi.tidal.com/v2/tracks",
            "https://example.org/v2/tracks",
            "https://openapi.tidal.com.evil.example/v2",
            "https://openapi.tidal.com:8443/v2",
            "https://user:pw@openapi.tidal.com/v2", // scan:allow
            "http://127.0.0.1:9/",
        ] {
            let url = Url::parse(bad).expect("test url parses");
            assert!(matches!(http.check(&url), Err(CatalogError::Blocked(_))), "{bad}");
        }
        for good in [
            "https://openapi.tidal.com/v2/tracks",
            "https://auth.tidal.com/v1/oauth2/token",
            "https://login.tidal.com/authorize",
            "https://api.spotify.com/v1/search",
            "https://accounts.spotify.com/api/token",
        ] {
            let url = Url::parse(good).expect("test url parses");
            assert!(http.check(&url).is_ok(), "{good}");
        }
    }

    #[tokio::test]
    async fn bearer_token_and_agent_are_sent() {
        let server = MockServer::start(|_| MockReply::json(200, "{}")).await;
        let (api, url) = api(&server, StaticToken::new("tok"));
        let response = api.get(&url, "application/vnd.api+json").await.expect("answer");
        assert_eq!(response.status, 200);
        let seen = server.requests();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].header("authorization").as_deref(), Some("Bearer tok-1"));
        assert_eq!(seen[0].header("accept").as_deref(), Some("application/vnd.api+json"));
        let agent = seen[0].header("user-agent").expect("agent");
        assert!(agent.starts_with("Orca/"), "{agent}");
    }

    #[tokio::test]
    async fn a_401_refreshes_once_then_gives_up() {
        let server = MockServer::start(|_| MockReply::json(401, "{}")).await;
        let tokens = StaticToken::new("tok");
        let (api, url) = api(&server, tokens.clone());
        let result = api.get(&url, "application/json").await;
        assert!(matches!(result, Err(CatalogError::Auth(_))), "{result:?}");
        assert_eq!(server.requests().len(), 2);
        assert_eq!(tokens.invalidations(), 1);
    }

    #[tokio::test]
    async fn a_401_then_a_good_answer_works() {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let server = MockServer::start(move |_| {
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                MockReply::json(401, "{}")
            } else {
                MockReply::json(200, "{\"ok\":true}")
            }
        })
        .await;
        let tokens = StaticToken::new("tok");
        let (api, url) = api(&server, tokens.clone());
        let response = api.get(&url, "application/json").await.expect("second try works");
        assert_eq!(response.status, 200);
        assert_eq!(tokens.invalidations(), 1);
        let requests = server.requests();
        assert_eq!(requests[1].header("authorization").as_deref(), Some("Bearer tok-2"));
    }

    #[tokio::test]
    async fn a_429_with_a_short_retry_after_is_waited_out_once() {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let server = MockServer::start(move |_| {
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                MockReply::json(429, "{}").with_header("Retry-After", "0")
            } else {
                MockReply::json(200, "{}")
            }
        })
        .await;
        let (api, url) = api(&server, StaticToken::new("t"));
        assert_eq!(api.get(&url, "application/json").await.expect("works").status, 200);
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_second_429_is_an_error_without_more_retries() {
        let server =
            MockServer::start(|_| MockReply::json(429, "{}").with_header("Retry-After", "0")).await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(
            result.expect_err("an error"),
            CatalogError::RateLimited { retry_after_secs: Some(0) }
        );
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_long_retry_after_is_an_error_at_once() {
        let server =
            MockServer::start(|_| MockReply::json(429, "{}").with_header("Retry-After", "120"))
                .await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(
            result.expect_err("an error"),
            CatalogError::RateLimited { retry_after_secs: Some(120) }
        );
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_429_without_retry_after_is_an_error_at_once() {
        let server = MockServer::start(|_| MockReply::json(429, "{}")).await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(
            result.expect_err("an error"),
            CatalogError::RateLimited { retry_after_secs: None }
        );
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn quota_exceeded_is_never_retried() {
        let server = MockServer::start(|_| {
            MockReply::json(429, "{\"error\":{\"reason\":\"QUOTA_EXCEEDED\"}}")
                .with_header("Retry-After", "0")
        })
        .await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(
            result.expect_err("an error"),
            CatalogError::QuotaExceeded { retry_after_secs: Some(0) }
        );
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_5xx_is_retried_once() {
        let server = MockServer::start(|_| MockReply::json(503, "{}")).await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(result.expect_err("an error"), CatalogError::Status(503));
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_404_is_returned_to_the_caller() {
        let server = MockServer::start(|_| MockReply::json(404, "{}")).await;
        let (api, url) = api(&server, StaticToken::new("t"));
        assert_eq!(api.get(&url, "application/json").await.expect("answer").status, 404);
    }

    #[tokio::test]
    async fn an_oversized_body_is_refused() {
        let big = "x".repeat(4096);
        let server = MockServer::start(move |_| MockReply::json(200, &big)).await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(result.expect_err("too large"), CatalogError::TooLarge(1024));
    }

    #[tokio::test]
    async fn a_body_without_a_length_is_cut_at_the_cap() {
        let big = "x".repeat(4096);
        let server = MockServer::start(move |_| MockReply::json(200, &big).without_length()).await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(result.expect_err("too large"), CatalogError::TooLarge(1024));
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let server = MockServer::start(|_| {
            MockReply::json(302, "").with_header("Location", "http://127.0.0.1:1/elsewhere")
        })
        .await;
        let (api, url) = api(&server, StaticToken::new("t"));
        let result = api.get(&url, "application/json").await;
        assert_eq!(result.expect_err("an error"), CatalogError::Status(302));
        assert_eq!(server.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_test_client_refuses_other_hosts() {
        let http = Http::for_tests(1024);
        let url = Url::parse("https://openapi.tidal.com/v2/tracks").expect("url");
        let result = http.send(Request::get(url, "application/json")).await;
        assert!(matches!(result, Err(CatalogError::Blocked(_))));
    }

    #[test]
    fn error_codes_are_read_from_bodies() {
        assert_eq!(
            json_error_code(b"{\"error\":\"invalid_grant\"}").as_deref(),
            Some("invalid_grant")
        );
        assert_eq!(json_error_code(b"not json"), None);
        assert_eq!(json_error_code(b"{\"error\":{\"a\":1}}"), None);
    }
}

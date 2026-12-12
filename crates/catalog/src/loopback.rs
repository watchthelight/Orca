// <wtl> project: orca | file: crates/catalog/src/loopback.rs | author: watchthelight </wtl>
//! The one-shot listener that receives the browser's redirect at the end of a sign-in.
//!
//! It is bound to `127.0.0.1` only. It serves exactly one request and then stops. That request has
//! to be a `GET` of `/callback` with the `state` value of this sign-in. The answer is a small
//! plain page that tells the listener to close the tab.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use url::Url;

use crate::error::CatalogError;
use crate::pkce::same_text;
use crate::sanitize::clean_text;

/// The path the provider redirects to.
pub(crate) const CALLBACK_PATH: &str = "/callback";
/// Largest request head that is read.
const MAX_HEAD_BYTES: usize = 8 * 1024;
/// Longest authorization code that is accepted.
const MAX_CODE_BYTES: usize = 2048;
/// A connection that sends nothing for this long is dropped and does not count as the request.
const IDLE_CONNECTION: Duration = Duration::from_secs(3);

const PAGE_OK: &str = "<!doctype html><meta charset=\"utf-8\"><title>Orca</title>\
<p>You are signed in. You can close this tab and go back to Orca.</p>";
const PAGE_FAILED: &str = "<!doctype html><meta charset=\"utf-8\"><title>Orca</title>\
<p>The sign-in did not work. You can close this tab and try again in Orca.</p>";

/// Waits for the redirect and returns the authorization code. The listener is consumed, so the
/// port is free again when this returns.
pub(crate) async fn receive_code(
    listener: TcpListener,
    expected_state: &str,
    wait: Duration,
) -> Result<String, CatalogError> {
    let accepted = tokio::time::timeout(wait, async {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return Err(CatalogError::Auth("the sign-in listener failed".into()));
            };
            match tokio::time::timeout(IDLE_CONNECTION, read_head(&mut stream)).await {
                Ok(Some(head)) => return Ok((stream, head)),
                // An empty or stalled connection, such as a browser opening a spare socket.
                _ => continue,
            }
        }
    })
    .await
    .map_err(|_| CatalogError::Auth("the sign-in timed out".into()))??;
    let (mut stream, head) = accepted;
    drop(listener);
    let result = check_request(&head, expected_state);
    let (status, page) = match &result {
        Ok(_) => ("200 OK", PAGE_OK),
        Err(Refusal::NotFound) => ("404 Not Found", PAGE_FAILED),
        Err(Refusal::Method) => ("405 Method Not Allowed", PAGE_FAILED),
        Err(_) => ("400 Bad Request", PAGE_FAILED),
    };
    respond(&mut stream, status, page).await;
    result.map_err(Refusal::into_error)
}

/// Reads up to the end of the request head. `None` when the peer sent nothing usable.
async fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() >= MAX_HEAD_BYTES {
            break;
        }
    }
    (!buf.is_empty()).then(|| String::from_utf8_lossy(&buf).into_owned())
}

async fn respond(stream: &mut TcpStream, status: &str, page: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        page.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(page.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Why a request was refused.
#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    Method,
    NotFound,
    BadState,
    Denied(String),
    NoCode,
}

impl Refusal {
    fn into_error(self) -> CatalogError {
        let text = match self {
            Self::Method => "the redirect was not a GET request".to_owned(),
            Self::NotFound => "the redirect went to a wrong path".to_owned(),
            Self::BadState => "the redirect carried a wrong state value".to_owned(),
            Self::Denied(code) => format!("the provider reported: {code}"),
            Self::NoCode => "the redirect carried no authorization code".to_owned(),
        };
        CatalogError::Auth(text)
    }
}

fn check_request(head: &str, expected_state: &str) -> Result<String, Refusal> {
    let line = head.lines().next().unwrap_or_default();
    let mut parts = line.split(' ');
    let (method, target) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    if method != "GET" {
        return Err(Refusal::Method);
    }
    if !target.starts_with('/') {
        return Err(Refusal::NotFound);
    }
    let url = Url::parse(&format!("http://127.0.0.1{target}")).map_err(|_| Refusal::NotFound)?;
    if url.path() != CALLBACK_PATH {
        return Err(Refusal::NotFound);
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "error" => error = Some(value.into_owned()),
            _ => {}
        }
    }
    // The state is checked before anything else is believed, errors included.
    if !state.as_deref().is_some_and(|s| same_text(s, expected_state)) {
        return Err(Refusal::BadState);
    }
    if let Some(error) = error {
        return Err(Refusal::Denied(clean_text(&error, 64).unwrap_or_else(|| "error".into())));
    }
    match code {
        Some(code) if !code.is_empty() && code.len() <= MAX_CODE_BYTES => Ok(code),
        _ => Err(Refusal::NoCode),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn bound() -> (TcpListener, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();
        (listener, port)
    }

    /// Sends a raw request and returns the whole answer.
    async fn call(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.expect("connect");
        stream.write_all(request.as_bytes()).await.expect("write");
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer).await;
        answer
    }

    fn get(target: &str) -> String {
        format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
    }

    #[tokio::test]
    async fn the_right_request_gives_the_code_and_a_close_the_tab_page() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        let answer = call(port, &get("/callback?code=abc%20123&state=state-1")).await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert!(answer.contains("close this tab"));
        assert_eq!(waiter.await.expect("task").expect("code"), "abc 123");
    }

    #[tokio::test]
    async fn a_wrong_state_is_refused_and_ends_the_listener() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        let answer = call(port, &get("/callback?code=abc&state=other")).await;
        assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
        assert!(!answer.contains("abc"));
        let error = waiter.await.expect("task").expect_err("refused");
        assert!(matches!(error, CatalogError::Auth(_)));
        // The listener is gone: a second try is refused by the system.
        assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
    }

    #[tokio::test]
    async fn a_missing_state_is_refused() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        call(port, &get("/callback?code=abc")).await;
        assert!(waiter.await.expect("task").is_err());
    }

    #[tokio::test]
    async fn a_wrong_path_is_refused() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        let answer = call(port, &get("/other?code=abc&state=state-1")).await;
        assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        assert!(waiter.await.expect("task").is_err());
    }

    #[tokio::test]
    async fn a_post_is_refused() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        let request = "POST /callback?code=abc&state=state-1 HTTP/1.1\r\nHost: x\r\n\r\n";
        let answer = call(port, request).await;
        assert!(answer.starts_with("HTTP/1.1 405"), "{answer}");
        assert!(waiter.await.expect("task").is_err());
    }

    #[tokio::test]
    async fn only_one_request_is_served() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        let first = call(port, &get("/callback?code=one&state=state-1")).await;
        assert!(first.starts_with("HTTP/1.1 200"));
        assert_eq!(waiter.await.expect("task").expect("code"), "one");
        assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
    }

    #[tokio::test]
    async fn an_error_from_the_provider_is_reported_without_the_code() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(5)));
        call(port, &get("/callback?error=access_denied&state=state-1")).await;
        let error = waiter.await.expect("task").expect_err("denied");
        assert_eq!(error, CatalogError::Auth("the provider reported: access_denied".into()));
    }

    #[tokio::test]
    async fn an_empty_connection_does_not_use_up_the_one_request() {
        let (listener, port) = bound().await;
        let waiter = tokio::spawn(receive_code(listener, "state-1", Duration::from_secs(8)));
        let idle = TcpStream::connect(("127.0.0.1", port)).await.expect("connect");
        drop(idle);
        let answer = call(port, &get("/callback?code=abc&state=state-1")).await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert_eq!(waiter.await.expect("task").expect("code"), "abc");
    }

    #[tokio::test]
    async fn it_gives_up_after_the_wait() {
        let (listener, _port) = bound().await;
        let result = receive_code(listener, "state-1", Duration::from_millis(100)).await;
        assert_eq!(result, Err(CatalogError::Auth("the sign-in timed out".into())));
    }

    #[test]
    fn requests_are_checked() {
        let ok = check_request("GET /callback?code=c&state=s HTTP/1.1\r\n\r\n", "s");
        assert_eq!(ok, Ok("c".to_owned()));
        assert_eq!(check_request("GET /callback?state=s HTTP/1.1", "s"), Err(Refusal::NoCode));
        assert_eq!(check_request("GET callback HTTP/1.1", "s"), Err(Refusal::NotFound));
        assert_eq!(
            check_request("GET /callback/x?code=c&state=s HTTP/1.1", "s"),
            Err(Refusal::NotFound)
        );
        assert_eq!(check_request("", "s"), Err(Refusal::Method));
        let long = format!("GET /callback?code={}&state=s HTTP/1.1", "a".repeat(3000));
        assert_eq!(check_request(&long, "s"), Err(Refusal::NoCode));
    }
}

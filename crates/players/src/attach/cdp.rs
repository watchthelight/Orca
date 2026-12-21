// <wtl> project: orca | file: crates/players/src/attach/cdp.rs | author: watchthelight </wtl>
//! The least of the Chrome DevTools Protocol that Orca needs: list the pages behind a debugging
//! port on the loopback address, connect to one and evaluate an expression in it. For a page
//! whose own functions are closed inside its bundle (Qobuz) there is one thing more: handing
//! the page a variable one of its own functions closes over ([`Page::hand_over`]).
//!
//! The port is spoken to on `127.0.0.1` only, in plain HTTP and WebSocket, as the browser offers
//! it. Every read is bounded in size and in time.

use std::time::Duration;

use serde_json::{Value, json};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Opening the connection. The port is on this machine, so a late answer means nobody listens.
const CONNECT: Duration = Duration::from_millis(400);
/// One HTTP answer or one WebSocket handshake.
const ANSWER: Duration = Duration::from_secs(3);
/// Largest HTTP answer that is read.
const MAX_HTTP: usize = 512 * 1024;
/// Largest WebSocket message that is read.
const MAX_MESSAGE: usize = 1024 * 1024;

/// Why the page could not be reached or did not do what was asked.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AttachError {
    /// Nothing listens on the port: the player is closed, or runs without the port.
    #[error("the player has no debugging port open")]
    Closed,
    /// Something answers on the port, but it is not the player's page.
    #[error("the port does not belong to the player: {0}")]
    Wrong(String),
    /// The answer could not be read as the protocol.
    #[error("protocol: {0}")]
    Protocol(String),
    /// No answer in time.
    #[error("the player did not answer in time")]
    Timeout,
    /// The script threw inside the page.
    #[error("the page threw: {0}")]
    Page(String),
    /// The script ran and said why it could not do it.
    #[error("{0}")]
    Refused(String),
}

impl AttachError {
    /// Whether the player could not be asked or did not get to answer, as against an answer
    /// that says no. The same question may get an answer a moment later.
    ///
    /// A player that is starting has its port open before its page is there, and its page
    /// before the services in it: for some seconds a question is thrown out by a page with no
    /// body yet, or refused because a service "was not found" (5 s on a fast computer, measured
    /// on Spotify 1.3.13 on 2026-12-15; docs/evidence/e2e/lookup-while-starting.md). None of
    /// that says anything about the track that was asked for. A refusal that names a shape this
    /// version does not know is another matter: asking again will not change it.
    pub fn unanswered(&self) -> bool {
        match self {
            Self::Closed | Self::Wrong(_) | Self::Timeout | Self::Page(_) => true,
            Self::Refused(why) => why.contains("did not answer") || why.contains("not found"),
            Self::Protocol(_) => false,
        }
    }
}

fn protocol(what: &str) -> AttachError {
    AttachError::Protocol(what.to_owned())
}

async fn connect(port: u16) -> Result<TcpStream, AttachError> {
    match timeout(CONNECT, TcpStream::connect(("127.0.0.1", port))).await {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(_)) | Err(_) => Err(AttachError::Closed),
    }
}

/// Reads up to and including the blank line that ends the headers. Returns the headers and
/// whatever of the body came with them.
async fn read_head(stream: &mut TcpStream) -> Result<(String, Vec<u8>), AttachError> {
    let mut seen = Vec::new();
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(end) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = seen.split_off(end + 4);
            let head = String::from_utf8(seen).map_err(|_| protocol("headers are not text"))?;
            return Ok((head, rest));
        }
        if seen.len() > 16 * 1024 {
            return Err(protocol("headers are too long"));
        }
        let got = stream.read(&mut chunk).await.map_err(|_| protocol("the read failed"))?;
        if got == 0 {
            return Err(protocol("the connection closed inside the headers"));
        }
        seen.extend_from_slice(&chunk[..got]);
    }
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then_some(value.trim())
    })
}

/// GET of one of the port's JSON pages.
pub(super) async fn get_json(port: u16, path: &str) -> Result<Value, AttachError> {
    let work = async {
        let mut stream = connect(port).await?;
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.map_err(|_| AttachError::Closed)?;
        let (head, mut body) = read_head(&mut stream).await?;
        if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
            return Err(AttachError::Wrong(head.lines().next().unwrap_or_default().to_owned()));
        }
        let length: usize = header(&head, "content-length")
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| protocol("no content length"))?;
        if length > MAX_HTTP {
            return Err(protocol("the answer is too long"));
        }
        let mut chunk = [0u8; 8192];
        while body.len() < length {
            let got = stream.read(&mut chunk).await.map_err(|_| protocol("the read failed"))?;
            if got == 0 {
                return Err(protocol("the connection closed inside the answer"));
            }
            body.extend_from_slice(&chunk[..got]);
        }
        body.truncate(length);
        serde_json::from_slice(&body).map_err(|_| protocol("the answer is not JSON"))
    };
    timeout(ANSWER, work).await.map_err(|_| AttachError::Timeout)?
}

/// A WebSocket connection to one page.
#[derive(Debug)]
pub(super) struct Page {
    stream: TcpStream,
    asked: u64,
    session: Option<String>,
}

impl Page {
    /// Connects to the page with this target id.
    pub(super) async fn open(port: u16, target: &str) -> Result<Self, AttachError> {
        Self::open_at(port, "page", target).await
    }

    /// Connects to the browser itself, whose id `/json/version` names.
    pub(super) async fn open_browser(port: u16) -> Result<Self, AttachError> {
        let version = get_json(port, "/json/version").await?;
        let address =
            version.get("webSocketDebuggerUrl").and_then(Value::as_str).unwrap_or_default();
        let id = address.rsplit('/').next().unwrap_or_default();
        Self::open_at(port, "browser", id).await
    }

    async fn open_at(port: u16, kind: &str, target: &str) -> Result<Self, AttachError> {
        if target.is_empty() {
            return Err(protocol("missing target"));
        }
        Self::handshake(port, kind, target, ANSWER).await
    }

    /// Chrome may wait for the listener to approve the WebSocket upgrade.
    pub(super) async fn request_chrome(port: u16, target: &str) -> Result<Self, AttachError> {
        Self::handshake(port, "browser", target, Duration::from_secs(60)).await
    }

    async fn handshake(
        port: u16,
        kind: &str,
        target: &str,
        patience: Duration,
    ) -> Result<Self, AttachError> {
        if !target.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(protocol("the page id is not one"));
        }
        let work = async {
            let mut stream = connect(port).await?;
            // The key only has to be 16 bytes in base64. Nothing here depends on it: the answer
            // comes from the port that was just asked what it is.
            let slash = if target.is_empty() { "" } else { "/" };
            let request = format!(
                "GET /devtools/{kind}{slash}{target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\
                 Upgrade: websocket\r\nConnection: Upgrade\r\n\
                 Sec-WebSocket-Key: b3JjYS1hdHRhY2gtMDAwMQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            );
            stream.write_all(request.as_bytes()).await.map_err(|_| AttachError::Closed)?;
            let (head, rest) = read_head(&mut stream).await?;
            if !head.starts_with("HTTP/1.1 101") {
                return Err(AttachError::Wrong(head.lines().next().unwrap_or_default().to_owned()));
            }
            if !rest.is_empty() {
                return Err(protocol("the page spoke before it was asked"));
            }
            Ok(Self { stream, asked: 0, session: None })
        };
        timeout(patience, work).await.map_err(|_| AttachError::Timeout)?
    }

    async fn send(&mut self, opcode: u8, payload: &[u8]) -> Result<(), AttachError> {
        // A client has to mask what it sends. The mask protects proxies, and there are none
        // between two ends of the loopback address, so it does not have to be unpredictable.
        let mask = (self.asked as u32).wrapping_mul(0x9E37_79B9).to_be_bytes();
        let mut frame = Vec::with_capacity(payload.len() + 14);
        frame.push(0x80 | opcode);
        match payload.len() {
            n if n < 126 => frame.push(0x80 | n as u8),
            n if n <= usize::from(u16::MAX) => {
                frame.push(0x80 | 126);
                frame.extend_from_slice(&(n as u16).to_be_bytes());
            }
            n => {
                frame.push(0x80 | 127);
                frame.extend_from_slice(&(n as u64).to_be_bytes());
            }
        }
        frame.extend_from_slice(&mask);
        frame.extend(payload.iter().enumerate().map(|(i, byte)| byte ^ mask[i % 4]));
        self.stream.write_all(&frame).await.map_err(|_| AttachError::Closed)
    }

    /// The next whole text message. Answers pings on the way.
    async fn receive(&mut self) -> Result<Vec<u8>, AttachError> {
        let mut message = Vec::new();
        loop {
            let mut start = [0u8; 2];
            self.read(&mut start).await?;
            let last = start[0] & 0x80 != 0;
            let opcode = start[0] & 0x0F;
            let masked = start[1] & 0x80 != 0;
            let mut length = u64::from(start[1] & 0x7F);
            if length == 126 {
                let mut wide = [0u8; 2];
                self.read(&mut wide).await?;
                length = u64::from(u16::from_be_bytes(wide));
            } else if length == 127 {
                let mut wide = [0u8; 8];
                self.read(&mut wide).await?;
                length = u64::from_be_bytes(wide);
            }
            if length > MAX_MESSAGE as u64 || message.len() as u64 + length > MAX_MESSAGE as u64 {
                return Err(protocol("the message is too long"));
            }
            let mut mask = [0u8; 4];
            if masked {
                self.read(&mut mask).await?;
            }
            let mut payload = vec![0u8; length as usize];
            self.read(&mut payload).await?;
            if masked {
                for (i, byte) in payload.iter_mut().enumerate() {
                    *byte ^= mask[i % 4];
                }
            }
            match opcode {
                0x0 | 0x1 => {
                    message.extend_from_slice(&payload);
                    if last {
                        return Ok(message);
                    }
                }
                0x8 => return Err(AttachError::Closed),
                0x9 => self.send(0xA, &payload).await?,
                0xA => {}
                _ => return Err(protocol("a frame of a kind that was not asked for")),
            }
        }
    }

    async fn read(&mut self, into: &mut [u8]) -> Result<(), AttachError> {
        self.stream.read_exact(into).await.map(|_| ()).map_err(|_| AttachError::Closed)
    }

    /// Close this page only. Chromium can close its socket before the reply.
    pub(super) async fn close_page(&mut self) -> Result<(), AttachError> {
        let asked = self.call("Page.close", json!({}));
        match timeout(ANSWER, asked).await.map_err(|_| AttachError::Timeout)? {
            Ok(_) | Err(AttachError::Closed) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Asks the browser to close all its windows and end, and does not wait for an answer: the
    /// connection ends with the browser.
    pub(super) async fn close_browser(&mut self) -> Result<(), AttachError> {
        self.asked += 1;
        let request = json!({ "id": self.asked, "method": "Browser.close" });
        self.send(0x1, request.to_string().as_bytes()).await
    }

    /// Has the page behave as one that is on show, for as long as this connection lasts.
    ///
    /// A browser holds back the sound of a page that is hidden and has never played: a window
    /// that opened behind another one, or was minimized before its first track. The track then
    /// stayed "loading" until somebody looked at the window (seen with Apple Music's page behind
    /// a full-screen window on 2026-12-15: `readyState` 0 for as long as the page was hidden,
    /// and playing a second after this was asked). It also keeps the page's timers at their
    /// usual pace while a script waits on them. Nothing is read by it and nothing on screen
    /// changes: the window stays where it is.
    pub(super) async fn as_on_show(&mut self) -> Result<(), AttachError> {
        let asked = self.call("Emulation.setFocusEmulationEnabled", json!({ "enabled": true }));
        timeout(ANSWER, asked).await.map_err(|_| AttachError::Timeout)?.map(|_| ())
    }

    /// Presses the left button at a point of the page, as a hand does, through the browser's own
    /// input. A page that tells a pressed button of its own from one a script made (SoundCloud
    /// without a sign-in opens its sign-in box for the second kind, seen 2026-12-17) takes this
    /// one. `x` and `y` are in the page's own pixels. Nothing is read.
    pub(super) async fn press_at(&mut self, x: f64, y: f64) -> Result<(), AttachError> {
        let work = async {
            for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
                let mut params = json!({
                    "type": kind, "x": x, "y": y, "button": "left", "buttons": buttons,
                });
                if kind != "mouseMoved" {
                    params["clickCount"] = json!(1);
                }
                self.call("Input.dispatchMouseEvent", params).await?;
            }
            Ok(())
        };
        timeout(ANSWER, work).await.map_err(|_| AttachError::Timeout)?
    }

    /// Moves the pointer to a point of the page without pressing, as a hand does over a control
    /// that opens when the pointer is on it. `x` and `y` are in the page's own pixels.
    pub(super) async fn move_to(&mut self, x: f64, y: f64) -> Result<(), AttachError> {
        let asked = self.call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseMoved", "x": x, "y": y, "button": "none", "buttons": 0 }),
        );
        timeout(ANSWER, asked).await.map_err(|_| AttachError::Timeout)?.map(|_| ())
    }

    /// Has the page run `source` before its own scripts, at every load from now on (Liminal's
    /// window, liminal_window.rs).
    pub(super) async fn add_on_new_document(&mut self, source: &str) -> Result<(), AttachError> {
        // Edge accepts the registration without enabling Page but then skips the script.
        let asked = async {
            self.call("Page.enable", json!({})).await?;
            self.call("Page.addScriptToEvaluateOnNewDocument", json!({ "source": source })).await
        };
        timeout(ANSWER, asked).await.map_err(|_| AttachError::Timeout)?.map(|_| ())
    }

    /// Puts the browser window that shows the page `target` into a state: `minimized` or
    /// `normal`. Nothing on the page changes.
    pub(super) async fn window_state(
        &mut self,
        target: &str,
        state: &str,
    ) -> Result<(), AttachError> {
        let work = async {
            let found =
                self.call("Browser.getWindowForTarget", json!({ "targetId": target })).await?;
            let id = found
                .get("windowId")
                .and_then(Value::as_u64)
                .ok_or_else(|| protocol("the window has no id"))?;
            self.call(
                "Browser.setWindowBounds",
                json!({ "windowId": id, "bounds": { "windowState": state } }),
            )
            .await
            .map(|_| ())
        };
        timeout(ANSWER, work).await.map_err(|_| AttachError::Timeout)?
    }

    /// Loads the page again.
    pub(super) async fn reload(&mut self) -> Result<(), AttachError> {
        let asked = self.call("Page.reload", json!({}));
        timeout(ANSWER, asked).await.map_err(|_| AttachError::Timeout)?.map(|_| ())
    }

    /// Verify the browser that actually approved the connection before opening a tab.
    pub(super) async fn chrome_major(&mut self) -> Result<u32, AttachError> {
        let info = self.call("Browser.getVersion", json!({})).await?;
        info["product"]
            .as_str()
            .and_then(|product| product.strip_prefix("Chrome/"))
            .and_then(|version| version.split_once('.'))
            .and_then(|(major, _)| major.parse().ok())
            .ok_or_else(|| protocol("unknown Chrome version"))
    }

    /// Attach to a new blank tab without enumerating any existing targets.
    pub(super) async fn new_tab(&mut self) -> Result<(), AttachError> {
        let tab = self.call("Target.createTarget", json!({"url":"about:blank"})).await?;
        let target = tab["targetId"].as_str().ok_or_else(|| protocol("no tab"))?;
        let attached =
            self.call("Target.attachToTarget", json!({"targetId":target,"flatten":true})).await?;
        self.session =
            Some(attached["sessionId"].as_str().ok_or_else(|| protocol("no session"))?.to_owned());
        Ok(())
    }

    pub(super) async fn navigate(&mut self, url: &str) -> Result<(), AttachError> {
        self.call("Page.navigate", json!({"url":url})).await.map(|_| ())
    }

    /// A closed tab, a new document or revoked approval ends the session.
    /// Wait before reading so a timer cannot interrupt a partial frame.
    pub(super) async fn wait_tab(&mut self, delay: Duration) -> Result<(), AttachError> {
        let deadline = tokio::time::Instant::now() + delay;
        loop {
            let mut byte = [0u8; 1];
            match tokio::time::timeout_at(deadline, self.stream.peek(&mut byte)).await {
                Err(_) => return Ok(()),
                Ok(Err(_) | Ok(0)) => return Err(AttachError::Closed),
                Ok(Ok(_)) => {}
            }
            let raw = timeout(ANSWER, self.receive()).await.map_err(|_| AttachError::Timeout)??;
            let event: Value = serde_json::from_slice(&raw).map_err(|_| protocol("bad event"))?;
            match event["method"].as_str() {
                Some(
                    "Target.detachedFromTarget" | "Inspector.detached" | "Inspector.targetCrashed",
                ) => return Err(AttachError::Closed),
                Some("Page.frameNavigated") if event["params"]["frame"]["parentId"].is_null() => {
                    return Err(AttachError::Closed);
                }
                _ => {}
            }
        }
    }

    /// One request of the protocol and its result.
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, AttachError> {
        self.asked += 1;
        let id = self.asked;
        let mut request = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = &self.session {
            request["sessionId"] = json!(session);
        }
        self.send(0x1, request.to_string().as_bytes()).await?;
        loop {
            let raw = self.receive().await?;
            let answer: Value =
                serde_json::from_slice(&raw).map_err(|_| protocol("a message is not JSON"))?;
            if answer.get("id").and_then(Value::as_u64) != Some(id)
                || answer["sessionId"].as_str() != self.session.as_deref()
            {
                continue;
            }
            if let Some(error) = answer.get("error") {
                let text = error.get("message").and_then(Value::as_str).unwrap_or("refused");
                return Err(AttachError::Protocol(text.to_owned()));
            }
            let result = answer.get("result").ok_or_else(|| protocol("no result"))?;
            if let Some(thrown) = result.get("exceptionDetails") {
                let text = thrown
                    .pointer("/exception/description")
                    .or_else(|| thrown.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or("an exception");
                return Err(AttachError::Page(text.chars().take(300).collect()));
            }
            return Ok(result.clone());
        }
    }

    /// Evaluates an expression in the page and waits for what it resolves to, as JSON.
    pub(super) async fn evaluate(
        &mut self,
        expression: &str,
        patience: Duration,
    ) -> Result<Value, AttachError> {
        let params = json!({
            "expression": expression,
            "awaitPromise": true,
            "returnByValue": true,
            "userGesture": self.session.is_none(),
        });
        let work = async {
            let result = self.call("Runtime.evaluate", params).await?;
            Ok(result.pointer("/result/value").cloned().unwrap_or(Value::Null))
        };
        timeout(patience, work).await.map_err(|_| AttachError::Timeout)?
    }

    /// The properties of an object the page holds, by the handle the protocol gave for it.
    async fn properties(&mut self, object: &str) -> Result<Value, AttachError> {
        self.call("Runtime.getProperties", json!({ "objectId": object, "ownProperties": true }))
            .await
    }

    /// Shows the page the variables one of its own functions closes over, and lets it keep one.
    ///
    /// `anchor` is an expression that resolves to a function of the page. `pick` is the text of
    /// a function that is called once for every object among the variables of the scopes that
    /// function was made in, with the object as `this`, and returns a number: more than 0 when
    /// it kept the object. The scopes are gone through from the outermost in, and the first
    /// object kept ends it. Returns what `pick` returned for it, or `None` when it kept none.
    ///
    /// Nothing of those variables comes back over the port but their names and kinds, which
    /// the protocol lists: the objects stay in the page, and `pick` is the page's side of it.
    /// The handles the protocol made are let go at the end.
    pub(super) async fn hand_over(
        &mut self,
        anchor: &str,
        pick: &str,
        patience: Duration,
    ) -> Result<Option<u64>, AttachError> {
        const GROUP: &str = "orca-hand-over";
        /// Most scopes and most variables of one scope that are gone through.
        const MOST_SCOPES: usize = 8;
        const MOST_VARIABLES: usize = 400;
        let work = async {
            let held = self
                .call(
                    "Runtime.evaluate",
                    json!({ "expression": anchor, "awaitPromise": true, "objectGroup": GROUP }),
                )
                .await?;
            let function = held
                .pointer("/result/objectId")
                .and_then(Value::as_str)
                .filter(|_| {
                    held.pointer("/result/type").and_then(Value::as_str) == Some("function")
                })
                .map(str::to_owned);
            let mut kept = None;
            if let Some(function) = function {
                let own = self.properties(&function).await?;
                let scopes = own
                    .get("internalProperties")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .find(|one| one.get("name").and_then(Value::as_str) == Some("[[Scopes]]"))
                    .and_then(|one| one.pointer("/value/objectId"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let scopes = match scopes {
                    Some(scopes) => self.properties(&scopes).await?,
                    None => Value::Null,
                };
                let closures: Vec<String> = scopes
                    .get("result")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|scope| {
                        scope
                            .pointer("/value/description")
                            .and_then(Value::as_str)
                            .is_some_and(|kind| kind.starts_with("Closure"))
                    })
                    .filter_map(|scope| scope.pointer("/value/objectId").and_then(Value::as_str))
                    .map(str::to_owned)
                    .collect();
                'scopes: for scope in closures.iter().rev().take(MOST_SCOPES) {
                    let variables = self.properties(scope).await?;
                    let objects: Vec<String> = variables
                        .get("result")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter(|one| {
                            one.pointer("/value/type").and_then(Value::as_str) == Some("object")
                        })
                        .filter_map(|one| one.pointer("/value/objectId").and_then(Value::as_str))
                        .map(str::to_owned)
                        .take(MOST_VARIABLES)
                        .collect();
                    for object in objects {
                        let answer = self
                            .call(
                                "Runtime.callFunctionOn",
                                json!({
                                    "objectId": object,
                                    "functionDeclaration": pick,
                                    "awaitPromise": true,
                                    "returnByValue": true,
                                }),
                            )
                            .await?;
                        let count = answer.pointer("/result/value").and_then(Value::as_u64);
                        if let Some(count) = count.filter(|count| *count > 0) {
                            kept = Some(count);
                            break 'scopes;
                        }
                    }
                }
            }
            let _ = self.call("Runtime.releaseObjectGroup", json!({ "objectGroup": GROUP })).await;
            Ok(kept)
        };
        timeout(patience, work).await.map_err(|_| AttachError::Timeout)?
    }
}

#[cfg(test)]
mod unanswered_tests {
    use super::AttachError;

    #[test]
    fn a_page_that_is_not_there_yet_has_not_answered() {
        assert!(AttachError::Closed.unanswered());
        assert!(AttachError::Timeout.unanswered());
        assert!(AttachError::Page("TypeError".into()).unanswered());
        assert!(AttachError::Refused("the services of the app were not found".into()).unanswered());
        assert!(AttachError::Refused("TIDAL did not answer the search".into()).unanswered());
    }

    #[test]
    fn a_shape_this_version_does_not_know_is_an_answer() {
        let shape = "the search answer has a shape this version of Orca does not know";
        assert!(!AttachError::Refused(shape.into()).unanswered());
        assert!(!AttachError::Refused("a question this script does not know".into()).unanswered());
        assert!(!AttachError::Protocol("no result".into()).unanswered());
    }
}

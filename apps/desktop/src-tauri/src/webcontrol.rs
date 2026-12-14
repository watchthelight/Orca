// <wtl> project: orca | file: apps/desktop/src-tauri/src/webcontrol.rs | author: watchthelight </wtl>
//! Web Control: a small server on the home network that lets a phone drive the Pod, opened by
//! scanning a QR code (docs/decisions/0016-web-control-from-a-phone.md).
//!
//! It is off until the host turns it on. While on, it listens on the host's local network address
//! on an ephemeral port and serves one embedded page and a small API. Every API request must carry
//! the pairing token, which is made fresh each time it is turned on and travels in the QR as a URL
//! fragment, so it never reaches the server in a request line or a log. The API accepts only a
//! fixed list of the player and queue controls; it serves no files and reaches nothing else.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::{Duration, sleep, timeout};

use crate::accounts::Accounts;
use crate::players::Player;
use crate::pod::Pods;
use orca_catalog::ShelfKind;
use orca_engine::Command;
use orca_protocol::{ItemId, Place, ProviderKind, RepeatMode, Track};

/// The longest search text accepted from the phone.
const MAX_QUERY: usize = 200;

/// The longest request head (request line and headers) that is read.
const MAX_HEAD: usize = 16 * 1024;
/// The longest request body that is read.
const MAX_BODY: usize = 64 * 1024;
/// How long one request has to arrive in full.
const REQUEST_PATIENCE: Duration = Duration::from_secs(5);

/// Web Control's state: the running server, when it is on.
#[derive(Default)]
pub struct WebControl {
    slot: Mutex<Option<Live>>,
}

struct Live {
    token: String,
    url: String,
    server: JoinHandle<()>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// The Orca relay the "any network" mode reaches the host through.
const RELAY_BASE: &str = "https://api.orca.watchthelight.org";

/// Which network Web Control is reached over.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// A server on the home network, same Wi-Fi only (docs/decisions/0016).
    #[default]
    Local,
    /// Through Orca's relay, so a phone on any network can reach it (docs/decisions/0017).
    Relay,
}

/// What the interface is told when Web Control is turned on: the address to put in the QR and the
/// token, so the page can be opened on a phone.
#[derive(Debug, Clone, Serialize)]
pub struct Opened {
    /// The full URL for the QR, with the token in its fragment.
    pub url: String,
    /// The token on its own, in case the interface wants to show it.
    pub token: String,
}

impl WebControl {
    pub fn new() -> Self {
        Self::default()
    }

    /// Turns Web Control on: binds the listener on the home network, makes a fresh token, and
    /// starts serving. Turning it on again replaces the old listener and token.
    pub async fn start(&self, app: AppHandle, mode: Mode) -> Result<Opened, String> {
        let (token, url, server) = match mode {
            Mode::Local => start_local(app).await?,
            Mode::Relay => start_relay(app).await?,
        };
        let opened = Opened { url: url.clone(), token: token.clone() };
        let mut slot = self.slot.lock().await;
        *slot = Some(Live { token, url, server });
        Ok(opened)
    }

    /// Turns Web Control off: the listener stops and the token stops working.
    pub async fn stop(&self) {
        self.slot.lock().await.take();
    }

    /// What is being served now, if Web Control is on.
    pub async fn opened(&self) -> Option<Opened> {
        self.slot
            .lock()
            .await
            .as_ref()
            .map(|live| Opened { url: live.url.clone(), token: live.token.clone() })
    }
}

/// Starts the home-network server: binds on the local address and serves. Returns the token, the
/// URL for the QR, and the task to stop it.
async fn start_local(app: AppHandle) -> Result<(String, String, JoinHandle<()>), String> {
    let ip = lan_ipv4().ok_or("this computer is not on a home network")?;
    let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(ip), 0))
        .await
        .map_err(|e| format!("could not open a local listener: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = fresh_token();
    let url = format!("http://{ip}:{port}/#t={token}");
    let server = {
        let token = token.clone();
        tokio::spawn(serve(listener, token, app))
    };
    Ok((token, url, server))
}

/// Starts the "any network" mode: opens a room on the relay and holds a long-poll to it. Returns
/// the token, the relay URL for the QR, and the task to stop it (docs/decisions/0017).
async fn start_relay(app: AppHandle) -> Result<(String, String, JoinHandle<()>), String> {
    let client = relay_client()?;
    let (room, host_key, token) = open_room(&client).await?;
    let url = format!("{RELAY_BASE}/control/{room}/#t={token}");
    let server = tokio::spawn(run_relay(app, client, room, host_key));
    Ok((token, url, server))
}

/// A client for the relay, with its own crypto provider and a long read timeout for the host's
/// long-poll.
fn relay_client() -> Result<reqwest::Client, String> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // The ring provider has no post-quantum groups, which is why rustls marks it deprecated. It
        // is chosen on purpose, to match the rest of Orca and to build without a C compiler.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(35))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|e| format!("could not make a relay client: {e}"))
}

/// Opens a room on the relay and returns its id, the host key, and the phone token.
async fn open_room(client: &reqwest::Client) -> Result<(String, String, String), String> {
    let res = client
        .post(format!("{RELAY_BASE}/v1/control/open"))
        .send()
        .await
        .map_err(|_| "could not reach the relay".to_string())?;
    if !res.status().is_success() {
        return Err("the relay would not open a room".into());
    }
    let value: Value = res.json().await.map_err(|_| "the relay gave a bad answer".to_string())?;
    let field = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    match (field("room"), field("hostKey"), field("token")) {
        (Some(room), Some(host_key), Some(token)) => Ok((room, host_key, token)),
        _ => Err("the relay gave a bad answer".into()),
    }
}

/// Holds the long-poll to the room: takes each request the phone makes, runs it, and sends the
/// answer back. Ends when the task is aborted (on stop or drop).
async fn run_relay(app: AppHandle, client: reqwest::Client, room: String, host_key: String) {
    let pull = format!("{RELAY_BASE}/v1/control/{room}/pull");
    let reply = format!("{RELAY_BASE}/v1/control/{room}/reply");
    loop {
        let answer = client.post(&pull).header("x-orca-host-key", &host_key).send().await;
        let call = match answer {
            Ok(res) if res.status().as_u16() == 204 => continue,
            Ok(res) if res.status().is_success() => res.json::<Value>().await.ok(),
            _ => {
                // The relay could not be reached or refused; wait before trying again.
                sleep(Duration::from_secs(2)).await;
                None
            }
        };
        let Some(call) = call.as_ref().and_then(|v| v.get("call")) else {
            continue;
        };
        let id = call.get("id").cloned().unwrap_or(Value::Null);
        let kind = call.get("kind").and_then(Value::as_str).unwrap_or("");
        let payload = call.get("payload").cloned().unwrap_or(Value::Null);
        let result = match kind {
            "state" => state_value(&app).await,
            "command" => command_value(&app, &payload).await,
            "search" => {
                search_value(&app, payload.get("q").and_then(Value::as_str).unwrap_or("")).await
            }
            "library" => library_value(&app).await,
            "shelf" => {
                shelf_value(
                    &app,
                    payload.get("kind").and_then(Value::as_str).unwrap_or(""),
                    payload.get("id").and_then(Value::as_str).unwrap_or(""),
                )
                .await
            }
            _ => serde_json::json!({ "error": "unknown" }),
        };
        let _ = client
            .post(&reply)
            .header("x-orca-host-key", &host_key)
            .json(&serde_json::json!({ "id": id, "result": result }))
            .send()
            .await;
    }
}

/// The accept loop. It ends when the task is aborted (on stop or drop).
async fn serve(listener: TcpListener, token: String, app: AppHandle) {
    let token = Arc::new(token);
    loop {
        let Ok((sock, _peer)) = listener.accept().await else {
            continue;
        };
        let token = Arc::clone(&token);
        let app = app.clone();
        tokio::spawn(async move {
            let _ = timeout(REQUEST_PATIENCE, handle(sock, &token, &app)).await;
        });
    }
}

/// Reads one request and writes one response. One request per connection; it is then closed.
async fn handle(mut sock: TcpStream, token: &str, app: &AppHandle) -> std::io::Result<()> {
    let Some((head, body)) = read_request(&mut sock).await? else {
        return respond(&mut sock, 400, "text/plain", b"bad request").await;
    };
    let (method, raw_path, headers) = parse_head(&head);
    let path = raw_path.split(['?', '#']).next().unwrap_or("");

    // The page carries the token in its fragment, which is not sent, so the page itself is open.
    if method == "GET" && (path == "/" || path == "/index.html") {
        return respond(&mut sock, 200, "text/html; charset=utf-8", PAGE.as_bytes()).await;
    }

    // Everything else needs the token.
    let given = header(&headers, "x-orca-token").unwrap_or("");
    if !constant_time_eq(given.as_bytes(), token.as_bytes()) {
        return respond(&mut sock, 401, "application/json", br#"{"ok":false,"why":"token"}"#).await;
    }

    if method == "GET" && path == "/state" {
        let view = app.state::<Pods>().view().await;
        let json = serde_json::to_vec(&view).unwrap_or_else(|_| b"null".to_vec());
        return respond(&mut sock, 200, "application/json", &json).await;
    }

    if method == "GET" && path == "/search" {
        return search(&mut sock, &raw_path, app).await;
    }

    if method == "GET" && path == "/library" {
        let out = library_value(app).await;
        let bytes = serde_json::to_vec(&out).unwrap_or_default();
        return respond(&mut sock, 200, "application/json", &bytes).await;
    }

    if method == "GET" && path == "/shelf" {
        let kind = query_param(&raw_path, "kind").unwrap_or_default();
        let id = query_param(&raw_path, "id").unwrap_or_default();
        let out = shelf_value(app, &kind, &id).await;
        let bytes = serde_json::to_vec(&out).unwrap_or_default();
        return respond(&mut sock, 200, "application/json", &bytes).await;
    }

    if method == "POST" && path == "/command" {
        return command(&mut sock, &body, app).await;
    }

    respond(&mut sock, 404, "text/plain", b"not found").await
}

/// Maps the request body to one of the allowed commands and runs it.
async fn command(sock: &mut TcpStream, body: &[u8], app: &AppHandle) -> std::io::Result<()> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return respond(sock, 400, "application/json", br#"{"ok":false,"why":"body"}"#).await;
    };
    let out = command_value(app, &value).await;
    let bytes = serde_json::to_vec(&out).unwrap_or_default();
    respond(sock, 200, "application/json", &bytes).await
}

/// Maps a request to one of the allowed commands and runs it. Returns `{ok:true}` or
/// `{ok:false, why}`. Shared by the home-network server and the relay (docs/decisions/0017).
async fn command_value(app: &AppHandle, value: &Value) -> Value {
    let which = value.get("do").and_then(Value::as_str).unwrap_or("");
    let command = match which {
        "play" => Command::Play,
        "pause" => Command::Pause,
        "next" => Command::Next,
        "previous" => Command::Previous,
        "shuffle" => Command::Shuffle,
        "clear" => Command::Clear,
        "add" => {
            let track = value.get("track").cloned().unwrap_or(Value::Null);
            match serde_json::from_value::<Track>(track) {
                // The engine checks the track before it goes into the queue.
                Ok(track) => Command::Add { tracks: vec![track], place: Place::End },
                Err(_) => return serde_json::json!({"ok": false, "why": "track"}),
            }
        }
        "seek" => match value.get("position_ms").and_then(Value::as_u64) {
            Some(ms) if ms <= u64::from(u32::MAX) => Command::Seek { position_ms: ms as u32 },
            _ => return serde_json::json!({"ok": false, "why": "position"}),
        },
        "jump" => match item_id(value) {
            Some(item) => Command::Jump { item },
            None => return serde_json::json!({"ok": false, "why": "item"}),
        },
        "remove" => match item_id(value) {
            Some(item) => Command::Remove { item },
            None => return serde_json::json!({"ok": false, "why": "item"}),
        },
        "repeat" => match value.get("mode").cloned().and_then(repeat_mode) {
            Some(mode) => Command::Repeat { mode },
            None => return serde_json::json!({"ok": false, "why": "mode"}),
        },
        _ => return serde_json::json!({"ok": false, "why": "unknown"}),
    };
    match app.state::<Pods>().command(command).await {
        Ok(()) => serde_json::json!({"ok": true}),
        Err(_) => serde_json::json!({"ok": false, "why": "refused"}),
    }
}

/// Searches the player's own catalog for the phone. Returns each hit as its title, artists, and
/// the full track to send back with an `add` command. The search runs through the same path the
/// desktop uses (`Pods::search`), so nothing new reaches the provider.
async fn search(sock: &mut TcpStream, raw_path: &str, app: &AppHandle) -> std::io::Result<()> {
    let query = query_param(raw_path, "q").unwrap_or_default();
    let out = search_value(app, &query).await;
    let bytes = serde_json::to_vec(&out).unwrap_or_default();
    respond(sock, 200, "application/json", &bytes).await
}

/// Searches and returns `{hits:[{title, artists, track}]}`. Shared by the home-network server and
/// the relay. The cover is carried where the address is one the rules allow, so an add never fails.
async fn search_value(app: &AppHandle, query: &str) -> Value {
    let query: String = query.chars().take(MAX_QUERY).collect();
    if query.trim().is_empty() {
        return serde_json::json!({ "hits": [] });
    }
    let hits = match app.state::<Pods>().search(&query).await {
        Ok(hits) => hits,
        Err(_) => return serde_json::json!({ "hits": [], "error": true }),
    };
    let out: Vec<Value> = hits
        .into_iter()
        .map(|hit| {
            let mut track = hit.track;
            if track.artwork.is_none()
                && let Some(address) = hit.artwork.filter(|a| allowed_artwork(a))
            {
                track.artwork = Some(address);
            }
            serde_json::json!({
                "title": track.title,
                "artists": track.artists,
                "track": track,
            })
        })
        .collect();
    serde_json::json!({ "hits": out })
}

/// Reads an item id (a UUID string) from the `item` field of a request.
fn item_id(value: &Value) -> Option<ItemId> {
    serde_json::from_value::<ItemId>(value.get("item")?.clone()).ok()
}

/// Reads a repeat mode (off, track, or queue) from a request's `mode` value.
fn repeat_mode(mode: Value) -> Option<RepeatMode> {
    serde_json::from_value::<RepeatMode>(mode).ok()
}

/// The Pod state as a JSON value, shared by both transports.
async fn state_value(app: &AppHandle) -> Value {
    serde_json::to_value(app.state::<Pods>().view().await).unwrap_or(Value::Null)
}

/// The player this side hosts the Pod with, so the library is the host's own. None without a Pod.
async fn host_player(app: &AppHandle) -> Option<Player> {
    let view = app.state::<Pods>().view().await?;
    match view.state.player.provider {
        ProviderKind::Spotify => Some(Player::Spotify),
        ProviderKind::Tidal => Some(Player::Tidal),
        _ => None,
    }
}

/// Maps a hit to the `{title, artists, track}` the phone shows, carrying an allowed cover.
fn hit_value(hit: crate::pod::Hit) -> Value {
    let mut track = hit.track;
    if track.artwork.is_none()
        && let Some(address) = hit.artwork.filter(|a| allowed_artwork(a))
    {
        track.artwork = Some(address);
    }
    serde_json::json!({ "title": track.title, "artists": track.artists, "track": track })
}

/// The host player's library for the phone: the liked songs, then playlists, then saved albums,
/// each as a shelf with its cover. `{signed_in, shelves:[...]}`.
async fn library_value(app: &AppHandle) -> Value {
    let Some(player) = host_player(app).await else {
        return serde_json::json!({ "signed_in": false, "shelves": [] });
    };
    let accounts = app.state::<Accounts>();
    let state = accounts.library_state(player).await;
    if !state.signed_in {
        return serde_json::json!({ "signed_in": false, "shelves": [] });
    }
    let liked_kind = serde_json::to_value(ShelfKind::Liked).unwrap_or(Value::Null);
    let mut shelves = vec![serde_json::json!({
        "kind": liked_kind, "id": "", "name": "Liked Songs",
        "by": null, "count": null, "artwork": null, "editable": false,
    })];
    if let Ok(page) = accounts.playlists(player, None).await {
        shelves.extend(page.items.into_iter().filter_map(|s| serde_json::to_value(s).ok()));
    }
    if let Ok(page) = accounts.albums(player, None).await {
        shelves.extend(page.items.into_iter().filter_map(|s| serde_json::to_value(s).ok()));
    }
    serde_json::json!({ "signed_in": true, "shelves": shelves })
}

/// The tracks of one shelf (a playlist, an album, or the liked songs) for the phone.
async fn shelf_value(app: &AppHandle, kind: &str, id: &str) -> Value {
    let Some(player) = host_player(app).await else {
        return serde_json::json!({ "hits": [] });
    };
    let Ok(kind) = serde_json::from_value::<ShelfKind>(Value::String(kind.to_owned())) else {
        return serde_json::json!({ "hits": [], "error": true });
    };
    let accounts = app.state::<Accounts>();
    match accounts.shelf_tracks(player, kind, id.to_owned(), None).await {
        Ok(page) => {
            let hits: Vec<Value> = page.items.into_iter().map(hit_value).collect();
            serde_json::json!({ "hits": hits })
        }
        Err(_) => serde_json::json!({ "hits": [], "error": true }),
    }
}

/// The value of one query-string field, percent-decoded.
fn query_param(raw_path: &str, name: &str) -> Option<String> {
    let query = raw_path.split('?').nth(1)?.split('#').next().unwrap_or("");
    for pair in query.split('&') {
        if let Some((key, value)) = pair.split_once('=')
            && key == name
        {
            return Some(percent_decode(value));
        }
    }
    None
}

/// Turns `%20` and `+` back into their characters. Anything malformed is left as it is.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = |b: u8| (b as char).to_digit(16);
                match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    (Some(h), Some(l)) => {
                        out.push((h * 16 + l) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether a cover address is one the protocol would accept on a track (https, bounded, plain
/// ASCII), so merging it never makes an add fail.
fn allowed_artwork(address: &str) -> bool {
    address.starts_with("https://")
        && address.len() <= 256
        && address.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\\')
}

/// Reads the request head up to the blank line, then the body named by Content-Length.
async fn read_request(sock: &mut TcpStream) -> std::io::Result<Option<(Vec<u8>, Vec<u8>)>> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        if let Some(pos) = find(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > MAX_HEAD {
            return Ok(None);
        }
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = buf[..head_end].to_vec();
    let want = content_length(&head).unwrap_or(0).min(MAX_BODY);
    let mut body = buf[head_end..].to_vec();
    while body.len() < want {
        let n = sock.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(want);
    Ok(Some((head, body)))
}

/// The method, path, and header lines from the request head.
fn parse_head(head: &[u8]) -> (String, String, Vec<(String, String)>) {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let headers = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    (method, path, headers)
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn content_length(head: &[u8]) -> Option<usize> {
    let (_, _, headers) = parse_head(head);
    header(&headers, "content-length").and_then(|v| v.parse().ok())
}

/// Writes a complete response and closes the connection.
async fn respond(
    sock: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    // A tight policy: no outside resources, nothing framed, nothing cached.
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    sock.write_all(head.as_bytes()).await?;
    sock.write_all(body).await?;
    sock.flush().await?;
    let _ = sock.shutdown().await;
    Ok(())
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// A fresh 256-bit token, as URL-safe text.
fn fresh_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the operating system's randomness");
    data_encoding::BASE64URL_NOPAD.encode(&bytes)
}

/// This computer's address on the home network. Found by asking the operating system which local
/// address it would use to reach a public address; no packet is sent, because UDP connect only
/// sets the socket's route.
fn lan_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// The one page the server serves. It reads the token from its own URL fragment, shows the Pod,
/// and sends the allowed commands. It loads nothing from outside.
const PAGE: &str = include_str!("webcontrol.html");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_matches_only_equal_slices() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn a_token_is_long_and_url_safe() {
        let token = fresh_token();
        assert!(token.len() >= 40);
        assert!(token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_ne!(fresh_token(), token);
    }

    #[test]
    fn a_query_field_is_read_and_decoded() {
        assert_eq!(query_param("/search?q=hello%20world", "q").as_deref(), Some("hello world"));
        assert_eq!(query_param("/search?q=a+b&n=2", "q").as_deref(), Some("a b"));
        assert_eq!(query_param("/search", "q"), None);
        assert_eq!(percent_decode("C418%20-%20Sweden"), "C418 - Sweden");
    }

    #[test]
    fn only_a_plain_https_cover_is_allowed() {
        assert!(allowed_artwork("https://i.scdn.co/image/ab67616d0000b273"));
        assert!(!allowed_artwork("http://i.scdn.co/image/x"));
        assert!(!allowed_artwork("https://evil.example/\"onload"));
    }

    #[test]
    fn the_head_is_parsed() {
        let head =
            b"POST /command HTTP/1.1\r\nHost: x\r\nX-Orca-Token: abc\r\nContent-Length: 2\r\n\r\n";
        let (method, path, headers) = parse_head(head);
        assert_eq!(method, "POST");
        assert_eq!(path, "/command");
        assert_eq!(header(&headers, "x-orca-token"), Some("abc"));
        assert_eq!(content_length(head), Some(2));
    }
}

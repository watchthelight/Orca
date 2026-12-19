// <wtl> project: orca | file: crates/app/src/webcontrol.rs | author: watchthelight </wtl>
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

use crate::app::App;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{Duration, sleep, timeout};

use crate::players::Player;
use orca_catalog::ShelfKind;
use orca_engine::{Command, Refusal};
use orca_protocol::{ItemId, Place, ProviderKind, RejectReason, RepeatMode, Track};

/// The longest search text accepted from the phone.
const MAX_QUERY: usize = 200;

/// The longest request head (request line and headers) that is read.
const MAX_HEAD: usize = 16 * 1024;
/// The longest request body that is read.
const MAX_BODY: usize = 64 * 1024;
/// How long one request has to arrive in full. The work it asks for is not under this limit:
/// a search or a long playlist may take longer, and the page gives up by itself after a while.
const REQUEST_PATIENCE: Duration = Duration::from_secs(5);
/// The longest one request may take in all, so that no connection is held for ever.
const REQUEST_LIMIT: Duration = Duration::from_secs(30);

/// The most a Pod's state may weigh on its way through the relay, in bytes. The relay takes no
/// larger answer (services/reports/src/control.js, MAX_BODY), and a state that it refuses
/// never reaches the phone, which then shows a Pod that stands still.
const RELAY_STATE_LIMIT: usize = 60 * 1024;

/// How many of the phone's requests are worked on at once. A search that takes its time does
/// not hold a pause behind it.
const RELAY_AT_ONCE: usize = 4;

/// Where the page's script carries the nonce of the response it is sent in.
const NONCE_MARK: &str = "__orca_nonce__";

/// Web Control's state: the running server, when it is on.
#[derive(Default)]
pub struct WebControl {
    slot: Mutex<Slot>,
    /// The app's look as the page last told it (`web_control_theme`), handed to the phone with
    /// every state so the phone wears the same sky. Null until the page told one.
    theme: std::sync::Mutex<Value>,
}

impl std::fmt::Debug for WebControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebControl").finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Slot {
    turn: u64,
    live: Option<Live>,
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

    /// Keeps the app's look for the phone, as `theme_of` cleans it. Something that is not a
    /// theme is dropped and the last good one stays.
    pub fn set_theme(&self, theme: &Value) {
        if let Some(clean) = theme_of(theme) {
            *self.theme.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = clean;
        }
    }

    fn theme(&self) -> Value {
        self.theme.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Turns Web Control on: binds the listener on the home network, makes a fresh token, and
    /// starts serving. Turning it on again replaces the old listener and token.
    pub async fn start(&self, app: App, mode: Mode) -> Result<Opened, String> {
        let turn = self.begin().await;
        if !app.in_pod() {
            return Err("Pod ended".into());
        }
        let (token, url, server) = match mode {
            Mode::Local => start_local(app).await?,
            Mode::Relay => start_relay(app).await?,
        };
        self.finish(turn, Live { token, url, server }).await
    }

    // Opening the relay can outlast a stop or a replacement. Never hold the
    // lock across the network call, so Stop can retire that request at once.
    async fn begin(&self) -> u64 {
        let mut slot = self.slot.lock().await;
        slot.turn += 1;
        slot.turn
    }

    async fn finish(&self, turn: u64, live: Live) -> Result<Opened, String> {
        let mut slot = self.slot.lock().await;
        if turn != slot.turn {
            return Err("Web Control stopped".into());
        }
        let opened = Opened { url: live.url.clone(), token: live.token.clone() };
        slot.live = Some(live);
        Ok(opened)
    }

    /// Turns Web Control off: the listener stops and the token stops working.
    pub async fn stop(&self) {
        let mut slot = self.slot.lock().await;
        slot.turn += 1;
        slot.live = None;
    }

    /// What is being served now, if Web Control is on.
    pub async fn opened(&self) -> Option<Opened> {
        self.slot
            .lock()
            .await
            .live
            .as_ref()
            .map(|live| Opened { url: live.url.clone(), token: live.token.clone() })
    }
}

/// Starts the home-network server: binds on the local address and serves. Returns the token, the
/// URL for the QR, and the task to stop it.
async fn start_local(app: App) -> Result<(String, String, JoinHandle<()>), String> {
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
async fn start_relay(app: App) -> Result<(String, String, JoinHandle<()>), String> {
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
async fn run_relay(app: App, client: reqwest::Client, room: String, host_key: String) {
    let pull = format!("{RELAY_BASE}/v1/control/{room}/pull");
    let reply = format!("{RELAY_BASE}/v1/control/{room}/reply");
    let turns = Arc::new(Semaphore::new(RELAY_AT_ONCE));
    let mut requests = JoinSet::new();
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
        let kind = call.get("kind").and_then(Value::as_str).unwrap_or("").to_owned();
        let payload = call.get("payload").cloned().unwrap_or(Value::Null);
        // Each request is answered by itself, a few at a time. One after the other, a search
        // that took seconds held every play and pause behind it until the relay gave them up.
        let Ok(turn) = Arc::clone(&turns).acquire_owned().await else {
            return;
        };
        let (app, client, reply, host_key) =
            (app.clone(), client.clone(), reply.clone(), host_key.clone());
        while requests.try_join_next().is_some() {}
        requests.spawn(async move {
            let result = relay_value(&app, &kind, &payload).await;
            let _ = client
                .post(&reply)
                .header("x-orca-host-key", &host_key)
                .json(&serde_json::json!({ "id": id, "result": result }))
                .send()
                .await;
            drop(turn);
        });
    }
}

/// The answer to one request that came through the relay.
async fn relay_value(app: &App, kind: &str, payload: &Value) -> Value {
    let text = |name: &str| payload.get(name).and_then(Value::as_str).unwrap_or("");
    match kind {
        "state" => state_value(app, RELAY_STATE_LIMIT).await,
        "command" => command_value(app, payload).await,
        "search" => search_value(app, text("q")).await,
        "library" => library_value(app).await,
        "shelf" => {
            let from = payload.get("from").and_then(Value::as_str).map(str::to_owned);
            shelf_value(app, text("kind"), text("id"), from).await
        }
        _ => serde_json::json!({ "error": "unknown" }),
    }
}

/// The accept loop. It ends when the task is aborted (on stop or drop).
async fn serve(listener: TcpListener, token: String, app: App) {
    let token = Arc::new(token);
    // Dropping the listener task cancels its remaining requests too.
    let mut requests = JoinSet::new();
    loop {
        let Ok((sock, _peer)) = listener.accept().await else {
            continue;
        };
        let token = Arc::clone(&token);
        let app = app.clone();
        while requests.try_join_next().is_some() {}
        requests.spawn(async move {
            let _ = timeout(REQUEST_LIMIT, handle(sock, &token, &app)).await;
        });
    }
}

/// Reads one request and writes one response. One request per connection; it is then closed.
async fn handle(mut sock: TcpStream, token: &str, app: &App) -> std::io::Result<()> {
    // Only the reading is short of patience. Under one limit for the whole request, a search
    // that took longer than that was cut off without an answer.
    let Ok(read) = timeout(REQUEST_PATIENCE, read_request(&mut sock)).await else {
        return Ok(());
    };
    let Some((head, body)) = read? else {
        return respond(&mut sock, 400, "text/plain", b"bad request").await;
    };
    let (method, raw_path, headers) = parse_head(&head);
    let path = raw_path.split(['?', '#']).next().unwrap_or("");

    // The page carries the token in its fragment, which is not sent, so the page itself is open.
    if method == "GET" && (path == "/" || path == "/index.html") {
        let nonce = fresh_nonce();
        let page = page_with(&nonce);
        let policy = page_policy(&nonce);
        return respond_with(&mut sock, 200, "text/html; charset=utf-8", page.as_bytes(), &policy)
            .await;
    }

    // Everything else needs the token.
    let given = header(&headers, "x-orca-token").unwrap_or("");
    if !constant_time_eq(given.as_bytes(), token.as_bytes()) {
        return respond(&mut sock, 401, "application/json", br#"{"ok":false,"why":"token"}"#).await;
    }

    if method == "GET" && path == "/state" {
        let state = state_value(app, usize::MAX).await;
        let json = serde_json::to_vec(&state).unwrap_or_else(|_| b"null".to_vec());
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
        let from = query_param(&raw_path, "from").filter(|from| !from.is_empty());
        let out = shelf_value(app, &kind, &id, from).await;
        let bytes = serde_json::to_vec(&out).unwrap_or_default();
        return respond(&mut sock, 200, "application/json", &bytes).await;
    }

    if method == "POST" && path == "/command" {
        return command(&mut sock, &body, app).await;
    }

    respond(&mut sock, 404, "text/plain", b"not found").await
}

/// Maps the request body to one of the allowed commands and runs it.
async fn command(sock: &mut TcpStream, body: &[u8], app: &App) -> std::io::Result<()> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return respond(sock, 400, "application/json", br#"{"ok":false,"why":"body"}"#).await;
    };
    let out = command_value(app, &value).await;
    let bytes = serde_json::to_vec(&out).unwrap_or_default();
    respond(sock, 200, "application/json", &bytes).await
}

/// Maps a request to one of the allowed commands and runs it. Returns `{ok:true}` or
/// `{ok:false, why}`. Shared by the home-network server and the relay (docs/decisions/0017).
async fn command_value(app: &App, value: &Value) -> Value {
    let which = value.get("do").and_then(Value::as_str).unwrap_or("");
    let command = match which {
        "play" => Command::Play,
        "pause" => Command::Pause,
        "next" => Command::Next,
        "previous" => Command::Previous,
        "shuffle" => Command::Shuffle,
        "balance" => Command::Balance,
        "clear" => Command::Clear,
        "add" => {
            let track = value.get("track").cloned().unwrap_or(Value::Null);
            match serde_json::from_value::<Track>(track) {
                // The engine checks the track before it goes into the queue.
                Ok(track) => Command::Add { tracks: vec![track], place: Place::End, note: None },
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
        "react" => {
            let reaction = value.get("reaction").cloned().map(serde_json::from_value);
            let on = value.get("on").and_then(Value::as_bool);
            match (item_id(value), reaction, on) {
                (Some(item), Some(Ok(reaction)), Some(on)) => Command::React { item, reaction, on },
                _ => return serde_json::json!({"ok": false, "why": "reaction"}),
            }
        }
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
    match app.pods().command(command).await {
        Ok(()) => serde_json::json!({"ok": true}),
        Err(refusal) => serde_json::json!({"ok": false, "why": why_of(&refusal)}),
    }
}

/// Why the Pod did not do it, as the one word the page has a sentence for. "refused" is every
/// reason it has no sentence of its own for.
fn why_of(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::Over => "no_pod",
        Refusal::NoItem
        | Refusal::Rejected { reason: RejectReason::Gone | RejectReason::AnchorGone } => "item",
        Refusal::Rejected { reason: RejectReason::Full } => "full",
        Refusal::Rejected { reason: RejectReason::NotAllowed } => "not_allowed",
        _ => "refused",
    }
}

/// Searches the player's own catalog for the phone. Returns each hit as its title, artists, and
/// the full track to send back with an `add` command. The search runs through the same path the
/// desktop uses (`Pods::search`), so nothing new reaches the provider.
async fn search(sock: &mut TcpStream, raw_path: &str, app: &App) -> std::io::Result<()> {
    let query = query_param(raw_path, "q").unwrap_or_default();
    let out = search_value(app, &query).await;
    let bytes = serde_json::to_vec(&out).unwrap_or_default();
    respond(sock, 200, "application/json", &bytes).await
}

/// Searches and returns `{hits:[{title, artists, track}]}`. Shared by the home-network server and
/// the relay. The cover is carried where the address is one the rules allow, so an add never fails.
async fn search_value(app: &App, query: &str) -> Value {
    let query: String = query.chars().take(MAX_QUERY).collect();
    if query.trim().is_empty() {
        return serde_json::json!({ "hits": [] });
    }
    let hits = match app.pods().search(&query).await {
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

/// The Pod's state for the phone, shared by both transports, of at most `limit` bytes.
async fn state_value(app: &App, limit: usize) -> Value {
    let view = serde_json::to_value(app.pods().view().await).unwrap_or(Value::Null);
    let mut state = phone_state(&view, limit);
    if let Some(fields) = state.as_object_mut() {
        fields.insert("theme".into(), app.webcontrol().theme());
    }
    state
}

/// The app's look, with only what the phone's page reads and only colours in it: the mode
/// (`sunrise`, `sky` or `cover`), whether the ink is pale, the six colours of the sky, the
/// ground under a cover, and the foreground, rule and solid colours. A colour is a short CSS
/// colour (`#hex`, `rgb(...)`, `oklab(...)` and the like) and nothing else.
fn theme_of(theme: &Value) -> Option<Value> {
    let colour = |value: &Value| -> Option<String> {
        let text = value.as_str()?.trim();
        let plain = text.len() <= 64
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b" #(),./%-".contains(&b));
        // Only the forms a computed colour takes: never `url(...)` or anything else that fetches.
        let lower = text.to_ascii_lowercase();
        let shaped =
            ["#", "rgb(", "rgba(", "hsl(", "hsla(", "oklab(", "oklch(", "lab(", "lch(", "color("]
                .iter()
                .any(|start| lower.starts_with(start));
        (plain && shaped).then(|| text.to_owned())
    };
    let mode = match theme["mode"].as_str()? {
        "sunrise" => "sunrise",
        "sky" => "sky",
        "cover" => "cover",
        _ => return None,
    };
    let stops: Vec<String> =
        theme["stops"].as_array()?.iter().map(colour).collect::<Option<_>>()?;
    if stops.len() != 6 {
        return None;
    }
    let mut out =
        serde_json::json!({ "mode": mode, "dark": theme["dark"].as_bool()?, "stops": stops });
    for name in ["ground", "fg", "fgSoft", "rule", "ruleSoft", "solid", "onSolid"] {
        out[name] = Value::String(colour(&theme[name])?);
    }
    Some(out)
}

/// What the phone's page reads of a Pod, and nothing else: the track that plays, the tracks to
/// come, the repeat mode, whether it plays and where. The view of the interface also carries
/// what was played, everybody's picture and the rest of the Pod, and with a long queue that
/// was more than the relay takes.
///
/// `queue.upcoming_total` counts every track to come. When all of them do not fit in `limit`
/// bytes, `queue.upcoming` holds the first ones that do, so the page can say that it shows a
/// part and how much of it.
fn phone_state(view: &Value, limit: usize) -> Value {
    if view.is_null() {
        return Value::Null;
    }
    let item = |item: &Value| -> Value {
        let track = &item["track"];
        serde_json::json!({
            "id": item["id"],
            "track": {
                "title": track["title"],
                "artists": track["artists"],
                "artwork": track["artwork"],
                "duration_ms": track["duration_ms"],
            },
        })
    };
    let queue = &view["queue"];
    let upcoming: Vec<Value> = queue["upcoming"]
        .as_array()
        .map(|rows| rows.iter().map(item).collect())
        .unwrap_or_default();
    let current = if queue["current"].is_null() {
        Value::Null
    } else {
        // The playing track also carries its note and its reactions (Orca 2.1).
        let mut now = item(&queue["current"]);
        now["note"] = queue["current"]["note"].clone();
        now["reactions"] = queue["current"]["reactions"].clone();
        now["added_by"] = queue["current"]["added_by"].clone();
        now
    };
    // Names by seat, for the note's "From ...".
    let names: Vec<Value> = [&view["host"]]
        .into_iter()
        .chain(view["guests"].as_array().into_iter().flatten())
        .filter(|p| !p.is_null())
        .map(|p| serde_json::json!({ "id": p["id"], "name": p["name"] }))
        .collect();
    // What this side may do in the Pod. The phone is the remote of whoever runs this copy of
    // Orca: a host may do everything, a guest what the host's two locks leave.
    let host = view["role"] == "host";
    let allowed = |what: &str| host || view["permissions"][what].as_bool().unwrap_or(true);
    let may = serde_json::json!({ "queue": allowed("queue"), "playback": allowed("playback") });
    let balance = balance_of(view);
    let state = |rows: &[Value]| -> Value {
        serde_json::json!({
            "may": may,
            "balance": balance,
            "you": view["you"],
            "react": view["reactions"].as_bool().unwrap_or(false),
            "names": names,
            "position_ms": view["position_ms"],
            "playback": { "timeline": { "state": view["playback"]["timeline"]["state"] } },
            "queue": {
                "repeat": queue["repeat"],
                "current": current,
                "upcoming": rows,
                "upcoming_total": upcoming.len(),
            },
        })
    };
    let weight = |rows: &[Value]| serde_json::to_vec(&state(rows)).map_or(usize::MAX, |b| b.len());
    if weight(&upcoming) <= limit {
        return state(&upcoming);
    }
    // The most rows that fit: fewer rows weigh less, so the limit is found by halving.
    let (mut fits, mut too_many) = (0, upcoming.len());
    while too_many - fits > 1 {
        let middle = fits + (too_many - fits) / 2;
        if weight(&upcoming[..middle]) <= limit { fits = middle } else { too_many = middle }
    }
    state(&upcoming[..fits])
}

/// What the Balance button of the phone page does now, as one word: "yes", or why not
/// ("old_host", "nothing", "one_person", "balanced"). The same reasons the Pod screen gives
/// (`standing::balance_off`), read from the same order (`orca_balance`). The locks are the
/// page's own (`may`).
fn balance_of(view: &Value) -> &'static str {
    if view["can_balance"].as_bool() != Some(true) {
        return "old_host";
    }
    let rows: Vec<(usize, u64)> = view["queue"]["upcoming"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .enumerate()
                .map(|(at, row)| (at, row["added_by"].as_u64().unwrap_or(u64::MAX)))
                .collect()
        })
        .unwrap_or_default();
    if rows.len() < 2 {
        "nothing"
    } else if orca_balance::people(&rows) < 2 {
        "one_person"
    } else if orca_balance::is_balanced(&rows) {
        "balanced"
    } else {
        "yes"
    }
}

/// The player this side hosts the Pod with, so the library is the host's own. None without a Pod.
async fn host_player(app: &App) -> Option<Player> {
    let view = app.pods().view().await?;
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
async fn library_value(app: &App) -> Value {
    let Some(player) = host_player(app).await else {
        return serde_json::json!({ "signed_in": false, "shelves": [] });
    };
    let accounts = app.sign_ins();
    let state = accounts.library_state(player).await;
    if !state.signed_in {
        return serde_json::json!({ "signed_in": false, "shelves": [] });
    }
    let liked_kind = serde_json::to_value(ShelfKind::Liked).unwrap_or(Value::Null);
    let mut shelves = vec![serde_json::json!({
        "kind": liked_kind, "id": "", "name": "Liked Songs",
        "by": null, "count": null, "artwork": null, "editable": false,
    })];
    // What the page cannot see by itself: a list that did not load, and lists beyond the
    // first page. Without these two words it showed a part as if it were the whole library.
    let (mut failed, mut more) = (false, false);
    for page in [accounts.playlists(player, None).await, accounts.albums(player, None).await] {
        match page {
            Ok(page) => {
                more |= page.next.is_some();
                shelves.extend(page.items.into_iter().filter_map(|s| serde_json::to_value(s).ok()));
            }
            Err(_) => failed = true,
        }
    }
    serde_json::json!({ "signed_in": true, "shelves": shelves, "failed": failed, "more": more })
}

/// The tracks of one shelf (a playlist, an album, or the liked songs) for the phone, a page at
/// a time: `from` is the `next` of the page before, and `next` is null on the last one.
async fn shelf_value(app: &App, kind: &str, id: &str, from: Option<String>) -> Value {
    let Some(player) = host_player(app).await else {
        return serde_json::json!({ "hits": [] });
    };
    let Ok(kind) = serde_json::from_value::<ShelfKind>(Value::String(kind.to_owned())) else {
        return serde_json::json!({ "hits": [], "error": true });
    };
    let accounts = app.sign_ins();
    match accounts.shelf_tracks(player, kind, id.to_owned(), from).await {
        Ok(page) => {
            let next = page.next;
            let hits: Vec<Value> = page.items.into_iter().map(hit_value).collect();
            serde_json::json!({ "hits": hits, "next": next })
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

/// The policy of every answer that is not the page: data, which runs and loads nothing.
const DATA_POLICY: &str = "default-src 'none'; frame-ancestors 'none'";

/// The policy of the page. Its one script runs by the nonce of this response, so a script or
/// a handler that reached the page by any other way does not run. No picture address is
/// allowed: on the home network nothing goes to the internet (docs/legal/privacy.md), and the
/// page asks for no covers there. Nothing is framed and no form goes anywhere.
fn page_policy(nonce: &str) -> String {
    format!(
        "default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; \
         connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    )
}

/// The page with the nonce of this response on its script.
fn page_with(nonce: &str) -> String {
    PAGE.replace(NONCE_MARK, nonce)
}

/// A nonce for one response: 128 random bits.
fn fresh_nonce() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the operating system's randomness");
    data_encoding::BASE64URL_NOPAD.encode(&bytes)
}

/// Writes a complete response of data and closes the connection.
async fn respond(
    sock: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    respond_with(sock, status, content_type, body, DATA_POLICY).await
}

/// Writes a complete response under a policy and closes the connection.
async fn respond_with(
    sock: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    policy: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    // No outside resources, nothing framed, nothing cached.
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Content-Security-Policy: {policy}\r\n\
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

    #[tokio::test]
    async fn stop_and_replacement_retire_pending_phone_starts() {
        let control = WebControl::new();
        let server = |url: &str| Live {
            token: fresh_token(),
            url: url.to_owned(),
            server: tokio::spawn(std::future::pending()),
        };
        let first = control.begin().await;
        let active = server("first");
        let handle = active.server.abort_handle();
        control.finish(first, active).await.expect("opened");
        let pending = control.begin().await;
        control.stop().await;
        tokio::task::yield_now().await;
        assert!(handle.is_finished());
        assert!(control.finish(pending, server("late")).await.is_err());
        assert!(control.opened().await.is_none());
        let old = control.begin().await;
        let new = control.begin().await;
        control.finish(new, server("new")).await.expect("replacement");
        assert!(control.finish(old, server("old")).await.is_err());
        assert_eq!(control.opened().await.expect("still open").url, "new");
        control.stop().await;
        assert!(control.opened().await.is_none());
    }

    #[test]
    fn the_phone_is_told_what_this_side_may_do_in_the_pod() {
        let view = |role: &str, queue: bool, playback: bool| {
            serde_json::json!({
                "role": role,
                "permissions": { "queue": queue, "playback": playback },
                "position_ms": 0,
                "playback": { "timeline": { "state": "paused" } },
                "queue": { "repeat": "off", "current": null, "upcoming": [] },
            })
        };
        // A host may do everything, whatever the locks say: they are for the guests.
        let host = phone_state(&view("host", false, false), usize::MAX);
        assert_eq!(host["may"], serde_json::json!({ "queue": true, "playback": true }));
        // A guest's phone may do what the guest may.
        let guest = phone_state(&view("guest", true, false), usize::MAX);
        assert_eq!(guest["may"], serde_json::json!({ "queue": true, "playback": false }));
        let locked = phone_state(&view("guest", false, false), usize::MAX);
        assert_eq!(locked["may"], serde_json::json!({ "queue": false, "playback": false }));
    }

    #[test]
    fn the_phone_is_told_what_the_balance_button_does() {
        let view = |can: bool, by: &[u64]| {
            let rows: Vec<Value> = by
                .iter()
                .enumerate()
                .map(|(at, who)| serde_json::json!({ "id": format!("i{at}"), "added_by": who }))
                .collect();
            serde_json::json!({
                "role": "host", "can_balance": can, "position_ms": 0,
                "playback": { "timeline": { "state": "paused" } },
                "queue": { "repeat": "off", "current": null, "upcoming": rows },
            })
        };
        let said = |can, by: &[u64]| phone_state(&view(can, by), usize::MAX)["balance"].clone();
        assert_eq!(said(true, &[0, 0, 1]), "yes");
        assert_eq!(said(true, &[0, 1, 0, 1]), "balanced");
        assert_eq!(said(true, &[1, 1, 1]), "one_person");
        assert_eq!(said(true, &[1]), "nothing");
        assert_eq!(said(true, &[]), "nothing");
        // A host that does not know the request: the word is old_host whatever the queue holds.
        assert_eq!(said(false, &[0, 0, 1]), "old_host");
    }

    #[test]
    fn the_phone_gets_only_colours_of_the_theme() {
        let good = serde_json::json!({
            "mode": "sky", "dark": true,
            "stops": ["#101820", "rgb(20 30 40)", "#203040", "#304050", "#405060", "#506070"],
            "ground": "#171b1e", "fg": "#ece7df", "fgSoft": "rgb(236 231 223 / 0.78)",
            "rule": "rgb(255 255 255 / 0.2)", "ruleSoft": "rgb(255 255 255 / 0.11)",
            "solid": "#ece7dd", "onSolid": "#1c2f47", "extra": "dropped",
        });
        let clean = theme_of(&good).expect("a theme");
        assert_eq!(clean["mode"], "sky");
        assert!(clean.get("extra").is_none());
        let mut bad = good.clone();
        bad["fg"] = serde_json::json!("red; background: url(x)");
        assert!(theme_of(&bad).is_none());
        let mut fetch = good.clone();
        fetch["ground"] = serde_json::json!("url(x)");
        assert!(theme_of(&fetch).is_none());
        let mut short = good.clone();
        short["stops"] = serde_json::json!(["#fff"]);
        assert!(theme_of(&short).is_none());
        let mut mode = good;
        mode["mode"] = serde_json::json!("other");
        assert!(theme_of(&mode).is_none());
    }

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

    /// A Pod with `rows` tracks to come, as the interface's view is written out.
    fn view_with(rows: usize) -> Value {
        let item = |n: usize| {
            serde_json::json!({
                "id": format!("0b5f6c1e-7d2a-4c3b-9e8f-{n:012}"),
                "added_by": 1,
                "track": {
                    "title": format!("A track with a title of the usual length {n}"),
                    "artists": ["An artist", "Another artist"],
                    "album": "An album",
                    "duration_ms": 215_000,
                    "artwork": "https://i.scdn.co/image/ab67616d0000b2730123456789abcdef01234567",
                    "refs": [{ "provider": "spotify", "id": "4uLU6hMCjMI75M1A2tKUQC" }],
                },
                "availability": [{ "state": "matched", "confidence": 100 }],
                "mine": { "lookup": "ready", "by_hand": false, "other": null, "artwork": null },
            })
        };
        serde_json::json!({
            "role": "host",
            "position_ms": 12_000,
            "pictures": [{ "of": 0, "image": "A".repeat(40_000) }],
            "playback": { "timeline": { "state": "playing", "generation": 3 }, "duration_ms": 215_000 },
            "queue": {
                "rev": 9,
                "repeat": "off",
                "history": (0..40).map(item).collect::<Vec<_>>(),
                "current": item(1000),
                "upcoming": (0..rows).map(|n| item(2000 + n)).collect::<Vec<_>>(),
                "upcoming_ms": 0,
                "unanswered": 0,
            },
        })
    }

    #[test]
    fn the_phone_is_sent_what_its_page_reads_and_nothing_else() {
        let state = phone_state(&view_with(3), usize::MAX);
        assert_eq!(state["playback"]["timeline"]["state"], "playing");
        assert_eq!(state["position_ms"], 12_000);
        assert_eq!(state["queue"]["repeat"], "off");
        assert_eq!(state["queue"]["upcoming"].as_array().map(Vec::len), Some(3));
        assert_eq!(state["queue"]["upcoming_total"], 3);
        let row = &state["queue"]["upcoming"][0];
        assert_eq!(row["track"]["title"], "A track with a title of the usual length 2000");
        assert_eq!(row["track"]["artists"][1], "Another artist");
        assert!(row["track"]["artwork"].is_string());
        assert_eq!(row["track"]["duration_ms"], 215_000);
        assert!(state["queue"]["current"]["id"].is_string());
        // Not what was played, not the pictures of the people, not the rest of the Pod.
        let text = state.to_string();
        for absent in ["history", "pictures", "availability", "refs", "role"] {
            assert!(!text.contains(absent), "{absent} is not for the phone");
        }
        assert!(phone_state(&Value::Null, usize::MAX).is_null());
    }

    #[test]
    fn the_phone_gets_the_playing_tracks_note_reactions_and_the_names() {
        let mut view = view_with(1);
        view["you"] = serde_json::json!(0);
        view["reactions"] = serde_json::json!(true);
        view["host"] = serde_json::json!({ "id": 0, "name": "Bash" });
        view["guests"] = serde_json::json!([{ "id": 1, "name": "Sage" }]);
        view["queue"]["current"]["note"] = serde_json::json!("for the drive");
        view["queue"]["current"]["reactions"] =
            serde_json::json!([{ "who": 1, "reaction": "love" }]);
        let state = phone_state(&view, usize::MAX);
        let now = &state["queue"]["current"];
        assert_eq!(now["note"], "for the drive");
        assert_eq!(now["reactions"][0]["reaction"], "love");
        assert_eq!(now["added_by"], 1);
        assert_eq!((state["you"].clone(), state["react"].clone()), (0.into(), true.into()));
        assert_eq!(state["names"][1]["name"], "Sage");
        // An upcoming row does not carry them.
        assert!(state["queue"]["upcoming"][0].get("note").is_none());
    }

    #[test]
    fn a_long_queue_is_cut_to_what_the_relay_takes_and_says_how_long_it_is() {
        // The longest queue the protocol allows.
        let view = view_with(500);
        let whole = phone_state(&view, usize::MAX);
        assert_eq!(whole["queue"]["upcoming"].as_array().map(Vec::len), Some(500));
        assert!(
            whole.to_string().len() > RELAY_STATE_LIMIT,
            "this queue is too long for the relay"
        );

        let cut = phone_state(&view, RELAY_STATE_LIMIT);
        let shown = cut["queue"]["upcoming"].as_array().map(Vec::len).unwrap_or(0);
        assert!(serde_json::to_vec(&cut).expect("json").len() <= RELAY_STATE_LIMIT);
        assert!(shown > 100 && shown < 500, "{shown} rows fit");
        assert_eq!(cut["queue"]["upcoming_total"], 500);
        // It is as many as fit: one more row would be too much.
        let one_more = RELAY_STATE_LIMIT + whole.to_string().len() / 500 + 64;
        let more = phone_state(&view, one_more);
        assert!(more["queue"]["upcoming"].as_array().map(Vec::len).unwrap_or(0) > shown);
        // The rows that are kept are the next ones, in their order.
        assert_eq!(cut["queue"]["upcoming"][0]["id"], whole["queue"]["upcoming"][0]["id"]);
        assert_eq!(
            cut["queue"]["upcoming"][shown - 1]["id"],
            whole["queue"]["upcoming"][shown - 1]["id"]
        );
    }

    #[test]
    fn the_page_runs_one_script_and_only_by_the_nonce_of_its_response() {
        assert_eq!(PAGE.matches("<script").count(), 1, "one script");
        assert_eq!(PAGE.matches(NONCE_MARK).count(), 1, "the nonce stands on the script only");
        let nonce = fresh_nonce();
        assert!(nonce.len() >= 22 && nonce != fresh_nonce());
        let page = page_with(&nonce);
        assert!(page.contains(&format!("<script nonce=\"{nonce}\">")));
        assert!(!page.contains(NONCE_MARK));

        let policy = page_policy(&nonce);
        assert!(policy.contains(&format!("script-src 'nonce-{nonce}'")));
        // No script but that one: no handler written into the markup can run.
        let scripts = policy.split(';').find(|part| part.trim().starts_with("script-src"));
        assert!(!scripts.unwrap_or("").contains("unsafe-inline"));
        // On the home network the page loads nothing from the internet, covers included.
        assert!(!policy.contains("img-src") && policy.starts_with("default-src 'none'"));
        assert!(policy.contains("frame-ancestors 'none'") && policy.contains("base-uri 'none'"));
        assert!(
            !DATA_POLICY.contains("script-src") && DATA_POLICY.starts_with("default-src 'none'")
        );
    }

    #[test]
    fn the_page_writes_no_handler_into_its_markup() {
        // An attribute such as onload="..." runs as a script. Under the nonce it would not run
        // at all, and before it, text from outside could add one.
        let mut rest = PAGE;
        while let Some(at) = rest.find(" on") {
            let word: String =
                rest[at + 3..].chars().take_while(char::is_ascii_lowercase).collect();
            let after = &rest[at + 3 + word.len()..];
            assert!(
                word.is_empty() || !(after.starts_with("=\"") || after.starts_with("='")),
                "a handler attribute: on{word}"
            );
            rest = &rest[at + 3..];
        }
    }

    #[test]
    fn a_refusal_is_named_by_what_the_page_can_say_about_it() {
        assert_eq!(why_of(&Refusal::Over), "no_pod");
        assert_eq!(why_of(&Refusal::NoItem), "item");
        assert_eq!(why_of(&Refusal::Rejected { reason: RejectReason::Gone }), "item");
        assert_eq!(why_of(&Refusal::Rejected { reason: RejectReason::Full }), "full");
        assert_eq!(why_of(&Refusal::HostOnly), "refused");
        assert_eq!(why_of(&Refusal::Rejected { reason: RejectReason::NotAllowed }), "not_allowed");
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

// <wtl> project: orca | file: crates/app/src/discord.rs | author: watchthelight </wtl>
//! Orca in Discord's activity status, through the Discord app's local connection on this
//! computer (its named pipe `discord-ipc-N`). Nothing goes over the network from Orca: the
//! Discord app shows the activity to the people who can see the listener's status.
//!
//! What is shown: Orca's name and icon (the application's art asset `orca`), the time Orca
//! started, and while a Pod is on, "In a Pod" with its head count as Discord's party size
//! ("3 of 8": the people in it now and the seats). Never a track, never anybody's name.
//!
//! Off until the listener turns it on in Settings (docs/design/discord-presence.md says why).
//! The switch is the page's to keep (lib/profile.ts); it tells this module what it wants. When
//! Discord is not running, a connection is tried again every few seconds in the background:
//! nothing waits for it and nothing is said, and the activity is set as soon as Discord starts.
//!
//! The application id is a public value, read like the services' client ids
//! (`ORCA_DISCORD_CLIENT_ID` when Orca starts, or else as it was when the shell was built).
//! Without one the switch is disabled and says why.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::watch,
};

/// How long to wait before trying again when Discord is not there or went away.
const RETRY: Duration = Duration::from_secs(10);
/// Budget for a handshake or activity, including the write and reply.
const ANSWER: Duration = Duration::from_secs(5);
/// How many pipes Discord may have, `discord-ipc-0` to `discord-ipc-9`.
const PIPE_COUNT: u32 = 10;
/// The start of the name of Discord's pipes.
#[cfg(windows)]
const PIPES: &str = r"\\.\pipe\discord-ipc-";
#[cfg(not(windows))]
const PIPES: &str = "discord-ipc-";
/// The art asset with Orca's icon, as uploaded to the application.
const ICON: &str = "orca";

/// What the page wants shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub on: bool,
    /// The Pod this side is in: the people in it now and its seats. None with no Pod.
    pub pod: Option<(u8, u8)>,
}

/// What the page is told about the presence.
#[derive(Clone, Debug, Serialize)]
pub struct DiscordState {
    /// Whether this copy has an application id at all.
    pub available: bool,
    /// Discord acknowledged the activity. Profile visibility depends on Discord.
    pub shown: bool,
    /// A local connection was found but the activity could not be confirmed.
    pub retrying: bool,
    /// No listener completed a handshake for this account in the last attempt.
    pub connection_failed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Delivery {
    Waiting,
    Accepted(u64),
    ConnectionFailed,
    Retrying,
}

/// A watch channel can combine several changes before the worker wakes.
/// Keep the last switch-off so a new count cannot go to the old account.
#[derive(Clone, Copy, Default)]
struct Request {
    value: Wanted,
    revision: u64,
    last_off: u64,
}

impl Request {
    fn for_connection(self, last_off: u64) -> Wanted {
        if self.last_off == last_off { self.value } else { Wanted::default() }
    }
}

pub struct Discord {
    wanted: watch::Sender<Request>,
    shown: watch::Sender<Delivery>,
    client_id: Option<String>,
    /// The start of the pipe's name; the number of the pipe follows it.
    pipes: String,
}

impl std::fmt::Debug for Discord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Discord").finish_non_exhaustive()
    }
}

impl Default for Discord {
    fn default() -> Self {
        Self::new(client_id())
    }
}

/// The application id: the variable when Orca starts, or the one built in.
fn client_id() -> Option<String> {
    std::env::var("ORCA_DISCORD_CLIENT_ID")
        .ok()
        .or_else(|| option_env!("ORCA_DISCORD_CLIENT_ID").map(str::to_owned))
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

impl Discord {
    fn new(client_id: Option<String>) -> Self {
        let (wanted, _) = watch::channel(Request::default());
        let (shown, _) = watch::channel(Delivery::Waiting);
        Self { wanted, shown, client_id, pipes: PIPES.to_owned() }
    }

    /// The same, finding Discord on pipes of another name (the tests' made-up Discord).
    #[cfg(all(test, windows))]
    fn on_pipes(client_id: Option<String>, pipes: String) -> Self {
        Self { pipes, ..Self::new(client_id) }
    }

    /// Starts the background worker. Called once, inside the runtime.
    pub fn start(&self, runtime: &tokio::runtime::Handle) {
        let Some(id) = self.client_id.clone() else {
            // The one silent way to a missing status: say it, once.
            log::info!("discord: no application id in this copy; the status stays off");
            return;
        };
        let wanted = self.wanted.subscribe();
        let shown = self.shown.clone();
        let started = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        runtime.spawn(run(id, started, wanted, shown, self.pipes.clone()));
    }

    pub fn set(&self, wanted: Wanted) {
        self.wanted.send_if_modified(|request| {
            if request.value == wanted {
                return false;
            }
            request.revision += 1;
            if !wanted.on {
                request.last_off = request.revision;
            }
            request.value = wanted;
            true
        });
    }

    pub fn state(&self) -> DiscordState {
        let delivery = *self.shown.borrow();
        let request = *self.wanted.borrow();
        let on = request.value.on;
        DiscordState {
            available: self.client_id.is_some(),
            shown: on && delivery == Delivery::Accepted(request.revision),
            retrying: on && matches!(delivery, Delivery::Retrying | Delivery::ConnectionFailed),
            connection_failed: on && delivery == Delivery::ConnectionFailed,
        }
    }
}

/// The activity for what is wanted, or null to clear it.
fn activity(wanted: Wanted, started: u64) -> Value {
    if !wanted.on {
        return Value::Null;
    }
    let mut activity = json!({
        "timestamps": { "start": started },
        "assets": { "large_image": ICON, "large_text": "Orca" },
    });
    if let Some((people, seats)) = wanted.pod {
        let seats = seats.max(1);
        activity["state"] = json!("In a Pod");
        // The id only ties the size to this copy's activity; it says nothing about the Pod.
        activity["party"] = json!({
            "id": format!("orca-{}-{started}", std::process::id()),
            "size": [people.clamp(1, seats), seats],
        });
    }
    activity
}

/// Says a thing in the log when it differs from what was said last, so a Discord that is not
/// there does not fill the log every ten seconds.
fn note(told: &mut String, text: String) {
    if *told != text {
        log::info!("discord: {text}");
        *told = text;
    }
}

async fn run(
    id: String,
    started: u64,
    mut wanted: watch::Receiver<Request>,
    shown: watch::Sender<Delivery>,
    pipes: String,
) {
    let mut told = String::new();
    // Discord can have a listener per account. Never move an activity to
    // another account on retry. Forget the comparison when sharing stops.
    let mut account = None;
    let mut last_off = 0;
    loop {
        let request = *wanted.borrow_and_update();
        if request.last_off != last_off {
            last_off = request.last_off;
            account = None;
            shown.send_replace(Delivery::Waiting);
        }
        // Nothing to do while it is off: wait for the switch.
        if !request.value.on {
            if wanted.changed().await.is_err() {
                return;
            }
            continue;
        }
        // A pipe can open and still drop the handshake or the first activity.
        let mut why = None;
        let mut connected = false;
        for n in 0..PIPE_COUNT {
            if !wanted.borrow().for_connection(last_off).on {
                break;
            }
            let pipe = match open(&pipes, n) {
                Ok(pipe) => pipe,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    why = Some(format!("pipe {n}: open failed ({error})"));
                    continue;
                }
            };
            match serve(pipe, &id, started, &mut wanted, &shown, &mut account, last_off).await {
                Served::Ended => {
                    connected = true;
                    // After a successful activity, retry normally. Before the
                    // first acknowledgement try the remaining listeners, but
                    // only if we can check that the account is the same.
                    if matches!(*shown.borrow(), Delivery::Accepted(_)) || account.is_none() {
                        break;
                    }
                }
                Served::Never(reason) => why = Some(format!("pipe {n}: {reason}")),
            }
        }
        // The worker may have consumed both switch changes while clearing.
        // Start the next connection immediately, even with no further change.
        if wanted.borrow().last_off != last_off {
            continue;
        }
        shown.send_replace(if connected {
            Delivery::Retrying
        } else if why.is_some() {
            Delivery::ConnectionFailed
        } else {
            Delivery::Waiting
        });
        if connected {
            told.clear();
        } else {
            let why = why.as_deref().unwrap_or("no Discord pipe to open");
            note(&mut told, format!("not connected, trying again every few seconds ({why})"));
        }
        // Not running, or gone: try again a little later, or at once when the switch moves.
        tokio::select! {
            () = tokio::time::sleep(RETRY) => {}
            changed = wanted.changed() => if changed.is_err() { return },
        }
    }
}

#[cfg(windows)]
fn open(pipes: &str, n: u32) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(format!("{pipes}{n}"))
}

#[cfg(not(windows))]
fn open(_pipes: &str, _n: u32) -> std::io::Result<tokio::io::DuplexStream> {
    Err(std::io::ErrorKind::NotFound.into())
}

/// One frame: opcode and length, little-endian, then the JSON.
fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = Vec::with_capacity(8 + text.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&u32::try_from(text.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

async fn read_frame<R: AsyncReadExt + Unpin>(read: &mut R) -> Option<(u32, Value)> {
    let mut head = [0u8; 8];
    read.read_exact(&mut head).await.ok()?;
    let op = u32::from_le_bytes(head[..4].try_into().ok()?);
    let len = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
    if len > 64 * 1024 {
        return None;
    }
    let mut body = vec![0u8; len];
    read.read_exact(&mut body).await.ok()?;
    Some((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

fn set_activity(activity: Value, nonce: u64) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": nonce.to_string(),
    })
}

/// A peer that stops reading must not pin the worker. After a partial
/// write the pipe must be dropped, never reused for another frame.
async fn send_frame<W: AsyncWriteExt + Unpin>(
    write: &mut W,
    op: u32,
    body: &Value,
    deadline: tokio::time::Instant,
) -> std::io::Result<()> {
    tokio::time::timeout_at(deadline, write.write_all(&frame(op, body))).await?
}

/// How a try on one pipe went.
enum Served {
    /// The handshake did not finish: why.
    Never(String),
    /// Discord took the connection and it is over now (Discord went, or the switch went off).
    Ended,
}

async fn serve<P>(
    pipe: P,
    id: &str,
    started: u64,
    wanted: &mut watch::Receiver<Request>,
    shown: &watch::Sender<Delivery>,
    account: &mut Option<u64>,
    last_off: u64,
) -> Served
where
    P: AsyncReadExt + AsyncWriteExt + Unpin,
{
    let (mut read, mut write) = tokio::io::split(pipe);
    let hello = json!({ "v": 1, "client_id": id });
    let deadline = tokio::time::Instant::now() + ANSWER;
    if let Err(error) = send_frame(&mut write, HANDSHAKE, &hello, deadline).await {
        return Served::Never(format!("handshake write failed ({error})"));
    }
    // The first answer is READY, or an error (an unknown application id, for one).
    match tokio::time::timeout_at(deadline, read_frame(&mut read)).await {
        Ok(Some((FRAME, body))) if body["evt"] == "READY" => {
            let user = body["data"]["user"]["id"].as_str().and_then(|id| id.parse().ok());
            if account.is_some() && *account != user {
                return Served::Never("different or unknown Discord account".to_owned());
            }
            *account = user;
        }
        Ok(Some((_, body))) => {
            // Never copy arbitrary reply text into diagnostics.
            let code = body["code"].as_i64().unwrap_or_default();
            return Served::Never(format!("handshake refused (code {code})"));
        }
        Ok(None) => return Served::Never("closed without an answer".to_owned()),
        Err(_) => return Served::Never("no answer to the handshake".to_owned()),
    }
    log::info!("discord: connected");
    let mut nonce = 1u64;
    let mut request = *wanted.borrow_and_update();
    let mut now = request.for_connection(last_off);
    if !now.on {
        // Switched off during the handshake. Nothing was set on this connection.
        *account = None;
        return Served::Ended;
    }
    let mut latest = set_activity(activity(now, started), nonce);
    let deadline = tokio::time::Instant::now() + ANSWER;
    if send_frame(&mut write, FRAME, &latest, deadline).await.is_err() {
        return Served::Ended;
    }
    // Discord can keep the pipe open and send pings but stop acknowledging
    // activity. In that case reconnect and send the current Pod again.
    let mut reply_by = Some(deadline);
    loop {
        // read_exact can already have taken part of a frame when the Pod changes.
        // Keep that read alive across writes, including the final clear.
        let mut incoming = std::pin::pin!(read_frame(&mut read));
        let got = loop {
            let read_next = async {
                match reply_by {
                    Some(deadline) => {
                        tokio::time::timeout_at(deadline, &mut incoming).await.unwrap_or(None)
                    }
                    None => (&mut incoming).await,
                }
            };
            tokio::select! {
                got = read_next => break got,
                changed = wanted.changed(), if now.on => {
                    if changed.is_err() { return Served::Ended; }
                    request = *wanted.borrow_and_update();
                    now = request.for_connection(last_off);
                    if !now.on {
                        *account = None;
                    }
                    nonce += 1;
                    latest = set_activity(activity(now, started), nonce);
                    let deadline = tokio::time::Instant::now() + ANSWER;
                    if send_frame(&mut write, FRAME, &latest, deadline).await.is_err() {
                        return Served::Ended;
                    }
                    reply_by = Some(deadline);
                }
            }
        };
        match got {
            Some((PING, body)) => {
                let deadline = reply_by.unwrap_or_else(|| tokio::time::Instant::now() + ANSWER);
                if send_frame(&mut write, PONG, &body, deadline).await.is_err() {
                    return Served::Ended;
                }
            }
            Some((CLOSE, _)) | None => return Served::Ended,
            Some((FRAME, body))
                if body["cmd"] == "SET_ACTIVITY" && body["nonce"] == latest["nonce"] =>
            {
                reply_by = None;
                let ok = body["evt"] != "ERROR";
                if ok {
                    shown.send_replace(if now.on {
                        Delivery::Accepted(request.revision)
                    } else {
                        Delivery::Waiting
                    });
                }
                // Counts only, as Discord was given them.
                log::info!(
                    "discord: activity {}: {}",
                    if ok { "taken" } else { "refused" },
                    match (now.on, now.pod) {
                        (false, _) => "cleared".to_owned(),
                        (true, None) => "orca".to_owned(),
                        (true, Some((people, seats))) => format!("in a pod, {people} of {seats}"),
                    }
                );
                // A refusal may be temporary. Drop this connection so the
                // worker retries even when the Pod and switch stay unchanged.
                if !ok || !now.on {
                    return Served::Ended;
                }
            }
            Some(_) => {}
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn the_activity_has_the_icon_and_never_a_track_or_a_name() {
        let off = activity(Wanted { on: false, pod: Some((2, 8)) }, 5);
        assert_eq!(off, Value::Null);
        let idle = activity(Wanted { on: true, pod: None }, 5);
        assert_eq!(
            idle,
            json!({ "timestamps": { "start": 5 }, "assets": { "large_image": "orca", "large_text": "Orca" } })
        );
        let pod = activity(Wanted { on: true, pod: Some((3, 8)) }, 5);
        assert_eq!(pod["state"], "In a Pod");
        assert_eq!(pod["party"]["size"], json!([3, 8]));
        assert_eq!(pod.as_object().map(|o| o.len()), Some(4));
        // A count past the seats is not shown as more than full.
        assert_eq!(
            activity(Wanted { on: true, pod: Some((9, 8)) }, 5)["party"]["size"],
            json!([8, 8])
        );
    }

    #[test]
    fn a_frame_is_opcode_length_and_json() {
        let bytes = frame(1, &json!({ "a": 1 }));
        assert_eq!(&bytes[..4], &1u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &7u32.to_le_bytes());
        assert_eq!(&bytes[8..], br#"{"a":1}"#);
    }

    /// A made-up Discord on the other end of a pipe: the handshake, the activity, a change to
    /// "In a Pod", and the clear when the switch goes off.
    #[tokio::test]
    async fn a_made_up_discord_gets_the_activity_and_its_clear() {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let wanted_tx = Discord::new(Some("123".into()));
        wanted_tx.set(Wanted { on: true, pod: None });
        let mut wanted = wanted_tx.wanted.subscribe();
        let (shown, mut shown_rx) = watch::channel(Delivery::Waiting);
        let server = tokio::spawn(async move {
            let (mut read, mut write) = tokio::io::split(theirs);
            let (op, hello) = read_frame(&mut read).await.expect("handshake");
            assert_eq!((op, hello["client_id"].as_str()), (HANDSHAKE, Some("123")));
            write
                .write_all(&frame(FRAME, &json!({ "evt": "READY", "cmd": "DISPATCH" })))
                .await
                .expect("the made-up Discord writes");
            let mut seen = Vec::new();
            while let Some((op, body)) = read_frame(&mut read).await {
                assert_eq!(op, FRAME);
                seen.push(body["args"]["activity"].clone());
                write
                    .write_all(&frame(
                        FRAME,
                        &json!({ "cmd": "SET_ACTIVITY", "nonce": body["nonce"] }),
                    ))
                    .await
                    .expect("the made-up Discord writes");
            }
            seen
        });
        let client = tokio::spawn(async move {
            serve(ours, "123", 9, &mut wanted, &shown, &mut None, 0).await;
        });
        for (i, pod) in
            [None, Some((2, 8)), Some((3, 8)), Some((2, 8)), None].into_iter().enumerate()
        {
            if i != 0 {
                wanted_tx.set(Wanted { on: true, pod });
            }
            tokio::time::timeout(ANSWER, shown_rx.changed())
                .await
                .expect("reply in time")
                .expect("reply");
            assert_eq!(*shown_rx.borrow(), Delivery::Accepted(wanted_tx.wanted.borrow().revision));
        }
        wanted_tx.set(Wanted { on: false, pod: None });
        client.await.expect("the made-up Discord writes");
        let seen = server.await.expect("the made-up Discord writes");
        let sizes: Vec<Value> = seen.iter().map(|a| a["party"]["size"].clone()).collect();
        assert_eq!(
            sizes,
            vec![
                Value::Null,
                json!([2, 8]),
                json!([3, 8]),
                json!([2, 8]),
                Value::Null,
                Value::Null
            ],
            "{seen:?}"
        );
        assert_eq!(seen[4]["state"], Value::Null, "back to plain Orca when the Pod ends");
        assert_eq!(seen[5], Value::Null, "cleared when the switch goes off");
    }

    async fn receive(pipe: &mut tokio::io::DuplexStream) -> (u32, Value) {
        tokio::time::timeout(Duration::from_secs(2), read_frame(pipe))
            .await
            .expect("a reply in time")
            .expect("the pipe stayed open")
    }

    async fn connected() -> (tokio::io::DuplexStream, Discord, watch::Receiver<Delivery>) {
        // A write of more than a header only finishes once the reader has taken some bytes.
        let (ours, mut peer) = tokio::io::duplex(8);
        let tx = Discord::new(Some("123".into()));
        tx.set(Wanted { on: true, pod: None });
        let mut wanted = tx.wanted.subscribe();
        let (shown, rx) = watch::channel(Delivery::Waiting);
        tokio::spawn(async move {
            serve(ours, "123", 9, &mut wanted, &shown, &mut None, 0).await;
        });
        assert_eq!(receive(&mut peer).await.0, HANDSHAKE);
        peer.write_all(&frame(FRAME, &json!({ "evt": "READY" }))).await.expect("READY");
        assert_eq!(receive(&mut peer).await.1["nonce"], "1");
        (peer, tx, rx)
    }

    #[tokio::test]
    async fn switching_off_before_ready_closes_without_sending_activity() {
        let (ours, mut peer) = tokio::io::duplex(1024);
        let tx = Discord::new(Some("123".into()));
        tx.set(Wanted { on: true, pod: Some((2, 8)) });
        let mut wanted = tx.wanted.subscribe();
        let (shown, _) = watch::channel(Delivery::Waiting);
        let client = tokio::spawn(async move {
            serve(ours, "123", 9, &mut wanted, &shown, &mut None, 0).await;
        });
        assert_eq!(receive(&mut peer).await.0, HANDSHAKE);
        tx.set(Wanted::default());
        peer.write_all(&frame(FRAME, &json!({ "evt": "READY" }))).await.expect("READY");
        tokio::time::timeout(ANSWER, client).await.expect("closed on READY").expect("worker");
        assert!(read_frame(&mut peer).await.is_none());
    }

    #[tokio::test]
    async fn only_the_latest_activity_reply_updates_shown() {
        let (mut peer, tx, shown) = connected().await;
        tx.set(Wanted { on: true, pod: Some((2, 8)) });
        assert_eq!(receive(&mut peer).await.1["nonce"], "2");
        peer.write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": "1" })))
            .await
            .expect("late reply");
        peer.write_all(&frame(PING, &json!(1))).await.expect("ping");
        assert_eq!(receive(&mut peer).await, (PONG, json!(1)));
        assert_eq!(*shown.borrow(), Delivery::Waiting, "the Pod count has no answer yet");
        peer.write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": "2" })))
            .await
            .expect("current reply");
        peer.write_all(&frame(PING, &json!(2))).await.expect("ping");
        assert_eq!(receive(&mut peer).await, (PONG, json!(2)));
        assert_eq!(*shown.borrow(), Delivery::Accepted(tx.wanted.borrow().revision));
    }

    #[tokio::test]
    async fn a_ping_does_not_acknowledge_a_clear() {
        let (mut peer, tx, _) = connected().await;
        tx.set(Wanted::default());
        let (_, clear) = receive(&mut peer).await;
        assert_eq!(clear["args"]["activity"], Value::Null);
        peer.write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": "1" })))
            .await
            .expect("late reply");
        peer.write_all(&frame(PING, &json!(3))).await.expect("ping");
        assert_eq!(receive(&mut peer).await, (PONG, json!(3)));
        peer.write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": clear["nonce"] })))
            .await
            .expect("clear reply");
        assert!(
            tokio::time::timeout(Duration::from_secs(2), read_frame(&mut peer))
                .await
                .expect("closed after the clear")
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_refused_activity_releases_the_pipe_for_retry() {
        let (mut peer, _tx, _) = connected().await;
        peer.write_all(&frame(
            FRAME,
            &json!({
                "cmd": "SET_ACTIVITY", "nonce": "1", "evt": "ERROR"
            }),
        ))
        .await
        .expect("refusal");
        assert!(
            tokio::time::timeout(Duration::from_secs(1), read_frame(&mut peer))
                .await
                .expect("the worker should retry a refused activity")
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_blocked_count_write_cannot_hold_the_connection_after_switch_off() {
        let (mut peer, tx, mut shown) = connected().await;
        peer.write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": "1" })))
            .await
            .expect("initial reply");
        shown.changed().await.expect("initial activity");
        tx.set(Wanted { on: true, pod: Some((3, 8)) });
        // The pipe holds only eight bytes. Leave the rest of the update blocked.
        let mut byte = [0];
        peer.read_exact(&mut byte).await.expect("the count write began");
        tx.set(Wanted::default());
        tokio::time::timeout(ANSWER + Duration::from_secs(1), shown.changed())
            .await
            .expect("blocked write prevented switch-off")
            .expect_err("the worker should have dropped the pipe without an acknowledgement");
    }

    #[tokio::test]
    async fn a_missing_count_reply_retires_the_pipe_even_if_discord_pings() {
        let (mut peer, tx, mut shown) = connected().await;
        peer.write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": "1" })))
            .await
            .expect("initial reply");
        shown.changed().await.expect("initial activity");
        assert_eq!(*shown.borrow(), Delivery::Accepted(tx.wanted.borrow().revision));
        tx.set(Wanted { on: true, pod: Some((3, 8)) });
        assert_eq!(receive(&mut peer).await.1["nonce"], "2");
        peer.write_all(&frame(PING, &json!(4))).await.expect("ping");
        assert_eq!(receive(&mut peer).await, (PONG, json!(4)));
        assert!(
            tokio::time::timeout(ANSWER + Duration::from_secs(1), read_frame(&mut peer))
                .await
                .expect("unanswered activity should close the stale connection")
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_count_change_keeps_a_partly_read_frame() {
        let (mut peer, tx, _) = connected().await;
        let ping = frame(PING, &json!("two pieces"));
        peer.write_all(&ping[..9]).await.expect("header and one byte");
        tx.set(Wanted { on: true, pod: Some((3, 8)) });
        assert_eq!(receive(&mut peer).await.1["args"]["activity"]["party"]["size"], json!([3, 8]));
        peer.write_all(&ping[9..]).await.expect("rest of the ping");
        assert_eq!(receive(&mut peer).await, (PONG, json!("two pieces")));
    }

    #[test]
    fn a_copy_without_an_application_id_says_so() {
        let discord = Discord::new(None);
        assert!(!discord.state().available);
    }

    /// Made-up Discords on real named pipes, with the whole of `Discord` on the other end:
    /// the switch as it stands at start, the handshake, the activity, the Pod and the clear.
    #[cfg(windows)]
    mod on_pipes {
        use super::*;
        use tokio::{net::windows::named_pipe::ServerOptions, sync::mpsc};

        /// Check Discord's own reply format without publishing a test Pod or reading user data.
        #[tokio::test]
        #[ignore = "needs the Discord app and ORCA_DISCORD_CLIENT_ID"]
        async fn live_discord_acknowledges_a_clear() {
            let id = client_id().expect("Discord application id");
            let hello = json!({ "v": 1, "client_id": id });
            for n in 0..PIPE_COUNT {
                let mut pipe = match open(PIPES, n) {
                    Ok(pipe) => pipe,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        eprintln!("pipe {n} failed to open ({error})");
                        continue;
                    }
                };
                let deadline = tokio::time::Instant::now() + ANSWER;
                if let Err(error) = send_frame(&mut pipe, HANDSHAKE, &hello, deadline).await {
                    eprintln!("pipe {n} closed at handshake ({error})");
                    continue;
                }
                let Ok(Some((FRAME, ready))) =
                    tokio::time::timeout_at(deadline, read_frame(&mut pipe)).await
                else {
                    eprintln!("pipe {n} did not return a handshake frame");
                    continue;
                };
                if ready["evt"] != "READY" {
                    eprintln!("pipe {n} refused the handshake");
                    continue;
                }
                let clear = set_activity(activity(Wanted::default(), 0), 1);
                let deadline = tokio::time::Instant::now() + ANSWER;
                send_frame(&mut pipe, FRAME, &clear, deadline).await.expect("clear");
                let (op, reply) = tokio::time::timeout_at(deadline, read_frame(&mut pipe))
                    .await
                    .expect("answer in time")
                    .expect("reply");
                assert_eq!(op, FRAME);
                assert!(reply["cmd"] == "SET_ACTIVITY" && reply["nonce"] == clear["nonce"]);
                assert!(reply["evt"].is_null(), "Discord refused the clear");
                return;
            }
            // Separate a local disconnect from a rejected application id.
            // Open fresh connections without sending the handshake or user data.
            for n in 0..PIPE_COUNT {
                let Ok(mut pipe) = open(PIPES, n) else { continue };
                let mut byte = [0];
                let result =
                    tokio::time::timeout(Duration::from_millis(100), pipe.read(&mut byte)).await;
                match result {
                    Ok(Ok(0)) => eprintln!("pipe {n} closed before any write"),
                    Ok(Err(error)) => eprintln!("pipe {n} failed before any write ({error})"),
                    Ok(Ok(_)) => eprintln!("pipe {n} sent data before any write"),
                    Err(_) => eprintln!("pipe {n} stayed open for 100 ms without a write"),
                }
            }
            panic!("no Discord pipe answered READY");
        }

        /// Manual only. Shows a test Pod on the user's Discord profile until the check ends.
        /// Restart Discord when prompted. The worker must recover without a change to the Pod.
        #[tokio::test]
        #[ignore = "publishes a temporary Discord activity and needs a manual Discord restart"]
        async fn live_discord_presence_across_restart() {
            assert_eq!(std::env::var("ORCA_DEV_DISCORD_PRESENCE").as_deref(), Ok("on"));
            let discord = Discord::default();
            assert!(discord.state().available, "Discord application id required");
            let mut replies = discord.shown.subscribe();
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());

            async fn wait(rx: &mut watch::Receiver<Delivery>, shown: bool) {
                tokio::time::timeout(
                    Duration::from_secs(90),
                    rx.wait_for(|value| matches!(value, Delivery::Accepted(_)) == shown),
                )
                .await
                .expect("timed out waiting for Discord")
                .expect("worker stopped");
            }

            eprintln!("Waiting for Discord to acknowledge 2 of 8.");
            wait(&mut replies, true).await;
            eprintln!("Acknowledged 2 of 8. Restart Discord now.");
            wait(&mut replies, false).await;
            eprintln!("Disconnected. Waiting for the same Pod to return.");
            wait(&mut replies, true).await;
            eprintln!("Reconnected at 2 of 8. Changing the count to 3 of 8.");
            discord.set(Wanted { on: true, pod: Some((3, 8)) });
            tokio::time::timeout(ANSWER, replies.changed())
                .await
                .expect("count reply")
                .expect("worker");
            assert_eq!(
                *replies.borrow_and_update(),
                Delivery::Accepted(discord.wanted.borrow().revision),
                "count refused or disconnected"
            );
            eprintln!("Acknowledged 3 of 8. Check the profile before the switch goes off.");
            tokio::time::sleep(Duration::from_secs(15)).await;
            discord.set(Wanted::default());
            wait(&mut replies, false).await;
            eprintln!("Worker stopped showing the activity. Check that the profile cleared.");
        }

        /// What the made-up Discord on a pipe does with the one who connects.
        #[derive(Clone, Copy)]
        enum Kind {
            /// Answers the handshake with READY and takes every activity.
            Answers,
            /// Accepts the first activity but never replies to a count change.
            Stalls,
            /// Sends READY but closes when it gets the first activity.
            DropsActivity,
            /// A second account in the desktop client.
            OtherAccount,
            /// Takes the connection and drops it at once.
            Drops,
        }

        fn prefix(tag: &str) -> String {
            format!(r"\\.\pipe\orca-test-{}-{tag}-ipc-", std::process::id())
        }

        /// A made-up Discord on pipe `n`, made at once so the pipe exists when this returns.
        /// Every frame it reads goes to `seen`.
        fn fake(
            prefix: &str,
            n: u32,
            kind: Kind,
            seen: mpsc::UnboundedSender<(u32, Value)>,
        ) -> tokio::task::JoinHandle<()> {
            let server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(format!("{prefix}{n}"))
                .expect("the made-up pipe is made");
            tokio::spawn(async move {
                if server.connect().await.is_err() {
                    return;
                }
                if matches!(kind, Kind::Drops) {
                    return;
                }
                let (mut read, mut write) = tokio::io::split(server);
                while let Some((op, body)) = listening_read(&mut read).await {
                    let _ = seen.send((op, body.clone()));
                    if matches!(kind, Kind::Stalls) && body["nonce"] == "2" {
                        continue;
                    }
                    let answer = if op == HANDSHAKE {
                        let user = if matches!(kind, Kind::OtherAccount) { "2" } else { "1" };
                        json!({ "cmd": "DISPATCH", "evt": "READY", "data": {"user": {"id": user}} })
                    } else if matches!(kind, Kind::DropsActivity) {
                        return;
                    } else {
                        json!({ "cmd": "SET_ACTIVITY", "nonce": body["nonce"] })
                    };
                    if write.write_all(&frame(FRAME, &answer)).await.is_err() {
                        return;
                    }
                }
            })
        }

        /// `read_frame` for a pipe that can still say "no client yet" (Windows error 536)
        /// just after `connect`: the read is tried again.
        async fn listening_read<R: AsyncReadExt + Unpin>(read: &mut R) -> Option<(u32, Value)> {
            let mut head = [0u8; 8];
            loop {
                match read.read_exact(&mut head).await {
                    Ok(_) => break,
                    Err(error) if error.raw_os_error() == Some(536) => {
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                    Err(_) => return None,
                }
            }
            let len = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
            let mut body = vec![0u8; len];
            read.read_exact(&mut body).await.ok()?;
            Some((
                u32::from_le_bytes(head[..4].try_into().ok()?),
                serde_json::from_slice(&body).unwrap_or(Value::Null),
            ))
        }

        async fn next(seen: &mut mpsc::UnboundedReceiver<(u32, Value)>) -> (u32, Value) {
            tokio::time::timeout(Duration::from_secs(5), seen.recv())
                .await
                .expect("a frame came in time")
                .expect("the made-up Discord is there")
        }

        async fn shown(discord: &Discord, want: bool) {
            for _ in 0..100 {
                if discord.state().shown == want {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
            assert_eq!(discord.state().shown, want, "what Discord shows");
        }

        #[tokio::test]
        async fn a_switch_that_is_on_at_start_sends_the_handshake_and_the_activity() {
            let pipes = prefix("on");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let _discord = fake(&pipes, 0, Kind::Answers, tx);
            let discord = Discord::on_pipes(Some("123".into()), pipes);
            // The page's word comes before the worker starts, as at launch.
            discord.set(Wanted { on: true, pod: None });
            discord.start(&tokio::runtime::Handle::current());

            let (op, hello) = next(&mut seen).await;
            assert_eq!(
                (op, hello["client_id"].as_str(), hello["v"].as_u64()),
                (HANDSHAKE, Some("123"), Some(1))
            );
            let (op, set) = next(&mut seen).await;
            assert_eq!((op, set["cmd"].as_str()), (FRAME, Some("SET_ACTIVITY")));
            let activity = &set["args"]["activity"];
            assert_eq!(activity["assets"]["large_image"], "orca");
            assert_eq!(activity["party"], Value::Null, "no Pod, no party");
            assert_eq!(set["args"]["pid"], std::process::id());
            shown(&discord, true).await;
        }

        #[tokio::test]
        async fn a_pod_gives_the_party_size_and_the_switch_off_clears_it() {
            let pipes = prefix("pod");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let _discord = fake(&pipes, 0, Kind::Answers, tx);
            let discord = Discord::on_pipes(Some("123".into()), pipes);
            discord.set(Wanted { on: true, pod: None });
            discord.start(&tokio::runtime::Handle::current());
            let _hello = next(&mut seen).await;
            let _plain = next(&mut seen).await;

            discord.set(Wanted { on: true, pod: Some((3, 8)) });
            let (_, set) = next(&mut seen).await;
            assert_eq!(set["args"]["activity"]["state"], "In a Pod");
            assert_eq!(set["args"]["activity"]["party"]["size"], json!([3, 8]));

            discord.set(Wanted { on: false, pod: None });
            let (_, set) = next(&mut seen).await;
            assert_eq!(set["args"]["activity"], Value::Null, "cleared");
            shown(&discord, false).await;
        }

        #[tokio::test]
        async fn a_stalled_pipe_is_replaced_with_the_latest_count() {
            let pipes = prefix("stall");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let first = fake(&pipes, 0, Kind::Stalls, tx.clone());
            let discord = Discord::on_pipes(Some("123".into()), pipes.clone());
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            let initial = next(&mut seen).await.1["args"]["activity"].clone();
            shown(&discord, true).await;

            discord.set(Wanted { on: true, pod: Some((3, 8)) });
            let current = next(&mut seen).await.1["args"]["activity"].clone();
            assert_eq!(current["party"]["size"], json!([3, 8]));
            assert_eq!(current["timestamps"], initial["timestamps"]);
            tokio::time::timeout(ANSWER + Duration::from_secs(2), first)
                .await
                .expect("closed the stalled pipe")
                .expect("server");
            shown(&discord, false).await;

            let second = fake(&pipes, 1, Kind::Answers, tx);
            let hello = tokio::time::timeout(RETRY + ANSWER, seen.recv())
                .await
                .expect("retried")
                .expect("reconnected");
            assert_eq!(hello.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"], current);
            shown(&discord, true).await;
            discord.set(Wanted::default());
            assert_eq!(next(&mut seen).await.1["args"]["activity"], Value::Null);
            tokio::time::timeout(ANSWER, second).await.expect("closed").expect("server");
            shown(&discord, false).await;
        }

        #[tokio::test]
        async fn discord_restarts_during_a_pod_and_the_switch_still_clears_it() {
            let pipes = prefix("restart");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let first = fake(&pipes, 0, Kind::Answers, tx.clone());
            let discord = Discord::on_pipes(Some("123".into()), pipes.clone());
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            let before = next(&mut seen).await.1["args"]["activity"].clone();
            assert_eq!(before["party"]["size"], json!([2, 8]));
            shown(&discord, true).await;

            first.abort();
            assert!(first.await.expect_err("server stopped").is_cancelled());
            shown(&discord, false).await;
            let second = fake(&pipes, 1, Kind::Answers, tx.clone());
            // The worker must reconnect without another change from the page.
            let hello = tokio::time::timeout(RETRY + ANSWER, seen.recv())
                .await
                .expect("retried")
                .expect("reconnected");
            assert_eq!(hello.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"], before);
            shown(&discord, true).await;
            discord.set(Wanted { on: true, pod: Some((3, 8)) });
            assert_eq!(next(&mut seen).await.1["args"]["activity"]["party"]["size"], json!([3, 8]));
            discord.set(Wanted { on: false, pod: Some((3, 8)) });
            assert_eq!(next(&mut seen).await.1["args"]["activity"], Value::Null);
            tokio::time::timeout(ANSWER, second).await.expect("closed").expect("server");
            shown(&discord, false).await;

            // After an explicit switch-off the next account can take over.
            let _third = fake(&pipes, 0, Kind::OtherAccount, tx);
            discord.set(Wanted { on: false, pod: Some((2, 8)) });
            assert!(tokio::time::timeout(Duration::from_millis(300), seen.recv()).await.is_err());
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"], before);
            shown(&discord, true).await;
        }

        #[tokio::test]
        async fn a_quick_toggle_clears_the_old_account_before_sharing_again() {
            let pipes = prefix("quick-toggle");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let first = fake(&pipes, 0, Kind::Answers, tx.clone());
            let discord = Discord::on_pipes(Some("123".into()), pipes.clone());
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"]["party"]["size"], json!([2, 8]));
            shown(&discord, true).await;

            let _second = fake(&pipes, 1, Kind::OtherAccount, tx);
            // Both changes happen before the worker gets another turn.
            discord.set(Wanted::default());
            discord.set(Wanted { on: true, pod: Some((3, 8)) });
            let (op, clear) = next(&mut seen).await;
            assert_eq!(op, FRAME);
            assert_eq!(clear["args"]["activity"], Value::Null);
            tokio::time::timeout(ANSWER, first).await.expect("closed").expect("server");
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"]["party"]["size"], json!([3, 8]));
            shown(&discord, true).await;
            discord.set(Wanted::default());
            assert_eq!(next(&mut seen).await.1["args"]["activity"], Value::Null);
        }

        #[tokio::test]
        async fn a_pending_count_is_not_confirmed_by_the_previous_reply() {
            let pipes = prefix("pending-count");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let _server = fake(&pipes, 0, Kind::Stalls, tx);
            let discord = Discord::on_pipes(Some("123".into()), pipes);
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"]["party"]["size"], json!([2, 8]));
            shown(&discord, true).await;
            discord.set(Wanted { on: true, pod: Some((3, 8)) });
            assert_eq!(next(&mut seen).await.1["args"]["activity"]["party"]["size"], json!([3, 8]));
            assert!(!discord.state().shown);
            discord.set(Wanted::default());
            assert_eq!(next(&mut seen).await.1["args"]["activity"], Value::Null);
        }

        #[tokio::test]
        async fn a_switch_that_is_off_at_start_sends_nothing_until_it_is_turned_on() {
            let pipes = prefix("off");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let _discord = fake(&pipes, 0, Kind::Answers, tx);
            let discord = Discord::on_pipes(Some("123".into()), pipes);
            discord.start(&tokio::runtime::Handle::current());
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(seen.try_recv().is_err(), "nothing is sent while the switch is off");
            discord.set(Wanted { on: true, pod: None });
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["cmd"], "SET_ACTIVITY");
        }

        #[tokio::test]
        async fn a_closed_handshake_reports_retry_until_discord_returns() {
            let pipes = prefix("closed");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let first = fake(&pipes, 0, Kind::Drops, tx.clone());
            let discord = Discord::on_pipes(Some("123".into()), pipes.clone());
            let mut status = discord.shown.subscribe();
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());
            let _ =
                tokio::time::timeout(ANSWER, status.wait_for(|s| *s == Delivery::ConnectionFailed))
                    .await
                    .expect("failed connection")
                    .expect("worker");
            first.await.expect("closed without a handshake");
            assert!(discord.state().retrying && !discord.state().shown);
            assert!(discord.state().connection_failed);
            assert!(seen.try_recv().is_err());
            let second = fake(&pipes, 1, Kind::Answers, tx);
            let hello = tokio::time::timeout(RETRY + ANSWER, seen.recv())
                .await
                .expect("automatic retry")
                .expect("second pipe");
            assert_eq!(hello.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["args"]["activity"]["party"]["size"], json!([2, 8]));
            shown(&discord, true).await;
            assert!(!discord.state().retrying && !discord.state().connection_failed);
            discord.set(Wanted::default());
            assert!(next(&mut seen).await.1["args"]["activity"].is_null());
            tokio::time::timeout(ANSWER, second).await.expect("closed").expect("server");
            assert!(!discord.state().retrying && !discord.state().shown);
        }

        #[tokio::test]
        async fn a_dropped_first_activity_tries_another_pipe_for_the_same_account() {
            let pipes = prefix("first-activity");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let first = fake(&pipes, 0, Kind::DropsActivity, tx.clone());
            let other = fake(&pipes, 1, Kind::OtherAccount, tx.clone());
            let live = fake(&pipes, 2, Kind::Answers, tx);
            let discord = Discord::on_pipes(Some("123".into()), pipes);
            discord.set(Wanted { on: true, pod: Some((2, 8)) });
            discord.start(&tokio::runtime::Handle::current());

            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            let initial = next(&mut seen).await.1["args"]["activity"].clone();
            assert_eq!(initial["party"]["size"], json!([2, 8]));
            first.await.expect("first pipe closed");
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.0, HANDSHAKE, "no activity for the other account");
            assert_eq!(next(&mut seen).await.1["args"]["activity"], initial);
            shown(&discord, true).await;
            tokio::time::timeout(ANSWER, other)
                .await
                .expect("other account skipped")
                .expect("server");
            discord.set(Wanted::default());
            assert_eq!(next(&mut seen).await.1["args"]["activity"], Value::Null);
            tokio::time::timeout(ANSWER, live).await.expect("closed").expect("server");
        }

        #[tokio::test]
        async fn a_pipe_that_drops_the_handshake_does_not_hide_the_next_one() {
            let pipes = prefix("dead");
            let (tx, mut seen) = mpsc::unbounded_channel();
            let _dead = fake(&pipes, 0, Kind::Drops, tx.clone());
            let _live = fake(&pipes, 1, Kind::Answers, tx);
            let discord = Discord::on_pipes(Some("123".into()), pipes);
            discord.set(Wanted { on: true, pod: None });
            discord.start(&tokio::runtime::Handle::current());
            assert_eq!(next(&mut seen).await.0, HANDSHAKE);
            assert_eq!(next(&mut seen).await.1["cmd"], "SET_ACTIVITY");
            shown(&discord, true).await;
        }
    }
}

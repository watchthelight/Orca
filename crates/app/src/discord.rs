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
/// How long the Discord app has to answer the handshake.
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
    /// Whether Discord took the activity: connected and shown.
    pub shown: bool,
}

pub struct Discord {
    wanted: watch::Sender<Wanted>,
    shown: watch::Sender<bool>,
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
        let (wanted, _) = watch::channel(Wanted::default());
        let (shown, _) = watch::channel(false);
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
        self.wanted.send_replace(wanted);
    }

    pub fn state(&self) -> DiscordState {
        DiscordState { available: self.client_id.is_some(), shown: *self.shown.borrow() }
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
    mut wanted: watch::Receiver<Wanted>,
    shown: watch::Sender<bool>,
    pipes: String,
) {
    let mut told = String::new();
    loop {
        // Nothing to do while it is off: wait for the switch.
        if !wanted.borrow_and_update().on {
            shown.send_replace(false);
            if wanted.changed().await.is_err() {
                return;
            }
            continue;
        }
        // Every pipe is tried until one answers the handshake: the first one that opens may
        // be one nobody serves (another program's, or one Discord holds for somebody else).
        let mut why = "no Discord pipe to open".to_owned();
        let mut served = false;
        for n in 0..PIPE_COUNT {
            let Some(pipe) = open(&pipes, n) else { continue };
            match serve(pipe, &id, started, &mut wanted, &shown).await {
                Served::Ended => {
                    served = true;
                    break;
                }
                Served::Never(reason) => why = format!("pipe {n}: {reason}"),
            }
        }
        shown.send_replace(false);
        if served {
            told.clear();
        } else {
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
fn open(pipes: &str, n: u32) -> Option<tokio::net::windows::named_pipe::NamedPipeClient> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(format!("{pipes}{n}")).ok()
}

#[cfg(not(windows))]
fn open(_pipes: &str, _n: u32) -> Option<tokio::io::DuplexStream> {
    None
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
    wanted: &mut watch::Receiver<Wanted>,
    shown: &watch::Sender<bool>,
) -> Served
where
    P: AsyncReadExt + AsyncWriteExt + Unpin,
{
    let (mut read, mut write) = tokio::io::split(pipe);
    if write.write_all(&frame(HANDSHAKE, &json!({ "v": 1, "client_id": id }))).await.is_err() {
        return Served::Never("closed at the handshake".to_owned());
    }
    // The first answer is READY, or an error (an unknown application id, for one).
    match tokio::time::timeout(ANSWER, read_frame(&mut read)).await {
        Ok(Some((FRAME, body))) if body["evt"] == "READY" => {}
        Ok(Some((_, body))) => {
            let reason = body["message"].as_str().unwrap_or("no reason");
            log::info!("discord: handshake refused: {reason}");
            return Served::Never(format!("handshake refused: {reason}"));
        }
        Ok(None) => return Served::Never("closed without an answer".to_owned()),
        Err(_) => return Served::Never("no answer to the handshake".to_owned()),
    }
    log::info!("discord: connected");
    let mut nonce = 1u64;
    let mut now = *wanted.borrow_and_update();
    if write.write_all(&frame(FRAME, &set_activity(activity(now, started), nonce))).await.is_err() {
        return Served::Ended;
    }
    loop {
        tokio::select! {
            got = read_frame(&mut read) => match got {
                Some((PING, body)) => {
                    if write.write_all(&frame(PONG, &body)).await.is_err() { return Served::Ended; }
                }
                Some((CLOSE, _)) | None => return Served::Ended,
                Some((FRAME, body)) => {
                    if body["cmd"] == "SET_ACTIVITY" {
                        let ok = body["evt"] != "ERROR";
                        shown.send_replace(ok && now.on);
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
                        if !ok {
                            log::info!("discord: activity refused: {}", body["data"]["message"].as_str().unwrap_or("no reason"));
                        }
                    }
                }
                Some(_) => {}
            },
            changed = wanted.changed() => {
                if changed.is_err() { return Served::Ended; }
                now = *wanted.borrow_and_update();
                nonce += 1;
                if write.write_all(&frame(FRAME, &set_activity(activity(now, started), nonce))).await.is_err() {
                    return Served::Ended;
                }
                if !now.on {
                    // Cleared; let Discord take it, then let the pipe go.
                    let _ = tokio::time::timeout(ANSWER, read_frame(&mut read)).await;
                    return Served::Ended;
                }
            }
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
        let (wanted_tx, mut wanted) = watch::channel(Wanted { on: true, pod: None });
        let (shown, shown_rx) = watch::channel(false);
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
                    .write_all(&frame(FRAME, &json!({ "cmd": "SET_ACTIVITY", "evt": null })))
                    .await
                    .expect("the made-up Discord writes");
            }
            seen
        });
        let client = tokio::spawn(async move {
            serve(ours, "123", 9, &mut wanted, &shown).await;
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(*shown_rx.borrow());
        for people in [2, 3, 2] {
            wanted_tx.send_replace(Wanted { on: true, pod: Some((people, 8)) });
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        wanted_tx.send_replace(Wanted { on: true, pod: None });
        tokio::time::sleep(Duration::from_millis(50)).await;
        wanted_tx.send_replace(Wanted { on: false, pod: None });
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

        /// What the made-up Discord on a pipe does with the one who connects.
        #[derive(Clone, Copy)]
        enum Kind {
            /// Answers the handshake with READY and takes every activity.
            Answers,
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
                    let answer = if op == HANDSHAKE {
                        json!({ "cmd": "DISPATCH", "evt": "READY" })
                    } else {
                        json!({ "cmd": "SET_ACTIVITY", "evt": null })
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

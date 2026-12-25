// <wtl> project: orca | file: crates/players/src/attach/mod.rs | author: watchthelight </wtl>
//! Asking the player's own page: to load an exact track, to look tracks up in its catalog, and
//! to play, pause, seek and set the volume.
//!
//! Spotify and TIDAL are browser applications. Started with a debugging port, each lets a
//! program on the same machine run script in its page. Orca uses that for three things. It makes
//! the player load one track, paused: TIDAL's link scheme cannot do that, it starts the track's
//! album from its first item (docs/decisions/0007-attach-to-the-players.md). It asks the
//! player's own catalog for tracks, the way the player's search field and track page do
//! (docs/decisions/0009-the-players-own-catalogs.md), so a listener needs no sign-in in Orca.
//! And it presses the player's own play, pause, seek and volume
//! (docs/decisions/0011-the-players-own-controls.md): the volume in Orca is then the player's
//! own slider, which the player does not overwrite. For Spotify it also reads and changes the
//! listener's Liked Songs through the app's own library service, on the listener's press
//! (docs/decisions/0015-spotify-through-its-own-app.md), so a Spotify listener needs no sign-in
//! in Orca for that either.
//!
//! Qobuz is a browser application too, and is driven the same three ways
//! (docs/decisions/0021-qobuz-through-its-page.md). Its page keeps its own functions closed
//! inside its bundle, so Orca first hands the page its own table of modules ([`hand_modules`]):
//! the scripts then find the app's play, pause, seek, play queue and catalog requests in it by
//! name. The table stays in the page.
//!
//! The port listens on the loopback address only and Orca opens it only when it starts the
//! player itself. A player that runs without the port is driven as before, through its link,
//! the Windows media controls and the Windows mixer. Nothing is read from the page except what
//! the scripts return: whether a request worked, the player's volume, and for a track its id,
//! title, artists, album, length, ISRC and cover. No cookie, token or account detail is asked
//! for, and the scripts send nothing anywhere themselves.

mod cdp;
pub mod liminal_window;
pub mod spotify_queue;
#[cfg(all(test, windows))]
mod web_tests;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use orca_protocol::ProviderKind;
use serde_json::Value;

pub use cdp::AttachError;

/// What the script may take: finding the track, loading it, the first seek.
const SCRIPT_PATIENCE: Duration = Duration::from_secs(14);
/// What SoundCloud's load may wait for the advertisements in front of a track.
const ADVERT_PATIENCE: Duration = Duration::from_secs(70);
/// The same for YouTube Music, whose advertisements can take minutes (190 s seen 2026-12-25).
/// As long as a side of a Pod waits for such a load (`orca_session::ADVERT_LIMIT_US`), which
/// gives up much sooner where no advertisement plays.
const LONG_ADVERT_PATIENCE: Duration = Duration::from_secs(330);
/// What one press of play, pause, seek or volume may take.
const CONTROL_PATIENCE: Duration = Duration::from_secs(3);
/// What a read or change of the listener's library may take.
const LIBRARY_PATIENCE: Duration = Duration::from_secs(9);
/// What a question to the catalog may take.
const LOOKUP_PATIENCE: Duration = Duration::from_secs(9);
/// Most rows one question brings back.
pub const MOST_ROWS: usize = 20;

/// The codes Spotify's page names its questions by, as the last answer reported them. They
/// change with the player's version, and the script reads them again when one is refused.
static SPOTIFY_CODES: Mutex<Option<Value>> = Mutex::new(None);

struct Target {
    port: u16,
    /// What the browser's user agent says when it is this player.
    agent: &'static str,
    /// Where the player's own page lives.
    page: &'static str,
    /// What the address of that page ends with, for a page that is a file of the player's
    /// program (Qobuz) and so begins like every other file. Empty when the beginning tells.
    page_end: &'static str,
    script: &'static str,
    /// The script that asks the player's catalog.
    catalog: &'static str,
    /// The script that presses the player's own controls.
    control: &'static str,
}

/// For a player that is a web page in a browser window: has the page behave as one that is on
/// show while this connection lasts (`cdp::Page::as_on_show`), so a track loads and starts in a
/// window that is behind another or minimized. A browser that refuses is asked the rest all the
/// same: the window may well be on show.
async fn on_show(provider: ProviderKind, page: &mut cdp::Page) {
    if web_page(provider).is_some()
        && let Err(error) = page.as_on_show().await
    {
        log::debug!(target: "orca::players", "{provider:?}: the page was not made to behave as one on show: {error}");
    }
}

/// One press of a player's own control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Control {
    Play,
    Pause,
    /// To this position in milliseconds.
    Seek(u32),
    /// The player's own volume, 0 to 1.
    Volume(f32),
    /// Reads the player's own volume.
    Level,
    /// The player's own mute. Only a player that is a web page is muted through its page
    /// (YouTube Music, Apple Music, SoundCloud): its sound plays
    /// from the browser, whose mixer entry other pages share.
    Mute(bool),
}

/// A question to a player's own catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question<'a> {
    /// A text search, best hit first, at most this many rows.
    Search(&'a str, usize),
    /// One track by its id in this catalog. The caller has checked that it is a track id.
    Id(&'a str),
}

fn target(provider: ProviderKind) -> Option<Target> {
    match provider {
        ProviderKind::Spotify => Some(Target {
            port: 43122,
            agent: "Spotify/",
            page: "https://xpui.app.spotify.com/",
            page_end: "",
            script: include_str!(concat!(env!("OUT_DIR"), "/spotify.js")),
            catalog: include_str!(concat!(env!("OUT_DIR"), "/spotify-catalog.js")),
            control: include_str!(concat!(env!("OUT_DIR"), "/spotify-control.js")),
        }),
        ProviderKind::Tidal => Some(Target {
            port: 43121,
            agent: "TIDAL/",
            page: "https://desktop.tidal.com/",
            page_end: "",
            script: include_str!(concat!(env!("OUT_DIR"), "/tidal.js")),
            catalog: include_str!(concat!(env!("OUT_DIR"), "/tidal-catalog.js")),
            control: include_str!(concat!(env!("OUT_DIR"), "/tidal-control.js")),
        }),
        // YouTube Music is a web page. Orca opens it in Microsoft Edge in app mode, with its own
        // profile, and the page is told apart by its address. Any Chromium names itself so.
        ProviderKind::YoutubeMusic => Some(Target {
            port: 43123,
            agent: "Chrome/",
            page: YOUTUBE_MUSIC,
            page_end: "",
            script: include_str!(concat!(env!("OUT_DIR"), "/youtube-music.js")),
            catalog: include_str!(concat!(env!("OUT_DIR"), "/youtube-music-catalog.js")),
            control: include_str!(concat!(env!("OUT_DIR"), "/youtube-music-control.js")),
        }),
        // Qobuz shows a file of its own program. The browser names itself as Qobuz, which no
        // other program on the port would.
        ProviderKind::Qobuz => Some(Target {
            port: 43124,
            agent: "Qobuz/",
            page: "file:///",
            page_end: "/resources/app/app.html",
            script: include_str!(concat!(env!("OUT_DIR"), "/qobuz.js")),
            catalog: include_str!(concat!(env!("OUT_DIR"), "/qobuz-catalog.js")),
            control: include_str!(concat!(env!("OUT_DIR"), "/qobuz-control.js")),
        }),
        // Apple Music is a web page too, opened the way YouTube Music's is, in a profile of its
        // own that keeps the listener's sign-in.
        ProviderKind::AppleMusic => Some(Target {
            port: 43125,
            agent: "Chrome/",
            page: APPLE_MUSIC,
            page_end: "",
            script: include_str!(concat!(env!("OUT_DIR"), "/apple-music.js")),
            catalog: include_str!(concat!(env!("OUT_DIR"), "/apple-music-catalog.js")),
            control: include_str!(concat!(env!("OUT_DIR"), "/apple-music-control.js")),
        }),
        // SoundCloud is a web page too, opened the same way, in a profile of its own that keeps
        // the listener's sign-in.
        ProviderKind::SoundCloud => Some(Target {
            port: 43126,
            agent: "Chrome/",
            page: SOUNDCLOUD,
            page_end: "",
            script: include_str!(concat!(env!("OUT_DIR"), "/soundcloud.js")),
            catalog: include_str!(concat!(env!("OUT_DIR"), "/soundcloud-catalog.js")),
            control: include_str!(concat!(env!("OUT_DIR"), "/soundcloud-control.js")),
        }),
        _ => None,
    }
}

/// The loopback port Orca gives this player for its debugging port.
pub fn port(provider: ProviderKind) -> Option<u16> {
    target(provider).map(|t| t.port)
}

/// Where YouTube Music lives, and the address its window opens at.
pub const YOUTUBE_MUSIC: &str = "https://music.youtube.com/";
/// Where Apple Music's web player lives, and the address its window opens at.
pub const APPLE_MUSIC: &str = "https://music.apple.com/";
/// Where SoundCloud's web player lives, and the address its window opens at.
pub const SOUNDCLOUD: &str = "https://soundcloud.com/";

/// The address of a player that is a web page in a browser window of Orca's, and the name of
/// the folder its browser profile is kept in. `None` for a player that is a program.
pub fn web_page(provider: ProviderKind) -> Option<(&'static str, &'static str)> {
    match provider {
        ProviderKind::YoutubeMusic => Some((YOUTUBE_MUSIC, "youtube-music")),
        ProviderKind::AppleMusic => Some((APPLE_MUSIC, "apple-music")),
        ProviderKind::SoundCloud => Some((SOUNDCLOUD, "soundcloud")),
        _ => None,
    }
}

/// The arguments that start the player with its debugging port. For YouTube Music they also
/// open the page as an app window of its own, in a browser profile of its own: a browser that
/// runs already would otherwise take the request into its own window and ignore the port, and
/// Edge and Chrome refuse the port on the listener's everyday profile. The window may start a
/// track without a click in it first: it is a player that Orca presses play on, and a browser
/// otherwise holds back the sound of a page nobody clicked in (seen in the test machine on
/// 2026-12-15: a fresh page left the track loaded and not started).
pub fn arguments(provider: ProviderKind) -> Option<Vec<String>> {
    let port = port(provider)?;
    let mut out = vec![format!("--remote-debugging-port={port}")];
    if let Some((page, _)) = web_page(provider) {
        let profile = web_profile(provider)?;
        out.extend([
            format!("--user-data-dir={}", profile.display()),
            format!("--app={page}"),
            "--autoplay-policy=no-user-gesture-required".to_owned(),
            "--no-first-run".to_owned(),
            "--no-default-browser-check".to_owned(),
        ]);
    }
    Some(out)
}

/// The browser profile of Orca's window for a player that is a web page: the listener's sign-in
/// to that service, the page's settings, nothing else. It is a folder of its own beside Orca's
/// data and not inside the program, so it is there after Orca is closed, started again or
/// updated, and the listener stays signed in. Each such player has its own.
pub fn web_profile(provider: ProviderKind) -> Option<PathBuf> {
    let (_, folder) = web_page(provider)?;
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("org.watchthelight.orca")
            .join(folder),
    )
}

/// Where the player's program is for this user: the installed program, or for a Spotify from the
/// Microsoft Store the name Windows keeps for it among the user's app aliases. A start through
/// that name passes the argument on, as measured with Spotify 1.3.13 from the Store. YouTube
/// Music opens in Microsoft Edge, which every Windows 10 and 11 has, or else in Google Chrome.
pub fn program_path(provider: ProviderKind) -> Option<PathBuf> {
    let places = match provider {
        ProviderKind::Spotify => vec![
            PathBuf::from(std::env::var_os("APPDATA")?).join("Spotify").join("Spotify.exe"),
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("Microsoft")
                .join("WindowsApps")
                .join("Spotify.exe"),
        ],
        ProviderKind::Tidal => {
            vec![PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("TIDAL").join("TIDAL.exe")]
        }
        // The program in this folder starts the newest version beside it and passes its
        // arguments on (Qobuz 8.3.0 from qobuz.com, 2026-12-15).
        ProviderKind::Qobuz => {
            vec![PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Qobuz").join("Qobuz.exe")]
        }
        ProviderKind::YoutubeMusic | ProviderKind::AppleMusic | ProviderKind::SoundCloud => {
            let under = |root: &str, parts: &[&str]| {
                std::env::var_os(root).map(|root| {
                    parts.iter().fold(PathBuf::from(root), |path, part| path.join(part))
                })
            };
            let edge = ["Microsoft", "Edge", "Application", "msedge.exe"];
            let chrome = ["Google", "Chrome", "Application", "chrome.exe"];
            [
                under("ProgramFiles(x86)", &edge),
                under("ProgramFiles", &edge),
                under("ProgramFiles", &chrome),
                under("ProgramFiles(x86)", &chrome),
                under("LOCALAPPDATA", &chrome),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
        _ => return None,
    };
    // An app alias is a link of a kind that cannot be opened as a file, so its entry is asked
    // for, not the file behind it.
    places.into_iter().find(|path| std::fs::symlink_metadata(path).is_ok())
}

/// Checks that the port is the player's, and returns the id of the player's own page.
async fn page_of(target: &Target) -> Result<String, AttachError> {
    let version = cdp::get_json(target.port, "/json/version").await?;
    let agent = version.get("User-Agent").and_then(Value::as_str).unwrap_or_default();
    if !agent.contains(target.agent) {
        return Err(AttachError::Wrong("another program holds the port".into()));
    }
    let list = cdp::get_json(target.port, "/json/list").await?;
    matching_page(target, &list)
}

fn matching_page(target: &Target, list: &Value) -> Result<String, AttachError> {
    let mut pages = list.as_array().into_iter().flatten().filter(|entry| {
        entry["type"] == "page"
            && entry["url"]
                .as_str()
                .is_some_and(|url| url.starts_with(target.page) && url.ends_with(target.page_end))
    });
    let id = pages
        .next()
        .and_then(|entry| entry["id"].as_str())
        .filter(|id| !id.is_empty())
        .ok_or_else(|| AttachError::Wrong("the player shows no page of its own yet".into()))?;
    // Chromium does not promise stable ordering. Never switch controls
    // or a restart to another tab just because it moved to the front.
    if matches!(target.page, YOUTUBE_MUSIC | APPLE_MUSIC | SOUNDCLOUD) && pages.next().is_some() {
        return Err(AttachError::Refused("Close extra player tabs and try again.".into()));
    }
    Ok(id.to_owned())
}

/// Opening a closed app is fine. Do not create another window when the
/// browser is slow or the player has more than one possible target.
#[cfg(windows)]
pub(crate) async fn web_open(provider: ProviderKind) -> Result<bool, AttachError> {
    let target = target(provider).ok_or(AttachError::Closed)?;
    match page_of(&target).await {
        Ok(_) => Ok(true),
        Err(AttachError::Closed | AttachError::Wrong(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Whether the player runs with its debugging port and shows its page.
pub async fn reachable(provider: ProviderKind) -> bool {
    match target(provider) {
        Some(target) => page_of(&target).await.is_ok(),
        None => false,
    }
}

/// The script that finds Qobuz's table of modules.
const QOBUZ_MODULES: &str = include_str!(concat!(env!("OUT_DIR"), "/qobuz-modules.js"));
/// What a script says when the table is not in the page yet: a page that just started, or one
/// that the app loaded again.
/// Most presses a script may ask for in one request, and the pause after each before it is
/// asked again.
const MOST_PRESSES: usize = 8;
const PRESS_SETTLE: Duration = Duration::from_millis(350);

/// The point a script asks the browser to press: `{"ok": false, "press": [x, y]}`, or with
/// `"how": "move"` only to put the pointer there (a control that opens when the pointer is over
/// it). The last is whether it is only a move. A point that is not a finite place inside a page
/// of a plausible size is no request.
fn press_point(answer: &Value) -> Option<(f64, f64, bool)> {
    if answer.get("ok").and_then(Value::as_bool) != Some(false) {
        return None;
    }
    let point = answer.get("press")?.as_array()?;
    let [x, y] = point.as_slice() else { return None };
    let (x, y) = (x.as_f64()?, y.as_f64()?);
    let inside = |at: f64| at.is_finite() && (0.0..=8000.0).contains(&at);
    let only_move = answer.get("how").and_then(Value::as_str) == Some("move");
    (inside(x) && inside(y)).then_some((x, y, only_move))
}

const NOT_HANDED: &str = "were not handed over";
/// What handing the table over may take: a few questions to the port.
const HAND_PATIENCE: Duration = Duration::from_secs(4);

/// Hands the Qobuz page its own table of loaded modules, as a variable of the page that the
/// other scripts read. The page keeps its functions closed inside its bundle. One of them is
/// reachable from the page (`anchor` in `qobuz-modules.js`), the debugging port names the
/// variables that function closes over, and the page's side of the script keeps the one that
/// is the table (`Page::hand_over`). Returns whether the table is there.
async fn hand_modules(page: &mut cdp::Page) -> Result<bool, AttachError> {
    let body = script_body(QOBUZ_MODULES);
    let anchor = format!("({body})(\"anchor\")");
    let pick = format!("function () {{ return ({body})(\"pick\", this); }}");
    Ok(page.hand_over(&anchor, &pick, HAND_PATIENCE).await?.is_some())
}

/// Evaluates a script's call and returns its answer. A Qobuz script that finds the table of
/// modules missing is handed it, and asked once more.
async fn ask(
    provider: ProviderKind,
    page: &mut cdp::Page,
    expression: &str,
    patience: Duration,
) -> Result<Value, AttachError> {
    let mut answer = page.evaluate(expression, patience).await?;
    // SoundCloud's page, signed out, answers a pressed button that a script made with its
    // sign-in box. Its script says where the button is and is asked again once it was pressed.
    if provider == ProviderKind::SoundCloud {
        for _ in 0..MOST_PRESSES {
            let Some((x, y, only_move)) = press_point(&answer) else { break };
            if only_move {
                page.move_to(x, y).await?;
            } else {
                page.press_at(x, y).await?;
            }
            tokio::time::sleep(PRESS_SETTLE).await;
            answer = page.evaluate(expression, patience).await?;
        }
    }
    let missing = provider == ProviderKind::Qobuz
        && answer.get("ok").and_then(Value::as_bool) == Some(false)
        && answer.get("why").and_then(Value::as_str).is_some_and(|why| why.contains(NOT_HANDED));
    if !missing {
        return Ok(answer);
    }
    if !hand_modules(page).await? {
        return Err(AttachError::Refused("the modules of the app were not found".into()));
    }
    page.evaluate(expression, patience).await
}

/// Makes the player load the track with this id, paused. TIDAL is also moved to `start_ms`;
/// Spotify is left at the start, where a seek through the media controls can be read back.
/// The caller has checked that `id` is a track id.
///
/// Returns the length of the track in milliseconds where the page says it (TIDAL). TIDAL does
/// not always tell Windows the length of a track it has not played yet, so the page's word is
/// the one to check.
pub(crate) async fn load(
    provider: ProviderKind,
    id: &str,
    start_ms: u32,
) -> Result<Option<u32>, AttachError> {
    let target = target(provider).ok_or(AttachError::Closed)?;
    let page = page_of(&target).await?;
    let mut page = cdp::Page::open(target.port, &page).await?;
    on_show(provider, &mut page).await;
    let id = serde_json::to_string(id).map_err(|_| AttachError::Protocol("the id".into()))?;
    // YouTube Music without Premium plays an advertisement in front of many tracks, and so does
    // SoundCloud's page without the plan (30 seconds, seen 2026-12-17). Their scripts wait that
    // out, and are given the time for two of them.
    let advert = match provider {
        ProviderKind::YoutubeMusic => Some(LONG_ADVERT_PATIENCE),
        ProviderKind::SoundCloud => Some(ADVERT_PATIENCE),
        _ => None,
    };
    let (more, patience) = match advert {
        Some(wait) => (format!(", {}", wait.as_millis()), wait + Duration::from_secs(4)),
        None => (String::new(), SCRIPT_PATIENCE),
    };
    let expression = format!("({})({id}, {start_ms}{more})", script_body(target.script));
    let answer = ask(provider, &mut page, &expression, patience).await?;
    if answer.get("ok").and_then(Value::as_bool) == Some(true) {
        let length = answer.get("durationMs").and_then(Value::as_u64);
        return Ok(length.and_then(|ms| u32::try_from(ms).ok()).filter(|ms| *ms > 0));
    }
    let why = answer.get("why").and_then(Value::as_str).unwrap_or("the script gave no answer");
    Err(AttachError::Refused(why.chars().take(200).collect()))
}

/// Presses one of the player's own controls, through its page. Returns the player's own volume
/// where the request was about the volume.
pub(crate) async fn control(
    provider: ProviderKind,
    what: Control,
) -> Result<Option<f32>, AttachError> {
    let target = target(provider).ok_or(AttachError::Closed)?;
    let page = page_of(&target).await?;
    let mut page = cdp::Page::open(target.port, &page).await?;
    if matches!(what, Control::Play | Control::Seek(_)) {
        on_show(provider, &mut page).await;
    }
    let (op, value) = match what {
        Control::Play => ("play", 0.0),
        Control::Pause => ("pause", 0.0),
        Control::Seek(ms) => ("seek", f64::from(ms)),
        Control::Volume(level) => ("volume", f64::from(level.clamp(0.0, 1.0))),
        Control::Level => ("level", 0.0),
        Control::Mute(on) => ("mute", if on { 1.0 } else { 0.0 }),
    };
    let expression = format!("({})(\"{op}\", {value})", script_body(target.control));
    let answer = ask(provider, &mut page, &expression, CONTROL_PATIENCE).await?;
    if answer.get("ok").and_then(Value::as_bool) != Some(true) {
        let why = answer.get("why").and_then(Value::as_str).unwrap_or("the script gave no answer");
        return Err(AttachError::Refused(why.chars().take(200).collect()));
    }
    let level = answer.get("level").and_then(Value::as_f64);
    Ok(level.filter(|level| (0.0..=1.0).contains(level)).map(|level| level as f32))
}

/// Closes only the player page. The same profile may have other windows.
pub async fn close_browser(provider: ProviderKind) -> Result<(), AttachError> {
    if web_page(provider).is_none() {
        return Err(AttachError::Refused("only a window Orca opened is closed this way".into()));
    }
    let target = target(provider).ok_or(AttachError::Closed)?;
    close_web_page(&target).await
}

async fn close_web_page(target: &Target) -> Result<(), AttachError> {
    let id = page_of(target).await?;
    let mut page = cdp::Page::open(target.port, &id).await?;
    page.close_page().await?;
    // A beforeunload dialog can keep the old player alive. Do not launch
    // another copy or claim a successful restart while it is still there.
    let gone = async {
        loop {
            tokio::time::sleep(Duration::from_millis(150)).await;
            match page_of(target).await {
                Err(AttachError::Closed | AttachError::Wrong(_)) => return Ok(()),
                Ok(current) if current != id => return Ok(()),
                Ok(_) => {}
                Err(error) => return Err(error),
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(6), gone).await.map_err(|_| AttachError::Timeout)?
}

/// What the player's page shows now, for a player that is watched through its page alone
/// (YouTube Music, Qobuz): `state`, `id`, `title`, `artists`, `album`, `durationMs`, `positionMs`,
/// `level` and `muted`, unchecked. The caller checks every field.
pub(crate) async fn page_state(provider: ProviderKind) -> Result<Value, AttachError> {
    let target = target(provider).ok_or(AttachError::Closed)?;
    let page = page_of(&target).await?;
    let mut page = cdp::Page::open(target.port, &page).await?;
    let expression = format!("({})(\"state\", 0)", script_body(target.control));
    let answer = ask(provider, &mut page, &expression, CONTROL_PATIENCE).await?;
    if answer.get("ok").and_then(Value::as_bool) != Some(true) {
        let why = answer.get("why").and_then(Value::as_str).unwrap_or("the script gave no answer");
        return Err(AttachError::Refused(why.chars().take(200).collect()));
    }
    Ok(answer)
}

/// Asks the player's own catalog, through its page. Each row is what the page said about one
/// track and is not checked here: `id`, `title`, `version`, `artists`, `album`, `albumId`,
/// `durationMs`, `isrc`, `explicit`, `year`, `cover`.
pub async fn lookup(
    provider: ProviderKind,
    question: Question<'_>,
) -> Result<Vec<Value>, AttachError> {
    let target = target(provider).ok_or(AttachError::Closed)?;
    let page = page_of(&target).await?;
    let mut page = cdp::Page::open(target.port, &page).await?;
    let (op, text, limit) = match question {
        Question::Search(text, limit) => ("search", text, limit.clamp(1, MOST_ROWS)),
        Question::Id(id) => ("id", id, 1),
    };
    let text = serde_json::to_string(text).map_err(|_| AttachError::Protocol("the text".into()))?;
    let known = match provider {
        ProviderKind::Spotify => SPOTIFY_CODES.lock().ok().and_then(|codes| codes.clone()),
        _ => None,
    }
    .unwrap_or(Value::Null);
    let expression =
        format!("({})(\"{op}\", {text}, {limit}, {known})", script_body(target.catalog));
    let answer = ask(provider, &mut page, &expression, LOOKUP_PATIENCE).await?;
    if answer.get("ok").and_then(Value::as_bool) != Some(true) {
        let why = answer.get("why").and_then(Value::as_str).unwrap_or("the script gave no answer");
        return Err(AttachError::Refused(why.chars().take(200).collect()));
    }
    if provider == ProviderKind::Spotify
        && let Some(codes) = answer.get("known").filter(|codes| codes_are_plain(codes))
        && let Ok(mut kept) = SPOTIFY_CODES.lock()
    {
        *kept = Some(codes.clone());
    }
    let rows = answer.get("tracks").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(rows.into_iter().take(MOST_ROWS).collect())
}

/// Asks the Spotify app about the listener's own library, through the app's own services
/// (`spotify-library.js`, decision 0015): `liked`, `like`, `playlists`, `albums`, `tracks`,
/// `find`, `artist`, `add` and `me`, each with its arguments as the script names them. The
/// answer is what the script returned, unchecked: the caller checks every field.
pub async fn spotify_library(op: &str, args: Value) -> Result<Value, AttachError> {
    if !op.bytes().all(|b| b.is_ascii_lowercase()) || op.len() > 12 {
        return Err(AttachError::Protocol("the request".into()));
    }
    let target = target(ProviderKind::Spotify).ok_or(AttachError::Closed)?;
    let page = page_of(&target).await?;
    let mut page = cdp::Page::open(target.port, &page).await?;
    let args =
        serde_json::to_string(&args).map_err(|_| AttachError::Protocol("the request".into()))?;
    let known = SPOTIFY_CODES.lock().ok().and_then(|codes| codes.clone()).unwrap_or(Value::Null);
    let expression = format!("({})(\"{op}\", {args}, {known})", script_body(SPOTIFY_LIBRARY));
    let answer = page.evaluate(&expression, LIBRARY_PATIENCE).await?;
    if answer.get("ok").and_then(Value::as_bool) != Some(true) {
        let why = answer.get("why").and_then(Value::as_str).unwrap_or("the script gave no answer");
        return Err(AttachError::Refused(why.chars().take(200).collect()));
    }
    if let Some(codes) = answer.get("known").filter(|codes| codes_are_plain(codes))
        && let Ok(mut kept) = SPOTIFY_CODES.lock()
    {
        // The library asks other questions than the catalog: both sets are kept.
        let mut merged = kept.clone().unwrap_or_else(|| Value::Object(Default::default()));
        if let (Some(into), Some(from)) = (merged.as_object_mut(), codes.as_object()) {
            for (name, code) in from {
                into.insert(name.clone(), code.clone());
            }
        }
        if codes_are_plain(&merged) {
            *kept = Some(merged);
        }
    }
    Ok(answer)
}

/// Which of these Spotify tracks are in the listener's Liked Songs. With `like`, first likes
/// the single track or takes the like back. The caller has checked that each id is a Spotify
/// track id. Returns one answer per id, as the app reads them after any change.
pub async fn spotify_liked(ids: &[String], like: Option<bool>) -> Result<Vec<bool>, AttachError> {
    let (op, args) = match like {
        Some(on) => ("like", serde_json::json!({ "ids": ids, "on": on })),
        None => ("liked", serde_json::json!({ "ids": ids })),
    };
    let answer = spotify_library(op, args).await?;
    let liked: Vec<bool> = answer
        .get("liked")
        .and_then(Value::as_array)
        .map(|list| list.iter().map(|v| v.as_bool() == Some(true)).collect())
        .unwrap_or_default();
    if liked.len() != ids.len() {
        return Err(AttachError::Protocol("the app answered for other tracks".into()));
    }
    Ok(liked)
}
/// The script that reads and changes Spotify's Liked Songs.
const SPOTIFY_LIBRARY: &str = include_str!(concat!(env!("OUT_DIR"), "/spotify-library.js"));

/// Whether what the page reported as its codes is safe to hand back into a script: a few
/// names, each with 64 hexadecimal digits.
fn codes_are_plain(codes: &Value) -> bool {
    codes.as_object().is_some_and(|map| {
        map.len() <= 16
            && map.iter().all(|(name, code)| {
                name.len() <= 40
                    && name.bytes().all(|b| b.is_ascii_alphanumeric())
                    && code.as_str().is_some_and(|code| {
                        code.len() == 64 && code.bytes().all(|b| b.is_ascii_hexdigit())
                    })
            })
    })
}

/// The script without the comment lines at its top, which an expression cannot start with
/// inside the parentheses the call is built from.
fn script_body(script: &str) -> &str {
    // Line by line with their endings, so a file with Windows line endings is cut at the same
    // place as one without.
    let start = script
        .split_inclusive('\n')
        .take_while(|line| line.starts_with("//") || line.trim().is_empty())
        .map(str::len)
        .sum::<usize>();
    script.get(start..).unwrap_or(script).trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYERS: [ProviderKind; 6] = [
        ProviderKind::Spotify,
        ProviderKind::Tidal,
        ProviderKind::YoutubeMusic,
        ProviderKind::Qobuz,
        ProviderKind::AppleMusic,
        ProviderKind::SoundCloud,
    ];

    #[test]
    fn a_script_with_windows_line_endings_starts_at_the_function() {
        let script = "// a header\r\n//\r\n// that ends with a word\r\n\r\nasync (a) => {\r\n  return a;\r\n}\r\n";
        assert_eq!(script_body(script), "async (a) => {\r\n  return a;\r\n}");
        let plain = script.replace("\r\n", "\n");
        assert_eq!(script_body(&plain), "async (a) => {\n  return a;\n}");
    }

    #[test]
    fn the_scripts_start_at_the_function() {
        for provider in PLAYERS {
            let target = target(provider).expect("both players have a target");
            for script in
                [target.script, target.catalog, target.control, SPOTIFY_LIBRARY, QOBUZ_MODULES]
            {
                assert!(script_body(script).starts_with("async ("), "{provider:?}");
                assert!(script_body(script).ends_with('}'), "{provider:?}");
            }
        }
    }

    /// A placeholder sits where a closed attach script is not present (the public build). It is
    /// well-formed but holds no request handling, so the content checks below skip it. The real
    /// scripts are verified where they live, in the private Orca-attach repository.
    fn is_placeholder(body: &str) -> bool {
        body.contains("closed source and is not part of this build")
    }

    #[test]
    fn a_press_is_asked_for_only_by_a_refusal_with_a_place_in_the_page() {
        use serde_json::json;
        assert_eq!(
            press_point(&json!({"ok": false, "press": [72, 934]})),
            Some((72.0, 934.0, false))
        );
        assert_eq!(
            press_point(&json!({"ok": false, "how": "move", "press": [5, 6]})),
            Some((5.0, 6.0, true))
        );
        assert_eq!(press_point(&json!({"ok": true, "press": [72, 934]})), None);
        assert_eq!(press_point(&json!({"ok": false, "press": [-5, 10]})), None);
        assert_eq!(press_point(&json!({"ok": false, "press": [1, 2, 3]})), None);
        assert_eq!(press_point(&json!({"ok": false, "press": ["a", 2]})), None);
        assert_eq!(press_point(&json!({"ok": false, "why": "no"})), None);
    }

    #[test]
    fn the_control_scripts_know_the_same_requests() {
        for provider in PLAYERS {
            let body = script_body(target(provider).expect("a target").control);
            if is_placeholder(body) {
                continue;
            }
            for op in ["play", "pause", "seek", "volume", "level"] {
                assert!(body.contains(&format!("op === \"{op}\"")), "{provider:?} {op}");
            }
            assert!(body.contains("catch"), "{provider:?} turns a throw into a refusal");
        }
    }

    #[test]
    fn each_player_has_its_own_port_and_argument() {
        let ports = PLAYERS.map(|provider| port(provider).expect("a port"));
        assert!(ports.iter().enumerate().all(|(i, a)| ports[i + 1..].iter().all(|b| a != b)));
        assert_eq!(
            arguments(ProviderKind::Tidal),
            Some(vec!["--remote-debugging-port=43121".into()])
        );
    }

    #[test]
    fn qobuz_is_told_by_the_file_its_page_is() {
        let target = target(ProviderKind::Qobuz).expect("a target");
        let own = "file:///D:/Programs/Qobuz/app-8.3.0-b028/resources/app/app.html";
        assert!(own.starts_with(target.page) && own.ends_with(target.page_end));
        let other = "file:///D:/Notes/page.html";
        assert!(!(other.starts_with(target.page) && other.ends_with(target.page_end)));
        assert_eq!(
            arguments(ProviderKind::Qobuz),
            Some(vec!["--remote-debugging-port=43124".into()])
        );
    }

    #[test]
    fn apple_music_opens_as_an_app_in_a_profile_that_is_kept() {
        let Some(all) = arguments(ProviderKind::AppleMusic) else { return };
        assert!(all.contains(&"--remote-debugging-port=43125".to_owned()));
        assert!(all.contains(&format!("--app={APPLE_MUSIC}")));
        let profile =
            all.iter().find_map(|a| a.strip_prefix("--user-data-dir=")).expect("a profile");
        assert!(profile.ends_with("apple-music"));
        // Its own folder: another player's window never shares the sign-in.
        let other = arguments(ProviderKind::YoutubeMusic).expect("arguments");
        assert!(!other.iter().any(|a| a.ends_with("apple-music")));
        // Nothing that would start the browser without its stored cookies.
        assert!(
            !all.iter()
                .any(|a| a.contains("incognito") || a.contains("inprivate") || a.contains("guest"))
        );
    }

    #[test]
    fn soundcloud_opens_as_an_app_in_a_profile_that_is_kept() {
        let Some(all) = arguments(ProviderKind::SoundCloud) else { return };
        assert!(all.contains(&"--remote-debugging-port=43126".to_owned()));
        assert!(all.contains(&format!("--app={SOUNDCLOUD}")));
        let profile =
            all.iter().find_map(|a| a.strip_prefix("--user-data-dir=")).expect("a profile");
        assert!(profile.ends_with("soundcloud"));
        for other in [ProviderKind::YoutubeMusic, ProviderKind::AppleMusic] {
            let other = arguments(other).expect("arguments");
            assert!(!other.iter().any(|a| a.ends_with("soundcloud")));
        }
        assert!(
            !all.iter()
                .any(|a| a.contains("incognito") || a.contains("inprivate") || a.contains("guest"))
        );
    }

    #[test]
    fn youtube_music_only_controls_one_unambiguous_player_page() {
        use serde_json::json;
        let player = target(ProviderKind::YoutubeMusic).expect("player");
        let mut list = json!([
            {"type": "page", "id": "other", "url": "https://music.youtube.com.example/"},
            {"type": "iframe", "id": "frame", "url": YOUTUBE_MUSIC},
            {"type": "page", "id": "login", "url": "https://accounts.google.com/"}
        ]);
        assert!(matches!(matching_page(&player, &list), Err(AttachError::Wrong(_))));
        let tab = json!({"type": "page", "id": "one", "url": "https://music.youtube.com/watch"});
        list.as_array_mut().expect("list").push(tab);
        assert_eq!(matching_page(&player, &list).expect("one page"), "one");
        list.as_array_mut()
            .expect("list")
            .push(json!({"type":"page","id":"two","url":YOUTUBE_MUSIC}));
        assert!(matches!(matching_page(&player, &list), Err(AttachError::Refused(_))));
    }

    #[test]
    fn youtube_music_opens_as_an_app_in_its_own_profile() {
        let Some(all) = arguments(ProviderKind::YoutubeMusic) else { return };
        assert_eq!(all[0], "--remote-debugging-port=43123");
        assert!(
            all.iter().any(|a| a.starts_with("--user-data-dir=") && a.ends_with("youtube-music"))
        );
        assert!(all.contains(&format!("--app={YOUTUBE_MUSIC}")));
        assert!(all.iter().all(|a| !a.contains('"')));
    }

    #[test]
    fn only_plain_codes_go_back_into_a_script() {
        let code = "ab".repeat(32);
        assert!(codes_are_plain(&serde_json::json!({ "searchTracks": code })));
        assert!(!codes_are_plain(&serde_json::json!({ "searchTracks": "\"); alert(1); (\"" })));
        assert!(!codes_are_plain(&serde_json::json!({ "a b": code })));
        assert!(!codes_are_plain(&serde_json::json!([code])));
    }

    #[tokio::test]
    async fn a_closed_port_is_told_apart() {
        // Nothing listens on port 9 of the loopback address.
        assert_eq!(cdp::get_json(9, "/json/version").await, Err(AttachError::Closed));
    }
}

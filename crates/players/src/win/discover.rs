// <wtl> project: orca | file: crates/players/src/win/discover.rs | author: watchthelight </wtl>
//! Which players are installed, running and reachable, and how to start one.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

use orca_protocol::ProviderKind;
use thiserror::Error;
use windows::Foundation::Uri;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as MediaSessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::System::Diagnostics::ProcessDiagnosticInfo;
use windows::System::{LaunchQuerySupportStatus, LaunchQuerySupportType, Launcher};
use windows::core::HSTRING;

use super::{link_scheme, owns_session, program, raw};
use crate::attach;

/// How far a player is within reach, from the furthest away to the closest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceState {
    /// Windows has no program registered for the player's link scheme and none is running.
    NotInstalled,
    /// Installed, not running.
    Installed,
    /// The program runs, but Windows lists no media session for it.
    Running,
    /// A media session exists: the player can be observed and steered.
    Available,
    /// A media session exists and reports playing.
    Playing,
    /// Windows could not be asked.
    Error,
}

/// What discovery found for one provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presence {
    pub provider: ProviderKind,
    pub state: PresenceState,
    /// The media session id, when there is one.
    pub session_id: Option<String>,
    /// What went wrong, for [`PresenceState::Error`].
    pub detail: Option<String>,
}

#[derive(Debug, Error)]
pub enum LaunchError {
    #[error("{0:?} is not a player this crate can start")]
    Unsupported(ProviderKind),
    #[error("Windows did not open the link")]
    Refused,
    #[error("system call failed: {0}")]
    Failed(String),
}

const PROVIDERS: [ProviderKind; 2] = [ProviderKind::Spotify, ProviderKind::Tidal];

struct Sessions {
    ids: Vec<(String, bool)>,
}

async fn media_sessions() -> windows::core::Result<Sessions> {
    let manager = MediaSessions::RequestAsync()?.await?;
    let mut ids = Vec::new();
    for session in manager.GetSessions()? {
        let id = session.SourceAppUserModelId()?.to_string();
        let playing = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .is_ok_and(|status| status == PlaybackStatus::Playing);
        ids.push((id, playing));
    }
    Ok(Sessions { ids })
}

fn running_programs() -> windows::core::Result<Vec<String>> {
    let mut names = Vec::new();
    for process in ProcessDiagnosticInfo::GetForProcesses()? {
        // A process that ended between the listing and this call has no name to give.
        if let Ok(name) = process.ExecutableFileName() {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// Whether Windows has a program registered for the player's link scheme.
async fn scheme_registered(provider: ProviderKind) -> windows::core::Result<bool> {
    let Some(scheme) = link_scheme(provider) else { return Ok(false) };
    let uri = Uri::CreateUri(&HSTRING::from(scheme))?;
    let status = Launcher::QueryUriSupportAsync(&uri, LaunchQuerySupportType::Uri)?.await?;
    Ok(status == LaunchQuerySupportStatus::Available
        || status == LaunchQuerySupportStatus::AppUnavailable)
}

/// Every supported player with how far it is within reach, at this moment.
pub async fn discover() -> Vec<Presence> {
    let sessions = media_sessions().await;
    let programs = running_programs();
    let mut out = Vec::new();
    for provider in PROVIDERS {
        let wanted = program(provider).unwrap_or_default();
        let running =
            programs.as_ref().map(|names| names.iter().any(|n| n.eq_ignore_ascii_case(wanted)));
        let mut found = Presence {
            provider,
            state: PresenceState::NotInstalled,
            session_id: None,
            detail: None,
        };
        match (&sessions, &running) {
            (Err(error), _) => {
                found.state = PresenceState::Error;
                found.detail = Some(format!("media sessions: {error}"));
            }
            (_, Err(error)) => {
                found.state = PresenceState::Error;
                found.detail = Some(format!("running programs: {error}"));
            }
            (Ok(sessions), Ok(running)) => {
                if let Some((id, playing)) =
                    sessions.ids.iter().find(|(id, _)| owns_session(provider, id))
                {
                    found.state =
                        if *playing { PresenceState::Playing } else { PresenceState::Available };
                    found.session_id = Some(id.clone());
                } else if *running {
                    found.state = PresenceState::Running;
                } else {
                    match scheme_registered(provider).await {
                        Ok(true) => found.state = PresenceState::Installed,
                        Ok(false) => {}
                        Err(error) => {
                            found.state = PresenceState::Error;
                            found.detail = Some(format!("link scheme query: {error}"));
                        }
                    }
                }
            }
        }
        out.push(found);
    }
    out.push(web_presence(ProviderKind::YoutubeMusic).await);
    out.push(web_presence(ProviderKind::AppleMusic).await);
    out.push(web_presence(ProviderKind::SoundCloud).await);
    out.push(qobuz_presence(programs.as_deref().unwrap_or_default()).await);
    out
}

/// How far Qobuz is within reach. Its app lists no media session, so its page says whether it
/// can be watched and steered. A Qobuz that runs without its debugging port only runs: Orca
/// cannot ask it anything until it is started again with the port.
async fn qobuz_presence(programs: &[String]) -> Presence {
    let provider = ProviderKind::Qobuz;
    let state = match attach::page_state(provider).await {
        Ok(answer) if answer.get("state").and_then(|s| s.as_str()) == Some("playing") => {
            PresenceState::Playing
        }
        Ok(_) => PresenceState::Available,
        Err(attach::AttachError::Closed) => {
            let wanted = program(provider).unwrap_or_default();
            if programs.iter().any(|name| name.eq_ignore_ascii_case(wanted)) {
                PresenceState::Running
            } else if attach::program_path(provider).is_some() {
                PresenceState::Installed
            } else {
                PresenceState::NotInstalled
            }
        }
        // The app is open and its page has not answered yet.
        Err(_) => PresenceState::Running,
    };
    Presence { provider, state, session_id: None, detail: None }
}

/// How far a player that is a web page is within reach (YouTube Music, Apple Music, SoundCloud). It runs
/// in a browser window of Orca's, and is told apart by its page on the debugging port, never by
/// a program name or a media session that other browser windows share.
async fn web_presence(provider: ProviderKind) -> Presence {
    let state = match attach::page_state(provider).await {
        Ok(answer) if answer.get("state").and_then(|s| s.as_str()) == Some("playing") => {
            PresenceState::Playing
        }
        Ok(_) => PresenceState::Available,
        Err(attach::AttachError::Closed) => {
            if attach::program_path(provider).is_some() {
                PresenceState::Installed
            } else {
                PresenceState::NotInstalled
            }
        }
        // The window is open but shows no page of its own yet, or the page did not answer.
        Err(_) => PresenceState::Running,
    };
    Presence { provider, state, session_id: None, detail: None }
}

/// Opens a link through Windows, the way a browser link opens.
pub(super) async fn open_link(link: &str) -> Result<(), LaunchError> {
    let launched = async {
        let uri = Uri::CreateUri(&HSTRING::from(link))?;
        Launcher::LaunchUriAsync(&uri)?.await
    }
    .await
    .map_err(|error| LaunchError::Failed(error.to_string()))?;
    if launched { Ok(()) } else { Err(LaunchError::Refused) }
}

/// Starts the player without loading a track. Where its program is found, it is started with
/// its debugging port on the loopback address, so that Orca can ask its page for an exact track
/// (`crate::attach`). Otherwise it is opened through its link scheme, as a browser link would.
/// A player that runs already is brought up as it is: it keeps running with or without the port.
///
/// The player opens behind the window that has the keyboard at this moment, which is Orca's
/// when the listener pressed "Open" there: the program is asked to show its window without
/// taking the keyboard, and where it takes it anyway its window is put behind and the
/// keyboard is given back ([`keep_behind`]).
pub async fn launch(provider: ProviderKind) -> Result<(), LaunchError> {
    let front = raw::foreground_window();
    let before = up_now(owner_of(provider, None));
    let started = start(provider).await?;
    keep_behind(provider, started, front, before);
    Ok(())
}

/// Starts the player. Returns the id of the process where this call made one.
async fn start(provider: ProviderKind) -> Result<Option<u32>, LaunchError> {
    if attach::web_page(provider).is_some() {
        return launch_web(provider).await;
    }
    if provider == ProviderKind::Qobuz {
        return launch_qobuz().await;
    }
    let scheme = link_scheme(provider).ok_or(LaunchError::Unsupported(provider))?;
    if !is_running(provider)
        && let Some(path) = attach::program_path(provider)
        && let Some(arguments) = attach::arguments(provider)
        && let Ok(process) = raw::start_program(&path, &arguments)
    {
        return Ok(Some(process));
    }
    open_link(scheme).await.map(|()| None)
}

/// How long after a start the player's window is waited for.
const BEHIND_WAIT: Duration = Duration::from_secs(25);
/// How long after its window came up the keyboard is still taken back from the player. A
/// player that has it when this is over is asked for it until it is given back, or until
/// `BEHIND_WAIT` is over: Spotify, started cold, kept it through 86 tries in 4 s once
/// (docs/evidence/e2e/open-behind.md).
const BEHIND_HOLD: Duration = Duration::from_secs(4);
/// How often the windows are looked at in that time.
const BEHIND_LOOK: Duration = Duration::from_millis(30);

/// Whose windows a started player's are: the program's, or for YouTube Music the one browser
/// process Orca started, since other browser windows share the program's name.
fn owner_of(provider: ProviderKind, process: Option<u32>) -> Option<raw::Owner<'static>> {
    match (provider, process) {
        (
            ProviderKind::YoutubeMusic | ProviderKind::AppleMusic | ProviderKind::SoundCloud,
            Some(process),
        ) => Some(raw::Owner::Process(process)),
        (
            ProviderKind::YoutubeMusic | ProviderKind::AppleMusic | ProviderKind::SoundCloud,
            None,
        ) => None,
        _ => program(provider).map(raw::Owner::Program),
    }
}

/// The windows of `owner` that are up: on show and not minimized.
fn up_now(owner: Option<raw::Owner<'_>>) -> Vec<isize> {
    owner
        .map(raw::windows_of)
        .unwrap_or_default()
        .into_iter()
        .filter(|window| window.shown && !window.minimized)
        .map(|window| window.hwnd)
        .collect()
}

/// What one look at the windows asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Behind {
    /// Nothing to do.
    Leave,
    /// The player's windows go behind this window, which keeps the keyboard it has.
    Place(isize),
    /// The player took the keyboard: its windows go behind this window, which gets it back.
    GiveBack(isize),
}

/// Decides one look. `fresh` are the player's windows that came up since the start, `active`
/// is the window that has the keyboard now, `kept` the last window that had it and was not the
/// player's, and `placed` whether the player's windows were put behind once already.
fn behind_step(fresh: &[isize], active: isize, kept: isize, placed: bool) -> Behind {
    if fresh.is_empty() || kept == 0 {
        Behind::Leave
    } else if fresh.contains(&active) {
        Behind::GiveBack(kept)
    } else if active == kept && !placed {
        Behind::Place(kept)
    } else {
        Behind::Leave
    }
}

/// Whether the watch is over: the player's window has been up for the hold, and the player
/// does not have the keyboard.
fn behind_over(up_for: Duration, player_has_keyboard: bool) -> bool {
    up_for > BEHIND_HOLD && !player_has_keyboard
}

/// Watches for the windows of a player that was just started, and keeps them behind the
/// window that had the keyboard. The window that had it is followed: when the listener goes
/// on to another window themselves, that one is the one that keeps the keyboard. A window of
/// the player that was up before the start is left alone. Ends a few seconds after the
/// player's window came up, once the player does not have the keyboard. Runs on its own task.
fn keep_behind(provider: ProviderKind, process: Option<u32>, front: isize, before: Vec<isize>) {
    let Some(owner) = owner_of(provider, process) else { return };
    tokio::spawn(async move {
        let until = tokio::time::Instant::now() + BEHIND_WAIT;
        let mut kept = front;
        let mut seen: Option<tokio::time::Instant> = None;
        let mut placed = false;
        while tokio::time::Instant::now() < until {
            let fresh: Vec<isize> =
                up_now(Some(owner)).into_iter().filter(|window| !before.contains(window)).collect();
            let active = raw::foreground_window();
            if active != 0 && !fresh.contains(&active) {
                kept = active;
            }
            if !fresh.is_empty() {
                let since = *seen.get_or_insert_with(tokio::time::Instant::now);
                if behind_over(since.elapsed(), fresh.contains(&active)) {
                    return;
                }
            }
            match behind_step(&fresh, active, kept, placed) {
                Behind::Leave => {}
                Behind::Place(front) => {
                    for window in &fresh {
                        raw::place_behind(*window, front);
                    }
                    placed = true;
                }
                Behind::GiveBack(front) => {
                    for window in &fresh {
                        raw::place_behind(*window, front);
                    }
                    let back = raw::focus_window(front);
                    if !back {
                        raw::ask_focus(front);
                    }
                    placed = true;
                    log::info!(
                        target: "orca::players",
                        "{provider:?} took the keyboard as it opened; given back at once: {back}"
                    );
                }
            }
            tokio::time::sleep(BEHIND_LOOK).await;
        }
    });
}

fn is_running(provider: ProviderKind) -> bool {
    let wanted = program(provider).unwrap_or_default();
    running_programs().is_ok_and(|names| names.iter().any(|name| name.eq_ignore_ascii_case(wanted)))
}

/// Starts the Qobuz app with its debugging port. An app that runs already is left as it is,
/// with or without the port: only one runs at a time, and a second start would hand over to
/// the first and change nothing. Without the port it is started again by [`restart`], on the
/// listener's word.
async fn launch_qobuz() -> Result<Option<u32>, LaunchError> {
    let provider = ProviderKind::Qobuz;
    if is_running(provider) {
        return Ok(None);
    }
    let path = attach::program_path(provider)
        .ok_or_else(|| LaunchError::Failed("the Qobuz app was not found".into()))?;
    let arguments = attach::arguments(provider).ok_or(LaunchError::Unsupported(provider))?;
    raw::start_program(&path, &arguments)
        .map(Some)
        .map_err(|error| LaunchError::Failed(error.to_string()))
}

/// Opens a player that is a web page in a browser window of Orca's: Microsoft Edge in app mode,
/// in the player's own profile, with its debugging port. A window that is open already is left
/// as it is; a second start would open a second window in the same browser.
async fn launch_web(provider: ProviderKind) -> Result<Option<u32>, LaunchError> {
    if attach::reachable(provider).await {
        return Ok(None);
    }
    let path = attach::program_path(provider)
        .ok_or_else(|| LaunchError::Failed("Microsoft Edge was not found".into()))?;
    let arguments = attach::arguments(provider)
        .ok_or_else(|| LaunchError::Failed("no folder for the window's profile".into()))?;
    let pid = raw::start_program(&path, &arguments)
        .map_err(|error| LaunchError::Failed(error.to_string()))?;
    raw::web_started(provider, pid);
    Ok(Some(pid))
}

/// Opens Liminal's window (attach/liminal_window.rs): Edge in app mode, in a profile of Orca's
/// own, with its debugging port. A window that is open already is left as it is.
pub async fn open_liminal_window() -> Result<(), LaunchError> {
    if attach::liminal_window::reachable().await {
        return Ok(());
    }
    let path = attach::liminal_window::program()
        .ok_or_else(|| LaunchError::Failed("Microsoft Edge was not found".into()))?;
    let arguments = attach::liminal_window::arguments()
        .ok_or_else(|| LaunchError::Failed("no folder for the window's profile".into()))?;
    raw::start_program(&path, &arguments)
        .map(|_| ())
        .map_err(|error| LaunchError::Failed(error.to_string()))
}

/// Closes the player and starts it again with its debugging port. This ends what the player is
/// playing, so it is only done when the listener asks for it.
pub async fn restart(provider: ProviderKind) -> Result<(), LaunchError> {
    if attach::web_page(provider).is_some() {
        // Only the browser Orca opened is closed, through its own port. It closes as a browser
        // does when its last window is closed, so what it keeps (the sign-in) is written first.
        if attach::close_browser(provider).await.is_ok() {
            for _ in 0..40 {
                if !attach::reachable(provider).await {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        }
        return launch(provider).await;
    }
    let name = program(provider).ok_or(LaunchError::Unsupported(provider))?;
    if attach::program_path(provider).is_none() {
        return Err(LaunchError::Failed("the player's program was not found".into()));
    }
    // CREATE_NO_WINDOW: no console window flashes up.
    let ended = Command::new("taskkill")
        .args(["/IM", name, "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .status();
    if let Err(error) = ended {
        return Err(LaunchError::Failed(format!("the player could not be closed: {error}")));
    }
    for _ in 0..40 {
        if !is_running(provider) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    launch(provider).await
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{BEHIND_HOLD, Behind, behind_over, behind_step};

    #[test]
    fn the_watch_ends_only_when_the_player_has_let_go() {
        let short = Duration::from_millis(500);
        let long = BEHIND_HOLD + Duration::from_millis(1);
        assert!(!behind_over(short, false));
        assert!(!behind_over(short, true));
        // Past the hold with the keyboard still at the player: it goes on asking.
        assert!(!behind_over(long, true));
        assert!(behind_over(long, false));
    }

    #[test]
    fn a_player_that_takes_the_keyboard_gives_it_back() {
        let (orca, player, other) = (10, 20, 30);
        // No window of the player yet, or nothing had the keyboard: nothing to do.
        assert_eq!(behind_step(&[], orca, orca, false), Behind::Leave);
        assert_eq!(behind_step(&[player], player, 0, false), Behind::Leave);
        // It came up and left the keyboard alone: put behind once, then left.
        assert_eq!(behind_step(&[player], orca, orca, false), Behind::Place(orca));
        assert_eq!(behind_step(&[player], orca, orca, true), Behind::Leave);
        // It took the keyboard: behind, and the keyboard goes back, every time it does.
        assert_eq!(behind_step(&[player], player, orca, false), Behind::GiveBack(orca));
        assert_eq!(behind_step(&[player], player, orca, true), Behind::GiveBack(orca));
        // The listener went on to another window: that one is what the player stays behind.
        assert_eq!(behind_step(&[player], player, other, true), Behind::GiveBack(other));
    }
}

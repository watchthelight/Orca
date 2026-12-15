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
    out.push(youtube_music_presence().await);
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

/// How far YouTube Music is within reach. It runs in a browser window of Orca's, and is told
/// apart by its page on the debugging port, never by a program name or a media session that
/// other browser windows share.
async fn youtube_music_presence() -> Presence {
    let provider = ProviderKind::YoutubeMusic;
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
pub async fn launch(provider: ProviderKind) -> Result<(), LaunchError> {
    if provider == ProviderKind::YoutubeMusic {
        return launch_youtube_music().await;
    }
    if provider == ProviderKind::Qobuz {
        return launch_qobuz().await;
    }
    let scheme = link_scheme(provider).ok_or(LaunchError::Unsupported(provider))?;
    if !is_running(provider)
        && let Some(path) = attach::program_path(provider)
        && let Some(arguments) = attach::arguments(provider)
        && raw::start_program(&path, &arguments).is_ok()
    {
        return Ok(());
    }
    open_link(scheme).await
}

fn is_running(provider: ProviderKind) -> bool {
    let wanted = program(provider).unwrap_or_default();
    running_programs().is_ok_and(|names| names.iter().any(|name| name.eq_ignore_ascii_case(wanted)))
}

/// Starts the Qobuz app with its debugging port. An app that runs already is left as it is,
/// with or without the port: only one runs at a time, and a second start would hand over to
/// the first and change nothing. Without the port it is started again by [`restart`], on the
/// listener's word.
async fn launch_qobuz() -> Result<(), LaunchError> {
    let provider = ProviderKind::Qobuz;
    if is_running(provider) {
        return Ok(());
    }
    let path = attach::program_path(provider)
        .ok_or_else(|| LaunchError::Failed("the Qobuz app was not found".into()))?;
    let arguments = attach::arguments(provider).ok_or(LaunchError::Unsupported(provider))?;
    raw::start_program(&path, &arguments).map_err(|error| LaunchError::Failed(error.to_string()))
}

/// Opens YouTube Music in a browser window of Orca's: Microsoft Edge in app mode, in its own
/// profile, with its debugging port. A window that is open already is left as it is; a second
/// start would open a second window in the same browser.
async fn launch_youtube_music() -> Result<(), LaunchError> {
    let provider = ProviderKind::YoutubeMusic;
    if attach::reachable(provider).await {
        return Ok(());
    }
    let path = attach::program_path(provider)
        .ok_or_else(|| LaunchError::Failed("Microsoft Edge was not found".into()))?;
    let arguments = attach::arguments(provider)
        .ok_or_else(|| LaunchError::Failed("no folder for the window's profile".into()))?;
    raw::start_program(&path, &arguments).map_err(|error| LaunchError::Failed(error.to_string()))
}

/// Closes the player and starts it again with its debugging port. This ends what the player is
/// playing, so it is only done when the listener asks for it.
pub async fn restart(provider: ProviderKind) -> Result<(), LaunchError> {
    if provider == ProviderKind::YoutubeMusic {
        // Only the browser Orca opened is closed, through its own port.
        if attach::close_browser(provider).await.is_ok() {
            for _ in 0..40 {
                if !attach::reachable(provider).await {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        }
        return launch_youtube_music().await;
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

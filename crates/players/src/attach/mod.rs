// <wtl> project: orca | file: crates/players/src/attach/mod.rs | author: watchthelight </wtl>
//! Loading an exact track by asking the player's own page for it.
//!
//! Spotify and TIDAL are browser applications. Started with a debugging port, each lets a
//! program on the same machine run script in its page. Orca uses that for one thing: to make
//! the player load one track, paused. TIDAL's link scheme cannot do that: it starts the track's
//! album from its first item (docs/decisions/0007-attach-to-the-players.md).
//!
//! The port listens on the loopback address only and Orca opens it only when it starts the
//! player itself. A player that runs without the port is driven as before, through its link.
//! Nothing is read from the page except what the script returns: whether the load worked, the
//! title and the length. No cookie, token or account detail is asked for.

mod cdp;

use std::path::PathBuf;
use std::time::Duration;

use orca_protocol::ProviderKind;
use serde_json::Value;

pub use cdp::AttachError;

/// What the script may take: finding the track, loading it, the first seek.
const SCRIPT_PATIENCE: Duration = Duration::from_secs(14);

struct Target {
    port: u16,
    /// What the browser's user agent says when it is this player.
    agent: &'static str,
    /// Where the player's own page lives.
    page: &'static str,
    script: &'static str,
}

fn target(provider: ProviderKind) -> Option<Target> {
    match provider {
        ProviderKind::Spotify => Some(Target {
            port: 43122,
            agent: "Spotify/",
            page: "https://xpui.app.spotify.com/",
            script: include_str!("spotify.js"),
        }),
        ProviderKind::Tidal => Some(Target {
            port: 43121,
            agent: "TIDAL/",
            page: "https://desktop.tidal.com/",
            script: include_str!("tidal.js"),
        }),
        _ => None,
    }
}

/// The loopback port Orca gives this player for its debugging port.
pub fn port(provider: ProviderKind) -> Option<u16> {
    target(provider).map(|t| t.port)
}

/// The argument that makes the player open its debugging port.
pub fn argument(provider: ProviderKind) -> Option<String> {
    port(provider).map(|port| format!("--remote-debugging-port={port}"))
}

/// Where the player's program is for this user: the installed program, or for a Spotify from the
/// Microsoft Store the name Windows keeps for it among the user's app aliases. A start through
/// that name passes the argument on, as measured with Spotify 1.3.13 from the Store.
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
    list.as_array()
        .into_iter()
        .flatten()
        .find(|entry| {
            entry.get("type").and_then(Value::as_str) == Some("page")
                && entry
                    .get("url")
                    .and_then(Value::as_str)
                    .is_some_and(|url| url.starts_with(target.page))
        })
        .and_then(|entry| entry.get("id").and_then(Value::as_str))
        .map(str::to_owned)
        .ok_or_else(|| AttachError::Wrong("the player shows no page of its own yet".into()))
}

/// Whether the player runs with its debugging port and shows its page.
pub async fn reachable(provider: ProviderKind) -> bool {
    match target(provider) {
        Some(target) => page_of(&target).await.is_ok(),
        None => false,
    }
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
    let id = serde_json::to_string(id).map_err(|_| AttachError::Protocol("the id".into()))?;
    let expression = format!("({})({id}, {start_ms})", script_body(target.script));
    let answer = page.evaluate(&expression, SCRIPT_PATIENCE).await?;
    if answer.get("ok").and_then(Value::as_bool) == Some(true) {
        let length = answer.get("durationMs").and_then(Value::as_u64);
        return Ok(length.and_then(|ms| u32::try_from(ms).ok()).filter(|ms| *ms > 0));
    }
    let why = answer.get("why").and_then(Value::as_str).unwrap_or("the script gave no answer");
    Err(AttachError::Refused(why.chars().take(200).collect()))
}

/// The script without the comment lines at its top, which an expression cannot start with
/// inside the parentheses the call is built from.
fn script_body(script: &str) -> &str {
    let start = script
        .lines()
        .take_while(|line| line.starts_with("//") || line.trim().is_empty())
        .map(|line| line.len() + 1)
        .sum::<usize>();
    script.get(start..).unwrap_or(script).trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scripts_start_at_the_function() {
        for provider in [ProviderKind::Spotify, ProviderKind::Tidal] {
            let target = target(provider).expect("both players have a target");
            assert!(script_body(target.script).starts_with("async ("), "{provider:?}");
            assert!(script_body(target.script).ends_with('}'), "{provider:?}");
        }
    }

    #[test]
    fn each_player_has_its_own_port_and_argument() {
        assert_ne!(port(ProviderKind::Spotify), port(ProviderKind::Tidal));
        assert_eq!(argument(ProviderKind::Tidal).as_deref(), Some("--remote-debugging-port=43121"));
    }

    #[tokio::test]
    async fn a_closed_port_is_told_apart() {
        // Nothing listens on port 9 of the loopback address.
        assert_eq!(cdp::get_json(9, "/json/version").await, Err(AttachError::Closed));
    }
}

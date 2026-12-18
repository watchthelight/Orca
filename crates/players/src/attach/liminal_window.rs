// <wtl> project: orca | file: crates/players/src/attach/liminal_window.rs | author: watchthelight </wtl>
//! Liminal's own window (docs/decisions/0027-liminal-profile-sync.md): an Edge app window of
//! `liminaldid.com`, with a browser profile of Orca's and a debugging port on the loopback
//! address, as YouTube Music has (decision 0020). The listener signs in there once, in the
//! page, and stays signed in.
//!
//! What Orca does through the port, on the listener's word of 2026-12-17: it gives the page one
//! small script before the page's own scripts run ([`TAP`]) and asks that script for what it
//! kept. The script watches the page's own requests for the member list and for who is
//! fronting, and keeps the answers to those two and nothing else. It never reads a cookie,
//! the page's storage or a token, never looks at a request's headers, and sends nothing
//! anywhere. To ask again later it has the page repeat its own request, in the page, with what
//! the page itself sent; the repeat and its answer stay inside the page. Orca gets back the
//! members' ids, names, nicknames, picture addresses, colors and who is fronting, and no more.
//!
//! Orca opens the port only when it starts this window itself.

use std::path::PathBuf;
use std::time::Duration;

use orca_protocol::ProviderKind;
use serde_json::Value;

use super::cdp::{self, AttachError, Page};

/// The loopback port of this window's browser.
pub const PORT: u16 = 43127;
/// Where the window opens, and the pages of the site that count as its own.
pub const SITE: &str = "https://liminaldid.com/";
const START: &str = "https://liminaldid.com/app";
/// The folder of the window's browser profile.
const FOLDER: &str = "liminal";

/// The script. Run before the page's own, by `Page.addScriptToEvaluateOnNewDocument`.
pub const TAP: &str = r#"(function () {
  if (window.__orcaLiminal) { return; }
  var kept = { members: {}, front: [], at: 0, calls: {} };
  var real = window.fetch;
  function pick(m) {
    return {
      id: m.id, name: m.name, aka: m.aka, avatar_url: m.avatar_url, color: m.color,
      currently_fronting: m.currently_fronting, presence_type: m.presence_type,
      deleted_at: m.deleted_at
    };
  }
  function take(kind, rows) {
    if (!Array.isArray(rows)) { return; }
    if (kind === "members") {
      rows.forEach(function (m) { if (m && m.id) { kept.members[m.id] = pick(m); } });
    } else {
      kept.front = rows.map(function (r) { return { member_id: r.member_id, started_at: r.started_at }; });
    }
    kept.at = Date.now();
  }
  function kindOf(url) {
    if (/\/rest\/v1\/rpc\/members_slim(\?|$)/.test(url)) { return "members"; }
    if (/\/rest\/v1\/front_log\?/.test(url) && /ended_at=is\.null/.test(url)) { return "front"; }
    return "";
  }
  window.fetch = function (input, init) {
    var done = real.apply(this, arguments);
    try {
      var url = typeof input === "string" ? input : (input && input.url) || "";
      var kind = kindOf(url);
      if (kind) {
        kept.calls[kind] = [input, init];
        done.then(function (r) { return r.clone().json(); })
          .then(function (rows) { take(kind, rows); }).catch(function () {});
      }
    } catch (e) {}
    return done;
  };
  kept.refresh = function () {
    var again = Object.keys(kept.calls).map(function (kind) {
      var call = kept.calls[kind];
      return real.call(window, call[0], call[1])
        .then(function (r) { if (!r.ok) { throw new Error("refused"); } return r.json(); })
        .then(function (rows) { take(kind, rows); });
    });
    return Promise.all(again).then(function () { return kept.view(); });
  };
  kept.view = function () {
    var ids = Object.keys(kept.members);
    return {
      ready: ids.length > 0,
      at: kept.at,
      members: ids.map(function (id) { return kept.members[id]; }),
      front: kept.front
    };
  };
  window.__orcaLiminal = kept;
})();"#;

/// The arguments that start the window.
pub fn arguments() -> Option<Vec<String>> {
    let profile = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("org.watchthelight.orca")
        .join(FOLDER);
    Some(vec![
        format!("--remote-debugging-port={PORT}"),
        format!("--user-data-dir={}", profile.display()),
        format!("--app={START}"),
        "--no-first-run".to_owned(),
        "--no-default-browser-check".to_owned(),
    ])
}

/// Where Edge or Chrome is.
pub fn program() -> Option<PathBuf> {
    super::program_path(ProviderKind::YoutubeMusic)
}

/// What a reading of the window found.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// The window shows no page of the site yet, or the page has not made its requests: the
    /// listener has not signed in, or the page is loading.
    NotYet,
    /// The members and who is fronting, as the page's own answers gave them.
    Signed { members: Value, front: Value },
}

/// How long the page may take to make its requests after it was loaded again.
const LOAD: Duration = if cfg!(test) { Duration::from_secs(2) } else { Duration::from_secs(25) };
const STEP: Duration = Duration::from_millis(500);
const ASK: Duration = Duration::from_secs(8);

/// Whether the window runs with its port and shows a page of the site.
pub async fn reachable() -> bool {
    page_id(PORT).await.is_ok()
}

async fn page_id(port: u16) -> Result<String, AttachError> {
    let version = cdp::get_json(port, "/json/version").await?;
    let agent = version.get("User-Agent").and_then(Value::as_str).unwrap_or_default();
    if !agent.contains("Chrome/") {
        return Err(AttachError::Wrong("another program holds the port".into()));
    }
    let list = cdp::get_json(port, "/json/list").await?;
    list.as_array()
        .into_iter()
        .flatten()
        .find(|entry| {
            entry.get("type").and_then(Value::as_str) == Some("page")
                && entry
                    .get("url")
                    .and_then(Value::as_str)
                    .is_some_and(|url| url.starts_with(SITE) || url == "https://liminaldid.com")
        })
        .and_then(|entry| entry.get("id").and_then(Value::as_str))
        .map(str::to_owned)
        .ok_or_else(|| AttachError::Wrong("the window shows no page of the site yet".into()))
}

/// Reads the window. The first time for a page the script is given to the page and the page
/// is loaded once more, so that the script is there before the page's own; after that the
/// script has the page repeat its two requests.
pub async fn read() -> Result<Reading, AttachError> {
    read_at(PORT).await
}

pub(super) async fn read_at(port: u16) -> Result<Reading, AttachError> {
    let id = page_id(port).await?;
    let mut page = Page::open(port, &id).await?;
    let there = page.evaluate("!!window.__orcaLiminal", ASK).await?;
    if there != Value::Bool(true) {
        page.add_on_new_document(TAP).await?;
        page.reload().await?;
        // The page is gone and comes back: its connection ends with it.
        tokio::time::sleep(STEP * 2).await;
        let id = wait_for_page(port).await?;
        page = Page::open(port, &id).await?;
        let mut waited = Duration::ZERO;
        while waited < LOAD {
            if page.evaluate("!!window.__orcaLiminal", ASK).await? == Value::Bool(true) {
                break;
            }
            tokio::time::sleep(STEP).await;
            waited += STEP;
        }
    }
    // The page's own requests, since it loaded: wait a little for the first ones.
    let mut waited = Duration::ZERO;
    loop {
        let view =
            page.evaluate("window.__orcaLiminal ? window.__orcaLiminal.view() : null", ASK).await?;
        if view.get("ready").and_then(Value::as_bool) == Some(true) {
            // Ask again, the page's own way, for what is there now.
            let fresh = page
                .evaluate(
                    "window.__orcaLiminal.refresh().catch(function () { return window.__orcaLiminal.view(); })",
                    ASK,
                )
                .await?;
            return Ok(split(&fresh).unwrap_or(Reading::NotYet));
        }
        if waited >= LOAD {
            return Ok(Reading::NotYet);
        }
        tokio::time::sleep(STEP).await;
        waited += STEP;
    }
}

async fn wait_for_page(port: u16) -> Result<String, AttachError> {
    let mut waited = Duration::ZERO;
    loop {
        match page_id(port).await {
            Ok(id) => return Ok(id),
            Err(error) if waited >= LOAD => return Err(error),
            Err(_) => {
                tokio::time::sleep(STEP).await;
                waited += STEP;
            }
        }
    }
}

/// The two lists out of what the script returned, or `None` when it is not of that shape.
fn split(view: &Value) -> Option<Reading> {
    let members = view.get("members").filter(|value| value.is_array())?.clone();
    let front = view.get("front").filter(|value| value.is_array())?.clone();
    if members.as_array().is_some_and(Vec::is_empty) {
        return Some(Reading::NotYet);
    }
    Some(Reading::Signed { members, front })
}

/// Puts the window out of the way, once the listener is signed in: minimized, as the players'
/// windows are kept. The page goes on running and answering.
pub async fn minimize() -> Result<(), AttachError> {
    window_state("minimized").await
}

/// Brings the window back, for the listener who asked to see it.
pub async fn show() -> Result<(), AttachError> {
    window_state("normal").await
}

async fn window_state(state: &str) -> Result<(), AttachError> {
    window_state_at(PORT, state).await
}

pub(super) async fn window_state_at(port: u16, state: &str) -> Result<(), AttachError> {
    let id = page_id(port).await?;
    Page::open(port, &id).await?.window_state(&id, state).await
}

/// Asks the window's browser to close, through its own port. Not used by Sign out, which clears
/// nothing of the window.
pub async fn close() -> Result<(), AttachError> {
    let mut browser = Page::open_browser(PORT).await?;
    browser.close_browser().await
}

#[cfg(test)]
#[path = "liminal_window_tests.rs"]
mod tests;

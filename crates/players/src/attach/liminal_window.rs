// <wtl> project: orca | file: crates/players/src/attach/liminal_window.rs | author: watchthelight </wtl>
//! Liminal's own window (docs/decisions/0027-liminal-profile-sync.md): an Edge app window of
//! `liminaldid.com`, with a browser profile of Orca's and a debugging port on the loopback
//! address, as YouTube Music has (decision 0020). The listener signs in there once, in the
//! page, and stays signed in.
//!
//! What Orca does through the port, on the listener's word of 2026-12-17: it gives the page one
//! small script before the page's own scripts run ([`TAP`]) and asks that script for what it
//! kept. The script watches the page's own requests for the member list and for who is
//! fronting, and refreshes those lists together. It never reads a cookie,
//! the page's storage or a token, never looks at a request's headers, and sends nothing
//! anywhere. To ask again later it has the page repeat its own request, in the page, with what
//! the page itself sent; the repeat and its answer stay inside the page. Orca gets back the
//! members' ids, names, nicknames, picture addresses, colors and who is fronting, and no more.
//!
//! The separate window has its own port. For an existing Chrome profile, the listener
//! enables Chrome's permission prompt and explicitly requests one connection (decision 0031).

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
  if (window.__orcaLiminal?.version === 2) { return; }
  const pages = new Map();
  let front = null;
  let revision = 0;
  let pending = 0;
  const real = window.fetch;
  function pick(m) {
    return {
      id: m.id, name: m.name, aka: m.aka, avatar_url: m.avatar_url, color: m.color,
      currently_fronting: m.currently_fronting, presence_type: m.presence_type,
      deleted_at: m.deleted_at
    };
  }
  // Keep only the page's own read calls in this closure. A new first
  // page starts a new list. Never return a partially refreshed snapshot.
  window.fetch = function (input, init) {
    const done = real.apply(this, arguments);
    try {
      const url = new URL(input.url || input, location.href);
      const method = (init?.method || input.method || "GET").toUpperCase();
      if (url.pathname === "/rest/v1/rpc/members_slim" && method === "POST") {
        const offset = Number(url.searchParams.get("offset") || 0);
        if (!Number.isSafeInteger(offset) || offset < 0) return done;
        if (offset === 0) pages.clear();
        pages.set(offset, [input, init]);
      } else if (url.pathname === "/rest/v1/front_log" &&
                 url.searchParams.get("ended_at") === "is.null" &&
                 method === "GET") {
        front = [input, init];
      } else {
        return done;
      }
      revision++;
      pending++;
      const settled = () => { pending--; };
      done.then(settled, settled);
    } catch (_) {}
    return done;
  };
  async function rows(call) {
    const response = await real.call(window, call[0], call[1]);
    if (!response.ok) throw new Error("refused");
    const data = await response.json();
    if (!Array.isArray(data)) throw new Error("invalid list");
    return data;
  }
  window.__orcaLiminal = {
    version: 2,
    view: () => ({ ready: pending === 0 && pages.has(0) }),
    async refresh() {
      if (pending || !pages.has(0)) return null;
      const start = revision;
      const active = front ? await rows(front) : [];
      const members = new Map();
      for (const [offset, call] of [...pages].sort((a, b) => a[0] - b[0])) {
        if (offset !== members.size) return null;
        for (const m of await rows(call)) {
          if (!m?.id || members.has(m.id)) return null;
          members.set(m.id, pick(m));
        }
      }
      if (revision !== start || !members.size) return null;
      return {
        members: [...members.values()],
        front: active.map(r => ({ member_id: r.member_id, started_at: r.started_at }))
      };
    }
  };
})();"#;

/// Only a verified installation supports Chrome's per-connection permission prompt.
pub fn chrome_supported() -> bool {
    chrome_program().is_some()
}

fn chrome_program() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|root| PathBuf::from(root).join("Google/Chrome/Application/chrome.exe"))
            .find(|exe| exe.is_file())
            .filter(|exe| supported(crate::win::file_major(exe)))
    }
    #[cfg(not(windows))]
    None
}

fn supported(major: Option<u32>) -> bool {
    matches!(major, Some(144..))
}

/// Chrome's published loopback endpoint. No profile preferences or site data.
fn endpoint(text: &str) -> Option<(u16, &str)> {
    let mut lines = text.lines();
    let port = lines.next()?.parse::<u16>().ok()?;
    let id = match lines.next()? {
        "/devtools/browser" => "",
        path => path.strip_prefix("/devtools/browser/").filter(|id| !id.is_empty())?,
    };
    (port != 0
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && lines.next().is_none())
    .then_some((port, id))
}

fn published(file: &std::path::Path) -> Option<(u16, String)> {
    if std::fs::metadata(file).ok()?.len() > 512 {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    let (port, id) = endpoint(&text)?;
    Some((port, id.to_owned()))
}

/// Chrome ignores port switches on its regular profile. Give only Orca's
/// separate directory those switches. Chrome chooses a free loopback port.
fn chrome_arguments(local: &std::path::Path) -> (PathBuf, Vec<String>) {
    let profile = local.join("org.watchthelight.orca").join("liminal-chrome");
    let arguments = vec![
        format!("--user-data-dir={}", profile.display()),
        "--remote-debugging-port=0".into(),
        "--no-startup-window".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
    ];
    (profile.join("DevToolsActivePort"), arguments)
}

/// One explicit choice per connection (decision 0031). Chrome asks for
/// approval before allowing access to an existing regular browser profile.
/// The only target here is the new tab. Dropping the socket leaves Chrome open.
pub struct ChromeTab(Page);

impl std::fmt::Debug for ChromeTab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChromeTab").finish_non_exhaustive()
    }
}

impl ChromeTab {
    pub async fn request() -> Result<Self, AttachError> {
        let chrome = chrome_program().ok_or(AttachError::Closed)?;
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(AttachError::Closed)?);
        let regular = local.join("Google/Chrome/User Data/DevToolsActivePort");
        if let Some((port, id)) = published(&regular) {
            // A refusal ends this request. Never launch a second browser after denial.
            return Self::request_at(port, &id).await;
        }
        Self::launch(&chrome, &local).await
    }

    async fn launch(
        chrome: &std::path::Path,
        local: &std::path::Path,
    ) -> Result<Self, AttachError> {
        let (file, args) = chrome_arguments(local);
        if let Some((port, id)) = published(&file) {
            match Self::request_at(port, &id).await {
                Err(AttachError::Closed) => {} // Stale file from the previous run.
                other => return other,
            }
        }
        // Chrome owns the lifetime of its windows. Keep its output out of Orca's logs.
        std::process::Command::new(chrome)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| AttachError::Closed)?;
        for _ in 0..40 {
            tokio::time::sleep(STEP).await;
            if let Some((port, id)) = published(&file) {
                match Self::request_at(port, &id).await {
                    Err(AttachError::Closed) => continue,
                    other => return other,
                }
            }
        }
        Err(AttachError::Timeout)
    }

    async fn request_at(port: u16, id: &str) -> Result<Self, AttachError> {
        let mut page = Page::request_chrome(port, id).await?;
        tokio::time::timeout(ASK, async {
            if !supported(Some(page.chrome_major().await?)) {
                return Err(AttachError::Wrong("Chrome 144 or later required".into()));
            }
            page.new_tab().await?;
            let guarded = format!(
                "if (window === top && location.origin === 'https://liminaldid.com') {{ {TAP} }}"
            );
            page.add_on_new_document(&guarded).await?;
            page.navigate(START).await
        })
        .await
        .map_err(|_| AttachError::Timeout)??;
        Ok(Self(page))
    }

    pub async fn read(&mut self) -> Result<Reading, AttachError> {
        read_page(&mut self.0).await
    }

    pub async fn wait(&mut self, delay: Duration) -> Result<(), AttachError> {
        self.0.wait_tab(delay).await
    }
}

/// The arguments that start the window.
pub fn arguments() -> Option<Vec<String>> {
    Some(window_arguments(&PathBuf::from(std::env::var_os("LOCALAPPDATA")?), FOLDER))
}

fn window_arguments(local: &std::path::Path, folder: &str) -> Vec<String> {
    let profile = local.join("org.watchthelight.orca").join(folder);
    vec![
        format!("--remote-debugging-port={PORT}"),
        format!("--user-data-dir={}", profile.display()),
        format!("--app={START}"),
        "--no-first-run".to_owned(),
        "--no-default-browser-check".to_owned(),
    ]
}

/// A test sign-in that cannot reuse the Google session in the usual Liminal window.
pub fn private_arguments(local: &std::path::Path, program: &std::path::Path) -> Vec<String> {
    let mut args = window_arguments(local, "liminal-private");
    let edge = program.file_name().is_some_and(|name| name.eq_ignore_ascii_case("msedge.exe"));
    args.push(if edge { "--inprivate" } else { "--incognito" }.into());
    args
}

/// Where Edge or Chrome is.
pub fn program() -> Option<PathBuf> {
    super::program_path(ProviderKind::YoutubeMusic)
}

/// What a reading of the window found.
#[derive(Clone, PartialEq)]
pub enum Reading {
    /// The window shows no page of the site yet, or the page has not made its requests: the
    /// listener has not signed in, or the page is loading.
    NotYet,
    /// The members and who is fronting, as the page's own answers gave them.
    Signed { members: Value, front: Value },
}

// The page's private rows can still be in a delayed response after sign-out.
impl std::fmt::Debug for Reading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotYet => "NotYet",
            Self::Signed { .. } => "Signed { .. }",
        })
    }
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
    let there =
        page.evaluate("!!window.__orcaLiminal && window.__orcaLiminal.version === 2", ASK).await?;
    if there != Value::Bool(true) {
        page.add_on_new_document(TAP).await?;
        page.reload().await?;
        // The page is gone and comes back: its connection ends with it.
        tokio::time::sleep(STEP * 2).await;
        let id = wait_for_page(port).await?;
        page = Page::open(port, &id).await?;
        let mut waited = Duration::ZERO;
        loop {
            if page
                .evaluate("!!window.__orcaLiminal && window.__orcaLiminal.version === 2", ASK)
                .await?
                == Value::Bool(true)
            {
                break;
            }
            if waited >= LOAD {
                return Err(AttachError::Timeout);
            }
            tokio::time::sleep(STEP).await;
            waited += STEP;
        }
    }
    read_page(&mut page).await
}

async fn read_page(page: &mut Page) -> Result<Reading, AttachError> {
    // The page's own requests, since it loaded: wait a little for the first ones.
    let mut waited = Duration::ZERO;
    loop {
        let view = page
            .evaluate(
                "location.origin === 'https://liminaldid.com' && window.__orcaLiminal?.version === 2 ? window.__orcaLiminal.view() : null",
                ASK,
            )
            .await?;
        if view.get("ready").and_then(Value::as_bool) == Some(true) {
            // Ask again, the page's own way, for what is there now.
            let fresh = page
                .evaluate("location.origin === 'https://liminaldid.com' ? window.__orcaLiminal.refresh().catch(function () { return null; }) : null", ASK)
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

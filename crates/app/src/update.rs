// <wtl> project: orca | file: crates/app/src/update.rs | author: watchthelight </wtl>
//! Updates for the running program and the registered installation.
//!
//! Checking for an update never installs it. What makes an update trustworthy
//! is in `orca_update`: the release
//! page's own hosts, a signature of the release key over the program, its name and its version,
//! and never an older version.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use orca_update::Offer;
use serde::Serialize;

use crate::{App, Event};

/// The version this program was built as.
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// What the last check found, kept for the install that may follow it.
#[derive(Debug, Default)]
pub struct Updates {
    offer: Mutex<Option<Offer>>,
    installed_offer: Mutex<Option<Offer>>,
    // Installation, removal and signed updates must not overlap.
    changing: tokio::sync::Mutex<()>,
}

/// What a check found.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateState {
    pub current: String,
    /// A newer version on the release page, or none.
    pub latest: Option<String>,
    /// Whether this copy can replace itself. A development build cannot.
    pub installable: bool,
}

fn installed_copy() -> Result<(PathBuf, String), String> {
    orca_install::installed()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Orca is no longer installed.".to_owned())
}

fn version(value: &str) -> Result<semver::Version, String> {
    semver::Version::parse(value).map_err(|_| "Orca has no readable version.".to_owned())
}

impl Updates {
    pub(crate) fn begin_change(&self) -> Result<tokio::sync::MutexGuard<'_, ()>, String> {
        self.changing
            .try_lock()
            .map_err(|_| "Orca is already changing this installation.".to_owned())
    }

    // A background check for the running download cannot replace the offer
    // the user is looking at for their installed copy.
    fn offer(&self, installed: bool) -> &Mutex<Option<Offer>> {
        if installed { &self.installed_offer } else { &self.offer }
    }
}

/// Ask for a release newer than the intended copy.
pub async fn check(updates: &Updates, installed: bool) -> Result<UpdateState, String> {
    let current = if installed { installed_copy()?.1 } else { CURRENT.to_owned() };
    let offer = orca_update::check(&version(&current)?).await.map_err(|error| error.to_string())?;
    let latest = offer.as_ref().map(|offer| offer.version.to_string());
    *updates.offer(installed).lock().map_err(|_| "Could not save the update.")? = offer;
    Ok(UpdateState { current, latest, installable: !cfg!(debug_assertions) })
}

/// Where an install stands. `received` and `total` count bytes of the download; `total` is
/// what the release page announced, when it did.
#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub step: &'static str,
    pub received: u64,
    pub total: Option<u64>,
}

/// How often the download's progress is told at most: often enough for the bar to move
/// smoothly, seldom enough not to flood the page.
const TELL_EVERY: Duration = Duration::from_millis(100);

fn tell(app: &App, step: &'static str, received: u64, total: Option<u64>) {
    app.bus().emit(Event::UpdateProgress(Progress { step, received, total }));
}

/// Downloads the version the last check found, checks its signature and puts it in place of
/// the selected copy, telling the page each step. The caller starts that copy afterwards.
pub async fn install(app: &App, updates: &Updates, installed: bool) -> Result<PathBuf, String> {
    if cfg!(debug_assertions) {
        return Err("debug_build".to_owned());
    }
    let offer = updates.offer(installed).lock().ok().and_then(|kept| kept.clone());
    let offer = offer.ok_or("no newer version was found by the last check")?;

    let done = async {
        let mut last: Option<Instant> = None;
        let mut announced = None;
        let mut report = |received: u64, total: Option<u64>| {
            announced = total;
            let complete = total.is_some_and(|total| received >= total);
            if complete || last.is_none_or(|last| last.elapsed() >= TELL_EVERY) {
                last = Some(Instant::now());
                tell(app, if complete { "verifying" } else { "downloading" }, received, total);
            }
        };
        let program = orca_update::download_with(&offer, &mut report)
            .await
            .map_err(|error| error.to_string())?;
        let size = program.len() as u64;
        log::info!(target: "orca::update", "downloaded {size} bytes of {announced:?}; signature holds");
        tell(app, "installing", size, Some(size));
        let target = if installed {
            let (path, current) = installed_copy()?;
            if offer.version <= version(&current)? {
                return Err("The installed copy is already up to date.".to_owned());
            }
            if app.in_pod() {
                return Err("in_pod".to_owned());
            }
            path
        } else {
            std::env::current_exe()
                .map_err(|error| format!("this program's file was not found: {error}"))?
        };
        let destination = target.clone();
        tokio::task::spawn_blocking(move || orca_update::place(&destination, &program))
            .await
            .map_err(|error| format!("the work stopped: {error}"))?
            .map_err(|error| error.to_string())?;
        tell(app, "restarting", size, Some(size));
        log::info!(target: "orca::update", "version {} in place; restarting", offer.version);
        Ok(target)
    }
    .await;
    if let Err(error) = &done {
        log::warn!(target: "orca::update", "install failed: {error}");
    }
    done
}

/// Removes the file an update left beside the program.
pub fn clear_leftover() {
    if let Ok(running) = std::env::current_exe() {
        orca_update::clear_leftover(&running);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_portable_check_cannot_clear_an_installed_offer() {
        let updates = Updates::default();
        let release = serde_json::json!({
            "version": "2.5.6",
            "platforms": { "windows-x86_64": {
                "url": format!("{}v2.5.6/Orca.exe", orca_update::RELEASES),
                "signature": "test",
            } }
        })
        .to_string();
        for (installed, current) in [(true, "2.5.0"), (false, "2.5.6")] {
            let from = version(current).expect("version");
            *updates.offer(installed).lock().expect("offer") =
                orca_update::read_list(&release, &from).expect("release");
        }
        assert!(updates.offer(true).lock().expect("installed").is_some());
        assert!(updates.offer(false).lock().expect("running").is_none());
    }

    #[test]
    fn only_one_change_can_run_at_a_time() {
        let updates = Updates::default();
        let guard = updates.begin_change().expect("first");
        assert!(updates.begin_change().is_err());
        drop(guard);
        assert!(updates.begin_change().is_ok());
    }
}

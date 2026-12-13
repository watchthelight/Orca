// <wtl> project: orca | file: apps/desktop/src-tauri/src/update.rs | author: watchthelight </wtl>
//! "Check for updates" in the settings.
//!
//! Orca asks the release page only when the listener presses the button, and replaces itself
//! only at a second press. What makes an update trustworthy is in `orca_update`: the release
//! page's own hosts, a signature of the release key over the program, its name and its version,
//! and never an older version.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use orca_update::Offer;
use serde::Serialize;

/// The version this program was built as.
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// What the last check found, kept for the install that may follow it.
#[derive(Debug, Default)]
pub struct Updates {
    offer: Mutex<Option<Offer>>,
    busy: AtomicBool,
}

/// What a check found.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateState {
    pub current: &'static str,
    /// A newer version on the release page, or none.
    pub latest: Option<String>,
    /// Whether this copy can replace itself. A development build cannot.
    pub installable: bool,
}

fn current() -> Result<semver::Version, String> {
    semver::Version::parse(CURRENT).map_err(|_| "this build has no readable version".to_owned())
}

/// Asks the release page for a newer version.
pub async fn check(updates: &Updates) -> Result<UpdateState, String> {
    let offer = orca_update::check(&current()?).await.map_err(|error| error.to_string())?;
    let latest = offer.as_ref().map(|offer| offer.version.to_string());
    if let Ok(mut kept) = updates.offer.lock() {
        *kept = offer;
    }
    Ok(UpdateState { current: CURRENT, latest, installable: !cfg!(debug_assertions) })
}

/// Downloads the version the last check found, checks its signature and puts it in place of
/// this program. The caller starts Orca again afterwards.
pub async fn install(updates: &Updates) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("debug_build".to_owned());
    }
    let offer = updates.offer.lock().ok().and_then(|kept| kept.clone());
    let offer = offer.ok_or("no newer version was found by the last check")?;
    if updates.busy.swap(true, Ordering::SeqCst) {
        return Err("an update is being installed already".to_owned());
    }
    let done = async {
        let program = orca_update::download(&offer).await.map_err(|error| error.to_string())?;
        let running = std::env::current_exe()
            .map_err(|error| format!("this program's file was not found: {error}"))?;
        tokio::task::spawn_blocking(move || orca_update::place(&running, &program))
            .await
            .map_err(|error| format!("the work stopped: {error}"))?
            .map_err(|error| error.to_string())
    }
    .await;
    updates.busy.store(false, Ordering::SeqCst);
    done
}

/// Removes the file an update left beside the program.
pub fn clear_leftover() {
    if let Ok(running) = std::env::current_exe() {
        orca_update::clear_leftover(&running);
    }
}

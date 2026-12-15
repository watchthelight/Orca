// <wtl> project: orca | file: apps/desktop/src-tauri/src/skymap.rs | author: watchthelight </wtl>
//! The night sky's finer maps (docs/design/milky-way.md). They do not ship in the program. The
//! first time a window needs one, the shell fetches it whole from Orca's own service, checks it
//! against the hash it was built with, and keeps it in the program's data folder, so it is
//! fetched once per computer. The page gets the bytes, as it gets a cover: its own browser can
//! reach no other computer (`NO_NAMES` in lib.rs), and this does not change that.
//!
//! The request is always for the whole file, never for the part of the sky in view, which would
//! tell the place and the hour. It carries no cookie and nothing about the listener.

use std::path::PathBuf;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

/// The service's address for the maps, version 1 of the files (services/reports).
const BASE: &str = "https://api.orca.watchthelight.org/v1/sky/1";

/// Each level that does not ship: its file, its size and its SHA-256, from
/// scripts/sky/milkyway.py's output.
const MAPS: [(u32, &str, u64, &str); 2] = [
    (
        8192,
        "glow-8k.bin",
        17_537_837,
        "e1fe8377222da4bf4b431312839833aa9a58eaf0f3e51d135a003be82bb91f48",
    ),
    (
        16384,
        "glow-16k.bin",
        60_782_200,
        "78d1ab1f275df4b529285ff7e8709e13e974d6bf3262d1da3eed717b7017b583",
    ),
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sound(bytes: &[u8], size: u64, sha256: &str) -> bool {
    bytes.len() as u64 == size && hex(&Sha256::digest(bytes)) == sha256
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    let folder =
        app.path().app_local_data_dir().map_err(|e| format!("no data folder: {e}"))?.join("sky");
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("could not make {}: {e}", folder.display()))?;
    Ok(folder)
}

fn client() -> Result<reqwest::Client, String> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // As in webcontrol.rs: the ring provider, to match the rest of Orca.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // Sixty megabytes on a slow line.
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|e| format!("could not make a client: {e}"))
}

/// The map of `level`: from the data folder, or fetched, checked and kept there.
pub async fn map(app: &AppHandle, level: u32) -> Result<Vec<u8>, String> {
    let (_, name, size, sha256) = MAPS
        .iter()
        .copied()
        .find(|m| m.0 == level)
        .ok_or_else(|| format!("no sky map of {level}"))?;
    let path = folder(app)?.join(name);
    if let Ok(bytes) = tokio::fs::read(&path).await {
        if sound(&bytes, size, sha256) {
            return Ok(bytes);
        }
        let _ = tokio::fs::remove_file(&path).await;
    }
    let answer =
        client()?.get(format!("{BASE}/{name}")).send().await.map_err(|e| format!("{name}: {e}"))?;
    if !answer.status().is_success() {
        return Err(format!("{name}: {}", answer.status()));
    }
    if answer.content_length().is_some_and(|length| length != size) {
        return Err(format!("{name}: not the file it should be"));
    }
    let bytes = answer.bytes().await.map_err(|e| format!("{name}: {e}"))?.to_vec();
    if !sound(&bytes, size, sha256) {
        return Err(format!("{name}: not the file it should be"));
    }
    // Written beside and then put in place, so a half-written file is never read as the map.
    let part = path.with_extension("part");
    tokio::fs::write(&part, &bytes).await.map_err(|e| format!("could not keep {name}: {e}"))?;
    tokio::fs::rename(&part, &path).await.map_err(|e| format!("could not keep {name}: {e}"))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_as_sha256sum_does() {
        assert_eq!(
            hex(&Sha256::digest(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert!(sound(b"", 0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
        assert!(!sound(
            b"x",
            0,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        ));
    }

    #[test]
    fn asks_only_orcas_own_service_for_whole_files() {
        assert!(BASE.starts_with("https://api.orca.watchthelight.org/"));
        assert_eq!(MAPS.map(|m| m.0), [8192, 16384]);
    }
}

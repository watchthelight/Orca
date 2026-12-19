// <wtl> project: orca | file: crates/update/src/lib.rs | author: watchthelight </wtl>
//! Looks for a newer Orca on the project's release page and puts it in place of the running one.
//!
//! Nothing here runs unless the listener asks for it in the settings. There is no check at start
//! and none in the background.
//!
//! How an update is trusted:
//!
//! - The list of the newest release and the program are fetched over `https` from the project's
//!   own release page on GitHub and the two hosts GitHub serves release files from. A redirect to
//!   anywhere else ends the request.
//! - The program carries a minisign signature made by the release workflow, and the public key
//!   for it is compiled into Orca. The signature covers the program's bytes, its file name and
//!   its version, so a list that pairs a new version number with an older program is refused.
//! - Only a version newer than the running one counts. Orca never goes back.
//!
//! Putting it in place: a running program's file cannot be overwritten on Windows, but it can be
//! renamed. The new program is written beside the running one, the running one is renamed to
//! `<name>.old`, and the new one takes its name. [`clear_leftover`] removes the old file at the
//! next start.

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::Duration;

use data_encoding::BASE64;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;
use thiserror::Error;

/// Where the newest release names its files. GitHub answers with redirects to the release itself
/// and then to its file host.
pub const LATEST: &str =
    "https://github.com/watchthelight/Orca/releases/latest/download/latest.json";
/// A program is taken only from a release of this repository.
pub const RELEASES: &str = "https://github.com/watchthelight/Orca/releases/download/";
/// The hosts a request may be sent to or redirected to.
pub const HOSTS: [&str; 3] =
    ["github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];
/// The file name the signature has to name.
pub const PROGRAM: &str = "Orca.exe";
/// The key in the list for this kind of machine.
const PLATFORM: &str = "windows-x86_64";

/// The public half of the key the release workflow signs with, as the Tauri signer prints it.
/// The private half is a secret of the repository's signing environment.
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IERGM0E3NUZEQTFBN0U2OUEKUldTYTVxZWgvWFU2M3hUbFpXUko2V3NFdXk2ek1NL1B0MGFzeVVGR1IrOVQyMTIwZExISitRZ1oK";

const MAX_LIST_BYTES: usize = 64 * 1024;
const MAX_PROGRAM_BYTES: usize = 128 * 1024 * 1024;
/// A program smaller than this is not Orca.
const MIN_PROGRAM_BYTES: usize = 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const LIST_TIMEOUT: Duration = Duration::from_secs(20);
const PROGRAM_TIMEOUT: Duration = Duration::from_secs(600);

/// Why a check or an update did not go through.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UpdateError {
    /// The release page could not be reached, or answered with an error.
    #[error("the release page could not be reached ({0})")]
    Network(String),
    /// No release with an update list is published.
    #[error("no release is published yet")]
    NoRelease,
    /// The list or the signature is not what the release workflow writes.
    #[error("the release's update list is not usable ({0})")]
    List(String),
    /// The program does not carry a valid signature of the release key for this version.
    #[error("the downloaded program's signature does not hold ({0})")]
    Signature(String),
    /// The new program could not be written or put in place.
    #[error("the new version could not be put in place ({0})")]
    Place(String),
}

/// A newer version that the release page offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    /// Where the program is. Always under [`RELEASES`].
    pub url: String,
    /// The signature, as the list carries it.
    signature: String,
}

#[derive(Deserialize)]
struct List {
    version: String,
    platforms: std::collections::HashMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    signature: String,
    url: String,
}

/// Reads the update list. `None` when it offers nothing newer than `current`.
pub fn read_list(text: &str, current: &Version) -> Result<Option<Offer>, UpdateError> {
    let list: List =
        serde_json::from_str(text).map_err(|_| UpdateError::List("it is not a list".into()))?;
    let version = Version::parse(list.version.trim_start_matches('v'))
        .map_err(|_| UpdateError::List("its version is not a version".into()))?;
    if version <= *current {
        return Ok(None);
    }
    let entry = list
        .platforms
        .get(PLATFORM)
        .ok_or_else(|| UpdateError::List("it has no program for Windows".into()))?;
    let wanted = format!("{RELEASES}v{version}/{PROGRAM}");
    if entry.url != wanted {
        return Err(UpdateError::List("its program is not on the release page".into()));
    }
    Ok(Some(Offer { version, url: entry.url.clone(), signature: entry.signature.clone() }))
}

fn from_base64(text: &str) -> Option<String> {
    String::from_utf8(BASE64.decode(text.trim().as_bytes()).ok()?).ok()
}

/// Checks the program against the signature of the offer and a public key.
fn verify_with(key: &str, offer: &Offer, program: &[u8]) -> Result<(), UpdateError> {
    let bad = |what: &str| UpdateError::Signature(what.to_owned());
    let key = from_base64(key)
        .and_then(|text| PublicKey::decode(&text).ok())
        .ok_or_else(|| bad("the key is not readable"))?;
    let signature = from_base64(&offer.signature)
        .and_then(|text| Signature::decode(&text).ok())
        .ok_or_else(|| bad("it is not a signature"))?;
    key.verify(program, &signature, false)
        .map_err(|_| bad("it was not made with the release key"))?;
    // The comment is covered by the signature. It names the file and the version signed.
    let mut names_file = false;
    let mut names_version = false;
    for part in signature.trusted_comment().split('\t') {
        names_file |= part == format!("file:{PROGRAM}");
        names_version |= part == format!("version:{}", offer.version);
    }
    if !names_file || !names_version {
        return Err(bad("it was made for another file or version"));
    }
    Ok(())
}

/// Checks the program against the signature of the offer and the release key.
pub fn verify(offer: &Offer, program: &[u8]) -> Result<(), UpdateError> {
    verify_with(PUBLIC_KEY, offer, program)
}

fn install_crypto_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // The same provider the catalog uses, for the same reason: it builds without a C compiler.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

fn allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|host| HOSTS.contains(&host))
}

fn client(total: Duration) -> Result<reqwest::Client, UpdateError> {
    install_crypto_provider();
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > 4 || !allowed(attempt.url()) {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(total)
        .redirect(redirects)
        .no_proxy()
        .build()
        .map_err(|_| UpdateError::Network("the HTTP client could not be built".into()))
}

/// Fetches `url` and returns its bytes, up to `limit`. `Ok(None)` for a 404.
async fn fetch(
    url: &str,
    total: Duration,
    limit: usize,
    progress: &mut (dyn FnMut(u64, Option<u64>) + Send),
) -> Result<Option<Vec<u8>>, UpdateError> {
    let network = |what: &str| UpdateError::Network(what.to_owned());
    let url = reqwest::Url::parse(url).map_err(|_| network("the address is not one"))?;
    if !allowed(&url) {
        return Err(network("the address is not the release page"));
    }
    let answer = client(total)?.get(url).send().await.map_err(|error| {
        network(if error.is_timeout() {
            "no answer in time"
        } else if error.is_redirect() {
            "a redirect led away from the release page"
        } else {
            "no connection"
        })
    })?;
    if !allowed(answer.url()) {
        return Err(network("the answer came from somewhere else"));
    }
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !answer.status().is_success() {
        return Err(UpdateError::Network(format!("status {}", answer.status().as_u16())));
    }
    read_body(answer, limit, progress).await.map(Some)
}

async fn read_body(
    mut answer: reqwest::Response,
    limit: usize,
    progress: &mut (dyn FnMut(u64, Option<u64>) + Send),
) -> Result<Vec<u8>, UpdateError> {
    let network = |what: &str| UpdateError::Network(what.to_owned());
    if answer.content_length().is_some_and(|length| length > limit as u64) {
        return Err(network("the file is larger than a release file can be"));
    }
    let length = answer.content_length();
    let mut bytes = Vec::new();
    progress(0, length);
    while let Some(chunk) = answer.chunk().await.map_err(|_| network("the download broke off"))? {
        if bytes.len() + chunk.len() > limit {
            return Err(network("the file is larger than a release file can be"));
        }
        bytes.extend_from_slice(&chunk);
        progress(bytes.len() as u64, length);
    }
    Ok(bytes)
}

/// Asks the release page whether there is a version newer than `current`.
pub async fn check(current: &Version) -> Result<Option<Offer>, UpdateError> {
    let bytes = fetch(LATEST, LIST_TIMEOUT, MAX_LIST_BYTES, &mut |_, _| {})
        .await?
        .ok_or(UpdateError::NoRelease)?;
    let text = String::from_utf8(bytes).map_err(|_| UpdateError::List("it is not text".into()))?;
    read_list(&text, current)
}

/// Downloads the offered program and checks its signature. The bytes that come back are the
/// release workflow's.
pub async fn download(offer: &Offer) -> Result<Vec<u8>, UpdateError> {
    download_with(offer, &mut |_, _| {}).await
}

/// [`download`], telling `progress` how many bytes have come and how many the release page
/// announced, after every piece. The signature is checked once the last piece is in.
pub async fn download_with(
    offer: &Offer,
    progress: &mut (dyn FnMut(u64, Option<u64>) + Send),
) -> Result<Vec<u8>, UpdateError> {
    let bytes = fetch(&offer.url, PROGRAM_TIMEOUT, MAX_PROGRAM_BYTES, progress)
        .await?
        .ok_or_else(|| UpdateError::Network("the release has no program".into()))?;
    if bytes.len() < MIN_PROGRAM_BYTES {
        return Err(UpdateError::Signature("the file is too small to be the program".into()));
    }
    verify(offer, &bytes)?;
    Ok(bytes)
}

fn beside(running: &Path, ending: &str) -> PathBuf {
    let mut name = running.file_name().unwrap_or_default().to_os_string();
    name.push(ending);
    running.with_file_name(name)
}

/// Puts `program` where `running` is. The running program's file is kept beside it as
/// `<name>.old` until [`clear_leftover`] removes it. On a failure the running program is back
/// under its own name.
pub fn place(running: &Path, program: &[u8]) -> Result<(), UpdateError> {
    let failed = |what: &str, error: std::io::Error| UpdateError::Place(format!("{what}: {error}"));
    let fresh = beside(running, ".new");
    let old = beside(running, ".old");
    std::fs::write(&fresh, program).map_err(|error| failed("writing the new program", error))?;
    let _ = std::fs::remove_file(&old);
    if let Err(error) = std::fs::rename(running, &old) {
        let _ = std::fs::remove_file(&fresh);
        return Err(failed("moving the running program aside", error));
    }
    if let Err(error) = std::fs::rename(&fresh, running) {
        let _ = std::fs::rename(&old, running);
        let _ = std::fs::remove_file(&fresh);
        return Err(failed("moving the new program in", error));
    }
    Ok(())
}

/// Removes what an update left beside the program. Called at start, when the old program no
/// longer runs.
pub fn clear_leftover(running: &Path) {
    let _ = std::fs::remove_file(beside(running, ".old"));
    let _ = std::fs::remove_file(beside(running, ".new"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key made for these tests with `tauri signer generate`. Its private half was thrown away
    /// after the signature below was made.
    const TEST_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDlBNzJDRUM0NTc5NjRDOTMKUldTVFRKWlh4TTV5bWlDZ0xNMlVXYVdXL1lZQzQzSWd4V3JaSlIweEJ5NWRJYWV0QlI1SGwvU3oK";
    /// `tauri signer sign --app-version 9.9.9 Orca.exe` over [`SIGNED`].
    const TEST_SIGNATURE: &str = include_str!("../fixtures/Orca.exe.sig");
    const SIGNED: &[u8] = b"orca update test file\n";

    fn list(version: &str, url: &str) -> String {
        format!(
            r#"{{"version":"{version}","notes":"x","platforms":{{"windows-x86_64":{{"signature":"{}","url":"{url}"}}}}}}"#,
            TEST_SIGNATURE.trim()
        )
    }

    fn offer(version: &str) -> Offer {
        let url = format!("{RELEASES}v{version}/{PROGRAM}");
        read_list(&list(version, &url), &Version::new(1, 0, 0))
            .expect("the list reads")
            .expect("it is newer")
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        let url = format!("{RELEASES}v1.0.0/{PROGRAM}");
        let now = Version::new(1, 0, 0);
        assert_eq!(read_list(&list("1.0.0", &url), &now), Ok(None));
        assert_eq!(read_list(&list("0.9.0", &url), &now), Ok(None));
        assert_eq!(offer("9.9.9").version, Version::new(9, 9, 9));
    }

    #[test]
    fn a_program_from_anywhere_else_is_refused() {
        let now = Version::new(1, 0, 0);
        for url in [
            "https://example.org/Orca.exe",
            "https://github.com/someone/else/releases/download/v9.9.9/Orca.exe",
            "https://github.com/watchthelight/Orca/releases/download/v9.9.8/Orca.exe",
            "http://github.com/watchthelight/Orca/releases/download/v9.9.9/Orca.exe",
        ] {
            assert!(matches!(read_list(&list("9.9.9", url), &now), Err(UpdateError::List(_))));
        }
    }

    #[test]
    fn the_signature_holds_for_its_bytes_key_and_version_only() {
        assert_eq!(verify_with(TEST_KEY, &offer("9.9.9"), SIGNED), Ok(()));
        assert!(verify_with(TEST_KEY, &offer("9.9.9"), &SIGNED[..SIGNED.len() - 1]).is_err());
        // Other bytes, another version in the list, and the release key in place of the test key.
        assert!(verify_with(TEST_KEY, &offer("9.9.9"), b"orca update test file!\n").is_err());
        assert!(verify_with(TEST_KEY, &offer("9.9.10"), SIGNED).is_err());
        assert!(verify(&offer("9.9.9"), SIGNED).is_err());
    }

    #[test]
    fn requests_stay_on_the_release_hosts() {
        let ok = |url: &str| allowed(&reqwest::Url::parse(url).expect("a url"));
        assert!(ok(LATEST));
        assert!(ok("https://release-assets.githubusercontent.com/x"));
        assert!(!ok("http://github.com/watchthelight/Orca/releases/latest/download/latest.json"));
        assert!(!ok("https://github.com.example.org/x"));
        assert!(!ok("https://github.com:8443/x"));
    }

    #[tokio::test]
    async fn a_broken_download_reports_partial_progress_and_returns_no_program()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let server = std::thread::spawn(move || -> std::io::Result<()> {
            let (mut socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(Duration::from_secs(5)))?;
            for line in BufReader::new(&socket).lines() {
                if line?.is_empty() {
                    break;
                }
            }
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\npart")
        });
        // Exercise the body reader alone. The release URL checks stay in fetch.
        let response =
            client(Duration::from_secs(5))?.get(format!("http://{address}")).send().await?;
        let mut reports = Vec::new();
        let result = read_body(response, MAX_PROGRAM_BYTES, &mut |n, total| {
            reports.push((n, total));
        })
        .await;
        server.join().expect("test server")?;
        assert_eq!(result, Err(UpdateError::Network("the download broke off".into())));
        assert_eq!(reports.first(), Some(&(0, Some(100))));
        assert_eq!(reports.last(), Some(&(4, Some(100))));
        Ok(())
    }

    #[test]
    fn the_new_program_takes_the_place_and_the_old_one_is_cleared() {
        let folder = std::env::temp_dir().join(format!("orca-update-test-{}", std::process::id()));
        std::fs::create_dir(&folder).expect("a fresh folder");
        let running = folder.join("Orca.exe");
        std::fs::write(&running, b"old").expect("the old program");
        let profile = folder.join("profile.json");
        std::fs::write(&profile, b"{}").expect("profile");
        let fresh = folder.join("Orca.exe.new");
        std::fs::write(&fresh, b"partial").expect("interrupted write");
        clear_leftover(&running);
        assert!(!fresh.exists());
        assert_eq!(std::fs::read(&running).expect("read"), b"old");

        let blocked = folder.join("Orca.exe.old");
        std::fs::create_dir(&blocked).expect("block the backup path");
        assert!(matches!(place(&running, b"new"), Err(UpdateError::Place(_))));
        assert_eq!(std::fs::read(&running).expect("read"), b"old");
        assert!(!fresh.exists());
        std::fs::remove_dir(blocked).expect("unblock the backup path");

        place(&running, b"new").expect("placed");
        assert_eq!(std::fs::read(&running).expect("read"), b"new");
        assert_eq!(std::fs::read(folder.join("Orca.exe.old")).expect("read"), b"old");
        clear_leftover(&running);
        assert!(!folder.join("Orca.exe.old").exists());
        assert_eq!(std::fs::read(&profile).expect("read"), b"{}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}

// <wtl> project: orca | file: crates/diag/src/report.rs | author: watchthelight </wtl>
//! Sends one report to Orca's report service. This is the only code in Orca that sends anything
//! about Orca itself, and it runs only for a report the listener chose: a crash note from the
//! crash window, the log from "Send logs", or the usage counts they switched on. It also keeps
//! and fetches the sealed invitation of a short link (`put_link`, `take_link`), which says
//! nothing about Orca or the person and cannot be opened without the link.
//!
//! The request goes to `https://api.orca.watchthelight.org/v1/<kind>` and nowhere else: https
//! only, the default port, no redirects, no proxy. The body is JSON the window showed before it
//! was sent. Nothing names the computer or the person unless they typed it into the report.
//! The service keeps reports for 90 days (docs/legal/privacy.md).

use std::sync::Once;
use std::time::Duration;

use serde::Serialize;
use thiserror::Error;

/// The report service.
pub const HOST: &str = "api.orca.watchthelight.org";
/// The most a report may weigh. The service refuses more.
pub const MAX_BYTES: usize = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);

/// What a report is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Logs,
    Crash,
    Usage,
}

impl Kind {
    fn path(self) -> &'static str {
        match self {
            Self::Logs => "logs",
            Self::Crash => "crash",
            Self::Usage => "usage",
        }
    }
}

#[derive(Debug, Error)]
pub enum ReportError {
    #[error("the report is larger than the service takes")]
    TooLarge,
    #[error("no connection to the report service")]
    Network,
    #[error("the report service said {0}")]
    Refused(u16),
    #[error("the report could not be written")]
    Encode,
}

fn install_crypto_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // The provider the rest of Orca uses: it builds without a C compiler.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

/// The one way this module talks to the service: https only, the default port, no redirects, no
/// proxy, and a time limit.
fn client() -> Result<reqwest::Client, ReportError> {
    install_crypto_provider();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| ReportError::Network)
}

/// The address a report of this kind goes to.
pub fn address(kind: Kind) -> String {
    format!("https://{HOST}/v1/{}", kind.path())
}

/// Sends `body` as a report of `kind`. Gives back the service's reference for it, which the
/// window shows so the listener can name the report in an email.
pub async fn send(kind: Kind, body: &impl Serialize) -> Result<String, ReportError> {
    let bytes = serde_json::to_vec(body).map_err(|_| ReportError::Encode)?;
    if bytes.len() > MAX_BYTES {
        return Err(ReportError::TooLarge);
    }
    let answer = client()?
        .post(address(kind))
        .header("content-type", "application/json")
        .body(bytes)
        .send()
        .await
        .map_err(|_| ReportError::Network)?;
    let status = answer.status();
    if !status.is_success() {
        return Err(ReportError::Refused(status.as_u16()));
    }
    #[derive(serde::Deserialize)]
    struct Taken {
        reference: Option<String>,
    }
    let body = answer.bytes().await.unwrap_or_default();
    let taken: Option<Taken> = serde_json::from_slice(&body).ok();
    let reference = taken.and_then(|taken| taken.reference).unwrap_or_default();
    // A reference is a short code the service made; anything else is not shown.
    Ok(if reference.len() <= 16 && reference.bytes().all(|b| b.is_ascii_alphanumeric()) {
        reference
    } else {
        String::new()
    })
}

/// The most a sealed invitation may weigh; the service refuses more.
pub const MAX_LINK_BYTES: usize = 512;

/// Where a short link's sealed invitation is kept: `id` is 64 hexadecimal digits made from the
/// link's token (`orca_protocol::invite::ShortToken::lookup_id`), never the token itself.
pub fn link_address(id: &str) -> Option<String> {
    (id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("https://{HOST}/v1/links/{id}"))
}

/// Leaves a sealed invitation with the service for a short link. It keeps it for a day at most.
/// What is sent is the lookup id and the sealed bytes: the service cannot open them.
pub async fn put_link(id: &str, sealed: &[u8]) -> Result<(), ReportError> {
    let address = link_address(id).ok_or(ReportError::Encode)?;
    if sealed.len() > MAX_LINK_BYTES {
        return Err(ReportError::TooLarge);
    }
    let answer = client()?
        .put(address)
        .header("content-type", "application/octet-stream")
        .body(sealed.to_vec())
        .send()
        .await
        .map_err(|_| ReportError::Network)?;
    let status = answer.status();
    if status.is_success() { Ok(()) } else { Err(ReportError::Refused(status.as_u16())) }
}

/// Fetches the sealed invitation of a short link, which the service gives once and then
/// deletes. `None` when there is none: used already, expired, or never made.
pub async fn take_link(id: &str) -> Result<Option<Vec<u8>>, ReportError> {
    let address = link_address(id).ok_or(ReportError::Encode)?;
    let answer =
        client()?.post(format!("{address}/take")).send().await.map_err(|_| ReportError::Network)?;
    let status = answer.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(ReportError::Refused(status.as_u16()));
    }
    let bytes = answer.bytes().await.map_err(|_| ReportError::Network)?;
    if bytes.len() > MAX_LINK_BYTES {
        return Err(ReportError::TooLarge);
    }
    Ok(Some(bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::{Kind, address, link_address};

    #[test]
    fn reports_go_to_the_report_service_only() {
        assert_eq!(address(Kind::Logs), "https://api.orca.watchthelight.org/v1/logs");
        assert_eq!(address(Kind::Crash), "https://api.orca.watchthelight.org/v1/crash");
        assert_eq!(address(Kind::Usage), "https://api.orca.watchthelight.org/v1/usage");
    }

    #[test]
    fn links_go_to_the_report_service_by_lookup_id_only() {
        let id = "0f".repeat(32);
        assert_eq!(
            link_address(&id).as_deref(),
            Some(
                "https://api.orca.watchthelight.org/v1/links/0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f"
            )
        );
        assert_eq!(link_address("Ab3dE9xYz012"), None);
        assert_eq!(link_address(&"zz".repeat(32)), None);
        assert_eq!(link_address("../logs"), None);
    }
}

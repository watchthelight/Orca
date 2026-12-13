// <wtl> project: orca | file: apps/desktop/src-tauri/src/short_link.rs | author: watchthelight </wtl>
//! Short invitation links, `https://orca.watchthelight.org/j#<token>`
//! (docs/decisions/0006-invitations-without-a-server.md, "Short links").
//!
//! "Copy link" seals the Pod's ticket under a fresh token and leaves it with the report service
//! at an address made from the token. Joining with the link fetches it once, which deletes it,
//! and opens it with the token. The service sees neither the token nor the ticket. When the
//! service cannot be reached, "Copy link" hands over the long link instead, which needs no
//! service; the six-letter code never needs one.

use std::sync::Mutex;

use orca_diag::report;
use orca_protocol::invite::{Invitation, ShortToken, Ticket};

/// What a short link begins with.
pub const PREFIX: &str = "https://orca.watchthelight.org/j#";

/// The last link made short, so copying the same invitation again gives the same short link
/// instead of leaving a second copy with the service.
#[derive(Default)]
pub struct Shortened(Mutex<Option<(String, String)>>);

/// Why a short link could not be opened.
#[derive(Debug)]
pub enum OpenFailure {
    /// The service has nothing for it: used already, older than a day, or never made.
    Gone,
    /// What the service gave does not open with this token.
    Damaged,
    /// The service could not be reached.
    Network(String),
}

impl Shortened {
    /// The short form of an invitation link of the engine, `orca://join/<ticket>`.
    pub async fn shorten(&self, link: &str) -> Result<String, String> {
        if let Some((long, short)) = self.0.lock().map_err(|_| "busy")?.as_ref()
            && long == link
        {
            return Ok(short.clone());
        }
        let Ok(Invitation::Ticket(ticket)) = Invitation::parse(link) else {
            return Err("not an invitation link".to_owned());
        };
        let token = ShortToken::random().map_err(|error| error.to_string())?;
        let sealed = token.seal(&ticket).map_err(|error| error.to_string())?;
        report::put_link(&token.lookup_id(), &sealed).await.map_err(|error| error.to_string())?;
        let short = format!("{PREFIX}{}", token.as_str());
        *self.0.lock().map_err(|_| "busy")? = Some((link.to_owned(), short.clone()));
        log::info!(target: "orca::invite", "a short link was made");
        Ok(short)
    }
}

/// Fetches and opens the ticket a short link stands for. The service deletes it as it hands it
/// over, so this works once.
pub async fn open(token: &ShortToken) -> Result<Ticket, OpenFailure> {
    let sealed = report::take_link(&token.lookup_id())
        .await
        .map_err(|error| OpenFailure::Network(error.to_string()))?
        .ok_or(OpenFailure::Gone)?;
    token.open(&sealed).map_err(|_| OpenFailure::Damaged)
}

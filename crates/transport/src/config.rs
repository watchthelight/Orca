// <wtl> project: orca | file: crates/transport/src/config.rs | author: watchthelight </wtl>
//! What the endpoints of one process are configured with.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use iroh::{RelayMode, RelayUrl};

use crate::error::TransportError;

/// Which relays an endpoint may use. A relay named by anything else (a ticket, a lookup answer)
/// is ignored unless it is on this list.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Relays {
    /// The relays the iroh project runs, and its public lookup service.
    #[default]
    Public,
    /// No relay and no lookup service. Peers are found only by the addresses they are handed.
    /// For tests.
    Disabled,
    /// These relays only, as `https://` addresses. The public lookup service is still used.
    List(Vec<String>),
}

/// Settings of every endpoint this crate binds.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Config {
    /// Which relays may be used.
    pub relays: Relays,
    /// Tests: never use a direct path. The link stays on the relay.
    pub relay_only: bool,
}

/// The relays an endpoint trusts, kept in one comparable form.
#[derive(Clone, Debug)]
pub(crate) struct RelayAllow {
    mode: RelayMode,
    allowed: Arc<Vec<RelayUrl>>,
    /// How many relay addresses were dropped because they were not on the list.
    ignored: Arc<AtomicU64>,
}

impl RelayAllow {
    pub(crate) fn new(relays: &Relays) -> Result<Self, TransportError> {
        let mode = match relays {
            Relays::Public => iroh::endpoint::default_relay_mode(),
            Relays::Disabled => RelayMode::Disabled,
            Relays::List(urls) => {
                if urls.is_empty() {
                    return Err(TransportError::Config(
                        "an empty relay list; use Relays::Disabled for none".into(),
                    ));
                }
                let mut parsed = Vec::with_capacity(urls.len());
                for url in urls {
                    let parsed_url: RelayUrl = url.parse().map_err(|_| {
                        TransportError::Config("a relay address does not parse".into())
                    })?;
                    parsed.push(parsed_url);
                }
                RelayMode::custom(parsed)
            }
        };
        let allowed: Vec<RelayUrl> = mode.relay_map().urls::<Vec<RelayUrl>>();
        Ok(Self { mode, allowed: Arc::new(allowed), ignored: Arc::new(AtomicU64::new(0)) })
    }

    pub(crate) fn mode(&self) -> RelayMode {
        self.mode.clone()
    }

    pub(crate) fn is_disabled(&self) -> bool {
        matches!(self.mode, RelayMode::Disabled)
    }

    /// Whether this relay is on the configured list. The comparison is on the parsed address, so
    /// a trailing slash or a trailing dot in the host name does not matter.
    pub(crate) fn allows(&self, url: &RelayUrl) -> bool {
        let wanted = canonical(url);
        self.allowed.iter().any(|allowed| canonical(allowed) == wanted)
    }

    /// Like `allows`, and counts a relay that is turned away.
    pub(crate) fn allows_counted(&self, url: &RelayUrl) -> bool {
        let allowed = self.allows(url);
        if !allowed {
            self.ignored.fetch_add(1, Ordering::Relaxed);
        }
        allowed
    }

    /// Reads a relay address as it appears in a ticket and says whether it may be used. A relay
    /// that is turned away is counted.
    pub(crate) fn check_text(&self, text: &str) -> Option<RelayUrl> {
        let Ok(url) = text.parse::<RelayUrl>() else {
            self.ignored.fetch_add(1, Ordering::Relaxed);
            return None;
        };
        self.allows_counted(&url).then_some(url)
    }

    pub(crate) fn ignored(&self) -> u64 {
        self.ignored.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn allowed(&self) -> Arc<Vec<RelayUrl>> {
        Arc::clone(&self.allowed)
    }
}

/// Scheme, lower-case host without a final dot, port.
pub(crate) fn canonical(url: &RelayUrl) -> (String, String, Option<u16>) {
    let host = url.host_str().unwrap_or("").trim_end_matches('.').to_ascii_lowercase();
    (url.scheme().to_ascii_lowercase(), host, url.port_or_known_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_relay_is_allowed_whatever_the_slash_or_dot() {
        let allow = RelayAllow::new(&Relays::List(vec!["https://relay.example.org./".into()]))
            .expect("allow list");
        assert!(allow.check_text("https://relay.example.org").is_some());
        assert!(allow.check_text("https://relay.example.org/").is_some());
        assert!(allow.check_text("https://RELAY.example.org.").is_some());
        assert!(allow.check_text("https://relay.example.org:443/").is_some());
    }

    #[test]
    fn an_unlisted_relay_is_not_allowed() {
        let allow = RelayAllow::new(&Relays::List(vec!["https://relay.example.org".into()]))
            .expect("allow list");
        assert!(allow.check_text("https://other.example.org").is_none());
        assert!(allow.check_text("https://relay.example.org:8443").is_none());
        assert!(allow.check_text("http://relay.example.org").is_none());
        assert!(allow.check_text("not a url").is_none());
    }

    #[test]
    fn disabled_relays_allow_nothing() {
        let allow = RelayAllow::new(&Relays::Disabled).expect("allow list");
        assert!(allow.is_disabled());
        assert!(allow.check_text("https://relay.example.org").is_none());
    }

    #[test]
    fn public_relays_allow_the_default_map_and_nothing_else() {
        let allow = RelayAllow::new(&Relays::Public).expect("allow list");
        assert!(!allow.allowed().is_empty());
        let first = allow.allowed()[0].to_string();
        assert!(allow.check_text(&first).is_some());
        assert!(allow.check_text("https://relay.example.org").is_none());
    }

    #[test]
    fn bad_lists_are_refused() {
        assert!(RelayAllow::new(&Relays::List(vec![])).is_err());
        assert!(RelayAllow::new(&Relays::List(vec!["%%%".into()])).is_err());
    }
}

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
    /// Public relays that answered HTTPS, fastest first. None for custom
    /// configurations or when the check could not find a working route.
    online: Vec<RelayUrl>,
    /// How many relay addresses were dropped because they were not on the list.
    ignored: Arc<AtomicU64>,
}

impl RelayAllow {
    /// A public relay may answer QUIC discovery but fail its HTTPS handshake.
    /// Check iroh's existing ping route on both sides before choosing a route.
    pub(crate) async fn checked(relays: &Relays) -> Result<Self, TransportError> {
        let mut allow = Self::new(relays)?;
        if *relays != Relays::Public || allow.allowed.len() < 2 {
            return Ok(allow);
        }
        let online = Self::probe(allow.allowed.iter()).await;
        allow.prefer_online(&online);
        Ok(allow)
    }

    /// Only called with URLs from the built-in public relay map.
    pub(crate) async fn probe<'a>(relays: impl Iterator<Item = &'a RelayUrl>) -> Vec<RelayUrl> {
        // Use the same TLS provider as the catalog and updater.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
        let Ok(client) = reqwest::Client::builder()
            .no_proxy()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_millis(1500))
            .build()
        else {
            return Vec::new();
        };
        let mut checks = tokio::task::JoinSet::new();
        for relay in relays {
            let Ok(url) = relay.join("ping") else { continue };
            let request = client.get(url);
            let relay = relay.clone();
            checks.spawn(async move {
                let response = request.send().await.ok()?;
                response.status().is_success().then_some(relay)
            });
        }
        let mut online = Vec::new();
        while let Some(result) = checks.join_next().await {
            if let Ok(Some(relay)) = result {
                online.push(relay);
            }
        }
        online
    }

    pub(crate) fn prefer_online(&mut self, online: &[RelayUrl]) {
        self.online = online.iter().filter(|url| self.allowed.contains(url)).cloned().collect();
    }

    /// Each route has its own iroh home. Keep ticket trust separate from
    /// the narrower set of addresses allowed on any one connection.
    pub(crate) fn routes(&self) -> impl Iterator<Item = Option<RelayUrl>> + '_ {
        self.online.iter().cloned().map(Some).chain(self.online.is_empty().then_some(None))
    }

    /// Unpinned endpoints already let iroh retry every configured relay.
    pub(crate) fn missing(&self) -> impl Iterator<Item = &RelayUrl> {
        self.allowed.iter().filter(|url| !self.online.is_empty() && !self.online.contains(url))
    }

    pub(crate) fn pinned(&self, relay: &RelayUrl) -> Self {
        Self {
            mode: RelayMode::custom([relay.clone()]),
            allowed: Arc::new(vec![relay.clone()]),
            online: Vec::new(),
            ignored: self.ignored.clone(),
        }
    }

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
        Ok(Self {
            mode,
            allowed: Arc::new(allowed),
            online: Vec::new(),
            ignored: Arc::new(AtomicU64::new(0)),
        })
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
    fn host_prefers_reachable_relays_without_trusting_new_addresses() {
        let mut allow = RelayAllow::new(&Relays::Public).expect("public map");
        let all = allow.allowed();
        let other = "https://relay.example.org".parse::<RelayUrl>().expect("URL");
        allow.prefer_online(&[]);
        assert_eq!(allow.routes().collect::<Vec<_>>(), [None]);
        assert_eq!(allow.missing().count(), 0);
        assert_eq!(allow.mode().relay_map().urls::<Vec<_>>(), *all);
        allow.prefer_online(&[other.clone(), all[0].clone()]);
        assert_eq!(allow.routes().collect::<Vec<_>>(), [Some(all[0].clone())]);
        assert_eq!(allow.missing().cloned().collect::<Vec<_>>(), all[1..]);
        let route = allow.pinned(&all[0]);
        assert_eq!(route.mode().relay_map().urls::<Vec<_>>(), [all[0].clone()]);
        assert!(!route.allows(&all[1]));
        assert!(!allow.allows(&other));
        assert!(all.iter().all(|url| allow.allows(url)));
    }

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
        assert_eq!(allow.missing().count(), 0);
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

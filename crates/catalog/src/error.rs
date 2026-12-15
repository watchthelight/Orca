// <wtl> project: orca | file: crates/catalog/src/error.rs | author: watchthelight </wtl>
//! Errors of the catalog crate.
//!
//! No variant carries a token, a client secret, an authorization code or a response body. The text
//! of an error is safe to log and to show.

use thiserror::Error;

/// Why a catalog call or a sign-in did not work.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CatalogError {
    /// No token can be had: nobody is signed in and no development credentials are present.
    #[error("not signed in")]
    NotReady,
    /// The provider refused the credentials, or the sign-in did not finish.
    #[error("sign-in failed: {0}")]
    Auth(String),
    /// The provider asked the client to slow down for longer than this crate waits.
    #[error("rate limited by the provider (retry after {retry_after_secs:?} s)")]
    RateLimited {
        /// The `Retry-After` value, when the provider sent one.
        retry_after_secs: Option<u64>,
    },
    /// The provider's quota for this app is used up. Retrying does not help until it resets.
    #[error("provider quota used up (retry after {retry_after_secs:?} s)")]
    QuotaExceeded {
        /// The `Retry-After` value, when the provider sent one.
        retry_after_secs: Option<u64>,
    },
    /// The provider answered with a status this crate does not handle.
    #[error("the provider answered with status {0}")]
    Status(u16),
    /// The connection failed, timed out or was cut.
    #[error("network error: {0}")]
    Network(String),
    /// The answer did not have the expected shape.
    #[error("unexpected answer from the provider: {0}")]
    BadResponse(String),
    /// The answer was larger than the size cap.
    #[error("the answer is larger than the {0} byte cap")]
    TooLarge(usize),
    /// A request would have gone to an address that is not on the allow-list.
    #[error("address refused: {0}")]
    Blocked(String),
    /// The caller passed a value that cannot be a query.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The token store failed.
    #[error("token store: {0}")]
    Store(String),
}

impl CatalogError {
    /// Whether the catalog could not be asked or did not answer, rather than said no: the same
    /// question may get an answer a moment later.
    pub fn passes(&self) -> bool {
        matches!(self, Self::NotReady | Self::Network(_) | Self::RateLimited { .. })
    }
}

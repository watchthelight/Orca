// <wtl> project: orca | file: crates/catalog/src/store.rs | author: watchthelight </wtl>
//! Where the refresh token of a signed-in listener is kept between runs.

use std::fmt;
use std::sync::Mutex;

use crate::error::CatalogError;
use crate::secret::Secret;

/// Keeps one refresh token. Access tokens are never stored.
pub trait TokenStore: Send + Sync + fmt::Debug {
    /// The stored refresh token, if there is one.
    fn load(&self) -> Result<Option<Secret>, CatalogError>;
    /// Replaces the stored refresh token.
    fn save(&self, token: &Secret) -> Result<(), CatalogError>;
    /// Removes the stored refresh token. Removing nothing is not an error.
    fn clear(&self) -> Result<(), CatalogError>;
}

/// A store that lives as long as the process. Used in tests and when the listener does not want
/// to stay signed in.
#[derive(Debug, Default)]
pub struct MemoryTokenStore {
    token: Mutex<Option<Secret>>,
}

impl MemoryTokenStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl TokenStore for MemoryTokenStore {
    fn load(&self) -> Result<Option<Secret>, CatalogError> {
        Ok(self.token.lock().map_err(|_| poisoned())?.clone())
    }

    fn save(&self, token: &Secret) -> Result<(), CatalogError> {
        *self.token.lock().map_err(|_| poisoned())? = Some(token.clone());
        Ok(())
    }

    fn clear(&self) -> Result<(), CatalogError> {
        *self.token.lock().map_err(|_| poisoned())? = None;
        Ok(())
    }
}

fn poisoned() -> CatalogError {
    CatalogError::Store("the store lock is poisoned".into())
}

#[cfg(windows)]
pub use windows_store::WindowsCredentialStore;

#[cfg(windows)]
mod windows_store {
    use orca_protocol::ProviderKind;

    use super::{CatalogError, Secret, TokenStore};

    /// Service name under which the entries show up in the Windows Credential Manager.
    const SERVICE: &str = "Orca";

    /// Keeps the refresh token in the Windows Credential Manager, under the signed-in Windows
    /// user. One entry per provider.
    #[derive(Debug)]
    pub struct WindowsCredentialStore {
        user: String,
    }

    impl WindowsCredentialStore {
        /// The entry for one provider's refresh token.
        pub fn new(provider: ProviderKind) -> Self {
            let name = match provider {
                ProviderKind::Spotify => "spotify",
                ProviderKind::Tidal => "tidal",
                _ => "other",
            };
            Self { user: format!("catalog-{name}-refresh-token") }
        }

        /// The entry for a sign-in that is not a music service's, such as Discord's.
        pub fn named(name: &str) -> Self {
            Self { user: format!("orca-{name}-refresh-token") }
        }

        fn entry(&self) -> Result<keyring::Entry, CatalogError> {
            keyring::Entry::new(SERVICE, &self.user)
                .map_err(|e| CatalogError::Store(format!("credential store: {e}")))
        }
    }

    impl TokenStore for WindowsCredentialStore {
        fn load(&self) -> Result<Option<Secret>, CatalogError> {
            match self.entry()?.get_password() {
                Ok(text) if text.is_empty() => Ok(None),
                Ok(text) => Ok(Some(Secret::new(text))),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(CatalogError::Store(format!("read failed: {e}"))),
            }
        }

        fn save(&self, token: &Secret) -> Result<(), CatalogError> {
            self.entry()?
                .set_password(token.expose())
                .map_err(|e| CatalogError::Store(format!("write failed: {e}")))
        }

        fn clear(&self) -> Result<(), CatalogError> {
            match self.entry()?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(CatalogError::Store(format!("delete failed: {e}"))),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Talks to the real Windows Credential Manager under a name no real run uses.
        #[test]
        #[ignore = "writes to the Windows Credential Manager"]
        fn round_trip_in_the_credential_manager() {
            let store = WindowsCredentialStore { user: "catalog-test-refresh-token".into() };
            store.clear().expect("clear");
            assert_eq!(store.load().expect("load"), None);
            store.save(&Secret::new("refresh-value-for-test")).expect("save");
            assert_eq!(store.load().expect("load"), Some(Secret::new("refresh-value-for-test")));
            store.save(&Secret::new("second-value")).expect("overwrite");
            assert_eq!(store.load().expect("load"), Some(Secret::new("second-value")));
            store.clear().expect("clear");
            assert_eq!(store.load().expect("load"), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip() {
        let store = MemoryTokenStore::new();
        assert_eq!(store.load().expect("load"), None);
        store.save(&Secret::new("r1")).expect("save");
        assert_eq!(store.load().expect("load"), Some(Secret::new("r1")));
        store.save(&Secret::new("r2")).expect("save");
        assert_eq!(store.load().expect("load"), Some(Secret::new("r2")));
        store.clear().expect("clear");
        store.clear().expect("clear twice");
        assert_eq!(store.load().expect("load"), None);
    }
}

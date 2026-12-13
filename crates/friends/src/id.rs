// <wtl> project: orca | file: crates/friends/src/id.rs | author: watchthelight </wtl>
//! The Orca id: an Ed25519 key pair made on this computer the first time it is needed. The
//! public half names the person to the report service and in Pods; the private half signs the
//! requests and never leaves the computer (docs/decisions/0014-friends-presence-and-listed-pods.md).

use std::fmt;
use std::sync::Mutex;

use data_encoding::HEXLOWER;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

use crate::FriendsError;

/// The public half of an Orca id.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OrcaId(pub [u8; 32]);

impl OrcaId {
    /// Reads 64 lowercase hex characters.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != 64
            || !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return None;
        }
        let bytes = HEXLOWER.decode(text.as_bytes()).ok()?;
        Some(Self(bytes.try_into().ok()?))
    }

    pub fn hex(&self) -> String {
        HEXLOWER.encode(&self.0)
    }
}

impl fmt::Display for OrcaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.hex())
    }
}

impl fmt::Debug for OrcaId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The first eight characters are enough to tell ids apart in a log.
        write!(f, "OrcaId({}..)", &self.hex()[..8])
    }
}

/// The key pair of this computer's Orca id.
pub struct Identity {
    key: SigningKey,
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity").field("id", &self.id()).finish_non_exhaustive()
    }
}

impl Identity {
    /// A new id from the operating system's random numbers.
    pub fn generate() -> Result<Self, FriendsError> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|_| FriendsError::Random)?;
        Ok(Self::from_seed(seed))
    }

    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self { key: SigningKey::from_bytes(&seed) }
    }

    pub fn seed(&self) -> [u8; 32] {
        self.key.to_bytes()
    }

    pub fn id(&self) -> OrcaId {
        OrcaId(self.key.verifying_key().to_bytes())
    }

    /// The `Authorization` header of one request: the id, the time and the signature over the
    /// lines the service checks (services/reports/src/friends.js, `signedText`).
    pub fn authorization(&self, method: &str, path: &str, body: &[u8], seconds: u64) -> String {
        let text = signed_text(method, path, seconds, body);
        let signature = self.key.sign(text.as_bytes());
        format!("Orca {}.{seconds}.{}", self.id(), HEXLOWER.encode(&signature.to_bytes()))
    }
}

/// What a request signs.
pub(crate) fn signed_text(method: &str, path: &str, seconds: u64, body: &[u8]) -> String {
    let hash = HEXLOWER.encode(&Sha256::digest(body));
    format!("orca/1 api\n{method}\n{path}\n{seconds}\n{hash}")
}

/// Where the private half is kept.
pub trait KeyStore: Send + Sync + fmt::Debug {
    fn load(&self) -> Result<Option<[u8; 32]>, FriendsError>;
    fn save(&self, seed: &[u8; 32]) -> Result<(), FriendsError>;
    fn clear(&self) -> Result<(), FriendsError>;
}

/// Loads the id from `store`, or makes one and keeps it there.
pub fn load_or_make(store: &dyn KeyStore) -> Result<Identity, FriendsError> {
    if let Some(seed) = store.load()? {
        return Ok(Identity::from_seed(seed));
    }
    let made = Identity::generate()?;
    store.save(&made.seed())?;
    Ok(made)
}

/// A store in memory, for tests.
#[derive(Debug, Default)]
pub struct MemoryKeyStore {
    seed: Mutex<Option<[u8; 32]>>,
}

impl KeyStore for MemoryKeyStore {
    fn load(&self) -> Result<Option<[u8; 32]>, FriendsError> {
        Ok(*self.seed.lock().map_err(|_| FriendsError::Store("poisoned".into()))?)
    }

    fn save(&self, seed: &[u8; 32]) -> Result<(), FriendsError> {
        *self.seed.lock().map_err(|_| FriendsError::Store("poisoned".into()))? = Some(*seed);
        Ok(())
    }

    fn clear(&self) -> Result<(), FriendsError> {
        *self.seed.lock().map_err(|_| FriendsError::Store("poisoned".into()))? = None;
        Ok(())
    }
}

#[cfg(windows)]
pub use windows_store::WindowsKeyStore;

#[cfg(windows)]
mod windows_store {
    use data_encoding::HEXLOWER;

    use super::KeyStore;
    use crate::FriendsError;

    /// Keeps the private half in the Windows Credential Manager under the signed-in Windows
    /// user, next to the music services' sign-ins.
    #[derive(Debug, Default)]
    pub struct WindowsKeyStore;

    fn entry() -> Result<keyring::Entry, FriendsError> {
        keyring::Entry::new("Orca", "orca-identity")
            .map_err(|e| FriendsError::Store(format!("credential store: {e}")))
    }

    impl KeyStore for WindowsKeyStore {
        fn load(&self) -> Result<Option<[u8; 32]>, FriendsError> {
            match entry()?.get_password() {
                Ok(text) => {
                    let bytes = HEXLOWER
                        .decode(text.as_bytes())
                        .map_err(|_| FriendsError::Store("the kept id is damaged".into()))?;
                    Ok(Some(
                        bytes
                            .try_into()
                            .map_err(|_| FriendsError::Store("the kept id is damaged".into()))?,
                    ))
                }
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(FriendsError::Store(format!("read failed: {e}"))),
            }
        }

        fn save(&self, seed: &[u8; 32]) -> Result<(), FriendsError> {
            entry()?
                .set_password(&HEXLOWER.encode(seed))
                .map_err(|e| FriendsError::Store(format!("write failed: {e}")))
        }

        fn clear(&self) -> Result<(), FriendsError> {
            match entry()?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(FriendsError::Store(format!("delete failed: {e}"))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    use super::*;

    #[test]
    fn an_id_reads_back_and_refuses_what_is_not_one() {
        let id = Identity::from_seed([7; 32]).id();
        assert_eq!(OrcaId::parse(&id.hex()), Some(id));
        assert_eq!(OrcaId::parse(&id.hex().to_uppercase()), None);
        assert_eq!(OrcaId::parse("abc"), None);
        assert!(format!("{id:?}").len() < 20, "a log shows only the start");
    }

    #[test]
    fn the_signature_covers_method_path_time_and_body() {
        let me = Identity::from_seed([3; 32]);
        let header =
            me.authorization("POST", "/v1/friends/ask", b"{\"code\":\"ABC\"}", 1_800_000_000);
        let rest = header.strip_prefix("Orca ").expect("scheme");
        let parts: Vec<&str> = rest.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], me.id().hex());
        let signature = HEXLOWER.decode(parts[2].as_bytes()).expect("hex");
        let signature = Signature::from_slice(&signature).expect("64 bytes");
        let key = VerifyingKey::from_bytes(&me.id().0).expect("key");
        let text = signed_text("POST", "/v1/friends/ask", 1_800_000_000, b"{\"code\":\"ABC\"}");
        assert!(key.verify(text.as_bytes(), &signature).is_ok());
        let other = signed_text("POST", "/v1/friends/ask", 1_800_000_000, b"{\"code\":\"XYZ\"}");
        assert!(key.verify(other.as_bytes(), &signature).is_err());
    }

    #[test]
    fn an_id_is_made_once_and_then_kept() {
        let store = MemoryKeyStore::default();
        let first = load_or_make(&store).expect("made").id();
        let again = load_or_make(&store).expect("loaded").id();
        assert_eq!(first, again);
        store.clear().expect("clear");
        assert_ne!(load_or_make(&store).expect("new").id(), first);
    }
}

// <wtl> project: orca | file: crates/catalog/src/pkce.rs | author: watchthelight </wtl>
//! PKCE (RFC 7636) values and random tokens for the sign-in flow.

use data_encoding::BASE64URL_NOPAD;
use sha2::{Digest, Sha256};

use crate::error::CatalogError;
use crate::secret::Secret;

/// Random bytes behind a code verifier. 48 bytes give 64 characters, inside the 43 to 128 that the
/// RFC allows.
const VERIFIER_BYTES: usize = 48;
/// Random bytes behind the `state` value.
const STATE_BYTES: usize = 32;

/// A code verifier and the challenge that goes with it.
#[derive(Debug)]
pub(crate) struct Pkce {
    pub verifier: Secret,
    pub challenge: String,
}

impl Pkce {
    pub(crate) fn generate() -> Result<Self, CatalogError> {
        let verifier = random_token(VERIFIER_BYTES)?;
        let challenge = challenge_for(&verifier);
        Ok(Self { verifier: Secret::new(verifier), challenge })
    }
}

/// The S256 challenge: base64url without padding of the SHA-256 of the verifier.
pub(crate) fn challenge_for(verifier: &str) -> String {
    BASE64URL_NOPAD.encode(&Sha256::digest(verifier.as_bytes()))
}

/// A random `state` value for one sign-in.
pub(crate) fn random_state() -> Result<String, CatalogError> {
    random_token(STATE_BYTES)
}

fn random_token(len: usize) -> Result<String, CatalogError> {
    let mut bytes = vec![0u8; len];
    getrandom::fill(&mut bytes)
        .map_err(|_| CatalogError::Auth("the system has no random numbers".into()))?;
    Ok(BASE64URL_NOPAD.encode(&bytes))
}

/// Equality that takes the same time wherever the first difference is.
pub(crate) fn same_text(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_7636_appendix_b_example() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(challenge_for(verifier), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn generated_values_follow_the_rfc() {
        let pkce = Pkce::generate().expect("random numbers");
        let verifier = pkce.verifier.expose();
        assert!((43..=128).contains(&verifier.len()));
        assert!(verifier.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_eq!(pkce.challenge, challenge_for(verifier));
        assert_eq!(pkce.challenge.len(), 43);
        assert!(!pkce.challenge.contains('='));
        let other = Pkce::generate().expect("random numbers");
        assert_ne!(other.verifier, pkce.verifier);
    }

    #[test]
    fn states_are_random_and_long() {
        let a = random_state().expect("random numbers");
        let b = random_state().expect("random numbers");
        assert_ne!(a, b);
        assert!(a.len() >= 32);
    }

    #[test]
    fn text_comparison() {
        assert!(same_text("abc", "abc"));
        assert!(!same_text("abc", "abd"));
        assert!(!same_text("abc", "ab"));
        assert!(same_text("", ""));
    }
}

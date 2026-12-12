// <wtl> project: orca | file: crates/catalog/src/secret.rs | author: watchthelight </wtl>
//! A string that never shows up in `Debug` output.

use std::fmt;

/// A token, a client secret or a refresh token. `Debug` prints a fixed marker, and there is no
/// `Display`. The text is reachable only through [`Secret::expose`].
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Wraps a value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The wrapped text. Callers put it on the wire or into the credential store and nowhere else.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Whether the value is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<hidden>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_the_value() {
        let secret = Secret::new("abc-not-a-real-value");
        let shown = format!("{secret:?} {:?}", Some(&secret));
        assert!(!shown.contains("abc-not"));
        assert_eq!(secret.expose(), "abc-not-a-real-value");
    }
}

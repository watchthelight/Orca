// <wtl> project: orca | file: crates/protocol/src/validate.rs | author: watchthelight </wtl>
//! Limits on what the other side may send.
//!
//! Everything that arrives from a peer is data from a stranger until it has passed these checks.
//! `frame::decode` runs them on every message, so code above this crate never sees a message
//! that breaks a limit.

use thiserror::Error;

/// Largest integer a JavaScript number holds exactly. Counters and times stay below it because
/// the interface receives them as JSON numbers.
pub const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

/// Display name: characters.
pub const MAX_NAME_CHARS: usize = 40;
/// Display name: bytes of UTF-8.
pub const MAX_NAME_BYTES: usize = 120;
/// Application version text: bytes.
pub const MAX_APP_BYTES: usize = 32;
/// Track title and album title: bytes each.
pub const MAX_TITLE_BYTES: usize = 300;
/// One artist name: bytes.
pub const MAX_ARTIST_BYTES: usize = 150;
/// Artists on one track.
pub const MAX_ARTISTS: usize = 8;
/// Version note: bytes.
pub const MAX_VERSION_BYTES: usize = 100;
/// Provider track id: bytes.
pub const MAX_REF_BYTES: usize = 64;
/// Provider ids on one track.
pub const MAX_REFS: usize = 4;
/// A dedication on a queued track: characters, and bytes of UTF-8.
pub const MAX_NOTE_CHARS: usize = 80;
pub const MAX_NOTE_BYTES: usize = 240;
/// A line of Pod chat: characters, and bytes of UTF-8.
pub const MAX_CHAT_CHARS: usize = 500;
pub const MAX_CHAT_BYTES: usize = 1500;
/// Longest track, one day.
pub const MAX_DURATION_MS: u32 = 86_400_000;
/// Items in one `add`.
pub const MAX_ADD_ITEMS: usize = 50;
/// Items in a Pod queue: history, current and upcoming together.
pub const MAX_QUEUE_ITEMS: usize = 500;
/// A profile picture: decoded bytes of WebP.
pub const MAX_PICTURE_BYTES: usize = 32 * 1024;
/// The longest cover address a track carries. Covers of Spotify and TIDAL take under 100.
pub const MAX_ARTWORK_BYTES: usize = 256;
/// Capabilities named in one profile.
pub const MAX_CAPS: usize = 32;

/// A message that parsed but breaks a rule of the protocol.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("{field}: {problem}")]
pub struct Invalid {
    /// Which field, as a dotted path.
    pub field: &'static str,
    /// What is wrong with it.
    pub problem: &'static str,
}

impl Invalid {
    /// A rule was broken.
    pub const fn new(field: &'static str, problem: &'static str) -> Self {
        Self { field, problem }
    }
}

/// Checks that go beyond what the type system and the JSON parser enforce.
pub trait Validate {
    /// `Ok` when every limit holds.
    fn validate(&self) -> Result<(), Invalid>;
}

impl<T: Validate> Validate for Option<T> {
    fn validate(&self) -> Result<(), Invalid> {
        match self {
            Some(inner) => inner.validate(),
            None => Ok(()),
        }
    }
}

/// Fails with `problem` unless `ok`.
pub(crate) fn ensure(ok: bool, field: &'static str, problem: &'static str) -> Result<(), Invalid> {
    if ok { Ok(()) } else { Err(Invalid::new(field, problem)) }
}

/// Counters and times must stay exact in a JSON number.
pub(crate) fn safe_integer(value: u64, field: &'static str) -> Result<(), Invalid> {
    ensure(value <= MAX_SAFE_INTEGER, field, "larger than 2^53 - 1")
}

/// Text that is shown to a person: bounded length, one line, no control characters.
pub(crate) fn text(value: &str, max_bytes: usize, field: &'static str) -> Result<(), Invalid> {
    ensure(!value.is_empty(), field, "empty")?;
    ensure(value.len() <= max_bytes, field, "too long")?;
    ensure(!value.chars().any(char::is_control), field, "contains a control character")?;
    ensure(!value.chars().any(is_line_break), field, "contains a line break")
}

/// The two Unicode separators that end a line without being control characters.
const fn is_line_break(c: char) -> bool {
    matches!(c, '\u{2028}' | '\u{2029}')
}

/// Characters that change the direction of the text around them. They can make a name read as
/// something else, so names may not contain them.
const fn is_direction_mark(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// A display name as a person typed it.
pub(crate) fn display_name(value: &str, field: &'static str) -> Result<(), Invalid> {
    text(value, MAX_NAME_BYTES, field)?;
    ensure(value.chars().count() <= MAX_NAME_CHARS, field, "too many characters")?;
    ensure(!value.chars().any(is_direction_mark), field, "contains a text direction mark")?;
    ensure(value.trim() == value, field, "starts or ends with white space")
}

/// A dedication as a person typed it: one line, like a name, at most 80 characters.
pub(crate) fn note(value: &str, field: &'static str) -> Result<(), Invalid> {
    text(value, MAX_NOTE_BYTES, field)?;
    ensure(value.chars().count() <= MAX_NOTE_CHARS, field, "too many characters")?;
    ensure(!value.chars().any(is_direction_mark), field, "contains a text direction mark")?;
    ensure(value.trim() == value, field, "starts or ends with white space")
}

/// A line of Pod chat: one line of text, at most 500 characters, no direction marks.
pub(crate) fn chat(value: &str, field: &'static str) -> Result<(), Invalid> {
    text(value, MAX_CHAT_BYTES, field)?;
    ensure(value.chars().count() <= MAX_CHAT_CHARS, field, "too many characters")?;
    ensure(!value.chars().any(is_direction_mark), field, "contains a text direction mark")?;
    ensure(value.trim() == value, field, "starts or ends with white space")
}

/// An ISRC in its compact form: two letters, three letters or digits, seven digits.
pub(crate) fn isrc(value: &str, field: &'static str) -> Result<(), Invalid> {
    let bytes = value.as_bytes();
    ensure(bytes.len() == 12, field, "not 12 characters")?;
    let ok = bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..5].iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && bytes[5..].iter().all(u8::is_ascii_digit);
    ensure(ok, field, "not an ISRC in upper case")
}

/// A provider's track id: short and from a small alphabet, so it is safe to put in a link.
pub(crate) fn provider_id(value: &str, field: &'static str) -> Result<(), Invalid> {
    ensure(!value.is_empty(), field, "empty")?;
    ensure(value.len() <= MAX_REF_BYTES, field, "too long")?;
    let ok =
        value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.'));
    ensure(ok, field, "contains a character outside A-Z a-z 0-9 _ - : .")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(display_name("Sam", "name").is_ok());
        assert!(display_name("S", "name").is_ok());
        assert!(display_name(&"x".repeat(40), "name").is_ok());
        assert!(display_name(&"x".repeat(41), "name").is_err());
        assert!(display_name("", "name").is_err());
        assert!(display_name(" Sam", "name").is_err());
        assert!(display_name("Sam\n", "name").is_err());
        assert!(display_name("Sa\u{0007}m", "name").is_err());
        for mark in
            ['\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202E}', '\u{2066}', '\u{2069}']
        {
            assert!(display_name(&format!("Sam{mark}txt"), "name").is_err(), "{mark:?}");
        }
        // A name is one line.
        assert!(display_name("Sam\u{2028}Eve", "name").is_err());
        assert!(display_name("Sam\u{2029}Eve", "name").is_err());
        assert!(display_name("Sam\u{0085}Eve", "name").is_err());
        // Emoji sequences keep their joiners.
        assert!(display_name("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", "name").is_ok());
        // Forty characters of four bytes each are too many bytes.
        assert!(display_name(&"\u{1F3B5}".repeat(40), "name").is_err());
        assert!(display_name(&"\u{1F3B5}".repeat(30), "name").is_ok());
    }

    #[test]
    fn shown_text() {
        assert!(text("Subwoofer Lullaby", 300, "title").is_ok());
        assert!(text("\u{05E9}\u{05DC}\u{05D5}\u{05DD} \u{200F}(Live)", 300, "title").is_ok());
        assert!(text("", 300, "title").is_err());
        assert!(text(&"x".repeat(301), 300, "title").is_err());
        assert!(text("a\tb", 300, "title").is_err());
        assert!(text("a\u{0000}b", 300, "title").is_err());
        assert!(text("a\u{007F}b", 300, "title").is_err());
        assert!(text("a\u{009B}b", 300, "title").is_err());
        assert!(text("a\u{2028}b", 300, "title").is_err());
        assert!(text("a\u{2029}b", 300, "title").is_err());
    }

    #[test]
    fn isrcs() {
        assert!(isrc("TCAAW1157071", "isrc").is_ok());
        assert!(isrc("USRC17607839", "isrc").is_ok());
        assert!(isrc("usrc17607839", "isrc").is_err());
        assert!(isrc("US-RC1-76-07839", "isrc").is_err());
        assert!(isrc("USRC1760783", "isrc").is_err());
        assert!(isrc("USRC1760783X", "isrc").is_err());
        assert!(isrc("1SRC17607839", "isrc").is_err());
    }

    #[test]
    fn provider_ids() {
        assert!(provider_id("488529245", "id").is_ok());
        assert!(provider_id("4uLU6hMCjMI75M1A2tKUQC", "id").is_ok());
        assert!(provider_id("spotify:track:4uLU6hMCjMI75M1A2tKUQC", "id").is_ok());
        assert!(provider_id("", "id").is_err());
        assert!(provider_id("a b", "id").is_err());
        assert!(provider_id("a/b", "id").is_err());
        assert!(provider_id("a?b=c", "id").is_err());
        assert!(provider_id(&"a".repeat(65), "id").is_err());
    }

    #[test]
    fn integers() {
        assert!(safe_integer(MAX_SAFE_INTEGER, "seq").is_ok());
        assert!(safe_integer(MAX_SAFE_INTEGER + 1, "seq").is_err());
    }
}

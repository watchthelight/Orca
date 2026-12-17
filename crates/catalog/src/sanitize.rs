// <wtl> project: orca | file: crates/catalog/src/sanitize.rs | author: watchthelight </wtl>
//! Everything that comes back from a provider is untrusted. These helpers cut it down to what the
//! protocol accepts: one line of text of bounded length, an ISRC in its compact form, ids from a
//! small alphabet, artwork only from the provider's own image host.

use orca_protocol::validate::{
    MAX_ARTIST_BYTES, MAX_ARTISTS, MAX_DURATION_MS, MAX_REF_BYTES, MAX_TITLE_BYTES,
    MAX_VERSION_BYTES,
};
use orca_protocol::{ProviderKind, ProviderRef, Track, Validate};
use url::Url;

/// Cleans a line of text for display: control characters and line breaks become spaces, text
/// direction marks are dropped, white space is collapsed and the result is cut to `max_bytes` on a
/// character boundary. `None` when nothing is left.
pub(crate) fn clean_text(raw: &str, max_bytes: usize) -> Option<String> {
    let mut out = String::with_capacity(raw.len().min(max_bytes));
    let mut pending_space = false;
    for c in raw.chars() {
        if is_direction_mark(c) {
            continue;
        }
        if c.is_control() || c.is_whitespace() || matches!(c, '\u{2028}' | '\u{2029}') {
            pending_space = !out.is_empty();
            continue;
        }
        let needed = c.len_utf8() + usize::from(pending_space);
        if out.len() + needed > max_bytes {
            break;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(c);
    }
    (!out.is_empty()).then_some(out)
}

/// The characters that change the direction of the text around them.
const fn is_direction_mark(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// An ISRC in the compact upper-case form the protocol uses, or `None`.
///
/// Hyphens and spaces are removed first, so `US-RC1-76-07839` is accepted.
pub fn normalize_isrc(raw: &str) -> Option<String> {
    let compact: String =
        raw.chars().filter(|c| !matches!(c, '-' | ' ')).map(|c| c.to_ascii_uppercase()).collect();
    let bytes = compact.as_bytes();
    let ok = bytes.len() == 12
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..5].iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && bytes[5..].iter().all(u8::is_ascii_digit);
    ok.then_some(compact)
}

/// An id from a provider, in a form that is safe to put into a path and into the protocol.
pub(crate) fn safe_id(raw: &str) -> Option<String> {
    let ok = !raw.is_empty()
        && raw.len() <= MAX_REF_BYTES
        && raw.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    ok.then(|| raw.to_owned())
}

/// The id of a track for its reference. SoundCloud's may also hold `:` and `.`, which the
/// protocol allows in an id (a number, a dot and an address, `293.forss:flickermood`).
fn ref_id(provider: ProviderKind, raw: &str) -> Option<String> {
    if provider == ProviderKind::SoundCloud {
        let ok = !raw.is_empty()
            && raw.len() <= MAX_REF_BYTES
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.'));
        return ok.then(|| raw.to_owned());
    }
    safe_id(raw)
}

/// Turns an ISO 8601 duration such as `PT3M28S` or `PT1H2M3.5S` into milliseconds.
pub(crate) fn parse_iso_duration_ms(raw: &str) -> Option<u32> {
    let rest = raw.strip_prefix("PT")?;
    let mut total_ms: f64 = 0.0;
    let mut number = String::new();
    let mut seen_unit = false;
    for c in rest.chars() {
        if c.is_ascii_digit() || c == '.' {
            number.push(c);
            continue;
        }
        let value: f64 = number.parse().ok()?;
        number.clear();
        total_ms += match c {
            'H' => value * 3_600_000.0,
            'M' => value * 60_000.0,
            'S' => value * 1_000.0,
            _ => return None,
        };
        seen_unit = true;
    }
    if !number.is_empty() || !seen_unit || !total_ms.is_finite() || total_ms < 0.0 {
        return None;
    }
    let ms = total_ms.round();
    (ms <= f64::from(MAX_DURATION_MS)).then_some(ms as u32)
}

/// Accepts an artwork address only when it is `https` and on one of the provider's image hosts.
pub(crate) fn safe_artwork(raw: &str, hosts: &[&str]) -> Option<String> {
    if raw.len() > 512 || raw.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let host = url.host_str()?;
    let ok = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && hosts.iter().any(|allowed| host.eq_ignore_ascii_case(allowed));
    ok.then(|| url.to_string())
}

/// What a provider says about one track, before it is checked.
#[derive(Debug, Default)]
pub(crate) struct RawTrack {
    pub isrc: Option<String>,
    pub title: String,
    pub version: Option<String>,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u32>,
    pub explicit: Option<bool>,
    pub year: Option<u16>,
}

/// Builds a protocol track from provider data. `None` when the data cannot make a valid track:
/// no title, no artist, no duration, or a limit that cleaning cannot fix.
pub(crate) fn build_track(raw: RawTrack, provider: ProviderKind, id: &str) -> Option<Track> {
    let title = clean_text(&raw.title, MAX_TITLE_BYTES)?;
    let artists: Vec<String> = raw
        .artists
        .iter()
        .filter_map(|name| clean_text(name, MAX_ARTIST_BYTES))
        .take(MAX_ARTISTS)
        .collect();
    let duration_ms = raw.duration_ms.filter(|ms| (1..=MAX_DURATION_MS).contains(ms))?;
    let track = Track {
        artwork: None,
        isrc: raw.isrc.as_deref().and_then(normalize_isrc),
        title,
        artists,
        album: raw.album.as_deref().and_then(|a| clean_text(a, MAX_TITLE_BYTES)),
        version: raw.version.as_deref().and_then(|v| clean_text(v, MAX_VERSION_BYTES)),
        duration_ms,
        explicit: raw.explicit,
        year: raw.year.filter(|y| (1..=9999).contains(y)),
        refs: vec![ProviderRef { provider, id: ref_id(provider, id)? }],
    };
    // The last gate: whatever the protocol would refuse is dropped here.
    track.validate().ok()?;
    Some(track)
}

/// The year at the start of a date such as `2011-05-01` or `2011`.
pub(crate) fn year_of(date: &str) -> Option<u16> {
    let digits = date.get(..4)?;
    digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cleaned() {
        assert_eq!(
            clean_text("  Sub\twoofer\n Lullaby ", 100).as_deref(),
            Some("Sub woofer Lullaby")
        );
        assert_eq!(clean_text("a\u{0007}b", 100).as_deref(), Some("a b"));
        assert_eq!(clean_text("a\u{202E}b", 100).as_deref(), Some("ab"));
        assert_eq!(clean_text("a\u{2028}b", 100).as_deref(), Some("a b"));
        assert_eq!(clean_text("\u{0000}\n ", 100), None);
        assert_eq!(clean_text("", 100), None);
    }

    #[test]
    fn text_is_cut_on_a_character_boundary() {
        let cut = clean_text(&"\u{00E9}".repeat(100), 11).expect("some text is left");
        assert_eq!(cut.len(), 10);
        assert!(cut.chars().all(|c| c == '\u{00E9}'));
        assert_eq!(clean_text("abcdef", 3).as_deref(), Some("abc"));
        // A space that would end the text is not kept.
        assert_eq!(clean_text("abc def", 4).as_deref(), Some("abc"));
    }

    #[test]
    fn isrcs() {
        assert_eq!(normalize_isrc("tcaaw1157071").as_deref(), Some("TCAAW1157071"));
        assert_eq!(normalize_isrc("US-RC1-76-07839").as_deref(), Some("USRC17607839"));
        assert_eq!(normalize_isrc("USRC1760783"), None);
        assert_eq!(normalize_isrc("1SRC17607839"), None);
        assert_eq!(normalize_isrc(""), None);
    }

    #[test]
    fn ids() {
        assert!(safe_id("488529245").is_some());
        assert!(safe_id("4uLU6hMCjMI75M1A2tKUQC").is_some());
        assert!(safe_id("").is_none());
        assert!(safe_id("a/b").is_none());
        assert!(safe_id("a?b").is_none());
        assert!(safe_id(&"1".repeat(65)).is_none());
    }

    #[test]
    fn durations() {
        assert_eq!(parse_iso_duration_ms("PT3M28S"), Some(208_000));
        assert_eq!(parse_iso_duration_ms("PT3M28.562S"), Some(208_562));
        assert_eq!(parse_iso_duration_ms("PT1H2M3S"), Some(3_723_000));
        assert_eq!(parse_iso_duration_ms("PT45S"), Some(45_000));
        assert_eq!(parse_iso_duration_ms("PT0S"), Some(0));
        assert_eq!(parse_iso_duration_ms("P1D"), None);
        assert_eq!(parse_iso_duration_ms("PT"), None);
        assert_eq!(parse_iso_duration_ms("PT3"), None);
        assert_eq!(parse_iso_duration_ms("PT3X"), None);
        assert_eq!(parse_iso_duration_ms("PT99999H"), None);
        assert_eq!(parse_iso_duration_ms("3M28S"), None);
    }

    #[test]
    fn artwork_hosts() {
        let hosts = ["resources.tidal.com"];
        assert!(
            safe_artwork("https://resources.tidal.com/images/a/b/640x640.jpg", &hosts).is_some()
        );
        assert!(safe_artwork("http://resources.tidal.com/images/a.jpg", &hosts).is_none());
        assert!(safe_artwork("https://evil.example/images/a.jpg", &hosts).is_none());
        assert!(safe_artwork("https://resources.tidal.com.evil.example/a.jpg", &hosts).is_none());
        assert!(safe_artwork("https://user@resources.tidal.com/a.jpg", &hosts).is_none()); // scan:allow
        assert!(safe_artwork("https://resources.tidal.com:8443/a.jpg", &hosts).is_none());
        assert!(safe_artwork("data:image/png;base64,AAAA", &hosts).is_none());
        assert!(safe_artwork("not a url", &hosts).is_none());
    }

    fn raw() -> RawTrack {
        RawTrack {
            isrc: Some("tcaaw1157071".into()),
            title: "Subwoofer Lullaby".into(),
            artists: vec!["C418".into()],
            album: Some("Minecraft - Volume Alpha".into()),
            duration_ms: Some(208_562),
            year: Some(2011),
            ..RawTrack::default()
        }
    }

    #[test]
    fn a_good_track_passes_protocol_validation() {
        let track = build_track(raw(), ProviderKind::Tidal, "488529245").expect("valid");
        assert_eq!(track.isrc.as_deref(), Some("TCAAW1157071"));
        assert_eq!(track.refs[0].id, "488529245");
        assert!(track.validate().is_ok());
    }

    #[test]
    fn hostile_data_is_cut_down_or_refused() {
        let mut long = raw();
        long.title = "x".repeat(5_000);
        long.artists = (0..20).map(|n| format!("artist {n}\u{0007}")).collect();
        long.version = Some("v".repeat(1_000));
        let track = build_track(long, ProviderKind::Tidal, "1").expect("cut to fit");
        assert!(track.validate().is_ok());
        assert_eq!(track.artists.len(), MAX_ARTISTS);

        let mut no_artist = raw();
        no_artist.artists = vec!["\u{0000}".into()];
        assert!(build_track(no_artist, ProviderKind::Tidal, "1").is_none());

        let mut no_duration = raw();
        no_duration.duration_ms = Some(0);
        assert!(build_track(no_duration, ProviderKind::Tidal, "1").is_none());

        let mut bad_isrc = raw();
        bad_isrc.isrc = Some("nonsense".into());
        let track = build_track(bad_isrc, ProviderKind::Tidal, "1").expect("isrc is optional");
        assert_eq!(track.isrc, None);

        assert!(build_track(raw(), ProviderKind::Tidal, "../etc").is_none());
    }

    #[test]
    fn years() {
        assert_eq!(year_of("2011-05-01"), Some(2011));
        assert_eq!(year_of("2011"), Some(2011));
        assert_eq!(year_of("20"), None);
        assert_eq!(year_of("abcd"), None);
    }
}

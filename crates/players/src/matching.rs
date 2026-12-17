// <wtl> project: orca | file: crates/players/src/matching.rs | author: watchthelight </wtl>
//! Telling the wanted track from a wrong one, and refusing ids that cannot be loaded.

use orca_protocol::ProviderKind;

use crate::types::{Expect, ObservedTrack};

/// Whether `id` is shaped like a track id of this provider. Spotify ids are 22 base62 characters.
/// TIDAL ids are decimal digits, and so are Qobuz ids. YouTube Music ids are 11 characters of
/// letters, digits, `-` and `_`. Nothing is opened for an id that fails this, so the id never
/// reaches a link or a script.
pub fn valid_track_id(provider: ProviderKind, id: &str) -> bool {
    match provider {
        ProviderKind::Spotify => id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()),
        ProviderKind::Tidal => {
            (1..=19).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
        }
        // A number the page's script reads as one: no more digits than a script number holds
        // exactly, and no leading zero.
        ProviderKind::Qobuz | ProviderKind::AppleMusic => {
            (1..=15).contains(&id.len())
                && id.bytes().all(|b| b.is_ascii_digit())
                && !id.starts_with('0')
        }
        ProviderKind::YoutubeMusic => {
            id.len() == 11
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }
        // SoundCloud's number, or an address or a share-link code that its page follows to
        // the number (the same three forms as in orca-catalog's link.rs).
        ProviderKind::SoundCloud => soundcloud_id(id),
        // The simulated player takes any non-empty id without whitespace or control characters.
        ProviderKind::Simulated => {
            !id.is_empty()
                && id.len() <= 128
                && id.chars().all(|c| !c.is_whitespace() && !c.is_control())
        }
        _ => false,
    }
}

/// A SoundCloud track id has four forms: the number (1 to 12 digits, no leading zero), the
/// address `<user>:<track>` of lower case letters, digits, `-` and `_` (at most 64 bytes),
/// both together as `<number>.<address>` (at most 64 bytes), and `.<code>` for the code of an
/// `on.soundcloud.com` share link. The colon and the dot are what the protocol allows in an id
/// besides letters, digits, `-` and `_`.
fn soundcloud_id(id: &str) -> bool {
    let part = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    let number = |text: &str| {
        (1..=12).contains(&text.len())
            && text.bytes().all(|b| b.is_ascii_digit())
            && !text.starts_with('0')
    };
    let address = |text: &str| {
        text.len() <= 64
            && text.split_once(':').is_some_and(|(user, track)| part(user) && part(track))
    };
    let short = id.strip_prefix('.').is_some_and(|code| {
        (3..=24).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric())
    });
    let both = id.len() <= 64
        && id.split_once('.').is_some_and(|(first, rest)| number(first) && address(rest));
    number(id) || address(id) || both || short
}

/// A title reduced to what has to agree: lower case, letters and digits, single spaces, without a
/// trailing "feat." credit. Punctuation and spacing differ between the catalog and the players.
pub fn normalize_title(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut cut = lower.len();
    for marker in ["(feat", "[feat", "(ft.", "[ft.", "(ft ", "[ft ", " - feat", " feat."] {
        if let Some(at) = lower.find(marker) {
            cut = cut.min(at);
        }
    }
    words(&lower[..cut])
}

/// The title without a version at its end: a last part in round or square brackets, or after
/// " - ". "resonance (midwest emo version)" and "resonance - midwest emo version" both give
/// "resonance". A title that is only brackets stays as it is.
fn without_version(title: &str) -> &str {
    let trimmed = title.trim_end();
    let cut = if let Some(open) = trimmed.strip_suffix(')').and_then(|t| t.rfind('(')) {
        open
    } else if let Some(open) = trimmed.strip_suffix(']').and_then(|t| t.rfind('[')) {
        open
    } else if let Some(dash) = trimmed.rfind(" - ") {
        dash
    } else {
        return trimmed;
    };
    let base = trimmed[..cut].trim_end();
    if base.is_empty() { trimmed } else { base }
}

fn words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// The expected artists and the reported ones share at least one name, either contained in the
/// other. Players publish one string for all artists, in their own order and punctuation. When
/// either side has no names there is nothing to compare, and that is not a mismatch.
fn artists_overlap(expected: &[String], seen: &[String]) -> bool {
    let expected: Vec<String> = expected.iter().map(|a| words(&a.to_lowercase())).collect();
    let seen: Vec<String> = seen.iter().map(|a| words(&a.to_lowercase())).collect();
    if expected.iter().all(String::is_empty) || seen.iter().all(String::is_empty) {
        return true;
    }
    expected.iter().filter(|e| !e.is_empty()).any(|e| {
        seen.iter()
            .filter(|s| !s.is_empty())
            .any(|s| s.contains(e.as_str()) || e.contains(s.as_str()))
    })
}

/// How a loaded track compares with the wanted one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Title, artists and duration agree.
    Match,
    /// Title and artists agree and the player plays an excerpt of about 30 s or 60 s while the
    /// wanted track is longer.
    Preview,
    /// A different track. The text says what differed.
    Mismatch(String),
}

impl Verdict {
    pub fn is_wanted(&self) -> bool {
        !matches!(self, Self::Mismatch(_))
    }
}

/// Compares what the player holds with what was asked for. `tolerance_ms` is how far the
/// durations may differ: catalogs round to a second, players do not.
pub fn verify(expect: &Expect, seen: &ObservedTrack, tolerance_ms: u32) -> Verdict {
    let wanted = normalize_title(&expect.title);
    let shown = normalize_title(&seen.title);
    // A version in brackets ("resonance (midwest emo version)") may be left off by one side.
    // Then the two only count as the same track when the length says so too: without a length
    // to check, the original and a version of it cannot be told apart.
    let length_agrees =
        expect.duration_ms > 0 && seen.duration_ms.abs_diff(expect.duration_ms) <= tolerance_ms;
    let same_but_version = length_agrees
        && (normalize_title(without_version(&expect.title)) == shown
            || normalize_title(without_version(&seen.title)) == wanted);
    if wanted != shown && !same_but_version {
        return Verdict::Mismatch(format!("title is {:?}, wanted {:?}", seen.title, expect.title));
    }
    if !artists_overlap(&expect.artists, &seen.artists) {
        return Verdict::Mismatch(format!(
            "artist is {:?}, wanted {:?}",
            seen.artists, expect.artists
        ));
    }
    if expect.duration_ms == 0 || seen.duration_ms.abs_diff(expect.duration_ms) <= tolerance_ms {
        return Verdict::Match;
    }
    let near = |target: u32| seen.duration_ms.abs_diff(target) <= 1_500;
    // A preview is 30 or 60 seconds long, and 90 in Apple Music's web player for someone who is
    // not signed in (read on 2026-12-15: 89977 ms for two tracks).
    if expect.duration_ms > seen.duration_ms + tolerance_ms
        && (near(30_000) || near(60_000) || near(90_000))
    {
        return Verdict::Preview;
    }
    Verdict::Mismatch(format!(
        "length is {} ms, wanted {} ms",
        seen.duration_ms, expect.duration_ms
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preview_of_ninety_seconds_is_a_preview_and_not_another_track() {
        let expect =
            Expect { title: "Sweden".into(), artists: vec!["C418".into()], duration_ms: 215_500 };
        let seen = |duration_ms| ObservedTrack {
            title: "Sweden".into(),
            artists: vec!["C418".into()],
            album: None,
            duration_ms,
        };
        assert_eq!(verify(&expect, &seen(90_000), 2_000), Verdict::Preview);
        assert_eq!(verify(&expect, &seen(89_977), 2_000), Verdict::Preview);
        assert!(matches!(verify(&expect, &seen(120_000), 2_000), Verdict::Mismatch(_)));
    }

    #[test]
    fn qobuz_ids_are_numbers_a_script_holds_exactly() {
        assert!(valid_track_id(ProviderKind::Qobuz, "124039560"));
        assert!(valid_track_id(ProviderKind::Qobuz, "7"));
        assert!(!valid_track_id(ProviderKind::Qobuz, ""));
        assert!(!valid_track_id(ProviderKind::Qobuz, "0124"));
        assert!(!valid_track_id(ProviderKind::Qobuz, "1234567890123456"));
        assert!(!valid_track_id(ProviderKind::Qobuz, "12a4"));
        assert!(!valid_track_id(ProviderKind::Qobuz, "12); alert(1); ("));
    }

    #[test]
    fn apple_music_ids_are_numbers_a_script_holds_exactly() {
        assert!(valid_track_id(ProviderKind::AppleMusic, "1514721178"));
        assert!(!valid_track_id(ProviderKind::AppleMusic, "0151472117"));
        assert!(!valid_track_id(ProviderKind::AppleMusic, "i.AbCd1234"));
        assert!(!valid_track_id(ProviderKind::AppleMusic, "1234567890123456"));
        assert!(!valid_track_id(ProviderKind::AppleMusic, ""));
    }

    #[test]
    fn youtube_music_ids_are_eleven_url_safe_characters() {
        assert!(valid_track_id(ProviderKind::YoutubeMusic, "5w3rRFWzjcM"));
        assert!(valid_track_id(ProviderKind::YoutubeMusic, "lq1vZxM-Iic"));
        assert!(valid_track_id(ProviderKind::YoutubeMusic, "a_b-c_d-e_f"));
        assert!(!valid_track_id(ProviderKind::YoutubeMusic, "5w3rRFWzjc"));
        assert!(!valid_track_id(ProviderKind::YoutubeMusic, "5w3rRFWzjcM1"));
        assert!(!valid_track_id(ProviderKind::YoutubeMusic, "5w3rRFWz&cM"));
        assert!(!valid_track_id(ProviderKind::Spotify, "5w3rRFWzjcM"));
    }

    #[test]
    fn soundcloud_ids_are_a_number_an_address_or_a_share_code() {
        for id in [
            "293",
            "2302601423",
            "c418:minecraft",
            "forss:flicker-mood_2",
            ".Ab3dE9",
            "293.forss:flickermood",
        ] {
            assert!(valid_track_id(ProviderKind::SoundCloud, id), "{id}");
        }
        for id in [
            "",
            "0293",
            "1234567890123",
            "c418",
            "c418:",
            ":x",
            "a:b:c",
            "C418:x",
            "c418/x",
            ".ab",
            ". Ab3",
            "a b:c",
            "293.",
            "293.forss",
            "0293.a:b",
            "293.A:b",
        ] {
            assert!(!valid_track_id(ProviderKind::SoundCloud, id), "{id:?}");
        }
        assert!(!valid_track_id(ProviderKind::SoundCloud, &format!("a:{}", "b".repeat(63))));
        assert!(!valid_track_id(ProviderKind::Spotify, "c418:minecraft"));
    }

    #[test]
    fn a_thirty_second_snippet_of_a_soundcloud_track_is_a_preview() {
        let wanted = Expect {
            title: "Minecraft".into(),
            artists: vec!["C418".into()],
            duration_ms: 254_046,
        };
        let snippet = ObservedTrack {
            title: "Minecraft".into(),
            artists: vec!["C418".into()],
            album: None,
            duration_ms: 30_000,
        };
        assert_eq!(verify(&wanted, &snippet, 2_000), Verdict::Preview);
    }

    fn expect() -> Expect {
        Expect {
            title: "Subwoofer Lullaby".into(),
            artists: vec!["C418".into()],
            duration_ms: 208_562,
        }
    }

    fn seen(title: &str, artist: &str, duration_ms: u32) -> ObservedTrack {
        ObservedTrack {
            title: title.into(),
            artists: vec![artist.into()],
            album: None,
            duration_ms,
        }
    }

    /// The track that would not play on 2026-12-13: TIDAL 431689697.
    fn resonance(title: &str) -> Expect {
        Expect { title: title.into(), artists: vec!["jacal".into()], duration_ms: 219_000 }
    }

    #[test]
    fn a_version_in_brackets_is_the_same_track() {
        // The catalog's title with its version, as the player shows it.
        let wanted = resonance("resonance (midwest emo version)");
        assert_eq!(
            verify(&wanted, &seen("resonance (midwest emo version)", "Jacal", 219_400), 2_000),
            Verdict::Match
        );
        // A player that leaves the version off, or writes it after a dash, with the same length.
        assert_eq!(verify(&wanted, &seen("resonance", "Jacal", 219_400), 2_000), Verdict::Match);
        assert_eq!(
            verify(&wanted, &seen("resonance - midwest emo version", "Jacal", 219_400), 2_000),
            Verdict::Match
        );
        // The bare title expected and the player naming the version.
        assert_eq!(
            verify(
                &resonance("resonance"),
                &seen("resonance (midwest emo version)", "jacal", 219_000),
                2_000
            ),
            Verdict::Match
        );
    }

    #[test]
    fn a_version_is_not_another_recording_when_the_length_differs_or_is_unknown() {
        let wanted = resonance("resonance (midwest emo version)");
        assert!(!verify(&wanted, &seen("resonance", "Jacal", 190_000), 2_000).is_wanted());
        // By name only: the length cannot vouch for it.
        let by_name = Expect { duration_ms: 0, ..wanted.clone() };
        assert!(!verify(&by_name, &seen("resonance", "Jacal", 219_000), 2_000).is_wanted());
        assert!(
            verify(&by_name, &seen("resonance (midwest emo version)", "Jacal", 219_000), 2_000)
                .is_wanted()
        );
        // Another song that merely starts the same is never taken.
        assert!(
            !verify(&wanted, &seen("resonance of the sea", "Jacal", 219_000), 2_000).is_wanted()
        );
    }

    #[test]
    fn spotify_ids_are_22_base62_characters() {
        let spotify = ProviderKind::Spotify;
        assert!(valid_track_id(spotify, "2hLRXbh7TwezpksciMibG1"));
        assert!(!valid_track_id(spotify, "2hLRXbh7TwezpksciMibG"));
        assert!(!valid_track_id(spotify, "2hLRXbh7TwezpksciMibG1x"));
        assert!(!valid_track_id(spotify, "2hLRXbh7Twezpksci:ibG1"));
        assert!(!valid_track_id(spotify, "2hLRXbh7Twezpksci ibG1"));
        assert!(!valid_track_id(spotify, ""));
    }

    #[test]
    fn tidal_ids_are_digits() {
        let tidal = ProviderKind::Tidal;
        assert!(valid_track_id(tidal, "488529245"));
        assert!(!valid_track_id(tidal, ""));
        assert!(!valid_track_id(tidal, "4885x9245"));
        assert!(!valid_track_id(tidal, "488529245?play=true"));
        assert!(!valid_track_id(tidal, "../album/1"));
        assert!(!valid_track_id(tidal, "\u{0664}\u{0665}"));
        assert!(!valid_track_id(ProviderKind::None, "1"));
    }

    #[test]
    fn titles_compare_without_punctuation_case_or_feature_credits() {
        assert_eq!(
            normalize_title("Don't Stop (feat. Someone)"),
            normalize_title("DON\u{2019}T  STOP")
        );
        assert_eq!(normalize_title("Song - feat. X"), "song");
        assert_ne!(normalize_title("Song (Live)"), normalize_title("Song"));
        assert_eq!(normalize_title("Sj\u{00F6}lv"), normalize_title("sj\u{00F6}lv"));
    }

    #[test]
    fn the_wanted_track_matches() {
        assert_eq!(
            verify(&expect(), &seen("Subwoofer Lullaby", "C418", 208_562), 2_000),
            Verdict::Match
        );
        assert_eq!(
            verify(&expect(), &seen("subwoofer lullaby", "C418", 209_000), 2_000),
            Verdict::Match
        );
    }

    #[test]
    fn a_wrong_title_is_a_mismatch() {
        let verdict = verify(&expect(), &seen("Sweden", "C418", 208_562), 2_000);
        assert!(matches!(verdict, Verdict::Mismatch(_)));
        assert!(!verdict.is_wanted());
    }

    #[test]
    fn a_wrong_artist_is_a_mismatch_but_a_missing_one_is_not() {
        assert!(matches!(
            verify(&expect(), &seen("Subwoofer Lullaby", "Somebody Else", 208_562), 2_000),
            Verdict::Mismatch(_)
        ));
        assert_eq!(
            verify(&expect(), &seen("Subwoofer Lullaby", "", 208_562), 2_000),
            Verdict::Match
        );
        assert_eq!(
            verify(&expect(), &seen("Subwoofer Lullaby", "C418, Someone", 208_562), 2_000),
            Verdict::Match
        );
    }

    #[test]
    fn a_thirty_second_excerpt_is_a_preview_not_a_mismatch() {
        assert_eq!(
            verify(&expect(), &seen("Subwoofer Lullaby", "C418", 29_976), 2_000),
            Verdict::Preview
        );
        assert_eq!(
            verify(&expect(), &seen("Subwoofer Lullaby", "C418", 59_977), 2_000),
            Verdict::Preview
        );
    }

    #[test]
    fn another_length_is_a_mismatch() {
        assert!(matches!(
            verify(&expect(), &seen("Subwoofer Lullaby", "C418", 123_456), 2_000),
            Verdict::Mismatch(_)
        ));
        // A short track is not a preview of a long one unless it is about 30 s or 60 s.
        let mut short = expect();
        short.duration_ms = 40_000;
        assert!(matches!(
            verify(&short, &seen("Subwoofer Lullaby", "C418", 29_976), 2_000),
            Verdict::Preview
        ));
        short.duration_ms = 31_000;
        assert_eq!(
            verify(&short, &seen("Subwoofer Lullaby", "C418", 29_976), 2_000),
            Verdict::Match
        );
    }
}

// <wtl> project: orca | file: crates/catalog/src/link.rs | author: watchthelight </wtl>
//! Parsing of track links that somebody pasted. Nothing here touches the network.

use orca_protocol::{ProviderKind, ProviderRef};

/// Length of a Spotify id: 22 base62 characters.
const SPOTIFY_ID_LEN: usize = 22;
/// Longest TIDAL track id, in digits.
const TIDAL_ID_MAX_DIGITS: usize = 12;
/// Length of a YouTube video id: 11 characters of letters, digits, `-` and `_`.
const YOUTUBE_ID_LEN: usize = 11;
/// Longest Qobuz track id, in digits: a number the app's page holds exactly.
const QOBUZ_ID_MAX_DIGITS: usize = 15;
/// Longest Apple Music song id, in digits: a number the page holds exactly.
const APPLE_MUSIC_ID_MAX_DIGITS: usize = 15;
/// Longest SoundCloud track number, in digits.
const SOUNDCLOUD_ID_MAX_DIGITS: usize = 12;
/// Longest part of a SoundCloud address, and longest code of a share link.
const SOUNDCLOUD_ADDRESS_MAX: usize = 64;
const SOUNDCLOUD_SHORT_MAX: usize = 24;
/// Longest text that is looked at. Anything longer is not a track link.
const MAX_LINK_BYTES: usize = 512;

/// Reads a track address: a web link or an app link of Spotify or TIDAL, a YouTube Music or
/// YouTube link, a Qobuz link, or an Apple Music link.
///
/// Accepted forms:
/// - `https://open.spotify.com/track/<id>`, also with an `intl-xx/` prefix and a query or fragment
/// - `spotify:track:<id>`
/// - `https://tidal.com/browse/track/<id>`, `https://tidal.com/track/<id>`,
///   `https://tidal.com/album/<a>/track/<id>`, the same under `listen.tidal.com` and
///   `www.tidal.com`, each also with `/u` at the end (TIDAL's own share links), a trailing
///   slash, a query or a fragment
/// - `tidal://track/<id>`
/// - `https://music.youtube.com/watch?v=<id>`, the same under `www.youtube.com`, `youtube.com`
///   and `m.youtube.com`, with any other query parameters around it, and `https://youtu.be/<id>`
///   (YouTube's share links). YouTube Music plays the same ids as YouTube.
/// - `https://open.qobuz.com/track/<id>` (Qobuz's share links) and
///   `https://play.qobuz.com/track/<id>` (its web player), with a trailing slash, a query or a
///   fragment
/// - `https://music.apple.com/<cc>/song/<name>/<id>` and
///   `https://music.apple.com/<cc>/album/<name>/<album>?i=<id>` (Apple Music's share links for a
///   song, the second naming it on its album), also without the name or the two-letter
///   storefront, and under `geo.music.apple.com`. An album link without `i=` names no track.
/// - `https://soundcloud.com/<user>/<track>`, also under `www.` and `m.`, with a query or
///   fragment, and `https://on.soundcloud.com/<code>` (SoundCloud's share links). A link names
///   its track by address and not by number ([`is_soundcloud_id`]); a profile, a playlist or a
///   private link names no track.
///
/// Spotify ids are 22 base62 characters, TIDAL ids are 1 to 12 digits, YouTube ids are 11
/// characters of letters, digits, `-` and `_`, and Qobuz and Apple Music ids are 1 to 15 digits
/// that do not start with 0. Anything else gives
/// `None`. The scheme and host are matched without regard to case, ids are matched exactly.
pub fn parse_track_link(text: &str) -> Option<ProviderRef> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_LINK_BYTES || text.chars().any(char::is_control) {
        return None;
    }
    if let Some(rest) = strip_prefix_ci(text, "spotify:track:") {
        return spotify(rest);
    }
    if let Some(rest) = strip_prefix_ci(text, "tidal://track/") {
        return tidal(cut_tail(rest));
    }
    let rest = strip_prefix_ci(text, "https://")?;
    let (host, path) = rest.split_once('/')?;
    let query = path.split_once('?').map(|(_, query)| query.split('#').next().unwrap_or_default());
    let path = cut_tail(path);
    let segments: Vec<&str> = path.split('/').collect();
    match host.to_ascii_lowercase().as_str() {
        "open.spotify.com" => {
            let segments = match segments.as_slice() {
                [first, tail @ ..] if is_intl_prefix(first) => tail,
                all => all,
            };
            match segments {
                ["track", id] => spotify(id),
                _ => None,
            }
        }
        "tidal.com" | "www.tidal.com" | "listen.tidal.com" => {
            // TIDAL's share button adds `/u` (`https://tidal.com/track/<id>/u`).
            let segments = match segments.as_slice() {
                [head @ .., "u"] => head,
                all => all,
            };
            match segments {
                ["browse", "track", id]
                | ["track", id]
                | ["album", _, "track", id]
                | ["browse", "album", _, "track", id] => tidal(id),
                _ => None,
            }
        }
        "music.youtube.com" | "www.youtube.com" | "youtube.com" | "m.youtube.com" => {
            if segments.as_slice() != ["watch"] {
                return None;
            }
            let ids: Vec<&str> = query
                .unwrap_or_default()
                .split('&')
                .filter_map(|pair| pair.strip_prefix("v="))
                .collect();
            match ids.as_slice() {
                [id] => youtube(id),
                _ => None,
            }
        }
        "youtu.be" => match segments.as_slice() {
            [id] => youtube(id),
            _ => None,
        },
        "open.qobuz.com" | "play.qobuz.com" => match segments.as_slice() {
            ["track", id] => qobuz(id),
            _ => None,
        },
        "music.apple.com" | "geo.music.apple.com" => {
            // The storefront comes first: two letters.
            let segments = match segments.as_slice() {
                [first, tail @ ..]
                    if first.len() == 2 && first.bytes().all(|b| b.is_ascii_alphabetic()) =>
                {
                    tail
                }
                all => all,
            };
            match segments {
                ["song", id] | ["song", _, id] => apple_music(id),
                ["album", _] | ["album", _, _] => {
                    let ids: Vec<&str> = query
                        .unwrap_or_default()
                        .split('&')
                        .filter_map(|pair| pair.strip_prefix("i="))
                        .collect();
                    match ids.as_slice() {
                        [id] => apple_music(id),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        "soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com" => match segments.as_slice() {
            [user, track] => soundcloud_path(user, track),
            _ => None,
        },
        // SoundCloud's share links: a short code that the page has to follow to a track.
        "on.soundcloud.com" => match segments.as_slice() {
            [code] => soundcloud_short(code),
            _ => None,
        },
        _ => None,
    }
}

/// Removes a query, a fragment and one trailing slash.
fn cut_tail(path: &str) -> &str {
    let end = path.find(['?', '#']).unwrap_or(path.len());
    let path = &path[..end];
    path.strip_suffix('/').unwrap_or(path)
}

/// `intl-de`, `intl-pt-br`: the locale prefix Spotify puts in front of the path.
fn is_intl_prefix(segment: &str) -> bool {
    segment.strip_prefix("intl-").is_some_and(|locale| {
        (2..=8).contains(&locale.len())
            && locale.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')
    })
}

fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

/// Whether `id` has the form of a Spotify track id.
pub fn is_spotify_id(id: &str) -> bool {
    id.len() == SPOTIFY_ID_LEN && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Whether `id` has the form of a TIDAL track id.
pub fn is_tidal_id(id: &str) -> bool {
    (1..=TIDAL_ID_MAX_DIGITS).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// Whether `id` has the form of a YouTube Music track id.
pub fn is_youtube_music_id(id: &str) -> bool {
    id.len() == YOUTUBE_ID_LEN
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Whether `id` has the form of a Qobuz track id.
pub fn is_qobuz_id(id: &str) -> bool {
    (1..=QOBUZ_ID_MAX_DIGITS).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && !id.starts_with('0')
}

/// Whether `id` has the form of an Apple Music song id in its catalog.
pub fn is_apple_music_id(id: &str) -> bool {
    (1..=APPLE_MUSIC_ID_MAX_DIGITS).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && !id.starts_with('0')
}

/// Whether `id` has the form of a SoundCloud track id. A track has four forms in Orca:
///
/// - the number SoundCloud gives it, 1 to 12 digits that do not start with 0: what the catalog
///   answers with and what two sides of a Pod share;
/// - its address on soundcloud.com, `<user>:<track>` (a colon is the one separator the Pod's
///   protocol allows in an id), at most 64 bytes, which is all a pasted link tells
///   ([`soundcloud_path`]); the page's own script turns it into the number;
/// - `.<code>`, the code of an `on.soundcloud.com` share link, which the page has to follow;
/// - both together, `<number>.<address>` ([`is_soundcloud_compound`]), which is what the catalog
///   answers with when it fits 64 bytes: the number names the track and the address lets any
///   side load it from the id alone.
pub fn is_soundcloud_id(id: &str) -> bool {
    is_soundcloud_number(id)
        || is_soundcloud_compound(id)
        || is_soundcloud_address(id)
        || is_soundcloud_short(id)
}

/// `<number>.<address>`: both, in one id of at most 64 bytes, so a track loads from its id alone.
pub fn is_soundcloud_compound(id: &str) -> bool {
    id.len() <= SOUNDCLOUD_ADDRESS_MAX
        && id.split_once('.').is_some_and(|(number, address)| {
            is_soundcloud_number(number) && is_soundcloud_address(address)
        })
}

/// The number in a SoundCloud id that has one: the id itself, or the part before the address.
pub fn soundcloud_number_of(id: &str) -> Option<&str> {
    let number = id.split_once('.').map_or(id, |(number, _)| number);
    is_soundcloud_number(number).then_some(number)
}

/// The number SoundCloud gives a track.
pub fn is_soundcloud_number(id: &str) -> bool {
    (1..=SOUNDCLOUD_ID_MAX_DIGITS).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && !id.starts_with('0')
}

/// A track's address as `<user>:<track>`, in the lower case SoundCloud writes it in.
pub fn is_soundcloud_address(id: &str) -> bool {
    if id.len() > SOUNDCLOUD_ADDRESS_MAX {
        return false;
    }
    match id.split_once(':') {
        Some((user, track)) => {
            soundcloud_part(user) && soundcloud_part(track) && !is_page_of(user, track)
        }
        None => false,
    }
}

/// `.<code>` for the code of a share link on `on.soundcloud.com`.
pub fn is_soundcloud_short(id: &str) -> bool {
    id.strip_prefix('.').is_some_and(|code| {
        (3..=SOUNDCLOUD_SHORT_MAX).contains(&code.len())
            && code.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// One part of an address: lower case letters, digits, `-` and `_`.
fn soundcloud_part(part: &str) -> bool {
    (1..=SOUNDCLOUD_ADDRESS_MAX).contains(&part.len())
        && part
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Whether `<user>:<name>` is a page of SoundCloud that is not a track: a place of the site
/// (`discover/sets`), or a page of a listener (`<user>/sets`).
fn is_page_of(user: &str, name: &str) -> bool {
    const SITE: [&str; 24] = [
        "discover",
        "search",
        "stream",
        "you",
        "charts",
        "upload",
        "pages",
        "settings",
        "messages",
        "notifications",
        "mobile",
        "jobs",
        "terms-of-use",
        "popular",
        "feed",
        "creators",
        "people",
        "playlists",
        "tags",
        "news",
        "legal",
        "download",
        "go",
        "logout",
    ];
    const OF_A_USER: [&str; 12] = [
        "sets",
        "likes",
        "reposts",
        "tracks",
        "albums",
        "popular-tracks",
        "following",
        "followers",
        "comments",
        "spotlight",
        "playlists",
        "insights",
    ];
    SITE.contains(&user) || OF_A_USER.contains(&name)
}

fn soundcloud_path(user: &str, track: &str) -> Option<ProviderRef> {
    let id = format!("{}:{}", user.to_ascii_lowercase(), track.to_ascii_lowercase());
    is_soundcloud_address(&id).then_some(ProviderRef { provider: ProviderKind::SoundCloud, id })
}

fn soundcloud_short(code: &str) -> Option<ProviderRef> {
    let id = format!(".{code}");
    is_soundcloud_short(&id).then_some(ProviderRef { provider: ProviderKind::SoundCloud, id })
}

fn apple_music(id: &str) -> Option<ProviderRef> {
    is_apple_music_id(id)
        .then(|| ProviderRef { provider: ProviderKind::AppleMusic, id: id.to_owned() })
}

fn qobuz(id: &str) -> Option<ProviderRef> {
    is_qobuz_id(id).then(|| ProviderRef { provider: ProviderKind::Qobuz, id: id.to_owned() })
}

fn youtube(id: &str) -> Option<ProviderRef> {
    is_youtube_music_id(id)
        .then(|| ProviderRef { provider: ProviderKind::YoutubeMusic, id: id.to_owned() })
}

fn spotify(rest: &str) -> Option<ProviderRef> {
    // The app link may carry a context: `spotify:track:<id>:...` is not accepted, a query is cut.
    let id = cut_tail(rest);
    is_spotify_id(id).then(|| ProviderRef { provider: ProviderKind::Spotify, id: id.to_owned() })
}

fn tidal(id: &str) -> Option<ProviderRef> {
    is_tidal_id(id).then(|| ProviderRef { provider: ProviderKind::Tidal, id: id.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SP: &str = "2hLRXbh7TwezpksciMibG1";

    fn spotify_ref(id: &str) -> Option<ProviderRef> {
        Some(ProviderRef { provider: ProviderKind::Spotify, id: id.to_owned() })
    }

    fn tidal_ref(id: &str) -> Option<ProviderRef> {
        Some(ProviderRef { provider: ProviderKind::Tidal, id: id.to_owned() })
    }

    #[test]
    fn spotify_forms() {
        for link in [
            format!("https://open.spotify.com/track/{SP}"),
            format!("https://open.spotify.com/track/{SP}?si=abcdef"),
            format!("https://open.spotify.com/intl-de/track/{SP}"),
            format!("https://open.spotify.com/intl-pt-br/track/{SP}?si=x#frag"),
            format!("  https://open.spotify.com/track/{SP}/  "),
            format!("HTTPS://OPEN.SPOTIFY.COM/track/{SP}"),
            format!("spotify:track:{SP}"),
            format!("SPOTIFY:track:{SP}"),
            format!("https://open.spotify.com/track/{SP}?si=4f1c2e9a0b8d4e7f"),
            format!("https://open.spotify.com/track/{SP}/?si=4f1c2e9a0b8d4e7f"),
            format!(
                "https://open.spotify.com/track/{SP}?si=4f1c2e9a0b8d4e7f&context=spotify%3Aalbum%3Ax"
            ),
            format!("https://open.spotify.com/intl-fr/track/{SP}?si=abc"),
        ] {
            assert_eq!(parse_track_link(&link), spotify_ref(SP), "{link}");
        }
    }

    #[test]
    fn tidal_forms() {
        for link in [
            "https://tidal.com/browse/track/488529245",
            "https://tidal.com/track/488529245",
            "https://tidal.com/browse/track/488529245?u",
            "https://listen.tidal.com/track/488529245",
            "https://listen.tidal.com/album/488529240/track/488529245",
            "https://listen.tidal.com/album/488529240/track/488529245/",
            "tidal://track/488529245",
            "TIDAL://track/488529245",
            // TIDAL's own share links end in /u.
            "https://tidal.com/track/488529245/u",
            "https://tidal.com/track/488529245/u/",
            "https://tidal.com/browse/track/488529245/u",
            "https://tidal.com/browse/track/488529245/u?u",
            "https://listen.tidal.com/track/488529245/u",
            "https://listen.tidal.com/browse/track/488529245",
            "https://listen.tidal.com/album/488529240/track/488529245/u",
            "https://tidal.com/album/488529240/track/488529245",
            "https://www.tidal.com/track/488529245",
            // Trailing slash and queries.
            "https://tidal.com/track/488529245/",
            "https://tidal.com/track/488529245?u",
            "https://tidal.com/track/488529245/?u",
            "https://listen.tidal.com/track/488529245?play=true",
            "https://tidal.com/track/488529245#top",
        ] {
            assert_eq!(parse_track_link(link), tidal_ref("488529245"), "{link}");
        }
        assert_eq!(parse_track_link("tidal://track/1"), tidal_ref("1"));
        assert_eq!(parse_track_link("tidal://track/123456789012"), tidal_ref("123456789012"));
    }

    #[test]
    fn apple_music_forms() {
        let wanted =
            Some(ProviderRef { provider: ProviderKind::AppleMusic, id: "1514721178".into() });
        for link in [
            "https://music.apple.com/us/album/twinklestar/1514721177?i=1514721178",
            "https://music.apple.com/us/album/twinklestar/1514721177?i=1514721178&uo=4",
            "https://music.apple.com/jp/album/1514721177?i=1514721178",
            "https://music.apple.com/album/twinklestar/1514721177?i=1514721178#top",
            "https://music.apple.com/us/song/twinklestar/1514721178",
            "https://music.apple.com/us/song/1514721178/",
            "https://geo.music.apple.com/us/song/twinklestar/1514721178?app=music",
            "HTTPS://Music.Apple.com/us/song/twinklestar/1514721178",
        ] {
            assert_eq!(parse_track_link(link), wanted, "{link}");
        }
        for link in [
            // An album, a playlist and an artist name no track.
            "https://music.apple.com/us/album/twinklestar/1514721177",
            "https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb",
            "https://music.apple.com/us/artist/snails-house/1009583263",
            // Two tracks, an id that is not a number, one that starts with 0, one too long.
            "https://music.apple.com/us/album/a/1?i=2&i=3",
            "https://music.apple.com/us/song/twinklestar/i.AbCd1234",
            "https://music.apple.com/us/song/twinklestar/0151472117",
            "https://music.apple.com/us/song/twinklestar/1234567890123456",
            "https://music.apple.com.evil.example/us/song/twinklestar/1514721178",
            "http://music.apple.com/us/song/twinklestar/1514721178",
            "https://itunes.apple.com/us/album/twinklestar/1514721177?i=1514721178",
        ] {
            assert_eq!(parse_track_link(link), None, "{link}");
        }
    }

    #[test]
    fn soundcloud_forms() {
        let own =
            |id: &str| Some(ProviderRef { provider: ProviderKind::SoundCloud, id: id.into() });
        for link in [
            "https://soundcloud.com/forss/flickermood",
            "https://soundcloud.com/forss/flickermood/",
            "https://soundcloud.com/forss/flickermood?utm_source=clipboard&utm_medium=text",
            "https://www.soundcloud.com/forss/flickermood#top",
            "https://m.soundcloud.com/forss/flickermood",
            "HTTPS://SoundCloud.com/Forss/FlickerMood",
        ] {
            assert_eq!(parse_track_link(link), own("forss:flickermood"), "{link}");
        }
        assert_eq!(
            parse_track_link("https://soundcloud.com/c418/minecraft"),
            own("c418:minecraft")
        );
        assert_eq!(parse_track_link("https://on.soundcloud.com/Ab3dE9?x=1"), own(".Ab3dE9"));
        for link in [
            // A profile, a listener's pages, a playlist, a private track, a place of the site.
            "https://soundcloud.com/forss",
            "https://soundcloud.com/forss/sets",
            "https://soundcloud.com/forss/likes",
            "https://soundcloud.com/forss/sets/ep",
            "https://soundcloud.com/forss/flickermood/s-AbCdEf",
            "https://soundcloud.com/discover/sets",
            "https://soundcloud.com/search/sounds",
            "https://soundcloud.com/for.ss/flickermood",
            "https://soundcloud.com/forss/flicker%20mood",
            "https://soundcloud.com.evil.example/forss/flickermood",
            "http://soundcloud.com/forss/flickermood",
            "https://on.soundcloud.com/",
            "https://on.soundcloud.com/ab",
            "https://on.soundcloud.com/Ab3dE9/x",
            "https://api.soundcloud.com/tracks/293",
        ] {
            assert_eq!(parse_track_link(link), None, "{link}");
        }
    }

    #[test]
    fn soundcloud_ids_have_three_forms() {
        for id in [
            "293",
            "2302601423",
            "forss:flickermood",
            "c418:minecraft-2",
            ".Ab3dE9",
            "293.forss:flickermood",
        ] {
            assert!(is_soundcloud_id(id), "{id}");
        }
        for id in [
            "",
            "0293",
            "1234567890123",
            "forss",
            "forss:",
            ":x",
            "a:b:c",
            "Forss:x",
            "293.",
            "293.forss",
            "0293.a:b",
            ".",
            ".a b",
            "forss/flickermood",
            &format!("a:{}", "b".repeat(70)),
        ] {
            assert!(!is_soundcloud_id(id), "{id:?}");
        }
    }

    #[test]
    fn qobuz_forms() {
        let wanted = Some(ProviderRef { provider: ProviderKind::Qobuz, id: "124039560".into() });
        for link in [
            "https://open.qobuz.com/track/124039560",
            "https://open.qobuz.com/track/124039560/",
            "https://play.qobuz.com/track/124039560",
            "https://play.qobuz.com/track/124039560?utm=share#top",
            "HTTPS://OPEN.QOBUZ.COM/track/124039560",
        ] {
            assert_eq!(parse_track_link(link), wanted, "{link}");
        }
        for link in [
            "https://open.qobuz.com/album/h80cdzfqvh8oc",
            "https://open.qobuz.com/track/0124039560",
            "https://open.qobuz.com/track/12403956a",
            "https://open.qobuz.com/track/1234567890123456",
            "https://open.qobuz.com/track/",
            "https://www.qobuz.com/fr-fr/album/ordinary-songs-2-snails-house/h80cdzfqvh8oc",
            "https://open.qobuz.com.evil.example/track/124039560",
            "http://open.qobuz.com/track/124039560",
            "qobuzapp://track/124039560",
        ] {
            assert_eq!(parse_track_link(link), None, "{link}");
        }
    }

    #[test]
    fn youtube_music_forms() {
        let want =
            Some(ProviderRef { provider: ProviderKind::YoutubeMusic, id: "5w3rRFWzjcM".into() });
        for link in [
            "https://music.youtube.com/watch?v=5w3rRFWzjcM",
            "https://music.youtube.com/watch?v=5w3rRFWzjcM&list=RDAMVM5w3rRFWzjcM",
            "https://music.youtube.com/watch?list=OLAK5uy&v=5w3rRFWzjcM&si=abc",
            "https://music.youtube.com/watch?v=5w3rRFWzjcM#top",
            "https://www.youtube.com/watch?v=5w3rRFWzjcM",
            "https://youtube.com/watch?v=5w3rRFWzjcM&t=42",
            "https://m.youtube.com/watch?v=5w3rRFWzjcM",
            "HTTPS://MUSIC.YOUTUBE.COM/watch?v=5w3rRFWzjcM",
            "https://youtu.be/5w3rRFWzjcM",
            "https://youtu.be/5w3rRFWzjcM?si=Abc123",
            "  https://youtu.be/5w3rRFWzjcM/  ",
        ] {
            assert_eq!(parse_track_link(link), want, "{link}");
        }
        for link in [
            "https://music.youtube.com/watch?v=5w3rRFWzjc",
            "https://music.youtube.com/watch?v=5w3rRFWzjcM1",
            "https://music.youtube.com/watch?v=5w3rRFW%jcM",
            "https://music.youtube.com/watch?v=5w3rRFWzjcM&v=lq1vZxM-Iic",
            "https://music.youtube.com/playlist?list=PL123",
            "https://music.youtube.com/watch",
            "https://music.youtube.com.evil.example/watch?v=5w3rRFWzjcM",
            "http://music.youtube.com/watch?v=5w3rRFWzjcM",
            "https://youtu.be/",
            "https://youtu.be/a/5w3rRFWzjcM",
        ] {
            assert_eq!(parse_track_link(link), None, "{link}");
        }
    }

    #[test]
    fn refused() {
        for link in [
            "",
            "   ",
            "hello",
            "https://open.spotify.com/track/short",
            "https://open.spotify.com/track/2hLRXbh7TwezpksciMibG1x",
            "https://open.spotify.com/track/2hLRXbh7Twezpksci-ibG1",
            "https://open.spotify.com/album/2hLRXbh7TwezpksciMibG1",
            "https://open.spotify.com/intl-/track/2hLRXbh7TwezpksciMibG1",
            "https://open.spotify.com/evil/track/2hLRXbh7TwezpksciMibG1",
            "http://open.spotify.com/track/2hLRXbh7TwezpksciMibG1",
            "https://open.spotify.com.evil.example/track/2hLRXbh7TwezpksciMibG1",
            "https://evil.example/open.spotify.com/track/2hLRXbh7TwezpksciMibG1",
            "spotify:album:2hLRXbh7TwezpksciMibG1",
            "spotify:track:2hLRXbh7TwezpksciMibG1:extra",
            "https://tidal.com/browse/track/",
            "https://tidal.com/browse/track/abc",
            "https://tidal.com/browse/track/1234567890123",
            "https://tidal.com/browse/track/12a",
            "https://tidal.com/browse/album/488529245",
            "https://tidal.com/track/488529245/extra",
            "https://tidal.com/track/488529245/u/u",
            "https://tidal.com/track/488529245/x",
            "https://tidal.com/u/track/488529245",
            "https://tidal.com/album/488529240/u",
            "https://evil.tidal.com/track/488529245",
            "https://tidal.com.evil.example/track/488529245",
            "https://listen.tidal.com/album/488529240",
            "https://listen.tidal.com/playlist/488529245",
            "tidal://album/488529245",
            "tidal://track/",
            "ftp://tidal.com/track/488529245",
            "https://tidal.com/track/48852\u{0000}9245",
            "https://tidal.com/track/488529245\u{0007}",
        ] {
            assert_eq!(parse_track_link(link), None, "{link:?}");
        }
        // White space around a pasted link is trimmed.
        assert_eq!(parse_track_link("https://tidal.com/track/488529245\n"), tidal_ref("488529245"));
    }

    #[test]
    fn long_text_is_refused() {
        let link = format!("https://tidal.com/track/{}", "1".repeat(600));
        assert_eq!(parse_track_link(&link), None);
    }

    #[test]
    fn multibyte_text_does_not_panic() {
        assert_eq!(parse_track_link("\u{1F3B5}\u{1F3B5}\u{1F3B5}\u{1F3B5}\u{1F3B5}"), None);
        assert_eq!(parse_track_link("spotif\u{00E9}:track:x"), None);
    }
}

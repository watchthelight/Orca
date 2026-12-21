// <wtl> project: orca | file: crates/lyrics/src/lrclib.rs | author: watchthelight </wtl>
//! What a lookup at lrclib.net asks and how its answer is read (https://lrclib.net/docs).
//!
//! First `GET /api/get` with the track's signature: title, artist, album and the length in
//! seconds. The service answers only when the length is within two seconds of the record's. When
//! it has none (404), or has a record without synced lyrics, `GET /api/search` by title and
//! artist is the fallback the docs give, and a record from its list is taken only when it is the
//! same song: the same title and artist once marks like "(Remastered)" are set aside, and a
//! length within the same two seconds. Wrong words are worse than none.
//!
//! Nothing here sends anything. The shell does, and only while the listener has the lyrics on.

use serde::Deserialize;

use crate::lrc::{Lines, MAX_INPUT};

/// The service's address.
pub const BASE: &str = "https://lrclib.net";
/// The difference in length the service itself allows, in seconds.
pub const TOLERANCE_S: f64 = 2.0;
/// The most characters sent of a title, an artist or an album.
const MAX_SENT: usize = 200;

/// The track a lookup is for: what is sent to the service, and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub title: String,
    /// The first artist only: the service matches on one name.
    pub artist: String,
    pub album: Option<String>,
    /// The length in whole seconds, from 1 to 3600 as the service takes it.
    pub seconds: u32,
}

fn clip(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_SENT).collect()
}

impl Query {
    /// The query for a track as the Pod has it. `None` when the service could not be asked:
    /// no title, no artist, or a length outside what it takes.
    pub fn new(
        title: &str,
        artists: &[String],
        album: Option<&str>,
        duration_ms: u32,
    ) -> Option<Self> {
        let title = clip(title);
        let artist = artists.iter().map(|artist| clip(artist)).find(|artist| !artist.is_empty())?;
        let album = album.map(clip).filter(|album| !album.is_empty());
        let seconds = duration_ms.checked_add(500)? / 1000;
        (!title.is_empty() && (1..=3600).contains(&seconds)).then_some(Self {
            title,
            artist,
            album,
            seconds,
        })
    }

    /// The query of `GET /api/get`.
    pub fn get_params(&self) -> Vec<(&'static str, String)> {
        let mut params =
            vec![("track_name", self.title.clone()), ("artist_name", self.artist.clone())];
        if let Some(album) = &self.album {
            params.push(("album_name", album.clone()));
        }
        params.push(("duration", self.seconds.to_string()));
        params
    }

    /// The query of `GET /api/search`: no album and no length, which the search does not use.
    pub fn search_params(&self) -> Vec<(&'static str, String)> {
        vec![("track_name", self.title.clone()), ("artist_name", self.artist.clone())]
    }

    /// What two queries share when they are the same lookup, for the cache.
    pub fn key(&self) -> String {
        format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}",
            self.title.to_lowercase(),
            self.artist.to_lowercase(),
            self.album.as_deref().unwrap_or("").to_lowercase(),
            self.seconds
        )
    }
}

/// The address of a request: the service, the path and the query with every byte but letters,
/// digits and `-._~` written as `%XX`.
pub fn url(path: &str, params: &[(&str, String)]) -> String {
    let mut out = format!("{BASE}{path}");
    for (at, (name, value)) in params.iter().enumerate() {
        out.push(if at == 0 { '?' } else { '&' });
        out.push_str(name);
        out.push('=');
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                out.push(char::from(byte));
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

/// A lyrics record, as far as Orca reads it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    #[serde(default)]
    pub track_name: String,
    #[serde(default)]
    pub artist_name: String,
    /// In seconds.
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub synced_lyrics: Option<String>,
}

/// One record from the body of `/api/get`.
pub fn read_record(body: &str) -> Option<Record> {
    if body.len() > MAX_INPUT * 2 {
        return None;
    }
    serde_json::from_str(body).ok()
}

/// The records from the body of `/api/search`.
pub fn read_list(body: &str) -> Vec<Record> {
    if body.len() > MAX_INPUT * 8 {
        return Vec::new();
    }
    serde_json::from_str(body).unwrap_or_default()
}

/// A name for comparing: lower case, letters and digits, the part after " - " and anything in
/// brackets set aside.
fn plain(name: &str) -> String {
    let name = name.split(" - ").next().unwrap_or(name);
    let mut depth = 0u32;
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth == 0 && c.is_alphanumeric() => out.extend(c.to_lowercase()),
            c if depth == 0 && c.is_whitespace() => out.push(' '),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a record is about the track asked for: title, artist and length.
fn same_song(record: &Record, query: &Query) -> bool {
    let (title, wanted) = (plain(&record.track_name), plain(&query.title));
    if title.is_empty() || title != wanted {
        return false;
    }
    let (artist, wanted) = (plain(&record.artist_name), plain(&query.artist));
    let artist_matches = !artist.is_empty()
        && !wanted.is_empty()
        && (artist.contains(&wanted) || wanted.contains(&artist));
    artist_matches && (record.duration - f64::from(query.seconds)).abs() <= TOLERANCE_S
}

/// What a record gives: its synced lines, when it has them and it is the song.
fn lines_of(record: &Record, query: &Query) -> Option<Lines> {
    if record.instrumental || !same_song(record, query) {
        return None;
    }
    Lines::parse(record.synced_lyrics.as_deref()?)
}

/// The lines of the record `/api/get` answered with.
pub fn from_record(record: &Record, query: &Query) -> Option<Lines> {
    lines_of(record, query)
}

/// Whether the service says the track has no words to sing: nothing further is worth asking.
pub fn is_instrumental(record: &Record, query: &Query) -> bool {
    record.instrumental && same_song(record, query)
}

/// The best of the records `/api/search` listed: the same song with synced lines, the nearest
/// in length first, and the first listed among equals.
pub fn from_list(records: &[Record], query: &Query) -> Option<Lines> {
    let mut best: Option<(f64, Lines)> = None;
    for record in records {
        let Some(lines) = lines_of(record, query) else { continue };
        let apart = (record.duration - f64::from(query.seconds)).abs();
        if best.as_ref().is_none_or(|(nearest, _)| apart < *nearest) {
            best = Some((apart, lines));
        }
    }
    best.map(|(_, lines)| lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query() -> Query {
        Query::new(
            "I Want to Live",
            &["Borislav Slavov".to_owned(), "Someone Else".to_owned()],
            Some("Baldur's Gate 3 (Original Game Soundtrack)"),
            233_400,
        )
        .expect("query")
    }

    fn record(title: &str, artist: &str, duration: f64, synced: Option<&str>) -> Record {
        Record {
            track_name: title.to_owned(),
            artist_name: artist.to_owned(),
            duration,
            instrumental: false,
            synced_lyrics: synced.map(str::to_owned),
        }
    }

    const SYNCED: &str = "[00:17.12] I feel your breath\n[00:21.00] upon my neck";

    #[test]
    fn the_query_sends_title_first_artist_album_and_whole_seconds() {
        let query = query();
        assert_eq!(
            query.get_params(),
            [
                ("track_name", "I Want to Live".to_owned()),
                ("artist_name", "Borislav Slavov".to_owned()),
                ("album_name", "Baldur's Gate 3 (Original Game Soundtrack)".to_owned()),
                ("duration", "233".to_owned()),
            ]
        );
        assert_eq!(
            query.search_params(),
            [
                ("track_name", "I Want to Live".to_owned()),
                ("artist_name", "Borislav Slavov".to_owned())
            ]
        );
    }

    #[test]
    fn the_address_has_every_odd_byte_escaped() {
        let address = url("/api/get", &query().get_params());
        assert_eq!(
            address,
            "https://lrclib.net/api/get?track_name=I%20Want%20to%20Live&artist_name=Borislav%20Slavov\
             &album_name=Baldur%27s%20Gate%203%20%28Original%20Game%20Soundtrack%29&duration=233"
        );
        let odd = url("/api/search", &[("track_name", "a&b=c#d\u{e9}".to_owned())]);
        assert_eq!(odd, "https://lrclib.net/api/search?track_name=a%26b%3Dc%23d%C3%A9");
    }

    #[test]
    fn no_query_for_what_the_service_cannot_take() {
        assert!(Query::new("song", &["singer".into()], None, u32::MAX).is_none());
        let one = ["A".to_owned()];
        assert!(Query::new("", &one, None, 200_000).is_none());
        assert!(Query::new("T", &[], None, 200_000).is_none());
        assert!(Query::new("T", &["  ".to_owned()], None, 200_000).is_none());
        assert!(Query::new("T", &one, None, 0).is_none());
        assert!(Query::new("T", &one, None, 400 * 60 * 1000).is_none());
        let q = Query::new("T", &["".to_owned(), "B".to_owned()], Some(" "), 200_000).expect("q");
        assert_eq!((q.artist.as_str(), q.album), ("B", None));
        let long = "x".repeat(1000);
        assert_eq!(Query::new(&long, &one, None, 200_000).expect("q").title.chars().count(), 200);
    }

    #[test]
    fn a_record_is_read_from_the_services_fields() {
        let body = r#"{"id":1,"name":"I Want to Live","trackName":"I Want to Live",
            "artistName":"Borislav Slavov","albumName":"x","duration":233,"instrumental":false,
            "hasWordSync":false,"plainLyrics":"a","syncedLyrics":"[00:17.12] I feel","lyricsfile":"y"}"#;
        let record = read_record(body).expect("record");
        assert_eq!(record.track_name, "I Want to Live");
        assert_eq!(from_record(&record, &query()).expect("lines").len(), 1);
        assert!(read_record("Failed to deserialize query string").is_none());
        assert!(read_list("[]").is_empty());
        assert!(read_list("not json").is_empty());
    }

    #[test]
    fn plain_lyrics_alone_or_an_instrumental_give_nothing() {
        let q = query();
        assert!(
            from_record(&record("I Want to Live", "Borislav Slavov", 233.0, None), &q).is_none()
        );
        let mut instrumental = record("I Want to Live", "Borislav Slavov", 233.0, Some(SYNCED));
        instrumental.instrumental = true;
        assert!(from_record(&instrumental, &q).is_none());
        assert!(is_instrumental(&instrumental, &q));
    }

    #[test]
    fn the_search_takes_the_same_song_nearest_in_length_and_nothing_else() {
        let q = query();
        let list = [
            record("Another Song", "Borislav Slavov", 233.0, Some(SYNCED)),
            record("I Want to Live", "Somebody Else Entirely", 233.0, Some(SYNCED)),
            record("I Want to Live", "Borislav Slavov", 240.0, Some(SYNCED)),
            record("I Want to Live", "Borislav Slavov", 233.0, None),
            record("I Want to Live (Remastered)", "Borislav Slavov", 234.5, Some("[00:01.00] far")),
            record("I Want To Live - Live", "borislav slavov", 233.2, Some("[00:02.00] near")),
        ];
        let lines = from_list(&list, &q).expect("lines");
        assert_eq!(lines.as_slice()[0].text, "near");
        assert!(from_list(&list[..4], &q).is_none());
        assert!(from_list(&[], &q).is_none());
    }

    #[test]
    fn two_lookups_of_one_track_share_a_key_whatever_the_case() {
        let a = Query::new("Song", &["Band".to_owned()], None, 200_000).expect("a");
        let b = Query::new(" song ", &["BAND".to_owned()], None, 200_400).expect("b");
        let c = Query::new("Song", &["Band".to_owned()], None, 205_000).expect("c");
        assert_eq!(a.key(), b.key());
        assert_ne!(a.key(), c.key());
    }
}

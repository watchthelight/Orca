// <wtl> project: orca | file: crates/catalog/src/matching.rs | author: watchthelight </wtl>
//! Deciding whether two catalog entries are the same recording.
//!
//! The input is two protocol tracks, the one that is wanted and one candidate from a catalog. The
//! output is a [`Match`]: `Matched` with a confidence, `Alternative` (the same song in another
//! version, offered but never substituted quietly) or `Unavailable`.
//!
//! The rules, in order:
//! 1. The same ISRC on both sides is a match with confidence 100.
//! 2. Otherwise the title (without its version parts), the artists and the version markers decide.
//!    A different title or disjoint artists is `Unavailable`.
//! 3. The same song with a different version marker, or a duration that is off by more than
//!    [`DURATION_MATCH_MS`], is `Alternative`.
//! 4. The same song, the same markers, artists that agree and a duration within
//!    [`DURATION_MATCH_MS`] is `Matched`. Small differences take points off the confidence.

use std::collections::{BTreeMap, BTreeSet};

use orca_protocol::{AvailabilityState, Track};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::sanitize::normalize_isrc;

// ---------------------------------------------------------------------------------------------
// Thresholds. Every number that moves a decision is named here.
// ---------------------------------------------------------------------------------------------

/// Confidence of a text match with nothing odd about it. Text can never be as sure as an ISRC.
pub const TEXT_MATCH_BASE: u8 = 95;
/// Lowest confidence that still counts as `Matched`. Below it the result is `Alternative`.
pub const MATCHED_MIN: u8 = 75;
/// Durations this close count as the same recording. Services differ by a few hundred
/// milliseconds on the same master, so about two seconds is the limit.
pub const DURATION_MATCH_MS: u32 = 2_000;
/// Durations that differ by up to this much cost a point of confidence.
pub const DURATION_TIGHT_MS: u32 = 1_000;
/// Durations that differ by up to this much cost nothing.
pub const DURATION_EXACT_MS: u32 = 500;
/// Beyond this difference an alternative loses more confidence: a different cut, not a re-encode.
pub const DURATION_FAR_MS: u32 = 10_000;
/// Beyond this difference the candidate is a clearly different length.
pub const DURATION_VERY_FAR_MS: u32 = 30_000;

/// Starting confidence of an alternative. Always below [`MATCHED_MIN`].
pub const ALTERNATIVE_BASE: u8 = 65;
/// Taken off an alternative for each way in which the version differs.
pub const ALTERNATIVE_STEP: u8 = 10;
/// Alternatives never fall below this, so that "found something close" stays visible.
pub const ALTERNATIVE_MIN: u8 = 20;

/// Title similarity (1.0 is equal) from which two titles count as typo-level close.
pub const TITLE_CLOSE_RATIO: f32 = 0.92;
/// Titles shorter than this many characters must be equal. Edit distance means little on them.
pub const TITLE_CLOSE_MIN_CHARS: usize = 8;
/// Cost of a title that is close but not equal.
pub const TITLE_CLOSE_PENALTY: u8 = 10;
/// Cost of an artist list that is a subset of the other side's list.
pub const ARTIST_SUBSET_PENALTY: u8 = 6;
/// Cost of artist lists that share a name but each have names the other lacks.
pub const ARTIST_OVERLAP_PENALTY: u8 = 12;
/// Cost of unrecognised bracketed parts of the title that differ between the two sides.
pub const EXTRA_PENALTY: u8 = 4;
/// Cost of an explicit flag that differs.
pub const EXPLICIT_PENALTY: u8 = 3;
/// Cost of two different ISRCs on what looks like the same recording. Labels register the same
/// audio under two codes now and then.
pub const ISRC_CONFLICT_PENALTY: u8 = 12;
/// Cost of a remaster that names its year on one side only.
pub const REMASTER_YEAR_UNKNOWN_PENALTY: u8 = 5;
/// Cost of a live or remix marker where one side gives a venue or a remixer and the other not.
pub const MARKER_DETAIL_UNKNOWN_PENALTY: u8 = 6;

// ---------------------------------------------------------------------------------------------
// Text normalization
// ---------------------------------------------------------------------------------------------

/// Lower case, no diacritics, no punctuation, one space between words.
///
/// `"Beyonc\u{e9}"` and `"BEYONCE"` give the same text, as do `"Jay-Z"` and `"JAY Z"`. Apostrophes
/// vanish (`don't` becomes `dont`) and `&` becomes `and`.
pub fn normalize_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut pending_space = false;
    for c in raw.nfkd() {
        if is_combining_mark(c) {
            continue;
        }
        for lower in c.to_lowercase() {
            match lower {
                '\'' | '\u{2019}' | '\u{2018}' | '`' | '\u{00B4}' | '\u{02BC}' => {}
                '&' => push_word(&mut out, &mut pending_space, "and"),
                '\u{00DF}' => {
                    for c in "ss".chars() {
                        push_char(&mut out, &mut pending_space, c);
                    }
                }
                '\u{00E6}' => {
                    for c in "ae".chars() {
                        push_char(&mut out, &mut pending_space, c);
                    }
                }
                '\u{0153}' => {
                    for c in "oe".chars() {
                        push_char(&mut out, &mut pending_space, c);
                    }
                }
                '\u{00F8}' => push_char(&mut out, &mut pending_space, 'o'),
                '\u{0111}' | '\u{00F0}' => push_char(&mut out, &mut pending_space, 'd'),
                '\u{0142}' => push_char(&mut out, &mut pending_space, 'l'),
                '\u{0131}' => push_char(&mut out, &mut pending_space, 'i'),
                '\u{00FE}' => {
                    for c in "th".chars() {
                        push_char(&mut out, &mut pending_space, c);
                    }
                }
                other if other.is_alphanumeric() => push_char(&mut out, &mut pending_space, other),
                _ => pending_space = !out.is_empty(),
            }
        }
    }
    out
}

fn push_char(out: &mut String, pending_space: &mut bool, c: char) {
    if *pending_space {
        out.push(' ');
        *pending_space = false;
    }
    out.push(c);
}

/// Pushes a word set apart by spaces, as `&` is.
fn push_word(out: &mut String, pending_space: &mut bool, word: &str) {
    if !out.is_empty() {
        *pending_space = true;
    }
    for c in word.chars() {
        push_char(out, pending_space, c);
    }
    *pending_space = true;
}

/// Full width forms to plain ones, and every dash to a hyphen.
fn prepare(raw: &str) -> String {
    raw.nfkc()
        .map(|c| match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            other => other,
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Version markers
// ---------------------------------------------------------------------------------------------

/// What sets one recording of a song apart from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Marker {
    /// Recorded in front of an audience.
    Live,
    /// A remastered release, with or without a year.
    Remaster,
    /// A shortened cut for radio or single release. Any bare "edit" counts too.
    RadioEdit,
    /// An extended or club length mix.
    Extended,
    /// Somebody else's recording of the song.
    Cover,
    /// The recording without vocals.
    Instrumental,
    /// A stripped or unplugged recording.
    Acoustic,
    /// The same artist recorded the song again, such as "Taylor's Version".
    ReRecording,
    /// A remix, rework or bootleg.
    Remix,
    /// An unfinished version.
    Demo,
    /// The mono mix.
    Mono,
    /// The stereo mix, when a title names it.
    Stereo,
    /// A karaoke or backing track.
    Karaoke,
    /// Sped up, slowed down, reverb or similar processing.
    Altered,
}

/// The markers of one recording, with the details that tell two of the same kind apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VersionInfo {
    /// The kinds of version found in the title and the version field.
    pub markers: BTreeSet<Marker>,
    /// The year of a remaster, when the text names one.
    pub remaster_year: Option<u16>,
    /// Words after "live" or "remix" that name the venue or the remixer.
    details: BTreeMap<Marker, BTreeSet<String>>,
}

/// Words that say nothing about a live or remix detail.
const DETAIL_FILLER: [&str; 8] =
    ["live", "remix", "version", "mix", "edit", "the", "a", "recording"];

/// Parts of a title that name no version. They are recognised so that they do not count as
/// unknown text.
const NEUTRAL: [&str; 16] = [
    "album version",
    "original mix",
    "original version",
    "original",
    "single version",
    "deluxe",
    "deluxe edition",
    "deluxe version",
    "bonus track",
    "explicit",
    "clean",
    "explicit version",
    "clean version",
    "expanded edition",
    "anniversary edition",
    "from the vault",
];

impl VersionInfo {
    /// Reads one qualifier, such as the text inside brackets. Returns whether anything in it was
    /// understood.
    fn read(&mut self, qualifier: &str) -> bool {
        let text = normalize_text(qualifier);
        if text.is_empty() {
            return true;
        }
        if NEUTRAL.contains(&text.as_str()) {
            return true;
        }
        let words: Vec<&str> = text.split(' ').collect();
        let padded = format!(" {text} ");
        let has = |w: &str| words.contains(&w);
        let has_prefix = |p: &str| words.iter().any(|w| w.starts_with(p));
        let has_phrase = |p: &str| padded.contains(&format!(" {p} "));
        let mut found = Vec::new();

        if has("live") {
            found.push(Marker::Live);
        }
        if has_prefix("remaster") {
            found.push(Marker::Remaster);
            let year = words
                .iter()
                .filter(|w| w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit()))
                .filter_map(|w| w.parse::<u16>().ok())
                .find(|y| (1900..=2100).contains(y));
            if year.is_some() {
                self.remaster_year = year;
            }
        }
        if has("edit") || has("radio") {
            found.push(Marker::RadioEdit);
        }
        if has("extended") || has_phrase("12 inch") || has_phrase("long version") {
            found.push(Marker::Extended);
        }
        if has("cover")
            || has("tribute")
            || has_phrase("originally performed by")
            || has_phrase("made famous by")
            || has_phrase("in the style of")
        {
            found.push(Marker::Cover);
        }
        if has("instrumental") {
            found.push(Marker::Instrumental);
        }
        if has("acoustic") || has("unplugged") {
            found.push(Marker::Acoustic);
        }
        if has_phrase("taylors version")
            || has("rerecorded")
            || has("rerecording")
            || has_phrase("re recorded")
            || has_phrase("re recording")
            || has_phrase("new recording")
        {
            found.push(Marker::ReRecording);
        }
        if has("remix") || has("rmx") || has("rework") || has("bootleg") || has("refix") {
            found.push(Marker::Remix);
        }
        if has("demo") {
            found.push(Marker::Demo);
        }
        if has("mono") {
            found.push(Marker::Mono);
        }
        if has("stereo") {
            found.push(Marker::Stereo);
        }
        if has("karaoke") || has_phrase("backing track") {
            found.push(Marker::Karaoke);
        }
        if has_phrase("sped up")
            || has_phrase("speed up")
            || has("slowed")
            || has("reverb")
            || has("nightcore")
            || has_phrase("8d audio")
        {
            found.push(Marker::Altered);
        }
        // A bare "mix" such as "Club Mix" or "Dub Mix" is a remix unless it is a plain label.
        let plain_mix = has_phrase("original mix") || has_phrase("album mix");
        if found.is_empty() && has("mix") && !plain_mix {
            found.push(Marker::Remix);
        }

        let recognised = !found.is_empty();
        for marker in found {
            self.markers.insert(marker);
            if matches!(marker, Marker::Live | Marker::Remix) {
                let detail: BTreeSet<String> = words
                    .iter()
                    .filter(|w| !DETAIL_FILLER.contains(w))
                    .map(|w| (*w).to_owned())
                    .collect();
                self.details.entry(marker).or_default().extend(detail);
            }
        }
        recognised
    }
}

/// The version markers found in a title and a version field.
pub fn version_markers(title: &str, version: Option<&str>) -> VersionInfo {
    parse_title(title, version).info
}

// ---------------------------------------------------------------------------------------------
// Titles
// ---------------------------------------------------------------------------------------------

/// A title taken apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedTitle {
    /// The song's title with every version part and feature credit removed, normalized.
    pub base: String,
    /// Artists named in the title ("feat. X"), normalized.
    pub features: Vec<String>,
    /// The version markers.
    pub info: VersionInfo,
    /// Bracketed parts that are not understood, normalized.
    pub extras: BTreeSet<String>,
}

const FEATURE_WORDS: [&str; 3] = ["feat", "ft", "featuring"];

/// Splits a title (and the provider's separate version field) into the song's name, feature
/// credits, version markers and unknown extras.
pub fn parse_title(title: &str, version: Option<&str>) -> ParsedTitle {
    let prepared = prepare(title);
    let (main, bracketed) = split_brackets(&prepared);
    let mut parsed = ParsedTitle::default();

    let mut parts = main.split(" - ");
    let mut base_raw = parts.next().unwrap_or_default().to_owned();
    for qualifier in bracketed {
        if !read_qualifier(&qualifier, &mut parsed) {
            parsed.extras.insert(normalize_text(&qualifier));
        }
    }
    for part in parts {
        if !read_qualifier(part, &mut parsed) {
            // A dash that is part of the name, as in "Self - Control".
            base_raw.push(' ');
            base_raw.push_str(part);
        }
    }
    if let Some(version) = version {
        let version = prepare(version);
        if !read_qualifier(&version, &mut parsed) {
            parsed.extras.insert(normalize_text(&version));
        }
    }

    // "Song feat. X" with no brackets.
    let mut words: Vec<String> = normalize_text(&base_raw).split(' ').map(str::to_owned).collect();
    if let Some(at) = words.iter().position(|w| FEATURE_WORDS.contains(&w.as_str()))
        && at > 0
    {
        let credit = words.split_off(at);
        push_features(&credit[1..].join(" "), &mut parsed.features);
    }
    // A leading article does not make a different song.
    if words.len() > 1 && matches!(words[0].as_str(), "the" | "a" | "an") {
        words.remove(0);
    }
    parsed.base = words.join(" ");
    parsed
}

/// Reads one bracketed or dashed part. Returns whether it was understood.
fn read_qualifier(qualifier: &str, parsed: &mut ParsedTitle) -> bool {
    let text = normalize_text(qualifier);
    let mut words = text.split(' ');
    if words.next().is_some_and(|first| FEATURE_WORDS.contains(&first)) {
        let rest: Vec<&str> = words.collect();
        push_features(&rest.join(" "), &mut parsed.features);
        return true;
    }
    if text.starts_with("prod ") || text.starts_with("produced ") {
        return true;
    }
    parsed.info.read(qualifier)
}

fn push_features(credit: &str, features: &mut Vec<String>) {
    for name in credit.split(" and ") {
        let name = name.trim();
        if !name.is_empty() {
            features.push(name.to_owned());
        }
    }
}

/// Splits `Song (Live) [Remastered]` into `Song` and the bracketed parts.
fn split_brackets(text: &str) -> (String, Vec<String>) {
    let mut main = String::new();
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '(' | '[' | '{' => {
                if depth > 0 {
                    current.push(c);
                }
                depth += 1;
            }
            ')' | ']' | '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    parts.push(std::mem::take(&mut current));
                } else {
                    current.push(c);
                }
            }
            _ if depth > 0 => current.push(c),
            _ => main.push(c),
        }
    }
    if depth > 0 && !current.is_empty() {
        parts.push(current);
    }
    // Brackets leave double spaces behind.
    let main = main.split_whitespace().collect::<Vec<_>>().join(" ");
    (main, parts)
}

/// How alike two normalized titles are, from 0.0 to 1.0.
fn similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    1.0 - edit_distance(&a, &b) as f32 / longest as f32
}

fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitute = previous[j] + usize::from(ca != cb);
            row.push(substitute.min(previous[j + 1] + 1).min(row[j] + 1));
        }
        previous = row;
    }
    previous[b.len()]
}

/// The digits of a title in order. Two titles that differ in a number are different songs, however
/// close the rest is ("Part 1" and "Part 2").
fn digits_of(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

// ---------------------------------------------------------------------------------------------
// Artists
// ---------------------------------------------------------------------------------------------

/// How two artist lists relate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtistRelation {
    /// The same people, however the names are split or written.
    Same,
    /// One list is part of the other.
    Subset,
    /// The lists share a name and each has names the other lacks.
    Overlap,
    /// Nothing in common.
    Different,
}

const ARTIST_STOP_WORDS: [&str; 9] =
    ["and", "x", "feat", "ft", "featuring", "with", "the", "vs", "versus"];

#[derive(Debug)]
struct ArtistSet {
    names: BTreeSet<String>,
    tokens: BTreeSet<String>,
    joined: String,
}

impl ArtistSet {
    fn new(artists: &[String], features: &[String]) -> Self {
        let names: BTreeSet<String> = artists
            .iter()
            .map(|a| normalize_text(a))
            .chain(features.iter().map(|f| normalize_text(f)))
            .filter(|n| !n.is_empty())
            .collect();
        let tokens = names
            .iter()
            .flat_map(|n| n.split(' '))
            .filter(|t| !ARTIST_STOP_WORDS.contains(t))
            .map(str::to_owned)
            .collect();
        let joined = format!(" {} ", names.iter().cloned().collect::<Vec<_>>().join(" "));
        Self { names, tokens, joined }
    }

    /// Whether every name of `self` appears in `other`, as a name or as words inside a name.
    fn inside(&self, other: &Self) -> bool {
        !self.names.is_empty()
            && self
                .names
                .iter()
                .all(|n| other.names.contains(n) || other.joined.contains(&format!(" {n} ")))
    }
}

/// Compares two artist lists. `features` are the artists named in the titles; they join the lists,
/// so "(feat. X)" on one side matches X in the artist list on the other.
pub fn artist_relation(
    a: &[String],
    a_features: &[String],
    b: &[String],
    b_features: &[String],
) -> ArtistRelation {
    let (a, b) = (ArtistSet::new(a, a_features), ArtistSet::new(b, b_features));
    if a.names.is_empty() || b.names.is_empty() {
        return ArtistRelation::Different;
    }
    if a.names == b.names || (!a.tokens.is_empty() && a.tokens == b.tokens) {
        return ArtistRelation::Same;
    }
    if a.inside(&b) || b.inside(&a) {
        return ArtistRelation::Subset;
    }
    if a.names.intersection(&b.names).next().is_some() {
        return ArtistRelation::Overlap;
    }
    ArtistRelation::Different
}

// ---------------------------------------------------------------------------------------------
// Scoring
// ---------------------------------------------------------------------------------------------

/// The verdict on one candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    /// `Matched`, `Alternative` or `Unavailable`.
    pub state: AvailabilityState,
    /// 0 to 100. Zero for `Unavailable`.
    pub confidence: u8,
}

impl Match {
    const NONE: Self = Self { state: AvailabilityState::Unavailable, confidence: 0 };

    fn matched(confidence: u8) -> Self {
        Self { state: AvailabilityState::Matched, confidence }
    }

    fn alternative(confidence: u8) -> Self {
        Self { state: AvailabilityState::Alternative, confidence }
    }
}

/// Scores `candidate` as a stand-in for `wanted`.
pub fn score(wanted: &Track, candidate: &Track) -> Match {
    let isrc_of = |t: &Track| t.isrc.as_deref().and_then(normalize_isrc);
    let (wanted_isrc, candidate_isrc) = (isrc_of(wanted), isrc_of(candidate));
    if wanted_isrc.is_some() && wanted_isrc == candidate_isrc {
        return Match::matched(100);
    }
    let isrc_conflict = wanted_isrc.is_some() && candidate_isrc.is_some();

    let w = parse_title(&wanted.title, wanted.version.as_deref());
    let c = parse_title(&candidate.title, candidate.version.as_deref());

    // The song itself.
    if w.base.is_empty() || c.base.is_empty() || digits_of(&w.base) != digits_of(&c.base) {
        return Match::NONE;
    }
    let mut penalty: u32 = 0;
    if w.base != c.base {
        let close = similarity(&w.base, &c.base) >= TITLE_CLOSE_RATIO
            && w.base.chars().count().min(c.base.chars().count()) >= TITLE_CLOSE_MIN_CHARS;
        if !close {
            return Match::NONE;
        }
        penalty += u32::from(TITLE_CLOSE_PENALTY);
    }

    // The artists.
    match artist_relation(&wanted.artists, &w.features, &candidate.artists, &c.features) {
        ArtistRelation::Same => {}
        ArtistRelation::Subset => penalty += u32::from(ARTIST_SUBSET_PENALTY),
        ArtistRelation::Overlap => penalty += u32::from(ARTIST_OVERLAP_PENALTY),
        ArtistRelation::Different => return Match::NONE,
    }

    // The version.
    let mut differences: u32 =
        u32::try_from(w.info.markers.symmetric_difference(&c.info.markers).count())
            .unwrap_or(u32::MAX);
    if w.info.markers.contains(&Marker::Remaster) && c.info.markers.contains(&Marker::Remaster) {
        match (w.info.remaster_year, c.info.remaster_year) {
            (Some(a), Some(b)) if a != b => differences += 1,
            (Some(_), None) | (None, Some(_)) => {
                penalty += u32::from(REMASTER_YEAR_UNKNOWN_PENALTY);
            }
            _ => {}
        }
    }
    for marker in [Marker::Live, Marker::Remix] {
        if !(w.info.markers.contains(&marker) && c.info.markers.contains(&marker)) {
            continue;
        }
        let empty = BTreeSet::new();
        let a = w.info.details.get(&marker).unwrap_or(&empty);
        let b = c.info.details.get(&marker).unwrap_or(&empty);
        if a == b {
            continue;
        }
        if a.is_empty() || b.is_empty() || a.is_subset(b) || b.is_subset(a) {
            penalty += u32::from(MARKER_DETAIL_UNKNOWN_PENALTY);
        } else {
            differences += 1;
        }
    }

    // The length.
    let gap = wanted.duration_ms.abs_diff(candidate.duration_ms);
    if gap > DURATION_MATCH_MS {
        let mut confidence = i32::from(ALTERNATIVE_BASE)
            - i32::from(ALTERNATIVE_STEP) * i32::try_from(differences).unwrap_or(i32::MAX / 100);
        confidence -= if gap > DURATION_VERY_FAR_MS {
            30
        } else if gap > DURATION_FAR_MS {
            20
        } else {
            10
        };
        return Match::alternative(clamp_alternative(confidence));
    }
    if differences > 0 {
        let confidence = i32::from(ALTERNATIVE_BASE)
            - i32::from(ALTERNATIVE_STEP) * (i32::try_from(differences).unwrap_or(1) - 1);
        return Match::alternative(clamp_alternative(confidence));
    }
    penalty += if gap > DURATION_TIGHT_MS {
        3
    } else if gap > DURATION_EXACT_MS {
        1
    } else {
        0
    };

    // Small things.
    if w.extras != c.extras {
        penalty += u32::from(EXTRA_PENALTY);
    }
    if let (Some(a), Some(b)) = (wanted.explicit, candidate.explicit)
        && a != b
    {
        penalty += u32::from(EXPLICIT_PENALTY);
    }
    if isrc_conflict {
        penalty += u32::from(ISRC_CONFLICT_PENALTY);
    }

    let confidence = i32::from(TEXT_MATCH_BASE) - i32::try_from(penalty).unwrap_or(i32::MAX / 2);
    if confidence < i32::from(MATCHED_MIN) {
        return Match::alternative(clamp_alternative(confidence));
    }
    Match::matched(u8::try_from(confidence.clamp(0, 99)).unwrap_or(99))
}

/// An alternative stays between [`ALTERNATIVE_MIN`] and just under [`MATCHED_MIN`].
fn clamp_alternative(confidence: i32) -> u8 {
    let high = i32::from(MATCHED_MIN) - 1;
    u8::try_from(confidence.clamp(i32::from(ALTERNATIVE_MIN), high)).unwrap_or(ALTERNATIVE_MIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artists: &[&str], duration_ms: u32) -> Track {
        Track {
            artwork: None,
            isrc: None,
            title: title.to_owned(),
            artists: artists.iter().map(|a| (*a).to_owned()).collect(),
            album: None,
            version: None,
            duration_ms,
            explicit: None,
            year: None,
            refs: Vec::new(),
        }
    }

    fn with_isrc(mut t: Track, isrc: &str) -> Track {
        t.isrc = Some(isrc.to_owned());
        t
    }

    fn with_version(mut t: Track, version: &str) -> Track {
        t.version = Some(version.to_owned());
        t
    }

    fn explicit(mut t: Track, flag: bool) -> Track {
        t.explicit = Some(flag);
        t
    }

    use AvailabilityState::{Alternative, Matched, Unavailable};

    struct Case {
        name: &'static str,
        wanted: Track,
        candidate: Track,
        state: AvailabilityState,
        /// Inclusive range the confidence has to fall in.
        range: (u8, u8),
    }

    fn case(
        name: &'static str,
        wanted: Track,
        candidate: Track,
        state: AvailabilityState,
        range: (u8, u8),
    ) -> Case {
        Case { name, wanted, candidate, state, range }
    }

    const HIGH: (u8, u8) = (90, 99);
    const ALT: (u8, u8) = (ALTERNATIVE_MIN, MATCHED_MIN - 1);
    const NONE: (u8, u8) = (0, 0);

    fn cases() -> Vec<Case> {
        let lullaby = || track("Subwoofer Lullaby", &["C418"], 208_562);
        vec![
            // --- ISRC ---------------------------------------------------------------------
            case(
                "same isrc is matched at 100 whatever the text says",
                with_isrc(track("Song", &["A"], 200_000), "USRC17607839"),
                with_isrc(track("Totally Different", &["B"], 90_000), "usrc17607839"),
                Matched,
                (100, 100),
            ),
            case(
                "same isrc in a remastered listing",
                with_isrc(track("Song", &["A"], 200_000), "USRC17607839"),
                with_isrc(track("Song - Remastered 2011", &["A"], 200_100), "USRC17607839"),
                Matched,
                (100, 100),
            ),
            case(
                "different isrc but same text is matched with a lower confidence",
                with_isrc(lullaby(), "TCAAW1157071"),
                with_isrc(lullaby(), "TCAAW1157072"),
                Matched,
                (75, 89),
            ),
            case(
                "missing isrc on one side falls back to text",
                with_isrc(lullaby(), "TCAAW1157071"),
                lullaby(),
                Matched,
                HIGH,
            ),
            // --- plain text matches -------------------------------------------------------
            case("identical text", lullaby(), lullaby(), Matched, HIGH),
            case(
                "reference pair: Spotify against TIDAL",
                lullaby(),
                track("Subwoofer Lullaby", &["C418"], 209_000),
                Matched,
                HIGH,
            ),
            case(
                "case and diacritics",
                track("Halo", &["Beyonc\u{e9}"], 261_000),
                track("HALO", &["BEYONCE"], 261_300),
                Matched,
                HIGH,
            ),
            case(
                "apostrophes and punctuation",
                track("Don't Stop Believin'", &["Journey"], 250_000),
                track("Dont Stop Believin", &["Journey"], 250_000),
                Matched,
                HIGH,
            ),
            case(
                "hyphenated artist",
                track("Song", &["Jay-Z"], 200_000),
                track("Song", &["JAY Z"], 200_000),
                Matched,
                HIGH,
            ),
            case(
                "ampersand artist against two entries",
                track("The Boxer", &["Simon & Garfunkel"], 308_000),
                track("The Boxer", &["Simon", "Garfunkel"], 308_000),
                Matched,
                HIGH,
            ),
            case(
                "leading article",
                track("The Sound of Silence", &["Simon & Garfunkel"], 185_000),
                track("Sound of Silence", &["Simon & Garfunkel"], 185_000),
                Matched,
                HIGH,
            ),
            case(
                "a dash that belongs to the name",
                track("Self - Control", &["Laura Branigan"], 245_000),
                track("Self Control", &["Laura Branigan"], 245_000),
                Matched,
                HIGH,
            ),
            case(
                "a word that looks like a marker but sits in the name",
                track("Live and Let Die", &["Paul McCartney"], 193_000),
                track("Live and Let Die", &["Paul McCartney"], 193_500),
                Matched,
                HIGH,
            ),
            case(
                "deluxe label says nothing about the recording",
                track("Song", &["A"], 200_000),
                track("Song (Deluxe Edition)", &["A"], 200_000),
                Matched,
                HIGH,
            ),
            case(
                "same Japanese title",
                track("\u{5922}\u{306E}\u{3088}\u{3046}", &["\u{5DEE}\u{51FA}\u{4EBA}"], 240_000),
                track("\u{5922}\u{306E}\u{3088}\u{3046}", &["\u{5DEE}\u{51FA}\u{4EBA}"], 240_200),
                Matched,
                HIGH,
            ),
            case(
                "typo level difference in a long title",
                track("Wakin on a Pretty Day", &["Kurt Vile"], 570_733),
                track("Wakin' on a Pretty Days", &["Kurt Vile"], 571_000),
                Matched,
                (75, 89),
            ),
            // --- duration -----------------------------------------------------------------
            case(
                "1.9 seconds apart is still the same recording",
                lullaby(),
                track("Subwoofer Lullaby", &["C418"], 210_400),
                Matched,
                (88, 99),
            ),
            case(
                "2.5 seconds apart is only an alternative",
                lullaby(),
                track("Subwoofer Lullaby", &["C418"], 211_100),
                Alternative,
                ALT,
            ),
            case(
                "forty seconds apart is an alternative with low confidence",
                lullaby(),
                track("Subwoofer Lullaby", &["C418"], 248_562),
                Alternative,
                (ALTERNATIVE_MIN, 40),
            ),
            case(
                "double the length is still an alternative, never matched",
                track("Song", &["A"], 200_000),
                track("Song", &["A"], 400_000),
                Alternative,
                ALT,
            ),
            // --- version markers ----------------------------------------------------------
            case(
                "live version offered for a studio track",
                track("Hotel California", &["Eagles"], 391_000),
                track("Hotel California (Live at the Forum)", &["Eagles"], 391_000),
                Alternative,
                ALT,
            ),
            case(
                "studio version offered for a live track",
                track("Hotel California - Live", &["Eagles"], 391_000),
                track("Hotel California", &["Eagles"], 391_000),
                Alternative,
                ALT,
            ),
            case(
                "the same live recording written two ways",
                track("Song - Live at Wembley 1986", &["Queen"], 300_000),
                track("Song (Live at Wembley 1986)", &["Queen"], 300_400),
                Matched,
                HIGH,
            ),
            case(
                "two different live recordings",
                track("Song (Live at Wembley)", &["Queen"], 300_000),
                track("Song (Live at Budokan)", &["Queen"], 300_000),
                Alternative,
                ALT,
            ),
            case(
                "live with a venue against live without",
                track("Song (Live)", &["Queen"], 300_000),
                track("Song (Live at Wembley)", &["Queen"], 300_000),
                Matched,
                (75, 94),
            ),
            case(
                "version field says live, title does not",
                with_version(track("Song", &["Queen"], 300_000), "Live"),
                track("Song (Live)", &["Queen"], 300_000),
                Matched,
                HIGH,
            ),
            case(
                "2011 remaster offered for the original",
                track("Song", &["The Beatles"], 180_000),
                track("Song - 2011 Remaster", &["The Beatles"], 180_000),
                Alternative,
                ALT,
            ),
            case(
                "original offered for a remastered track",
                track("Song - Remastered 2011", &["The Beatles"], 180_000),
                track("Song", &["The Beatles"], 180_000),
                Alternative,
                ALT,
            ),
            case(
                "remaster written as title suffix and as version field",
                track("Song - Remastered 2011", &["The Beatles"], 180_000),
                with_version(track("Song", &["The Beatles"], 180_000), "Remastered 2011"),
                Matched,
                HIGH,
            ),
            case(
                "remasters of different years",
                track("Song (2009 Remaster)", &["The Beatles"], 180_000),
                track("Song (2011 Remaster)", &["The Beatles"], 180_000),
                Alternative,
                ALT,
            ),
            case(
                "remaster with a year against one without",
                track("Song (Remastered)", &["The Beatles"], 180_000),
                track("Song (2011 Remaster)", &["The Beatles"], 180_000),
                Matched,
                (75, 94),
            ),
            case(
                "radio edit offered for the album cut",
                track("Song", &["A"], 240_000),
                track("Song (Radio Edit)", &["A"], 240_000),
                Alternative,
                ALT,
            ),
            case(
                "radio edit against radio edit",
                track("Song - Radio Edit", &["A"], 200_000),
                track("Song (Radio Edit)", &["A"], 200_000),
                Matched,
                HIGH,
            ),
            case(
                "radio edit against a single version",
                track("Song (Radio Edit)", &["A"], 200_000),
                track("Song (Single Version)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "extended mix offered for the original",
                track("Song", &["A"], 200_000),
                track("Song (Extended Mix)", &["A"], 200_300),
                Alternative,
                ALT,
            ),
            case(
                "remix offered for the original",
                track("Song", &["A"], 200_000),
                track("Song (Skrillex Remix)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "two different remixes",
                track("Song (Skrillex Remix)", &["A"], 200_000),
                track("Song (Diplo Remix)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "a club mix counts as a remix",
                track("Song", &["A"], 200_000),
                track("Song (Club Mix)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "instrumental offered for the vocal track",
                track("Song", &["A"], 200_000),
                track("Song (Instrumental)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "instrumental against instrumental",
                track("Song - Instrumental", &["A"], 200_000),
                track("Song (Instrumental)", &["A"], 200_000),
                Matched,
                HIGH,
            ),
            case(
                "acoustic offered for the studio track",
                track("Song", &["A"], 200_000),
                track("Song (Acoustic)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "unplugged counts as acoustic",
                track("Song (Acoustic)", &["A"], 200_000),
                track("Song - MTV Unplugged", &["A"], 200_000),
                Matched,
                HIGH,
            ),
            case(
                "re-recording offered for the original",
                track("Love Story", &["Taylor Swift"], 235_000),
                track("Love Story (Taylor's Version)", &["Taylor Swift"], 235_000),
                Alternative,
                ALT,
            ),
            case(
                "re-recording against re-recording",
                track("Love Story (Taylor's Version)", &["Taylor Swift"], 235_000),
                track("Love Story - Taylor's Version", &["Taylor Swift"], 235_200),
                Matched,
                HIGH,
            ),
            case(
                "demo offered for the final recording",
                track("Song", &["A"], 200_000),
                track("Song (Demo)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "mono against stereo",
                track("Song (Mono)", &["The Beatles"], 150_000),
                track("Song (Stereo)", &["The Beatles"], 150_000),
                Alternative,
                ALT,
            ),
            case(
                "karaoke offered for the original",
                track("Song", &["A"], 200_000),
                track("Song (Karaoke Version)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            case(
                "sped up version offered for the original",
                track("Song", &["A"], 200_000),
                track("Song (Sped Up)", &["A"], 170_000),
                Alternative,
                ALT,
            ),
            case(
                "cover marker on one side",
                track("Song", &["A"], 200_000),
                track("Song (Cover)", &["A"], 200_000),
                Alternative,
                ALT,
            ),
            // --- artists ------------------------------------------------------------------
            case(
                "feature in the title against the artist list",
                track("Song (feat. Rihanna)", &["Eminem"], 220_000),
                track("Song", &["Eminem", "Rihanna"], 220_000),
                Matched,
                HIGH,
            ),
            case(
                "artist list against feature in the title",
                track("Song", &["Eminem", "Rihanna"], 220_000),
                track("Song (feat. Rihanna)", &["Eminem"], 220_000),
                Matched,
                HIGH,
            ),
            case(
                "ft. without brackets",
                track("Song ft. Rihanna", &["Eminem"], 220_000),
                track("Song", &["Eminem", "Rihanna"], 220_000),
                Matched,
                HIGH,
            ),
            case(
                "featuring in square brackets",
                track("Song [Featuring Rihanna]", &["Eminem"], 220_000),
                track("Song (feat. Rihanna)", &["Eminem"], 220_000),
                Matched,
                HIGH,
            ),
            case(
                "two features in one credit",
                track("Song (feat. A & B)", &["Main"], 200_000),
                track("Song", &["Main", "A", "B"], 200_000),
                Matched,
                HIGH,
            ),
            case(
                "same title by a different artist",
                track("Hurt", &["Nine Inch Nails"], 373_000),
                track("Hurt", &["Johnny Cash"], 218_000),
                Unavailable,
                NONE,
            ),
            case(
                "same title and length by a different artist",
                track("Hallelujah", &["Jeff Buckley"], 413_000),
                track("Hallelujah", &["Pentatonix"], 413_000),
                Unavailable,
                NONE,
            ),
            case(
                "extra credited artist on one side only",
                track("Song", &["A"], 200_000),
                track("Song", &["A", "B"], 200_000),
                Matched,
                (80, 94),
            ),
            case(
                "artist lists that share one name",
                track("Song", &["A", "B"], 200_000),
                track("Song", &["A", "C"], 200_000),
                Matched,
                (75, 88),
            ),
            // --- different songs ----------------------------------------------------------
            case(
                "different song by the same artist",
                track("Song One", &["A"], 200_000),
                track("Song Two", &["A"], 200_000),
                Unavailable,
                NONE,
            ),
            case(
                "numbered parts are different songs",
                track("A Long Title for a Song Part 1", &["A"], 200_000),
                track("A Long Title for a Song Part 2", &["A"], 200_000),
                Unavailable,
                NONE,
            ),
            case(
                "short titles must be equal",
                track("Fire", &["A"], 200_000),
                track("Fine", &["A"], 200_000),
                Unavailable,
                NONE,
            ),
            case(
                "native script against romanised text is not guessed",
                track("\u{5922}\u{306E}\u{3088}\u{3046}", &["A"], 240_000),
                track("Yume no You", &["A"], 240_000),
                Unavailable,
                NONE,
            ),
            // --- small penalties ----------------------------------------------------------
            case(
                "explicit flag that differs costs a little",
                explicit(track("Song", &["A"], 200_000), true),
                explicit(track("Song", &["A"], 200_000), false),
                Matched,
                (88, 94),
            ),
            case(
                "an unknown bracket on one side costs a little",
                track("Song", &["A"], 200_000),
                track("Song (From the Motion Picture Heat)", &["A"], 200_000),
                Matched,
                (88, 94),
            ),
        ]
    }

    #[test]
    fn scoring_table() {
        let all = cases();
        assert!(all.len() >= 40, "the table has {} rows", all.len());
        let mut failures = Vec::new();
        for c in &all {
            let got = score(&c.wanted, &c.candidate);
            let ok = got.state == c.state && (c.range.0..=c.range.1).contains(&got.confidence);
            if !ok {
                failures.push(format!(
                    "{}: got {:?} {}, wanted {:?} in {:?}",
                    c.name, got.state, got.confidence, c.state, c.range
                ));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn scoring_is_the_same_in_both_directions_for_states() {
        // Not every pair is symmetric in confidence, but a match must never turn into a different
        // state when the sides swap.
        for c in cases() {
            let forward = score(&c.wanted, &c.candidate).state;
            let backward = score(&c.candidate, &c.wanted).state;
            assert_eq!(forward, backward, "{}", c.name);
        }
    }

    #[test]
    fn matched_is_never_used_for_a_different_version() {
        let wanted = track("Song", &["A"], 200_000);
        for suffix in [
            "(Live)",
            "- Live at Wembley",
            "(Remastered 2011)",
            "(2011 Remaster)",
            "(Radio Edit)",
            "(Extended Mix)",
            "(Cover)",
            "(Instrumental)",
            "(Acoustic)",
            "(Taylor's Version)",
            "(Demo)",
            "(Remix)",
            "(Mono)",
            "(Karaoke)",
        ] {
            let candidate = track(&format!("Song {suffix}"), &["A"], 200_000);
            let got = score(&wanted, &candidate);
            assert_eq!(got.state, Alternative, "{suffix}");
        }
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize_text("  Beyonc\u{e9}  "), "beyonce");
        assert_eq!(normalize_text("Jay-Z"), "jay z");
        assert_eq!(normalize_text("Guns N' Roses"), "guns n roses");
        assert_eq!(normalize_text("Simon & Garfunkel"), "simon and garfunkel");
        assert_eq!(normalize_text("AC/DC"), "ac dc");
        assert_eq!(normalize_text("Bj\u{f6}rk"), "bjork");
        assert_eq!(normalize_text("Sigur R\u{f3}s"), "sigur ros");
        assert_eq!(normalize_text("Stra\u{df}e \u{f8} \u{142}"), "strasse o l");
        assert_eq!(normalize_text("\u{ff21}\u{ff22}\u{ff23}"), "abc");
        assert_eq!(normalize_text("...!!!"), "");
        assert_eq!(normalize_text(""), "");
    }

    #[test]
    fn titles_are_taken_apart() {
        let p = parse_title(
            "Love Story (Taylor's Version) [feat. Someone] - Live",
            Some("Remastered 2011"),
        );
        assert_eq!(p.base, "love story");
        assert_eq!(p.features, vec!["someone".to_owned()]);
        assert!(p.info.markers.contains(&Marker::ReRecording));
        assert!(p.info.markers.contains(&Marker::Live));
        assert!(p.info.markers.contains(&Marker::Remaster));
        assert_eq!(p.info.remaster_year, Some(2011));
        assert!(p.extras.is_empty());
    }

    #[test]
    fn markers_from_the_version_field() {
        let info = version_markers("Song", Some("Radio Edit"));
        assert_eq!(info.markers, BTreeSet::from([Marker::RadioEdit]));
        let info = version_markers("Song", Some("Original Mix"));
        assert!(info.markers.is_empty());
        let info = version_markers("Song", None);
        assert!(info.markers.is_empty());
    }

    #[test]
    fn marker_words() {
        let one = |text: &str| version_markers(&format!("Song ({text})"), None).markers;
        assert_eq!(one("Live at Red Rocks"), BTreeSet::from([Marker::Live]));
        assert_eq!(one("Remastered"), BTreeSet::from([Marker::Remaster]));
        assert_eq!(one("2011 Remaster"), BTreeSet::from([Marker::Remaster]));
        assert_eq!(one("Extended Version"), BTreeSet::from([Marker::Extended]));
        assert_eq!(one("Bootleg"), BTreeSet::from([Marker::Remix]));
        assert_eq!(one("Dub Mix"), BTreeSet::from([Marker::Remix]));
        assert_eq!(one("Original Mix"), BTreeSet::new());
        assert_eq!(one("Album Version"), BTreeSet::new());
        assert_eq!(one("Explicit"), BTreeSet::new());
        assert_eq!(one("Stereo Mix"), BTreeSet::from([Marker::Stereo]));
        assert_eq!(one("Originally Performed by Queen"), BTreeSet::from([Marker::Cover]));
        assert_eq!(one("Re-Recorded"), BTreeSet::from([Marker::ReRecording]));
        assert_eq!(one("Nightcore"), BTreeSet::from([Marker::Altered]));
    }

    #[test]
    fn artist_relations() {
        let names = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let none: Vec<String> = Vec::new();
        assert_eq!(
            artist_relation(&names(&["A", "B"]), &none, &names(&["B", "A"]), &none),
            ArtistRelation::Same
        );
        assert_eq!(
            artist_relation(&names(&["A"]), &names(&["B"]), &names(&["A", "B"]), &none),
            ArtistRelation::Same
        );
        assert_eq!(
            artist_relation(&names(&["A"]), &none, &names(&["A", "B"]), &none),
            ArtistRelation::Subset
        );
        assert_eq!(
            artist_relation(&names(&["A", "B"]), &none, &names(&["A", "C"]), &none),
            ArtistRelation::Overlap
        );
        assert_eq!(
            artist_relation(&names(&["A"]), &none, &names(&["B"]), &none),
            ArtistRelation::Different
        );
        assert_eq!(artist_relation(&none, &none, &names(&["B"]), &none), ArtistRelation::Different);
    }

    #[test]
    fn alternatives_stay_in_their_band() {
        for confidence in [-50, 0, 10, 20, 50, 74, 75, 99, 500] {
            let got = clamp_alternative(confidence);
            assert!((ALTERNATIVE_MIN..MATCHED_MIN).contains(&got), "{confidence} -> {got}");
        }
    }

    #[test]
    fn thresholds_are_consistent() {
        const {
            assert!(ALTERNATIVE_BASE < MATCHED_MIN);
        }
        const {
            assert!(MATCHED_MIN < TEXT_MATCH_BASE);
        }
        const {
            assert!(DURATION_EXACT_MS < DURATION_TIGHT_MS && DURATION_TIGHT_MS < DURATION_MATCH_MS);
        }
        const {
            assert!(DURATION_MATCH_MS < DURATION_FAR_MS && DURATION_FAR_MS < DURATION_VERY_FAR_MS);
        }
    }
}

// <wtl> project: orca | file: crates/lyrics/src/lrc.rs | author: watchthelight </wtl>
//! LRC text: lines of words, each with the time it begins at. `[mm:ss.xx] words`, several times
//! before one set of words (`[00:10.00][00:50.00]Chorus`), `[offset:+500]` and the tags that
//! name the song (`[ar:...]`, which are skipped). Word-by-word marks (`<00:12.34>`) are cut out
//! of the words.
//!
//! What arrives here was written by whoever published it at lrclib.net, so everything is
//! bounded: the text read, the number of lines, the length of a line, and no control character
//! gets through.

use serde::Serialize;

/// The most text read from one answer, in bytes.
pub const MAX_INPUT: usize = 256 * 1024;
/// The most lines kept.
pub const MAX_LINES: usize = 2000;
/// The most characters kept of one line.
pub const MAX_CHARS: usize = 300;

/// One line: the words, and when they begin, in milliseconds into the track.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub at_ms: u32,
    /// Empty for a pause between verses.
    pub text: String,
}

/// The lines of one track in time order. Never without a line that has words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Lines {
    lines: Vec<Line>,
}

/// `mm:ss`, `mm:ss.f`, `mm:ss.ff` or `mm:ss.fff` as milliseconds.
fn time(tag: &str) -> Option<u32> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = match rest.split_once('.') {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (rest, None),
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !digits(minutes) || minutes.len() > 3 || seconds.len() != 2 || !digits(seconds) {
        return None;
    }
    let fraction = fraction.unwrap_or("0");
    if !digits(fraction) || fraction.len() > 3 {
        return None;
    }
    let (minutes, seconds): (u32, u32) = (minutes.parse().ok()?, seconds.parse().ok()?);
    if seconds >= 60 {
        return None;
    }
    let mut millis = 0;
    for (place, digit) in fraction.bytes().enumerate() {
        millis += u32::from(digit - b'0') * [100, 10, 1][place];
    }
    Some((minutes * 60 + seconds) * 1000 + millis)
}

/// The words without the marks of word-by-word timing, without control characters, trimmed and
/// cut to [`MAX_CHARS`].
fn words(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let (before, after) = rest.split_at(open);
        // The longest valid mark is <999:59.999>. Do not scan the whole
        // remaining line again for every unmatched opening bracket.
        match after.as_bytes().iter().take(12).position(|b| *b == b'>') {
            Some(close) if time(&after[1..close]).is_some() => {
                out.push_str(before);
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str(before);
                out.push('<');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    let kept: String = out.chars().filter(|c| !c.is_control() || c.is_whitespace()).collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    kept.chars().take(MAX_CHARS).collect()
}

impl Lines {
    /// Reads LRC text. `None` when it holds no time, or no line with words in it: the text of a
    /// song with no sync is not lyrics that follow a track.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MAX_INPUT {
            return None;
        }
        let mut lines = Vec::new();
        let mut offset: i64 = 0;
        for row in text.lines() {
            let mut rest = row.trim_start();
            let mut times = Vec::new();
            while let Some(inner) = rest.strip_prefix('[') {
                let Some(close) = inner.find(']') else { break };
                let tag = &inner[..close];
                if let Some(at) = time(tag.trim()) {
                    times.push(at);
                } else if let Some((name, value)) = tag.split_once(':') {
                    if name.trim().eq_ignore_ascii_case("offset") {
                        offset = value.trim().parse().unwrap_or(0).clamp(-3_600_000, 3_600_000);
                    }
                } else {
                    break;
                }
                rest = inner[close + 1..].trim_start();
            }
            if times.is_empty() {
                continue;
            }
            let text = std::rc::Rc::new(words(rest));
            for at in times {
                lines.push((at, text.clone()));
            }
        }
        // A positive offset makes the words come sooner (the LRC convention).
        for (at, _) in &mut lines {
            let shifted = i64::from(*at) - offset;
            *at = u32::try_from(shifted.max(0)).unwrap_or(u32::MAX);
        }
        lines.sort_by_key(|(at, _)| *at);
        let lines: Vec<_> = lines
            .into_iter()
            .take(MAX_LINES)
            .map(|(at_ms, text)| Line { at_ms, text: std::rc::Rc::unwrap_or_clone(text) })
            .collect();
        lines.iter().any(|line| !line.text.is_empty()).then_some(Self { lines })
    }

    pub fn as_slice(&self) -> &[Line] {
        &self.lines
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The line a position falls on: the last one that has begun. `None` before the first.
    /// It may be a line without words, the pause after a verse, and then nothing is lit.
    pub fn current(&self, position_ms: u32) -> Option<usize> {
        self.lines.partition_point(|line| line.at_ms <= position_ms).checked_sub(1)
    }
}

/// Where the Pod's position is now, from the position a view carried and the time since the
/// view was made: forward by that time while the Pod plays, and never past the end. This is how
/// the stage and the seek bar carry the position, so every member of a Pod reads the same one.
pub fn carried(position_ms: u32, playing: bool, since_ms: u64, duration_ms: u32) -> u32 {
    if !playing {
        return position_ms;
    }
    let moved = u64::from(position_ms).saturating_add(since_ms);
    let moved = u32::try_from(moved).unwrap_or(u32::MAX);
    if duration_ms == 0 { moved } else { moved.min(duration_ms) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_marks_keep_the_earliest_lines_and_unmatched_brackets_are_literal() {
        let raw = format!(
            "{}late\n[00:00]{}<999:59.999>early",
            "[00:50]".repeat(MAX_LINES + 1),
            "<".repeat(20)
        );
        let lines = Lines::parse(&raw).expect("timed lyrics");
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!(lines.as_slice()[0].text, format!("{}early", "<".repeat(20)));
    }

    const SAMPLE: &str = "[ar:Somebody]\r\n[ti:A song]\r\n[00:17.12] I feel your breath\r\n\
        [00:21.5] upon my neck\n[01:02] last words\n[01:05.250] ";

    #[test]
    fn reads_times_in_every_form_and_skips_the_tags() {
        let lines = Lines::parse(SAMPLE).expect("lines");
        let seen: Vec<(u32, &str)> =
            lines.as_slice().iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(
            seen,
            [
                (17_120, "I feel your breath"),
                (21_500, "upon my neck"),
                (62_000, "last words"),
                (65_250, ""),
            ]
        );
    }

    #[test]
    fn a_fraction_is_read_by_its_digits() {
        assert_eq!(time("00:01.5"), Some(1500));
        assert_eq!(time("00:01.05"), Some(1050));
        assert_eq!(time("00:01.005"), Some(1005));
        assert_eq!(time("12:34"), Some(754_000));
        for bad in ["00:1.5", "00:60", "0:00.1234", "ab:cd", "00:00.", "", "00", "-1:00"] {
            assert_eq!(time(bad), None, "{bad}");
        }
    }

    #[test]
    fn several_times_before_one_set_of_words_and_the_lines_come_in_time_order() {
        let lines = Lines::parse("[00:50.00][00:10.00] Chorus\n[00:30.00] Verse").expect("lines");
        let seen: Vec<(u32, &str)> =
            lines.as_slice().iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(seen, [(10_000, "Chorus"), (30_000, "Verse"), (50_000, "Chorus")]);
    }

    #[test]
    fn the_offset_moves_every_line_and_never_below_zero() {
        let lines = Lines::parse("[offset:+500]\n[00:00.20] a\n[00:01.00] b").expect("lines");
        let at: Vec<u32> = lines.as_slice().iter().map(|l| l.at_ms).collect();
        assert_eq!(at, [0, 500]);
        let lines = Lines::parse("[offset:-250]\n[00:01.00] b").expect("lines");
        assert_eq!(lines.as_slice()[0].at_ms, 1250);
    }

    #[test]
    fn marks_of_word_timing_and_odd_characters_are_cut_out() {
        let lines =
            Lines::parse("[00:01.00] <00:01.00>Hel<00:01.40>lo \u{7}  <3 you\t!").expect("lines");
        assert_eq!(lines.as_slice()[0].text, "Hello <3 you !");
    }

    #[test]
    fn text_without_time_or_without_words_is_no_lyrics() {
        assert_eq!(Lines::parse("just words\nand more words"), None);
        assert_eq!(Lines::parse(""), None);
        assert_eq!(Lines::parse("[00:01.00]\n[00:02.00]   "), None);
        assert_eq!(Lines::parse("[ar:Somebody]\n[ti:x]"), None);
    }

    #[test]
    fn what_is_too_large_is_refused_or_cut() {
        let big = "[00:01.00] x\n".repeat(MAX_INPUT / 8);
        assert_eq!(Lines::parse(&big), None);
        let many: String =
            (0..3000).map(|n| format!("[{:02}:{:02}.00] line\n", n / 60, n % 60)).collect();
        assert_eq!(Lines::parse(&many).expect("lines").len(), MAX_LINES);
        let long = format!("[00:01.00] {}", "a".repeat(1000));
        assert_eq!(
            Lines::parse(&long).expect("lines").as_slice()[0].text.chars().count(),
            MAX_CHARS
        );
    }

    #[test]
    fn the_line_at_a_position_is_the_last_that_has_begun() {
        let lines = Lines::parse(SAMPLE).expect("lines");
        assert_eq!(lines.current(0), None);
        assert_eq!(lines.current(17_119), None);
        assert_eq!(lines.current(17_120), Some(0));
        assert_eq!(lines.current(21_499), Some(0));
        assert_eq!(lines.current(21_500), Some(1));
        assert_eq!(lines.current(64_999), Some(2));
        // The closing pause has no words: it is the line, and nothing is lit.
        assert_eq!(lines.current(65_250), Some(3));
        assert_eq!(lines.current(u32::MAX), Some(3));
    }

    #[test]
    fn the_position_is_carried_only_while_playing_and_stops_at_the_end() {
        assert_eq!(carried(10_000, true, 1500, 200_000), 11_500);
        assert_eq!(carried(10_000, false, 1500, 200_000), 10_000);
        assert_eq!(carried(199_000, true, 5000, 200_000), 200_000);
        assert_eq!(carried(10_000, true, u64::MAX, 0), u32::MAX);
    }
}

// <wtl> project: orca | file: crates/interface/src/textarea.rs | author: watchthelight </wtl>
//! Several lines of text to type into (`textarea.field`, as the logs dialog has): the text
//! breaks into lines at the width of the box, Enter makes a new line, the caret goes up and
//! down, and the box shows `rows` lines and scrolls to keep the caret in view. Like
//! [`crate::field::Field`] it has a caret that blinks every half second, a selection, an input
//! method's word underlined in place and the clipboard.

use std::time::{Duration, Instant};

use orca_ui::anim::Key;
use orca_ui::clip;
use orca_ui::sk;
use orca_ui::text::{Fonts, Shaped};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};
use orca_ui::window::{Command, Compose, Event, Frame, Mods};
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::controls::Ui;
use crate::field::Outcome;
use crate::theme::{radius, space, text};

const BLINK: Duration = Duration::from_millis(500);
/// The selection of a focused field (the colour `field.rs` uses).
const SELECTION: sk::Color4f = sk::Color4f::new(0.2, 0.565, 1.0, 0.55);

/// What a text area holds and where its caret is.
#[derive(Clone, Debug)]
pub struct TextArea {
    pub text: String,
    caret: usize,
    anchor: usize,
    compose: Option<(String, Option<(usize, usize)>)>,
    /// The first line shown.
    scroll: usize,
    blink: Instant,
    /// The lines as the last frame broke them: byte ranges, the spaces a break fell on left out.
    lines: Vec<(usize, usize)>,
    /// The width the text has, from the last frame.
    room: f32,
    /// How many lines the box shows.
    rows: usize,
}

impl Default for TextArea {
    fn default() -> Self {
        Self::new("")
    }
}

/// Breaks `text` into the lines a box `width` pixels wide shows: at every line break, at spaces,
/// and inside a word that is wider than the line. The ranges are byte ranges into `text`.
pub fn break_lines(fonts: &Fonts, text_in: &str, width: f32) -> Vec<(usize, usize)> {
    let style = text::BODY;
    let room = width + 1.0 / 128.0;
    // The width of a stretch without the spaces a break falls on, and where it ends without them.
    let wide =
        |from: usize, to: usize| fonts.shape(text_in[from..to].trim_end_matches(' '), &style).width;
    let trimmed = |from: usize, to: usize| from + text_in[from..to].trim_end_matches(' ').len();
    let mut out = Vec::new();
    let mut base = 0;
    for hard in text_in.split('\n') {
        let end_of_hard = base + hard.len();
        let mut start = base;
        let mut at = base;
        // Words are runs up to and including a space.
        while at < end_of_hard {
            let rest = &text_in[at..end_of_hard];
            let word_end = at + rest.find(' ').map_or(rest.len(), |i| i + 1);
            if wide(start, word_end) > room {
                if start < at {
                    out.push((start, trimmed(start, at)));
                    start = at;
                }
                // A word wider than the line breaks inside itself, at the longest part that fits.
                while wide(start, word_end) > room {
                    let mut cut = start;
                    for (i, c) in text_in[start..word_end].char_indices() {
                        let next = start + i + c.len_utf8();
                        if cut > start && wide(start, next) > room {
                            break;
                        }
                        cut = next;
                    }
                    if cut >= word_end {
                        break;
                    }
                    out.push((start, cut));
                    start = cut;
                }
            }
            at = word_end;
        }
        out.push((start, trimmed(start, end_of_hard)));
        base = end_of_hard + 1;
    }
    out
}

fn prev_boundary(text: &str, at: usize) -> usize {
    text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
}

impl TextArea {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            caret: end,
            anchor: end,
            compose: None,
            scroll: 0,
            blink: Instant::now(),
            lines: Vec::new(),
            room: 0.0,
            rows: 4,
        }
    }

    pub fn caret_on(&mut self) {
        self.blink = Instant::now() + Duration::from_secs(3600);
    }

    pub fn caret_off(&mut self) {
        self.blink = Instant::now().checked_sub(BLINK).unwrap_or_else(Instant::now);
    }

    fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    fn prev(&self, at: usize) -> usize {
        prev_boundary(&self.text, at)
    }

    fn next(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    fn replace(&mut self, with: &str) {
        let (from, to) = self.selection();
        self.text.replace_range(from..to, with);
        self.caret = from + with.len();
        self.anchor = self.caret;
    }

    fn go(&mut self, to: usize, extend: bool) {
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
    }

    /// Whether `with` still fits under the most the box takes.
    fn fits(&self, with: &str, most: usize) -> bool {
        let (from, to) = self.selection();
        self.text.chars().count() - self.text[from..to].chars().count() + with.chars().count()
            <= most
    }

    /// The line a byte offset is on, in the lines of the last frame.
    fn line_of(&self, at: usize) -> usize {
        self.lines.iter().rposition(|(start, _)| *start <= at).unwrap_or(0)
    }

    /// The byte edge of line `line` nearest `x` pixels in.
    fn edge_in(&self, fonts: &Fonts, line: usize, x: f32) -> usize {
        let Some(&(start, end)) = self.lines.get(line) else { return self.text.len() };
        let mut best = (start, f32::INFINITY);
        let mut edges: Vec<usize> =
            self.text[start..end].char_indices().map(|(i, _)| start + i).collect();
        edges.push(end);
        for edge in edges {
            let width = fonts.shape(&self.text[start..edge], &text::BODY).width;
            let distance = (width - x).abs();
            if distance < best.1 {
                best = (edge, distance);
            }
        }
        best.0
    }

    fn x_of(&self, fonts: &Fonts, at: usize) -> f32 {
        let line = self.line_of(at);
        let start = self.lines.get(line).map_or(0, |(start, _)| *start);
        fonts.shape(&self.text[start..at.max(start)], &text::BODY).width
    }

    /// Takes an event if it is this box's: typing, keys, presses on it and an input method's
    /// words.
    pub fn event(&mut self, key: Key, event: &Event, frame: &mut Frame, most: usize) -> Outcome {
        let fonts = frame.fonts;
        let mut out = Outcome::default();
        match event {
            Event::Press { key: k, at, clicks } if *k == key => {
                out.taken = true;
                let line = self.line_at(at.y);
                let edge = self.edge_in(fonts, line, at.x - 1.0 - space::S3);
                match clicks {
                    2 => {
                        let from = self.text[..edge]
                            .rfind(|c: char| !c.is_alphanumeric())
                            .map_or(0, |i| i + 1);
                        let to = self.text[edge..]
                            .find(|c: char| !c.is_alphanumeric())
                            .map_or(self.text.len(), |i| edge + i);
                        self.anchor = from;
                        self.caret = to;
                    }
                    3 => {
                        let (start, end) = self.lines.get(line).copied().unwrap_or((0, 0));
                        self.anchor = start;
                        self.caret = end;
                    }
                    _ => self.go(edge, frame.shift),
                }
            }
            Event::Drag { key: k, at } if *k == key => {
                out.taken = true;
                let line = self.line_at(at.y);
                self.caret = self.edge_in(fonts, line, at.x - 1.0 - space::S3);
            }
            Event::Compose(compose) if frame.focused == Some(key) => {
                out.taken = true;
                match compose {
                    Compose::Preedit(word, cursor) => {
                        self.compose = (!word.is_empty()).then(|| (word.clone(), *cursor));
                    }
                    Compose::Commit(word) => {
                        self.compose = None;
                        if self.fits(word, most) {
                            self.replace(word);
                            out.changed = true;
                        }
                    }
                }
            }
            Event::Key { key: pressed, text, mods } if frame.focused == Some(key) => {
                out = self.key(fonts, pressed, text.as_deref(), *mods, most, frame);
            }
            _ => {}
        }
        if out.taken {
            self.blink = Instant::now();
        }
        out
    }

    /// The line a press `y` pixels from the top of the box is on.
    fn line_at(&self, y: f32) -> usize {
        let row = ((y - 1.0 - space::S2) / text::BODY.line).floor().max(0.0) as usize;
        (self.scroll + row).min(self.lines.len().saturating_sub(1))
    }

    fn key(
        &mut self,
        fonts: &Fonts,
        pressed: &Pressed,
        typed: Option<&str>,
        mods: Mods,
        most: usize,
        frame: &mut Frame,
    ) -> Outcome {
        let mut out = Outcome { taken: true, ..Outcome::default() };
        let shift = mods.shift;
        let (from, to) = self.selection();
        match pressed {
            Pressed::Named(NamedKey::Enter) => {
                if self.fits("\n", most) {
                    self.replace("\n");
                    out.changed = true;
                }
            }
            Pressed::Named(NamedKey::ArrowLeft) => {
                let at = if from != to && !shift { from } else { self.prev(self.caret) };
                self.go(at, shift);
            }
            Pressed::Named(NamedKey::ArrowRight) => {
                let at = if from != to && !shift { to } else { self.next(self.caret) };
                self.go(at, shift);
            }
            Pressed::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) => {
                let line = self.line_of(self.caret);
                let up = matches!(pressed, Pressed::Named(NamedKey::ArrowUp));
                let x = self.x_of(fonts, self.caret);
                let target = if up { line.checked_sub(1) } else { Some(line + 1) };
                match target.filter(|t| *t < self.lines.len()) {
                    Some(t) => {
                        let at = self.edge_in(fonts, t, x);
                        self.go(at, shift);
                    }
                    None => self.go(if up { 0 } else { self.text.len() }, shift),
                }
            }
            Pressed::Named(NamedKey::Home) => {
                let at = self.lines.get(self.line_of(self.caret)).map_or(0, |(s, _)| *s);
                self.go(at, shift);
            }
            Pressed::Named(NamedKey::End) => {
                let at =
                    self.lines.get(self.line_of(self.caret)).map_or(self.text.len(), |(_, e)| *e);
                self.go(at, shift);
            }
            Pressed::Named(NamedKey::Backspace) => {
                if from == to {
                    self.anchor = self.prev(self.caret);
                }
                self.replace("");
                out.changed = true;
            }
            Pressed::Named(NamedKey::Delete) => {
                if from == to {
                    self.anchor = self.next(self.caret);
                }
                self.replace("");
                out.changed = true;
            }
            Pressed::Character(c) if mods.ctrl && !mods.alt => {
                match c.to_ascii_lowercase().as_str() {
                    "a" => {
                        self.anchor = 0;
                        self.caret = self.text.len();
                    }
                    "c" if from != to => {
                        frame.command(Command::Copy(self.text[from..to].to_string()));
                    }
                    "x" if from != to => {
                        frame.command(Command::Copy(self.text[from..to].to_string()));
                        self.replace("");
                        out.changed = true;
                    }
                    "v" => {
                        if let Some(pasted) = clip::take() {
                            let pasted = pasted.replace("\r\n", "\n").replace('\r', "\n");
                            let room = most.saturating_sub(
                                self.text.chars().count() - self.text[from..to].chars().count(),
                            );
                            let cut: String = pasted.chars().take(room).collect();
                            self.replace(&cut);
                            out.changed = true;
                        }
                    }
                    _ => out.taken = false,
                }
            }
            _ => match typed {
                Some(typed)
                    if !mods.ctrl
                        && typed.chars().all(|c| !c.is_control())
                        && self.fits(typed, most) =>
                {
                    self.replace(typed);
                    out.changed = true;
                }
                _ => out.taken = false,
            },
        }
        out
    }

    /// The box's content: the lines in view with the selection, the caret and the word being
    /// composed, or the placeholder while there is no text. `width` is the room the text has.
    pub fn content(
        &mut self,
        ui: &mut Ui,
        key: Key,
        rows: usize,
        width: f32,
        placeholder: &str,
    ) -> Node {
        let fonts = ui.fonts;
        let style = text::BODY;
        let focused = ui.frame.focused == Some(key);
        self.rows = rows;
        self.room = width;
        // The text as shown: the composing word stands at the caret.
        let (shown, caret_at, underline) = match &self.compose {
            Some((word, cursor)) => {
                let (from, to) = self.selection();
                let mut shown = self.text[..from].to_string();
                shown.push_str(word);
                shown.push_str(&self.text[to..]);
                let inner = cursor.map_or(word.len(), |(_, end)| end.min(word.len()));
                (shown, from + inner, Some((from, from + word.len())))
            }
            None => (self.text.clone(), self.caret, None),
        };
        self.lines = break_lines(fonts, &shown, width);
        let caret_line = self.lines.iter().rposition(|(start, _)| *start <= caret_at).unwrap_or(0);
        if caret_line < self.scroll {
            self.scroll = caret_line;
        } else if caret_line >= self.scroll + rows {
            self.scroll = caret_line + 1 - rows;
        }
        self.scroll = self.scroll.min(self.lines.len().saturating_sub(rows));
        let selection = if self.compose.is_none() && focused {
            let (from, to) = self.selection();
            (from != to).then_some((from, to))
        } else {
            None
        };
        let showing_caret = focused
            && (Instant::now().duration_since(self.blink).as_millis() / BLINK.as_millis())
                .is_multiple_of(2);
        if focused {
            let since = Instant::now().duration_since(self.blink).as_millis() % BLINK.as_millis();
            let next = BLINK.as_millis() - since;
            ui.frame.command(Command::WakeAt(Instant::now() + Duration::from_millis(next as u64)));
        }
        let line_height = style.line;
        let scroll = self.scroll;
        let visible: Vec<(usize, usize, Shaped)> = self
            .lines
            .iter()
            .enumerate()
            .skip(scroll)
            .take(rows)
            .map(|(at, (start, end))| (at, *start, fonts.shape(&shown[*start..*end], &style)))
            .collect();
        let lines = self.lines.clone();
        let placeholder = shown.is_empty().then(|| fonts.shape(placeholder, &style));
        let (fg, soft) = (ui.theme.fg, ui.theme.fg_soft);
        let widths = {
            // The x of any byte offset in a visible line, shaped once for the closure.
            let mut table = Vec::new();
            for (at, start, _) in &visible {
                let (s, e) = lines[*at];
                let mut edges: Vec<usize> =
                    shown[s..e].char_indices().map(|(i, _)| s + i).collect();
                edges.push(e);
                let xs: Vec<(usize, f32)> = edges
                    .into_iter()
                    .map(|edge| (edge, fonts.shape(&shown[*start..edge], &style).width))
                    .collect();
                table.push((*at, xs));
            }
            table
        };
        let x_at = move |line: usize, byte: usize| -> f32 {
            widths
                .iter()
                .find(|(at, _)| *at == line)
                .and_then(|(_, xs)| {
                    xs.iter().find(|(edge, _)| *edge >= byte).or(xs.last()).map(|(_, x)| *x)
                })
                .unwrap_or(0.0)
        };
        let mut node = Node::drawing(
            width,
            rows as f32 * line_height,
            Box::new(move |canvas, rect| {
                canvas.save();
                canvas.clip_rect(rect, None, true);
                if let Some(words) = &placeholder {
                    words.draw(canvas, rect.left, words.baseline(rect.top, line_height), soft);
                }
                for (at, _, shaped) in &visible {
                    let top = rect.top + (*at - scroll) as f32 * line_height;
                    let (start, end) = lines[*at];
                    if let Some((a, b)) = selection
                        && a < end.max(start + 1)
                        && b > start
                    {
                        let from = x_at(*at, a.max(start));
                        let to = x_at(*at, b.min(end));
                        let paint = sk::Paint::new(SELECTION, None);
                        canvas.draw_rect(
                            sk::Rect::new(rect.left + from, top, rect.left + to, top + line_height),
                            &paint,
                        );
                    }
                    shaped.draw(canvas, rect.left, shaped.baseline(top, line_height), fg);
                    if let Some((a, b)) = underline
                        && a < end
                        && b > start
                    {
                        let mut paint = sk::Paint::new(fg, None);
                        paint.set_anti_alias(false);
                        let y = (top + line_height - 1.0).floor();
                        let (x0, x1) = (x_at(*at, a.max(start)), x_at(*at, b.min(end)));
                        canvas.draw_rect(
                            sk::Rect::new(rect.left + x0, y, rect.left + x1, y + 1.0),
                            &paint,
                        );
                    }
                    if showing_caret && caret_line_is(&lines, caret_at, *at) {
                        let paint = sk::Paint::new(fg, None);
                        let cx = (rect.left + x_at(*at, caret_at)).round();
                        canvas
                            .draw_rect(sk::Rect::new(cx, top, cx + 1.0, top + line_height), &paint);
                    }
                }
                canvas.restore();
            }),
        )
        .name("textarea-text");
        node.style.size.width = percent(1.0);
        if focused {
            let row = caret_line.saturating_sub(scroll);
            let x = self.x_of(fonts, caret_at.min(self.text.len()));
            ui.frame.command(Command::TypingAt(sk::Rect::from_xywh(
                x,
                row as f32 * line_height,
                1.0,
                line_height,
            )));
        }
        node
    }
}

/// Whether line `at` is the one the caret is on.
fn caret_line_is(lines: &[(usize, usize)], caret: usize, at: usize) -> bool {
    lines.iter().rposition(|(start, _)| *start <= caret).unwrap_or(0) == at
}

/// The look of a text area box (`textarea.field`): a lifted ground, a rule, rounded corners.
pub fn frame_look(ui: &Ui) -> Look {
    Look {
        ground: Some(solid(ui.theme.lift)),
        border: Some((1.0, ui.theme.rule)),
        corners: Corners::orca(radius::CONTROL),
        outline: None,
        ..Look::default()
    }
}

#[cfg(test)]
mod tests {
    use orca_ui::text::Fonts;

    use super::break_lines;

    fn fonts() -> Fonts {
        Fonts::new().expect("the fonts are in the program")
    }

    #[test]
    fn hard_breaks_make_lines_and_an_empty_text_has_one() {
        let f = fonts();
        assert_eq!(break_lines(&f, "", 300.0), [(0, 0)]);
        assert_eq!(break_lines(&f, "a\nb", 300.0), [(0, 1), (2, 3)]);
        assert_eq!(break_lines(&f, "a\n", 300.0), [(0, 1), (2, 2)]);
    }

    #[test]
    fn a_line_breaks_at_a_space_when_it_is_too_wide() {
        let f = fonts();
        let lines = break_lines(&f, "one two three four five six seven eight", 100.0);
        assert!(lines.len() > 1);
        for (start, end) in &lines {
            assert!(start <= end);
        }
        // Every word is somewhere.
        let text = "one two three four five six seven eight";
        let joined: Vec<&str> = lines.iter().map(|(s, e)| &text[*s..*e]).collect();
        assert_eq!(joined.join(" "), text);
    }

    #[test]
    fn a_word_wider_than_the_box_breaks_inside_itself() {
        let f = fonts();
        let word = "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww";
        let lines = break_lines(&f, word, 60.0);
        assert!(lines.len() > 1);
        let total: usize = lines.iter().map(|(s, e)| e - s).sum();
        assert_eq!(total, word.len());
    }
}

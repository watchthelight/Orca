// <wtl> project: orca | file: crates/interface/src/selectable.rs | author: watchthelight </wtl>
//! Text that can be selected and copied but not changed (`user-select: text`): the address
//! under the phone's code (pod/WebControl.svelte, `.wc__link`). It is broken into lines of
//! whole characters wherever the room ends (`word-break: break-all`), drawn in a face where
//! every character is as wide, and takes the pointer as a field does: a press puts the caret,
//! a drag selects, a double press takes a word and a triple press all of it. Ctrl+C and
//! Ctrl+Insert copy what is selected and Ctrl+A selects it all. The selection shows while the
//! text has the focus, in the colour a field's has.

use orca_ui::anim::Key;
use orca_ui::sk;
use orca_ui::text::{Shaped, Style as TextStyle};
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::window::{Command, Event, Frame};
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::controls::Ui;

/// A field's selection colour (field.rs, `SELECTION`).
const SELECTION: sk::Color4f = sk::Color4f::new(0.2, 0.565, 1.0, 0.55);

/// The text, the selection in it, and how it was laid out the last time it was drawn.
#[derive(Clone, Debug, Default)]
pub struct Selectable {
    text: String,
    /// The edges of the characters, as counts of characters from the start.
    caret: usize,
    anchor: usize,
    /// How many characters a line holds and how wide and how tall one is, from the last frame.
    per_line: usize,
    advance: f32,
    line: f32,
}

impl Selectable {
    /// Gives it its text. The selection is cleared when the text is another.
    pub fn set(&mut self, text: &str) {
        if self.text != text {
            self.text = text.to_owned();
            self.caret = 0;
            self.anchor = 0;
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn count(&self) -> usize {
        self.text.chars().count()
    }

    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// The part of the text between two character edges.
    fn part(&self, from: usize, to: usize) -> String {
        self.text.chars().skip(from).take(to - from).collect()
    }

    /// The character edge under a point given from the text's top left.
    fn pick(&self, at: sk::Point) -> usize {
        if self.per_line == 0 || self.advance <= 0.0 || self.line <= 0.0 {
            return 0;
        }
        let lines = self.count().div_ceil(self.per_line).max(1);
        let line = ((at.y / self.line).floor().max(0.0) as usize).min(lines - 1);
        let from = line * self.per_line;
        let on = (self.count() - from).min(self.per_line);
        let column = ((at.x / self.advance).round().max(0.0) as usize).min(on);
        from + column
    }

    /// Takes an event if it is the text's own. Whether it was.
    pub fn event(&mut self, key: Key, event: &Event, frame: &mut Frame) -> bool {
        match event {
            Event::Press { key: k, at, clicks } if *k == key => {
                let edge = self.pick(*at);
                match clicks {
                    2 => {
                        let chars: Vec<char> = self.text.chars().collect();
                        let word = |c: &char| c.is_alphanumeric();
                        let mut from = edge.min(chars.len());
                        while from > 0 && word(&chars[from - 1]) {
                            from -= 1;
                        }
                        let mut to = edge.min(chars.len());
                        while to < chars.len() && word(&chars[to]) {
                            to += 1;
                        }
                        self.anchor = from;
                        self.caret = to;
                    }
                    3 => {
                        self.anchor = 0;
                        self.caret = self.count();
                    }
                    _ => {
                        self.caret = edge;
                        if !frame.shift {
                            self.anchor = edge;
                        }
                    }
                }
                true
            }
            Event::Drag { key: k, at } if *k == key => {
                self.caret = self.pick(*at);
                true
            }
            Event::Key { key: Pressed::Character(c), mods, .. }
                if frame.focused == Some(key) && mods.ctrl && !mods.alt =>
            {
                match c.to_ascii_lowercase().as_str() {
                    "a" => {
                        self.anchor = 0;
                        self.caret = self.count();
                        true
                    }
                    "c" => {
                        self.copy(frame);
                        true
                    }
                    _ => false,
                }
            }
            Event::Key { key: Pressed::Named(NamedKey::Insert), mods, .. }
                if frame.focused == Some(key) && mods.ctrl =>
            {
                self.copy(frame);
                true
            }
            _ => false,
        }
    }

    fn copy(&self, frame: &mut Frame) {
        let (from, to) = self.range();
        if from != to {
            frame.command(Command::Copy(self.part(from, to)));
        }
    }

    /// The text as a box: lines of `style` (a face of equal advances) no wider than `room`,
    /// with the selection behind them while `key` has the focus.
    pub fn node(
        &mut self,
        ui: &Ui,
        key: Key,
        name: &'static str,
        style: TextStyle,
        room: f32,
    ) -> Node {
        self.advance = ui.fonts.shape("0", &style).width.max(1.0);
        self.per_line = (((room + 1.0 / 128.0) / self.advance).floor() as usize).max(1);
        self.line = style.line;
        let focused = ui.frame.focused == Some(key);
        let (from, to) = self.range();
        let chars: Vec<char> = self.text.chars().collect();
        let mut lines: Vec<(Shaped, Option<(f32, f32)>)> = Vec::new();
        for (at, piece) in chars.chunks(self.per_line).enumerate() {
            let (start, end) = (at * self.per_line, at * self.per_line + piece.len());
            let shown: String = piece.iter().collect();
            let picked = (focused && from != to && from < end && to > start).then(|| {
                let a = from.max(start) - start;
                let b = to.min(end) - start;
                (a as f32 * self.advance, b as f32 * self.advance)
            });
            lines.push((ui.fonts.shape(&shown, &style), picked));
        }
        let (fg, height, line) = (ui.theme.fg_soft, lines.len() as f32 * style.line, style.line);
        let drawn = Node::drawing(
            room,
            height,
            Box::new(move |canvas, rect| {
                for (index, (shaped, picked)) in lines.iter().enumerate() {
                    let y = rect.top + index as f32 * line;
                    if let Some((a, b)) = picked {
                        let paint = sk::Paint::new(SELECTION, None);
                        canvas.draw_rect(
                            sk::Rect::new(rect.left + a, y, rect.left + b, y + line),
                            &paint,
                        );
                    }
                    shaped.draw(canvas, rect.left, shaped.baseline(y, line), fg);
                }
            }),
        );
        Node::new(Style {
            size: Size { width: length(room), height: length(height) },
            flex_shrink: 0.0,
            ..Style::default()
        })
        .name(name)
        .key(key)
        .editable(self.text.clone())
        .child(drawn)
    }
}

#[cfg(test)]
mod tests {
    use super::Selectable;

    fn laid(text: &str) -> Selectable {
        let mut s = Selectable::default();
        s.set(text);
        s.per_line = 4;
        s.advance = 10.0;
        s.line = 16.0;
        s
    }

    #[test]
    fn a_point_is_the_nearest_edge_of_a_character_on_its_line() {
        let s = laid("abcdefghij");
        assert_eq!(s.pick(orca_ui::sk::Point::new(0.0, 2.0)), 0);
        assert_eq!(s.pick(orca_ui::sk::Point::new(14.0, 2.0)), 1);
        assert_eq!(s.pick(orca_ui::sk::Point::new(26.0, 2.0)), 3);
        // The second line starts at the fifth character; the last holds two.
        assert_eq!(s.pick(orca_ui::sk::Point::new(0.0, 20.0)), 4);
        assert_eq!(s.pick(orca_ui::sk::Point::new(500.0, 40.0)), 10);
        assert_eq!(s.pick(orca_ui::sk::Point::new(500.0, 900.0)), 10);
    }

    #[test]
    fn what_is_selected_is_what_is_copied_whatever_way_it_was_dragged() {
        let mut s = laid("http://a/#t");
        s.anchor = 7;
        s.caret = 2;
        assert_eq!(s.range(), (2, 7));
        assert_eq!(s.part(2, 7), "tp://");
        s.set("http://a/#t");
        assert_eq!(s.range(), (2, 7), "the same text keeps its selection");
        s.set("other");
        assert_eq!(s.range(), (0, 0), "another text clears it");
    }
}

// <wtl> project: orca | file: crates/interface/src/longtext.rs | author: watchthelight </wtl>
//! A long plain text in a box that scrolls (`pre.settings__licenses`: the small mono style,
//! `white-space: pre-wrap`, `overflow-wrap: anywhere`, the soft color). The license file has
//! thousands of lines, so nothing here lays a line out until it is painted: the text is broken
//! into lines once for a width (strings only), the box is as tall as all of them, and each
//! line is shaped the first time it is in view and kept.

use std::cell::RefCell;
use std::rc::Rc;

use orca_ui::sk;
use orca_ui::text::{Fonts, Shaped, Style as TextStyle};
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

use crate::theme::text;

/// The style of the text: `--text-meta` in the mono face.
pub fn style() -> TextStyle {
    TextStyle::new(orca_ui::text::Face::Mono, 400.0, text::META.size, text::META.line)
}

/// How many characters of the mono face fit in `width` pixels.
fn columns(fonts: &Fonts, width: f32) -> usize {
    let one = fonts.shape("0", &style()).width;
    if one <= 0.0 { 80 } else { ((width / one) + 1.0 / 64.0).floor().max(1.0) as usize }
}

/// Breaks `source` into the lines a `pre-wrap` box of `cols` characters shows: at every line
/// break, at the last space that fits, and anywhere else when a word is longer than the line.
/// The spaces a break falls on hang off the end of the line and are not shown.
pub fn wrap_lines(source: &str, cols: usize) -> Vec<String> {
    let cols = cols.max(1);
    let mut lines = Vec::new();
    let source = source.replace("\r\n", "\n");
    // A last line break ends the last line and does not start another.
    let source = source.strip_suffix('\n').unwrap_or(&source);
    for line in source.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= cols {
            lines.push(line.to_owned());
            continue;
        }
        let mut at = 0;
        while chars.len() - at > cols {
            // The last space of the first cols + 1 characters: the one after the last character
            // that fits may hang.
            let span = &chars[at..at + cols + 1];
            let space = span.iter().rposition(|c| *c == ' ').filter(|k| *k > 0);
            match space {
                Some(k) => {
                    lines.push(chars[at..at + k].iter().collect());
                    at += k + 1;
                    while chars.get(at) == Some(&' ') && chars.len() - at > cols {
                        at += 1;
                    }
                }
                None => {
                    lines.push(chars[at..at + cols].iter().collect());
                    at += cols;
                }
            }
        }
        lines.push(chars[at..].iter().collect());
    }
    lines
}

/// What is shared between the box and its painting.
struct Shared {
    fonts: Fonts,
    lines: Vec<String>,
    shaped: RefCell<Vec<Option<Shaped>>>,
}

/// A text kept with the lines it was last broken into.
#[derive(Default)]
pub struct LongText {
    source: String,
    /// The width the lines are for, in 1/64 pixels.
    width: u32,
    shared: Option<Rc<Shared>>,
}

impl std::fmt::Debug for LongText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LongText").field("bytes", &self.source.len()).finish_non_exhaustive()
    }
}

impl LongText {
    pub fn new(source: impl Into<String>) -> Self {
        Self { source: source.into(), ..Self::default() }
    }

    pub fn text(&self) -> &str {
        &self.source
    }

    /// The box: `width` wide, as tall as every line, drawing what is in view.
    pub fn node(&mut self, width: f32, colour: sk::Color4f) -> Node {
        let key = (width * 64.0).round() as u32;
        if (self.shared.is_none() || self.width != key)
            && let Ok(fonts) = Fonts::new()
        {
            let lines = wrap_lines(&self.source, columns(&fonts, width));
            let shaped = RefCell::new(vec![None; lines.len()]);
            self.shared = Some(Rc::new(Shared { fonts, lines, shaped }));
            self.width = key;
        }
        let Some(shared) = self.shared.clone() else {
            return Node::new(Style::default()).name("long-text");
        };
        let line = text::META.line;
        let height = shared.lines.len() as f32 * line;
        let mut node = Node::drawing(
            0.0,
            height,
            Box::new(move |canvas, rect| {
                let Some(view) = canvas.local_clip_bounds() else { return };
                let first = ((view.top - rect.top) / line).floor().max(0.0) as usize;
                let last = (((view.bottom - rect.top) / line).ceil().max(0.0) as usize)
                    .min(shared.lines.len());
                for at in first..last {
                    let mut kept = shared.shaped.borrow_mut();
                    let shaped = kept[at]
                        .get_or_insert_with(|| shared.fonts.shape(&shared.lines[at], &style()));
                    let top = rect.top + at as f32 * line;
                    shaped.draw(canvas, rect.left, shaped.baseline(top, line), colour);
                }
            }),
        )
        .name("long-text");
        node.style.size.width = length(width);
        node
    }
}

#[cfg(test)]
mod tests {
    use super::wrap_lines;

    #[test]
    fn short_lines_and_blank_lines_stay_as_they_are() {
        assert_eq!(wrap_lines("one\n\ntwo", 10), ["one", "", "two"]);
    }

    #[test]
    fn a_long_line_breaks_at_the_last_space_that_fits() {
        assert_eq!(wrap_lines("aaa bbb ccc ddd", 8), ["aaa bbb", "ccc ddd"]);
    }

    #[test]
    fn a_word_longer_than_the_line_breaks_anywhere() {
        assert_eq!(wrap_lines("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn the_space_after_the_last_character_that_fits_hangs() {
        assert_eq!(wrap_lines("abcd efgh", 4), ["abcd", "efgh"]);
    }

    #[test]
    fn a_last_line_break_does_not_start_a_line() {
        assert_eq!(wrap_lines("a\nb\n", 10), ["a", "b"]);
        assert_eq!(wrap_lines("a\n\n", 10), ["a", ""]);
    }

    #[test]
    fn indentation_is_kept() {
        assert_eq!(wrap_lines("  indented", 20), ["  indented"]);
    }

    #[test]
    fn windows_line_ends_are_one_break() {
        assert_eq!(wrap_lines("a\r\nb", 5), ["a", "b"]);
    }
}

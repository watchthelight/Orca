// <wtl> project: orca | file: crates/interface/src/field.rs | author: watchthelight </wtl>
//! A line of text to type into (`.field`): 44 pixels high, the text 12 in from the border,
//! a caret that blinks every half second and starts again at each change, a selection, the
//! words an input method is composing underlined in place, and the clipboard.

use std::time::{Duration, Instant};

use orca_ui::anim::Key;
use orca_ui::clip;
use orca_ui::sk;
use orca_ui::text::{Fonts, Shaped, Style as TextStyle};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};
use orca_ui::window::{Command, Compose, Event, Frame, Mods};
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::controls::Ui;
use crate::theme::{radius, space, text};

/// Chromium's caret: on for half a second, off for half a second.
const BLINK: Duration = Duration::from_millis(500);
/// The selection of a focused field. Chromium's own colour on Windows, before measurement on
/// this machine.
const SELECTION: sk::Color4f = sk::Color4f::new(0.2, 0.565, 1.0, 0.55);

/// What a field holds and where its caret is.
#[derive(Clone, Debug)]
pub struct Field {
    pub text: String,
    /// The caret, in bytes, on a character's edge.
    caret: usize,
    /// The other end of the selection; equal to the caret when nothing is selected.
    anchor: usize,
    /// The input method's word, not yet part of the text, and its own caret.
    compose: Option<(String, Option<(usize, usize)>)>,
    /// How far the text is moved left so the caret stays in view.
    scroll: f32,
    /// When the caret last showed again.
    blink: Instant,
    /// The field's width inside its padding, from the last frame.
    room: f32,
    /// The padding to the left of the text, from the last frame.
    left: f32,
}

/// How a field is shaped where it is not the plain `.field`.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub height: f32,
    /// The padding left of the text.
    pub left: f32,
    /// The width the text has, where the column is known; else a column of 320.
    pub room: Option<f32>,
}

impl Default for Shape {
    fn default() -> Self {
        Self { height: 44.0, left: space::S3, room: None }
    }
}

/// What a field did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The event was the field's.
    pub taken: bool,
    /// The text changed.
    pub changed: bool,
    /// Enter was pressed in it: the form it is in goes.
    pub submit: bool,
}

impl Default for Field {
    fn default() -> Self {
        Self::new("")
    }
}

impl Field {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            caret: end,
            anchor: end,
            compose: None,
            scroll: 0.0,
            blink: Instant::now(),
            room: 0.0,
            left: space::S3,
        }
    }

    /// Puts the caret in the on half of its blink for a long while, as a still picture taken
    /// at such a moment.
    pub fn caret_on(&mut self) {
        self.blink = Instant::now() + Duration::from_secs(3600);
    }

    /// Puts the caret in the off half of its blink, as a still picture taken at such a moment.
    pub fn caret_off(&mut self) {
        self.blink = Instant::now().checked_sub(BLINK).unwrap_or_else(Instant::now);
    }

    fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    fn prev(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn next(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    /// The start of the word before `at`, as Ctrl+Left goes.
    fn word_back(&self, at: usize) -> usize {
        let before = &self.text[..at];
        let trimmed = before.trim_end_matches(|c: char| !c.is_alphanumeric());
        trimmed.rfind(|c: char| !c.is_alphanumeric()).map_or(0, |i| i + 1)
    }

    /// The start of the next word after `at`, as Ctrl+Right goes on Windows.
    fn word_on(&self, at: usize) -> usize {
        let after = &self.text[at..];
        let word = after.find(|c: char| !c.is_alphanumeric()).unwrap_or(after.len());
        let gap = after[word..].find(char::is_alphanumeric).unwrap_or(after.len() - word);
        at + word + gap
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

    /// The byte edge nearest a point `x` pixels into the text.
    fn edge_at(&self, fonts: &Fonts, style: &TextStyle, x: f32) -> usize {
        let mut best = (0, f32::INFINITY);
        let mut edges: Vec<usize> = self.text.char_indices().map(|(i, _)| i).collect();
        edges.push(self.text.len());
        for edge in edges {
            let width = fonts.shape(&self.text[..edge], style).width;
            let distance = (width - x).abs();
            if distance < best.1 {
                best = (edge, distance);
            }
        }
        best.0
    }

    /// Takes an event if it is this field's: typing, keys, presses on it and an input
    /// method's words. `readonly` lets the caret move and the text be copied, nothing more.
    pub fn event(&mut self, key: Key, event: &Event, frame: &mut Frame, readonly: bool) -> Outcome {
        let fonts = frame.fonts;
        let style = text::BODY;
        let mut out = Outcome::default();
        match event {
            Event::Press { key: k, at, clicks } if *k == key => {
                out.taken = true;
                let x = at.x - 1.0 - self.left + self.scroll;
                let edge = self.edge_at(fonts, &style, x);
                match clicks {
                    2 => {
                        let from = self.word_back(self.next(edge).min(self.text.len()));
                        let to = self.text[edge..]
                            .find(|c: char| !c.is_alphanumeric())
                            .map_or(self.text.len(), |i| edge + i);
                        self.anchor = from.min(edge);
                        self.caret = to;
                    }
                    3 => {
                        self.anchor = 0;
                        self.caret = self.text.len();
                    }
                    _ => self.go(edge, frame.shift),
                }
            }
            Event::Drag { key: k, at } if *k == key => {
                out.taken = true;
                let x = at.x - 1.0 - self.left + self.scroll;
                self.caret = self.edge_at(fonts, &style, x);
            }
            Event::Compose(compose) if frame.focused == Some(key) => {
                out.taken = true;
                match compose {
                    Compose::Preedit(word, cursor) => {
                        self.compose =
                            (!word.is_empty() && !readonly).then(|| (word.clone(), *cursor));
                    }
                    Compose::Commit(word) => {
                        self.compose = None;
                        if !readonly {
                            self.replace(word);
                            out.changed = true;
                        }
                    }
                }
            }
            Event::Key { key: pressed, text, mods } if frame.focused == Some(key) => {
                out = self.key(pressed, text.as_deref(), *mods, readonly, frame);
            }
            _ => {}
        }
        if out.taken {
            self.blink = Instant::now();
        }
        out
    }

    fn key(
        &mut self,
        pressed: &Pressed,
        typed: Option<&str>,
        mods: Mods,
        readonly: bool,
        frame: &mut Frame,
    ) -> Outcome {
        let mut out = Outcome { taken: true, ..Outcome::default() };
        let shift = mods.shift;
        let (from, to) = self.selection();
        match pressed {
            Pressed::Named(NamedKey::Enter) => {
                out.submit = true;
            }
            Pressed::Named(NamedKey::ArrowLeft) => {
                let at = if mods.ctrl {
                    self.word_back(self.caret)
                } else if from != to && !shift {
                    from
                } else {
                    self.prev(self.caret)
                };
                self.go(at, shift);
            }
            Pressed::Named(NamedKey::ArrowRight) => {
                let at = if mods.ctrl {
                    self.word_on(self.caret)
                } else if from != to && !shift {
                    to
                } else {
                    self.next(self.caret)
                };
                self.go(at, shift);
            }
            Pressed::Named(NamedKey::Home | NamedKey::ArrowUp) => self.go(0, shift),
            Pressed::Named(NamedKey::End | NamedKey::ArrowDown) => self.go(self.text.len(), shift),
            Pressed::Named(NamedKey::Backspace) if !readonly => {
                if from == to {
                    self.anchor =
                        if mods.ctrl { self.word_back(self.caret) } else { self.prev(self.caret) };
                }
                self.replace("");
                out.changed = true;
            }
            Pressed::Named(NamedKey::Delete) if !readonly => {
                if from == to {
                    self.anchor =
                        if mods.ctrl { self.word_on(self.caret) } else { self.next(self.caret) };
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
                        frame.command(Command::Copy(self.text[from..to].to_string()))
                    }
                    "x" if from != to && !readonly => {
                        frame.command(Command::Copy(self.text[from..to].to_string()));
                        self.replace("");
                        out.changed = true;
                    }
                    "v" if !readonly => {
                        if let Some(pasted) = clip::take() {
                            // A field is one line: line breaks become spaces, as the browser does.
                            let line: String = pasted
                                .chars()
                                .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                                .collect();
                            let line = line.trim_end_matches(' ');
                            self.replace(line);
                            out.changed = true;
                        }
                    }
                    _ => out.taken = false,
                }
            }
            _ => match typed {
                Some(typed)
                    if !readonly && !mods.ctrl && typed.chars().all(|c| !c.is_control()) =>
                {
                    self.replace(typed);
                    out.changed = true;
                }
                _ => out.taken = false,
            },
        }
        out
    }

    /// The field as a box. `label` is its name for a screen reader; `placeholder` shows while
    /// it is empty.
    pub fn node(
        &mut self,
        ui: &mut Ui,
        key: Key,
        name: &'static str,
        label: &str,
        placeholder: &str,
    ) -> Node {
        self.node_shaped(ui, key, name, label, placeholder, Shape::default())
    }

    /// The same, of another height, with more room left of the text, or in a wider column.
    pub fn node_shaped(
        &mut self,
        ui: &mut Ui,
        key: Key,
        name: &'static str,
        label: &str,
        placeholder: &str,
        shape: Shape,
    ) -> Node {
        let theme = ui.theme;
        let fonts = ui.fonts;
        let style = text::BODY;
        let focused = ui.frame.focused == Some(key);
        let state = ui.state(key);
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
        let width_to = |at: usize| fonts.shape(&shown[..at], &style).width;
        let caret_x = width_to(caret_at);
        // Keeps the caret in view, as an input scrolls its text.
        let room = self.room;
        if room > 0.0 {
            if caret_x - self.scroll > room - 1.0 {
                self.scroll = caret_x - room + 1.0;
            } else if caret_x < self.scroll {
                self.scroll = caret_x;
            }
        }
        let full = fonts.shape(&shown, &style);
        if full.width <= room {
            self.scroll = 0.0;
        }
        let selection = if self.compose.is_none() && focused {
            let (from, to) = self.selection();
            (from != to).then(|| (width_to(from), width_to(to)))
        } else {
            None
        };
        let underline = underline.map(|(a, b)| (width_to(a), width_to(b)));
        let showing_caret = focused
            && (Instant::now().duration_since(self.blink).as_millis() / BLINK.as_millis())
                .is_multiple_of(2);
        if focused {
            let since = Instant::now().duration_since(self.blink).as_millis() % BLINK.as_millis();
            let next = BLINK.as_millis() - since;
            ui.frame.command(Command::WakeAt(Instant::now() + Duration::from_millis(next as u64)));
        }
        let placeholder = (shown.is_empty()).then(|| fonts.shape(placeholder, &style));
        let (fg, soft) = (theme.fg, theme.fg_soft);
        let scroll = self.scroll;
        let line = style.line;
        let drawn: Shaped = full;
        let mut inner = Node::drawing(
            0.0,
            line,
            Box::new(move |canvas, rect| {
                canvas.save();
                // The text is cut at the padding's edge, as an input clips its own text.
                canvas.clip_rect(
                    sk::Rect::new(rect.left, rect.top - 12.0, rect.right, rect.bottom + 12.0),
                    None,
                    true,
                );
                let x = rect.left - scroll;
                if let Some((a, b)) = selection {
                    let paint = sk::Paint::new(SELECTION, None);
                    canvas.draw_rect(sk::Rect::new(x + a, rect.top, x + b, rect.bottom), &paint);
                }
                match &placeholder {
                    Some(words) => {
                        words.draw(canvas, rect.left, words.baseline(rect.top, line), soft)
                    }
                    None => drawn.draw(canvas, x, drawn.baseline(rect.top, line), fg),
                }
                if let Some((a, b)) = underline {
                    let mut paint = sk::Paint::new(fg, None);
                    paint.set_anti_alias(false);
                    let y = (rect.bottom - 1.0).floor();
                    canvas.draw_rect(sk::Rect::new(x + a, y, x + b, y + 1.0), &paint);
                }
                if showing_caret {
                    let paint = sk::Paint::new(fg, None);
                    let cx = (x + caret_x).round();
                    canvas.draw_rect(sk::Rect::new(cx, rect.top, cx + 1.0, rect.bottom), &paint);
                }
                canvas.restore();
            }),
        )
        .name("field-text");
        inner.style.size.width = percent(1.0);
        if focused {
            ui.frame.command(Command::TypingAt(sk::Rect::from_xywh(
                caret_x - scroll,
                0.0,
                1.0,
                line,
            )));
        }
        // The room the text has: the field is as wide as its column, less border and padding.
        self.left = shape.left;
        self.room = shape.room.unwrap_or((ui.frame.size.0).min(320.0) - 2.0 - 2.0 * space::S3);
        Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            size: Size { width: percent(1.0), height: length(shape.height) },
            padding: Rect {
                left: length(shape.left),
                right: length(space::S3),
                top: zero(),
                bottom: zero(),
            },
            border: Rect::length(1.0),
            ..Style::default()
        })
        .name(name)
        .key(key)
        .editable(self.text.clone())
        .access(accesskit::Role::TextInput, label)
        .look(Look {
            ground: Some(solid(theme.lift)),
            border: Some((1.0, theme.rule)),
            corners: Corners::orca(radius::CONTROL),
            // `.field:focus-visible` draws its outline over the border: one pixel in.
            outline: ui.focus_ring(state).map(|(w, _, c)| (w, -1.0, c)),
            ..Look::default()
        })
        .child(inner)
    }
}

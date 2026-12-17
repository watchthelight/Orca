// <wtl> project: orca | file: crates/interface/src/screens/pod/phone.rs | author: watchthelight </wtl>
//! The phone's panel (pod/WebControl.svelte): the two ways to connect with what each costs under
//! it, and, once Web Control runs, the code a phone scans with its address under it and the
//! button that stops it.
//!
//! The faces take each other's place in one cell, crossing over the time of a change of state
//! (`transition:body`). Until the shell has said whether it runs, the panel shows neither.

use accesskit::Role;
use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use super::panel::{head, scrolling, shape};
use crate::controls::Ui;
use crate::qr::Qr;
use crate::theme::{space, text};
use crate::transition::Effect;
use crate::widgets::{Button, Kind, button, note};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("phone.back");
    pub const LOCAL: Key = key("phone.local");
    pub const ANY: Key = key("phone.any");
    pub const STOP: Key = key("phone.stop");
}

pub const TITLE: &str = "Control from a phone";
const CLOSE: &str = "Close";
const LOCAL_START: &str = "Same Wi-Fi";
const ANY_START: &str = "Any network";
const LOCAL_HINT: &str = "The phone must be on the same Wi-Fi as this computer. Nothing leaves your network. If Windows asks about the network, allow it.";
const ANY_HINT: &str = "Works on any network. While it's on, commands and searches go through Orca's relay. Audio doesn't.";
pub const STARTING: &str = "Starting\u{2026}";
const STOP: &str = "Stop";
const ADDRESS: &str = "Address for the phone's browser";

/// The line under the choices when Web Control did not start (strings/pod.ts, `failed`).
pub fn failed(why: &str) -> String {
    format!("Web Control didn't start ({why}). Try again, or use the other option.")
}

/// What the panel shows once the shell has answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    /// The two ways to connect. `busy` while one is starting, `error` when one did not.
    Choose { busy: bool, error: Option<String> },
    /// Web Control runs: the code of this address, and the address.
    Open { url: String },
}

impl Face {
    /// Which face it is, for the faces to cross by.
    pub fn id(&self) -> u64 {
        match self {
            Face::Choose { .. } => 0,
            Face::Open { .. } => 1,
        }
    }
}

/// The widest the body of the panel goes (`.wc__body`, `max-width`).
const BODY_MAX: f32 = 420.0;
/// The side of the code's box and the address under it (`.wc__qr`, `.wc__link`).
const CODE_MAX: f32 = 240.0;

/// The panel. `faces` are the ones on show with how far each is there, 0 to 1, oldest first
/// (none while it is not known whether Web Control runs); `room` is the width of the column.
pub fn phone(ui: &mut Ui, faces: &[(Face, f32)], room: f32) -> Node {
    let head = head(ui, keys::BACK, CLOSE, TITLE, Vec::new());
    let last = faces.len().saturating_sub(1);
    let mut bodies = Vec::new();
    for (at, (face, t)) in faces.iter().enumerate() {
        let mut body = body(ui, face, room);
        body = Effect::fade(*t).apply(body);
        if at != last {
            body.item.inert = true;
        }
        bodies.push(body);
    }
    // Both faces in one cell: while they cross, neither pushes the other.
    let cell = Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![minmax(zero(), fr(1.0))],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name("phone-bodies")
    .children(bodies.into_iter().map(|mut body| {
        body.style.grid_row = line(1);
        body.style.grid_column = line(1);
        body
    }));
    shape("phone", vec![auto(), minmax(zero(), fr(1.0))], vec![head, cell])
}

/// `.wc__body`: a column 16 apart, as wide as 420 and the room, scrolling when it is taller.
fn body(ui: &mut Ui, face: &Face, room: f32) -> Node {
    let theme = ui.theme;
    // The padding at the right is 8; the rows are as wide as what is left.
    let inner = room.min(BODY_MAX) - space::S2;
    let rows = match face {
        Face::Choose { busy, error } => {
            let choice = |ui: &mut Ui, key, name, label, hint| {
                let mut start =
                    button(ui, Button::new(key, name, Kind::Line, label).disabled(*busy));
                start.style.align_self = Some(AlignSelf::START);
                Node::new(Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    gap: Size { width: zero(), height: length(space::S2) },
                    flex_shrink: 0.0,
                    ..Style::default()
                })
                .name("phone-choice")
                .children([start, note(ui, hint)])
            };
            let mut rows = vec![
                choice(ui, keys::LOCAL, "phone-local", LOCAL_START, LOCAL_HINT),
                choice(ui, keys::ANY, "phone-any", ANY_START, ANY_HINT),
            ];
            // The line is in the page all the time, and only takes a place when it has words.
            let said = if *busy { Some(STARTING.to_owned()) } else { error.clone() };
            if let Some(said) = said.filter(|said| !said.is_empty()) {
                rows.push(
                    Node::paragraph(said, text::BODY, theme.fg, Align::Start).name("phone-line"),
                );
            }
            rows
        }
        Face::Open { url } => {
            let wide = inner.min(CODE_MAX);
            let side = wide - 2.0 * space::S3;
            let qr = Qr::new(url);
            let code = Node::new(Style {
                size: Size { width: length(wide), height: auto() },
                padding: Rect::length(space::S3),
                flex_shrink: 0.0,
                align_self: Some(AlignSelf::START),
                ..Style::default()
            })
            .name("phone-qr")
            .look(Look {
                ground: Some(solid(sk::Color4f::new(1.0, 1.0, 1.0, 1.0))),
                corners: Corners::Round(space::S3),
                ..Look::default()
            })
            .child(Node::drawing(
                side,
                side,
                Box::new(move |canvas, rect| paint(canvas, rect, &qr)),
            ));
            vec![code, address(ui, url, wide), {
                let mut stop = button(ui, Button::new(keys::STOP, "phone-stop", Kind::Line, STOP));
                stop.style.align_self = Some(AlignSelf::START);
                stop
            }]
        }
    };
    scrolling(
        ui,
        Node::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            gap: Size { width: zero(), height: length(space::S4) },
            max_size: Size { width: length(BODY_MAX), height: auto() },
            padding: Rect {
                left: zero(),
                right: length(space::S2),
                top: length(space::S2),
                bottom: length(space::S4),
            },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("phone-body")
        .children(rows),
    )
}

/// `.wc__link`: the address in the instrument face, broken wherever it has to be
/// (`word-break: break-all`), no wider than the code above it.
fn address(ui: &Ui, url: &str, wide: f32) -> Node {
    let style = text::INSTRUMENT;
    // The face is monospaced: every character is as wide as the one the width is read from.
    let advance = ui.fonts.shape("0", &style).width.max(1.0);
    let per_line = ((wide + 1.0 / 128.0) / advance).floor().max(1.0) as usize;
    let chars: Vec<char> = url.chars().collect();
    let lines = chars.chunks(per_line).map(|piece| {
        let line: String = piece.iter().collect();
        Node::text(ui.fonts.shape(&line, &style), style.line, ui.theme.fg_soft)
    });
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        size: Size { width: length(wide), height: auto() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("phone-link")
    .access(Role::Code, ADDRESS)
    .children(lines)
}

/// The code as `createSvgTag` writes it: a view box of the modules at 6 units and 2 of margin,
/// scaled to the box, one path of a square for each dark module, filled black.
fn paint(canvas: &sk::Canvas, rect: sk::Rect, qr: &Option<Qr>) {
    let Some(qr) = qr else { return };
    let scale = rect.width() / qr.size();
    canvas.save();
    canvas.translate((rect.left, rect.top));
    canvas.scale((scale, scale));
    let mut path = sk::PathBuilder::new();
    for row in 0..qr.count() {
        for column in 0..qr.count() {
            if qr.is_dark(row, column) {
                let (x, y) = (
                    column as f32 * crate::qr::CELL + crate::qr::MARGIN,
                    row as f32 * crate::qr::CELL + crate::qr::MARGIN,
                );
                path.move_to((x, y));
                path.line_to((x + crate::qr::CELL, y));
                path.line_to((x + crate::qr::CELL, y + crate::qr::CELL));
                path.line_to((x, y + crate::qr::CELL));
                path.close();
            }
        }
    }
    let mut paint = sk::Paint::new(sk::Color4f::new(0.0, 0.0, 0.0, 1.0), None);
    paint.set_anti_alias(true);
    canvas.draw_path(&path.detach(), &paint);
    canvas.restore();
}

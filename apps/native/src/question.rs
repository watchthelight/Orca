// <wtl> project: orca | file: apps/native/src/question.rs | author: watchthelight </wtl>
//! A question the window asks and waits for (ui/Question.svelte): a title, a line, and two
//! buttons. The interface crate has no such dialog yet, so it is drawn here from the same
//! parts its reports use: a scrim, a panel, the heading and body styles, the two button kinds.

use orca_interface::controls::Ui;
use orca_interface::theme::{radius, space, text};
use orca_interface::widgets::{Button, Kind, button};
use orca_ui::anim::{Key, key};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, Shadow, rgba, solid};

use crate::words::Words;

pub mod keys {
    use super::{Key, key};
    pub const CONFIRM: Key = key("question.confirm");
    pub const CANCEL: Key = key("question.cancel");
}

/// The dialog in the top layer, over everything else.
pub fn question(ui: &mut Ui, words: &Words) -> Node {
    let theme = ui.theme;
    let mut rows = vec![Node::text(
        ui.fonts.shape(&words.title, &text::HEADING),
        text::HEADING.line,
        theme.fg,
    )];
    if !words.line.is_empty() {
        rows.push(Node::paragraph(words.line.clone(), text::BODY, theme.fg_soft, Align::Start));
    }
    let cancel = button(ui, Button::new(keys::CANCEL, "cancel", Kind::Line, words.cancel));
    let confirm = button(ui, Button::new(keys::CONFIRM, "confirm", Kind::Solid, &words.confirm));
    rows.push(
        Node::new(Style {
            display: Display::Flex,
            justify_content: JustifyContent::FLEX_END,
            gap: Size { width: length(space::S2), height: zero() },
            margin: Rect { top: length(space::S6 - space::S2), ..Rect::zero() },
            ..Style::default()
        })
        .name("question-actions")
        .children([cancel, confirm]),
    );
    let panel = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![fr(1.0)],
        gap: Size { width: zero(), height: length(space::S2) },
        size: Size { width: length(360.0), height: auto() },
        padding: Rect::length(space::S6),
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name("question")
    .access(accesskit::Role::AlertDialog, words.title.clone())
    .look(Look {
        ground: Some(solid(theme.panel)),
        border: Some((1.0, theme.rule_soft)),
        corners: Corners::orca(radius::PANEL),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        ..Look::default()
    })
    .children(rows);
    Node::new(Style {
        position: Position::Absolute,
        inset: Rect::length(0.0),
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        ..Style::default()
    })
    .name("question-backdrop")
    .top()
    .look(Look { ground: Some(solid(rgba(30, 22, 18, 0.3))), ..Look::default() })
    .child(panel)
}

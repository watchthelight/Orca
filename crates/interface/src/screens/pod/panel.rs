// <wtl> project: orca | file: crates/interface/src/screens/pod/panel.rs | author: watchthelight </wtl>
//! What the panels beside the stage share (pod/AddTracks.svelte, pod/SyncPanel.svelte,
//! pod/Chat.svelte): the head with the way back and the title, the column's size, the one
//! shape of a panel and the list that scrolls.

use orca_ui::anim::Key;
use orca_ui::icon::Icon;
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

use super::parts::{Tool, tool};
use super::{CONTROLS, PEOPLE};
use crate::controls::Ui;
use crate::theme::{space, text};

/// The room a panel has, from the window the Pod screen stands in under a title bar of
/// `bar` pixels: the width of the column beside the stage and its height. It is the queue's
/// own place (screens/Pod.svelte), worked out as `pod` works it out.
pub fn room(ui: &Ui, bar: f32) -> (f32, f32) {
    let (window_w, window_h) = ui.frame.size;
    let width = window_w.min(1280.0_f32.max(1.6 * window_h));
    let main_w = width - 2.0 * space::S6;
    let main_h = window_h - bar - PEOPLE - CONTROLS - space::S2 - space::S5;
    let first = (0.46 * main_w).min((main_h - 118.0).max(160.0));
    // The column: the main part, less the stage, the gap, the rule and its padding.
    (main_w - first - space::S8 - 1.0 - space::S5, main_h)
}

/// The panel head (`.add__head`, `.sync__head`, `.chat__head`): the way back hangs 4 pixels
/// into the margin, the title follows it.
pub fn head(ui: &mut Ui, back: Key, label: &str, title: &str, after: Vec<Node>) -> Node {
    let theme = ui.theme;
    let words = Node::text(ui.fonts.shape(title, &text::HEADING), text::HEADING.line, theme.fg);
    head_with(ui, back, label, words, after)
}

/// The same with a title that is cut with an ellipsis where it is too long (`.add__title`).
pub fn head_cut(ui: &mut Ui, back: Key, label: &str, title: &str, after: Vec<Node>) -> Node {
    let words = Node::ellipsis(title, ui.fonts, text::HEADING, ui.theme.fg);
    head_with(ui, back, label, words, after)
}

fn head_with(ui: &mut Ui, back: Key, label: &str, title: Node, after: Vec<Node>) -> Node {
    let mut row = vec![tool(ui, Tool::new(back, "back", Icon::ArrowLeft, label)), title];
    row.extend(after);
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S1), height: zero() },
        size: Size { width: auto(), height: length(40.0) },
        margin: Rect { left: length(-space::S1), ..Rect::zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("panel-head")
    .children(row)
}

/// A panel: a grid of one column and these rows, as tall as the place it stands in.
pub fn shape(
    name: &'static str,
    rows: Vec<GridTemplateComponent<String>>,
    parts: Vec<Node>,
) -> Node {
    Node::new(Style {
        display: Display::Grid,
        grid_template_rows: rows,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        size: Size { width: auto(), height: percent(1.0) },
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name(name)
    .children(parts)
}

/// A list that scrolls (`overflow-y: auto; scrollbar-width: thin`): at its top, with the bar
/// the browser draws when what it holds is taller than the list.
pub fn scrolling(ui: &Ui, node: Node) -> Node {
    node.scrolls(0.0).scrollbar(ui.theme.rule)
}

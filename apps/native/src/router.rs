// <wtl> project: orca | file: apps/native/src/router.rs | author: watchthelight </wtl>
//! How screens, pages, menus, dialogs and panels cross while the window runs: the pieces that
//! `orca_interface::lab::motion` puts together for one picture of a moment, put together here
//! for the moment the clock says. `transition.rs` of the interface crate holds every number
//! (`Crossing`, `ways`, `Effect`); this file only finds the boxes they act on.

use orca_interface::transition::Effect;
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

/// The box of this name, searched depth first.
pub fn find_mut<'n>(node: &'n mut Node, name: &str) -> Option<&'n mut Node> {
    if node.item.name == name {
        return Some(node);
    }
    node.children.iter_mut().find_map(|child| find_mut(child, name))
}

/// Replaces a box by what a change makes of it.
pub fn modify(node: &mut Node, change: impl FnOnce(Node) -> Node) {
    let taken = std::mem::take(node);
    *node = change(taken);
}

/// Puts a box in the one cell of a grid, over what is there.
fn one_cell(node: &mut Node) {
    node.style.grid_row = line(1);
    node.style.grid_column = line(1);
}

/// The middle of a screen, which softens while the screen crosses (`transition:soft|global`).
fn column(screen: &mut Node) -> Option<&mut Node> {
    match screen.item.name {
        "home" => find_mut(screen, "stack"),
        "middle" => screen.children.first_mut(),
        _ => find_mut(screen, "settings-page"),
    }
}

/// A screen as it crosses: its middle softens and the whole of it fades.
fn crossing(mut screen: Node, t: f32) -> Node {
    if let Some(middle) = column(&mut screen) {
        modify(middle, |n| Effect::soften(t).apply(n));
    }
    let mut screen = Effect::fade(t).apply(screen);
    one_cell(&mut screen);
    screen
}

/// Puts the screens that are crossing in the window's cell: the one that is there (`now`
/// is how far it has come, 0 to 1) and the ones leaving, oldest first, each with how much of
/// it is left. A screen that is leaving takes no pointer.
pub fn cross_screens(root: &mut Node, now: f32, leaving: Vec<(Node, f32)>) {
    let Some(cell) = find_mut(root, "screen") else { return };
    if leaving.is_empty() && now >= 1.0 {
        return;
    }
    cell.style.display = Display::Grid;
    if let Some(screen) = cell.children.first_mut() {
        modify(screen, |n| crossing(n, now));
    }
    for (index, (old, t)) in leaving.into_iter().enumerate() {
        let mut old = crossing(old, t);
        old.item.inert = true;
        cell.children.insert(index, old);
    }
}

/// The intro as a page turns: each part of the page that is there lands on the spring after the
/// delay of its place, and the page that was there slides back and fades.
pub fn cross_intro(screen: &mut Node, old: Option<Node>, way: f32, ms: f32, leaving: f32) {
    let Some(stage) = find_mut(screen, "stage") else { return };
    if let Some(page) = stage.children.first_mut() {
        for (index, part) in page.children.iter_mut().enumerate() {
            modify(part, |n| Effect::part_in(index as u32, way, ms).apply(n));
        }
        one_cell(page);
    }
    if let Some(old) = old {
        let mut old = Effect::page_out(leaving, way).apply(old);
        old.item.inert = true;
        one_cell(&mut old);
        stage.children.insert(0, old);
    }
}

/// The page of Settings as it crosses: the page that is there arrives and the ones leaving
/// are crossed out in the same place.
pub fn cross_pages(root: &mut Node, now: f32, leaving: Vec<(Node, f32)>) {
    let Some(column) = find_mut(root, "settings-column") else { return };
    if leaving.is_empty() && now >= 1.0 {
        return;
    }
    column.style.display = Display::Grid;
    if let Some(page) = column.children.first_mut() {
        modify(page, |n| Effect::cross(now).apply(n));
        one_cell(page);
    }
    for (index, (old, t)) in leaving.into_iter().enumerate() {
        let mut old = Effect::cross(t).apply(old);
        old.item.inert = true;
        one_cell(&mut old);
        column.children.insert(index, old);
    }
}

// <wtl> project: orca | file: crates/interface/src/lab/motion.rs | author: watchthelight </wtl>
//! A laboratory state as it stands part way through a movement, for pictures of single frames
//! (`still <state> out.png --enter <what> --at <ms>`), and the states of the sun dial's panel
//! (`dial`, `dial-playing`).
//!
//! Each movement is built as the screens build it live, from the same transition table
//! ([`crate::transition`]): the state asked for is the one the movement arrives at, `--from`
//! names the one it leaves where there is one, and the moment is `at_ms` after the movement
//! began.
//!
//!   screen          a screen arriving over `from` (opacity, and the middle softened)
//!   settings-page   a page of Settings over the one before (`from`), and the tab's ground
//!                   gliding, with the quick blur
//!   dial            the sun dial opening from its button; `dial-close` closing again
//!   menu            the player or guest menu opening (`home-menu` or `guest-menu`)
//!                   and `menu-close` closing
//!   dialog          a dialog opening over the screen (state `crash` or `logs`);
//!                   `dialog-close` closing
//!   panel           a panel arriving beside the stage in place of the queue (a state with a
//!                   panel, as `playing&panel=chat`); `panel-close` going back to the queue
//!   art             the cover arriving on the stage, over `art` of 400 ms

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::window::Frame;

use crate::controls::Ui;
use crate::dial::even_day;
use crate::screens::pod::luminous;
use crate::sky::sky_at;
use crate::sundial::{DialView, Opening, slot};
use crate::theme::Theme;
use crate::transition::{Effect, presence_at, ways};

/// A movement to draw part way through.
#[derive(Clone, Debug)]
pub struct Enter {
    pub what: String,
    /// The state it leaves, for a movement that goes from one thing to another.
    pub from: Option<String>,
    /// Milliseconds since it began.
    pub at_ms: f64,
}

/// What a laboratory picture is asked for besides the state.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub enter: Option<Enter>,
}

fn find_mut<'n>(node: &'n mut Node, name: &str) -> Option<&'n mut Node> {
    if node.item.name == name {
        return Some(node);
    }
    node.children.iter_mut().find_map(|child| find_mut(child, name))
}

fn modify(node: &mut Node, change: impl FnOnce(Node) -> Node) {
    let taken = std::mem::take(node);
    *node = change(taken);
}

/// The middle of a screen, which softens while the screen crosses (`transition:soft|global`).
fn column(screen: &mut Node) -> Option<&mut Node> {
    match screen.item.name {
        "home" => find_mut(screen, "stack"),
        "middle" => screen.children.first_mut(),
        _ => find_mut(screen, "settings-page"),
    }
}

/// Puts two boxes in one cell of a grid, the second over the first.
fn one_cell(node: &mut Node) {
    node.style.grid_row = line(1);
    node.style.grid_column = line(1);
}

/// The screen of a window: what is in the cell under the title bar.
fn screen_of(root: &mut Node) -> Option<&mut Node> {
    find_mut(root, "screen")?.children.first_mut()
}

pub(super) fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
    options: &Options,
) -> Option<Node> {
    let (base, dialed) = match state {
        "dial" => ("home", true),
        "dial-playing" => ("playing", true),
        // The sun was moved to midnight and the sky kept there: run with `--night 0`.
        "dial-moved" => ("home", true),
        other => (other, false),
    };
    let enter = options.enter.as_ref();
    let what = enter.map_or("", |e| e.what.as_str());
    let at = enter.map_or(0.0, |e| e.at_ms);
    // The settings tab's ground glides from where it was: set it there and let it start.
    if what == "settings-page" {
        let from = enter.and_then(|e| e.from.as_deref()).unwrap_or("settings");
        let index = |name: &str| -> f32 {
            name.strip_prefix("settings-").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0) as f32
        };
        let (from_at, to_at) = (index(from) * 38.0, index(base) * 38.0);
        let start = std::time::Instant::now();
        frame.tweens.set(crate::screens::settings::keys::GLIDE, from_at);
        frame.tweens.frame(start);
        frame.tweens.to(
            crate::screens::settings::keys::GLIDE,
            to_at,
            crate::motion::duration::MOVE as f32,
            crate::motion::curve::standard,
        );
        frame.tweens.frame(start + std::time::Duration::from_secs_f64(at / 1000.0));
    }
    let mut root = super::build_state(frame, fonts, base, elevation)?;
    let Some(enter) = enter else {
        if dialed {
            put_dial(&mut root, frame, fonts, elevation, 1.0, true, state == "dial-moved");
        }
        return Some(root);
    };
    match enter.what.as_str() {
        "dial" | "dial-close" => {
            let opening = enter.what == "dial";
            let p = Opening::after(opening, at);
            put_dial(&mut root, frame, fonts, elevation, p, opening, state == "dial-moved");
        }
        "screen" => {
            let arriving = presence_at(0.0, true, ways::SCREEN_IN, ways::SCREEN_OUT, at);
            let leaving = presence_at(1.0, false, ways::SCREEN_IN, ways::SCREEN_OUT, at);
            let old = match enter.from.as_deref() {
                Some(from) => {
                    let mut old_root = super::build_state(frame, fonts, from, elevation)?;
                    let screen = screen_of(&mut old_root).map(std::mem::take);
                    screen.map(|mut screen| {
                        if let Some(column) = column(&mut screen) {
                            modify(column, |n| Effect::soften(leaving).apply(n));
                        }
                        let mut screen = Effect::fade(leaving).apply(screen);
                        one_cell(&mut screen);
                        screen
                    })
                }
                None => None,
            };
            let cell = find_mut(&mut root, "screen")?;
            cell.style.display = Display::Grid;
            if let Some(screen) = cell.children.first_mut() {
                if let Some(column) = column(screen) {
                    modify(column, |n| Effect::soften(arriving).apply(n));
                }
                modify(screen, |n| Effect::fade(arriving).apply(n));
                one_cell(screen);
            }
            if let Some(old) = old {
                cell.children.insert(0, old);
            }
        }
        "settings-page" => {
            let from = enter.from.as_deref().unwrap_or("settings");
            let arriving = presence_at(0.0, true, ways::LABEL_IN, ways::LABEL_OUT, at);
            let leaving = presence_at(1.0, false, ways::LABEL_IN, ways::LABEL_OUT, at);
            let mut old_root = super::build_state(frame, fonts, from, elevation)?;
            let old = find_mut(&mut old_root, "settings-page").map(std::mem::take);
            let column = find_mut(&mut root, "settings-column")?;
            column.style.display = Display::Grid;
            if let Some(page) = column.children.first_mut() {
                modify(page, |n| Effect::cross(arriving).apply(n));
                one_cell(page);
            }
            if let Some(mut old) = old {
                old = Effect::cross(leaving).apply(old);
                one_cell(&mut old);
                column.children.insert(0, old);
            }
        }
        "menu" | "menu-close" => {
            let opening = enter.what == "menu";
            let t = presence_at(
                if opening { 0.0 } else { 1.0 },
                opening,
                ways::MENU_IN,
                ways::MENU_OUT,
                at,
            );
            let name = if state.starts_with("guest-menu") { "guest-menu" } else { "player-menu" };
            let menu = find_mut(&mut root, name)?;
            modify(menu, |n| Effect::grow(t).apply(n));
        }
        "dialog" | "dialog-close" => {
            let opening = enter.what == "dialog";
            let t = presence_at(
                if opening { 0.0 } else { 1.0 },
                opening,
                ways::DIALOG_IN,
                ways::DIALOG_OUT,
                at,
            );
            let dialog = root.children.last_mut()?;
            modify(dialog, |n| Effect::grow(t).apply(n));
        }
        "panel" | "panel-close" => {
            let opening = enter.what == "panel";
            let from = if opening { 0.0 } else { 1.0 };
            let panel_t = presence_at(from, opening, ways::SCREEN_IN, ways::SCREEN_OUT, at);
            let queue_t = presence_at(1.0 - from, !opening, ways::QUEUE_IN, ways::QUEUE_OUT, at);
            if let Some(panel) = find_mut(&mut root, "panel") {
                modify(panel, |n| Effect::fade(panel_t).apply(n));
            }
            if let Some(queue) = find_mut(&mut root, "queue-cell") {
                queue.item.look.opacity = queue_t;
                queue.item.inert = queue_t <= 0.0;
            }
        }
        "intro-page" => {
            // The page that leaves slides back and fades on the exit curve; each part of the
            // one that arrives lands on the spring, the first part first.
            let from = enter.from.as_deref().unwrap_or("intro");
            let way = 1.0;
            let leaving = presence_at(1.0, false, ways::PAGE_OUT, ways::PAGE_OUT, at);
            let mut old_root = super::build_state(frame, fonts, from, elevation)?;
            let old = find_mut(&mut old_root, "step").map(std::mem::take);
            let stage = find_mut(&mut root, "stage")?;
            if let Some(page) = stage.children.first_mut() {
                for (index, part) in page.children.iter_mut().enumerate() {
                    modify(part, |n| Effect::part_in(index as u32, way, at as f32).apply(n));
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
        "art" => {
            let t = presence_at(0.0, true, ways::ART_IN, ways::ART_OUT, at);
            if let Some(cover) = find_mut(&mut root, "cover") {
                modify(cover, |n| Effect::fade(t).apply(n));
            }
        }
        _ => {}
    }
    Some(root)
}

/// Puts the sun dial's panel, `p` open, in the title bar where the button was. A window with
/// a cover behind it is the luminous one: its panel is glass, the sky is hidden behind the
/// cover and the dial offers to show it.
fn put_dial<'a>(
    root: &mut Node,
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    elevation: f64,
    p: f32,
    open: bool,
    moved: bool,
) {
    let covered = root.children.iter().any(|child| child.item.name == "backdrop");
    let base = Theme::of(&sky_at(elevation));
    let theme = if covered { luminous(&base) } else { base };
    let mut ui = Ui { fonts, theme, frame };
    let Some(actions) = find_mut(root, "bar-actions") else { return };
    let Some(button) = actions.children.pop() else { return };
    let mut view = DialView::at_rest(even_day());
    view.p = p;
    view.open = open;
    if moved {
        // The sun stands at midnight, kept: the light is named for the hour, and the sun can
        // be given back.
        view.minutes = 0.0;
        view.light = view.named().into();
        view.back = Some(crate::sundial::words::BACK_TO_SUNRISE);
    }
    if covered {
        view.covered = true;
        view.light = crate::sundial::words::COVERED.into();
        view.toggle = Some(crate::sundial::words::SHOW);
    }
    actions.children.push(slot(&mut ui, Some(&view), button, if covered { 0.45 } else { 1.0 }));
}

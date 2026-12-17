// <wtl> project: orca | file: crates/interface/src/screens/pod/queue.rs | author: watchthelight </wtl>
//! The Pod queue (pod/Queue.svelte, pod/TrackRow.svelte): the track that plays, then what comes
//! after it, in order, with the sum and the tools under them.
//!
//! A row is carried by its grip: the rows beside it make room for it on the move curve, and
//! when it is let go every row travels from where it was drawn to its place (`lib/drag.ts`,
//! `lib/reflow.ts`).
//!
//! Not drawn yet: the row's buttons that show on pointing (move to top, remove, use it, paste a
//! link), the link field, scrolling a list that is taller than its place (and so the list moving
//! along under a carried row), and the question before the queue is cleared.

use std::cell::RefCell;

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, Shadow, solid};

use super::art::{Cover, framed};
use super::parts::{Tool, tool};
use super::standing::{others, queue_off};
use super::words;
use crate::controls::{Ui, mix};
use crate::pod::{Item, PodView};
use crate::theme::{radius, space, text};
use crate::transition::{Drawn, Reflow};
use crate::widgets::{Button, CLEAR, Kind, avatar, button};

/// The height of a row, which is the room a neighbour makes for a carried one.
pub const ROW: f32 = 56.0;

/// What a grip is called to a screen reader (`words.reorderHint`).
pub const REORDER: &str = "Drag to reorder";

/// A row in the hand (`pod/Queue.svelte`, `drag`): the gap it is over, counted in rows, and
/// how far it is drawn from its place, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: String,
    pub to: usize,
    pub dy: f32,
}

/// What the queue moves with: the rows' travel from list to list, and the row in the hand.
#[allow(missing_debug_implementations)]
pub struct Motion<'a> {
    pub reflow: &'a RefCell<Reflow>,
    pub held: Option<&'a Held>,
}

/// Where a carried row lands among the others when it is let go over gap `to`
/// (`lib/drag.ts`, `landing`).
pub const fn landing(from: usize, to: usize) -> usize {
    if to > from { to - 1 } else { to }
}

/// How far row `index` moves aside, in pixels, while the row from `from`, `height` pixels
/// high, is held over gap `to` (`lib/drag.ts`, `makeRoom`).
pub fn make_room(index: usize, from: usize, to: usize, height: f32) -> f32 {
    if index == from {
        0.0
    } else if to > from && index > from && index < to {
        -height
    } else if to < from && index >= to && index < from {
        height
    } else {
        0.0
    }
}

/// The gap a pointer `at` pixels below the first upcoming row's top is over, of `rows` rows:
/// the first row whose middle is below it.
pub fn gap_at(at: f32, rows: usize) -> usize {
    (0..rows).find(|index| at < *index as f32 * ROW + ROW / 2.0).unwrap_or(rows)
}

/// A name for a row that lasts while it moves about the list.
pub fn row_id(id: &str) -> u64 {
    id.bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

pub mod keys {
    use super::{Key, key};
    pub const ADD: Key = key("queue.add");
    pub const ROW: Key = key("queue.row");
    pub const ADD_TRACKS: Key = key("queue.add-tracks");
    pub const CLEAR: Key = key("queue.clear");
    pub const SHUFFLE: Key = key("queue.shuffle");
    pub const GRIP: Key = key("queue.grip");
    pub const SHIFT: Key = key("queue.shift");
    pub const REPEAT: Key = key("queue.repeat");
}

/// What a row says under its title.
fn second(view: &PodView, item: &Item) -> String {
    if item.mine.lookup == "unavailable" {
        return words::unavailable_on(words::service(&view.player.provider));
    }
    if item.mine.lookup == "offered"
        && let Some(other) = &item.mine.other
    {
        return format!("Use {}?", other.title);
    }
    // The others in the Pod who cannot play it, by name.
    let missing: Vec<String> = others(view)
        .into_iter()
        .filter(|person| {
            item.availability.get(usize::from(person.id)).is_some_and(|a| a.state == "unavailable")
        })
        .map(|person| person.name.clone())
        .collect();
    if !missing.is_empty() {
        return words::unavailable_for(&words::together(&missing));
    }
    item.track.artists.join(", ")
}

fn troubled(view: &PodView, item: &Item) -> bool {
    item.mine.lookup == "unavailable"
        || item.mine.lookup == "offered"
        || others(view).into_iter().any(|person| {
            item.availability.get(usize::from(person.id)).is_some_and(|a| a.state == "unavailable")
        })
        || item.availability.get(usize::from(view.you)).is_some_and(|a| a.state == "unavailable")
}

/// One row: the cover, the words, the time, who added it, and the mark or the handle.
#[allow(clippy::too_many_arguments)]
fn row(
    ui: &mut Ui,
    view: &PodView,
    item: &Item,
    index: Option<usize>,
    cover: Option<Cover>,
    allowed: bool,
    drawn: Option<Drawn>,
    carried: bool,
) -> Node {
    let theme = ui.theme;
    let current = index.is_none();
    let id = sub(keys::ROW, index.map_or(u64::MAX, |i| i as u64));
    let state = ui.state(id);
    let ground = if current { theme.wash_strong } else { mix(CLEAR, theme.wash, state.hover) };
    let by_ink = if current { theme.fg } else { theme.fg_soft };
    let title_ink = if troubled(view, item) { theme.fg_soft } else { theme.fg };

    let mut picture = Node::new(Style {
        size: Size { width: length(40.0), height: length(40.0) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("thumb")
    .look(Look {
        ground: Some(solid(theme.wash_strong)),
        corners: Corners::orca(radius::THUMB),
        ..Look::default()
    });
    if let Some(cover) = cover {
        picture = picture.with(framed(cover, radius::THUMB));
    }
    let title_style = text::STRONG.weight(500.0);
    let by = second(view, item);
    let words_box = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children([
        Node::ellipsis(item.track.title.clone(), ui.fonts, title_style, title_ink),
        Node::ellipsis(by.clone(), ui.fonts, text::META, by_ink),
    ]);
    let main = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: percent(0.0),
        min_size: Size { width: zero(), height: auto() },
        size: Size { width: auto(), height: percent(1.0) },
        ..Style::default()
    })
    .name("row-main")
    .children([picture, words_box]);

    // What can be done with a row shows on pointing: the room is there all along.
    let actions = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        ..Style::default()
    })
    .name("row-actions");

    let time_style = text::META.tabular();
    let time_ink = if current { theme.fg } else { theme.fg_soft };
    let clock = words::clock(item.track.duration_ms);
    let time = Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::FLEX_END,
        size: Size { width: length(40.0), height: auto() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .child(Node::text(ui.fonts.shape(&clock, &time_style), time_style.line, time_ink));

    let mut parts = vec![main, actions, time];
    if let Some(adder) = crate::screens::pod::seat(view, item.added_by) {
        parts.push(
            Node::new(Style {
                display: Display::Grid,
                size: Size { width: length(18.0), height: auto() },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .name("adder")
            .child(avatar(ui, Some(&adder.name), adder.avatar.hue, 18.0, false)),
        );
    }
    let handle = Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(24.0), height: length(32.0) },
        flex_shrink: 0.0,
        ..Style::default()
    };
    parts.push(if current {
        Node::new(handle).name("mark").child(Node::icon(Icon::Bars, 18.0, theme.fg))
    } else if allowed {
        // The grip is drawn 24 by 32 and takes a press on 40 by 56: the whole height of its
        // row and the gaps on both sides of it, which belong to nothing else.
        let grip = sub(keys::GRIP, index.map_or(0, |i| i as u64));
        let pointed = ui.state(grip).hover;
        let reach = Style {
            position: Position::Absolute,
            inset: Rect {
                left: length(-space::S2),
                top: length(-12.0),
                right: auto(),
                bottom: auto(),
            },
            size: Size { width: length(24.0 + 2.0 * space::S2), height: length(ROW) },
            ..Style::default()
        };
        Node::new(handle)
            .name("grip")
            .child(Node::icon(Icon::Grip, 18.0, mix(theme.fg_soft, theme.fg, pointed)))
            .child(
                Node::new(reach)
                    .name("grip-reach")
                    .key(grip)
                    .carry()
                    .access(accesskit::Role::Button, REORDER),
            )
    } else {
        Node::new(handle).name("mark")
    });

    let mut look = Look {
        ground: Some(solid(ground)),
        corners: Corners::orca(radius::ROW),
        outline: ui.focus_ring(state).map(|(w, _, c)| (w, -2.0, c)),
        ..Look::default()
    };
    if let Some(drawn) = drawn {
        look.shift = (0.0, drawn.dy);
        look.opacity = drawn.opacity;
    }
    if carried {
        // Lifted by a shadow above the others, not scaled (`.row--dragged`).
        look.ground = Some(solid(theme.panel));
        look.backdrop = theme.panel_blur();
        look.layer = look.backdrop > 0.0;
        look.shadow = Some(Shadow { x: 0.0, y: 6.0, blur: 18.0, colour: theme.shadow });
    }
    let node = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        size: Size { width: auto(), height: length(ROW) },
        padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("row")
    .key(id)
    .access(accesskit::Role::ListItem, item.track.title.clone())
    .look(look)
    .children(parts);
    if carried { node.top() } else { node }
}

/// The queue: its head, the rows or the words for an empty one, and the foot.
pub fn queue(
    ui: &mut Ui,
    view: &PodView,
    thumb: &dyn Fn(&Item) -> Option<Cover>,
    motion: &Motion,
) -> Node {
    let theme = ui.theme;
    let reason = queue_off(view);
    let allowed = reason.is_none();
    let current = view.queue.current.as_ref();
    let upcoming = &view.queue.upcoming;

    let add = tool(
        ui,
        Tool::new(keys::ADD, "queue-add", Icon::Plus, words::ADD_TRACKS_LABEL).off(!allowed),
    );
    let head = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        size: Size { width: auto(), height: length(40.0) },
        padding: Rect { left: length(space::S2), right: length(space::S1), ..Rect::zero() },
        ..Style::default()
    })
    .name("queue-head")
    .children([
        Node::text(ui.fonts.shape(words::QUEUE, &text::HEADING), text::HEADING.line, theme.fg),
        add,
    ]);

    let body = if current.is_none() && upcoming.is_empty() {
        let mut inside =
            vec![Node::paragraph(words::QUEUE_EMPTY, text::BODY, theme.fg_soft, Align::Center)];
        if allowed {
            inside.push(button(
                ui,
                Button::new(keys::ADD_TRACKS, "add-tracks", Kind::Solid, words::ADD_TRACKS),
            ));
        }
        Node::new(Style {
            display: Display::Grid,
            align_content: AlignContent::CENTER,
            justify_items: AlignItems::CENTER,
            gap: Size { width: zero(), height: length(space::S4) },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("queue-empty")
        .children(inside)
    } else {
        let mut rows = Vec::new();
        if let Some(item) = current {
            let cover = thumb(item);
            rows.push(row(ui, view, item, None, cover, allowed, None, false));
        }
        // Where each upcoming row stands in the layout, and where it is drawn: while one is in
        // the hand the others rest aside for it, and when the list changes each row travels
        // from where it was drawn.
        let first = usize::from(current.is_some());
        let places: Vec<(u64, f32)> = upcoming
            .iter()
            .enumerate()
            .map(|(index, item)| (row_id(&item.id), (first + index) as f32 * ROW))
            .collect();
        let held = motion.held.and_then(|held| {
            let from = upcoming.iter().position(|item| item.id == held.id)?;
            Some((from, held))
        });
        let beside = |id: u64| {
            held.and_then(|(from, held)| {
                let index = upcoming.iter().position(|item| row_id(&item.id) == id)?;
                Some(make_room(index, from, held.to, ROW))
            })
            .unwrap_or(0.0)
        };
        let carried = held.map(|(_, held)| (row_id(&held.id), held.dy));
        let drawn = motion.reflow.borrow_mut().play_beside(
            ui.frame.tweens,
            keys::SHIFT,
            &places,
            &beside,
            carried,
        );
        for (index, item) in upcoming.iter().enumerate() {
            let cover = thumb(item);
            let is_held = carried.is_some_and(|(id, _)| id == row_id(&item.id));
            rows.push(row(
                ui,
                view,
                item,
                Some(index),
                cover,
                allowed,
                drawn.get(index).copied(),
                is_held,
            ));
        }
        Node::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            padding: Rect { bottom: length(space::S2), ..Rect::zero() },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("queue-rows")
        .children(rows)
    };

    let sum = if upcoming.is_empty() {
        String::new()
    } else {
        words::summary(upcoming.len(), words::minutes(view.queue.upcoming_ms))
    };
    let sum_style = text::META.tabular();
    let mut foot =
        vec![Node::text(ui.fonts.shape(&sum, &sum_style), sum_style.line, theme.fg_soft)];
    if allowed {
        let mut tools = Vec::new();
        if !upcoming.is_empty() {
            let mut clear =
                Button::new(keys::CLEAR, "clear-queue", Kind::Quiet, words::CLEAR_QUEUE);
            clear.style = text::META;
            tools.push(button(ui, clear));
        }
        tools.push(tool(
            ui,
            Tool::new(keys::SHUFFLE, "shuffle", Icon::Shuffle, words::SHUFFLE)
                .size(32.0, 18.0)
                .off(upcoming.len() < 2),
        ));
        let repeat = view.queue.repeat != "off";
        let (icon, label) = match view.queue.repeat.as_str() {
            "track" => (Icon::RepeatOne, "Repeat track"),
            "queue" => (Icon::Repeat, "Repeat queue"),
            _ => (Icon::Repeat, "Repeat off"),
        };
        let mut repeat_tool = tool(
            ui,
            Tool::new(keys::REPEAT, "repeat", icon, label).size(32.0, 18.0).pressed(repeat),
        );
        if repeat {
            // Repeat is on: a dot under the icon, 2 pixels from the bottom.
            let dot = theme.fg;
            repeat_tool = repeat_tool.child(
                Node::new(Style {
                    position: Position::Absolute,
                    inset: Rect {
                        left: length(14.5),
                        bottom: length(2.0),
                        top: auto(),
                        right: auto(),
                    },
                    size: Size { width: length(3.0), height: length(3.0) },
                    ..Style::default()
                })
                .look(Look {
                    ground: Some(solid(dot)),
                    corners: Corners::Round(1.5),
                    ..Look::default()
                }),
            );
            repeat_tool.style.position = Position::Relative;
        }
        tools.push(repeat_tool);
        foot.push(
            Node::new(Style {
                display: Display::Flex,
                align_items: AlignItems::CENTER,
                ..Style::default()
            })
            .name("queue-tools")
            .children(tools),
        );
    } else if let Some(reason) = reason {
        foot.push(Node::text(ui.fonts.shape(reason, &text::META), text::META.line, theme.fg_soft));
    }
    let foot = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        min_size: Size { width: zero(), height: length(40.0) },
        padding: Rect { left: length(space::S2), right: length(space::S1), ..Rect::zero() },
        ..Style::default()
    })
    .name("queue-foot")
    .children(foot);

    Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![auto(), minmax(zero(), fr(1.0)), auto()],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        size: Size { width: auto(), height: percent(1.0) },
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name("queue")
    .children([head, body, foot])
}

#[cfg(test)]
mod tests {
    use super::{ROW, gap_at, landing, make_room};

    #[test]
    fn a_row_carried_down_lands_one_place_above_the_gap_it_is_over() {
        assert_eq!(landing(1, 4), 3);
        assert_eq!(landing(4, 1), 1);
        assert_eq!(landing(2, 2), 2);
        assert_eq!(landing(2, 3), 2, "the gap just below its own row is where it already is");
    }

    #[test]
    fn rows_between_the_two_places_close_the_old_one_and_open_the_new() {
        // The row at 1 carried over the gap 4: rows 2 and 3 move up, the rest stay.
        let up: Vec<f32> = (0..6).map(|index| make_room(index, 1, 4, ROW)).collect();
        assert_eq!(up, [0.0, 0.0, -ROW, -ROW, 0.0, 0.0]);
        // The row at 4 carried over the gap 1: rows 1, 2 and 3 move down.
        let down: Vec<f32> = (0..6).map(|index| make_room(index, 4, 1, ROW)).collect();
        assert_eq!(down, [0.0, ROW, ROW, ROW, 0.0, 0.0]);
    }

    #[test]
    fn the_gap_under_the_pointer_is_found_by_the_middles_of_the_rows() {
        assert_eq!(gap_at(-10.0, 5), 0);
        assert_eq!(gap_at(27.0, 5), 0);
        assert_eq!(gap_at(29.0, 5), 1);
        assert_eq!(gap_at(ROW * 4.6, 5), 5);
        assert_eq!(gap_at(900.0, 5), 5);
    }
}

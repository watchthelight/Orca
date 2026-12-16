// <wtl> project: orca | file: crates/interface/src/screens/pod/queue.rs | author: watchthelight </wtl>
//! The Pod queue (pod/Queue.svelte, pod/TrackRow.svelte): the track that plays, then what comes
//! after it, in order, with the sum and the tools under them.
//!
//! Not drawn yet: the row's buttons that show on pointing (move to top, remove, use it, paste a
//! link), the dragged row, the link field, scrolling a list that is taller than its place, and
//! the question before the queue is cleared.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use super::art::{Cover, framed};
use super::parts::{Tool, tool};
use super::standing::{others, queue_off};
use super::words;
use crate::controls::{Ui, mix};
use crate::pod::{Item, PodView};
use crate::theme::{radius, space, text};
use crate::widgets::{Button, CLEAR, Kind, avatar, button};

pub mod keys {
    use super::{Key, key};
    pub const ADD: Key = key("queue.add");
    pub const ROW: Key = key("queue.row");
    pub const ADD_TRACKS: Key = key("queue.add-tracks");
    pub const CLEAR: Key = key("queue.clear");
    pub const SHUFFLE: Key = key("queue.shuffle");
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
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children([
        Node::text(ui.fonts.shape(&item.track.title, &title_style), title_style.line, title_ink),
        Node::text(ui.fonts.shape(&by, &text::META), text::META.line, by_ink),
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
        Node::new(handle).name("grip").child(Node::icon(Icon::Grip, 18.0, theme.fg_soft))
    } else {
        Node::new(handle).name("mark")
    });

    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        size: Size { width: auto(), height: length(56.0) },
        padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("row")
    .key(id)
    .access(accesskit::Role::ListItem, item.track.title.clone())
    .look(Look {
        ground: Some(solid(ground)),
        corners: Corners::orca(radius::ROW),
        outline: ui.focus_ring(state).map(|(w, _, c)| (w, -2.0, c)),
        ..Look::default()
    })
    .children(parts)
}

/// The queue: its head, the rows or the words for an empty one, and the foot.
pub fn queue(ui: &mut Ui, view: &PodView, thumb: &dyn Fn(&Item) -> Option<Cover>) -> Node {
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
            rows.push(row(ui, view, item, None, cover, allowed));
        }
        for (index, item) in upcoming.iter().enumerate() {
            let cover = thumb(item);
            rows.push(row(ui, view, item, Some(index), cover, allowed));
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

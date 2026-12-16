// <wtl> project: orca | file: crates/interface/src/screens/pod/add.rs | author: watchthelight </wtl>
//! The panel for adding tracks (pod/AddTracks.svelte): the way back and the title, the two
//! tabs, the search field with its glass, the list of results under it, and the note that goes
//! with the next track added.
//!
//! The rows of the results are `pod/TrackRow.svelte`'s: the cover, the title and the artists,
//! what was done with the track, Play next and Add on pointing, and the length. Not drawn yet:
//! shelves and artists, the library tab's contents, the hearts and the way into a playlist,
//! the marks of who in the Pod has the track, and the confirmation in the head. The panel is
//! drawn as it stands with nothing searched for, which is what the design laboratory shows.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::art::{Cover, framed};
use super::panel::{head, scrolling, shape};
use crate::controls::{Ui, mix};
use crate::field::{Field, Shape};
use crate::motion::{curve, duration};
use crate::theme::{radius, space, text};
use crate::widgets::{Button, CLEAR, Kind, button, note};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("add.back");
    pub const SEARCH: Key = key("add.tab-search");
    pub const LIBRARY: Key = key("add.tab-library");
    pub const FIELD: Key = key("add.field");
    pub const NOTE: Key = key("add.note");
    /// The row of the result at an index: `sub(ROW, index)`.
    pub const ROW: Key = key("add.row");
    /// Its Play next and Add: `sub(NEXT, index)`, `sub(ADD, index)`.
    pub const NEXT: Key = key("add.row-next");
    pub const ADD: Key = key("add.row-add");
}

const TITLE: &str = "Add tracks";
const CLOSE: &str = "Close";
const SEARCH: &str = "Search";
const YOURS: &str = "Your library";
const SEARCH_FIELD: &str = "Search or paste a track link";
const NOTE_LABEL: &str = "Note for everyone";
const NOTE_PLACEHOLDER: &str = "Optional. Shown when the song starts.";

/// Which tab is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Search,
    Library,
}

const PLAY_NEXT: &str = "Play next";
const ADD_WORD: &str = "Add";
const ADDED: &str = "Added";
const ADDING: &str = "Adding\u{2026}";

/// What was done with a track from its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Nothing,
    /// It is on its way into the queue and the host has not answered for a moment.
    Adding,
    /// It went into the queue from here.
    Added,
}

/// One result (pod/TrackRow.svelte).
#[derive(Clone, Debug)]
pub struct Row {
    pub title: String,
    /// The artists, joined.
    pub by: String,
    /// The length, as the clock writes it.
    pub time: String,
    pub cover: Option<Cover>,
    pub done: Done,
    /// Why it cannot go into the queue right now.
    pub off: bool,
}

/// What the panel stands on: the tab, the fields, and whether the library can be reached
/// (the second tab is disabled when it cannot).
#[allow(missing_debug_implementations)]
pub struct Add<'a> {
    pub tab: Tab,
    pub search: &'a mut Field,
    pub note: &'a mut Field,
    pub library: bool,
    /// The width of the column (`panel::room`).
    pub room: f32,
    /// The results of the search on show.
    pub rows: Vec<Row>,
    /// They belong to an older text than the field's: a search is on its way.
    pub stale: bool,
    /// The one line that says a failure, a search under way or nothing found.
    pub status: Option<String>,
    /// Why a search cannot be made from here, above the results.
    pub hint: Option<String>,
}

fn tab(ui: &mut Ui, k: Key, name: &'static str, words: &str, on: bool, off: bool) -> Node {
    let theme = ui.theme;
    let state = ui.state(k);
    let style = text::META.weight(600.0);
    let ground = if on {
        theme.wash_strong
    } else {
        mix(CLEAR, theme.wash, if off { 0.0 } else { state.hover })
    };
    let ink = if on { theme.fg } else { theme.fg_soft };
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        size: Size { width: auto(), height: length(32.0) },
        padding: Rect { left: length(space::S3), right: length(space::S3), ..Rect::zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(name)
    .key(k)
    .disabled(off)
    .access(accesskit::Role::Tab, words)
    .look(Look {
        ground: Some(solid(ground)),
        corners: Corners::orca(radius::CONTROL),
        scale: if off { 1.0 } else { state.scale },
        opacity: if off { 0.5 } else { 1.0 },
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .child(Node::text(ui.fonts.shape(words, &style), style.line, ink))
}

/// One result as a row of the list: 56 pixels, the actions show on pointing.
fn hit(ui: &mut Ui, index: usize, row: &Row) -> Node {
    let theme = ui.theme;
    let id = sub(keys::ROW, index as u64);
    let (next_key, add_key) = (sub(keys::NEXT, index as u64), sub(keys::ADD, index as u64));
    let hovered = ui.frame.hovered;
    let over = [Some(id), Some(next_key), Some(add_key)].contains(&hovered)
        || ui.frame.focused.is_some_and(|f| f == next_key || f == add_key)
            && ui.frame.focus_visible;
    let near = ui.frame.tweens.to(
        sub(id, 7),
        f32::from(u8::from(over)),
        duration::STATE as f32,
        curve::standard,
    );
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
    if let Some(cover) = &row.cover {
        picture = picture.with(framed(cover.clone(), radius::THUMB));
    }
    let title_style = text::STRONG.weight(500.0);
    let words_box = Node::new(Style {
        display: Display::Grid,
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: percent(0.0),
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children([
        Node::text(ui.fonts.shape(&row.title, &title_style), title_style.line, theme.fg),
        Node::text(ui.fonts.shape(&row.by, &text::META), text::META.line, theme.fg_soft),
    ]);
    let mut parts = vec![picture, words_box];
    match row.done {
        Done::Nothing => {}
        Done::Adding => parts.push(Node::text(
            ui.fonts.shape(ADDING, &text::META),
            text::META.line,
            theme.fg_soft,
        )),
        Done::Added => parts.push(
            Node::new(Style {
                display: Display::Flex,
                align_items: AlignItems::CENTER,
                gap: Size { width: length(space::S1), height: zero() },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .children([
                Node::icon(Icon::Check, 16.0, theme.fg_soft),
                Node::text(ui.fonts.shape(ADDED, &text::META), text::META.line, theme.fg_soft),
            ]),
        ),
    }
    let small = |ui: &mut Ui, key, name, kind, words: &str| {
        let mut b = Button::new(key, name, kind, words);
        b.style = text::META.weight(600.0);
        b.height = 28.0;
        b.pad = Some(space::S3);
        b.radius = radius::CONTROL;
        b.disabled = row.off;
        button(ui, b)
    };
    let actions = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S1), height: zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("hit-actions")
    .look(Look { opacity: near, ..Look::default() })
    .children([
        small(ui, next_key, "play-next", Kind::Quiet, PLAY_NEXT),
        small(ui, add_key, "add-one", Kind::Line, ADD_WORD),
    ]);
    parts.push(actions);
    let time_style = text::META.tabular();
    parts.push(
        Node::new(Style {
            display: Display::Flex,
            justify_content: JustifyContent::FLEX_END,
            size: Size { width: length(40.0), height: auto() },
            flex_shrink: 0.0,
            ..Style::default()
        })
        .child(Node::text(
            ui.fonts.shape(&row.time, &time_style),
            time_style.line,
            theme.fg_soft,
        )),
    );
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        size: Size { width: auto(), height: length(56.0) },
        padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("hit")
    .key(id)
    .access(accesskit::Role::ListItem, row.title.clone())
    .look(Look {
        ground: Some(solid(mix(CLEAR, theme.wash, near))),
        corners: Corners::orca(radius::ROW),
        ..Look::default()
    })
    .children(parts)
}

/// The panel.
pub fn add(ui: &mut Ui, a: Add) -> Node {
    let theme = ui.theme;
    let head = head(ui, keys::BACK, CLOSE, TITLE, Vec::new());

    let tabs = Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S1), height: zero() },
        margin: Rect {
            left: length(space::S2),
            right: length(space::S1),
            top: length(space::S2),
            bottom: zero(),
        },
        ..Style::default()
    })
    .name("add-tabs")
    .children([
        tab(ui, keys::SEARCH, "tab-search", SEARCH, a.tab == Tab::Search, false),
        tab(ui, keys::LIBRARY, "tab-library", YOURS, a.tab == Tab::Library, !a.library),
    ]);

    let field = a.search.node_shaped(
        ui,
        keys::FIELD,
        "add-field",
        SEARCH_FIELD,
        SEARCH_FIELD,
        Shape {
            height: 40.0,
            left: space::S3 + 18.0 + space::S2,
            room: Some(
                a.room - space::S2 - space::S1 - 2.0 - (space::S3 + 18.0 + space::S2) - space::S3,
            ),
        },
    );
    let glass = Node::new(Style {
        position: Position::Absolute,
        inset: Rect {
            left: length(space::S3),
            top: length(0.0),
            bottom: length(0.0),
            right: auto(),
        },
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(18.0), height: auto() },
        ..Style::default()
    })
    .name("add-glass")
    .inert()
    .child(Node::icon(Icon::Search, 18.0, theme.fg_soft));
    let entry = Node::new(Style {
        position: Position::Relative,
        margin: Rect {
            left: length(space::S2),
            right: length(space::S1),
            top: length(space::S2),
            bottom: zero(),
        },
        ..Style::default()
    })
    .name("add-entry")
    .children([field, glass]);

    // The list of results: nothing found yet, and nothing asked for, until a search is made.
    let mut lines = Vec::new();
    if let Some(hint) = &a.hint {
        let mut said = note(ui, hint);
        said.style.margin =
            Rect { top: length(space::S2), left: length(space::S2), ..Rect::zero() };
        lines.push(said);
    }
    if let Some(status) = &a.status {
        let mut said = note(ui, status);
        said.style.padding = Rect::length(space::S2);
        lines.push(said);
    }
    if !a.rows.is_empty() {
        let rows: Vec<Node> = a.rows.iter().enumerate().map(|(i, row)| hit(ui, i, row)).collect();
        let mut list = Node::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        })
        .name("add-list")
        .children(rows);
        list.item.look.opacity = if a.stale { 0.55 } else { 1.0 };
        lines.push(list);
    }
    let results = scrolling(
        ui,
        Node::new(Style {
            display: Display::Block,
            margin: Rect { top: length(space::S3), ..Rect::zero() },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("add-results"),
    )
    .children(lines);

    let note_field = a.note.node_shaped(
        ui,
        keys::NOTE,
        "add-note-field",
        NOTE_LABEL,
        NOTE_PLACEHOLDER,
        Shape {
            room: Some(a.room - space::S2 - space::S1 - 2.0 - 2.0 * space::S3),
            ..Shape::default()
        },
    );
    let note = Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(2.0) },
        margin: Rect {
            left: length(space::S2),
            right: length(space::S1),
            top: length(space::S2),
            bottom: length(space::S1),
        },
        ..Style::default()
    })
    .name("add-note")
    .children([
        Node::text(ui.fonts.shape(NOTE_LABEL, &text::META), text::META.line, theme.fg_soft),
        note_field,
    ]);

    shape(
        "add",
        vec![auto(), auto(), auto(), minmax(zero(), fr(1.0)), auto()],
        vec![head, tabs, entry, results, note],
    )
}

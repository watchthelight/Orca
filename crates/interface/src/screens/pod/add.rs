// <wtl> project: orca | file: crates/interface/src/screens/pod/add.rs | author: watchthelight </wtl>
//! The panel for adding tracks (pod/AddTracks.svelte): the way back and the title, the two
//! tabs, the search field with its glass, the list of results under it, and the note that goes
//! with the next track added.
//!
//! Not drawn yet: the rows of results, shelves and artists, the library tab's contents, the
//! line that says a search is running, and the confirmation in the head. The panel is drawn
//! as it stands with nothing searched for, which is what the design laboratory shows.

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::panel::{head, shape};
use crate::controls::{Ui, mix};
use crate::field::{Field, Shape};
use crate::theme::{radius, space, text};
use crate::widgets::CLEAR;

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("add.back");
    pub const SEARCH: Key = key("add.tab-search");
    pub const LIBRARY: Key = key("add.tab-library");
    pub const FIELD: Key = key("add.field");
    pub const NOTE: Key = key("add.note");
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

    // The list of results: nothing found yet, and nothing asked for.
    let results = Node::new(Style {
        margin: Rect { top: length(space::S3), ..Rect::zero() },
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name("add-results");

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

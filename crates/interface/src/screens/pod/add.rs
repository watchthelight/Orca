// <wtl> project: orca | file: crates/interface/src/screens/pod/add.rs | author: watchthelight </wtl>
//! The panel for adding tracks (pod/AddTracks.svelte): the way back and the title, the two
//! tabs, the search field with its glass, the body under it, and the note that goes with the
//! next track added.
//!
//! The rows of the results are `pod/TrackRow.svelte`'s: the cover, the title and the artists,
//! what was done with the track, the way into a playlist, Play next and Add on pointing, the
//! heart, the marks of who in the Pod has the track, and the length. What stands under the
//! search field is a list of parts (`found.rs`): tracks, shelves of playlists, albums and
//! artists, headings, lines, the bar with Add all, and Show more. The panel is drawn as it
//! stands with nothing searched for, which is what the design laboratory shows.

use std::rc::Rc;

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::art::{Cover, framed};
use super::found::{self, Heart, Mark, Part, Plus};
use super::panel::{head_cut, scrolling, shape};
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
    pub const FILTER: Key = key("add.filter-playlists");
    pub const REFRESH_LIBRARY: Key = key("add.refresh-library");
    pub const NOTE: Key = key("add.note");
    /// The row of the result at an index: `sub(ROW, index)`.
    pub const ROW: Key = key("add.row");
    /// Its Play next and Add: `sub(NEXT, index)`, `sub(ADD, index)`.
    pub const NEXT: Key = key("add.row-next");
    pub const ADD: Key = key("add.row-add");
    /// The heart and the way into a playlist of a row: `sub(HEART, index)`, `sub(PLUS, index)`.
    pub const HEART: Key = key("add.row-heart");
    pub const PLUS: Key = key("add.row-plus");
    /// A name in the menu of playlists: `sub(sub(ITEM, index), name)`.
    pub const ITEM: Key = key("add.row-menu");
    /// Add all, and the three Show more of the library and of an opened list.
    pub const ALL: Key = key("add.all");
    pub const MORE_PLAYLISTS: Key = key("add.more-playlists");
    pub const MORE_ALBUMS: Key = key("add.more-albums");
    pub const MORE_TRACKS: Key = key("add.more-tracks");
    /// The rows of shelves and artists: `sub(base, index)`.
    pub const LIKED: Key = key("add.shelf-liked");
    pub const PLAYLISTS: Key = key("add.shelf-playlist");
    pub const ALBUMS: Key = key("add.shelf-album");
    pub const FOUND_ALBUMS: Key = key("add.found-album");
    pub const FOUND_ARTISTS: Key = key("add.found-artist");
    pub const ARTIST_ALBUMS: Key = key("add.artist-album");
}

const TITLE: &str = "Add tracks";
const CLOSE: &str = "Close";
const BACK: &str = "Back";
const SEARCH: &str = "Search";
const YOURS: &str = "Your library";
const SEARCH_FIELD: &str = "Search or paste a track link";
const NOTE_LABEL: &str = "Note for everyone";
const NOTE_PLACEHOLDER: &str = "Optional. Shown when the song starts.";
const NOTE_HINT: &str = "Goes with the next song you add.";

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
    /// Why the row's buttons are off, as their tooltip (`off` of TrackRow.svelte).
    pub why: Option<String>,
    /// The heart, and the room for one.
    pub heart: Heart,
    /// The way into a playlist, and the room for one.
    pub plus: Plus,
    /// Who in the Pod has the track, and the same in words; none where nobody can be asked.
    pub marks: Option<(Vec<Mark>, String)>,
    /// How far the row has come in fading in (`rowIn`: from 0.4 to 1); 1 for a row that is there.
    pub fade: f32,
}

impl Row {
    /// A row with nothing of the library on it.
    pub fn plain(title: &str, by: &str, time: &str, cover: Option<Cover>, done: Done) -> Self {
        Self {
            title: title.into(),
            by: by.into(),
            time: time.into(),
            cover,
            done,
            off: false,
            why: None,
            heart: Heart::None,
            plus: Plus::None,
            marks: None,
            fade: 1.0,
        }
    }
}

/// The rows of a list of tracks, of which only those near the part on show are built: the
/// others stand as space of the same height, since every row is 56 pixels.
#[derive(Clone, Debug, Default)]
pub struct Window {
    /// The rows built, the first being row number `first` of the list.
    pub rows: Vec<Row>,
    pub first: usize,
    /// How many rows the list has in all.
    pub total: usize,
}

impl From<Vec<Row>> for Window {
    fn from(rows: Vec<Row>) -> Self {
        let total = rows.len();
        Self { rows, first: 0, total }
    }
}

/// The body that gives way to another (`transition:body`).
#[derive(Clone, Debug)]
pub struct Leaving {
    pub parts: Rc<Vec<Part>>,
    /// How far from the top of the list it stands, in pixels: where it was seen.
    pub shift: f32,
    /// Content width of the previous list, including its choice of scrollbar.
    pub width: Option<f32>,
    /// How visible it still is, 1 to 0.
    pub opacity: f32,
}

/// What the panel stands on: the tab, the fields, and whether the library can be reached
/// (the second tab is disabled when it cannot).
#[allow(missing_debug_implementations)]
pub struct Add<'a> {
    pub tab: Tab,
    pub search: &'a mut Field,
    pub note: &'a mut Field,
    /// The second tab can be pressed (this side's service has a library Orca can read).
    pub library: bool,
    /// A note can go with the next track (the Pod speaks the protocol that takes one).
    pub notes: bool,
    /// The width of the column (`panel::room`).
    pub room: f32,
    /// The name of the playlist, album, artist or Liked Songs that is open in place; the way
    /// back then says Back.
    pub opened: Option<String>,
    /// Why the last change of the library did not go through, above the body.
    pub said: Option<String>,
    /// What stands under the field, from the top.
    pub body: Rc<Vec<Part>>,
    /// The body that was on show before this one, while the two cross (`transition:body`): it
    /// stays where it was seen and fades out as this one fades in.
    pub leaving: Option<Leaving>,
    /// How far this body has come in fading in, 0 to 1; 1 when no body is arriving.
    pub arriving: f32,
    /// Why a search cannot be made from here, above the results.
    pub hint: Option<String>,
    /// The words of the chip in the head and how long ago it began, in milliseconds.
    pub chip: Option<(String, f32)>,
    /// Names the list on show: the picture records it with where the rows stand, so the program
    /// knows which list those rows are of (`found::seen`).
    pub results: u64,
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
fn hit(ui: &mut Ui, index: usize, row: &Row, quiet: bool) -> Node {
    let theme = ui.theme;
    let id = sub(keys::ROW, index as u64);
    let (next_key, add_key) = (sub(keys::NEXT, index as u64), sub(keys::ADD, index as u64));
    let (plus_key, heart_key) = (sub(keys::PLUS, index as u64), sub(keys::HEART, index as u64));
    let hovered = ui.frame.hovered;
    let menu_open = matches!(row.plus, Plus::Menu { open: true, .. });
    let own = [id, next_key, add_key, plus_key, heart_key];
    // `:hover` and `:focus-within`: the focus counts however it was given.
    let pointed = hovered.is_some_and(|h| own.contains(&h))
        || ui.frame.focused.is_some_and(|f| own.contains(&f));
    // The actions stay while the menu is open; the row's ground is the pointer's and the focus's.
    let near = ui.frame.tweens.to(
        sub(id, 7),
        f32::from(u8::from(pointed || menu_open)),
        duration::STATE as f32,
        curve::standard,
    );
    let ground = ui.frame.tweens.to(
        sub(id, 8),
        f32::from(u8::from(pointed)),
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
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: percent(0.0),
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children([
        Node::ellipsis(row.title.clone(), ui.fonts, title_style, theme.fg),
        Node::ellipsis(row.by.clone(), ui.fonts, text::META, theme.fg_soft),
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
        button(ui, b).title(row.why.clone().unwrap_or_default())
    };
    let mut buttons = Vec::new();
    let menu_items = sub(keys::ITEM, index as u64);
    if let Some(plus) =
        found::plus(ui, index as u32, plus_key, menu_items, &row.plus, &row.title, quiet)
    {
        buttons.push(plus);
    }
    buttons.push(small(ui, next_key, "play-next", Kind::Quiet, PLAY_NEXT));
    buttons.push(small(ui, add_key, "add-one", Kind::Line, ADD_WORD));
    let actions = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S1), height: zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("hit-actions")
    .look(Look { opacity: near, ..Look::default() })
    .children(buttons);
    parts.push(actions);
    if row.heart != Heart::None {
        parts.push(found::heart(ui, heart_key, row.heart, &row.title, near));
    }
    if let Some((list, said)) = &row.marks {
        parts.push(found::marks(ui, index as u32, list, said, !quiet));
    }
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
        ground: Some(solid(mix(CLEAR, theme.wash, ground))),
        corners: Corners::orca(radius::ROW),
        opacity: row.fade,
        ..Look::default()
    })
    .children(parts)
}

/// The nodes of a body's parts. `quiet` is a body that is leaving: it does not record where its
/// rows stand.
fn parts_nodes(ui: &mut Ui, parts: &[Part], quiet: bool) -> Vec<Node> {
    let mut out = Vec::new();
    for part in parts {
        out.push(match part {
            Part::Line(words) => found::line(ui, words),
            Part::Group(words) => found::group(ui, words),
            Part::Bar { left, all, why } => found::bar(ui, left, *all, why.as_deref()),
            Part::Tracks { rows, dim } => {
                let space = |count: usize| {
                    Node::new(Style {
                        size: Size { width: auto(), height: length(56.0 * count as f32) },
                        flex_shrink: 0.0,
                        ..Style::default()
                    })
                    .inert()
                };
                let mut built = Vec::with_capacity(rows.rows.len() + 2);
                if rows.first > 0 {
                    built.push(space(rows.first));
                }
                for (i, row) in rows.rows.iter().enumerate() {
                    built.push(hit(ui, rows.first + i, row, quiet));
                }
                let after = rows.total.saturating_sub(rows.first + rows.rows.len());
                if after > 0 {
                    built.push(space(after));
                }
                let mut list = Node::new(Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    ..Style::default()
                })
                .name("add-list")
                .children(built);
                if !quiet {
                    list = list.with(found::tracks_top());
                }
                list.item.look.opacity = if *dim { 0.55 } else { 1.0 };
                list
            }
            Part::Shelves { rows, base, dim } => found::shelves(ui, *base, rows, *dim),
            Part::More { key, off } => found::more(ui, *key, *off),
        });
    }
    out
}

/// The panel.
pub fn add(ui: &mut Ui, a: Add) -> Node {
    let theme = ui.theme;
    let after: Vec<Node> =
        a.chip.as_ref().and_then(|(words, ms)| found::chip(ui, words, *ms)).into_iter().collect();
    let head = match &a.opened {
        None => head_cut(ui, keys::BACK, CLOSE, TITLE, after),
        Some(name) => head_cut(ui, keys::BACK, BACK, name, after),
    };
    let nothing = || Node::new(Style::default());
    let searching = a.opened.is_none() && a.tab == Tab::Search;

    let mut tabs = if a.opened.is_none() {
        Node::new(Style {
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
        ])
    } else {
        nothing()
    };

    if a.opened.is_none() && a.tab == Tab::Library {
        let refresh = button(
            ui,
            Button::new(keys::REFRESH_LIBRARY, "refresh-library", Kind::Quiet, "Refresh"),
        );
        tabs.children.push(refresh);
    }
    let entry = if a.opened.is_none() {
        let (key, placeholder) = if searching {
            (keys::FIELD, SEARCH_FIELD)
        } else {
            (keys::FILTER, "Search playlists")
        };
        let field = a.search.node_shaped(
            ui,
            key,
            "add-field",
            placeholder,
            placeholder,
            Shape {
                height: 40.0,
                left: space::S3 + 18.0 + space::S2,
                room: Some(
                    a.room
                        - space::S2
                        - space::S1
                        - 2.0
                        - (space::S3 + 18.0 + space::S2)
                        - space::S3,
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
        Node::new(Style {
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
        .children([field, glass])
    } else {
        nothing()
    };

    let hint = match (&a.hint, searching) {
        (Some(hint), true) => {
            let mut said = note(ui, hint)
                .access(accesskit::Role::Status, hint.clone())
                .live(orca_ui::tree::Live::Polite);
            said.style.margin = Rect {
                left: length(space::S2),
                right: length(space::S2),
                top: length(space::S2),
                bottom: zero(),
            };
            said
        }
        _ => nothing(),
    };

    // What the list holds: the line that says why a change failed, then the body.
    let mut lines = vec![found::probe()];
    if let Some(said) = &a.said {
        lines.push(found::line(ui, said));
    }
    let mut body = parts_nodes(ui, &a.body, false);
    if a.arriving < 1.0 {
        // The body arrives as one: its rows do not fade a second time inside it.
        body = vec![
            Node::new(Style { display: Display::Block, ..Style::default() })
                .look(Look { opacity: a.arriving, ..Look::default() })
                .children(body),
        ];
    }
    lines.extend(body);
    if let Some(gone) = &a.leaving {
        let mut crossing = Node::new(Style {
            display: Display::Block,
            position: Position::Absolute,
            // Paint the old rows at their original width without letting a tall
            // outgoing list add a scrollbar to the incoming one.
            size: Size { width: gone.width.map_or_else(auto, length), height: zero() },
            inset: Rect {
                top: length(gone.shift),
                left: length(0.0),
                right: length(0.0),
                bottom: auto(),
            },
            ..Style::default()
        })
        .name("add-leaving")
        .inert()
        .look(Look { opacity: gone.opacity, ..Look::default() })
        .children(parts_nodes(ui, &gone.parts, true));
        crossing.item.inert = true;
        lines.push(crossing);
    }
    let results = found::recorded(
        scrolling(
            ui,
            Node::new(Style {
                display: Display::Block,
                margin: Rect { top: length(space::S3), ..Rect::zero() },
                min_size: Size { width: zero(), height: zero() },
                ..Style::default()
            })
            .name("add-results"),
        ),
        a.results,
    )
    .children(lines);

    let note_row = if a.notes {
        let note_field = a
            .note
            .node_shaped(
                ui,
                keys::NOTE,
                "add-note-field",
                NOTE_LABEL,
                NOTE_PLACEHOLDER,
                Shape {
                    room: Some(a.room - space::S2 - space::S1 - 2.0 - 2.0 * space::S3),
                    ..Shape::default()
                },
            )
            .title(NOTE_HINT);
        Node::new(Style {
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
        ])
    } else {
        nothing()
    };

    shape(
        "add",
        vec![auto(), auto(), auto(), auto(), minmax(zero(), fr(1.0)), auto()],
        vec![head, tabs, entry, hint, results, note_row],
    )
}

/// The key of a name in the menu of playlists of a row.
pub fn item_key(row: usize, name: usize) -> Key {
    sub(sub(keys::ITEM, row as u64), name as u64)
}

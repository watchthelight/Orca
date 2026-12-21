// <wtl> project: orca | file: crates/interface/src/screens/pod/found.rs | author: watchthelight </wtl>
//! The parts of the add panel besides its rows of tracks (pod/AddTracks.svelte, pod/TrackRow.svelte):
//! the rows of playlists, albums and artists (`.shelf`), the headings over them, the bar with
//! Add all, Show more, the lines that say loading or nothing here, the heart and the way into a
//! playlist on a track's row, the marks of who in the Pod has the track, and the chip in the
//! panel's head that says a change of the library went through (ui/Confirm.svelte).

use std::rc::Rc;
use std::sync::Mutex;

use orca_ui::anim::{Key, sub};
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, Shadow, solid};

use super::art::{Cover, framed, snapped};
use super::panel::scrolling;
use crate::controls::{Ui, mix};
use crate::motion::{curve, duration};
use crate::theme::{radius, space, text};
use crate::transition::Effect;
use crate::widgets::{Button, CLEAR, Kind, avatar_filtered, button, note};

/// What one person's service has of a track (`Has`): the first two look alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Has {
    Yes,
    Other,
    No,
    Unknown,
}

/// One person on a row: a disc that is whole when their service has the track, struck through
/// when it does not, and faint while nothing is known.
#[derive(Clone, Debug)]
pub struct Mark {
    pub name: String,
    pub hue: f64,
    pub has: Has,
    /// The person's picture, when they chose one: it takes the place of the letter.
    pub picture: Option<Cover>,
    /// This side's own seat: named "you" in words.
    pub you: bool,
}

/// A row's marks in words, for the pointer's tip and the screen reader (`saysOf`).
pub fn says(marks: &[Mark]) -> String {
    let names = |has: Has| {
        let who: Vec<&str> = marks
            .iter()
            .filter(|mark| mark.has == has)
            .map(|mark| if mark.you { "you" } else { mark.name.as_str() })
            .collect();
        match who.split_last() {
            None => String::new(),
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        }
    };
    let mut parts = Vec::new();
    for (has, make) in [
        (Has::Yes, "Available for"),
        (Has::Other, "Another version for"),
        (Has::No, "Unavailable for"),
        (Has::Unknown, "Not known yet for"),
    ] {
        let who = names(has);
        if !who.is_empty() {
            parts.push(format!("{make} {who}."));
        }
    }
    parts.join(" ")
}

/// The heart of a row (`liked`, `heartRoom`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heart {
    /// No heart and no room for one.
    None,
    /// The room of a heart that has not come yet, so the row does not move when it does.
    Room,
    /// A heart for a track that is not liked.
    Off,
    /// A heart for a liked track.
    On,
}

/// The way into a playlist on a row (`playlists`, `playlistRoom`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plus {
    None,
    Room,
    /// A button with a menu of the names of the playlists tracks can be added to.
    Menu {
        names: Rc<[String]>,
        open: bool,
    },
}

/// How a shelf's picture is drawn.
#[derive(Clone, Debug)]
pub enum Picture {
    /// Liked Songs: a heart on a tile.
    Liked,
    /// A playlist's or an album's cover, or the quiet tile.
    Square(Option<Cover>),
    /// An artist's picture in a circle.
    Round(Option<Cover>),
}

/// One row of playlists, albums or artists (`shelfRow`, `artistRow`).
#[derive(Clone, Debug)]
pub struct ShelfRow {
    pub picture: Picture,
    pub name: String,
    /// How far the row has come in fading in (`rowIn`); 1 for a row that is there.
    pub fade: f32,
    /// The second line, if there is one.
    pub by: Option<String>,
}

/// What the body of the panel is made of, from the top.
#[derive(Clone, Debug)]
pub enum Part {
    /// A note with room round it (`.add__line`).
    Line(String),
    /// A heading (`.add__group`).
    Group(String),
    /// The bar over an opened list: a note or a heading on the left, Add all on the right
    /// (`.add__bar`). `all` is whether Add all is drawn, and then whether it cannot be used now.
    /// `why` is the tooltip of Add all: the reason the Pod will not take tracks.
    Bar { left: BarLeft, all: Option<bool>, why: Option<String> },
    /// Tracks, one row each.
    Tracks { rows: super::add::Window, dim: bool },
    /// Playlists, albums or artists: a press on row `i` is `sub(base, i)`.
    Shelves { rows: Vec<ShelfRow>, base: Key, dim: bool },
    /// Show more, at this key, drawn disabled while it cannot be used.
    More { key: Key, off: bool },
}

/// The left of a bar.
#[derive(Clone, Debug)]
pub enum BarLeft {
    Note(String),
    Group(String),
}

/// Where the last picture put the list and its rows, for the program to see which rows are on
/// show (the Pod is asked about those): the page measures its rows when it is about to ask.
/// A picture records what it draws and nothing else.
pub mod seen {
    use super::Mutex;

    /// The list's top and bottom in the window, and each row that carries marks: its index,
    /// its top and its bottom.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Geometry {
        pub list: Option<(f32, f32)>,
        /// Where the list's content begins: less than the list's top when it is scrolled.
        pub content: Option<f32>,
        /// Width available to the rows after reserving any scrollbar.
        pub width: Option<f32>,
        /// Where the list of tracks begins (its first row, built or not).
        pub tracks: Option<f32>,
        /// The top of the way-into-a-playlist button of each row that has one: its row and top.
        pub pluses: Vec<(u32, f32)>,
        /// Which list the picture was of: what the caller named it (`Add::results`).
        pub generation: u64,
        pub rows: Vec<(u32, f32, f32)>,
    }

    impl Geometry {
        /// How far the list is scrolled, in pixels.
        pub fn offset(&self) -> Option<f32> {
            Some(self.list?.0 - self.content?)
        }
    }

    static LAST: Mutex<Geometry> = Mutex::new(Geometry {
        list: None,
        content: None,
        width: None,
        tracks: None,
        pluses: Vec::new(),
        generation: 0,
        rows: Vec::new(),
    });

    fn held() -> std::sync::MutexGuard<'static, Geometry> {
        LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn list(generation: u64, top: f32, bottom: f32) {
        let mut at = held();
        at.generation = generation;
        at.list = Some((top, bottom));
        at.tracks = None;
        at.pluses.clear();
        at.rows.clear();
    }

    pub(super) fn plus(row: u32, top: f32) {
        held().pluses.push((row, top));
    }

    pub(super) fn tracks(top: f32) {
        held().tracks = Some(top);
    }

    pub(super) fn content(top: f32, width: f32) {
        let mut at = held();
        at.content = Some(top);
        at.width = Some(width);
    }

    pub(super) fn row(index: u32, top: f32, bottom: f32) {
        held().rows.push((index, top, bottom));
    }

    /// What the last picture drew.
    pub fn last() -> Geometry {
        held().clone()
    }

    /// The indices of the rows that touch the list, in the order they stand.
    pub fn on_show(at: &Geometry) -> Vec<u32> {
        let Some((top, bottom)) = at.list else { return Vec::new() };
        at.rows
            .iter()
            .filter(|(_, row_top, row_bottom)| *row_bottom > top && *row_top < bottom)
            .map(|(index, _, _)| *index)
            .collect()
    }
}

/// A heading over a list (`.add__group`).
pub fn group(ui: &mut Ui, words: &str) -> Node {
    let theme = ui.theme;
    let style = text::META.weight(600.0);
    Node::new(Style {
        display: Display::Flex,
        margin: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: length(space::S4),
            bottom: length(space::S1),
        },
        ..Style::default()
    })
    .name("add-group")
    .child(Node::text(ui.fonts.shape(words, &style), style.line, theme.fg_soft))
}

/// A note with room round it (`.add__line`, `.add__state`).
pub fn line(ui: &Ui, words: &str) -> Node {
    // The padding is on a box around the words: a paragraph is drawn at its own left edge.
    Node::new(Style { padding: Rect::length(space::S2), ..Style::default() })
        .access(accesskit::Role::Status, words)
        .live(orca_ui::tree::Live::Polite)
        .child(note(ui, words))
}

/// The bar of an opened list.
pub fn bar(ui: &mut Ui, left: &BarLeft, all: Option<bool>, why: Option<&str>) -> Node {
    let theme = ui.theme;
    let left = match left {
        BarLeft::Note(words) if words.is_empty() => Node::new(Style::default()),
        BarLeft::Note(words) => Node::new(Style {
            min_size: Size { width: zero(), height: auto() },
            ..Style::default()
        })
        .access(accesskit::Role::Status, words.clone())
        .live(orca_ui::tree::Live::Polite)
        .child(note(ui, words)),
        BarLeft::Group(words) => {
            let style = text::META.weight(600.0);
            Node::new(Style { display: Display::Flex, ..Style::default() }).child(Node::text(
                ui.fonts.shape(words, &style),
                style.line,
                theme.fg_soft,
            ))
        }
    };
    let mut parts = vec![left];
    if let Some(off) = all {
        let mut b = Button::new(super::add::keys::ALL, "add-all", Kind::Line, ALL);
        b.style = text::META.weight(600.0);
        b.height = 28.0;
        b.pad = Some(space::S3);
        b.radius = radius::CONTROL;
        b.disabled = off;
        parts.push(button(ui, b).title(why.unwrap_or_default()));
    }
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        gap: Size { width: length(space::S2), height: zero() },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: zero(),
            bottom: length(space::S2),
        },
        ..Style::default()
    })
    .name("add-bar")
    .children(parts)
}

/// Show more (`.add__more`).
pub fn more(ui: &mut Ui, key: Key, off: bool) -> Node {
    let mut b = Button::new(key, "add-more", Kind::Quiet, MORE);
    b.style = text::META;
    b.height = 28.0;
    b.pad = Some(space::S3);
    b.radius = radius::CONTROL;
    b.disabled = off;
    let mut node = button(ui, b);
    node.style.margin = Rect {
        left: length(space::S2),
        right: length(space::S2),
        top: length(space::S1),
        bottom: length(space::S1),
    };
    // A block-level button is as wide as its words.
    Node::new(Style { display: Display::Flex, ..Style::default() }).child(node)
}

/// A picture of an artist: the cover inside a circle.
fn round(cover: Cover) -> orca_ui::tree::Drawing {
    Box::new(move |canvas, rect| {
        let rect = snapped(rect);
        let path = sk::Path::circle(rect.center(), rect.width() / 2.0, None);
        canvas.save();
        canvas.clip_path(&path, sk::ClipOp::Intersect, true);
        cover.draw(canvas, rect);
        canvas.restore();
    })
}

/// The rows of one list of shelves or artists.
pub fn shelves(ui: &mut Ui, base: Key, rows: &[ShelfRow], dim: bool) -> Node {
    let theme = ui.theme;
    let mut out = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let key = sub(base, index as u64);
        let state = ui.state(key);
        let lit = state.hover.max(f32::from(u8::from(state.focus)));
        let tile = |ground: bool| {
            Node::new(Style {
                size: Size { width: length(40.0), height: length(40.0) },
                flex_shrink: 0.0,
                display: Display::Grid,
                align_items: AlignItems::CENTER,
                justify_items: AlignItems::CENTER,
                ..Style::default()
            })
            .name("thumb")
            .look(Look { ground: ground.then(|| solid(theme.wash_strong)), ..Look::default() })
        };
        let picture = match &row.picture {
            Picture::Liked => {
                let mut node = tile(true);
                node.item.look.corners = Corners::orca(radius::THUMB);
                node.child(Node::icon(Icon::HeartOn, 18.0, theme.fg))
            }
            Picture::Square(cover) => {
                let mut node = tile(true);
                node.item.look.corners = Corners::orca(radius::THUMB);
                match cover {
                    Some(cover) => node.with(framed(cover.clone(), radius::THUMB)),
                    None => node,
                }
            }
            Picture::Round(cover) => {
                let mut node = tile(true);
                node.item.look.corners = Corners::Round(20.0);
                match cover {
                    Some(cover) => node.with(round(cover.clone())),
                    None => node,
                }
            }
        };
        let title_style = text::STRONG.weight(500.0);
        let mut lines = vec![Node::ellipsis(row.name.clone(), ui.fonts, title_style, theme.fg)];
        if let Some(by) = &row.by {
            lines.push(Node::ellipsis(by.clone(), ui.fonts, text::META, theme.fg_soft));
        }
        let words = Node::new(Style {
            display: Display::Grid,
            grid_template_columns: vec![minmax(zero(), fr(1.0))],
            flex_grow: 1.0,
            flex_shrink: 1.0,
            flex_basis: percent(0.0),
            min_size: Size { width: zero(), height: auto() },
            ..Style::default()
        })
        .children(lines);
        out.push(
            Node::new(Style {
                display: Display::Flex,
                align_items: AlignItems::CENTER,
                gap: Size { width: length(space::S3), height: zero() },
                size: Size { width: auto(), height: length(56.0) },
                padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .name("shelf")
            .key(key)
            .access(accesskit::Role::Button, row.name.clone())
            .look(Look {
                ground: Some(solid(mix(CLEAR, theme.wash, lit))),
                corners: Corners::orca(radius::ROW),
                outline: ui.focus_ring(state),
                opacity: row.fade,
                ..Look::default()
            })
            .children([picture, words]),
        );
    }
    let mut list = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        ..Style::default()
    })
    .name("add-list")
    .children(out);
    list.item.look.opacity = if dim { 0.55 } else { 1.0 };
    list
}

/// The heart of a row (`.hit__heart`): 28 pixels, shown as the row is pointed at, and always
/// for a liked track.
pub fn heart(ui: &mut Ui, key: Key, state: Heart, title: &str, near: f32) -> Node {
    let theme = ui.theme;
    let side = Style {
        size: Size { width: length(28.0), height: length(28.0) },
        flex_shrink: 0.0,
        ..Style::default()
    };
    if matches!(state, Heart::None) {
        return Node::new(Style::default());
    }
    if matches!(state, Heart::Room) {
        return Node::new(side).name("heart-room").inert();
    }
    let on = state == Heart::On;
    let button_state = ui.state(key);
    let pointed = ui.frame.hovered == Some(key);
    let ink = if pointed { theme.fg } else { theme.fg_soft };
    let words =
        if on { format!("Remove {title} from your liked songs") } else { format!("Like {title}") };
    Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        ..side
    })
    .name("heart")
    .title(words.clone())
    .key(key)
    .access(accesskit::Role::Button, words)
    .toggled(on)
    .look(Look {
        ground: Some(solid(mix(
            mix(CLEAR, theme.wash, button_state.hover),
            theme.wash_strong,
            button_state.press,
        ))),
        corners: Corners::orca(radius::ROW),
        scale: button_state.scale,
        opacity: if on { 1.0 } else { near },
        outline: ui.focus_ring(button_state),
        ..Look::default()
    })
    .child(Node::icon(if on { Icon::HeartOn } else { Icon::Heart }, 16.0, ink))
}

/// The button that opens the menu of playlists, and the menu when it is open
/// (`.hit__icon`, `.hit__menu`).
pub fn plus(
    ui: &mut Ui,
    row: u32,
    button_key: Key,
    items: Key,
    state: &Plus,
    title: &str,
    quiet: bool,
) -> Option<Node> {
    let theme = ui.theme;
    let side = Style {
        size: Size { width: length(28.0), height: length(28.0) },
        flex_shrink: 0.0,
        ..Style::default()
    };
    let (names, open) = match state {
        Plus::None => return None,
        Plus::Room => return Some(Node::new(side).name("plus-room").inert()),
        Plus::Menu { names, open } => (names, *open),
    };
    let s = ui.state(button_key);
    let ink = mix(theme.fg_soft, theme.fg, s.hover);
    let button = Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        ..side.clone()
    })
    .name("to-playlist")
    .title(TO_PLAYLIST)
    .key(button_key)
    .access(accesskit::Role::Button, format!("Add {title} to a playlist"))
    .look(Look {
        ground: Some(solid(mix(mix(CLEAR, theme.wash, s.hover), theme.wash_strong, s.press))),
        corners: Corners::orca(radius::ROW),
        scale: s.scale,
        outline: ui.focus_ring(s),
        ..Look::default()
    })
    .child(Node::icon(Icon::Plus, 16.0, ink));
    let mut parts = vec![button];
    // The menu grows into place as it opens and fades as it closes (`[popover]`); it is built
    // while it is on its way out.
    let shown = ui.frame.tweens.presence(
        sub(button_key, 9),
        open,
        crate::transition::ways::MENU_IN,
        crate::transition::ways::MENU_OUT,
    );
    if shown > 0.0 {
        let height = menu_height(names.len());
        // Under the button; above it where the menu would run out of the window below and
        // fits above (`position-try-fallbacks: flip-block`).
        let top = seen::last().pluses.iter().find(|(at, _)| *at == row).map(|(_, top)| *top);
        let above = top.is_some_and(|top| {
            top + 28.0 + space::S1 + height > ui.frame.size.1 && top - space::S1 - height >= 0.0
        });
        let mut shown_menu = Effect::grow(shown).apply(menu(ui, items, names, above));
        shown_menu.item.inert = !open;
        parts.push(shown_menu);
    }
    Some(
        Node::new(Style { position: Position::Relative, ..side })
            .name("plus")
            .with(Box::new(move |_canvas, rect| {
                if !quiet {
                    seen::plus(row, rect.top);
                }
            }))
            .children(parts),
    )
}

/// How tall the menu is: its border and padding, the heading, and a row for each playlist (or
/// the line that says there are none), at most 280.
fn menu_height(names: usize) -> f32 {
    let body = if names == 0 { 32.0 } else { 36.0 * names as f32 };
    (2.0 + 2.0 * space::S1 + 24.0 + body).min(280.0)
}

/// The menu: under the button with its right edge on the button's.
fn menu(ui: &mut Ui, items: Key, names: &[String], above: bool) -> Node {
    let theme = ui.theme;
    let mut rows = vec![
        Node::new(Style {
            display: Display::Flex,
            padding: Rect {
                left: length(space::S2),
                right: length(space::S2),
                top: length(space::S1),
                bottom: length(space::S1),
            },
            ..Style::default()
        })
        .child(Node::text(
            ui.fonts.shape(TO_PLAYLIST, &text::META),
            text::META.line,
            theme.fg_soft,
        )),
    ];
    if names.is_empty() {
        let mut said = note(ui, NO_PLAYLISTS);
        said.style.padding = Rect::length(space::S2);
        rows.push(said);
    }
    for (index, name) in names.iter().enumerate() {
        let key = sub(items, index as u64);
        let s = ui.state(key);
        rows.push(
            Node::new(Style {
                display: Display::Flex,
                padding: Rect::length(space::S2),
                flex_shrink: 0.0,
                ..Style::default()
            })
            .name("menu-item")
            .key(key)
            .access(accesskit::Role::MenuItem, name.clone())
            .look(Look {
                ground: Some(solid(mix(
                    CLEAR,
                    theme.wash,
                    s.hover.max(f32::from(u8::from(s.focus))),
                ))),
                corners: Corners::orca(radius::ROW),
                outline: ui.focus_ring(s),
                ..Look::default()
            })
            .child(Node::ellipsis(name.clone(), ui.fonts, text::BODY, theme.fg)),
        );
    }
    scrolling(
        ui,
        Node::new(Style {
            position: Position::Absolute,
            inset: if above {
                Rect {
                    top: auto(),
                    right: length(0.0),
                    left: auto(),
                    bottom: length(28.0 + space::S1),
                }
            } else {
                Rect {
                    top: length(28.0 + space::S1),
                    right: length(0.0),
                    left: auto(),
                    bottom: auto(),
                }
            },
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            min_size: Size { width: length(200.0), height: zero() },
            max_size: Size { width: length(320.0), height: length(280.0) },
            padding: Rect::length(space::S1),
            border: Rect::length(1.0),
            ..Style::default()
        })
        .name("add-menu"),
    )
    .top()
    .access(accesskit::Role::Menu, TO_PLAYLIST)
    .look(Look {
        ground: Some(solid(theme.panel)),
        border: Some((1.0, theme.rule_soft)),
        corners: Corners::orca(radius::PANEL),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        backdrop: theme.panel_blur(),
        snap: true,
        ..Look::default()
    })
    .children(rows)
}

/// A person's picture in a disc (`ui/Avatar.svelte`): the disc in their colour under it, the
/// picture filling it, both in gray (`filter: grayscale(1)`) when `grey`.
fn picture_disc(picture: Cover, hue: f64, size: f32, grey: f32) -> Node {
    let ground = crate::sky::oklch(0.73, 0.045, hue);
    let ground = orca_ui::tree::rgba(ground[0], ground[1], ground[2], 1.0);
    Node::drawing(
        size,
        size,
        Box::new(move |canvas, rect| {
            let rect = snapped(rect);
            let circle = sk::Path::circle(rect.center(), rect.width() / 2.0, None);
            if grey > 0.0 {
                let mut matrix = sk::ColorMatrix::default();
                matrix.set_saturation(1.0 - grey);
                let mut paint = sk::Paint::default();
                paint.set_color_filter(sk::color_filters::matrix(&matrix, None));
                canvas.save_layer(&sk::canvas::SaveLayerRec::default().paint(&paint));
            } else {
                canvas.save();
            }
            let mut fill = sk::Paint::new(ground, None);
            fill.set_anti_alias(true);
            canvas.draw_path(&circle, &fill);
            canvas.clip_path(&circle, sk::ClipOp::Intersect, true);
            picture.draw(canvas, rect);
            canvas.restore();
        }),
    )
    .name("picture")
}

fn fade_mark(tweens: &mut orca_ui::anim::Tweens, key: Key, opacity: f32, grey: f32) -> (f32, f32) {
    let ms = duration::STATE as f32;
    (
        tweens.to(sub(key, 0), opacity, ms, curve::standard),
        tweens.to(sub(key, 1), grey, ms, curve::standard),
    )
}

/// The marks of who in the Pod has the track (`.hit__has`): a disc for each person, the first
/// of them this side. `said` is the same in words, for a screen reader.
pub fn marks(ui: &mut Ui, index: u32, list: &[Mark], said: &str, record: bool) -> Node {
    let theme = ui.theme;
    let mut discs = Vec::new();
    for (seat, mark) in list.iter().enumerate() {
        let (mut opacity, mut grey) = match mark.has {
            Has::Yes | Has::Other => (1.0, 0.0),
            Has::Unknown => (0.28, 0.0),
            Has::No => (0.55, 1.0),
        };
        // TrackRow.svelte fades the answer as it comes in. A departing
        // list must not drive the same tweens as the new rows.
        if record {
            let key = sub(sub(orca_ui::anim::key("hit.who"), u64::from(index)), seat as u64);
            (opacity, grey) = fade_mark(ui.frame.tweens, key, opacity, grey);
        }
        // A disc that fades is drawn in a layer of its own, and its letter in gray.
        let lcd = opacity >= 1.0;
        let mut parts = vec![match &mark.picture {
            Some(picture) => picture_disc(picture.clone(), mark.hue, 18.0, grey),
            None => avatar_filtered(ui, Some(&mark.name), mark.hue, 18.0, false, lcd, grey),
        }];
        if mark.has == Has::No {
            // Struck through, so the answer is a shape and not a colour alone: a line of 2
            // pixels from the top left of the disc's box to the bottom right, cut to the circle.
            let ink = theme.fg;
            let mut strike = Node::drawing(
                20.0,
                20.0,
                Box::new(move |canvas, rect| {
                    let c = rect.center();
                    let half = rect.width() / 2.0;
                    let circle = sk::Path::circle(c, half, None);
                    let mut band = sk::PathBuilder::new();
                    // The band lies along the diagonal; its width is 2 pixels across it.
                    let d = std::f32::consts::FRAC_1_SQRT_2;
                    let (ax, ay) = (-d, -d);
                    let (nx, ny) = (d, -d);
                    let far = half * 1.5;
                    let pts = [
                        (c.x + ax * far + nx, c.y + ay * far + ny),
                        (c.x - ax * far + nx, c.y - ay * far + ny),
                        (c.x - ax * far - nx, c.y - ay * far - ny),
                        (c.x + ax * far - nx, c.y + ay * far - ny),
                    ];
                    band.move_to(pts[0]);
                    for p in &pts[1..] {
                        band.line_to(*p);
                    }
                    band.close();
                    let mut paint = sk::Paint::new(ink, None);
                    paint.set_anti_alias(true);
                    canvas.save();
                    canvas.clip_path(&circle, sk::ClipOp::Intersect, true);
                    canvas.draw_path(&band.detach(), &paint);
                    canvas.restore();
                }),
            );
            strike.style.position = Position::Absolute;
            strike.style.inset = Rect::length(-1.0);
            strike.style.size = Size { width: auto(), height: auto() };
            parts.push(strike.inert());
        }
        discs.push(
            Node::new(Style {
                position: Position::Relative,
                display: Display::Block,
                size: Size { width: length(18.0), height: length(18.0) },
                margin: Rect { left: length(-5.0), ..Rect::zero() },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .name("who")
            .look(Look { opacity, ..Look::default() })
            .children(parts),
        );
    }
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        padding: Rect { left: length(5.0), ..Rect::zero() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("hit-has")
    .title(said)
    .access(accesskit::Role::Image, said)
    .with(Box::new(move |_canvas, rect| {
        if record {
            seen::row(index, rect.top, rect.bottom);
        }
    }))
    .children(discs)
}

/// What a list of tracks records of where it begins: a drawing that draws nothing.
pub fn tracks_top() -> orca_ui::tree::Drawing {
    Box::new(|_canvas, rect| seen::tracks(rect.top))
}

/// The first thing in the list: a box of no height that records where the content begins.
pub fn probe() -> Node {
    Node::new(Style { size: Size { width: auto(), height: length(0.0) }, ..Style::default() })
        .name("add-probe")
        .inert()
        .with(Box::new(|_canvas, rect| seen::content(rect.top, rect.width())))
}

/// What the panel's list records of where it stands, so the program can tell which rows are on
/// show. The node draws nothing.
pub fn recorded(node: Node, generation: u64) -> Node {
    node.with(Box::new(move |_canvas, rect| seen::list(generation, rect.top, rect.bottom)))
}

/// The chip in the panel's head (`.confirm`, `.add__felt`): a check and a few words that arrive,
/// stand still for a moment and go, `ms` after the success. Nothing is built before and after.
pub fn chip(ui: &mut Ui, words: &str, ms: f32) -> Option<Node> {
    let effect = Effect::chip(ms);
    let total = (crate::motion::duration::ENTER
        + crate::motion::duration::HOLD
        + crate::motion::duration::EXIT) as f32;
    if ms >= total {
        return None;
    }
    let theme = ui.theme;
    let style = text::META.weight(600.0);
    let chip = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S1), height: zero() },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: length(space::S1),
            bottom: length(space::S1),
        },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("confirm")
    .access(accesskit::Role::Status, words)
    .live(orca_ui::tree::Live::Polite)
    .look(Look {
        ground: Some(solid(theme.wash_strong)),
        corners: Corners::orca(radius::CONTROL),
        ..Look::default()
    })
    .children([
        Node::icon(Icon::Check, 14.0, theme.fg),
        Node::text(ui.fonts.shape(words, &style), style.line, theme.fg),
    ]);
    let chip = effect.apply(chip);
    Some(
        Node::new(Style {
            margin: Rect { left: auto(), ..Rect::zero() },
            padding: Rect { right: length(space::S1), ..Rect::zero() },
            display: Display::Flex,
            flex_shrink: 0.0,
            ..Style::default()
        })
        .name("add-felt")
        .inert()
        .child(chip),
    )
}

const ALL: &str = "Add all";
const MORE: &str = "Show more";
const TO_PLAYLIST: &str = "Add to playlist";
const NO_PLAYLISTS: &str = "You have no playlists Orca can add to.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_answer_fades_the_small_disc() {
        let mut motion = orca_ui::anim::Tweens::default();
        let start = std::time::Instant::now();
        motion.frame(start);
        assert_eq!(super::fade_mark(&mut motion, 42, 0.28, 0.0), (0.28, 0.0));
        assert_eq!(super::fade_mark(&mut motion, 42, 0.55, 1.0), (0.28, 0.0));
        let span = std::time::Duration::from_millis(crate::motion::duration::STATE as u64);
        motion.frame(start + span / 2);
        let (alpha, grey) = super::fade_mark(&mut motion, 42, 0.55, 1.0);
        assert!(alpha > 0.28 && alpha < 0.55 && grey > 0.0 && grey < 1.0);
        motion.frame(start + span * 2);
        assert_eq!(super::fade_mark(&mut motion, 42, 0.55, 1.0), (0.55, 1.0));
    }

    fn mark(name: &str, has: Has, you: bool) -> Mark {
        Mark { name: name.into(), hue: 0.0, has, you, picture: None }
    }

    #[test]
    fn marks_read_in_words_with_this_side_named_you() {
        let list = [
            mark("Bash", Has::Yes, true),
            mark("Friend", Has::Yes, false),
            mark("Sam", Has::No, false),
            mark("Kit", Has::Unknown, false),
        ];
        assert_eq!(
            says(&list),
            "Available for you and Friend. Unavailable for Sam. Not known yet for Kit."
        );
        assert_eq!(
            says(&[mark("A", Has::Other, false), mark("B", Has::Other, false)]),
            "Another version for A and B."
        );
    }

    #[test]
    fn three_names_are_joined_with_commas_and_and() {
        let list =
            [mark("A", Has::Yes, false), mark("B", Has::Yes, false), mark("C", Has::Yes, false)];
        assert_eq!(says(&list), "Available for A, B and C.");
    }

    #[test]
    fn rows_that_touch_the_list_are_the_ones_on_show() {
        let at = seen::Geometry {
            list: Some((100.0, 300.0)),
            content: Some(40.0),
            width: Some(320.0),
            tracks: None,
            pluses: Vec::new(),
            generation: 0,
            rows: vec![(0, 40.0, 60.0), (1, 90.0, 110.0), (2, 299.0, 319.0), (3, 300.0, 320.0)],
        };
        assert_eq!(seen::on_show(&at), [1, 2]);
        assert_eq!(at.offset(), Some(60.0));
    }
}

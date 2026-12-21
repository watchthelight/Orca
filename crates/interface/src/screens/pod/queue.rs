// <wtl> project: orca | file: crates/interface/src/screens/pod/queue.rs | author: watchthelight </wtl>
//! The Pod queue (pod/Queue.svelte, pod/TrackRow.svelte): the track that plays, then what comes
//! after it, in order, with the sum and the tools under them.
//!
//! The rows are a list that scrolls (`.queue__rows`: `overflow-y: auto`, the thin bar). Every
//! row is 56 pixels, so a long list builds only the rows near its view and stands a spacer of
//! the right height for each stretch it leaves out: what the bar shows, and where the others
//! stand, are the whole list's. A row is carried by its grip: the rows beside it make room for
//! it on the move curve, the list moves along when the pointer rests near its top or bottom
//! edge (`orca_ui::scroll::edge_speed`), and when it is let go every row travels from where it
//! was drawn to its place (`lib/drag.ts`, `lib/reflow.ts`). A row that left fades out where it
//! was.
//!
//! What can be done with a row shows on pointing or on the focus: use the other recording,
//! paste a link for a track the service does not have, move it to the top, remove it.
//!
//! Not drawn yet: the question before the queue is cleared, the dedication under a title and
//! the dimming of a row that waits for the host.

use std::cell::RefCell;
use std::collections::HashMap;

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, Shadow, solid};

use super::art::{Cover, framed};
use super::panel::scrolling;
use super::parts::{Tool, tool};
use super::standing::{balance_off, jump_off, others, queue_off};
use super::words;
use crate::controls::{Ui, mix};
use crate::field::{Field, Shape};
use crate::motion::{curve, duration};
use crate::pod::{Item, PodView};
use crate::theme::{radius, space, text};
use crate::transition::{Drawn, Reflow};
use crate::widgets::{Button, CLEAR, Kind, avatar_face, button};

/// The height of a row, which is the room a neighbour makes for a carried one.
pub const ROW: f32 = 56.0;

/// What a grip is called to a screen reader (`words.reorderHint`).
pub const REORDER: &str = "Drag to reorder";

/// The name of the box that scrolls: the window keeps its place under it.
pub const REGION: &str = "queue-rows";

/// How many rows beyond the view are built on each side, so that a scroll of a few frames
/// never shows a gap.
const BUFFER: f32 = 4.0;

/// How tall the form that pastes a link is: 4 above, the field of 36, 8 below.
const FORM: f32 = 48.0;

/// A row in the hand (`pod/Queue.svelte`, `drag`): the gap it is over, counted in rows, and
/// how far it is drawn from its place, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: String,
    pub to: usize,
    pub dy: f32,
}

/// The link being pasted for a row (`pod/Queue.svelte`, `attaching`): which row, the field the
/// link is typed in, what was said of the last try, and the width of the column the form stands
/// in, which the field's text room is worked out from.
#[allow(missing_debug_implementations)]
pub struct Attaching<'a> {
    pub item: &'a str,
    pub field: &'a RefCell<Field>,
    pub notice: Option<&'a str>,
    pub room: f32,
}

/// What the queue moves with: the rows' travel from list to list, and the row in the hand.
#[allow(missing_debug_implementations)]
pub struct Motion<'a> {
    pub reflow: &'a RefCell<Reflow>,
    pub held: Option<&'a Held>,
    pub attaching: Option<Attaching<'a>>,
    /// The rows with a change the host has not answered for longer than a moment: they step
    /// back (`row--waiting`).
    pub waiting: &'a std::collections::HashSet<String>,
    /// The question before the queue is cleared is on (`clearing`).
    pub clearing: bool,
    /// What a screen reader is told of the queue: the polite live region (`said`).
    pub said: &'a str,
    /// Rows somebody else just added or moved (`row--fresh`).
    pub fresh: &'a std::collections::HashSet<String>,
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

/// How far the list is scrolled when the pointer is at `y` in the window: `base` is the top of
/// the first upcoming row in the window when the list was not scrolled, `scroll` the offset
/// now. The top of the first upcoming row stands at `base - scroll`.
pub fn first_top(base: f32, scroll: f32) -> f32 {
    base - scroll
}

/// The rows to build, in the order of the whole list: those whose place, or the place they were
/// drawn at, is within `lo..hi` of the list's own pixels, and the rows `keep` names.
pub fn near(
    tops: &[f32],
    lo: f32,
    hi: f32,
    was: &dyn Fn(usize) -> Option<f32>,
    keep: &dyn Fn(usize) -> bool,
) -> Vec<bool> {
    let seen = |top: f32| top + ROW > lo && top < hi;
    tops.iter()
        .enumerate()
        .map(|(at, top)| seen(*top) || was(at).is_some_and(seen) || keep(at))
        .collect()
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
    pub const BALANCE: Key = key("queue.balance");
    pub const GRIP: Key = key("queue.grip");
    pub const SHIFT: Key = key("queue.shift");
    pub const REPEAT: Key = key("queue.repeat");
    /// The button that moves a row to the top, by the row's place.
    pub const TOP: Key = key("queue.top");
    /// The button that removes a row, by the row's place.
    pub const REMOVE: Key = key("queue.remove");
    /// The word button of a row (Use it, Paste link), by the row's place.
    pub const WORD: Key = key("queue.word");
    /// The field a link is pasted in.
    pub const LINK: Key = key("queue.link");
    /// The button that sends the pasted link.
    pub const LINK_GO: Key = key("queue.link-go");
    /// The button that closes the form for a link.
    pub const LINK_CANCEL: Key = key("queue.link-cancel");
    /// The button that clears the queue, once asked.
    pub const CLEAR_GO: Key = key("queue.clear-go");
    /// A row that left, fading, by the row's name.
    pub const LEAVE: Key = key("queue.leave");
}

/// What a row says under its title.
fn second(view: &PodView, item: &Item) -> String {
    if item.mine.lookup == "unavailable" {
        return words::unavailable_on(words::service(&view.player.provider));
    }
    if item.mine.lookup == "offered"
        && let Some(other) = &item.mine.other
    {
        return format!("Another recording was found: {}", other.title);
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

/// Where a row stands: the one that plays, one to come (by its place among those), or a copy of
/// a row that left, which fades where it was and is no control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Current,
    Upcoming(usize),
    Left,
}

impl Spot {
    /// The number the keys of the row's controls are made with.
    fn slot(self) -> u64 {
        match self {
            Self::Current => u64::MAX,
            Self::Upcoming(index) => index as u64,
            Self::Left => u64::MAX - 1,
        }
    }
}

/// Whether the row for this item shows a word button, and which: the other recording offered
/// for it, or the link to paste for a track the service does not have (`TrackRow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    UseIt,
    PasteLink,
}

/// The word button a row has (`pod/Queue.svelte`: `offered` shows Use it, `unavailable` shows
/// Paste link unless the player is the simulated one).
pub fn word_of(view: &PodView, item: &Item) -> Option<Word> {
    if item.mine.lookup == "offered" {
        Some(Word::UseIt)
    } else if item.mine.lookup == "unavailable" && view.player.provider != "simulated" {
        Some(Word::PasteLink)
    } else {
        None
    }
}

/// Whether a row has the buttons that move it to the top and remove it (`allowed && !isCurrent`,
/// and the one to the top only where it is not there yet).
pub fn tools_of(allowed: bool, spot: Spot) -> (bool, bool) {
    match spot {
        Spot::Upcoming(index) if allowed => (index > 0, true),
        _ => (false, false),
    }
}

/// What one row is built from.
struct Shown<'a> {
    view: &'a PodView,
    item: &'a Item,
    spot: Spot,
    cover: Option<Cover>,
    allowed: bool,
    drawn: Option<Drawn>,
    carried: bool,
    /// A change of this row waits for the host.
    waiting: bool,
    /// Somebody else just added or moved the row.
    fresh: bool,
}

/// The word button of a row (`.button--quiet.row__word`): 28 high, the small type at 600, in
/// the full ink.
fn word_button(ui: &mut Ui, key: Key, name: &'static str, words: &str) -> Node {
    let mut word = Button::new(key, name, Kind::Quiet, words);
    word.height = 28.0;
    word.style = text::META.weight(600.0);
    word.strong = true;
    button(ui, word)
}

/// One row: the cover, the words, what can be done with it, the time, who added it, and the
/// mark or the handle.
fn row(ui: &mut Ui, shown: Shown) -> Node {
    let Shown { view, item, spot, cover, allowed, drawn, carried, waiting, fresh } = shown;
    let theme = ui.theme;
    let current = spot == Spot::Current;
    let left = spot == Spot::Left;
    let slot = spot.slot();
    let id = sub(keys::ROW, slot);
    let (grip_key, top_key, remove_key, word_key) = (
        sub(keys::GRIP, slot),
        sub(keys::TOP, slot),
        sub(keys::REMOVE, slot),
        sub(keys::WORD, slot),
    );
    let state = if left { Default::default() } else { ui.state(id) };
    // `:hover` and `:focus-within`: a pointer on a button of the row is on the row.
    let near = !left && ui.near(id, &[grip_key, top_key, remove_key, word_key]);
    let tweens = &mut *ui.frame.tweens;
    let wash = if left {
        0.0
    } else {
        tweens.to(sub(id, 5), f32::from(u8::from(near)), duration::PRESS as f32, curve::standard)
    };
    let actions_in = if left {
        0.0
    } else {
        tweens.to(sub(id, 6), f32::from(u8::from(near)), duration::STATE as f32, curve::standard)
    };
    let dim = if left {
        0.0
    } else {
        tweens.to(sub(id, 7), f32::from(u8::from(waiting)), duration::STATE as f32, curve::standard)
    };
    let stepped_back = 1.0 - 0.5 * dim;
    let ground = if current {
        theme.wash_strong
    } else if fresh {
        theme.wash
    } else {
        mix(CLEAR, theme.wash, wash)
    };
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
    // Each line is cut with an ellipsis where it passes the room the row gives it; the cut
    // line says the whole of itself on pointing.
    let adder = crate::screens::pod::seat(view, item.added_by);
    let (to_top, remove) = tools_of(allowed, spot);
    let mut lines = vec![
        Node::ellipsis(item.track.title.clone(), ui.fonts, title_style, title_ink)
            .title(item.track.title.clone()),
        Node::ellipsis(by.clone(), ui.fonts, text::META, by_ink).title(by.clone()),
    ];
    if let Some(note) = &item.note {
        let style = text::META;
        lines.push(
            Node::ellipsis(words::note_in_queue(note), ui.fonts, style, theme.fg_soft)
                .title(note.clone()),
        );
    }
    let words_box = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children(lines);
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
    .look(Look { opacity: stepped_back, ..Look::default() })
    .children([picture, words_box]);
    // The button of a row that is not the one that plays says why it cannot be played now.
    let main = match jump_off(view).filter(|_| !current) {
        Some(why) => main.title(why),
        None => main,
    };

    // What can be done with a row shows on pointing or on the focus: the room is there all
    // along (`.row__actions`).
    let mut buttons = Vec::new();
    match word_of(view, item) {
        Some(Word::UseIt) => buttons.push(word_button(ui, word_key, "row-use", words::USE_IT)),
        Some(Word::PasteLink) => {
            buttons.push(word_button(ui, word_key, "row-paste", words::PASTE_LINK));
        }
        None => {}
    }
    if to_top {
        let label = words::move_to_top_of(&item.track.title);
        buttons.push(tool(ui, Tool::new(top_key, "row-top", Icon::Top, &label).size(32.0, 18.0)));
    }
    if remove {
        let label = words::remove_of(&item.track.title);
        buttons
            .push(tool(ui, Tool::new(remove_key, "row-remove", Icon::X, &label).size(32.0, 18.0)));
    }
    let actions = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        ..Style::default()
    })
    .name("row-actions")
    .look(Look { opacity: actions_in, ..Look::default() })
    .children(buttons);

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
    .look(Look { opacity: stepped_back, ..Look::default() })
    .child(Node::text(ui.fonts.shape(&clock, &time_style), time_style.line, time_ink));

    let mut parts = vec![main, actions, time];
    if let Some(adder) = &adder {
        parts.push(
            Node::new(Style {
                display: Display::Grid,
                size: Size { width: length(18.0), height: auto() },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .name("adder")
            .look(Look { opacity: stepped_back, ..Look::default() })
            .title(words::added_by(&adder.name))
            .access(accesskit::Role::Label, words::added_by(&adder.name))
            .child(avatar_face(
                ui,
                &format!("seat-{}", adder.id),
                &adder.name,
                adder.avatar.hue,
                18.0,
                view.faces.of(adder.id),
                false,
                true,
            )),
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
    let handle_look = Look { opacity: stepped_back, ..Look::default() };
    parts.push(if current {
        Node::new(handle).name("mark").look(handle_look).child(Node::icon(
            Icon::Bars,
            18.0,
            theme.fg,
        ))
    } else if allowed && !left {
        // The grip is drawn 24 by 32 and takes a press on 40 by 56: the whole height of its
        // row and the gaps on both sides of it, which belong to nothing else.
        let pointed = ui.state(grip_key).hover;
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
            .look(handle_look)
            .child(Node::icon(Icon::Grip, 18.0, mix(theme.fg_soft, theme.fg, pointed)))
            .child(
                Node::new(reach)
                    .name("grip-reach")
                    .key(grip_key)
                    .carry_in(REGION)
                    .title(REORDER)
                    .access(accesskit::Role::Button, REORDER),
            )
    } else {
        Node::new(handle).name("mark").look(handle_look)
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
    .look(look)
    .children(parts);
    if left {
        return node.inert();
    }
    let mut node = node
        .key(id)
        .double()
        .walks()
        .busy(waiting)
        .description(words::ROW_KEYS)
        .access(accesskit::Role::ListItem, item.track.title.clone());
    if waiting {
        node = node.title(words::WAITING_FOR_HOST);
    }
    // Above the rows after it, still cut at the edge of the list.
    if carried { node.raised() } else { node }
}

/// The form that pastes a link for a row (`li.attach`): the field, the button that sends it and
/// the one that closes the form, and under them what the last try said.
fn form(ui: &mut Ui, view: &PodView, attaching: &Attaching) -> Node {
    let theme = ui.theme;
    let service = words::service(&view.player.provider);
    let label = words::link_field(service);
    let go_style = text::STRONG;
    let go_width = ui.fonts.shape(words::USE_LINK, &go_style).width + 2.0 * space::S4 + 2.0;
    // The form's width: the column less the form's own padding and the bar's room, and the
    // field's what the two buttons and the gaps leave.
    let inside = attaching.room - (40.0 + space::S2 + space::S3) - space::S2 - 10.0;
    let field_room = inside - go_width - 32.0 - 2.0 * space::S2;
    let mut field = attaching.field.borrow_mut().node_shaped(
        ui,
        keys::LINK,
        "attach-field",
        &label,
        &label,
        Shape {
            height: 36.0,
            left: space::S3,
            room: Some(field_room - 2.0 - space::S3 - space::S3),
        },
    );
    field.style.size.width = auto();
    field.style.flex_grow = 1.0;
    field.style.flex_shrink = 1.0;
    field.style.flex_basis = percent(0.0);
    field.style.min_size.width = zero();
    let go = button(ui, Button::new(keys::LINK_GO, "attach-go", Kind::Line, words::USE_LINK));
    let cancel = tool(
        ui,
        Tool::new(keys::LINK_CANCEL, "attach-cancel", Icon::X, words::CANCEL).size(32.0, 18.0),
    );
    let mut lines = vec![
        Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            gap: Size { width: length(space::S2), height: zero() },
            ..Style::default()
        })
        .name("attach-form")
        .children([field, go, cancel]),
    ];
    if let Some(said) = attaching.notice {
        lines.push(
            Node::paragraph(said, text::META, theme.fg_soft, Align::Start)
                .access(accesskit::Role::Status, said)
                .live(orca_ui::tree::Live::Polite),
        );
    }
    Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S1) },
        padding: Rect {
            left: length(40.0 + space::S2 + space::S3),
            right: length(space::S2),
            top: length(space::S1),
            bottom: length(space::S2),
        },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("attach")
    .children(lines)
}

/// A gap in the list where rows that are not built would stand.
fn spacer(height: f32) -> Node {
    Node::new(Style {
        size: Size { width: auto(), height: length(height) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("queue-spacer")
    .inert()
}

/// What the queue keeps from one frame to the next: the rows it built, which a row that leaves
/// is drawn again from, and the copies that fade out.
#[derive(Default)]
struct Kept {
    items: HashMap<u64, Item>,
    leaving: Vec<Leaving>,
}

struct Leaving {
    id: u64,
    item: Item,
    /// Where it was drawn when it left, in the list's own pixels.
    top: f32,
}

/// The rows of the list, built for the view the list is in: the rows near it, with a spacer for
/// each stretch of rows left out, the form for a link after the row it is for, and the copies
/// of rows that left, fading where they were.
fn rows(
    ui: &mut Ui,
    view: &PodView,
    thumb: &dyn Fn(&Item) -> Option<Cover>,
    motion: &Motion,
    allowed: bool,
) -> Node {
    let current = view.queue.current.as_ref();
    let upcoming = &view.queue.upcoming;
    let all: Vec<&Item> = current.into_iter().chain(upcoming.iter()).collect();
    let first = usize::from(current.is_some());

    // Where each row stands in the layout. The form for a link is a part of the list too: the
    // rows after it stand lower by its height.
    let form_at = motion
        .attaching
        .as_ref()
        .and_then(|attaching| all.iter().position(|item| item.id == attaching.item));
    let tops: Vec<f32> = (0..all.len())
        .map(|at| at as f32 * ROW + if form_at.is_some_and(|form| at > form) { FORM } else { 0.0 })
        .collect();
    let places: Vec<(u64, f32)> =
        all.iter().zip(&tops).map(|(item, top)| (row_id(&item.id), *top)).collect();

    // While one is in the hand the others rest aside for it, and when the list changes each
    // row travels from where it was drawn.
    let held = motion.held.and_then(|held| {
        let from = upcoming.iter().position(|item| item.id == held.id)?;
        Some((from, held))
    });
    let beside = |id: u64| {
        held.and_then(|(from, held)| {
            let index = places.iter().position(|place| place.0 == id)?.checked_sub(first)?;
            Some(make_room(index, from, held.to, ROW))
        })
        .unwrap_or(0.0)
    };
    let carried = held.map(|(_, held)| (row_id(&held.id), held.dy));

    // The rows near the view, from where the list stands and where it is going, and the rows
    // that are still on their way from a place that was in view.
    let (offset, target) = ui.frame.scroll_of(key(REGION));
    let lo = offset.min(target) - BUFFER * ROW;
    let hi = offset.max(target) + ui.frame.size.1 + BUFFER * ROW;
    // The row that has the keyboard's focus and its neighbours are built, so the arrows and Tab
    // have somewhere to go whatever the view shows.
    let row_key = |at: usize| match at.checked_sub(first) {
        Some(index) => sub(keys::ROW, index as u64),
        None => sub(keys::ROW, u64::MAX),
    };
    let focused = ui.frame.focused.and_then(|key| (0..all.len()).find(|at| row_key(*at) == key));
    let mut flow = motion.reflow.borrow_mut();
    let built = near(&tops, lo, hi, &|at| flow.drawn_top(places[at].0), &|at| {
        form_at == Some(at)
            || carried.is_some_and(|(id, _)| id == places[at].0)
            || focused.is_some_and(|focus| at.abs_diff(focus) <= 2)
    });
    let drawn =
        flow.play_beside(ui.frame.tweens, keys::SHIFT, &places, &|at| built[at], &beside, carried);

    // A row that left fades out where it was drawn, and takes no room.
    let gone = std::mem::take(&mut flow.gone);
    let kept = flow.memo.of::<Kept>();
    for (id, top) in gone {
        if let Some(item) = kept.items.remove(&id) {
            kept.leaving.retain(|other| other.id != id);
            ui.frame.tweens.set(sub(keys::LEAVE, id), 1.0);
            kept.leaving.push(Leaving { id, item, top });
        }
    }
    kept.items.clear();

    let mut children = Vec::new();
    let mut gap = 0.0;
    for (at, item) in all.iter().enumerate() {
        if !built[at] {
            gap += ROW;
            continue;
        }
        if gap > 0.0 {
            children.push(spacer(gap));
            gap = 0.0;
        }
        kept.items.insert(places[at].0, (*item).clone());
        let spot = match at.checked_sub(first) {
            Some(index) => Spot::Upcoming(index),
            None => Spot::Current,
        };
        let cover = thumb(item);
        let is_held = carried.is_some_and(|(id, _)| id == places[at].0);
        children.push(row(
            ui,
            Shown {
                view,
                item,
                spot,
                cover,
                allowed,
                drawn: drawn.get(at).copied(),
                carried: is_held,
                waiting: motion.waiting.contains(&item.id),
                fresh: motion.fresh.contains(&item.id),
            },
        ));
        if form_at == Some(at)
            && let Some(attaching) = &motion.attaching
        {
            children.push(form(ui, view, attaching));
        }
    }
    if gap > 0.0 {
        children.push(spacer(gap));
    }
    let mut left = Vec::new();
    kept.leaving.retain(|gone| {
        let faded =
            ui.frame.tweens.to(sub(keys::LEAVE, gone.id), 0.0, duration::EXIT as f32, curve::exit);
        if faded <= 0.001 {
            return false;
        }
        left.push((gone.item.clone(), gone.top, faded));
        true
    });
    for (item, top, faded) in left {
        let cover = thumb(&item);
        let mut copy = row(
            ui,
            Shown {
                view,
                item: &item,
                spot: Spot::Left,
                cover,
                allowed,
                drawn: Some(Drawn { id: 0, dy: 0.0, opacity: faded }),
                carried: false,
                waiting: false,
                fresh: false,
            },
        );
        copy.style.position = Position::Absolute;
        copy.style.inset =
            Rect { left: length(0.0), right: length(0.0), top: length(top), bottom: auto() };
        children.push(copy);
    }
    scrolling(
        ui,
        Node::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            padding: Rect { bottom: length(space::S2), ..Rect::zero() },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name(REGION)
        .children(children),
    )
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
        Tool::new(keys::ADD, "queue-add", Icon::Plus, words::ADD_TRACKS_LABEL)
            .off(!allowed)
            .titled(reason.unwrap_or(words::ADD_TRACKS_LABEL)),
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
        // The list is gone: the next one is new, and nothing travels into it.
        *motion.reflow.borrow_mut() = Reflow::default();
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
        rows(ui, view, thumb, motion, allowed)
    };

    // The question stands where the sum does, while it is on (`clearing`).
    let sum = if motion.clearing && allowed {
        words::CLEAR_QUESTION.to_owned()
    } else if upcoming.is_empty() {
        String::new()
    } else {
        words::summary(upcoming.len(), words::minutes(view.queue.upcoming_ms))
    };
    let sum_style = text::META.tabular();
    let mut foot =
        vec![Node::text(ui.fonts.shape(&sum, &sum_style), sum_style.line, theme.fg_soft)];
    if allowed {
        let mut tools = Vec::new();
        if motion.clearing {
            let mut go = Button::new(keys::CLEAR_GO, "clear-go", Kind::Quiet, words::CLEAR_QUEUE);
            go.style = text::META;
            tools.push(button(ui, go));
        }
        if !upcoming.is_empty() || motion.clearing {
            // One button in one place for both words: it is as wide as the wider, and what
            // stands under the pointer after "Clear queue" was pressed is "Cancel".
            let said = if motion.clearing { words::CANCEL } else { words::CLEAR_QUEUE };
            let mut swap = Button::new(keys::CLEAR, "clear-queue", Kind::Quiet, said);
            swap.style = text::META;
            let wider = [words::CLEAR_QUEUE, words::CANCEL]
                .iter()
                .map(|word| ui.fonts.shape(word, &text::META).width)
                .fold(0.0_f32, f32::max);
            let mut swap = button(ui, swap);
            swap.style.size.width = length(wider + 2.0 * space::S2 + 2.0);
            tools.push(swap);
        }
        tools.push(tool(
            ui,
            Tool::new(keys::SHUFFLE, "shuffle", Icon::Shuffle, words::SHUFFLE)
                .size(32.0, 18.0)
                .off(upcoming.len() < 2),
        ));
        // Balance: scales. It stays where Shuffle is, off with its reason as the tooltip.
        let off = balance_off(view);
        tools.push(tool(
            ui,
            Tool::new(keys::BALANCE, "balance", Icon::Balance, words::BALANCE)
                .size(32.0, 18.0)
                .off(off.is_some())
                .titled(off.unwrap_or(words::BALANCE_HINT)),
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
    .children([head, body, foot, announce(motion.said)])
}

/// The polite live region of the queue: nothing to see, and what it holds is said as it
/// changes (`<p class="sr" aria-live="polite">`).
fn announce(said: &str) -> Node {
    Node::new(Style {
        position: Position::Absolute,
        size: Size { width: length(0.0), height: length(0.0) },
        ..Style::default()
    })
    .name("queue-said")
    .inert()
    .live(orca_ui::tree::Live::Polite)
    .access(accesskit::Role::Status, said)
}

#[cfg(test)]
mod tests {
    use super::{ROW, Spot, Word, first_top, gap_at, landing, make_room, near, tools_of, word_of};
    use crate::pod::{Item, Mine, PodView};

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

    #[test]
    fn the_gap_stays_right_when_the_list_has_been_scrolled() {
        // The first upcoming row stood at 140 when the list was at its top. Scrolled by 300,
        // it is above the list, at -160, and the row that stands at 140 + 7 * 56 is at the top
        // of the view: a pointer there is over the gap before row 8, read from the places the
        // layout gives and not from where the rows were drawn.
        let base = 140.0;
        let scroll = 300.0;
        let top = first_top(base, scroll);
        assert_eq!(top, -160.0);
        let pointer = 140.0 + 7.0 * ROW - scroll + ROW / 2.0 + 1.0;
        assert_eq!(gap_at(pointer - top, 500), 8);
        // Unscrolled, the same pointer is over another gap.
        assert_eq!(gap_at(pointer - first_top(base, 0.0), 500), 2);
        // A long queue is not cut off: the last gap is the number of rows.
        assert_eq!(gap_at(500.0 * ROW + 40.0, 500), 500);
    }

    #[test]
    fn only_rows_near_the_view_are_built_and_the_held_one_always() {
        let tops: Vec<f32> = (0..500).map(|index| index as f32 * ROW).collect();
        let none = |_: usize| None;
        let built = near(&tops, 0.0, 400.0, &none, &|at| at == 300);
        let which: Vec<usize> = built.iter().enumerate().filter(|b| *b.1).map(|b| b.0).collect();
        // 400 pixels is rows 0 to 7 (row 7 starts at 392), and the row in the hand.
        assert_eq!(which, [0, 1, 2, 3, 4, 5, 6, 7, 300]);
        // A row that was drawn in view and travels away is built while it does.
        let was = |at: usize| (at == 400).then_some(100.0);
        assert!(near(&tops, 0.0, 400.0, &was, &|_| false)[400]);
        // A row that ends just above the view is not.
        assert!(!near(&tops, 56.0, 400.0, &none, &|_| false)[0]);
        assert!(near(&tops, 55.0, 400.0, &none, &|_| false)[0]);
    }

    fn item(lookup: &str) -> Item {
        Item { mine: Mine { lookup: lookup.into(), ..Mine::default() }, ..Item::default() }
    }

    fn view(provider: &str) -> PodView {
        let mut view = PodView::default();
        view.player.provider = provider.into();
        view
    }

    #[test]
    fn a_row_offers_the_other_recording_or_a_link_to_paste_as_the_page_does() {
        assert_eq!(word_of(&view("spotify"), &item("offered")), Some(Word::UseIt));
        assert_eq!(word_of(&view("spotify"), &item("unavailable")), Some(Word::PasteLink));
        assert_eq!(word_of(&view("simulated"), &item("unavailable")), None);
        assert_eq!(word_of(&view("simulated"), &item("offered")), Some(Word::UseIt));
        assert_eq!(word_of(&view("spotify"), &item("found")), None);
    }

    #[test]
    fn the_buttons_to_the_top_and_to_remove_are_for_rows_to_come_in_a_queue_that_is_open() {
        // The first row is at the top already.
        assert_eq!(tools_of(true, Spot::Upcoming(0)), (false, true));
        assert_eq!(tools_of(true, Spot::Upcoming(3)), (true, true));
        assert_eq!(tools_of(false, Spot::Upcoming(3)), (false, false));
        assert_eq!(tools_of(true, Spot::Current), (false, false));
        assert_eq!(tools_of(true, Spot::Left), (false, false));
    }
}

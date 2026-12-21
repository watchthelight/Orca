// <wtl> project: orca | file: crates/interface/src/screens/pod/mod.rs | author: watchthelight </wtl>
//! The Pod while it is open (screens/Pod.svelte): the people along the top, the track that
//! plays with its cover and the queue beside it, and playback along the lower edge.
//!
//! The panels that can stand beside the stage in place of the queue (add tracks, sync, the
//! phone, chat) belong to other parts of the interface: `pod` takes the panel already built
//! and puts it where the page puts it, over the queue, which stays under it and out of sight.

use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Look, Node, solid};

use crate::controls::Ui;
use crate::pod::{Item, Participant, PodView};
use crate::theme::{BAR_HEIGHT, Theme, space};

pub mod add;
pub mod art;
pub mod chat;
pub mod controls;
pub mod found;
pub mod library;
pub mod lines;
pub mod lyrics;
pub mod news;
pub mod panel;
pub mod parts;
pub mod people;
pub mod phone;
pub mod queue;
pub mod recap;
pub mod stage;
pub mod standing;
pub mod sync;
pub mod voice;
pub mod words;

pub use art::Cover;
pub use standing::Telemetry;

/// What stands beside the stage in place of the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Add,
    Sync,
    Voice,
    Control,
    Chat,
    /// Synced lyrics (decision 0029).
    Lyrics,
}

/// What the Pod screen is built from.
#[allow(missing_debug_implementations)]
pub struct Pod<'a> {
    pub view: &'a PodView,
    pub telemetry: Option<&'a Telemetry>,
    /// How long ago the view arrived, so a playing track's position is where it has got to.
    pub elapsed_ms: u64,
    /// The cover of an item, for the stage and for its row.
    pub art: &'a dyn Fn(&Item) -> Option<Cover>,
    /// The queue is shown (the listener's choice, kept in the profile).
    pub queue_shown: bool,
    /// The panel that stands beside the stage, if one does.
    pub panel_open: Option<Panel>,
    /// The newest chat line seen with the chat open.
    pub chat_seen: u64,
    /// Where the person holds the position knob, in milliseconds, until the Pod has followed.
    pub scrub_ms: Option<u64>,
    /// The volume the person is setting, 0 to 1, until the player reports it.
    pub level: Option<f32>,
    /// How the queue's rows move about the list, and the row in the hand.
    pub motion: &'a queue::Motion<'a>,
    /// What the people row holds that the view does not: the guest's menu and the questions.
    pub row: people::Row<'a>,
    /// The player the Pod uses can be opened from the stage's trouble line.
    pub can_open_player: bool,
    /// The cover the stage shows while one track's cover gives way to the next's, in place of
    /// the current item's own (`Some(None)`: no cover at all). The queue's rows keep their own.
    pub stage_art: Option<Option<Cover>>,
    /// The stage's heart, for a track on the listener's own Spotify or TIDAL.
    pub heart: Option<&'a stage::Heart>,
    /// The reactions whose answer is late (`aria-busy`, dimmed): shown as waiting.
    pub reacting: [bool; 4],
    /// The note on the track that started, while it is shown.
    pub dedication: &'a [stage::Dedication],
    /// The names of the stage that are giving way to the new ones.
    pub crossing: Option<&'a stage::Crossing>,
    /// The shell can show lyrics (3.0): the lyrics button is in the controls. Off, the Pod
    /// screen is the one 2.5.6 draws.
    pub lyrics: bool,
    /// There are no synced lyrics for the track: the button is off and says so.
    pub lyrics_none: bool,
}

impl Pod<'_> {
    /// A column stands beside the stage: the queue or a panel.
    pub fn beside(&self) -> bool {
        self.queue_shown || self.panel_open.is_some()
    }

    /// Lines said by others since the chat was last open.
    pub fn unread(&self) -> usize {
        if self.panel_open == Some(Panel::Chat) {
            return 0;
        }
        self.view
            .chat
            .iter()
            .filter(|line| line.n > self.chat_seen && line.who != self.view.you)
            .count()
    }
}

/// The person in a seat.
pub fn seat(view: &PodView, id: u8) -> Option<&Participant> {
    view.host.iter().chain(view.guests.iter()).find(|person| person.id == id)
}

/// The height of the people row (pod/People.svelte) and of the controls (pod/Controls.svelte:
/// a line and 12 over the slider's 20, the row of 60, and 8 under it).
const PEOPLE: f32 = 56.0;
const CONTROLS: f32 = 1.0 + 12.0 + 20.0 + 60.0 + 8.0;

/// The Pod screen, in the window of this size under a title bar of `bar` pixels. `panel` is
/// the built panel for `p.panel_open`.
pub fn pod(ui: &mut Ui, p: &Pod, panel: Option<Node>, bar: f32) -> Node {
    let theme = ui.theme;
    let (window_w, window_h) = ui.frame.size;
    // In a wide window the player keeps to a width a row can still be read across.
    let width = window_w.min(1280.0_f32.max(1.6 * window_h));
    let screen_h = window_h - bar;
    // The main part's own box, which the cover and the queue are sized from (`cqw`, `cqh`).
    let main_w = width - 2.0 * space::S6;
    let main_h = screen_h - PEOPLE - CONTROLS - space::S2 - space::S5;
    let beside = p.beside();
    let room = (main_h - 118.0).max(160.0);
    let first = if beside { (0.46 * main_w).min(room) } else { (0.70 * main_w).min(room) };
    let frame_h = main_h
        - space::S5
        - stage::names_height_with(ui, p.view, p.can_open_player, first, p.dedication);
    let side = first.min(frame_h);

    let current = match &p.stage_art {
        Some(chosen) => chosen.clone(),
        None => p.view.queue.current.as_ref().and_then(|item| (p.art)(item)),
    };
    let stage = stage::stage(
        ui,
        p.view,
        current,
        side,
        first,
        stage::Beside {
            can_open: p.can_open_player,
            heart: p.heart,
            waiting: p.reacting,
            dedication: p.dedication,
            crossing: p.crossing,
        },
    );

    let mut columns = vec![stage];
    if beside {
        let rule = Node::new(Style {
            position: Position::Absolute,
            inset: Rect { left: length(0.0), top: length(0.0), bottom: length(0.0), right: auto() },
            size: Size { width: length(1.0), height: length(main_h) },
            ..Style::default()
        })
        .name("beside-rule")
        .inert()
        .look(Look { ground: Some(solid(theme.rule_soft)), ..Look::default() });
        let cell = Style {
            display: Display::Grid,
            grid_row: line(1),
            grid_column: line(1),
            min_size: Size { width: zero(), height: zero() },
            size: Size { width: auto(), height: percent(1.0) },
            ..Style::default()
        };
        let mut stack = vec![rule];
        let shows_panel = panel.is_some();
        let thumb = |item: &Item| (p.art)(item);
        let list = queue::queue(ui, p.view, &thumb, p.motion);
        if let Some(panel) = panel {
            stack.push(Node::new(cell.clone()).name("panel").child(panel));
        }
        let mut queue_cell = Node::new(cell).name("queue-cell").child(list);
        if shows_panel {
            queue_cell = queue_cell.look(Look { opacity: 0.0, ..Look::default() }).inert();
        }
        stack.push(queue_cell);
        columns.push(
            Node::new(Style {
                display: Display::Grid,
                grid_template_rows: vec![minmax(zero(), fr(1.0))],
                grid_template_columns: vec![minmax(zero(), fr(1.0))],
                border: Rect { left: length(1.0), ..Rect::zero() },
                padding: Rect { left: length(space::S5), ..Rect::zero() },
                min_size: Size { width: zero(), height: zero() },
                size: Size { width: auto(), height: length(main_h) },
                ..Style::default()
            })
            .name("beside")
            .children(stack),
        );
    }
    let mut split_style = Style {
        display: Display::Grid,
        grid_template_columns: if beside {
            vec![length(first), minmax(zero(), fr(1.0))]
        } else {
            vec![length(first)]
        },
        grid_template_rows: vec![length(main_h)],
        gap: Size { width: length(space::S8), height: zero() },
        size: Size { width: length(main_w), height: length(main_h) },
        ..Style::default()
    };
    if !beside {
        split_style.justify_content = JustifyContent::CENTER;
    }
    let split = Node::new(split_style).name("split").children(columns);

    let main = Node::new(Style {
        padding: Rect {
            left: length(space::S6),
            right: length(space::S6),
            top: length(space::S2),
            bottom: length(space::S5),
        },
        size: Size { width: auto(), height: length(main_h + space::S2 + space::S5) },
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name("main")
    .child(split);

    let people = people::people(ui, p.view, &p.row);
    let controls = controls::controls(ui, p);
    let column = Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![auto(), minmax(zero(), fr(1.0)), auto()],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        size: Size { width: length(width), height: length(screen_h) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("pod")
    .children([people, main, controls]);
    Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::CENTER,
        size: Size { width: percent(1.0), height: percent(1.0) },
        ..Style::default()
    })
    .name("pod-screen")
    .child(column)
}

/// The height of the title bar the screen stands under.
pub const BAR: f32 = BAR_HEIGHT;

/// The colours while the artwork of the track that plays is the window's environment
/// (tokens.css, `[data-env="luminous"]`): the pale foreground over the darkened cover.
pub fn luminous(base: &Theme) -> Theme {
    use orca_ui::tree::{hex, rgba};
    let fg = hex(0xf7f2e9);
    Theme {
        ink: crate::sky::Ink::Pale,
        fg,
        fg_soft: rgba(247, 242, 233, 0.85),
        rule: rgba(255, 255, 255, 0.22),
        rule_soft: rgba(255, 255, 255, 0.12),
        solid: hex(0xf4efe5),
        solid_hover: hex(0xffffff),
        solid_press: hex(0xe4dfd4),
        on_solid: hex(0x1f262a),
        wash: rgba(255, 255, 255, 0.08),
        wash_strong: rgba(255, 255, 255, 0.15),
        lift: rgba(255, 255, 255, 0.06),
        lift_hover: rgba(255, 255, 255, 0.12),
        panel: rgba(24, 29, 32, 0.5),
        menu: rgba(24, 29, 32, 1.0),
        shadow: rgba(0, 0, 0, 0.3),
        spotify: fg,
        tidal: fg,
        youtube_music: fg,
        qobuz: fg,
        apple_music: fg,
        presence: hex(0xb9c4a6),
        ..*base
    }
}

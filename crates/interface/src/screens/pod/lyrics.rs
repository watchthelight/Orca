// <wtl> project: orca | file: crates/interface/src/screens/pod/lyrics.rs | author: watchthelight </wtl>
//! The lyrics panel (docs/decisions/0029-synced-lyrics-from-lrclib.md): one of the panels beside
//! the Pod's stage, in the queue's place like the chat. Its head is the chat's head, its list
//! scrolls by itself so that the line being sung stays in the middle and is lit, and its foot is
//! the switch that turns lyrics on and off (the sync panel's switch).
//!
//! Where the line is comes from the Pod's own position, the same one the stage and the seek bar
//! carry, so every member of a Pod sees the same line (`orca_lyrics::carried` carries a view's
//! position forward). The panel is a function of its inputs: which line is current, and how long
//! ago that changed, which gives the move of the list and the lighting of the line. The motion
//! is the app's own: the list moves like rows moving to new places (`duration::MOVE`, the
//! standard curve) and a line lights like a control changing state (`duration::STATE`). A
//! listener who asked Windows for less motion gets the end of both at once.
//!
//! The list is a scrolling region named [`LIST`]: the window keeps its place, so a listener who
//! scrolls by hand moves it, and [`Lyrics::scroll`] is where the window puts it when the line
//! changes. Nothing is shown for a track with no synced lyrics, apart from one quiet line that
//! says so, because a panel that stays empty without a word reads as broken.

use orca_lyrics::Lines;
use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::text::Style as Type;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Live, Look, Node, solid};

use super::BAR;
use super::panel::{head, room, shape};
use crate::controls::{Ui, mix};
use crate::motion::{Curve, duration, ease};
use crate::strings::lyrics as words;
use crate::theme::{space, text};
use crate::widgets::CLEAR;

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("lyrics.back");
    pub const SWITCH: Key = key("lyrics.switch");
}

/// The name of the scrolling list, which the window keeps the place of.
pub const LIST: &str = "lyrics-list";

/// A made-up track's lines for the laboratory states and the tests: a nursery rhyme with no
/// owner, timed every four seconds, with a pause between the verses.
pub mod fixture {
    use orca_lyrics::Lines;

    const FIRST: &[&str] = &[
        "Twinkle, twinkle, little star,",
        "How I wonder what you are!",
        "Up above the world so high,",
        "Like a diamond in the sky.",
    ];
    const SECOND: &[&str] = &[
        "When the blazing sun is gone,",
        "When he nothing shines upon,",
        "Then you show your little light,",
        "Twinkle, twinkle, all the night.",
    ];
    const THIRD: &[&str] = &[
        "Then the traveller in the dark,",
        "Thanks you for your tiny spark,",
        "He could not see which way to go,",
        "If you did not twinkle so.",
    ];
    /// The first verses come back as a chorus, so the song is longer than a window.
    const VERSES: [&[&str]; 6] = [FIRST, SECOND, THIRD, FIRST, SECOND, FIRST];

    /// The LRC text of the rhyme.
    pub fn text() -> String {
        let mut out = String::new();
        let mut at = 8_000u32;
        for verse in VERSES {
            for words in verse {
                let (minutes, seconds, hundredths) = (at / 60_000, at / 1000 % 60, at % 1000 / 10);
                out.push_str(&format!("[{minutes:02}:{seconds:02}.{hundredths:02}] {words}\n"));
                at += 4_000;
            }
            out.push_str(&format!("[{:02}:{:02}.00]\n", at / 60_000, at / 1000 % 60));
            at += 2_000;
        }
        out
    }

    pub fn lines() -> Lines {
        Lines::parse(&text()).expect("the fixture is lyrics")
    }
}

/// The type of a lyric: the scale's heading.
pub const LINE: Type = text::HEADING;
/// Between two lines.
pub const GAP: f32 = space::S3;
/// A pause between verses has no words and this height.
pub const PAUSE: f32 = space::S4;
/// The room above the first line and below the last, as the chat's list has.
pub const PAD: f32 = space::S3;
/// The foot: the switch's row and the room over it.
pub const FOOT: f32 = 32.0 + space::S2;
/// The head's height.
pub const HEAD: f32 = 40.0;
/// How much of the ink a line that is not current wears.
const UNLIT: f32 = 0.62;

/// Greedy line breaking: words are put on a row until the next one would not fit. A word wider
/// than a row is cut where it must.
fn wrap(ui: &Ui, words: &str, style: &Type, width: f32) -> Vec<String> {
    let fits = |text: &str| ui.fonts.shape(text, style).width <= width;
    let mut rows: Vec<String> = Vec::new();
    let mut row = String::new();
    for word in words.split_whitespace() {
        let joined = if row.is_empty() { word.to_owned() } else { format!("{row} {word}") };
        if fits(&joined) {
            row = joined;
            continue;
        }
        if !row.is_empty() {
            rows.push(std::mem::take(&mut row));
        }
        let mut rest = word.to_owned();
        while !fits(&rest) && rest.chars().count() > 1 {
            let mut cut = rest.chars().count() - 1;
            let mut head: String = rest.chars().take(cut).collect();
            while cut > 1 && !fits(&head) {
                cut -= 1;
                head = rest.chars().take(cut).collect();
            }
            rest = rest.chars().skip(cut).collect();
            rows.push(head);
        }
        row = rest;
    }
    if !row.is_empty() {
        rows.push(row);
    }
    rows
}

/// The lines of one track broken into rows for one width, and where each stands in the list.
/// Making one shapes every word, so it is made once for a track and a width and kept.
#[derive(Clone, Debug)]
pub struct Plan {
    width: f32,
    at: Vec<u32>,
    rows: Vec<Vec<String>>,
    tops: Vec<f32>,
    heights: Vec<f32>,
    total: f32,
}

impl Plan {
    pub fn new(ui: &Ui, lines: &Lines, width: f32) -> Self {
        let mut plan = Self {
            width,
            at: Vec::new(),
            rows: Vec::new(),
            tops: Vec::new(),
            heights: Vec::new(),
            total: 0.0,
        };
        let mut top = PAD;
        for line in lines.as_slice() {
            let rows = wrap(ui, &line.text, &LINE, width);
            let height = if rows.is_empty() { PAUSE } else { rows.len() as f32 * LINE.line };
            plan.at.push(line.at_ms);
            plan.rows.push(rows);
            plan.tops.push(top);
            plan.heights.push(height);
            top += height + GAP;
        }
        plan.total = (top - GAP + PAD).max(0.0);
        plan
    }

    pub fn len(&self) -> usize {
        self.at.len()
    }

    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    /// How tall the whole list is.
    pub fn height(&self) -> f32 {
        self.total
    }

    /// The line a position falls on, as [`Lines::current`].
    pub fn current(&self, position_ms: u32) -> Option<usize> {
        self.at.partition_point(|at| *at <= position_ms).checked_sub(1)
    }

    /// The words of a line, on one row.
    pub fn words(&self, line: usize) -> String {
        self.rows.get(line).map(|rows| rows.join(" ")).unwrap_or_default()
    }

    /// How far the list is moved up to hold `line` in the middle of a viewport `viewport`
    /// tall: never above the first line and never past the last. With no line, the top.
    pub fn target(&self, line: Option<usize>, viewport: f32) -> f32 {
        let Some(line) = line.filter(|line| *line < self.len()) else { return 0.0 };
        let middle = self.tops[line] + self.heights[line] / 2.0;
        (middle - viewport / 2.0).clamp(0.0, (self.total - viewport).max(0.0))
    }
}

/// What the panel shows.
#[derive(Clone, Copy, Debug)]
pub enum Show<'a> {
    /// The switch is off.
    Off,
    /// On, with no track the service can be asked about.
    Idle,
    /// Asked and not answered. Nothing is said until the answer has taken longer than
    /// `motion::WAIT_MS`: `waited` says it has.
    Loading {
        waited: bool,
    },
    /// The service has none, or did not answer.
    NotFound,
    Found(&'a Plan),
}

/// Everything the panel is drawn from.
#[derive(Clone, Copy, Debug)]
pub struct Lyrics<'a> {
    pub show: Show<'a>,
    /// The Pod's position now, in milliseconds into the track.
    pub position_ms: u32,
    /// The line that was current before the one that is, while it still shows in the move.
    pub previous: Option<usize>,
    /// How long ago the current line began to be current, in milliseconds.
    pub since_ms: u32,
    pub reduced_motion: bool,
}

/// How far a movement of `ms` is after `since_ms`, from 0 to 1. A listener who asked for less
/// motion gets the end at once.
pub fn progress(since_ms: u32, ms: u32, curve: Curve, reduced: bool) -> f32 {
    if reduced || ms == 0 {
        return 1.0;
    }
    curve.at(f64::from(since_ms) / f64::from(ms)) as f32
}

impl Lyrics<'_> {
    fn plan(&self) -> Option<&Plan> {
        match self.show {
            Show::Found(plan) => Some(plan),
            _ => None,
        }
    }

    /// The line that is current.
    pub fn current(&self) -> Option<usize> {
        self.plan().and_then(|plan| plan.current(self.position_ms))
    }

    /// How far the list is moved up now in a viewport `viewport` tall: from where the previous
    /// line had it to where this line wants it, by the move's share of time.
    pub fn scroll(&self, viewport: f32) -> f32 {
        let Some(plan) = self.plan() else { return 0.0 };
        let to = plan.target(self.current(), viewport);
        let from = plan.target(self.previous, viewport);
        let moved = progress(self.since_ms, duration::MOVE, ease::STANDARD, self.reduced_motion);
        from + (to - from) * moved
    }

    /// What a screen reader is told, politely, when it changes: the line now being sung, the
    /// wait, or that there is nothing. `None` when there is nothing to say.
    pub fn announcement(&self) -> Option<String> {
        match self.show {
            Show::Found(plan) => {
                let line = plan.words(self.current()?);
                (!line.is_empty()).then_some(line)
            }
            Show::Loading { waited: true } => Some(words::LOADING.to_owned()),
            Show::Off | Show::Idle | Show::NotFound | Show::Loading { waited: false } => None,
        }
    }
}

fn with_alpha(colour: sk::Color4f, share: f32) -> sk::Color4f {
    sk::Color4f::new(colour.r, colour.g, colour.b, colour.a * share)
}

fn column() -> Style {
    Style { display: Display::Flex, flex_direction: FlexDirection::Column, ..Style::default() }
}

/// The switch row (the sync panel's switch): its name at the left, its track at the right.
fn switch(ui: &mut Ui, on: bool) -> Node {
    let theme = ui.theme;
    let state = ui.state(keys::SWITCH);
    let (border, ground, knob) = if on {
        (theme.solid, theme.solid, theme.on_solid)
    } else {
        (theme.rule, CLEAR, theme.fg_soft)
    };
    let dot = Node::new(Style {
        position: Position::Absolute,
        inset: Rect {
            left: length(4.0 + if on { 16.0 } else { 0.0 }),
            top: length(4.0),
            right: auto(),
            bottom: auto(),
        },
        size: Size { width: length(12.0), height: length(12.0) },
        ..Style::default()
    })
    .look(Look { ground: Some(solid(knob)), corners: Corners::Round(6.0), ..Look::default() });
    let track = Node::new(Style {
        size: Size { width: length(36.0), height: length(20.0) },
        border: Rect::length(1.0),
        flex_shrink: 0.0,
        ..Style::default()
    })
    .look(Look {
        ground: Some(solid(ground)),
        border: Some((1.0, border)),
        corners: Corners::Round(10.0),
        ..Look::default()
    })
    .child(dot);
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        size: Size { width: auto(), height: length(32.0) },
        margin: Rect { top: length(space::S2), ..Rect::zero() },
        ..Style::default()
    })
    .name("lyrics-switch")
    .title(words::SWITCH_TIP)
    .key(keys::SWITCH)
    .access(accesskit::Role::Switch, words::SWITCH)
    .toggled(on)
    .look(Look { outline: ui.focus_ring(state), ..Look::default() })
    .children([
        Node::text(ui.fonts.shape(words::SWITCH, &text::BODY), text::BODY.line, theme.fg),
        track,
    ])
}

/// A quiet message in the middle of the list.
fn message(ui: &Ui, said: &str) -> Node {
    Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::CENTER,
        justify_items: AlignItems::CENTER,
        padding: Rect { left: length(space::S6), right: length(space::S6), ..Rect::zero() },
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name("lyrics-message")
    .access(accesskit::Role::Status, said)
    .live(Live::Polite)
    .child(Node::paragraph(said, text::BODY, ui.theme.fg_soft, Align::Center))
}

/// The list: every line, the one being sung lit, in a scrolling region moved to `scroll`.
fn list(ui: &Ui, lyrics: &Lyrics<'_>, plan: &Plan, scroll: f32) -> Node {
    let theme = ui.theme;
    let current = lyrics.current();
    let lit = progress(lyrics.since_ms, duration::STATE, ease::STANDARD, lyrics.reduced_motion);
    let unlit = with_alpha(theme.fg, UNLIT);
    let mut lines = Vec::new();
    for line in 0..plan.len() {
        let colour = if Some(line) == current {
            mix(unlit, theme.fg, lit)
        } else if Some(line) == lyrics.previous {
            mix(theme.fg, unlit, lit)
        } else {
            unlit
        };
        let height = plan.heights[line];
        let rows = plan.rows[line]
            .iter()
            .map(|row| Node::text(ui.fonts.shape(row, &LINE), LINE.line, colour));
        lines.push(
            Node::new(Style {
                size: Size { width: auto(), height: length(height) },
                flex_shrink: 0.0,
                ..column()
            })
            .name(if Some(line) == current { "lyrics-lit" } else { "lyrics-line" })
            .children(rows),
        );
    }
    Node::new(Style {
        gap: Size { width: zero(), height: length(GAP) },
        padding: Rect { top: length(PAD), bottom: length(PAD), ..Rect::zero() },
        min_size: Size { width: zero(), height: zero() },
        ..column()
    })
    .name(LIST)
    .access(accesskit::Role::List, words::LIST)
    .children(lines)
    .scrolls(scroll)
    .scrollbar(theme.rule)
}

/// The viewport of the list in the column beside the stage: what the panel is as tall as, less
/// its head and its foot.
pub fn viewport(ui: &Ui) -> f32 {
    (room(ui, BAR).1 - HEAD - FOOT).max(0.0)
}

/// The width the lines are broken for.
pub fn width(ui: &Ui) -> f32 {
    room(ui, BAR).0
}

/// The lyrics panel. The list stands where the line being sung wants it ([`Lyrics::scroll`]):
/// the window moves it on from there.
pub fn lyrics(ui: &mut Ui, panel: &Lyrics<'_>) -> Node {
    let on = !matches!(panel.show, Show::Off);
    let top = head(ui, keys::BACK, words::CLOSE, words::TITLE, Vec::new());
    let middle = match panel.show {
        Show::Found(plan) => {
            let scroll = panel.scroll(viewport(ui));
            list(ui, panel, plan, scroll)
        }
        Show::Off => message(ui, words::OFF),
        Show::Idle => message(ui, words::IDLE),
        Show::Loading { waited: true } => message(ui, words::LOADING),
        // Nothing is shown for a track with no synced lyrics: the shell shuts the panel, and the
        // lyrics button says why it cannot open.
        Show::NotFound | Show::Loading { waited: false } => Node::new(Style {
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("lyrics-message"),
    };
    let mut parts = vec![top, middle, switch(ui, on)];
    if let (Show::Found(_), Some(line)) = (panel.show, panel.announcement()) {
        // One polite region holds the line that is current, so a screen reader says each line
        // as it comes and not the whole list.
        parts.push(
            Node::new(Style {
                position: Position::Absolute,
                size: Size { width: length(0.0), height: length(0.0) },
                ..Style::default()
            })
            .name("lyrics-live")
            .inert()
            .access(accesskit::Role::Status, line)
            .live(Live::Polite),
        );
    }
    shape("lyrics-panel", vec![auto(), minmax(zero(), fr(1.0)), auto()], parts)
}

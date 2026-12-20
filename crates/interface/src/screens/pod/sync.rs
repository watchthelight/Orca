// <wtl> project: orca | file: crates/interface/src/screens/pod/sync.rs | author: watchthelight </wtl>
//! The sync panel (pod/SyncPanel.svelte): the preset, the three settings that steer how the
//! players are held together, the follow switch and its buttons, and what the engine measured.
//! Every number is one the engine reported; one it did not measure says so.
//!
//! Not drawn yet: the line after diagnostics were copied, a list that has been scrolled, and
//! the stale dimming of the offset is drawn but its tooltip is not.

use orca_ui::anim::{Key, key, sub};
use orca_ui::sk;
use orca_ui::text::Style as TextStyle;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};
use serde::Deserialize;

use super::panel::{head, scrolling, shape};
use super::parts::{Slider, slider};
use super::standing::{Telemetry, Tuning, others};
use crate::controls::Ui;
use crate::pod::PodView;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, button, note};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("sync.back");
    pub const PRESET: Key = key("sync.preset");
    pub const THRESHOLD: Key = key("sync.threshold");
    pub const INTERVAL: Key = key("sync.interval");
    pub const OFFSET: Key = key("sync.offset");
    pub const FOLLOW: Key = key("sync.follow");
    pub const RESYNC: Key = key("sync.resync");
    pub const RESET_CLOCK: Key = key("sync.reset-clock");
    pub const RESTORE: Key = key("sync.restore");
    pub const EXPORT: Key = key("sync.export");
}

const TITLE: &str = "Sync";
const CLOSE: &str = "Close";
const NOT_MEASURED: &str = "Not measured";
const TRADE_OFF: &str =
    "Tighter sync means more corrections. Each correction is a short break in the sound.";
const REPORTED: &str =
    "Positions are the ones the players report. The sound at the speakers isn't measured.";
const RELAY_IGNORED: &str = "The invitation named a relay server that Orca doesn't use. The connection was made without it.";

/// The range of one setting (lib/pod.ts, Limit).
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Limit {
    pub least: f64,
    pub most: f64,
    pub step: f64,
}

/// The limits of the three settings the panel shows.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub threshold_ms: Limit,
    pub cooldown_ms: Limit,
    pub offset_ms: Limit,
}

/// The engine's presets and the limits of the settings (fixtures/pod/presets.json).
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Presets {
    pub balanced: Tuning,
    pub precision: Tuning,
    pub smooth: Tuning,
    pub limits: Limits,
}

impl Presets {
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Which preset these values are, offset aside (lib/pod.ts, presetOf).
    pub fn which(&self, t: &Tuning) -> &'static str {
        let same = |p: &Tuning| Tuning { offset_ms: 0, ..*p } == Tuning { offset_ms: 0, ..*t };
        if same(&self.balanced) {
            "balanced"
        } else if same(&self.precision) {
            "precision"
        } else if same(&self.smooth) {
            "smooth"
        } else {
            "custom"
        }
    }
}

/// JavaScript's `Math.round`: halves go up.
fn round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

fn ms(value: f64) -> String {
    format!("{} ms", round(value))
}

fn signed_ms(value: f64) -> String {
    let whole = round(value);
    format!("{}{} ms", if whole < 0 { "\u{2212}" } else { "+" }, whole.abs())
}

fn seconds(ms: f64) -> String {
    format!("{:.1} s", ms / 1000.0)
}

fn plus_minus(value: f64, spread: f64) -> String {
    let whole = round(value);
    format!(
        "{}{} \u{b1} {} ms",
        if whole < 0 { "\u{2212}" } else { "+" },
        whole.abs(),
        round(spread)
    )
}

const STALE: &str = "Last measured too long ago to trust.";

/// What a name in the list of measurements says when it is pointed at (`words.tips`).
fn tip_of(label: &str) -> Option<&'static str> {
    Some(match label {
        "Transport" => "How the two computers are connected.",
        "Latency" => "Round trip time of a message to the other side.",
        "Jitter" => "How much the round trip time varies.",
        "Offset range" => {
            "Highest minus lowest recent clock offset. Uneven network delays affect this value."
        }
        "Offset" => {
            "Difference between this computer's clock and the host's, measured over the connection."
        }
        "Drift" => "Your player's reported position minus the Pod's position.",
        "Player latency" => {
            "The time your player takes from the play command to playing, as measured."
        }
        _ => return None,
    })
}

fn path_name(kind: &str) -> &'static str {
    match kind {
        "direct" => "Direct",
        "local" => "Local network",
        "relayed" => "Relay",
        _ => "No path",
    }
}

fn line(ui: &Ui, words: &str, style: &TextStyle, ink: sk::Color4f) -> Node {
    Node::text(ui.fonts.shape(words, style), style.line, ink)
}

fn column(gap: f32, parts: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(gap) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children(parts)
}

/// A preset button: `.button--line` of 32 pixels in the body face, filled when it is the one
/// in use.
fn preset(ui: &mut Ui, index: u64, name: &'static str, words: &str, on: bool) -> Node {
    let mut b = Button::new(
        sub(keys::PRESET, index),
        name,
        if on { Kind::Solid } else { Kind::Line },
        words,
    );
    b.style = text::BODY;
    b.height = 32.0;
    b.pad = Some(space::S3);
    // A radio of the group of presets: the one in use is checked.
    button(ui, b).access(accesskit::Role::RadioButton, words).toggled(on)
}

/// One setting: its name and value over a slider.
fn setting(
    ui: &mut Ui,
    k: Key,
    name: &'static str,
    words: &str,
    shown: &str,
    value: f64,
    limit: Limit,
) -> Node {
    let theme = ui.theme;
    let value_style = TextStyle { line: 20.0, ..text::INSTRUMENT };
    let mut value_node = line(ui, shown, &value_style, theme.fg);
    value_node.style.margin = Rect { top: length(1.0), ..Rect::zero() };
    let top = Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::SPACE_BETWEEN,
        align_items: AlignItems::START,
        gap: Size { width: length(space::S4), height: zero() },
        size: Size { width: auto(), height: length(21.0) },
        ..Style::default()
    })
    .children([line(ui, words, &text::BODY, theme.fg), value_node]);
    let at = if limit.most > limit.least {
        ((value.clamp(limit.least, limit.most) - limit.least) / (limit.most - limit.least)) as f32
    } else {
        0.0
    };
    let bar =
        slider(ui, words, Slider { key: k, name, at, glide: false, quiet: false, off: false });
    let bar = Node::new(Style {
        display: Display::Grid,
        size: Size { width: auto(), height: length(20.0) },
        ..Style::default()
    })
    .child(bar);
    column(0.0, vec![top, bar])
}

/// The follow switch: its name and a track of 36 by 20 with a knob.
fn follow_switch(ui: &mut Ui, on: bool) -> Node {
    let theme = ui.theme;
    let state = ui.state(keys::FOLLOW);
    let (border, ground, knob) = if on {
        (theme.solid, theme.solid, theme.on_solid)
    } else {
        (theme.rule, crate::widgets::CLEAR, theme.fg_soft)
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
        ..Style::default()
    })
    .name("follow")
    .title("Off: Orca stops steering your player until this is turned on again.")
    .key(keys::FOLLOW)
    .access(accesskit::Role::Switch, "Follow the Pod")
    .toggled(on)
    .look(Look { outline: ui.focus_ring(state), ..Look::default() })
    .children([line(ui, "Follow the Pod", &text::BODY, theme.fg), track])
}

/// One cell of the measurements: 6 pixels over and under the line, and a rule under it.
fn cell(ui: &Ui, words: &str, style: &TextStyle, ink: sk::Color4f, end: bool, faded: bool) -> Node {
    let rule = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: length(0.0), right: length(0.0), bottom: length(0.0), top: auto() },
        size: Size { width: auto(), height: length(1.0) },
        ..Style::default()
    })
    .look(Look { ground: Some(solid(ui.theme.rule_soft)), ..Look::default() });
    Node::new(Style {
        position: Position::Relative,
        display: Display::Flex,
        justify_content: if end { JustifyContent::FLEX_END } else { JustifyContent::FLEX_START },
        padding: Rect { top: length(6.0), bottom: length(7.0), left: zero(), right: zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .look(Look { opacity: if faded { 0.5 } else { 1.0 }, ..Look::default() })
    .children([line(ui, words, style, ink), rule])
}

fn facts(ui: &Ui, view: &PodView, t: &Telemetry) -> Node {
    let theme = ui.theme;
    let name = &text::BODY;
    let value = TextStyle { line: 20.0, ..text::INSTRUMENT };
    let clock = match (&t.clock, &t.theirs) {
        (Some(c), _) => Some((c.offset_us, c.uncertainty_us, c.stale)),
        (None, Some(p)) => p.offset_us.zip(p.uncertainty_us).map(|(o, u)| (o, u, false)),
        _ => None,
    };
    let rtt = t
        .path
        .as_ref()
        .and_then(|p| p.rtt_us)
        .or(t.clock.as_ref().map(|c| c.rtt_us))
        .or(t.theirs.as_ref().and_then(|p| p.rtt_us));
    let mut rows: Vec<(String, String, bool)> = Vec::new();
    rows.push((
        "Transport".into(),
        t.path.as_ref().map_or(NOT_MEASURED.into(), |p| path_name(&p.kind).into()),
        false,
    ));
    rows.push(("Latency".into(), rtt.map_or(NOT_MEASURED.into(), |us| ms(us / 1000.0)), false));
    if let Some(pings) = &t.pings {
        rows.push((
            "Jitter".into(),
            pings.jitter_us.map_or(NOT_MEASURED.into(), |us| ms(us / 1000.0)),
            false,
        ));
    }
    rows.push((
        "Offset".into(),
        clock.map_or(NOT_MEASURED.into(), |(o, u, _)| plus_minus(o / 1000.0, u / 1000.0)),
        clock.is_some_and(|(_, _, stale)| stale),
    ));
    if let Some(span) = t.pings.as_ref().and_then(|p| p.offset_span_us) {
        rows.push((
            "Offset range".into(),
            format!("{:.2} ms", span / 1000.0),
            clock.is_some_and(|(_, _, stale)| stale),
        ));
    }
    rows.push(("Drift".into(), t.mine.error_ms.map_or(NOT_MEASURED.into(), signed_ms), false));
    for person in others(view) {
        let report = if view.role == "guest" {
            if person.id == 0 { t.theirs.as_ref() } else { None }
        } else {
            t.others
                .iter()
                .find(|seat| seat.who == person.id)
                .map(|seat| &seat.status)
                .or(if person.id == 1 { t.theirs.as_ref() } else { None })
        };
        if let Some(report) = report {
            rows.push((
                format!("Drift, {}", person.name),
                report.error_ms.map_or(NOT_MEASURED.into(), signed_ms),
                false,
            ));
        }
    }
    rows.push(("Player latency".into(), ms(t.mine.play_latency_ms), false));
    rows.push(("Corrections".into(), t.mine.corrections.to_string(), false));
    rows.push((
        "Last correction".into(),
        t.mine
            .last_correction_ago_ms
            .map_or("None".into(), |ago| format!("{} s ago", round(ago / 1000.0))),
        false,
    ));
    let mut cells = Vec::new();
    for (label, shown, faded) in &rows {
        let mut name_cell = cell(ui, label, name, theme.fg_soft, false, false);
        if let Some(tip) = tip_of(label) {
            name_cell = name_cell.title(tip);
        }
        cells.push(name_cell);
        let mut value_cell = cell(ui, shown, &value, theme.fg, true, *faded);
        if *faded {
            value_cell = value_cell.title(STALE);
        }
        cells.push(value_cell);
    }
    Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0)), auto()],
        gap: Size { width: length(space::S4), height: zero() },
        ..Style::default()
    })
    .name("sync-facts")
    .children(cells)
}

/// The sync panel. `room` is not needed: the panel's list takes the column it is given.
pub fn sync(
    ui: &mut Ui,
    view: &PodView,
    telemetry: Option<&Telemetry>,
    presets: Option<&Presets>,
) -> Node {
    let theme = ui.theme;
    let head = head(ui, keys::BACK, CLOSE, TITLE, Vec::new());
    let tuning = telemetry.and_then(|t| t.tuning).or(presets.map(|p| p.balanced));
    let following = view.player.follow != "independent";
    let mut body = Vec::new();
    if telemetry.is_some_and(|t| t.relay_ignored) {
        let mut said = note(ui, RELAY_IGNORED);
        said.style.margin = Rect { bottom: length(space::S3), ..Rect::zero() };
        body.push(said);
    }
    if let (Some(tuning), Some(presets)) = (tuning, presets) {
        let which = presets.which(&tuning);
        let label = TextStyle { weight: 600.0, ..text::META };
        let mut chosen = vec![
            preset(ui, 0, "preset-balanced", "Balanced", which == "balanced"),
            preset(ui, 1, "preset-precision", "Precision", which == "precision"),
            preset(ui, 2, "preset-smooth", "Smooth", which == "smooth"),
        ];
        if which == "custom" {
            let mut custom = line(ui, "Custom", &text::META, theme.fg_soft);
            custom.style.margin = Rect { left: length(space::S1), ..Rect::zero() };
            chosen.push(custom);
        }
        body.push(column(
            space::S3,
            vec![
                line(ui, "Preset", &label, theme.fg_soft),
                Node::new(Style {
                    display: Display::Flex,
                    align_items: AlignItems::CENTER,
                    gap: Size { width: length(space::S2), height: zero() },
                    ..Style::default()
                })
                .name("presets")
                .children(chosen),
            ],
        ));
        let l = &presets.limits;
        body.push(column(
            space::S3,
            vec![
                setting(
                    ui,
                    keys::THRESHOLD,
                    "threshold",
                    "Correction threshold",
                    &ms(f64::from(tuning.threshold_ms)),
                    f64::from(tuning.threshold_ms),
                    l.threshold_ms,
                )
                .title("A drift above this is corrected with a seek."),
                setting(
                    ui,
                    keys::INTERVAL,
                    "interval",
                    "Correction interval",
                    &seconds(f64::from(tuning.cooldown_ms)),
                    f64::from(tuning.cooldown_ms),
                    l.cooldown_ms,
                )
                .title("The least time between two corrections."),
                setting(
                    ui,
                    keys::OFFSET,
                    "manual-offset",
                    "Manual offset",
                    &signed_ms(f64::from(tuning.offset_ms)),
                    f64::from(tuning.offset_ms),
                    l.offset_ms,
                )
                .title("Shifts your player against the Pod. Positive plays later. For when the two sides sound apart although the drift is small."),
                Node::paragraph(TRADE_OFF, text::META, theme.fg_soft, Align::Start),
            ],
        ));
    }
    let mut actions = vec![button(ui, Button::new(keys::RESYNC, "resync", Kind::Line, "Resync"))];
    if view.role == "guest" {
        actions.push(button(
            ui,
            Button::new(keys::RESET_CLOCK, "reset-clock", Kind::Line, "Reset clock"),
        ));
    }
    actions.push(button(
        ui,
        Button::new(keys::RESTORE, "restore-defaults", Kind::Quiet, "Restore defaults"),
    ));
    actions.push(button(
        ui,
        Button::new(keys::EXPORT, "export-diagnostics", Kind::Quiet, "Export diagnostics"),
    ));
    let actions = Node::new(Style {
        display: Display::Flex,
        flex_wrap: FlexWrap::Wrap,
        gap: Size { width: length(space::S2), height: length(space::S2) },
        ..Style::default()
    })
    .name("sync-actions")
    .children(actions);
    let switch = follow_switch(ui, following);
    body.push(column(space::S3, vec![switch, actions]));
    if let Some(t) = telemetry {
        body.push(facts(ui, view, t));
    }
    body.push(note(ui, REPORTED));

    let list = scrolling(
        ui,
        Node::new(Style {
            display: Display::Grid,
            grid_template_columns: vec![minmax(zero(), fr(1.0))],
            align_content: AlignContent::START,
            gap: Size { width: zero(), height: length(space::S6) },
            padding: Rect {
                left: length(space::S2),
                right: length(space::S3),
                top: length(space::S2),
                bottom: length(space::S4),
            },
            min_size: Size { width: zero(), height: zero() },
            ..Style::default()
        })
        .name("sync-body")
        .children(body),
    );
    shape("sync", vec![auto(), minmax(zero(), fr(1.0))], vec![head, list])
}

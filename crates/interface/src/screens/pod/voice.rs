// <wtl> project: orca | file: crates/interface/src/screens/pod/voice.rs | author: watchthelight </wtl>
//! Discord Sync. The open panel and the persistent control use the same turn list.

mod graph;
pub use graph::Timeline;

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Live, Look, Node, hex, solid};
use std::time::Instant;

use super::{panel, seat};
use crate::controls::{Ui, mix};
use crate::motion::duration;
use crate::pod::{PodView, VoiceSeat};
use crate::theme::{radius, space, text};
use crate::transition::{Effect, ways};
use crate::widgets::{CLEAR, avatar_picture};

pub const OPEN: Key = key("pod.discord-sync");
pub const BACK: Key = key("discord-sync.back");
pub const CUE: Key = key("discord-sync.cue");
pub const SING: Key = key("discord-sync.sing");
pub const LISTEN: Key = key("discord-sync.listen");
pub const DUET: Key = key("discord-sync.duet");

pub fn choice(k: Key) -> Option<&'static str> {
    match k {
        SING => Some("sing"),
        LISTEN => Some("listen"),
        DUET => Some("duet"),
        _ => None,
    }
}

pub fn mine(view: &PodView) -> Option<&str> {
    view.voices.as_ref()?.seats.iter().find(|s| s.who == view.you).map(|s| s.mode.as_str())
}

fn singers(view: &PodView) -> &[VoiceSeat] {
    view.voices.as_ref().and_then(|v| v.seats.get(..v.active)).unwrap_or_default()
}

fn whose(view: &PodView, id: u8) -> String {
    if id == view.you {
        "You".into()
    } else {
        seat(view, id).map_or_else(|| "Guest".into(), |p| p.name.clone())
    }
}

fn cue(view: &PodView) -> String {
    let now = singers(view);
    if view.stage != "open" {
        return "Reconnecting".into();
    }
    if view.voices.is_none() {
        return "Host update needed".into();
    }
    match now {
        [one] if one.who == view.you => "Your turn".into(),
        [one] => format!("{} sings", whose(view, one.who)),
        [a, b] if a.who == view.you || b.who == view.you => {
            format!("Sing with {}", whose(view, if a.who == view.you { b.who } else { a.who }))
        }
        [a, b] => format!("{} & {}", whose(view, a.who), whose(view, b.who)),
        _ if mine(view) == Some("duet") => "Waiting for partner".into(),
        _ if view.voices.as_ref().is_some_and(|v| v.seats.iter().any(|s| s.mode == "duet")) => {
            "Duet open".into()
        }
        _ if mine(view) == Some("listen") => "Listening".into(),
        _ => "Off".into(),
    }
}

fn tint(ui: &Ui, mode: &str) -> sk::Color4f {
    let color = match mode {
        "sing" => hex(0xf4ab69),
        "duet" => hex(0xb49afa),
        _ => hex(0x61c8bf),
    };
    mix(ui.theme.fg, color, if ui.theme.fg.r > 0.6 { 0.80 } else { 0.36 })
}

fn row(gap: f32) -> Style {
    Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(gap), height: zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    }
}

fn column(gap: f32) -> Style {
    Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(gap) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    }
}

fn line(ui: &Ui, label: &str, style: orca_ui::text::Style, ink: sk::Color4f) -> Node {
    Node::text(ui.fonts.shape(label, &style), style.line, ink)
}

pub fn opener(ui: &mut Ui, view: &PodView, open: bool) -> Node {
    let state = ui.state(OPEN);
    let shown = ui.feedback(sub(OPEN, 4), open, duration::STATE);
    let t = ui.theme;
    let active = view
        .voices
        .as_ref()
        .is_some_and(|v| v.seats.iter().any(|s| s.mode != "listen" || s.who == view.you));
    let cue = cue(view);
    let title = if active { format!("Discord Sync. {cue}") } else { "Discord Sync".into() };
    let mut parts = vec![
        Node::icon(
            Icon::Bars,
            16.0,
            if active {
                tint(
                    ui,
                    singers(view).first().map_or(mine(view).unwrap_or("duet"), |s| s.mode.as_str()),
                )
            } else {
                t.fg_soft
            },
        ),
        line(ui, "Discord Sync", text::META.weight(600.0), t.fg),
    ];
    if active {
        parts.push(Node::ellipsis(cue, ui.fonts, text::META, t.fg_soft));
    }
    Node::new(Style {
        padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
        margin: Rect { left: length(-space::S2), ..Rect::zero() },
        size: Size { width: auto(), height: length(28.0) },
        ..row(space::S2)
    })
    .name("discord-sync")
    .key(OPEN)
    .expanded(open)
    .title(&title)
    .access(accesskit::Role::Button, title)
    .live(Live::Polite)
    .look(Look {
        ground: Some(solid(mix(mix(CLEAR, t.wash, state.hover), t.wash_strong, shown))),
        corners: Corners::orca(radius::ROW),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children(parts)
}

fn option(ui: &mut Ui, view: &PodView, k: Key, label: &'static str, icon: Icon, tip: &str) -> Node {
    let t = ui.theme;
    let mode = choice(k).unwrap_or_default();
    let selected = mine(view) == Some(mode);
    let state = ui.state(k);
    let accent = tint(ui, mode);
    let on = ui.feedback(sub(k, 4), selected, duration::STATE);
    let check = ui.frame.tweens.presence(sub(k, 5), selected, ways::LABEL_IN, ways::LABEL_OUT);
    let idle = mix(mix(t.wash, t.wash_strong, state.hover), t.lift_hover, state.press);
    let active = sk::Color4f::new(
        accent.r,
        accent.g,
        accent.b,
        0.17 + 0.06 * state.hover + 0.06 * state.press,
    );
    let glyph = |icon, opacity| {
        let mut node = Node::icon(icon, 20.0, accent);
        node.style.grid_column = orca_ui::tree::taffy::prelude::line(1);
        node.style.grid_row = orca_ui::tree::taffy::prelude::line(1);
        Effect::fade(opacity).apply(node)
    };
    let reason = if view.stage != "open" {
        Some("Reconnecting")
    } else if view.voices.is_none() {
        Some("Host update needed")
    } else {
        None
    };
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::CENTER,
        size: Size { width: auto(), height: length(76.0) },
        gap: Size { width: zero(), height: length(space::S2) },
        ..Style::default()
    })
    .name(mode)
    .key(k)
    .access(accesskit::Role::Button, label)
    .toggled(selected)
    .disabled(reason.is_some())
    .title(if let Some(reason) = reason {
        reason.into()
    } else if selected {
        "Turn off Discord Sync".into()
    } else {
        format!("{tip} Shares your part, rounded ping and player timing with this Pod.")
    })
    .look(Look {
        corners: Corners::orca(radius::CONTROL),
        ground: Some(solid(mix(idle, active, on))),
        border: (on > 0.0).then(|| (1.0, mix(CLEAR, accent, on))),
        scale: state.scale,
        outline: ui.focus_ring(state),
        opacity: if reason.is_some() { 0.45 } else { 1.0 },
        ..Look::default()
    })
    .children([
        Node::new(Style { display: Display::Grid, ..Style::default() })
            .children([glyph(icon, 1.0 - check), glyph(Icon::Check, check)]),
        line(ui, label, text::STRONG, t.fg),
    ])
}

fn confirmation(ui: &mut Ui, view: &PodView, audible: bool) -> Node {
    use super::parts::{Tool, tool};
    let t = ui.theme;
    let ready = view.voice_synced == Some(true)
        && view.voice_error_ms.is_some()
        && view.player.follow != "independent";
    let state = match () {
        _ if mine(view).is_none() => "Sync cue",
        _ if view.player.follow == "independent" => "Independent",
        _ if singers(view).is_empty() => "Waiting for singer",
        _ if view.voices.as_ref().is_none_or(|v| v.seats.len() < 2) => "Waiting for listener",
        _ if view.playback.timeline.state != "playing" => "Waiting for playback",
        _ if ready => "Players synced",
        _ if view.voice_synced.is_some() => "Syncing",
        _ => "Unconfirmed",
    };
    let on = ui.feedback(key("voice.confirmed"), ready, duration::ENTER);
    let ink = mix(t.fg_soft, tint(ui, "listen"), on);
    let mut row_parts = vec![
        Node::icon(if ready { Icon::Check } else { Icon::Bars }, 16.0, ink),
        line(ui, state, text::META.weight(600.0), ink)
            .access(accesskit::Role::Status, state)
            .live(Live::Polite)
            .title("Player positions relative to their targets. Voice arrival is estimated."),
    ];
    if let Some(ms) = view.voice_error_ms {
        let label = format!("Drift {ms:+} ms");
        row_parts.push(
            Node::ellipsis(&label, ui.fonts, text::INSTRUMENT, t.fg_soft)
                .title("Local player position relative to target. Positive means ahead."),
        );
    }
    row_parts.push(Node::new(Style { flex_grow: 1.0, ..Style::default() }));
    row_parts.push(tool(
        ui,
        Tool::new(
            CUE,
            "voice-cue",
            if audible { Icon::Volume } else { Icon::Muted },
            "Dial-up sync cue",
        )
        .toggled(audible)
        .titled(if audible { "Mute sync cue" } else { "Enable dial-up cue for this Pod" }),
    ));
    Node::new(row(space::S2)).name("voice-confirmation").children(row_parts)
}

pub fn menu(
    ui: &mut Ui,
    view: &PodView,
    timeline: &Timeline,
    at: Instant,
    diagnostics: &str,
    audible: bool,
) -> Node {
    let t = ui.theme;
    let head = panel::head(ui, BACK, "Close", "Discord Sync", Vec::new());
    let now = singers(view);
    let cue = cue(view);
    let seat_key = |id: u8| sub(key("voice.turn"), u64::from(id));
    for person in view.host.iter().chain(&view.guests) {
        if !now.iter().any(|s| s.who == person.id) {
            ui.frame.tweens.set(seat_key(person.id), 0.0);
        }
    }
    let mut arrival = 1.0_f32;
    let mut current = Vec::new();
    for s in now {
        if let Some(p) = seat(view, s.who) {
            let shown =
                ui.frame.tweens.presence(seat_key(s.who), true, ways::SEAT_IN, ways::CONTROLS_OUT);
            arrival = arrival.min(shown);
            current.push(Effect::fade(shown).apply(avatar_picture(
                ui,
                &format!("voice-{}", s.who),
                &p.name,
                p.avatar.hue,
                36.0,
                view.faces.of(s.who),
            )));
        }
    }
    let label = if now.is_empty() {
        "Your part"
    } else if view.queue.current.is_none() {
        "First up"
    } else if now.len() == 2 {
        "Duet"
    } else {
        "Solo"
    };
    current.push(Effect::row_in(arrival).apply(Node::new(column(space::S1)).children([
        line(
            ui,
            label,
            text::META.weight(600.0),
            tint(ui, now.first().map_or("listen", |s| &s.mode)),
        ),
        Node::ellipsis(&cue, ui.fonts, text::HEADING, t.fg).title(&cue),
    ])));
    let status = Node::new(row(space::S2))
        .name("voice-turn")
        .access(accesskit::Role::Status, &cue)
        .live(Live::Polite)
        .children(current);
    let choices = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0)); 3],
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .children([
        option(ui, view, SING, "Sing", Icon::Bars, "Take a solo turn."),
        option(ui, view, LISTEN, "Listen", Icon::Volume, "Line up your music with the singers."),
        option(ui, view, DUET, "Duet", Icon::People, "Pair with someone else who chooses Duet."),
    ]);
    let mut parts = vec![status, choices.name("voice-options"), confirmation(ui, view, audible)];
    let waiting = view
        .voices
        .as_ref()
        .is_some_and(|v| v.seats.iter().skip(now.len()).any(|s| s.mode != "listen"));
    let listening =
        view.voices.as_ref().is_some_and(|v| v.seats.iter().any(|s| s.mode == "listen"));
    let arrivals = ui.feedback(key("voice.waiting"), waiting, duration::ENTER);
    let audience = ui.feedback(key("voice.listening"), listening, duration::ENTER);
    if let Some(turns) = &view.voices {
        let mut waiting =
            turns.seats.iter().skip(now.len()).filter(|s| s.mode != "listen").collect::<Vec<_>>();
        let mut next = Vec::new();
        let mut first = true;
        while !waiting.is_empty() {
            let s = waiting.remove(0);
            let mut name = whose(view, s.who);
            let role = if s.mode == "duet" {
                if let Some(at) = waiting.iter().position(|p| p.mode == "duet") {
                    name.push_str(" & ");
                    name.push_str(&whose(view, waiting.remove(at).who));
                    "Duet"
                } else {
                    "Needs a partner"
                }
            } else {
                "Solo"
            };
            let role = if role != "Needs a partner" && first {
                first = false;
                format!("Next track  /  {role}")
            } else {
                role.into()
            };
            next.push(
                Node::new(Style {
                    justify_content: JustifyContent::SPACE_BETWEEN,
                    ..row(space::S2)
                })
                .children([
                    Node::ellipsis(&name, ui.fonts, text::BODY, t.fg).title(&name),
                    line(ui, &role, text::META, tint(ui, &s.mode)),
                ]),
            );
        }
        if !next.is_empty() {
            next.insert(0, line(ui, "Waiting", text::META.weight(600.0), t.fg_soft));
            parts.push(
                Effect::row_in(arrivals)
                    .apply(Node::new(column(space::S2)).name("voice-waiting").children(next)),
            );
        }
        let listeners = turns
            .seats
            .iter()
            .filter(|s| s.mode == "listen")
            .map(|s| whose(view, s.who))
            .collect::<Vec<_>>()
            .join(", ");
        if !listeners.is_empty() {
            parts.push(Effect::row_in(audience).apply(Node::new(row(space::S3)).children([
                line(ui, "Listening", text::META.weight(600.0), tint(ui, "listen")),
                Node::ellipsis(&listeners, ui.fonts, text::BODY, t.fg).title(&listeners),
            ])));
        }
    }
    parts.push(graph::timing(ui, timeline, at, diagnostics));
    let list = panel::scrolling(
        ui,
        Node::new(Style {
            min_size: Size { width: zero(), height: zero() },
            grid_auto_rows: vec![max_content()],
            padding: Rect {
                left: length(space::S2),
                right: length(space::S3),
                top: length(space::S4),
                bottom: length(space::S4),
            },
            ..column(space::S4)
        })
        .name("voice-body")
        .children(parts),
    );
    panel::shape("voice", vec![auto(), minmax(zero(), fr(1.0))], vec![head, list])
}

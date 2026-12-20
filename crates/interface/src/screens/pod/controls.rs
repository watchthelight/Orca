// <wtl> project: orca | file: crates/interface/src/screens/pod/controls.rs | author: watchthelight </wtl>
//! The lower edge of the Pod (pod/Controls.svelte): where the track is, the three playback
//! controls, this computer's volume, the line of measurements, and the ways to a smaller view.
//! Playback belongs to the Pod, so a control here asks the host; the volume is this player's own.

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::parts::{Slider, Tool, slider, tool};
use super::standing::{Strip, steer_off, strip_of};
use super::words;
use super::{Panel, Pod};
use crate::controls::{Ui, mix};
use crate::theme::{radius, space, text};
use crate::widgets::CLEAR;

pub mod keys {
    use super::{Key, key};
    pub const POSITION: Key = key("controls.position");
    pub const VOLUME: Key = key("controls.volume");
    pub const SYNC: Key = key("controls.sync");
    pub const PREVIOUS: Key = key("controls.previous");
    pub const PLAY: Key = key("controls.play");
    pub const NEXT: Key = key("controls.next");
    pub const MUTE: Key = key("controls.mute");
    pub const CHAT: Key = key("controls.chat");
    pub const LYRICS: Key = key("controls.lyrics");
    pub const PHONE: Key = key("controls.phone");
    pub const QUEUE: Key = key("controls.queue");
    pub const COMPACT: Key = key("controls.compact");
}

/// A clock beside the position line: 36 pixels at least, in the instrument face.
fn clock(ui: &Ui, ms: u64, end: bool) -> Node {
    let style = text::INSTRUMENT.tabular();
    Node::new(Style {
        display: Display::Flex,
        justify_content: if end { JustifyContent::FLEX_END } else { JustifyContent::FLEX_START },
        min_size: Size { width: length(36.0), height: auto() },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(if end { "clock-end" } else { "clock" })
    .child(Node::text(
        ui.fonts.shape(&words::clock(ms), &style),
        style.line,
        ui.theme.fg_soft,
    ))
}

/// The line of measurements: a dot, hollow until the players are held together, and the
/// numbers. It opens the sync panel.
fn strip(ui: &mut Ui, strip: &Strip, open: bool) -> Node {
    let theme = ui.theme;
    let state = ui.state(keys::SYNC);
    let hovered = ui.frame.hovered == Some(keys::SYNC);
    let ink = if hovered || open { theme.fg } else { theme.fg_soft };
    let dot = Node::new(Style {
        size: Size { width: length(7.0), height: length(7.0) },
        border: Rect::length(1.0),
        flex_shrink: 0.0,
        ..Style::default()
    })
    .look(Look {
        ground: strip.settled.then(|| solid(theme.presence)),
        border: Some((1.0, if strip.settled { theme.presence } else { theme.fg_soft })),
        corners: Corners::Round(3.5),
        ..Look::default()
    });
    let style = text::INSTRUMENT.tabular();
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        size: Size { width: auto(), height: length(28.0) },
        margin: Rect { left: length(-space::S2), ..Rect::zero() },
        padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("strip")
    .expanded(open)
    .title(if strip.stale { words::STRIP_STALE } else { words::STRIP_OPEN })
    .key(keys::SYNC)
    .access(accesskit::Role::Button, strip.text.clone())
    .look(Look {
        ground: Some(solid(if open {
            theme.wash
        } else {
            mix(mix(CLEAR, theme.wash, state.hover), theme.wash_strong, state.press)
        })),
        corners: Corners::orca(radius::ROW),
        opacity: if strip.stale { 0.5 } else { 1.0 },
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children([dot, Node::ellipsis(&strip.text, ui.fonts, style, ink)])
}

/// The count of new chat lines on the chat button's upper right corner: a small solid round
/// in the colours of the one solid button.
fn count(ui: &Ui, label: &str) -> Node {
    let theme = ui.theme;
    let style = text::META.weight(600.0).tabular();
    Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: length(17.0), top: length(0.0), right: auto(), bottom: auto() },
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        min_size: Size { width: length(16.0), height: length(16.0) },
        padding: Rect { left: length(4.0), right: length(4.0), ..Rect::zero() },
        ..Style::default()
    })
    .name("chat-count")
    .inert()
    .look(Look {
        ground: Some(solid(theme.solid)),
        corners: Corners::Round(8.0),
        ..Look::default()
    })
    .child(Node::text(ui.fonts.shape(label, &style), style.line, theme.on_solid))
}

/// The lower edge of the Pod.
pub fn controls(ui: &mut Ui, p: &Pod) -> Node {
    let theme = ui.theme;
    let view = p.view;
    let off = steer_off(view);
    let phase = view.playback.timeline.state.as_str();
    let going = phase == "playing" || phase == "preparing";
    let length_ms = view.playback.duration_ms;
    let position = p.scrub_ms.unwrap_or_else(|| words::position_after(view, p.elapsed_ms));
    let at = if length_ms > 0 { position as f32 / length_ms as f32 } else { 0.0 };

    let rule = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: length(0.0), right: length(0.0), top: length(0.0), bottom: auto() },
        size: Size { width: auto(), height: length(1.0) },
        ..Style::default()
    })
    .inert()
    .look(Look { ground: Some(solid(theme.rule_soft)), ..Look::default() });
    let time = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        padding: Rect { top: length(space::S3), ..Rect::zero() },
        border: Rect { top: length(1.0), ..Rect::zero() },
        ..Style::default()
    })
    .name("controls-time")
    .children([
        rule,
        clock(ui, position, false),
        slider(
            ui,
            words::POSITION,
            Slider {
                key: keys::POSITION,
                name: "position",
                at,
                glide: true,
                quiet: false,
                off: off.is_some(),
            },
        )
        .value_text(words::clock(position))
        .title(off.unwrap_or_default()),
        clock(ui, length_ms, true),
    ]);

    // Left: the measurements, when the engine has numbers.
    let mut left = vec![super::voice::opener(ui, view, p.panel_open == Some(Panel::Voice))];
    if let Some(found) = strip_of(view, p.telemetry) {
        left.push(strip(ui, &found, p.panel_open == Some(Panel::Sync)));
    }
    let left = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::START,
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("controls-left")
    .children(left);

    // Middle: previous, play or pause, next.
    let step = |ui: &mut Ui, key: Key, name, icon, label: &str| {
        tool(
            ui,
            Tool::new(key, name, icon, label)
                .size(40.0, 22.0)
                .strong()
                .off(off.is_some())
                .titled(off.unwrap_or(label)),
        )
    };
    let previous = step(ui, keys::PREVIOUS, "previous", Icon::Previous, words::PREVIOUS);
    let next = step(ui, keys::NEXT, "next", Icon::Next, words::NEXT);
    let state = ui.play_state(keys::PLAY);
    let ground = if off.is_some() {
        theme.solid
    } else {
        mix(mix(theme.solid, theme.solid_hover, state.hover), theme.solid_press, state.press)
    };
    let play = Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(48.0), height: length(48.0) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("play")
    .title(off.unwrap_or(if going { words::PAUSE } else { words::PLAY }))
    .key(keys::PLAY)
    .access(accesskit::Role::Button, if going { words::PAUSE } else { words::PLAY })
    .look(Look {
        ground: Some(solid(ground)),
        corners: Corners::Round(24.0),
        scale: if off.is_some() { 1.0 } else { state.scale },
        opacity: if off.is_some() { 0.45 } else { 1.0 },
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .child(Node::icon(if going { Icon::Pause } else { Icon::Play }, 22.0, theme.on_solid));
    let middle = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S4), height: zero() },
        ..Style::default()
    })
    .name("transport")
    .children([previous, play, next]);

    // Right: volume, the chat, the phone, the queue, the compact player.
    let volume = view.player.volume.map(|reported| p.level.map_or(reported, f64::from));
    let muted = view.player.muted;
    let mute = tool(
        ui,
        Tool::new(keys::MUTE, "mute", if muted { Icon::Muted } else { Icon::Volume }, words::MUTE)
            .size(32.0, 18.0)
            .pressed(muted)
            .titled(if muted { words::UNMUTE_HINT } else { words::MUTE_HINT }),
    );
    let level = slider(
        ui,
        words::VOLUME,
        Slider {
            key: keys::VOLUME,
            name: "volume",
            at: volume.unwrap_or(0.0) as f32,
            glide: false,
            quiet: true,
            off: volume.is_none(),
        },
    )
    .value_text(words::volume_value(volume.unwrap_or(0.0) * 100.0))
    .title(if volume.is_none() { words::NO_VOLUME } else { "" });
    let volume_box = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        // Leave room for Next and its focus ring at larger text sizes.
        size: Size { width: length(164.0), height: auto() },
        min_size: Size { width: length(96.0), height: auto() },
        ..Style::default()
    })
    .name("volume")
    .children([mute, level]);

    let unread = p.unread();
    let mut chat = tool(
        ui,
        Tool::new(keys::CHAT, "chat", Icon::Chat, words::CHAT_OPEN)
            .pressed(p.panel_open == Some(Panel::Chat) || unread > 0)
            .toggled(p.panel_open == Some(Panel::Chat)),
    );
    chat.style.position = Position::Relative;
    if unread > 0 {
        chat = chat.child(count(ui, &words::unread_label(unread)));
    }
    let lyrics = p.lyrics.then(|| {
        tool(
            ui,
            Tool::new(keys::LYRICS, "lyrics", Icon::Lyrics, words::LYRICS_OPEN)
                .pressed(p.panel_open == Some(Panel::Lyrics))
                .off(p.lyrics_none)
                .titled(if p.lyrics_none {
                    crate::strings::lyrics::NONE
                } else {
                    words::LYRICS_OPEN
                }),
        )
    });
    let phone = tool(
        ui,
        Tool::new(keys::PHONE, "phone", Icon::Phone, words::WEB_CONTROL)
            .pressed(p.panel_open == Some(Panel::Control)),
    );
    let beside = p.beside();
    let queue = tool(
        ui,
        Tool::new(
            keys::QUEUE,
            "queue-toggle",
            Icon::Queue,
            if beside { words::HIDE_QUEUE } else { words::SHOW_QUEUE },
        )
        .pressed(beside),
    );
    let compact =
        tool(ui, Tool::new(keys::COMPACT, "compact", Icon::Compact, words::COMPACT_PLAYER));
    let right = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::FLEX_END,
        padding: Rect { left: length(space::S2), ..Rect::zero() },
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("controls-right")
    .children([volume_box, chat].into_iter().chain(lyrics).chain([phone, queue, compact]));

    let row = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0)), auto(), minmax(zero(), fr(1.0))],
        align_items: AlignItems::CENTER,
        size: Size { width: auto(), height: length(60.0) },
        ..Style::default()
    })
    .name("controls-row")
    .children([left, middle, right]);

    Node::new(Style {
        display: Display::Grid,
        padding: Rect {
            left: length(space::S6),
            right: length(space::S6),
            bottom: length(space::S2),
            top: zero(),
        },
        ..Style::default()
    })
    .name("controls")
    .children([time, row])
}

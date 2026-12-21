// <wtl> project: orca | file: crates/interface/src/screens/invite.rs | author: watchthelight </wtl>
//! The host's screen while the Pod waits for people (screens/Invite.svelte): who is in it with
//! a dotted line between them and the free seat, and under them the code and the link to
//! send, or the question about somebody who asks to come in.

use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::text::{Face, Style as TextStyle};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use crate::controls::Ui;
use crate::pod::{PodView, match_digits};
use crate::strings::invite as words;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, avatar, avatar_face, button};

pub mod keys {
    use super::{Key, key};
    pub const COPY_LINK: Key = key("invite.copy-link");
    pub const COPY_CODE: Key = key("invite.copy-code");
    pub const NEW_LINK: Key = key("invite.new-link");
    pub const NEW_CODE: Key = key("invite.new-code");
    pub const ADMIT: Key = key("invite.admit");
    pub const DECLINE: Key = key("invite.decline");
    pub const ASK_FIRST: Key = key("invite.ask-first");
    pub const END: Key = key("invite.end");
    pub const QUEUE: Key = key("invite.queue");
}

/// `.code`: large, light, widely spaced, the last letter's spacing taken back by a padding.
pub const CODE: TextStyle = TextStyle::new(Face::Mono, 500.0, 32.0, 44.0).spacing(32.0 * 0.3);

/// The name of a player as the Pod says it (strings/pod.ts, services).
pub fn service(provider: &str) -> &'static str {
    match provider {
        "spotify" => "Spotify",
        "tidal" => "TIDAL",
        "youtube_music" => "YouTube Music",
        "qobuz" => "Qobuz",
        "apple_music" => "Apple Music",
        "soundcloud" => "SoundCloud",
        "simulated" => "Simulated player",
        "none" => "No player",
        _ => "Another player",
    }
}

fn centered_line(_ui: &Ui, words: &str, style: TextStyle, colour: sk::Color4f) -> Node {
    Node::paragraph(words, style, colour, Align::Center)
}

/// One place in the row of people.
fn person(ui: &Ui, disc: Node, name: Option<&str>, line: &str) -> Node {
    let theme = ui.theme;
    let mut children = vec![disc];
    match name {
        Some(name) => {
            children.push(
                Node::new(Style {
                    margin: Rect { top: length(space::S3), ..Rect::zero() },
                    max_size: Size { width: percent(1.0), height: auto() },
                    ..Style::default()
                })
                .child(Node::ellipsis(name, ui.fonts, text::STRONG, theme.fg)),
            );
            children.push(Node::text(
                ui.fonts.shape(line, &text::META),
                text::META.line,
                theme.fg_soft,
            ));
        }
        None => children.push(
            Node::new(Style {
                margin: Rect { top: length(space::S3), ..Rect::zero() },
                ..Style::default()
            })
            .child(Node::text(
                ui.fonts.shape(line, &text::BODY),
                text::BODY.line,
                theme.fg_soft,
            )),
        ),
    }
    Node::new(Style {
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: zero(),
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        align_content: AlignContent::START,
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("person")
    .children(children)
}

/// The dotted line between two places: `border-top: 2px dotted`, 44 long, 28 down.
fn between(ui: &Ui) -> Node {
    let rule = ui.theme.rule;
    let mut line = Node::drawing(
        44.0,
        2.0,
        Box::new(move |canvas, rect| {
            // Chromium's dots on a thin border are squares as wide as the border, a gap as
            // wide between them, spread so the first and last touch the ends.
            let width = 2.0;
            let count = ((rect.width() + width) / (2.0 * width)).floor().max(1.0);
            let step = 2.0 * width;
            let left = rect.left.round();
            let paint = sk::Paint::new(rule, None);
            for i in 0..count as i32 {
                let x = left + step * i as f32;
                canvas.draw_rect(sk::Rect::from_xywh(x, rect.top, width, width), &paint);
            }
        }),
    );
    line.style.margin = Rect { top: length(28.0), ..Rect::zero() };
    line
}

/// The switch "Ask before letting anyone in".
fn ask_first(ui: &mut Ui, on: bool) -> Node {
    let theme = ui.theme;
    let state = ui.state(keys::ASK_FIRST);
    let ink = theme.fg_soft_or(ui.frame.hovered == Some(keys::ASK_FIRST));
    let slide = ui.frame.tweens.to(
        keys::ASK_FIRST,
        f32::from(u8::from(on)),
        crate::motion::duration::PRESS as f32,
        crate::motion::curve::standard,
    );
    let track_ground = crate::controls::mix(crate::widgets::CLEAR, theme.solid, slide);
    let track_border = crate::controls::mix(theme.rule, theme.solid, slide);
    let knob = crate::controls::mix(theme.fg_soft, theme.on_solid, slide);
    let track = Node::new(Style {
        position: Position::Relative,
        size: Size { width: length(28.0), height: length(16.0) },
        border: Rect::length(1.0),
        flex_shrink: 0.0,
        ..Style::default()
    })
    .look(Look {
        ground: Some(solid(track_ground)),
        border: Some((1.0, track_border)),
        corners: Corners::Round(8.0),
        ..Look::default()
    })
    .child(
        Node::new(Style {
            position: Position::Absolute,
            // CSS from the padding edge; Taffy from the border's outside.
            inset: Rect {
                left: length(1.0 + 2.0 + 12.0 * slide),
                top: length(1.0 + 2.0),
                right: auto(),
                bottom: auto(),
            },
            size: Size { width: length(10.0), height: length(10.0) },
            ..Style::default()
        })
        .look(Look {
            ground: Some(solid(knob)),
            corners: Corners::Round(5.0),
            ..Look::default()
        }),
    );
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        margin: Rect { top: length(space::S4), ..Rect::zero() },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: length(space::S1),
            bottom: length(space::S1),
        },
        ..Style::default()
    })
    .name("ask-first")
    .title(words::ASK_FIRST_TIP)
    .key(keys::ASK_FIRST)
    .access(accesskit::Role::Switch, words::ASK_FIRST)
    .toggled(on)
    .look(Look { outline: ui.focus_ring(state), ..Look::default() })
    .children([
        track,
        Node::text(ui.fonts.shape(words::ASK_FIRST, &text::META), text::META.line, ink),
    ])
}

fn pair(ui: &mut Ui, first: Button, second: Button) -> Node {
    let a = button(ui, first);
    let b = button(ui, second);
    Node::new(Style {
        size: Size { width: percent(1.0), height: auto() },
        display: Display::Grid,
        grid_template_columns: vec![fr(1.0), fr(1.0)],
        gap: Size { width: length(space::S3), height: zero() },
        margin: Rect { top: length(space::S6), ..Rect::zero() },
        ..Style::default()
    })
    .name("pair")
    .children([a, b])
}

fn big<'w>(key: Key, name: &'static str, kind: Kind, words: &'w str) -> Button<'w> {
    let mut b = Button::new(key, name, kind, words);
    b.style = text::ACTION;
    b.height = 48.0;
    b.radius = 12.0;
    b.wide = true;
    b
}

/// The code with its leading pad, centered.
fn code(ui: &Ui, code: &str) -> Node {
    Node::new(Style {
        padding: Rect { left: length(CODE.size * 0.3), ..Rect::zero() },
        margin: Rect { top: length(space::S1), ..Rect::zero() },
        display: Display::Flex,
        justify_content: JustifyContent::CENTER,
        ..Style::default()
    })
    .name("code")
    .child(Node::text(ui.fonts.shape(code, &CODE.tabular()), CODE.line, ui.theme.fg))
}

/// The invitation screen. `said` is the line under the buttons after a copy.
pub fn invite(ui: &mut Ui, view: &PodView, said: Option<&str>) -> Node {
    let theme = ui.theme;
    let crowded = 1 + view.guests.len() + usize::from(!view.full()) > 3;
    let size = if crowded { 40.0 } else { 56.0 };
    let mut people = Vec::new();
    if let Some(host) = &view.host {
        let disc = avatar_face(
            ui,
            &format!("seat-{}", host.id),
            &host.name,
            host.avatar.hue,
            size,
            view.faces.of(host.id),
            false,
            true,
        );
        people.push(person(
            ui,
            disc,
            Some(&host.name),
            &format!("{} \u{b7} Host", service(&host.provider)),
        ));
    }
    for guest in &view.guests {
        if !crowded {
            people.push(between(ui));
        }
        let disc = avatar_face(
            ui,
            &format!("seat-{}", guest.id),
            &guest.name,
            guest.avatar.hue,
            size,
            view.faces.of(guest.id),
            false,
            true,
        );
        people.push(person(ui, disc, Some(&guest.name), service(&guest.provider)));
    }
    if !view.full() {
        if !crowded {
            people.push(between(ui));
        }
        match &view.asking {
            Some(asking) => {
                let disc = avatar(ui, Some(&asking.name), asking.avatar.hue, size, true);
                people.push(person(ui, disc, Some(&asking.name), service(&asking.provider)));
            }
            None => {
                let disc = avatar(ui, None, 0.0, size, false);
                people.push(person(ui, disc, None, words::EMPTY_SEAT));
            }
        }
    }
    let row = if crowded {
        Node::new(Style {
            display: Display::Grid,
            grid_template_columns: vec![repeat(4, vec![minmax(zero(), fr(1.0))])],
            gap: Size { width: zero(), height: length(space::S4) },
            size: Size { width: percent(1.0), height: auto() },
            ..Style::default()
        })
    } else {
        Node::new(Style {
            display: Display::Flex,
            size: Size { width: percent(1.0), height: auto() },
            ..Style::default()
        })
    }
    .name("people")
    .children(people);

    let label = |ui: &Ui, words: &str| centered_line(ui, words, text::META, theme.fg_soft);
    let under = |_ui: &Ui, words: &str, after_code: bool| {
        Node::new(Style {
            size: Size { width: percent(1.0), height: auto() },
            min_size: Size { width: auto(), height: length(16.0) },
            margin: Rect { top: length(if after_code { 0.0 } else { space::S3 }), ..Rect::zero() },
            ..Style::default()
        })
        .child(
            Node::paragraph(words, text::META, theme.fg_soft, Align::Center)
                .access(accesskit::Role::Status, words)
                .live(orca_ui::tree::Live::Polite),
        )
    };
    let mut block = Vec::new();
    if let Some(asking) = &view.asking {
        block.push(label(ui, &format!("{} wants to join", asking.name)));
        block.push(code(ui, &match_digits(asking.match_number)));
        block.push(under(ui, words::SAME_NUMBER, true));
        block.push(pair(
            ui,
            big(keys::ADMIT, "admit", Kind::Solid, words::ADMIT),
            big(keys::DECLINE, "decline", Kind::Line, words::DECLINE),
        ));
    } else if view.full() {
        block.push(label(ui, words::FULL));
    } else if let Some(invitation) = &view.invitation {
        match &invitation.code {
            Some(c) => {
                block.push(label(ui, words::POD_CODE));
                block.push(code(ui, c));
            }
            None => block.push(label(ui, words::POD_CODE)),
        }
        let first = if invitation.link.is_some() {
            big(keys::COPY_LINK, "copy-link", Kind::Solid, words::COPY_LINK)
        } else {
            big(keys::NEW_LINK, "new-link", Kind::Solid, words::NEW_LINK)
        };
        let second = if invitation.code.is_some() {
            big(keys::COPY_CODE, "copy-code", Kind::Line, words::COPY_CODE)
        } else {
            big(keys::NEW_CODE, "new-code", Kind::Line, words::NEW_CODE)
        };
        block.push(pair(ui, first, second));
        block.push(under(ui, said.unwrap_or(""), false));
        block.push(ask_first(ui, view.confirm_everyone));
    }
    let block = Node::new(Style {
        size: Size { width: percent(1.0), height: auto() },
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        ..Style::default()
    })
    .name("block")
    .children(block);
    let blocks = Node::new(Style {
        position: Position::Relative,
        size: Size { width: percent(1.0), height: auto() },
        min_size: Size { width: auto(), height: length(204.0) },
        display: Display::Grid,
        align_content: AlignContent::START,
        ..Style::default()
    })
    .name("blocks")
    .child(block);
    let column = Node::new(Style {
        size: Size { width: length(320.0), height: auto() },
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        gap: Size { width: zero(), height: length(space::S10) },
        ..Style::default()
    })
    .name("invite")
    .children([row, blocks]);

    let mut foot = vec![button(ui, Button::new(keys::END, "end", Kind::Quiet, words::END_POD))];
    if !view.full() && view.asking.is_none() {
        foot.push(
            Node::new(Style {
                display: Display::Flex,
                align_items: AlignItems::CENTER,
                gap: Size { width: length(space::S2), height: zero() },
                ..Style::default()
            })
            .name("state")
            .children([
                Node::new(Style {
                    size: Size { width: length(7.0), height: length(7.0) },
                    flex_shrink: 0.0,
                    ..Style::default()
                })
                .look(Look {
                    ground: Some(solid(theme.presence)),
                    corners: Corners::Round(3.5),
                    ..Look::default()
                }),
                Node::text(
                    ui.fonts.shape(words::WAITING, &text::META),
                    text::META.line,
                    theme.fg_soft,
                ),
            ]),
        );
    }
    let foot = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: zero(), right: zero(), bottom: zero(), top: auto() },
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        min_size: Size { width: auto(), height: length(44.0) },
        padding: Rect {
            left: length(space::S3),
            right: length(space::S5),
            top: zero(),
            bottom: length(space::S3),
        },
        ..Style::default()
    })
    .name("foot")
    .children(foot);
    let mut screen = crate::widgets::middle(column);
    screen.children.push(foot);
    screen
}

/// The control the title bar shows in a Pod the host is inviting to: the way to the queue.
pub fn bar_actions(ui: &mut Ui, view: &PodView) -> Vec<Node> {
    if !view.is_host() || view.stage == "over" {
        return Vec::new();
    }
    vec![button(ui, queue_button())]
}

/// The bar keeps this button while the invitation fades out.
pub fn queue_button() -> Button<'static> {
    Button::new(keys::QUEUE, "queue", Kind::Quiet, words::QUEUE)
}

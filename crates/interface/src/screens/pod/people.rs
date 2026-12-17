// <wtl> project: orca | file: crates/interface/src/screens/pod/people.rs | author: watchthelight </wtl>
//! The people of the Pod in one row (pod/People.svelte): who they are, which player each uses,
//! who hosts, and the way out of the Pod at the end. The host reaches a guest's menu from the
//! guest's name; the menu itself is not drawn yet.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::words;
use crate::controls::{Ui, mix};
use crate::pod::{Participant, PodView};
use crate::theme::{radius, space, text};
use crate::widgets::{Button, CLEAR, Kind, avatar, button};

pub mod keys {
    use super::{Key, key};
    pub const GUEST: Key = key("pod.guest");
    pub const INVITE_SEAT: Key = key("pod.invite-seat");
    pub const LEAVE: Key = key("pod.leave");
    /// The host's "Invite" in the title bar (pod/Faces.svelte).
    pub const INVITE: Key = key("pod.invite");
}

/// From this many people on, the row shows pictures only (lib/pod.ts, CROWDED_FROM).
const CROWDED_FROM: usize = 4;

/// The line under a name (pod/People.svelte, `line`).
fn line(view: &PodView, person: &Participant) -> String {
    if person.presence == "reconnecting" {
        return words::RECONNECTING.into();
    }
    if person.presence == "gone" {
        return words::DISCONNECTED.into();
    }
    if view.adverts.contains(&person.id) {
        return words::IN_AD.into();
    }
    words::role_line(words::service(&person.provider), person.id == 0)
}

/// A person's disc and, unless the row is crowded, their name and line.
fn who(ui: &Ui, view: &PodView, person: &Participant, crowded: bool) -> Vec<Node> {
    let theme = ui.theme;
    let mut disc =
        avatar(ui, Some(&person.name), person.avatar.hue, 32.0, person.presence != "here");
    // The initial stands on an opaque disc, where the browser draws its text with ClearType.
    disc.item.look.lcd = true;
    let mut parts = vec![disc];
    if !crowded {
        parts.push(
            Node::new(Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .name("person-text")
            .child({
                // `.person__name`: at most 180 pixels wide.
                let mut name =
                    Node::ellipsis(person.name.clone(), ui.fonts, text::STRONG, theme.fg);
                name.style.max_size.width = length(180.0);
                name
            })
            .child(Node::ellipsis(
                line(view, person),
                ui.fonts,
                text::META,
                theme.fg_soft,
            )),
        );
    }
    parts
}

fn person_row() -> Style {
    Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(10.0), height: zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    }
}

/// A person the host can act on: it looks like the others until it is pointed at.
fn menu_button(ui: &mut Ui, key: Key, name: &'static str, label: &str, inside: Vec<Node>) -> Node {
    let theme = ui.theme;
    let state = ui.state(key);
    Node::new(Style {
        size: Size { width: auto(), height: length(44.0) },
        margin: Rect {
            left: length(-space::S2),
            right: length(-space::S2),
            top: zero(),
            bottom: zero(),
        },
        padding: Rect { left: length(space::S2), right: length(space::S2), ..Rect::zero() },
        flex_shrink: 0.0,
        ..person_row()
    })
    .name(name)
    .key(key)
    .access(accesskit::Role::Button, label)
    .look(Look {
        ground: Some(solid(mix(
            mix(CLEAR, theme.wash, state.hover),
            theme.wash_strong,
            state.press,
        ))),
        corners: Corners::orca(radius::CONTROL),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children(inside)
}

/// The row of people, with the way out of the Pod at its end. `invite` is whether the host has
/// the empty seat to offer, `note` the small soft line beside the way out (the simulated
/// player's name).
pub fn people(ui: &mut Ui, view: &PodView) -> Node {
    let theme = ui.theme;
    let hosting = view.is_host();
    let crowded = 1 + view.guests.len() >= CROWDED_FROM;
    let mut list = Vec::new();
    if let Some(host) = &view.host {
        list.push(Node::new(person_row()).name("person").children(who(ui, view, host, crowded)));
    }
    for guest in &view.guests {
        let mut inside = who(ui, view, guest, crowded);
        if hosting {
            inside.push(Node::icon(Icon::ChevronDown, 16.0, theme.fg_soft));
            let label = format!("{}, guest options", guest.name);
            let button =
                menu_button(ui, sub(keys::GUEST, u64::from(guest.id)), "guest", &label, inside);
            list.push(
                Node::new(Style {
                    display: Display::Flex,
                    min_size: Size { width: zero(), height: auto() },
                    ..Style::default()
                })
                .child(button),
            );
        } else {
            list.push(Node::new(person_row()).name("person").children(inside));
        }
    }
    if hosting && view.guests.len() < crate::pod::MAX_GUESTS {
        let inside = vec![
            avatar(ui, None, 0.0, 32.0, false),
            Node::new(Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .child(Node::text(
                ui.fonts.shape(words::INVITE_SOMEONE, &text::META),
                text::META.line,
                theme.fg_soft,
            )),
        ];
        let button = menu_button(ui, keys::INVITE_SEAT, "invite-seat", words::INVITE, inside);
        list.push(
            Node::new(Style {
                display: Display::Flex,
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .child(button),
        );
    }
    let list = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(if crowded { space::S3 } else { space::S6 }), height: zero() },
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: auto(),
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("people-list")
    .children(list);

    let mut end = Vec::new();
    if view.player.provider == "simulated" {
        end.push(Node::text(
            ui.fonts.shape(words::service("simulated"), &text::META),
            text::META.line,
            theme.fg_soft,
        ));
    }
    let mut leave = Button::new(
        keys::LEAVE,
        "leave",
        Kind::Quiet,
        if hosting { words::END_POD } else { words::LEAVE_POD },
    );
    leave.style = text::BODY;
    end.push(button(ui, leave));
    let end = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        flex_shrink: 0.0,
        min_size: Size { width: zero(), height: auto() },
        max_size: Size { width: percent(0.7), height: auto() },
        ..Style::default()
    })
    .name("people-end")
    .children(end);

    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        gap: Size { width: length(space::S4), height: zero() },
        size: Size { width: auto(), height: length(56.0) },
        padding: Rect { left: length(space::S6), right: length(space::S4), ..Rect::zero() },
        min_size: Size { width: zero(), height: auto() },
        max_size: Size { width: percent(1.0), height: auto() },
        ..Style::default()
    })
    .name("people")
    .children([list, end])
}

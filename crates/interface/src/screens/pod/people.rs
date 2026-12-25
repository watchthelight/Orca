// <wtl> project: orca | file: crates/interface/src/screens/pod/people.rs | author: watchthelight </wtl>
//! The people of the Pod in one row (pod/People.svelte): who they are, which player each uses,
//! who hosts, and the way out of the Pod at the end. The host reaches a guest's menu from the
//! guest's name: what guests may do, the offer of the Pod, taking a guest out. The end of the
//! row is also where a guest reads the host's offer and answers it.
//!
//! A crowded row shows only the pictures, and a pointer on one reads the name and line as a
//! tooltip (`hint`); the button that adds a person as a friend stands beside a name.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, Shadow, solid};

use super::{lines, words};
use crate::controls::{Ui, mix};
use crate::pod::{Participant, PodView, Seat};
use crate::theme::{radius, space, text};
use crate::transition::Effect;
use crate::widgets::{Button, CLEAR, Kind, avatar, avatar_face, button, sized_icon_button};

pub mod keys {
    use super::{Key, key};
    pub const GUEST: Key = key("pod.guest");
    pub const INVITE_SEAT: Key = key("pod.invite-seat");
    pub const LEAVE: Key = key("pod.leave");
    /// The host's "Invite" in the title bar (pod/Faces.svelte).
    pub const INVITE: Key = key("pod.invite");
    /// The guest menu's items.
    pub const ALLOW_QUEUE: Key = key("pod.guest-menu.queue");
    pub const ALLOW_PLAY: Key = key("pod.guest-menu.playback");
    pub const OFFER: Key = key("pod.guest-menu.offer");
    pub const REMOVE: Key = key("pod.guest-menu.remove");
    /// The offer's answers and the end question's.
    pub const ACCEPT: Key = key("pod.offer.accept");
    pub const DECLINE: Key = key("pod.offer.decline");
    pub const TAKE_BACK: Key = key("pod.offer.take-back");
    /// Beside the line about an advertisement: starts the track without waiting for it.
    pub const START_WITHOUT: Key = key("pod.start-without");
    pub const END_YES: Key = key("pod.end.yes");
    pub const END_NO: Key = key("pod.end.no");
    /// The icon beside a name that asks to be friends: `sub(BEFRIEND, seat)`.
    pub const BEFRIEND: Key = key("pod.befriend");
    /// The guest menu's Add friend.
    pub const MENU_FRIEND: Key = key("pod.guest-menu.friend");
}

/// From this many people on, the row shows pictures only (lib/pod.ts, CROWDED_FROM).
const CROWDED_FROM: usize = 4;

/// The same while "Start anyway" stands in the row, which takes the room of one of them.
fn crowded(view: &PodView) -> bool {
    1 + view.guests.len() + usize::from(view.can_start_without) >= CROWDED_FROM
}

/// One guest's menu as the shell holds it: whose it is, whether its removal was chosen once,
/// whether it is open (a menu that was closed is drawn on while it goes out) and how far it has
/// come, 0 to 1 (`:popover-open`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuestMenu {
    pub seat: Seat,
    pub removing: bool,
    pub open: bool,
    pub t: f32,
}

/// The seat of the empty chair in [`Row::seat_t`].
pub const INVITE_SEAT: Seat = 255;

/// What the row holds that the view does not: the menu, the end question, an accepted offer,
/// the lines the Pod last said, who may be asked to be friends and how far each seat and the
/// offer have faded in.
#[derive(Clone, Debug)]
pub struct Row<'a> {
    pub menu: Option<GuestMenu>,
    /// End Pod was chosen once with others in the Pod.
    pub asking: bool,
    /// Accept was pressed: this side is starting to host.
    pub accepting: bool,
    /// The last thing that did not work, or came out, in words.
    pub notice: Option<&'a str>,
    /// What came of asking somebody to be friends, in words.
    pub friend_notice: Option<&'a str>,
    /// This side's Orca id while friends are on.
    pub mine: Option<&'a str>,
    /// The ids already friends or asked.
    pub known: &'a [String],
    /// How far each seat has come in, 0 to 1; a seat not listed is all the way in.
    pub seat_t: Vec<(Seat, f32)>,
    /// The same for the offer's words and buttons.
    pub offer_t: f32,
}

impl Default for Row<'_> {
    fn default() -> Self {
        Self {
            menu: None,
            asking: false,
            accepting: false,
            notice: None,
            friend_notice: None,
            mine: None,
            known: &[],
            seat_t: Vec::new(),
            offer_t: 1.0,
        }
    }
}

impl Row<'_> {
    fn seat_in(&self, seat: Seat) -> f32 {
        self.seat_t.iter().find(|(each, _)| *each == seat).map_or(1.0, |(_, t)| *t)
    }
}

/// Whether the icon that asks somebody to be friends is offered for a person (People.svelte,
/// `canBefriend`).
pub fn can_befriend(
    view: &PodView,
    mine: Option<&str>,
    known: &[String],
    person: &Participant,
) -> bool {
    let (Some(mine), Some(id)) = (mine, person.orca_id.as_deref()) else { return false };
    id != mine && person.id != view.you && !known.iter().any(|each| each == id)
}

/// The icon beside a name (`.people__befriend`): an icon button with the people glyph at 18.
fn befriend_button(ui: &mut Ui, person: &Participant) -> Node {
    let key = sub(keys::BEFRIEND, u64::from(person.id));
    sized_icon_button(ui, key, "befriend", Icon::People, &lines::add_friend_of(&person.name), 18.0)
}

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

/// Name and line on pointing, where a crowded row shows only the picture (`hint`).
fn hint(view: &PodView, person: &Participant, crowded: bool) -> Option<String> {
    crowded.then(|| format!("{}, {}", person.name, line(view, person)))
}

/// A person's disc and, unless the row is crowded, their name and line.
fn who(ui: &mut Ui, view: &PodView, person: &Participant, crowded: bool) -> Vec<Node> {
    let theme = ui.theme;
    let away = person.presence != "here";
    // Their picture when they keep one: it fades into the next when it changes.
    let mut disc = avatar_face(
        ui,
        &format!("seat-{}", person.id),
        &person.name,
        person.avatar.hue,
        32.0,
        view.faces.of(person.id),
        away,
        !away,
    );
    // The initial stands on an opaque disc, where the browser draws its text with ClearType.
    if view.faces.of(person.id).is_none() {
        disc.item.look.lcd = true;
    }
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

/// A person the host can act on: it looks like the others until it is pointed at, or its menu
/// is open.
fn menu_button(
    ui: &mut Ui,
    key: Key,
    name: &'static str,
    label: &str,
    open: bool,
    inside: Vec<Node>,
) -> Node {
    let theme = ui.theme;
    let state = ui.state(key);
    let lit = if open { 1.0 } else { state.hover };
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
    .expanded(open)
    .look(Look {
        ground: Some(solid(mix(mix(CLEAR, theme.wash, lit), theme.wash_strong, state.press))),
        corners: Corners::orca(radius::CONTROL),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children(inside)
}

/// Why Transfer host is off, in words, or none when it works (People.svelte, `offerOff`).
fn offer_off(view: &PodView) -> Option<&'static str> {
    match view.can_offer.as_deref() {
        Some("needs_update") => Some(lines::TRANSFER_NEEDS_UPDATE),
        Some("unsupported") => Some(lines::TRANSFER_UNSUPPORTED),
        _ => None,
    }
}

/// One item of a guest's menu (`.people__item`): a place for a check, then the words, and under
/// them the reason when it is off.
#[allow(clippy::too_many_arguments)]
fn item(
    ui: &mut Ui,
    key: Key,
    name: &'static str,
    role: accesskit::Role,
    words: &str,
    checked: bool,
    soft: bool,
    why: Option<&str>,
) -> Node {
    let theme = ui.theme;
    let state = ui.state(key);
    let focused = ui.frame.focused == Some(key);
    let lit = if focused && ui.frame.focus_visible { 1.0 } else { state.hover };
    let ink = if soft { theme.fg_soft } else { theme.fg };
    let mark = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::CENTER,
        size: Size { width: length(18.0), height: length(18.0) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .children(checked.then(|| Node::icon(Icon::Check, 18.0, theme.fg)));
    let mut label = vec![Node::text(ui.fonts.shape(words, &text::BODY), text::BODY.line, ink)];
    if let Some(why) = why {
        label.push(Node::text(ui.fonts.shape(why, &text::META), text::META.line, theme.fg_soft));
    }
    let label = Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(2.0) },
        ..Style::default()
    })
    .children(label);
    let tip = why.unwrap_or_default().to_owned();
    let node = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        size: Size { width: percent(1.0), height: length(36.0) },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S3),
            top: zero(),
            bottom: zero(),
        },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(name)
    .title(tip)
    .key(key)
    .access(role, words)
    .look(Look {
        ground: Some(solid(mix(CLEAR, theme.wash, lit))),
        corners: Corners::orca(radius::ROW),
        // `[aria-disabled="true"]`: a control that cannot work right now is drawn at 45 percent.
        opacity: if soft { 0.45 } else { 1.0 },
        // `.people__item:focus-visible` draws its outline 2 pixels inside.
        outline: (focused && ui.frame.focus_visible).then_some((2.0, -2.0, theme.fg)),
        ..Look::default()
    })
    .children([mark, label]);
    if role == accesskit::Role::MenuItemCheckBox { node.toggled(checked) } else { node }
}

/// The width an item asks for: its padding, the check, the gap and the widest of its lines.
fn item_width(ui: &Ui, words: &str, why: Option<&str>) -> f32 {
    let widest = ui
        .fonts
        .shape(words, &text::BODY)
        .width
        .max(why.map_or(0.0, |why| ui.fonts.shape(why, &text::META).width));
    space::S2 + 18.0 + space::S2 + widest + space::S3
}

/// The menu opened on a guest (`.people__menu`): a raised panel under the guest's button, at
/// least 240 wide, what guests may do for all of them first, then what is done to this one.
fn guest_menu(
    ui: &mut Ui,
    view: &PodView,
    guest: &Participant,
    menu: GuestMenu,
    friend: bool,
) -> Node {
    let theme = ui.theme;
    let off = offer_off(view);
    let offered = view.offer == Some(guest.id);
    let remove = if menu.removing {
        lines::remove_guest_sure(&guest.name)
    } else {
        lines::remove_named(&guest.name)
    };
    let transfer = lines::transfer_host_to(&guest.name);
    let mut widest = item_width(ui, lines::MAY_QUEUE, None)
        .max(item_width(ui, lines::MAY_PLAY, None))
        .max(item_width(ui, &remove, None));
    if friend {
        widest = widest.max(item_width(ui, lines::ADD_FRIEND, None));
    }
    widest = widest.max(if offered {
        item_width(ui, lines::TRANSFER_TAKE_BACK, None)
    } else {
        item_width(ui, &transfer, off)
    });

    let mut group =
        Node::text(ui.fonts.shape(lines::ALL_GUESTS, &text::META), text::META.line, theme.fg_soft)
            .name("menu-group");
    group.style.margin =
        Rect { left: length(space::S2), right: zero(), top: length(space::S1), bottom: zero() };
    let mut rows = vec![
        group,
        item(
            ui,
            keys::ALLOW_QUEUE,
            "menu-queue",
            accesskit::Role::MenuItemCheckBox,
            lines::MAY_QUEUE,
            view.permissions.queue,
            false,
            None,
        ),
        item(
            ui,
            keys::ALLOW_PLAY,
            "menu-playback",
            accesskit::Role::MenuItemCheckBox,
            lines::MAY_PLAY,
            view.permissions.playback,
            false,
            None,
        ),
        Node::new(Style {
            size: Size { width: auto(), height: length(1.0) },
            margin: Rect {
                left: length(space::S2),
                right: length(space::S2),
                top: length(space::S1),
                bottom: length(space::S1),
            },
            flex_shrink: 0.0,
            ..Style::default()
        })
        .name("menu-rule")
        .inert()
        .look(Look { ground: Some(solid(theme.rule_soft)), ..Look::default() }),
    ];
    if friend {
        rows.push(item(
            ui,
            keys::MENU_FRIEND,
            "menu-friend",
            accesskit::Role::MenuItem,
            lines::ADD_FRIEND,
            false,
            false,
            None,
        ));
    }
    if offered {
        rows.push(item(
            ui,
            keys::OFFER,
            "menu-take-back",
            accesskit::Role::MenuItem,
            lines::TRANSFER_TAKE_BACK,
            false,
            false,
            None,
        ));
    } else {
        let off_now = off.is_some() || view.can_offer.as_deref() != Some("yes");
        rows.push(item(
            ui,
            keys::OFFER,
            "menu-offer",
            accesskit::Role::MenuItem,
            &transfer,
            false,
            off_now,
            off,
        ));
    }
    rows.push(item(
        ui,
        keys::REMOVE,
        "menu-remove",
        accesskit::Role::MenuItem,
        &remove,
        false,
        false,
        None,
    ));

    let width = (widest + 2.0 * space::S1 + 2.0).max(240.0);
    let node = Node::new(Style {
        position: Position::Absolute,
        // Under the guest's button, which is 44 high, 4 below it, from its left edge, 8 left
        // of the item the button hangs on.
        inset: Rect {
            top: length(44.0 + space::S1),
            left: length(-space::S2),
            right: auto(),
            bottom: auto(),
        },
        size: Size { width: length(width), height: auto() },
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        padding: Rect::length(space::S1),
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name("guest-menu")
    .top()
    .access(accesskit::Role::Menu, lines::GUEST_MENU)
    .look(Look {
        ground: Some(solid(theme.panel)),
        border: Some((1.0, theme.rule_soft)),
        corners: Corners::orca(radius::PANEL),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        backdrop: theme.panel_blur(),
        whole: true,
        ..Look::default()
    })
    .children(rows);
    let mut node = Effect::grow(menu.t).apply(node);
    node.item.inert |= !menu.open;
    node
}

/// The line the end of the row says: what did not work, how an offer came out, what an offer is
/// between others, or who the Pod waits for (People.svelte, `notice ?? offerLine ?? adWait`).
fn said(view: &PodView, row: &Row) -> Option<String> {
    if let Some(notice) = row.notice.or(row.friend_notice) {
        return Some(notice.to_owned());
    }
    let offered = view.offer.and_then(|seat| view.guests.iter().find(|g| g.id == seat));
    let to_me = view.offer == Some(view.you) && view.role == "guest";
    if let (Some(offered), Some(host), false, "guest") =
        (offered, view.host.as_ref(), to_me, view.role.as_str())
    {
        return Some(lines::offer_to_other(&host.name, &offered.name));
    }
    if view.adverts.is_empty() {
        return None;
    }
    let names: Vec<String> = view
        .host
        .iter()
        .chain(view.guests.iter())
        .filter(|p| view.adverts.contains(&p.id) && p.id != view.you)
        .map(|p| p.name.clone())
        .collect();
    // With "Start anyway" beside it the line has no room for a name. The name's own line says
    // "Playing an ad" then, except in a crowded row, which has the room.
    let yours = view.adverts.contains(&view.you);
    let short = names.iter().all(|name| name.chars().count() <= lines::ASK_NAME_CHARS);
    if view.can_start_without && !yours && !(crowded(view) && short) {
        return Some(lines::ad_wait(&[], false));
    }
    Some(lines::ad_wait(&names, yours))
}

/// The question or the button at the end of the row.
fn ending(ui: &mut Ui, view: &PodView, row: &Row, hosting: bool) -> Vec<Node> {
    let others = super::standing::others(view);
    let ask = |ui: &Ui, words: &str| {
        Node::text(ui.fonts.shape(words, &text::BODY), text::BODY.line, ui.theme.fg)
            .access(accesskit::Role::Status, words)
            .live(orca_ui::tree::Live::Polite)
    };
    fn word<'w>(
        kind: Kind,
        key: Key,
        name: &'static str,
        words: &'w str,
        disabled: bool,
    ) -> Button<'w> {
        let mut b = Button::new(key, name, kind, words).disabled(disabled);
        b.style = text::BODY;
        b
    }
    let offered = view.offer.and_then(|seat| view.guests.iter().find(|g| g.id == seat));
    let to_me = view.offer == Some(view.you) && view.role == "guest";
    if let (true, Some(host)) = (to_me, view.host.as_ref()) {
        let said = if row.accepting {
            lines::OFFER_STARTING.to_owned()
        } else {
            lines::offer_to_you(&host.name)
        };
        let busy = row.accepting || !view.can_host;
        let accept_tip =
            if view.can_host { lines::OFFER_ACCEPT_HINT } else { lines::OFFER_CANT_HOST };
        return vec![
            ask(ui, &said).title(lines::offer_to_you(&host.name)),
            button(ui, word(Kind::Solid, keys::ACCEPT, "accept", lines::OFFER_ACCEPT, busy))
                .title(accept_tip),
            button(
                ui,
                word(Kind::Quiet, keys::DECLINE, "decline", lines::OFFER_DECLINE, row.accepting),
            ),
        ];
    }
    if let (true, Some(offered)) = (hosting, offered) {
        return vec![
            ask(ui, &lines::offer_waiting(&offered.name))
                .title(lines::offer_waiting(&offered.name)),
            button(
                ui,
                word(Kind::Quiet, keys::TAKE_BACK, "take-back", lines::OFFER_TAKE_BACK, false),
            ),
        ];
    }
    if row.asking && !others.is_empty() {
        let names: Vec<String> = others.iter().map(|p| p.name.clone()).collect();
        let together = words::together(&names);
        let said = if others.len() == 1 && together.chars().count() <= lines::ASK_NAME_CHARS {
            lines::end_question(&together)
        } else {
            lines::END_QUESTION_ALL.to_owned()
        };
        return vec![
            ask(ui, &said).title(lines::end_question(&together)),
            button(ui, word(Kind::Line, keys::END_YES, "end-yes", words::END_POD, false)),
            button(ui, word(Kind::Quiet, keys::END_NO, "end-no", lines::CANCEL, false)),
        ];
    }
    let mut leave = Button::new(
        keys::LEAVE,
        "leave",
        Kind::Quiet,
        if hosting { words::END_POD } else { words::LEAVE_POD },
    );
    leave.style = text::BODY;
    vec![button(ui, leave)]
}

/// The row of people, with the way out of the Pod at its end. The host has the empty seat to
/// offer while the Pod has room, and the simulated player's name stands beside the way out.
pub fn people(ui: &mut Ui, view: &PodView, row: &Row) -> Node {
    let theme = ui.theme;
    let hosting = view.is_host();
    let crowded = crowded(view);
    let mut list = Vec::new();
    if let Some(host) = &view.host {
        let mut inside = who(ui, view, host, crowded);
        if can_befriend(view, row.mine, row.known, host) {
            inside.push(befriend_button(ui, host));
        }
        let node = Node::new(person_row())
            .name("person")
            .title(hint(view, host, crowded).unwrap_or_default())
            .children(inside);
        list.push(Effect::fade(row.seat_in(host.id)).apply(node));
    }
    for guest in &view.guests {
        let mut inside = who(ui, view, guest, crowded);
        if hosting {
            inside.push(Node::icon(Icon::ChevronDown, 16.0, theme.fg_soft));
            let label = lines::guest_menu_of(&guest.name);
            let mine = row.menu.filter(|menu| menu.seat == guest.id);
            let open = mine.is_some_and(|menu| menu.open);
            let button = menu_button(
                ui,
                sub(keys::GUEST, u64::from(guest.id)),
                "guest",
                &label,
                open,
                inside,
            );
            let button = button
                .title(hint(view, guest, crowded).unwrap_or_else(|| lines::GUEST_MENU.to_owned()));
            let button = Effect::fade(row.seat_in(guest.id)).apply(button);
            let mut cell = Node::new(Style {
                display: Display::Flex,
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .child(button);
            if let Some(menu) = mine.filter(|menu| menu.open || menu.t > 0.0) {
                let friend = can_befriend(view, row.mine, row.known, guest);
                cell = cell.child(guest_menu(ui, view, guest, menu, friend));
            }
            list.push(cell);
        } else {
            if can_befriend(view, row.mine, row.known, guest) {
                inside.push(befriend_button(ui, guest));
            }
            let node = Node::new(person_row())
                .name("person")
                .title(hint(view, guest, crowded).unwrap_or_default())
                .children(inside);
            list.push(Effect::fade(row.seat_in(guest.id)).apply(node));
        }
    }
    if hosting && !view.full() {
        // A crowded row shows the invite seat's circle alone, as it shows the people's
        // pictures alone (2.5.6 People.svelte: `.people--crowded .person__text`); the
        // button keeps its name for a screen reader. "Start anyway" needs the room as well.
        let mut inside = vec![avatar(ui, None, 0.0, 32.0, false)];
        if !crowded && !view.can_start_without {
            inside.push(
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
            );
        }
        let button =
            menu_button(ui, keys::INVITE_SEAT, "invite-seat", words::INVITE, false, inside)
                .title(words::INVITE);
        let button = Effect::fade(row.seat_in(INVITE_SEAT)).apply(button);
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
    // `overflow: hidden`: the names give way first, the end of the row keeps its buttons whole.
    let mut list = list;
    list.item.clip = true;

    let mut end = Vec::new();
    // The line the Pod last said: kept in the page while empty, drawn when it has words.
    if let Some(said) = said(view, row) {
        end.push(
            Node::text(ui.fonts.shape(&said, &text::META), text::META.line, theme.fg)
                .access(accesskit::Role::Status, said.clone())
                .live(orca_ui::tree::Live::Polite),
        );
        // The question before the end of the Pod and an offer have buttons of their own.
        if view.can_start_without && !row.asking && view.offer.is_none() {
            let mut start = Button::new(
                keys::START_WITHOUT,
                "start-without",
                Kind::Quiet,
                lines::START_WITHOUT,
            );
            start.style = text::BODY;
            end.push(button(ui, start).title(lines::START_WITHOUT_TIP));
        }
    }
    if view.player.provider == "simulated" {
        end.push(
            Node::text(
                ui.fonts.shape(words::service("simulated"), &text::META),
                text::META.line,
                theme.fg_soft,
            )
            .title(lines::SIMULATED_TIP),
        );
    }
    let offered = view.offer.is_some() && (view.offer == Some(view.you) || hosting);
    for node in ending(ui, view, row, hosting) {
        // The offer's words and buttons come in where they stand; the way out does not.
        end.push(if offered { Effect::fade(row.offer_t).apply(node) } else { node });
    }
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

/// The seats the guest's menu items act on, for the shell: the permissions the menu would set
/// when the item is pressed.
pub fn flipped(view: &PodView, what: Key) -> Option<(bool, bool)> {
    let now = &view.permissions;
    if what == keys::ALLOW_QUEUE {
        Some((!now.queue, now.playback))
    } else if what == keys::ALLOW_PLAY {
        Some((now.queue, !now.playback))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pod::Permissions;

    #[test]
    fn a_permission_item_flips_its_own_and_keeps_the_other() {
        let view = PodView {
            permissions: Permissions { queue: true, playback: false },
            ..PodView::default()
        };
        assert_eq!(flipped(&view, keys::ALLOW_QUEUE), Some((false, false)));
        assert_eq!(flipped(&view, keys::ALLOW_PLAY), Some((true, true)));
        assert_eq!(flipped(&view, keys::REMOVE), None);
    }

    #[test]
    fn only_a_person_with_an_id_who_is_not_this_side_and_not_yet_known_can_be_asked() {
        let person = |id: u8, orca: Option<&str>| Participant {
            id,
            orca_id: orca.map(str::to_owned),
            ..Participant::default()
        };
        let view = PodView { you: 0, ..PodView::default() };
        let known = vec!["friend".to_owned()];
        assert!(can_befriend(&view, Some("me"), &known, &person(1, Some("other"))));
        assert!(!can_befriend(&view, None, &known, &person(1, Some("other"))), "friends off");
        assert!(!can_befriend(&view, Some("me"), &known, &person(1, None)), "no id");
        assert!(!can_befriend(&view, Some("me"), &known, &person(1, Some("me"))), "this side");
        assert!(!can_befriend(&view, Some("me"), &known, &person(0, Some("other"))), "this seat");
        assert!(!can_befriend(&view, Some("me"), &known, &person(1, Some("friend"))), "known");
    }

    #[test]
    fn the_offer_is_off_with_its_reason_when_somebody_would_be_left_behind() {
        let mut view = PodView::default();
        assert_eq!(offer_off(&view), None);
        view.can_offer = Some("needs_update".into());
        assert_eq!(offer_off(&view), Some(lines::TRANSFER_NEEDS_UPDATE));
        view.can_offer = Some("unsupported".into());
        assert_eq!(offer_off(&view), Some(lines::TRANSFER_UNSUPPORTED));
    }

    #[test]
    fn the_others_read_who_the_offer_is_between() {
        let person =
            |id, name: &str| Participant { id, name: name.into(), ..Participant::default() };
        let mut view = PodView {
            role: "guest".into(),
            you: 2,
            host: Some(person(0, "Bash")),
            guests: vec![person(1, "Ana"), person(2, "Bo")],
            offer: Some(1),
            ..PodView::default()
        };
        let row = Row::default();
        assert_eq!(said(&view, &row).as_deref(), Some("Bash offered to transfer host to Ana."));
        // The one it is offered to reads the question where the buttons are instead.
        view.you = 1;
        assert_eq!(said(&view, &row), None);
        // What the Pod said last comes first.
        let row = Row { notice: Some("The offer ran out."), ..Row::default() };
        assert_eq!(said(&view, &row).as_deref(), Some("The offer ran out."));
    }
}

// <wtl> project: orca | file: crates/interface/src/screens/friends.rs | author: watchthelight </wtl>
//! Friends (screens/Friends.svelte): this person's friend code, adding someone by theirs, the
//! requests both ways, and each friend with whether they are online, a Pod they host and the
//! time spent together.

use orca_ui::anim::{Key, key, sub};
use orca_ui::sk;
use orca_ui::text::{Face, Style as TextStyle};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use crate::controls::Ui;
use crate::field::Field;
use crate::theme::{BAR_HEIGHT, radius, space, text};
use crate::widgets::{Button, Kind, avatar_picture, button, head};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("friends.back");
    pub const REFRESH: Key = key("friends.refresh");
    pub const MAKE_CODE: Key = key("friends.make-code");
    pub const COPY_CODE: Key = key("friends.copy-code");
    pub const FIELD: Key = key("friends.field");
    pub const ADD: Key = key("friends.add");
    pub const SETTINGS: Key = key("friends.settings");
    /// The rows' buttons: `sub(ACCEPT, index)` and so on.
    pub const ACCEPT: Key = key("friends.accept");
    pub const DECLINE: Key = key("friends.decline");
    pub const JOIN: Key = key("friends.join");
    pub const REMOVE: Key = key("friends.remove");
    pub const CANCEL: Key = key("friends.cancel");
    /// A friend's row in Settings: `sub(OPEN, index)`.
    pub const OPEN: Key = key("friends.open");
}

/// The words of the Friends screen (strings/friends.ts).
pub mod words {
    pub const TITLE: &str = "Friends";
    pub const BACK: &str = "Back";
    pub const REFRESH: &str = "Refresh";
    pub const OFF_LINE: &str =
        "Friends are off. Turn them on in Settings to add friends and see who is online.";
    pub const TO_SETTINGS: &str = "Open Settings";
    pub const YOUR_CODE: &str = "Your friend code";
    pub const CODE_LINE: &str = "Give it to someone you want as a friend. It works for a day.";
    pub const NEW_CODE: &str = "Make a code";
    pub const ANOTHER_CODE: &str = "New code";
    pub const COPY_CODE: &str = "Copy";
    pub const ADD_TITLE: &str = "Add a friend";
    pub const ADD_FIELD: &str = "Friend code";
    pub const ADD: &str = "Send request";
    pub const INCOMING: &str = "Friend requests";
    pub const OUTGOING: &str = "Requests you sent";
    pub const ACCEPT: &str = "Accept";
    pub const DECLINE: &str = "Decline";
    pub const CANCEL_REQUEST: &str = "Cancel request";
    pub const NONE: &str =
        "No friends yet. Share your code, or add the people you share a Pod with.";
    pub const ONLINE: &str = "Online";
    pub const OFFLINE: &str = "Not online";
    pub const JOIN: &str = "Ask to join";
    pub const REMOVE: &str = "Remove";
    pub const NEVER_TOGETHER: &str = "No Pods together yet";
    pub const REQUEST_SENT: &str = "Request sent. They see it the next time they open Friends.";
    pub const NOW_FRIENDS: &str = "You're friends.";
    pub const REQUEST_GONE: &str = "That request is no longer open.";
    pub const LIST_STALE: &str = "Couldn't refresh the list.";
    pub const CODE_COPIED: &str = "Copied";
    pub const CODE_NOT_COPIED: &str = "Couldn't copy the code. Press Ctrl+C.";

    /// A request taken back on a list older than their answer.
    pub fn accepted_meanwhile(name: &str) -> String {
        format!("{name} accepted your request. You're friends now.")
    }

    /// The name of a service as the friends strings give it.
    pub fn provider(provider: &str) -> &str {
        match provider {
            "spotify" => "Spotify",
            "tidal" => "TIDAL",
            "youtube_music" => "YouTube Music",
            "qobuz" => "Qobuz",
            "apple_music" => "Apple Music",
            "soundcloud" => "SoundCloud",
            "simulated" => "Test player",
            other => other,
        }
    }

    pub fn hosting(service: &str, people: u32, seats: u32) -> String {
        format!("Hosting a Pod on {}, {people} of {seats}", provider(service))
    }

    /// Hours and minutes, from milliseconds (lib/friends.ts, `hoursOf`).
    pub fn hours_of(ms: u64) -> String {
        let minutes = ms / 60_000;
        if minutes < 1 {
            return "under a minute".into();
        }
        let (hours, rest) = (minutes / 60, minutes % 60);
        match (hours, rest) {
            (0, rest) => format!("{rest} min"),
            (hours, 0) => format!("{hours} h"),
            (hours, rest) => format!("{hours} h {rest} min"),
        }
    }

    pub fn together(listened_ms: u64, pods: u32) -> String {
        format!(
            "{} listening together, {pods} {}",
            hours_of(listened_ms),
            if pods == 1 { "Pod" } else { "Pods" }
        )
    }
}

/// A person on a request or in a list: a name and the hue of their disc.
#[derive(Clone, Debug, Default)]
pub struct Person {
    pub name: String,
    pub hue: f64,
    /// The report service's id for them, which their picture is asked for by.
    pub id: String,
    /// Whether they keep a picture there.
    pub has_picture: bool,
    /// The picture, when it has come (`FriendFace.svelte`).
    pub picture: Option<orca_ui::sk::Image>,
}

/// A Pod a friend hosts.
#[derive(Clone, Debug)]
pub struct Hosting {
    pub provider: String,
    pub people: u32,
    pub seats: u32,
}

/// A friend, with what is known of them now.
#[derive(Clone, Debug)]
pub struct Friend {
    pub person: Person,
    pub online: bool,
    pub hosting: Option<Hosting>,
    /// Time listened together in milliseconds, and the number of Pods; `None` for never.
    pub together: Option<(u64, u32)>,
    /// Their line is not what it was at the last reading of the list: the row is marked for a
    /// moment (`friends__person--changed`).
    pub changed: bool,
}

/// What the copy of the friend code came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Copied {
    #[default]
    Idle,
    Copied,
    Failed,
}

/// What the Friends screen shows.
#[derive(Clone, Debug, Default)]
pub struct Friends {
    /// What the last change or reading came to, in words, under the add form.
    pub notice: Option<String>,
    /// A change went through but the list could not be read again after it.
    pub stale: bool,
    /// A change is on its way: the buttons that make one are disabled.
    pub busy: bool,
    pub copied: Copied,
    /// Friends are on (`standing.on`); with them off the screen only says so.
    pub on: bool,
    /// The friend code made, if any.
    pub code: Option<String>,
    pub incoming: Vec<Person>,
    pub friends: Vec<Friend>,
    pub outgoing: Vec<Person>,
}

/// A group's label: small, strong and soft.
pub(super) fn label(ui: &Ui, words: &str) -> Node {
    let style = text::META.weight(600.0);
    Node::text(ui.fonts.shape(words, &style), style.line, ui.theme.fg_soft)
}

pub(super) fn group(rows: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(space::S3) },
        ..Style::default()
    })
    .name("group")
    .children(rows)
}

pub(super) fn row(children: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        ..Style::default()
    })
    .name("row")
    .children(children)
}

/// A person's line (`.friends__person`): the disc, then what is said, then the buttons.
/// A row of the list marked as one whose line changed (`.friends__person--changed`): a tint
/// behind it, 4 pixels wider on every side, that comes and goes in the time of a change of
/// state. Nothing moves and nothing is drawn anew.
pub(super) fn marked(ui: &mut Ui, id: &str, changed: bool, mut row: Node) -> Node {
    let at = id
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let shown = ui.frame.tweens.to(
        sub(key("friends.changed"), at),
        f32::from(u8::from(changed)),
        crate::motion::duration::STATE as f32,
        crate::motion::curve::standard,
    );
    if shown > 0.0 {
        let tint = ui.theme.wash_strong;
        let mut under = Node::new(Style {
            position: Position::Absolute,
            inset: Rect::length(-space::S1),
            ..Style::default()
        })
        .name("changed")
        .look(Look {
            ground: Some(solid(sk::Color4f::new(tint.r, tint.g, tint.b, tint.a * shown))),
            corners: Corners::orca(radius::ROW + space::S1),
            ..Look::default()
        });
        under.item.look.opacity = 1.0;
        row.children.insert(0, under);
    }
    row
}

pub(super) fn person_row(children: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("person")
    .children(children)
}

/// A name that takes the room there is (`.friends__name`).
pub(super) fn name_of(ui: &Ui, name: &str) -> Node {
    let style = text::STRONG;
    let mut node = Node::ellipsis(name, ui.fonts, style, ui.theme.fg);
    node.style.flex_grow = 1.0;
    node.style.flex_shrink = 1.0;
    node.style.min_size.width = zero();
    node
}

/// One of the soft lines under a friend's name.
pub(super) fn sub_line(ui: &Ui, words: &str, dot: Option<bool>) -> Node {
    let theme = ui.theme;
    let style = text::BODY;
    let mut parts = Vec::new();
    if let Some(on) = dot {
        let colour = if on { theme.presence } else { theme.wash_strong };
        parts.push(Node::drawing(
            8.0,
            8.0,
            Box::new(move |canvas, rect| {
                orca_ui::layer::coverage(canvas, rect, |canvas| {
                    let mut paint = orca_ui::sk::Paint::new(colour, None);
                    paint.set_anti_alias(true);
                    canvas.draw_circle(rect.center(), 4.0, &paint);
                });
            }),
        ));
    }
    parts.push(Node::text(ui.fonts.shape(words, &style), style.line, theme.fg_soft));
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("sub")
    .children(parts)
}

fn friend_row(ui: &mut Ui, at: u64, friend: &Friend, busy: bool) -> Node {
    let mut lines = vec![
        name_of(ui, &friend.person.name),
        sub_line(
            ui,
            if friend.online { words::ONLINE } else { words::OFFLINE },
            Some(friend.online),
        ),
    ];
    if let Some(h) = &friend.hosting {
        lines.push(sub_line(ui, &words::hosting(&h.provider, h.people, h.seats), None));
    }
    lines.push(sub_line(
        ui,
        &match friend.together {
            None => words::NEVER_TOGETHER.to_string(),
            Some((ms, pods)) => words::together(ms, pods),
        },
        None,
    ));
    let mut text = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_shrink: 1.0,
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("friend-text")
    .children(lines);
    text.style.flex_basis = auto();
    let mut cells = vec![face(ui, &friend.person, 36.0), text];
    if friend.hosting.as_ref().is_some_and(|h| h.people < h.seats) {
        cells.push(button(ui, Button::new(sub(keys::JOIN, at), "join", Kind::Solid, words::JOIN)));
    }
    cells.push(button(
        ui,
        Button::new(sub(keys::REMOVE, at), "remove", Kind::Quiet, words::REMOVE).disabled(busy),
    ));
    let row = person_row(cells);
    marked(ui, &friend.person.id, friend.changed, row)
}

/// A friend or a listed host: their picture when they keep one, else their disc
/// (`FriendFace.svelte`).
pub fn face(ui: &mut Ui, person: &Person, size: f32) -> Node {
    avatar_picture(ui, &person.id, &person.name, person.hue, size, person.picture.as_ref())
}

pub(super) fn request_row(ui: &mut Ui, person: &Person, buttons: Vec<Node>) -> Node {
    let mut cells = vec![face(ui, person, 36.0), name_of(ui, &person.name)];
    cells.extend(buttons);
    person_row(cells)
}

pub(super) fn list(rows: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(space::S3) },
        ..Style::default()
    })
    .name("list")
    .children(rows)
}

/// The Friends screen. `typed` is the field for a friend code.
pub fn friends(ui: &mut Ui, view: &Friends, typed: &mut Field) -> Node {
    let theme = ui.theme;
    let mut after = Vec::new();
    if view.on {
        let mut refresh = button(
            ui,
            Button::new(keys::REFRESH, "refresh", Kind::Quiet, words::REFRESH).disabled(view.busy),
        );
        refresh.style.margin.left = auto();
        after.push(refresh);
    }
    let head = head(ui, keys::BACK, words::BACK, words::TITLE, after);
    let mut body = Vec::new();
    if !view.on {
        body.push(Node::paragraph(words::OFF_LINE, text::BODY, theme.fg_soft, Align::Start));
        body.push(
            button(ui, Button::new(keys::SETTINGS, "settings", Kind::Solid, words::TO_SETTINGS))
                .name("settings"),
        );
        for node in body.iter_mut().skip(1) {
            node.style.align_self = Some(AlignItems::FLEX_START);
        }
    } else {
        let mut code_row = Vec::new();
        if let Some(code) = &view.code {
            // `.friends__code`: mono, tabular, spaced 0.18em.
            let style =
                TextStyle::new(Face::Mono, 500.0, 14.0, 20.0).tabular().spacing(14.0 * 0.18);
            let shaped = ui.fonts.shape(code, &style);
            // A code the window could not copy stands selected, as the page leaves it, for a
            // copy by hand: the browser's highlight under white letters.
            if view.copied == Copied::Failed {
                let (wide, line) = (shaped.width, style.line);
                code_row.push(Node::drawing(
                    wide,
                    line,
                    Box::new(move |canvas, rect| {
                        let mut paint =
                            orca_ui::sk::Paint::new(orca_ui::tree::rgba(0, 120, 215, 1.0), None);
                        paint.set_anti_alias(false);
                        canvas.draw_rect(rect, &paint);
                        let baseline = shaped.baseline(rect.top, line);
                        shaped.draw(
                            canvas,
                            rect.left,
                            baseline,
                            orca_ui::tree::rgba(255, 255, 255, 1.0),
                        );
                    }),
                ));
            } else {
                code_row.push(Node::text(shaped, style.line, theme.fg));
            }
            // The code is a live region (`aria-live="polite"`): a new one is read out.
            if let Some(last) = code_row.last_mut() {
                let node = std::mem::take(last);
                *last = node
                    .access(accesskit::Role::Status, code.clone())
                    .live(orca_ui::tree::Live::Polite);
            }
            let said =
                if view.copied == Copied::Copied { words::CODE_COPIED } else { words::COPY_CODE };
            let mut copy = button(ui, Button::new(keys::COPY_CODE, "copy", Kind::Line, said));
            copy.style.min_size.width = length(88.0);
            code_row.push(copy);
        }
        code_row.push(button(
            ui,
            Button::new(
                keys::MAKE_CODE,
                "make-code",
                Kind::Line,
                if view.code.is_none() { words::NEW_CODE } else { words::ANOTHER_CODE },
            )
            .disabled(view.busy),
        ));
        let mut code_group = vec![
            label(ui, words::YOUR_CODE),
            Node::paragraph(words::CODE_LINE, text::BODY, theme.fg_soft, Align::Start),
            row(code_row),
        ];
        // `.friends__notice` is kept out of sight until the copy fails.
        if view.copied == Copied::Failed {
            code_group.push(
                Node::paragraph(words::CODE_NOT_COPIED, text::BODY, theme.fg, Align::Start)
                    .access(accesskit::Role::Status, words::CODE_NOT_COPIED)
                    .live(orca_ui::tree::Live::Polite),
            );
        }
        body.push(group(code_group));
        let mut field = typed.node(ui, keys::FIELD, "field", words::ADD_FIELD, words::ADD_FIELD);
        field.style.size.width = auto();
        field.style.flex_grow = 1.0;
        field.style.flex_shrink = 1.0;
        field.style.flex_basis = length(100.0);
        field.style.min_size.width = zero();
        let ready = crate::screens::friends::clean_code(&typed.text).len() == 8;
        let add = button(
            ui,
            Button::new(keys::ADD, "add", Kind::Solid, words::ADD).disabled(!ready || view.busy),
        );
        body.push(group(vec![label(ui, words::ADD_TITLE), row(vec![field, add])]));
        if let Some(notice) = &view.notice {
            body.push(
                Node::paragraph(notice.clone(), text::BODY, theme.fg, Align::Start)
                    .access(accesskit::Role::Status, notice.clone())
                    .live(orca_ui::tree::Live::Polite),
            );
        }
        if view.stale {
            let refresh = button(
                ui,
                Button::new(keys::REFRESH, "refresh-stale", Kind::Line, words::REFRESH)
                    .disabled(view.busy),
            );
            body.push(
                Node::new(Style {
                    display: Display::Flex,
                    align_items: AlignItems::CENTER,
                    gap: Size { width: length(space::S3), height: zero() },
                    ..Style::default()
                })
                .name("stale")
                .access(accesskit::Role::Status, words::LIST_STALE)
                .live(orca_ui::tree::Live::Polite)
                .children([
                    Node::text(
                        ui.fonts.shape(words::LIST_STALE, &text::BODY),
                        text::BODY.line,
                        theme.fg,
                    ),
                    refresh,
                ]),
            );
        }
        if !view.incoming.is_empty() {
            let rows = view
                .incoming
                .iter()
                .enumerate()
                .map(|(at, person)| {
                    let at = at as u64;
                    let buttons = vec![
                        button(
                            ui,
                            Button::new(
                                sub(keys::ACCEPT, at),
                                "accept",
                                Kind::Solid,
                                words::ACCEPT,
                            )
                            .disabled(view.busy),
                        ),
                        button(
                            ui,
                            Button::new(
                                sub(keys::DECLINE, at),
                                "decline",
                                Kind::Line,
                                words::DECLINE,
                            )
                            .disabled(view.busy),
                        ),
                    ];
                    request_row(ui, person, buttons)
                })
                .collect();
            body.push(group(vec![label(ui, words::INCOMING), list(rows)]));
        }
        let mut all = vec![label(ui, words::TITLE)];
        if view.friends.is_empty() {
            all.push(Node::paragraph(words::NONE, text::BODY, theme.fg_soft, Align::Start));
        } else {
            let rows = view
                .friends
                .iter()
                .enumerate()
                .map(|(at, friend)| friend_row(ui, at as u64, friend, view.busy))
                .collect();
            all.push(list(rows));
        }
        body.push(group(all));
        if !view.outgoing.is_empty() {
            let rows = view
                .outgoing
                .iter()
                .enumerate()
                .map(|(at, person)| {
                    let buttons = vec![button(
                        ui,
                        Button::new(
                            sub(keys::CANCEL, at as u64),
                            "cancel",
                            Kind::Line,
                            words::CANCEL_REQUEST,
                        )
                        .disabled(view.busy),
                    )];
                    request_row(ui, person, buttons)
                })
                .collect();
            body.push(group(vec![label(ui, words::OUTGOING), list(rows)]));
        }
    }
    let body = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(space::S5) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("friends-body")
    .children(body);
    let column = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_shrink: 0.0,
        max_size: Size { width: length(640.0), height: auto() },
        padding: Rect {
            left: length(space::S6),
            right: length(space::S6),
            top: length(space::S6),
            bottom: length(BAR_HEIGHT + space::S6),
        },
        gap: Size { width: zero(), height: length(space::S5) },
        ..Style::default()
    })
    .name("friends-column")
    .children([head, body]);
    // As tall as the window under the title bar: the page scrolls inside it.
    let high = length(ui.frame.size.1 - BAR_HEIGHT);
    Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::CENTER,
        // The column is as tall as what is in it, and the page scrolls over it.
        align_items: AlignItems::FLEX_START,
        size: Size { width: percent(1.0), height: high },
        ..Style::default()
    })
    .name("friends")
    // The page scrolls inside the whole width, so the back arrow left of the title is not
    // cut off; its still state is the top.
    .scrolls(0.0)
    .scrollbar(ui.theme.rule)
    .child(column)
}

/// A friend code as typed: letters only, upper case, at most eight (lib/friends.ts).
pub fn clean_code(typed: &str) -> String {
    typed.to_uppercase().chars().filter(char::is_ascii_uppercase).take(8).collect()
}

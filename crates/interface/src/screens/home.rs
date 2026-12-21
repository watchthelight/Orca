// <wtl> project: orca | file: crates/interface/src/screens/home.rs | author: watchthelight </wtl>
//! Home (screens/Home.svelte): which music player is in use, and the two ways into a Pod.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, Shadow, solid};

use super::installation::Installation;
use crate::widgets::{Button, Kind as WidgetKind, button};

use crate::controls::{Ui, mix};
use crate::marks::{Player, paint_mark};
use crate::strings;
use crate::theme::{BAR_HEIGHT, radius, space, text};
use crate::transition::{self, Crossing, swap};

/// What the home screen shows.
#[derive(Clone, Debug)]
pub struct Home {
    pub player: Player,
    /// What is known about the player: "Connected" and the like. Empty before the first
    /// reading.
    pub presence: &'static str,
    pub version: Option<String>,
    /// What can be done about the player from its row: open it, or restart it.
    pub act: Option<Act>,
    /// The menu of players is open, with each one's state.
    pub menu: Option<Vec<(Player, &'static str)>>,
    /// Why the last Pod could not begin, under the buttons.
    pub failure: Option<String>,
    /// Said once, in the failure's place when there is no failure: the older Orca the
    /// installer replaced. A press on it puts it away.
    pub said: Option<String>,
}

/// A Pod being made, as the page's Home shows it (`creating` and `waiting` of Home.svelte).
#[derive(Clone, Copy, Debug, Default)]
pub struct Wait {
    /// A Pod is being created and is not there yet: the player's row and the footer are inert.
    pub creating: bool,
    /// It has taken longer than a moment (WAIT_MS): the buttons say Connecting and Cancel and
    /// the rest steps back.
    pub waiting: bool,
}

/// The labels of the two large buttons, which cross where they stand when they change
/// (`Swap.svelte`).
#[derive(Debug, Default)]
pub struct Labels {
    pub create: Crossing<String>,
    pub join: Crossing<String>,
}

/// What the player's row offers beside its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Open,
    Restart,
}

/// The keys of the home screen's controls.
pub mod keys {
    use super::{Key, key};
    pub const PLAYER: Key = key("home.player");
    pub const CREATE: Key = key("home.create");
    pub const JOIN: Key = key("home.join");
    pub const SETTINGS: Key = key("home.settings");
    pub const FRIENDS: Key = key("home.friends");
    pub const ACT: Key = key("home.act");
    /// The one-time line under the buttons.
    pub const SAID: Key = key("home.said");
    /// The menu's rows: `sub(MENU, index)`.
    pub const MENU: Key = key("home.menu");
}

const CLEAR: sk::Color4f = sk::Color4f::new(0.0, 0.0, 0.0, 0.0);

fn flex_row(gap: f32) -> Style {
    Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(gap), height: length(0.0) },
        ..Style::default()
    }
}

/// The player's row (ui/PlayerSelect.svelte): its mark, name and state, and the chevron of
/// the menu behind it.
fn player_row(ui: &mut Ui, home: &Home) -> Node {
    let theme = ui.theme;
    let state = ui.state(keys::PLAYER);
    let mark_colour = home.player.colour(&theme);
    let player = home.player;
    let mark = Node::drawing(
        36.0,
        36.0,
        Box::new(move |canvas, rect| paint_mark(canvas, rect, player, mark_colour)),
    );
    // The words make room for what the row offers (`.player__text--short`).
    let room = if home.act.is_some() { 84.0 } else { 0.0 };
    let words = Node::new(Style {
        display: Display::Grid,
        flex_grow: 1.0,
        flex_basis: zero(),
        min_size: Size { width: length(0.0), height: auto() },
        padding: Rect { right: length(room), ..Rect::zero() },
        ..Style::default()
    })
    .name("player-text")
    .child(Node::new(Style { display: Display::Flex, ..Style::default() }).child(Node::text(
        ui.fonts.shape(player.name(), &text::LABEL),
        text::LABEL.line,
        theme.fg,
    )))
    .child(
        Node::new(Style {
            display: Display::Flex,
            min_size: Size { width: auto(), height: length(16.0) },
            ..Style::default()
        })
        .title(if home.presence == strings::players::RUNNING {
            strings::players::no_session(player.name())
        } else {
            String::new()
        })
        .child(Node::text(
            ui.fonts.shape(home.presence, &text::META),
            text::META.line,
            theme.fg_soft,
        )),
    );
    let pick = Node::new(Style {
        size: Size { width: length(320.0 + space::S2 + space::S3), height: length(56.0) },
        margin: Rect {
            left: length(-space::S2),
            right: length(-space::S3),
            top: zero(),
            bottom: zero(),
        },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S3),
            top: zero(),
            bottom: zero(),
        },
        ..flex_row(space::S3)
    })
    .name("player-pick")
    .key(keys::PLAYER)
    .access(
        accesskit::Role::Button,
        format!("{}: {}, {}", strings::players::LABEL, player.name(), home.presence),
    )
    .look(Look {
        ground: Some(solid(mix(
            mix(CLEAR, theme.wash, if home.menu.is_some() { 1.0 } else { state.hover }),
            theme.wash_strong,
            state.press,
        ))),
        corners: Corners::orca(radius::CONTROL),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children([mark, words, Node::icon(Icon::ChevronDown, 20.0, theme.fg)]);
    let mut children = vec![pick];
    if let Some(act) = home.act {
        let (short, label) = match act {
            Act::Open => (strings::players::OPEN_SHORT, format!("Open {}", player.name())),
            Act::Restart => (strings::players::RESTART_SHORT, format!("Restart {}", player.name())),
        };
        let mut b = Button::new(keys::ACT, "player-act", WidgetKind::Quiet, short);
        b.style = text::STRONG;
        let mut node = button(ui, b);
        // On the row, before the chevron, in the middle of its height; the ink is the
        // foreground, not the soft one of a quiet button.
        node.style.position = Position::Absolute;
        node.style.inset = Rect {
            top: length(12.0),
            right: length(space::S3 + 20.0),
            left: auto(),
            bottom: auto(),
        };
        recolour(&mut node, theme.fg);
        node.item.access = Some((accesskit::Role::Button, label));
        if act == Act::Restart {
            node = node.title(strings::players::restart_why(player.name()));
        }
        children.push(node);
    }
    if let Some(menu) = &home.menu {
        children.push(player_menu(ui, player, menu));
    }
    Node::new(Style {
        position: Position::Relative,
        display: Display::Grid,
        justify_items: AlignItems::START,
        ..Style::default()
    })
    .name("player")
    .children(children)
}

/// Gives every word and icon in a box this colour.
fn recolour(node: &mut Node, colour: sk::Color4f) {
    match &mut node.item.content {
        orca_ui::tree::Content::Text { colour: c, .. }
        | orca_ui::tree::Content::Icon { colour: c, .. } => *c = colour,
        _ => {}
    }
    for child in &mut node.children {
        recolour(child, colour);
    }
}

/// The menu of players (`.player__menu`): under the row, as wide as it, a raised surface with
/// a row for each player and a check by the one in use. It opens with the focus on that row.
fn player_menu(ui: &mut Ui, selected: Player, menu: &[(Player, &'static str)]) -> Node {
    let theme = ui.theme;
    let mut rows = Vec::new();
    for (index, (player, presence)) in menu.iter().enumerate() {
        let key = sub(keys::MENU, index as u64);
        let state = ui.state(key);
        let focused = ui.frame.focused == Some(key);
        let lit = if focused { 1.0 } else { state.hover };
        let colour = player.colour(&theme);
        let p = *player;
        let mark = Node::drawing(
            28.0,
            28.0,
            Box::new(move |canvas, rect| paint_mark(canvas, rect, p, colour)),
        );
        let words =
            Node::new(Style {
                display: Display::Grid,
                flex_grow: 1.0,
                flex_basis: zero(),
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .child(Node::new(Style { display: Display::Flex, ..Style::default() }).child(
                Node::text(ui.fonts.shape(player.name(), &text::LABEL), text::LABEL.line, theme.fg),
            ))
            .child(
                Node::new(Style {
                    display: Display::Flex,
                    min_size: Size { width: auto(), height: length(16.0) },
                    ..Style::default()
                })
                .child(Node::text(
                    ui.fonts.shape(presence, &text::META),
                    text::META.line,
                    theme.fg_soft,
                )),
            );
        let mut parts = vec![mark, words];
        if *player == selected {
            parts.push(Node::icon(Icon::Check, 18.0, theme.fg));
        }
        rows.push(
            Node::new(Style {
                size: Size { width: percent(1.0), height: length(48.0) },
                padding: Rect {
                    left: length(space::S2),
                    right: length(space::S3),
                    top: zero(),
                    bottom: zero(),
                },
                ..flex_row(space::S3)
            })
            .name("menu-row")
            .key(key)
            .access(accesskit::Role::MenuItemRadio, format!("{}, {}", player.name(), presence))
            .look(Look {
                ground: Some(solid(mix(CLEAR, theme.wash, lit))),
                corners: Corners::orca(radius::ROW),
                // `.player__item:focus-visible` draws its outline 2 pixels inside.
                outline: (focused && ui.frame.focus_visible).then_some((2.0, -2.0, theme.fg)),
                ..Look::default()
            })
            .children(parts),
        );
    }
    Node::new(Style {
        position: Position::Absolute,
        inset: Rect {
            top: length(56.0 + space::S1),
            left: length(-space::S2),
            right: auto(),
            bottom: auto(),
        },
        size: Size { width: length(320.0 + space::S2 + space::S3), height: auto() },
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        padding: Rect::length(space::S1),
        border: Rect::length(1.0),
        ..Style::default()
    })
    .name("player-menu")
    .top()
    .access(accesskit::Role::Menu, strings::players::LABEL)
    .look(Look {
        ground: Some(solid(theme.menu)),
        border: Some((1.0, theme.rule_soft)),
        corners: Corners::orca(radius::PANEL),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        ..Look::default()
    })
    .children(rows)
}

/// The two large buttons' colours: at rest, under a pointer and under a press, with the ink
/// and the border.
struct Kind {
    rest: sk::Color4f,
    hover: sk::Color4f,
    press: sk::Color4f,
    ink: sk::Color4f,
    border: sk::Color4f,
}

/// One of the two large buttons: a glyph at the left edge and the words in the middle. The
/// glyph is `glyph` as clear (it goes while a Pod is awaited), and the words cross when they
/// change if `labels` is given.
#[allow(clippy::too_many_arguments)]
fn action(
    ui: &mut Ui,
    name: &'static str,
    key: Key,
    icon: Icon,
    words: &str,
    kind: Kind,
    glyph: f32,
    labels: Option<(&mut Crossing<String>, Key)>,
) -> Node {
    let state = ui.state(key);
    let glyph = Node::new(Style {
        position: Position::Absolute,
        // CSS counts the insets from inside the 1 pixel border, Taffy from outside it. The top
        // is where the browser puts a box with its top left open: in the middle of the 52
        // pixels of the content box.
        inset: Rect {
            left: length(1.0 + space::S5),
            right: auto(),
            top: length(1.0 + (52.0 - 20.0) / 2.0),
            bottom: auto(),
        },
        display: Display::Grid,
        ..Style::default()
    })
    .child(Node::icon(icon, 20.0, kind.ink))
    .look(Look { opacity: glyph, ..Look::default() });
    let fonts = ui.fonts;
    let ink = kind.ink;
    let label = |words: &str| Node::text(fonts.shape(words, &text::ACTION), text::ACTION.line, ink);
    let label = match labels {
        Some((crossing, base)) => swap(ui.frame.tweens, crossing, base, words, label, true),
        None => label(words),
    };
    Node::new(Style {
        justify_content: JustifyContent::CENTER,
        size: Size { width: auto(), height: length(54.0) },
        padding: Rect {
            left: length(space::S4),
            right: length(space::S4),
            top: zero(),
            bottom: zero(),
        },
        border: Rect::length(1.0),
        ..flex_row(space::S2)
    })
    .name(name)
    .key(key)
    .access(accesskit::Role::Button, words)
    .look(Look {
        ground: Some(solid(mix(mix(kind.rest, kind.hover, state.hover), kind.press, state.press))),
        border: Some((1.0, kind.border)),
        corners: Corners::orca(12.0),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children([glyph, label])
}

/// A quiet button of the footer: an icon of 18 and a word, soft until pointed at.
fn quiet(ui: &mut Ui, name: &'static str, key: Key, icon: Icon, words: &str) -> Node {
    let theme = ui.theme;
    let state = ui.state(key);
    let ink = if ui.frame.hovered == Some(key) { theme.fg } else { theme.fg_soft };
    Node::new(Style {
        size: Size { width: auto(), height: length(32.0) },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: zero(),
            bottom: zero(),
        },
        border: Rect::length(1.0),
        justify_content: JustifyContent::CENTER,
        ..flex_row(space::S2)
    })
    .name(name)
    .key(key)
    .access(accesskit::Role::Button, words)
    .look(Look {
        ground: Some(solid(mix(
            mix(CLEAR, theme.wash, state.hover),
            theme.wash_strong,
            state.press,
        ))),
        corners: Corners::orca(radius::ROW),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children([
        Node::icon(icon, 18.0, ink),
        Node::text(ui.fonts.shape(words, &text::BODY), text::BODY.line, ink),
    ])
}

/// The home screen as a tree of boxes.
pub fn home(ui: &mut Ui, home: &Home) -> Node {
    home_with(ui, home, Wait::default(), None, &Installation::default())
}

/// The home screen while a Pod may be being made. `labels` keeps the words of the two buttons
/// from one frame to the next, so that they cross when they change.
pub fn home_with(
    ui: &mut Ui,
    home: &Home,
    wait: Wait,
    labels: Option<&mut Labels>,
    installation: &Installation,
) -> Node {
    let theme = ui.theme;
    // `.home__rest` and `.home__glyph` ease their opacity over a state change.
    let ms = crate::motion::duration::STATE as f32;
    let step = crate::motion::curve::standard;
    let aside = f32::from(u8::from(wait.waiting));
    let aside = ui.frame.tweens.to(transition::keys::SOFT ^ 0x484f_4d45, aside, ms, step);
    let glyph = 1.0 - aside;
    let rest = 1.0 - 0.55 * aside;
    let (create_labels, join_labels) = match labels {
        Some(labels) => (
            Some((&mut labels.create, transition::keys::LABEL ^ 0x43)),
            Some((&mut labels.join, transition::keys::LABEL ^ 0x4a)),
        ),
        None => (None, None),
    };
    let create_words = if wait.waiting { strings::pod::CONNECTING } else { strings::home::CREATE };
    let join_words = if wait.waiting { strings::pod::CANCEL } else { strings::home::JOIN };
    let create = action(
        ui,
        "create",
        keys::CREATE,
        Icon::Plus,
        create_words,
        Kind {
            rest: theme.solid,
            hover: theme.solid_hover,
            press: theme.solid_press,
            ink: theme.on_solid,
            border: CLEAR,
        },
        glyph,
        create_labels,
    );
    let join = action(
        ui,
        "join",
        keys::JOIN,
        Icon::ArrowRight,
        join_words,
        Kind {
            rest: theme.lift,
            hover: theme.lift_hover,
            press: theme.wash_strong,
            ink: theme.fg,
            border: theme.rule,
        },
        glyph,
        join_labels,
    );
    let actions = Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S3) },
        ..Style::default()
    })
    .name("actions")
    .children([create, join]);
    let mut player = player_row(ui, home);
    player.item.look.opacity = rest;
    player.item.inert = wait.creating;
    let stack = Node::new(Style {
        position: Position::Relative,
        size: Size { width: length(320.0), height: auto() },
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S6) },
        ..Style::default()
    })
    .name("stack")
    .children([player, actions])
    .children(home.failure.as_ref().or(home.said.as_ref()).map(|failure| {
        let said = home.failure.is_none();
        // `.home__under`: just under the buttons, across the column, centered.
        Node::new(Style {
            position: Position::Absolute,
            inset: Rect { top: percent(1.0), left: zero(), right: auto(), bottom: auto() },
            margin: Rect { top: length(space::S4), ..Rect::zero() },
            size: Size { width: percent(1.0), height: auto() },
            display: Display::Grid,
            ..Style::default()
        })
        .name("under")
        .child({
            let line = Node::paragraph(
                failure.clone(),
                text::META,
                theme.fg,
                orca_ui::tree::Align::Center,
            )
            .access(accesskit::Role::Status, failure.clone())
            .live(orca_ui::tree::Live::Polite);
            if said { line.key(keys::SAID) } else { line }
        })
    }));
    let settings = quiet(ui, "settings", keys::SETTINGS, Icon::Settings, strings::home::SETTINGS);
    let friends = quiet(ui, "friends", keys::FRIENDS, Icon::People, strings::FRIENDS);
    let mut foot = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: zero(), right: zero(), bottom: zero(), top: auto() },
        justify_content: JustifyContent::SPACE_BETWEEN,
        padding: Rect {
            left: length(space::S3),
            right: length(space::S5),
            top: zero(),
            bottom: length(space::S3),
        },
        ..flex_row(0.0)
    })
    .name("foot")
    .children([settings, friends])
    .children(installation.controls(ui, true));
    foot.item.look.opacity = rest;
    foot.item.inert = wait.creating;
    if let Some(version) = &home.version {
        foot = foot.child(Node::text(
            ui.fonts.shape(&format!("Running {version}"), &text::META.tabular()),
            text::META.line,
            theme.fg_soft,
        ));
    }
    Node::new(Style {
        position: Position::Relative,
        size: Size { width: percent(1.0), height: percent(1.0) },
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        padding: Rect { bottom: length(BAR_HEIGHT), ..Rect::zero() },
        ..Style::default()
    })
    .name("home")
    .children([
        stack,
        foot,
        crate::widgets::connecting_line(wait.waiting, crate::strings::pod::CONNECTING),
    ])
}

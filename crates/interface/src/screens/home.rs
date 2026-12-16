// <wtl> project: orca | file: crates/interface/src/screens/home.rs | author: watchthelight </wtl>
//! Home (screens/Home.svelte): which music player is in use, and the two ways into a Pod.
//! Nothing else is needed to begin, so nothing else is here.

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use crate::controls::{Ui, mix};
use crate::marks::{Player, paint_mark};
use crate::strings;
use crate::theme::{BAR_HEIGHT, radius, space, text};

/// What the home screen shows.
#[derive(Clone, Debug)]
pub struct Home {
    pub player: Player,
    /// What is known about the player: "Connected" and the like. Empty before the first
    /// reading.
    pub presence: &'static str,
    pub version: Option<String>,
}

/// The keys of the home screen's controls.
pub mod keys {
    use super::{Key, key};
    pub const PLAYER: Key = key("home.player");
    pub const CREATE: Key = key("home.create");
    pub const JOIN: Key = key("home.join");
    pub const SETTINGS: Key = key("home.settings");
    pub const FRIENDS: Key = key("home.friends");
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
    let words = Node::new(Style {
        display: Display::Grid,
        flex_grow: 1.0,
        min_size: Size { width: length(0.0), height: auto() },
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
            mix(CLEAR, theme.wash, state.hover),
            theme.wash_strong,
            state.press,
        ))),
        corners: Corners::orca(radius::CONTROL),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children([mark, words, Node::icon(Icon::ChevronDown, 20.0, theme.fg)]);
    Node::new(Style {
        display: Display::Grid,
        justify_items: AlignItems::START,
        ..Style::default()
    })
    .name("player")
    .child(pick)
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

/// One of the two large buttons: a glyph at the left edge and the words in the middle.
fn action(ui: &mut Ui, name: &'static str, key: Key, icon: Icon, words: &str, kind: Kind) -> Node {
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
    .child(Node::icon(icon, 20.0, kind.ink));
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
    .children([
        glyph,
        Node::text(ui.fonts.shape(words, &text::ACTION), text::ACTION.line, kind.ink),
    ])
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
    let theme = ui.theme;
    let create = action(
        ui,
        "create",
        keys::CREATE,
        Icon::Plus,
        strings::home::CREATE,
        Kind {
            rest: theme.solid,
            hover: theme.solid_hover,
            press: theme.solid_press,
            ink: theme.on_solid,
            border: CLEAR,
        },
    );
    let join = action(
        ui,
        "join",
        keys::JOIN,
        Icon::ArrowRight,
        strings::home::JOIN,
        Kind {
            rest: theme.lift,
            hover: theme.lift_hover,
            press: theme.wash_strong,
            ink: theme.fg,
            border: theme.rule,
        },
    );
    let actions = Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S3) },
        ..Style::default()
    })
    .name("actions")
    .children([create, join]);
    let player = player_row(ui, home);
    let stack = Node::new(Style {
        position: Position::Relative,
        size: Size { width: length(320.0), height: auto() },
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S6) },
        ..Style::default()
    })
    .name("stack")
    .children([player, actions]);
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
    .children([settings, friends]);
    if let Some(version) = &home.version {
        foot = foot.child(Node::text(
            ui.fonts.shape(version, &text::META.tabular()),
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
    .children([stack, foot])
}

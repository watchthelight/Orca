// <wtl> project: orca | file: crates/interface/src/screens/settings.rs | author: watchthelight </wtl>
//! Settings (screens/Settings.svelte): a fixed list of categories on the left and one pane
//! beside it. This file has the list and the first category, Profile: the name, saved in one
//! step, and the picture. The other categories come after it.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use crate::controls::{Ui, mix};
use crate::field::Field;
use crate::screens::settings_panes::{
    self, Beyond, FriendsPane, HelpPane, Inner, PlayerPane, PrivacyPane, SkyPane, UpdatesPane,
};
use crate::theme::{radius, space, text};
use crate::widgets::{Button, CLEAR, Kind, avatar_with, button};

pub mod keys {
    use super::{Key, key};
    pub const BACK: Key = key("settings.back");
    /// The categories: `sub(TAB, index)`.
    pub const TAB: Key = key("settings.tab");
    /// The ground that glides to the chosen category (`.settings__glide`).
    pub const GLIDE: Key = key("settings.glide");
    pub const NAME: Key = key("settings.name");
    pub const SAVE: Key = key("settings.save");
    pub const USE_SPOTIFY: Key = key("settings.picture.spotify");
    pub const USE_DISCORD: Key = key("settings.picture.discord");
}

/// The words of Settings and of the choice of picture (strings/settings.ts, picture.ts,
/// pod.ts).
pub mod words {
    pub const TITLE: &str = "Settings";
    pub const BACK: &str = "Back";
    /// The categories in the list, in their order.
    pub const PANES: [&str; 7] =
        ["Profile", "Music player", "Sky", "Friends", "Privacy", "Updates", "Help & about"];
    pub const NAME_TITLE: &str = "Your name";
    pub const NAME_HINT: &str = "The people in your Pod see this name.";
    pub const NAME_TOO_LONG: &str = "The name can be up to 40 characters.";
    pub const NAME_WHEN: &str = "Saved names show in your next Pod.";
    pub const NAME_WHEN_IN_POD: &str = "A saved name shows in this Pod at once.";
    pub const SAVE_NAME: &str = "Save";
    pub const PICTURE_TITLE: &str = "Your picture";
    pub const PICTURE_LINE: &str = "The people in your Pod see it next to your name.";
    pub const USING_COLOR: &str = "Using your color.";
    pub const USING_PICTURE: &str = "Using your picture.";
    pub const SIGN_IN_FIRST: &str = "Sign in to a music service to use its profile picture.";
    pub const USE_COLOR: &str = "Use my color instead";

    pub fn using_from(service: &str) -> String {
        format!("Using your {service} picture.")
    }

    pub fn use_from(service: &str) -> String {
        format!("Use my {service} picture")
    }

    pub fn not_in_build(service: &str) -> String {
        format!(
            "This build has no sign-in for {service}. It was built without the service's client id."
        )
    }
}

/// The categories, in the order of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Profile,
    Player,
    Sky,
    Friends,
    Privacy,
    Updates,
    Help,
}

impl Pane {
    pub const ALL: [Pane; 7] = [
        Pane::Profile,
        Pane::Player,
        Pane::Sky,
        Pane::Friends,
        Pane::Privacy,
        Pane::Updates,
        Pane::Help,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|each| *each == self).unwrap_or(0)
    }
}

/// Where the picture comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The listener's color.
    Color,
    /// A music service or Discord, by its name.
    Service(String),
}

/// What the Profile category knows.
#[derive(Clone, Debug)]
pub struct Profile {
    /// The name as kept.
    pub saved: String,
    /// The hue of the listener's disc.
    pub hue: f64,
    /// Where the picture comes from now.
    pub source: Source,
    /// The services signed in to that a picture can be taken from, by name.
    pub signed_in: Vec<String>,
    /// Services that have a sign-in button this build cannot make work.
    pub missing: Vec<String>,
    /// Whether this copy has Discord's app, so its picture can be asked for.
    pub discord_available: bool,
    /// The person is in a Pod now.
    pub in_pod: bool,
}

/// What Settings shows.
#[derive(Clone, Debug)]
pub struct Settings {
    pub pane: Pane,
    pub profile: Profile,
    pub player: PlayerPane,
    pub sky: SkyPane,
    pub friends: FriendsPane,
    pub privacy: PrivacyPane,
    pub updates: UpdatesPane,
    pub help: HelpPane,
}

/// A button that is only an icon (`.button--quiet` of 32 pixels with `Icon` inside, 20 pixels).
fn back(ui: &mut Ui) -> Node {
    let mut b =
        button(ui, Button::new(keys::BACK, "back", Kind::Quiet, words::BACK).icon(Icon::ArrowLeft));
    // Only the icon: no words and no gap for them, 32 pixels across.
    let ink = ui.theme.fg_soft_or(ui.frame.hovered == Some(keys::BACK));
    b.children = vec![Node::icon(Icon::ArrowLeft, 20.0, ink)];
    b.style.size.width = length(32.0);
    b.style.padding = Rect::zero();
    b
}

/// The list of categories, with the ground of the chosen one under its row.
fn side(ui: &mut Ui, pane: Pane) -> Node {
    let theme = ui.theme;
    let top = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        margin: Rect { left: length(-space::S2), ..Rect::zero() },
        ..Style::default()
    })
    .name("settings-top")
    .children([
        back(ui),
        Node::text(ui.fonts.shape(words::TITLE, &text::HEADING), text::HEADING.line, theme.fg),
    ]);
    // Rows are 36 pixels with 2 between them: the block moves 38 a row, on the shared move
    // time and curve (`transition: translate var(--t-move) var(--ease)`).
    let at = ui.frame.tweens.to(
        keys::GLIDE,
        38.0 * pane.index() as f32,
        crate::motion::duration::MOVE as f32,
        crate::motion::curve::standard,
    );
    let glide = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: length(0.0), right: length(0.0), top: length(at), bottom: auto() },
        size: Size { width: auto(), height: length(36.0) },
        ..Style::default()
    })
    .name("glide")
    .look(Look {
        ground: Some(solid(theme.wash_strong)),
        corners: Corners::orca(radius::ROW),
        ..Look::default()
    });
    let mut rows = vec![glide];
    for (index, each) in Pane::ALL.iter().enumerate() {
        let k = sub(keys::TAB, index as u64);
        let state = ui.state(k);
        let chosen = *each == pane;
        let style = if chosen { text::STRONG } else { text::BODY };
        let ink = if chosen { theme.fg } else { mix(theme.fg_soft, theme.fg, state.hover) };
        rows.push(
            Node::new(Style {
                display: Display::Flex,
                align_items: AlignItems::CENTER,
                size: Size { width: auto(), height: length(36.0) },
                padding: Rect {
                    left: length(space::S3),
                    right: length(space::S3),
                    top: zero(),
                    bottom: zero(),
                },
                ..Style::default()
            })
            .name("tab")
            .key(k)
            .access(accesskit::Role::Tab, words::PANES[index])
            .look(Look {
                ground: Some(solid(mix(CLEAR, theme.wash, state.hover))),
                corners: Corners::orca(radius::ROW),
                outline: ui.focus_ring(state).map(|(w, _, c)| (w, -2.0, c)),
                ..Look::default()
            })
            .child(Node::text(
                ui.fonts.shape(words::PANES[index], &style),
                style.line,
                ink,
            )),
        );
    }
    let list = Node::new(Style {
        position: Position::Relative,
        display: Display::Grid,
        gap: Size { width: zero(), height: length(2.0) },
        ..Style::default()
    })
    .name("settings-list")
    .children(rows);
    let rule = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { right: length(-1.0), top: length(0.0), bottom: length(0.0), left: auto() },
        size: Size { width: length(1.0), height: auto() },
        ..Style::default()
    })
    .name("settings-rule")
    .look(Look { ground: Some(solid(theme.rule_soft)), ..Look::default() });
    Node::new(Style {
        position: Position::Relative,
        display: Display::Grid,
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(space::S4) },
        padding: Rect {
            left: length(space::S6),
            right: length(space::S3),
            top: length(space::S6),
            bottom: length(space::S4),
        },
        border: Rect { right: length(1.0), ..Rect::zero() },
        ..Style::default()
    })
    .name("settings-side")
    .access(accesskit::Role::TabList, words::TITLE)
    .children([top, list, rule])
}

/// A section's name (`.settings__head`): small, strong and soft, in a row 24 high that has
/// room beside it for the moment a change is felt.
fn heading(ui: &Ui, title: &str) -> Node {
    let style = text::META.weight(600.0);
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: auto(), height: length(24.0) },
        ..Style::default()
    })
    .name("settings-head")
    .child(Node::text(ui.fonts.shape(title, &style), style.line, ui.theme.fg_soft))
}

fn group(rows: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S2) },
        ..Style::default()
    })
    .name("settings-group")
    .children(rows)
}

fn grid(gap: f32, rows: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(gap) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children(rows)
}

fn name_group(ui: &mut Ui, profile: &Profile, typed: &mut Field) -> Node {
    let theme = ui.theme;
    let kept = typed.text.trim();
    let too_long = kept.chars().count() > crate::screens::name::MAX_NAME;
    let changed = kept != profile.saved.trim();
    let fits = crate::screens::name::name_fits(&typed.text);
    let mut input = typed.node(ui, keys::NAME, "name-field", words::NAME_TITLE, "");
    input.style.size.width = auto();
    input.style.flex_grow = 0.0;
    input.style.flex_shrink = 1.0;
    input.style.flex_basis = length(320.0);
    input.style.min_size.width = zero();
    let save = button(
        ui,
        Button::new(keys::SAVE, "save", Kind::Line, words::SAVE_NAME).disabled(!changed || !fits),
    );
    let row = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("settings-namerow")
    .children([input, save]);
    let when = if profile.in_pod { words::NAME_WHEN_IN_POD } else { words::NAME_WHEN };
    let said = if too_long {
        words::NAME_TOO_LONG.to_string()
    } else {
        format!("{} {when}", words::NAME_HINT)
    };
    let colour = if too_long { theme.fg } else { theme.fg_soft };
    group(vec![
        heading(ui, words::NAME_TITLE),
        row,
        Node::paragraph(said, text::META, colour, Align::Start),
    ])
}

fn picture_group(ui: &mut Ui, profile: &Profile) -> Node {
    let theme = ui.theme;
    let now = match &profile.source {
        Source::Color => words::USING_COLOR.to_string(),
        Source::Service(name) => words::using_from(name),
    };
    let current = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        ..Style::default()
    })
    .name("picture-now")
    .children([
        avatar_with(ui, Some(&profile.saved), profile.hue, 56.0, false, false),
        Node::text(ui.fonts.shape(&now, &text::BODY), text::BODY.line, theme.fg_soft),
    ]);
    let mut parts = vec![current];
    if profile.signed_in.is_empty() {
        parts.push(Node::paragraph(words::SIGN_IN_FIRST, text::META, theme.fg_soft, Align::Start));
    }
    // One stack of buttons, every one as wide as the widest.
    let mut choices = Vec::new();
    for (index, service) in profile.signed_in.iter().enumerate() {
        let label = words::use_from(service);
        choices.push(button(
            ui,
            Button::new(sub(keys::USE_SPOTIFY, index as u64), "use-service", Kind::Line, &label),
        ));
    }
    let discord = words::use_from("Discord");
    choices.push(button(
        ui,
        Button::new(keys::USE_DISCORD, "use-discord", Kind::Line, &discord)
            .disabled(!profile.discord_available),
    ));
    parts.push(
        Node::new(Style {
            display: Display::Grid,
            justify_self: Some(AlignItems::START),
            gap: Size { width: zero(), height: length(space::S2) },
            ..Style::default()
        })
        .name("picture-choices")
        .children(choices),
    );
    if profile.signed_in.is_empty() && !profile.missing.is_empty() {
        parts.push(Node::paragraph(
            words::not_in_build(&profile.missing.join(" and ")),
            text::META,
            theme.fg_soft,
            Align::Start,
        ));
    }
    if !profile.discord_available {
        parts.push(Node::paragraph(
            words::not_in_build("Discord"),
            text::META,
            theme.fg_soft,
            Align::Start,
        ));
    }
    group(vec![
        heading(ui, words::PICTURE_TITLE),
        Node::paragraph(words::PICTURE_LINE, text::BODY, theme.fg_soft, Align::Start),
        grid(space::S3, parts).name("picture"),
    ])
}

/// The pane of one category: its name, then what it holds.
fn pane(
    ui: &mut Ui,
    view: &Settings,
    typed: &mut Field,
    code: &mut Field,
    beyond: &mut Beyond,
) -> Node {
    let title = words::PANES[view.pane.index()];
    let head = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        min_size: Size { width: auto(), height: length(32.0) },
        ..Style::default()
    })
    .name("settings-heading")
    .child(Node::text(ui.fonts.shape(title, &text::HEADING), text::HEADING.line, ui.theme.fg));
    // A page in place of the category: its own way back and name, and what it holds.
    let inner = match (beyond.inner, view.pane) {
        (Some(Inner::FriendSettings), Pane::Friends) => Some(Inner::FriendSettings),
        (Some(Inner::FriendSettings), _) => None,
        (other, _) => other,
    };
    let page = if let Some(which) = inner {
        settings_panes::inner_page(ui, which, beyond)
    } else {
        let body = match view.pane {
            Pane::Profile => grid(
                space::S6,
                vec![name_group(ui, &view.profile, typed), picture_group(ui, &view.profile)],
            ),
            Pane::Player => settings_panes::player(ui, &view.player),
            Pane::Sky => settings_panes::sky(ui, &view.sky, &mut beyond.sky),
            Pane::Friends => {
                let friend =
                    beyond.friend.as_ref().map(|each| settings_panes::friend_page(ui, each));
                settings_panes::friends_pane(ui, &view.friends, code, friend)
            }
            Pane::Privacy => settings_panes::privacy(ui, &view.privacy, beyond),
            Pane::Updates => settings_panes::updates(ui, &view.updates),
            Pane::Help => settings_panes::help(ui, &view.help),
        };
        grid(space::S6, vec![head, body]).name("settings-page")
    };
    let column = Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::START,
        size: Size { width: length(560.0), height: auto() },
        margin: Rect { left: length(space::S8), ..Rect::zero() },
        padding: Rect { top: length(space::S6), bottom: length(space::S8), ..Rect::zero() },
        gap: Size { width: zero(), height: length(space::S6) },
        ..Style::default()
    })
    .name("settings-column")
    .child(page);
    // A block, so that the column is as tall as what is in it and the pane scrolls over it.
    Node::new(Style {
        display: Display::Block,
        min_size: Size { width: zero(), height: zero() },
        size: Size { width: auto(), height: percent(1.0) },
        ..Style::default()
    })
    .name("settings-pane")
    .scrolls(0.0)
    .classic_scrollbar()
    .access(accesskit::Role::TabPanel, title)
    .child(column)
}

/// Settings. `typed` is the field holding the name, `code` the one for a friend code.
pub fn settings(ui: &mut Ui, view: &Settings, typed: &mut Field, code: &mut Field) -> Node {
    settings_with(ui, view, typed, code, &mut Beyond::default())
}

/// The same, with what Settings holds beyond its tabs as the program keeps it: the two fields
/// of Sky's place, the page that stands in place of a category, and what is open in it.
pub fn settings_with(
    ui: &mut Ui,
    view: &Settings,
    typed: &mut Field,
    code: &mut Field,
    beyond: &mut Beyond,
) -> Node {
    let side = side(ui, view.pane);
    let pane = pane(ui, view, typed, code, beyond);
    Node::new(Style {
        size: Size { width: percent(1.0), height: percent(1.0) },
        min_size: Size { width: zero(), height: zero() },
        display: Display::Grid,
        grid_template_columns: vec![length(200.0), minmax(zero(), fr(1.0))],
        // The one row is as tall as the window: a pane that is longer scrolls in it.
        grid_template_rows: vec![minmax(zero(), fr(1.0))],
        ..Style::default()
    })
    .name("settings")
    .children([side, pane])
}

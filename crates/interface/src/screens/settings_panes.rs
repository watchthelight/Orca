// <wtl> project: orca | file: crates/interface/src/screens/settings_panes.rs | author: watchthelight </wtl>
//! The categories of Settings after Profile (screens/Settings.svelte): Music player, Sky,
//! Friends, Privacy, Updates, and Help and about. Each is a function from what it knows to the
//! boxes of its pane.

use orca_ui::anim::{Key, key, sub};
use orca_ui::sk;
use orca_ui::text::Style as TextStyle;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use crate::controls::{Ui, mix};
use crate::field::Field;
use crate::marks::{Player, paint_mark};
use crate::screens::friends::{self, Friends};
use crate::theme::{radius, space, text};
use crate::widgets::{Button, CLEAR, Kind, avatar_with, button, checkbox};

pub mod keys {
    use super::{Key, key};
    /// The players in the list: `sub(PLAYER, index)`; `OPEN` and `SIGN` likewise.
    pub const PLAYER: Key = key("settings.player");
    pub const OPEN: Key = key("settings.player.open");
    pub const SIGN: Key = key("settings.account");
    pub const CLEAR: Key = key("settings.matches.clear");
    pub const SKY_LIVE: Key = key("settings.sky.live");
    pub const COVER_LIGHT: Key = key("settings.sky.cover-light");
    pub const FRIEND_SETTINGS: Key = key("settings.friend-settings");
    pub const USAGE: Key = key("settings.usage");
    pub const DISCORD: Key = key("settings.discord");
    pub const PRIVACY: Key = key("settings.privacy");
    pub const TERMS: Key = key("settings.terms");
    pub const SEE_WHAT: Key = key("settings.usage.see-what");
    pub const CHECK: Key = key("settings.updates.check");
    pub const AUTO_CHECKS: Key = key("settings.updates.auto");
    pub const COPY_EMAIL: Key = key("settings.help.copy");
    pub const SEND_LOGS: Key = key("settings.help.logs");
    pub const SHOW_INTRO: Key = key("settings.help.intro");
    pub const LICENSES: Key = key("settings.licenses");
    pub const SPONSOR: Key = key("settings.help.sponsor");
}

/// The words of these categories (strings/settings.ts, players.ts, friends.ts, help.ts).
pub mod words {
    pub const PLAYER_LABEL: &str = "Music player";
    pub const CONNECTED: &str = "Connected";
    pub const NOT_VISIBLE: &str = "Not visible to Orca";
    pub const NOT_RUNNING: &str = "Not running";
    pub const SIGN_IN_TITLE: &str = "Sign-in";
    pub const ACCOUNTS_LINE: &str = "Sign in to use your TIDAL library. Sign-in opens in your browser, and Orca never sees your password.";
    pub const SIGN_IN: &str = "Sign in";
    pub const SIGN_OUT: &str = "Sign out";
    pub const CANCEL_SIGN_IN: &str = "Cancel";
    pub const SIGNED_IN: &str = "Signed in";
    pub const NOT_SIGNED_IN: &str = "Not signed in";
    pub const WAITING: &str = "Waiting for the browser";
    pub const NO_SIGN_IN: &str = "Not in this build";
    pub const MATCHES: &str = "Track matches";
    pub const MATCHES_LINE: &str =
        "Orca saves matches between tracks of different services on this computer.";
    pub const CLEAR_MATCHES: &str = "Clear matches";
    pub const MATCHES_IN_POD: &str =
        "Matches can't be cleared during a Pod. Leave the Pod, then clear them.";

    pub fn open(name: &str) -> String {
        format!("Open {name}")
    }

    pub fn no_sign_in_why(service: &str) -> String {
        format!(
            "This build has no sign-in for {service}. It was built without the service's client id."
        )
    }

    pub const SKY_TITLE: &str = "Sky";
    pub const SKY_LIVE_NAME: &str = "Follow the sun";
    pub const SKY_LIVE_LINE: &str = "The light behind the window follows the real sun, from daylight through sunset to night. It needs a place to know where the sun is.";
    pub const COVER_LIGHT_NAME: &str = "Light the window with the cover";
    pub const COVER_LIGHT_LINE: &str = "While a track plays, its cover is the light behind the window. Turned off, the sky stays there while you listen.";

    pub const FRIEND_SETTINGS: &str = "Friend settings";
    pub const OFF_IN_SETTINGS: &str = "Friends are off. Turn them on in Friend settings.";
    pub const MONTH_TITLE: &str = "This month";
    pub const THIS_COMPUTER: &str = "On this computer";
    pub const MONTH_NOBODY: &str = "No Pods with friends yet this month";
    pub const REFRESH: &str = "Refresh";

    pub fn month_time(ms: u64) -> String {
        format!("{} in Pods", super::friends::words::hours_of(ms))
    }

    pub fn month_most(name: &str, ms: u64) -> String {
        let name = if name.is_empty() { "a friend" } else { name };
        format!("Most with {name}, {}", super::friends::words::hours_of(ms))
    }

    pub fn last_together(day: &str) -> String {
        format!("Last Pod together {day}")
    }

    pub fn streak(days: u32) -> String {
        format!("{days} days in a row")
    }

    pub const PRIVACY_TITLE: &str = "Privacy";
    pub const PRIVACY_POLICY: &str = "Privacy policy";
    pub const TERMS: &str = "Terms of use";
    pub const USAGE: &str = "Send usage counts";
    pub const USAGE_LINE: &str = "At most once a day, Orca sends how many Pods you had and how long they ran, which services were in them, how well they stayed in step and which features you used. The counts carry no name, account or id.";
    pub const USAGE_SEE_WHAT: &str = "What the next report holds";
    pub const DISCORD_NAME: &str = "Show Orca in my Discord status";
    pub const DISCORD_LINE: &str = "While Orca and Discord both run on this computer, your Discord status shows Orca with its icon, and \"In a Pod, 3 of 8\" while you're in one. Only the number of people is shown, never a track or anyone's name. Nothing goes to Orca's services.";
    pub const DISCORD_UNAVAILABLE: &str = "This copy of Orca can't show itself in Discord: it was built without Orca's Discord app id.";
    pub const DISCORD_SHOWN: &str = "Discord shows Orca now.";
    pub const DISCORD_WAITING: &str =
        "Discord isn't running, or hasn't answered yet. Orca shows there once Discord starts.";

    pub const UPDATES: &str = "Updates";
    pub const CHECK_UPDATES: &str = "Check for updates";
    pub const CHECKING_UPDATES: &str = "Checking for updates";
    pub const UP_TO_DATE: &str = "This is the newest version.";
    pub const AUTO_CHECKS: &str = "Check for updates automatically";
    pub const AUTO_CHECKS_LINE: &str = "At startup and once a day, Orca asks its release page on GitHub for a newer version and shows a button in the title bar when there is one. Nothing installs until you press it.";
    pub const DESKTOP_SHORTCUT: &str = "Desktop shortcut";
    pub const UPDATE_NOT_IN_DEBUG: &str = "A development build doesn't update itself.";
    pub const INSTALL_UPDATE_LINE: &str = "Downloads the new version from Orca's release page on GitHub, checks its signature, then restarts Orca.";

    pub fn update_found(version: &str) -> String {
        format!("Version {version} is available.")
    }

    pub fn install_update(version: &str) -> String {
        format!("Install version {version}")
    }

    pub fn installing_update(version: &str) -> String {
        format!("Installing version {version}")
    }

    pub const HELP_TITLE: &str = "Help";
    pub const SUPPORT_LINE: &str = "Questions, problems or ideas: write to";
    pub const SUPPORT_EMAIL: &str = "orca@watchthelight.org";
    pub const COPY_EMAIL: &str = "Copy address";
    pub const SEND_LOGS_LINE: &str =
        "Tell us what went wrong and send Orca's log with it. Review the log before sending.";
    pub const SEND_LOGS: &str = "Send logs";
    pub const SHOW_INTRO: &str = "Show the intro again";
    pub const INTRO_IN_POD: &str = "The intro opens on the start screen. Leave the Pod to see it.";
    pub const ABOUT: &str = "About";
    pub const VERSION: &str = "Version";
    pub const RUNTIME: &str = "WebView2";
    pub const RUNTIME_UNKNOWN: &str = "Version unknown";
    /// The native program's row in place of WebView2's: what draws the window.
    pub const RENDERER: &str = "Renderer";
    pub const RENDERER_OF: &str = "Skia with DirectWrite";
    pub const GRAPHICS: &str = "Graphics";
    pub fn graphics_of(card: Option<&str>) -> String {
        match card {
            Some(card) => format!("Direct3D 12, {card}"),
            None => "Direct3D 12".to_string(),
        }
    }
    pub const PROTOCOL: &str = "Protocol";
    pub const LICENSE: &str = "License";
    pub const LICENSE_OF: &str = "Orca Source License 1.0";
    pub const SHOW_LICENSES: &str = "Show licenses";
    pub const SPONSOR: &str = "Sponsor";
    pub const COPYRIGHT: &str = "Copyright \u{a9} watchthelight 2026";

    pub fn version_of(version: &str, debug: bool) -> String {
        if debug { format!("{version}, debug build") } else { version.to_string() }
    }

    pub fn protocol_of(name: &str, minor: u32) -> String {
        format!("{name}, minor version {minor}")
    }
}

/// How a player stands (lib/players.ts, `Presence`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Connected,
    Running,
    NotRunning,
}

/// One player in the list.
#[derive(Clone, Copy, Debug)]
pub struct PlayerRow {
    pub player: Player,
    pub presence: Presence,
    /// Orca can open it: it is not running, or it is reached through its app and not signed in.
    pub open: bool,
}

/// Where a service's sign-in stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignIn {
    /// The build has no client id for it.
    NotInBuild,
    Waiting,
    SignedIn,
    SignedOut,
}

/// What Music player knows.
#[derive(Clone, Debug)]
pub struct PlayerPane {
    pub selected: Player,
    pub rows: Vec<PlayerRow>,
    /// The services that have a sign-in (not the ones Orca reaches through their app).
    pub accounts: Vec<(Player, SignIn)>,
    pub in_pod: bool,
}

/// What Sky knows.
#[derive(Clone, Copy, Debug)]
pub struct SkyPane {
    pub follow_sun: bool,
    pub cover_light: bool,
}

/// This month's time in Pods.
#[derive(Clone, Debug)]
pub struct Month {
    pub pod_ms: u64,
    /// The friend of the month: their name and the time with them.
    pub most: Option<(String, u64)>,
    pub local: bool,
}

/// What a friend's row says besides what the Friends screen does.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    /// The day of the last Pod together, as the interface writes it.
    pub last_day: Option<String>,
    pub streak: u32,
}

/// What the Friends category knows.
#[derive(Clone, Debug, Default)]
pub struct FriendsPane {
    pub list: Friends,
    pub month: Option<Month>,
    /// One per friend of `list`.
    pub extra: Vec<Extra>,
}

/// What the usage choice and its preview are.
#[derive(Clone, Copy, Debug)]
pub struct Usage {
    pub enabled: bool,
}

/// What Privacy knows.
#[derive(Clone, Debug)]
pub struct PrivacyPane {
    pub usage: Option<Usage>,
    pub discord_on: bool,
    /// Whether this copy has Discord's app id; `None` until known.
    pub discord_available: Option<bool>,
    pub discord_shown: bool,
}

/// Where the update check stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    Idle,
    Checking,
    Newest,
    Found { version: String, installable: bool },
    Installing { version: String },
}

/// What Updates knows.
#[derive(Clone, Debug)]
pub struct UpdatesPane {
    pub update: Update,
    pub auto_checks: bool,
    /// The desktop shortcut's state when it can be read.
    pub shortcut: Option<bool>,
}

/// The build's facts (lib/info.ts).
#[derive(Clone, Debug)]
pub struct Info {
    pub version: String,
    pub debug: bool,
    pub runtime: Runtime,
    pub protocol: String,
    pub protocol_minor: u32,
}

/// What draws the interface, for its row under About.
#[derive(Clone, Debug)]
pub enum Runtime {
    /// The WebView program (2.5.6 and the laboratory): WebView2's version, if it is known.
    WebView(Option<String>),
    /// The native program: the card it draws with, if one was chosen.
    Native(Option<String>),
}

/// What Help and about knows.
#[derive(Clone, Debug)]
pub struct HelpPane {
    pub info: Option<Info>,
    pub in_pod: bool,
}

/// A paragraph of a width no larger than `ch` characters of its own font (`max-width: 52ch`).
fn limited(ui: &Ui, words: &str, style: TextStyle, colour: sk::Color4f, ch: f32) -> Node {
    let one = ui.fonts.shape("0", &style).width;
    let mut node = Node::paragraph(words, style, colour, Align::Start);
    node.style.max_size.width = length((one * ch * 64.0).round() / 64.0);
    node
}

fn line(ui: &Ui, words: &str) -> Node {
    limited(ui, words, text::BODY, ui.theme.fg_soft, 52.0)
}

fn notice(ui: &Ui, words: &str) -> Node {
    Node::paragraph(words, text::META, ui.theme.fg_soft, Align::Start)
}

/// `.settings__group`: its rows 8 apart.
fn group(rows: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S2) },
        ..Style::default()
    })
    .name("settings-group")
    .children(rows)
}

/// A group named only for a screen reader (`.settings__head--quiet`): its name takes no room,
/// and the group draws up under the category's title.
fn quiet(rows: Vec<Node>) -> Node {
    let mut all = vec![
        Node::new(Style { size: Size { width: auto(), height: length(0.0) }, ..Style::default() })
            .name("settings-head"),
    ];
    all.extend(rows);
    let mut node = group(all);
    node.style.margin.top = length(-space::S2);
    node
}

/// A group with a name of its own (`.settings__head`): small, strong and soft, in a row 24 high.
fn named(ui: &Ui, title: &str, rows: Vec<Node>) -> Node {
    let style = text::META.weight(600.0);
    let head = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: auto(), height: length(24.0) },
        ..Style::default()
    })
    .name("settings-head")
    .child(Node::text(ui.fonts.shape(title, &style), style.line, ui.theme.fg_soft));
    let mut all = vec![head];
    all.extend(rows);
    group(all)
}

/// `.settings__act`: buttons side by side, 8 below what is above.
fn act(children: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S4), height: zero() },
        margin: Rect { top: length(space::S2), ..Rect::zero() },
        ..Style::default()
    })
    .name("settings-act")
    .children(children)
}

/// A button as wide as its words, wherever it stands in a group.
fn alone(mut node: Node) -> Node {
    node.style.justify_self = Some(AlignItems::START);
    node
}

/// `.settings__switch`: a check box and its name, 12 below what is above (or 20 when apart).
fn switch(ui: &mut Ui, key: Key, words: &str, on: bool, disabled: bool, apart: bool) -> Node {
    let theme = ui.theme;
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        margin: Rect { top: length(if apart { space::S5 } else { space::S3 }), ..Rect::zero() },
        ..Style::default()
    })
    .name("settings-switch")
    .key(key)
    .disabled(disabled)
    .access(accesskit::Role::CheckBox, words)
    .child(checkbox(on, disabled))
    .child(Node::text(ui.fonts.shape(words, &text::STRONG), text::STRONG.line, theme.fg))
}

/// A border of one pixel (2.5.6 shows it as thick as a pixel of the page at 150 percent).
fn hair(ui: &Ui) -> f32 {
    let _ = ui;
    1.0
}

/// A one pixel line in the soft rule colour.
fn rule(ui: &Ui) -> Node {
    Node::new(Style { size: Size { width: auto(), height: length(1.0) }, ..Style::default() })
        .name("rule")
        .look(Look { ground: Some(solid(ui.theme.rule_soft)), ..Look::default() })
}

/// `.settings__rows`: a rule above, and each row with a rule under it.
fn rows(ui: &Ui, items: Vec<Node>) -> Node {
    let mut all = vec![rule(ui)];
    for item in items {
        all.push(item);
        all.push(rule(ui));
    }
    Node::new(Style { display: Display::Grid, ..Style::default() })
        .name("settings-rows")
        .children(all)
}

/// `.settings__row`: 51 high with its rule, its parts centered, 12 apart.
fn row(hair: f32, children: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        min_size: Size { width: auto(), height: length(52.0 - hair) },
        ..Style::default()
    })
    .name("settings-row")
    .children(children)
}

fn mark(ui: &Ui, player: Player, size: f32) -> Node {
    let colour = player.colour(&ui.theme);
    Node::drawing(
        size,
        size,
        Box::new(move |canvas, rect| {
            // An inline picture is put on a whole pixel of the page.
            let rect = sk::Rect::from_xywh(rect.left.round(), rect.top.round(), size, size);
            paint_mark(canvas, rect, player, colour);
        }),
    )
}

/// A state in small soft words at the end of a row.
fn state_word(ui: &Ui, words: &str) -> Node {
    let mut node =
        Node::text(ui.fonts.shape(words, &text::META), text::META.line, ui.theme.fg_soft);
    node.style.margin.left = auto();
    node
}

/// The round mark of a choice (`.choice__dot`): a ring, or a disc with a small hole when chosen.
fn dot(ui: &Ui, chosen: bool) -> Node {
    let (soft, strong) = (ui.theme.fg_soft, ui.theme.fg);
    Node::drawing(
        16.0,
        16.0,
        Box::new(move |canvas, rect| {
            let s = canvas.local_to_device_as_3x3().scale_x();
            // A border is no wider than the whole device pixels it covers.
            let (css, colour) = if chosen { (5.0, strong) } else { (1.5, soft) };
            let width = ((css * s).floor() / s).max(1.0 / s);
            let mut paint = sk::Paint::new(colour, None);
            paint.set_anti_alias(true);
            let rect = sk::Rect::from_xywh(rect.left.round(), rect.top.round(), 16.0, 16.0);
            // The browser fills the ring between the box and the box less its border.
            let outer = sk::RRect::new_oval(rect);
            let inner = sk::RRect::new_oval(rect.with_inset((width, width)));
            canvas.draw_drrect(outer, inner, &paint);
        }),
    )
}

/// One player (`.settings__row` with its `.choice`).
fn player_row(ui: &mut Ui, pane: &PlayerPane, at: usize, each: &PlayerRow) -> Node {
    let theme = ui.theme;
    let k = sub(keys::PLAYER, at as u64);
    let state = ui.state(k);
    let said = match each.presence {
        Presence::Connected => words::CONNECTED,
        Presence::Running => words::NOT_VISIBLE,
        Presence::NotRunning => words::NOT_RUNNING,
    };
    let choice = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: zero(),
        size: Size { width: auto(), height: length(40.0) },
        margin: Rect { left: length(-space::S2), ..Rect::zero() },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: zero(),
            bottom: zero(),
        },
        ..Style::default()
    })
    .name("choice")
    .key(k)
    .access(accesskit::Role::RadioButton, each.player.name())
    .look(Look {
        ground: Some(solid(mix(CLEAR, theme.wash, state.hover))),
        corners: Corners::orca(radius::ROW),
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children([
        dot(ui, each.player == pane.selected),
        mark(ui, each.player, 22.0),
        Node::text(ui.fonts.shape(each.player.name(), &text::STRONG), text::STRONG.line, theme.fg),
        state_word(ui, said),
    ]);
    let mut cells = vec![choice];
    if each.open {
        let label = words::open(each.player.name());
        cells.push(button(ui, Button::new(sub(keys::OPEN, at as u64), "open", Kind::Line, &label)));
    }
    row(hair(ui), cells)
}

/// Music player.
pub fn player(ui: &mut Ui, pane: &PlayerPane) -> Node {
    let list: Vec<Node> =
        pane.rows.iter().enumerate().map(|(at, each)| player_row(ui, pane, at, each)).collect();
    let mut groups = vec![quiet(vec![rows(ui, list)])];
    if !pane.accounts.is_empty() {
        let accounts: Vec<Node> = pane
            .accounts
            .iter()
            .enumerate()
            .map(|(at, (who, step))| {
                let said = match step {
                    SignIn::NotInBuild => words::NO_SIGN_IN,
                    SignIn::Waiting => words::WAITING,
                    SignIn::SignedIn => words::SIGNED_IN,
                    SignIn::SignedOut => words::NOT_SIGNED_IN,
                };
                let label = match step {
                    SignIn::Waiting => words::CANCEL_SIGN_IN,
                    SignIn::SignedIn => words::SIGN_OUT,
                    _ => words::SIGN_IN,
                };
                let thin = hair(ui);
                let mut each = row(
                    thin,
                    vec![
                        mark(ui, *who, 22.0),
                        Node::text(
                            ui.fonts.shape(who.name(), &text::STRONG),
                            text::STRONG.line,
                            ui.theme.fg,
                        ),
                        state_word(ui, said),
                        button(
                            ui,
                            Button::new(sub(keys::SIGN, at as u64), "sign", Kind::Line, label)
                                .disabled(*step == SignIn::NotInBuild),
                        ),
                    ],
                );
                each.style.padding.left = length(space::S2);
                each
            })
            .collect();
        let mut parts = vec![line(ui, words::ACCOUNTS_LINE), rows(ui, accounts)];
        let missing: Vec<&str> = pane
            .accounts
            .iter()
            .filter(|(_, step)| *step == SignIn::NotInBuild)
            .map(|(who, _)| who.name())
            .collect();
        if !missing.is_empty() {
            parts.push(notice(ui, &words::no_sign_in_why(&missing.join(" and "))));
        }
        groups.push(named(ui, words::SIGN_IN_TITLE, parts));
    }
    let clear = alone(button(
        ui,
        Button::new(keys::CLEAR, "clear", Kind::Line, words::CLEAR_MATCHES).disabled(pane.in_pod),
    ));
    let mut matches = vec![line(ui, words::MATCHES_LINE), act(vec![clear])];
    if pane.in_pod {
        matches.push(notice(ui, words::MATCHES_IN_POD));
    }
    groups.push(named(ui, words::MATCHES, matches));
    grid_of(groups)
}

/// The body of a category: its groups 24 apart.
fn grid_of(groups: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(space::S6) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .children(groups)
}

/// Sky.
pub fn sky(ui: &mut Ui, pane: &SkyPane) -> Node {
    grid_of(vec![quiet(vec![
        switch(ui, keys::SKY_LIVE, words::SKY_LIVE_NAME, pane.follow_sun, false, false),
        notice(ui, words::SKY_LIVE_LINE),
        switch(ui, keys::COVER_LIGHT, words::COVER_LIGHT_NAME, pane.cover_light, false, true),
        notice(ui, words::COVER_LIGHT_LINE),
    ])])
}

/// A friend's face, a name with its row of soft lines, and the buttons: one row of the list in
/// Settings (`.friends__person`).
fn friend_row(ui: &mut Ui, at: usize, friend: &friends::Friend, extra: &Extra) -> Node {
    let theme = ui.theme;
    let k = sub(friends::keys::OPEN, at as u64);
    let state = ui.state(k);
    let name_style = text::STRONG;
    let name = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        ..Style::default()
    })
    .name("friend-name")
    .children([
        Node::text(ui.fonts.shape(&friend.person.name, &name_style), name_style.line, theme.fg),
        {
            let mut space_after = Node::new(Style {
                size: Size {
                    width: length(ui.fonts.shape(" ", &name_style).width),
                    height: auto(),
                },
                flex_shrink: 0.0,
                ..Style::default()
            });
            space_after.style.min_size.height = zero();
            space_after
        },
        {
            // `vertical-align: middle`: the arrow's middle on the line's, a pixel under the
            // middle of the box.
            let mut arrow = Node::icon(
                orca_ui::icon::Icon::ChevronRight,
                16.0,
                mix(theme.fg_soft, theme.fg, state.hover),
            );
            arrow.style.align_self = Some(AlignItems::FLEX_START);
            arrow.style.margin.top = length(3.0);
            arrow
        },
    ]);
    let mut lines = vec![
        name,
        friends::sub_line(
            ui,
            if friend.online { friends::words::ONLINE } else { friends::words::OFFLINE },
            Some(friend.online),
        ),
    ];
    if let Some(h) = &friend.hosting {
        lines.push(friends::sub_line(
            ui,
            &friends::words::hosting(&h.provider, h.people, h.seats),
            None,
        ));
    }
    lines.push(friends::sub_line(
        ui,
        &match friend.together {
            None => friends::words::NEVER_TOGETHER.to_string(),
            Some((ms, pods)) => friends::words::together(ms, pods),
        },
        None,
    ));
    if let Some(day) = &extra.last_day {
        lines.push(friends::sub_line(ui, &words::last_together(day), None));
    }
    if extra.streak >= 2 {
        lines.push(friends::sub_line(ui, &words::streak(extra.streak), None));
    }
    let open = Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_shrink: 1.0,
        min_size: Size { width: zero(), height: auto() },
        margin: Rect {
            left: length(-space::S2),
            right: length(-space::S2),
            top: length(-space::S1),
            bottom: length(-space::S1),
        },
        padding: Rect {
            left: length(space::S2),
            right: length(space::S2),
            top: length(space::S1),
            bottom: length(space::S1),
        },
        ..Style::default()
    })
    .name("friend-open")
    .key(k)
    .access(accesskit::Role::Button, format!("Open {}", friend.person.name))
    .look(Look {
        ground: Some(solid(mix(CLEAR, theme.rule_soft, state.hover))),
        corners: Corners::Round(radius::CONTROL),
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children(lines);
    let mut cells = vec![
        avatar_with(ui, Some(&friend.person.name), friend.person.hue, 36.0, false, false),
        open,
    ];
    if friend.hosting.as_ref().is_some_and(|h| h.people < h.seats) {
        cells.push(button(
            ui,
            Button::new(
                sub(friends::keys::JOIN, at as u64),
                "join",
                Kind::Solid,
                friends::words::JOIN,
            ),
        ));
    }
    cells.push(button(
        ui,
        Button::new(
            sub(friends::keys::REMOVE, at as u64),
            "remove",
            Kind::Quiet,
            friends::words::REMOVE,
        ),
    ));
    friends::person_row(cells).look(Look { corners: Corners::orca(radius::ROW), ..Look::default() })
}

/// The list and what comes with it (screens/SettingsFriends.svelte).
fn friends_list(ui: &mut Ui, pane: &FriendsPane, typed: &mut Field) -> Node {
    let theme = ui.theme;
    let view = &pane.list;
    let mut refresh =
        button(ui, Button::new(friends::keys::REFRESH, "refresh", Kind::Quiet, words::REFRESH));
    refresh.style.margin.left = auto();
    let mut body = vec![refresh];
    if let Some(month) = &pane.month {
        let mut label = vec![friends::label(ui, words::MONTH_TITLE)];
        if month.local {
            let mut tag = Node::text(
                ui.fonts.shape(words::THIS_COMPUTER, &text::META),
                text::META.line,
                theme.fg_soft,
            );
            tag.style.margin.left = length(space::S2);
            label.push(tag);
        }
        let said = match &month.most {
            None => words::MONTH_NOBODY.to_string(),
            Some((name, ms)) => words::month_most(name, *ms),
        };
        body.push(friends::group(vec![
            Node::new(Style { display: Display::Flex, ..Style::default() })
                .name("month-label")
                .children(label),
            Node::text(
                ui.fonts.shape(&words::month_time(month.pod_ms), &text::STRONG),
                text::STRONG.line,
                theme.fg,
            ),
            Node::paragraph(said, text::BODY, theme.fg_soft, Align::Start),
        ]));
    }
    let code_label =
        if view.code.is_none() { friends::words::NEW_CODE } else { friends::words::ANOTHER_CODE };
    body.push(friends::group(vec![
        friends::label(ui, friends::words::YOUR_CODE),
        Node::paragraph(friends::words::CODE_LINE, text::BODY, theme.fg_soft, Align::Start),
        friends::row(vec![button(
            ui,
            Button::new(friends::keys::MAKE_CODE, "make-code", Kind::Line, code_label),
        )]),
    ]));
    let mut field = typed.node(
        ui,
        friends::keys::FIELD,
        "field",
        friends::words::ADD_FIELD,
        friends::words::ADD_FIELD,
    );
    field.style.size.width = auto();
    field.style.flex_grow = 1.0;
    field.style.flex_shrink = 1.0;
    field.style.flex_basis = length(100.0);
    field.style.min_size.width = zero();
    let ready = friends::clean_code(&typed.text).len() == 8;
    let add = button(
        ui,
        Button::new(friends::keys::ADD, "add", Kind::Solid, friends::words::ADD).disabled(!ready),
    );
    body.push(friends::group(vec![
        friends::label(ui, friends::words::ADD_TITLE),
        friends::row(vec![field, add]),
    ]));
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
                            sub(friends::keys::ACCEPT, at),
                            "accept",
                            Kind::Solid,
                            friends::words::ACCEPT,
                        ),
                    ),
                    button(
                        ui,
                        Button::new(
                            sub(friends::keys::DECLINE, at),
                            "decline",
                            Kind::Line,
                            friends::words::DECLINE,
                        ),
                    ),
                ];
                friends::request_row(ui, person, buttons)
            })
            .collect();
        body.push(friends::group(vec![
            friends::label(ui, friends::words::INCOMING),
            friends::list(rows),
        ]));
    }
    let mut all = vec![friends::label(ui, "Friends")];
    if view.friends.is_empty() {
        all.push(Node::paragraph(friends::words::NONE, text::BODY, theme.fg_soft, Align::Start));
    } else {
        let blank = Extra::default();
        let rows = view
            .friends
            .iter()
            .enumerate()
            .map(|(at, friend)| friend_row(ui, at, friend, pane.extra.get(at).unwrap_or(&blank)))
            .collect();
        all.push(friends::list(rows));
    }
    body.push(friends::group(all));
    if !view.outgoing.is_empty() {
        let rows = view
            .outgoing
            .iter()
            .enumerate()
            .map(|(at, person)| {
                let buttons = vec![button(
                    ui,
                    Button::new(
                        sub(friends::keys::CANCEL, at as u64),
                        "cancel",
                        Kind::Line,
                        friends::words::CANCEL_REQUEST,
                    ),
                )];
                friends::request_row(ui, person, buttons)
            })
            .collect();
        body.push(friends::group(vec![
            friends::label(ui, friends::words::OUTGOING),
            friends::list(rows),
        ]));
    }
    Node::new(Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        gap: Size { width: zero(), height: length(space::S5) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("friends-body")
    .children(body)
}

/// Friends: the way to the friend settings, then the list.
pub fn friends_pane(ui: &mut Ui, pane: &FriendsPane, typed: &mut Field) -> Node {
    let go = alone(button(
        ui,
        Button::new(keys::FRIEND_SETTINGS, "friend-settings", Kind::Line, words::FRIEND_SETTINGS),
    ));
    let mut parts = vec![act(vec![go])];
    if !pane.list.on {
        parts.push(line(ui, words::OFF_IN_SETTINGS));
    } else {
        parts.push(group(vec![friends_list(ui, pane, typed)]));
    }
    grid_of(parts)
}

/// `<details>` closed: the disclosure triangle and the summary.
fn details(ui: &Ui, key: Key, summary: &str) -> Node {
    let style = text::META;
    let soft = ui.theme.fg_soft;
    let marker = Node::drawing(
        12.703125,
        style.line,
        Box::new(move |canvas, rect| {
            let mut paint = sk::Paint::new(soft, None);
            paint.set_anti_alias(true);
            let mut path = sk::PathBuilder::new();
            path.move_to((rect.left, rect.top + 4.2));
            path.line_to((rect.left, rect.top + 11.8));
            path.line_to((rect.left + 6.6, rect.top + 8.0));
            path.close();
            canvas.draw_path(&path.detach(), &paint);
        }),
    );
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        size: Size { width: auto(), height: length(style.line) },
        ..Style::default()
    })
    .name("details")
    .key(key)
    .access(accesskit::Role::DisclosureTriangle, summary)
    .child(marker)
    .child(Node::text(ui.fonts.shape(summary, &style), style.line, soft))
}

/// Privacy.
pub fn privacy(ui: &mut Ui, pane: &PrivacyPane) -> Node {
    let policy =
        button(ui, Button::new(keys::PRIVACY, "policy", Kind::Line, words::PRIVACY_POLICY));
    let terms = button(ui, Button::new(keys::TERMS, "terms", Kind::Line, words::TERMS));
    let mut parts = vec![act(vec![policy, terms])];
    parts.push(switch(
        ui,
        keys::USAGE,
        words::USAGE,
        pane.usage.is_some_and(|u| u.enabled),
        pane.usage.is_none(),
        false,
    ));
    parts.push(notice(ui, words::USAGE_LINE));
    if pane.usage.is_some() {
        parts.push(details(ui, keys::SEE_WHAT, words::USAGE_SEE_WHAT));
    }
    let blocked = pane.discord_available == Some(false);
    parts.push(switch(ui, keys::DISCORD, words::DISCORD_NAME, pane.discord_on, blocked, false));
    parts.push(notice(ui, words::DISCORD_LINE));
    if blocked {
        parts.push(notice(ui, words::DISCORD_UNAVAILABLE));
    } else if pane.discord_on && pane.discord_available.is_some() {
        parts.push(notice(
            ui,
            if pane.discord_shown { words::DISCORD_SHOWN } else { words::DISCORD_WAITING },
        ));
    }
    grid_of(vec![quiet(parts)])
}

/// Updates.
pub fn updates(ui: &mut Ui, pane: &UpdatesPane) -> Node {
    let mut parts = Vec::new();
    match &pane.update {
        Update::Found { version, installable } => {
            parts.push(notice(ui, &words::update_found(version)));
            parts.push(alone(button(
                ui,
                Button::new(keys::CHECK, "install", Kind::Line, &words::install_update(version))
                    .disabled(!installable),
            )));
            parts.push(notice(
                ui,
                if *installable { words::INSTALL_UPDATE_LINE } else { words::UPDATE_NOT_IN_DEBUG },
            ));
        }
        Update::Installing { version } => {
            parts.push(notice(ui, &words::update_found(version)));
            parts.push(alone(button(
                ui,
                Button::new(keys::CHECK, "install", Kind::Line, &words::installing_update(version))
                    .disabled(true),
            )));
            parts.push(notice(ui, words::INSTALL_UPDATE_LINE));
        }
        other => {
            let checking = *other == Update::Checking;
            parts.push(alone(button(
                ui,
                Button::new(
                    keys::CHECK,
                    "check",
                    Kind::Line,
                    if checking { words::CHECKING_UPDATES } else { words::CHECK_UPDATES },
                )
                .disabled(checking),
            )));
            if *other == Update::Newest {
                parts.push(notice(ui, words::UP_TO_DATE));
            }
        }
    }
    parts.push(switch(ui, keys::AUTO_CHECKS, words::AUTO_CHECKS, pane.auto_checks, false, false));
    parts.push(notice(ui, words::AUTO_CHECKS_LINE));
    if let Some(on) = pane.shortcut {
        parts.push(switch(ui, key("settings.shortcut"), words::DESKTOP_SHORTCUT, on, false, true));
    }
    grid_of(vec![quiet(parts)])
}

/// One line of the build's facts (`.settings__facts`): its name soft, its value strong.
fn fact(ui: &Ui, name: &str, value: &str) -> [Node; 2] {
    fact_with(ui, name, value, false)
}

/// A row whose value may be longer than its column (a card's name) wraps onto more lines, as
/// a `<dd>` does in the page.
fn fact_with(ui: &Ui, name: &str, value: &str, wraps: bool) -> [Node; 2] {
    let cell = |words: &str, colour: sk::Color4f, wraps: bool| {
        let words_node = if wraps {
            Node::paragraph(words, text::BODY, colour, Align::Start)
        } else {
            Node::text(ui.fonts.shape(words, &text::BODY), text::BODY.line, colour)
        };
        let body = Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            padding: Rect { top: length(10.0), bottom: length(10.0), left: zero(), right: zero() },
            ..Style::default()
        })
        .name("fact")
        .child(words_node);
        Node::new(Style { display: Display::Grid, ..Style::default() })
            .name("fact-cell")
            .children([body, rule(ui)])
    };
    [cell(name, ui.theme.fg_soft, false), cell(value, ui.theme.fg, wraps)]
}

/// Help and about.
pub fn help(ui: &mut Ui, pane: &HelpPane) -> Node {
    let theme = ui.theme;
    let address = format!("{} {}", words::SUPPORT_LINE, words::SUPPORT_EMAIL);
    let copy = button(ui, Button::new(keys::COPY_EMAIL, "copy", Kind::Line, words::COPY_EMAIL));
    let logs = button(ui, Button::new(keys::SEND_LOGS, "logs", Kind::Line, words::SEND_LOGS));
    let intro = button(
        ui,
        Button::new(keys::SHOW_INTRO, "intro", Kind::Quiet, words::SHOW_INTRO)
            .disabled(pane.in_pod),
    );
    let mut help = vec![
        line(ui, &address),
        act(vec![copy]),
        line(ui, words::SEND_LOGS_LINE),
        act(vec![logs, intro]),
    ];
    if pane.in_pod {
        help.push(notice(ui, words::INTRO_IN_POD));
    }
    let mut about = Vec::new();
    let version = pane.info.as_ref().map(|i| words::version_of(&i.version, i.debug));
    let mut facts = Vec::new();
    if let Some(info) = &pane.info {
        facts.extend(fact(ui, words::VERSION, version.as_deref().unwrap_or("")));
        match &info.runtime {
            Runtime::WebView(version) => facts.extend(fact(
                ui,
                words::RUNTIME,
                version.as_deref().unwrap_or(words::RUNTIME_UNKNOWN),
            )),
            Runtime::Native(card) => {
                facts.extend(fact(ui, words::RENDERER, words::RENDERER_OF));
                facts.extend(fact_with(
                    ui,
                    words::GRAPHICS,
                    &words::graphics_of(card.as_deref()),
                    true,
                ));
            }
        }
        facts.extend(fact(
            ui,
            words::PROTOCOL,
            &words::protocol_of(&info.protocol, info.protocol_minor),
        ));
    }
    facts.extend(fact(ui, words::LICENSE, words::LICENSE_OF));
    about.push(
        Node::new(Style { display: Display::Grid, ..Style::default() })
            .name("settings-facts")
            .child(rule(ui))
            .child(
                Node::new(Style {
                    display: Display::Grid,
                    grid_template_columns: vec![length(120.0), fr(1.0)],
                    ..Style::default()
                })
                .name("facts")
                .children(facts),
            ),
    );
    // Show licenses, and beside it Sponsor, which opens watchthelight's GitHub Sponsors page.
    let licenses =
        button(ui, Button::new(keys::LICENSES, "licenses", Kind::Line, words::SHOW_LICENSES));
    let sponsor = button(ui, Button::new(keys::SPONSOR, "sponsor", Kind::Line, words::SPONSOR));
    about.push(alone(
        Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            gap: Size { width: length(space::S4), height: zero() },
            ..Style::default()
        })
        .name("settings-about-act")
        .children([licenses, sponsor]),
    ));
    let mut copyright = Node::paragraph(words::COPYRIGHT, text::META, theme.fg_soft, Align::Start);
    copyright.style.margin.top = length(space::S2);
    about.push(copyright);
    grid_of(vec![named(ui, words::HELP_TITLE, help), named(ui, words::ABOUT, about)])
}

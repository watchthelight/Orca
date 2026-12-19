// <wtl> project: orca | file: crates/interface/src/screens/settings_panes/beyond.rs | author: watchthelight </wtl>
//! The pages Settings shows in place of a category (screens/Settings.svelte, `inner` and
//! `friendsView`, ui/FriendPage.svelte): the licenses, the privacy policy and the terms, the
//! friend settings, and a friend's own page. A page has the way back, then its name, and what
//! it holds; the category's own name and body are not drawn beneath it.

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Node};

use self::words as w;
use super::{SkyFields, act, alone, line, notice, quiet, switch};
use crate::controls::Ui;
use crate::doc::{self, Seg};
use crate::field::Field;
use crate::longtext::LongText;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, avatar_with, button};

pub mod keys {
    use super::{Key, key};
    /// The way back from a page that stands in place of a category.
    pub const BACK: Key = key("settings.inner.back");
    /// The heading of a page in place of a category, which takes the focus when it opens.
    pub const HEADING: Key = key("settings.inner.heading");
    pub const FS_ON: Key = key("settings.friends.on");
    pub const FS_ONLINE: Key = key("settings.friends.online");
    pub const FS_LIST_POD: Key = key("settings.friends.list-pod");
    pub const FS_STATS: Key = key("settings.friends.stats");
    pub const FS_FORGET: Key = key("settings.friends.forget");
    pub const FS_RETRY: Key = key("settings.friends.retry");
    pub const FRIEND_BACK: Key = key("settings.friend.back");
    pub const FRIEND_REMOVE: Key = key("settings.friend.remove");
    pub const FRIEND_RETRY: Key = key("settings.friend.retry");
}

pub mod words {
    pub const LICENSES: &str = "Licenses";
    pub const FRIEND_SETTINGS_TITLE: &str = "Friend settings";
    pub const FRIENDS_LINE: &str = "Friends use Orca's report service: it keeps your name, color and picture, your friends and whether you are online. What you play is sent only if you keep your time together there (below).";
    pub const TURN_ON: &str = "Use friends";
    pub const SHOW_ONLINE: &str = "Show friends when I'm online";
    pub const LIST_POD: &str = "List my Pod under Join a Pod";
    pub const LIST_POD_LINE: &str = "Anyone using Orca sees a listed Pod with your name, color, picture and service, and can ask to join. You decide about each person before they come in.";
    pub const SHARE_STATS: &str = "Keep our time together on Orca's service";
    pub const SHARE_STATS_LINE: &str = "With this on, and only for friends who turned it on too, Orca's service keeps your time together, your Pods, the days you listened, and the titles and artists of songs you played together, so they follow you to another computer. Turning it off deletes them.";
    pub const FORGET: &str = "Forget my Orca id";
    pub const FORGET_TITLE: &str = "Forget your Orca id?";
    pub const FORGET_LINE: &str = "Your friends, requests and time together are deleted, here and on the report service. A new id is made if you turn friends on again.";
    pub const FORGET_YES: &str = "Forget";
    pub const FORGET_NO: &str = "Keep";
    pub const FORGOTTEN: &str = "Your Orca id and everything kept about it are deleted.";
    pub const READ_FAILED: &str = "Couldn't read this setting.";
    pub const RETRY: &str = "Retry";
    pub const LISTENED: &str = "Listened together";
    pub const PODS_SHARED: &str = "Pods together";
    pub const FIRST_TIME: &str = "First time together";
    pub const LOVED_BOTH: &str = "Songs you both loved";
    pub const STREAK_NOW: &str = "Days in a row";
    pub const STREAK_LONGEST: &str = "Longest run";
    pub const TOP_TRACKS: &str = "Top tracks together";
    pub const TOP_ARTISTS: &str = "Top artists together";
    pub const NEEDS_BOTH: &str =
        "Top tracks and artists show when you both keep your time together on Orca's service.";
    pub const NO_STATS: &str =
        "Nothing yet. Time together is counted while you share a Pod and something plays.";
    pub const STATS_FAILED: &str = "Couldn't read your time together. Try again.";
    pub const TRY_AGAIN: &str = "Try again";
    pub const THIS_COMPUTER: &str = "On this computer";
    pub const REMOVE: &str = "Remove";
    pub const BACK: &str = "Back";
}

/// The pages that stand in place of a category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inner {
    Licenses,
    Privacy,
    Terms,
    /// Within Friends: the page of friend settings.
    FriendSettings,
}

/// What the friend settings are, as the program has them.
#[derive(Clone, Copy, Debug, Default)]
pub struct FriendChoices {
    pub on: bool,
    pub show_online: bool,
    pub list_pod: bool,
    pub share_stats: bool,
    /// An Orca id was made: it can be forgotten.
    pub has_id: bool,
}

/// The page of friend settings (`friendsNow`, `friendsBusy`, `friendsNotice`).
#[derive(Clone, Debug, Default)]
pub struct FriendSettings {
    /// `None` until the settings are read, or when they could not be.
    pub choices: Option<FriendChoices>,
    pub busy: bool,
    pub notice: Option<String>,
    /// The settings could not be read: said, with a way to read them again.
    pub unread: bool,
}

/// What a friend's page holds once the numbers are in.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Shown as "On this computer": the numbers are this computer's own count.
    pub this_computer: bool,
    pub listened_ms: u64,
    pub pods: u32,
    /// The day of the first time together, written as the page writes a day.
    pub first: Option<String>,
    pub loved: u32,
    pub streak: u32,
    pub longest: u32,
    /// Both keep their time together on the service: tracks and artists show.
    pub shared: bool,
    /// Title, artist and time together.
    pub tracks: Vec<(String, String, u64)>,
    pub artists: Vec<(String, u64)>,
}

#[derive(Clone, Debug, Default)]
pub enum PageState {
    #[default]
    Loading,
    Failed,
    Ready(Facts),
}

/// One friend's own page.
#[derive(Clone, Debug)]
pub struct FriendPage {
    /// The selected Orca id stays the same across renames and list refreshes.
    pub id: String,
    pub name: String,
    pub hue: f64,
    pub state: PageState,
    /// A change is under way: Remove waits.
    pub busy: bool,
}

/// What Settings holds beyond what its view says, kept by the program between frames.
#[derive(Debug, Default)]
pub struct Beyond {
    pub sky: SkyFields,
    pub inner: Option<Inner>,
    /// The license texts, or the text that stands for them.
    pub licenses: LongText,
    /// "What the next report holds" is open.
    pub usage_open: bool,
    /// What the next report holds, as the page prints it.
    pub usage_preview: Option<LongText>,
    pub friend_settings: FriendSettings,
    /// The friend whose page is open in the Friends category.
    pub friend: Option<FriendPage>,
    /// Profile's picture choices.
    pub picture: crate::screens::settings::picture::PictureView,
    /// Profile's Liminal section: what it shows, and the field for the address.
    pub liminal: crate::screens::settings::liminal::LiminalView,
    pub liminal_url: Field,
}

/// The way back, a quiet 32 pixel icon button.
fn back(ui: &mut Ui, key: Key) -> Node {
    let mut b = button(ui, Button::new(key, "back", Kind::Quiet, w::BACK).icon(Icon::ArrowLeft));
    let ink = ui.theme.fg_soft_or(ui.frame.hovered == Some(key));
    b.children = vec![Node::icon(Icon::ArrowLeft, 20.0, ink)];
    b.style.size.width = length(32.0);
    b.style.padding = Rect::zero();
    b
}

/// `.settings__inner`: the way back, then the page's name.
fn header(ui: &mut Ui, title: &str) -> Node {
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        margin: Rect { left: length(-space::S2), ..Rect::zero() },
        ..Style::default()
    })
    .name("settings-inner")
    .children([
        back(ui, keys::BACK),
        Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            min_size: Size { width: auto(), height: length(32.0) },
            ..Style::default()
        })
        .name("settings-heading")
        // Takes the focus by a command when the page opens and is not a stop of Tab
        // (`tabindex="-1"`).
        .key(keys::HEADING)
        .command_focus()
        .access(accesskit::Role::Heading, title)
        .child(Node::text(
            ui.fonts.shape(title, &text::HEADING),
            text::HEADING.line,
            ui.theme.fg,
        )),
    ])
}

/// What the program carries of the two policies (docs/legal).
const PRIVACY: &str = include_str!("../../../../../docs/legal/privacy.md");
const TERMS: &str = include_str!("../../../../../docs/legal/terms.md");

/// The licenses, the privacy policy or the terms: the page and what is in it.
pub fn inner_page(ui: &mut Ui, which: Inner, beyond: &mut Beyond) -> Node {
    let column = 560.0;
    match which {
        Inner::Licenses => {
            let mut long = beyond.licenses.node(column, ui.theme.fg_soft);
            // A `<pre>` keeps its browser margin of 1em, which a grid does not collapse.
            long.style.margin.top = length(text::META.size);
            long.style.margin.bottom = length(text::META.size);
            page(vec![header(ui, w::LICENSES), long])
        }
        Inner::Privacy => {
            let head = header(ui, super::words::PRIVACY_POLICY);
            page(vec![head, doc::doc(ui, PRIVACY)])
        }
        Inner::Terms => {
            let head = header(ui, super::words::TERMS);
            page(vec![head, doc::doc(ui, TERMS)])
        }
        Inner::FriendSettings => friend_settings_page(ui, &beyond.friend_settings),
    }
}

/// `.settings__page`: its parts 24 apart.
fn page(parts: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(space::S6) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("settings-page")
    .children(parts)
}

/// "What the next report holds", open: what the page prints under the summary.
pub fn usage_text(ui: &Ui, long: &mut LongText) -> Node {
    long.node(560.0, ui.theme.fg_soft)
}

/// The page of friend settings.
fn friend_settings_page(ui: &mut Ui, view: &FriendSettings) -> Node {
    let head = header(ui, w::FRIEND_SETTINGS_TITLE);
    let choices = view.choices;
    let on = choices.is_some_and(|c| c.on);
    let locked = choices.is_none() || view.busy;
    let off = choices.is_none() || !on || view.busy;
    let mut rows = vec![line(ui, w::FRIENDS_LINE)];
    if view.unread {
        let message = Node::paragraph(w::READ_FAILED, text::META, ui.theme.fg, Align::Start);
        let retry = button(ui, Button::new(keys::FS_RETRY, "retry", Kind::Line, w::RETRY));
        rows.push(act(vec![message, retry]));
    }
    let pick = |f: fn(&FriendChoices) -> bool| choices.is_some_and(|c| f(&c));
    rows.push(switch(ui, keys::FS_ON, w::TURN_ON, pick(|c| c.on), locked, false));
    rows.push(switch(ui, keys::FS_ONLINE, w::SHOW_ONLINE, pick(|c| c.show_online), off, false));
    rows.push(switch(ui, keys::FS_LIST_POD, w::LIST_POD, pick(|c| c.list_pod), off, false));
    rows.push(notice(ui, w::LIST_POD_LINE));
    rows.push(switch(ui, keys::FS_STATS, w::SHARE_STATS, pick(|c| c.share_stats), off, false));
    rows.push(notice(ui, w::SHARE_STATS_LINE));
    if choices.is_some_and(|c| c.has_id) {
        rows.push(act(vec![button(
            ui,
            Button::new(keys::FS_FORGET, "forget", Kind::Line, w::FORGET).disabled(view.busy),
        )]));
    }
    if let Some(said) = &view.notice {
        rows.push(notice(ui, said));
    }
    let body = Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(space::S6) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .child(quiet(rows));
    page(vec![head, body])
}

/// A fact of a friend's page: its name soft and small, its value strong.
fn fact(ui: &Ui, name: &str, value: &str) -> Node {
    Node::new(Style { display: Display::Block, ..Style::default() }).name("friend-fact").children([
        Node::text(ui.fonts.shape(name, &text::META), text::META.line, ui.theme.fg_soft),
        Node::text(ui.fonts.shape(value, &text::STRONG), text::STRONG.line, ui.theme.fg),
    ])
}

fn label(ui: &Ui, words: &str) -> Node {
    Node::text(ui.fonts.shape(words, &text::META), text::META.line, ui.theme.fg_soft)
}

/// `.page__list`: numbered lines, 2 apart, 16 in from the edge, the numbers in that space.
fn numbered(ui: &Ui, rows: Vec<Vec<Seg>>) -> Node {
    let items: Vec<Node> = rows
        .into_iter()
        .enumerate()
        .map(|(at, segs)| {
            let mark = format!("{}. ", at + 1);
            let shaped = ui.fonts.shape(&mark, &text::BODY);
            let wide = shaped.width;
            let ink = ui.theme.fg;
            let mut number = Node::drawing(
                wide,
                text::BODY.line,
                Box::new(move |canvas, rect| {
                    shaped.draw(canvas, rect.left, shaped.baseline(rect.top, text::BODY.line), ink);
                }),
            )
            .name("number");
            number.style.position = Position::Absolute;
            number.style.inset =
                Rect { left: length(-wide), top: zero(), right: auto(), bottom: auto() };
            Node::new(Style {
                position: Position::Relative,
                display: Display::Block,
                ..Style::default()
            })
            .name("friend-item")
            .children([number, doc::segs_node(ui, &segs, text::BODY, 560.0 - space::S4)])
        })
        .collect();
    Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(2.0) },
        padding: Rect { left: length(space::S4), ..Rect::zero() },
        ..Style::default()
    })
    .name("friend-list")
    .children(items)
}

/// One friend's own page (ui/FriendPage.svelte).
pub fn friend_page(ui: &mut Ui, friend: &FriendPage) -> Node {
    let theme = ui.theme;
    let head = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("friend-head")
    .children([
        crate::widgets::icon_button(ui, keys::FRIEND_BACK, "back", Icon::ArrowLeft, w::BACK),
        avatar_with(ui, Some(&friend.name), friend.hue, 36.0, false, false),
        Node::text(ui.fonts.shape(&friend.name, &text::STRONG), text::STRONG.line, theme.fg),
    ]);
    let mut rows = vec![head];
    match &friend.state {
        PageState::Loading => {}
        PageState::Failed => {
            rows.push(Node::paragraph(w::STATS_FAILED, text::META, theme.fg_soft, Align::Start));
            rows.push(alone(button(
                ui,
                Button::new(keys::FRIEND_RETRY, "retry", Kind::Line, w::TRY_AGAIN),
            )));
            rows.push(remove(ui, friend.busy));
        }
        PageState::Ready(facts) => {
            if facts.this_computer {
                rows.push(Node::paragraph(
                    w::THIS_COMPUTER,
                    text::META,
                    theme.fg_soft,
                    Align::Start,
                ));
            }
            if facts.listened_ms == 0 && facts.pods == 0 {
                rows.push(Node::paragraph(w::NO_STATS, text::META, theme.fg_soft, Align::Start));
            } else {
                let mut cells = vec![
                    fact(
                        ui,
                        w::LISTENED,
                        &super::super::friends::words::hours_of(facts.listened_ms),
                    ),
                    fact(ui, w::PODS_SHARED, &facts.pods.to_string()),
                ];
                if let Some(first) = &facts.first {
                    cells.push(fact(ui, w::FIRST_TIME, first));
                }
                cells.push(fact(ui, w::LOVED_BOTH, &facts.loved.to_string()));
                cells.push(fact(ui, w::STREAK_NOW, &facts.streak.to_string()));
                cells.push(fact(ui, w::STREAK_LONGEST, &facts.longest.to_string()));
                rows.push(
                    Node::new(Style {
                        display: Display::Grid,
                        // `repeat(auto-fill, minmax(150px, 1fr))` in the 560 pixel column.
                        grid_template_columns: vec![fr(1.0), fr(1.0), fr(1.0)],
                        gap: Size { width: length(space::S3), height: length(space::S3) },
                        ..Style::default()
                    })
                    .name("friend-facts")
                    .children(cells),
                );
                if facts.shared && !facts.tracks.is_empty() {
                    rows.push(label(ui, w::TOP_TRACKS));
                    let lines = facts
                        .tracks
                        .iter()
                        .map(|(title, artist, ms)| {
                            vec![
                                Seg::new(title.clone(), text::BODY.weight(500.0), theme.fg),
                                Seg::new(" ", text::BODY, theme.fg),
                                Seg::new(
                                    format!(
                                        "{artist}, {}",
                                        super::super::friends::words::hours_of(*ms)
                                    ),
                                    text::META,
                                    theme.fg_soft,
                                ),
                            ]
                        })
                        .collect();
                    rows.push(numbered(ui, lines));
                }
                if facts.shared && !facts.artists.is_empty() {
                    rows.push(label(ui, w::TOP_ARTISTS));
                    let lines = facts
                        .artists
                        .iter()
                        .map(|(artist, ms)| {
                            vec![
                                Seg::new(artist.clone(), text::BODY.weight(500.0), theme.fg),
                                Seg::new(" ", text::BODY, theme.fg),
                                Seg::new(
                                    super::super::friends::words::hours_of(*ms),
                                    text::META,
                                    theme.fg_soft,
                                ),
                            ]
                        })
                        .collect();
                    rows.push(numbered(ui, lines));
                }
                if !facts.shared {
                    rows.push(Node::paragraph(
                        w::NEEDS_BOTH,
                        text::META,
                        theme.fg_soft,
                        Align::Start,
                    ));
                }
            }
            rows.push(remove(ui, friend.busy));
        }
    }
    Node::new(Style {
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S3) },
        ..Style::default()
    })
    .name("friend-page")
    .children(rows)
}

/// `.page__end`: Remove, 8 below what is above.
fn remove(ui: &mut Ui, busy: bool) -> Node {
    let mut end = alone(button(
        ui,
        Button::new(keys::FRIEND_REMOVE, "remove", Kind::Line, w::REMOVE).disabled(busy),
    ));
    end.style.margin.top = length(space::S2);
    end
}

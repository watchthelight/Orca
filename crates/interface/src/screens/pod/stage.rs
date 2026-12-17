// <wtl> project: orca | file: crates/interface/src/screens/pod/stage.rs | author: watchthelight </wtl>
//! The track that plays (pod/Stage.svelte): its cover, sharp and large, its title and who made
//! it, and the four reactions under them. Where a track has no cover there is a quiet tile.
//!
//! Under the names stands the one thing that is wrong on this side, when something is, with the
//! button that mends it: open the player, follow the Pod, resync.
//!
//! Not drawn yet: the dedication card and a title that takes
//! two lines. The stage's names keep their room
//! as the page keeps it, so the cover is the size it is with them.

use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::text::{Face, Style as TextStyle, snap};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::art::{Cover, framed};
use super::{lines, words};
use crate::controls::Ui;
use crate::pod::PodView;
use crate::theme::{radius, space, text};
use crate::transition::Effect;
use crate::widgets::{Button, CLEAR, Kind, button, icon_button};

pub mod keys {
    use super::{Key, key};
    pub const REACTION: Key = key("pod.reaction");
    /// The button under the trouble line: it opens the player, follows the Pod or resyncs.
    pub const OPEN_PLAYER: Key = key("pod.stage.open-player");
    pub const FOLLOW: Key = key("pod.stage.follow");
    pub const RESYNC: Key = key("pod.stage.resync");
    /// The heart beside the artists (pod/Like.svelte).
    pub const HEART: Key = key("pod.stage.heart");
}

/// How the stage's heart stands (pod/Like.svelte): there is one for a track that is on the
/// listener's own service (Spotify or TIDAL) and has an id there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heart {
    /// The track is in the listener's liked songs.
    pub liked: bool,
    /// Why the heart cannot be used, or none.
    pub blocked: Option<String>,
    /// A like or an unlike is on its way.
    pub busy: bool,
    /// Why the last change did not go through, beside the heart.
    pub notice: Option<String>,
    /// The success that is felt, its words and how long ago it came, in milliseconds.
    pub felt: Option<(String, f32)>,
}

/// The heart, its `Confirm` and the notice, as they stand in the byline.
fn heart_nodes(ui: &mut Ui, heart: &Heart, title: &str) -> Vec<Node> {
    let theme = ui.theme;
    let label = if heart.liked { words::like::unlike(title) } else { words::like::like(title) };
    let tip =
        heart.blocked.clone().or_else(|| heart.notice.clone()).unwrap_or_else(|| label.clone());
    let icon = if heart.liked { Icon::HeartOn } else { Icon::Heart };
    let button = icon_button(ui, keys::HEART, "heart", icon, &label).title(tip);
    // `Confirm`: always in the line, with its padding, and see-through until a success.
    let style = text::META.weight(600.0);
    let total = (crate::motion::duration::ENTER
        + crate::motion::duration::HOLD
        + crate::motion::duration::EXIT) as f32;
    let shell = |children: Vec<Node>| {
        Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            gap: Size { width: length(space::S1), height: zero() },
            padding: Rect {
                left: length(space::S2),
                right: length(space::S2),
                top: length(space::S1),
                bottom: length(space::S1),
            },
            flex_shrink: 0.0,
            ..Style::default()
        })
        .name("confirm")
        .inert()
        .children(children)
    };
    let confirm = match &heart.felt {
        Some((said, ms)) if *ms < total => {
            let chip = shell(vec![
                Node::icon(Icon::Check, 14.0, theme.fg),
                Node::text(ui.fonts.shape(said, &style), style.line, theme.fg),
            ])
            .access(accesskit::Role::Status, said.clone())
            .look(Look {
                ground: Some(solid(theme.wash_strong)),
                corners: Corners::orca(radius::CONTROL),
                ..Look::default()
            });
            Effect::chip(*ms).apply(chip)
        }
        _ => shell(Vec::new()),
    };
    let mut out = vec![button, confirm];
    if let Some(notice) = &heart.notice {
        out.push(Node::text(ui.fonts.shape(notice, &text::META), text::META.line, theme.fg_soft));
    }
    out
}

/// What the button under the trouble line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    OpenPlayer,
    Follow,
    Resync,
}

/// The one thing that is wrong with playback on this side, or none (lib/standing.ts, troubleOf).
pub fn trouble_of(view: &PodView) -> Option<String> {
    let service = words::service(&view.player.provider);
    if view.player.state == "absent" && view.stage != "connecting" {
        return Some(lines::player_absent(service));
    }
    view.queue.current.as_ref()?;
    let failure = view.playback.failure.as_deref();
    if view.player.follow == "independent" || failure == Some("independent") {
        return Some(lines::load_failure("independent").into());
    }
    match failure {
        Some("unavailable") => Some(words::unavailable_on(service)),
        Some(other) => Some(lines::load_failure(other).into()),
        None if view.player.preview => Some(lines::preview(service)),
        None => None,
    }
}

/// The button that stands by the trouble line, if one does (pod/Stage.svelte).
pub fn fix_of(view: &PodView, can_open: bool) -> Option<Fix> {
    trouble_of(view)?;
    let absent = view.player.state == "absent" && view.stage != "connecting";
    if view.queue.current.is_none() {
        return (absent && can_open).then_some(Fix::OpenPlayer);
    }
    if absent {
        return can_open.then_some(Fix::OpenPlayer);
    }
    if view.player.follow == "independent" {
        return Some(Fix::Follow);
    }
    match view.playback.failure.as_deref() {
        Some(failure) if failure != "unavailable" => Some(Fix::Resync),
        _ => None,
    }
}

fn fix_words(view: &PodView, fix: Fix) -> String {
    match fix {
        Fix::OpenPlayer => lines::open_player(words::service(&view.player.provider)),
        Fix::Follow => lines::FOLLOW.into(),
        Fix::Resync => lines::RESYNC.into(),
    }
}

/// The fix's button (`.stage__fix`): 28 high, the meta type at 600.
fn fix_button(ui: &mut Ui, view: &PodView, fix: Fix) -> Node {
    let key = match fix {
        Fix::OpenPlayer => keys::OPEN_PLAYER,
        Fix::Follow => keys::FOLLOW,
        Fix::Resync => keys::RESYNC,
    };
    let label = fix_words(view, fix);
    let mut b = Button::new(key, "fix", Kind::Line, &label);
    b.height = 28.0;
    b.pad = Some(space::S3);
    b.style = text::META.weight(600.0);
    button(ui, b)
}

/// How high the trouble line is in a stage `width` wide: the text, and the button on the row
/// beside it when both fit, else under it (`.stage__trouble`, a wrapping row).
fn trouble_height(ui: &Ui, view: &PodView, fix: Option<Fix>, text_of: &str, width: f32) -> f32 {
    let wide = ui.fonts.shape(text_of, &text::BODY).width;
    let lines =
        if wide > width { ui.fonts.wrap(text_of, &text::BODY, width).len().max(1) } else { 1 };
    let words_h = lines as f32 * text::BODY.line;
    let Some(fix) = fix else { return words_h };
    let button_w = ui.fonts.shape(&fix_words(view, fix), &text::META.weight(600.0)).width
        + 2.0 * space::S3
        + 2.0;
    if lines == 1 && wide + space::S3 + button_w <= width {
        words_h.max(28.0)
    } else {
        words_h + space::S3 + 28.0
    }
}

/// The trouble line: its words and the button that mends it (`.stage__trouble`).
fn trouble_line(ui: &mut Ui, view: &PodView, fix: Option<Fix>, said: &str, width: f32) -> Node {
    let theme = ui.theme;
    let wide = ui.fonts.shape(said, &text::BODY).width;
    let mut parts = Vec::new();
    if wide > width {
        parts.push(Node::paragraph(said, text::BODY, theme.fg, orca_ui::tree::Align::Start));
    } else {
        parts.push(Node::text(ui.fonts.shape(said, &text::BODY), text::BODY.line, theme.fg));
    }
    if let Some(fix) = fix {
        parts.push(fix_button(ui, view, fix));
    }
    Node::new(Style {
        display: Display::Flex,
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::CENTER,
        // `row-gap: s1` is followed by `gap: s3` in the CSS, which sets the row gap too.
        gap: Size { width: length(space::S3), height: length(space::S3) },
        margin: Rect { top: length(space::S1), ..Rect::zero() },
        ..Style::default()
    })
    .name("trouble")
    .access(accesskit::Role::Status, said)
    .children(parts)
}

/// What the names take under the cover with the trouble line under them (a grid gap of 4 and
/// the line's own margin of 4 above it).
pub fn names_height_with(ui: &Ui, view: &PodView, can_open: bool, width: f32) -> f32 {
    let base = names_height(width);
    match trouble_of(view) {
        Some(said) => {
            let fix = fix_of(view, can_open);
            (base + space::S1 + space::S1 + trouble_height(ui, view, fix, &said, width)).max(98.0)
        }
        None => base,
    }
}

/// The title and, after it, the version in the softer ink (`.stage__title`, `.stage__version`):
/// one line, the version a space after the title. The tooltip is the title's.
fn title_line(ui: &Ui, title: &str, version: Option<&str>, style: &TextStyle) -> Node {
    let theme = ui.theme;
    let mut parts = vec![Node::text(ui.fonts.shape(title, style), style.line, theme.fg)];
    if let Some(version) = version {
        parts.push(Node::new(Style {
            size: Size { width: length(ui.fonts.shape(" ", style).width), height: auto() },
            flex_shrink: 0.0,
            ..Style::default()
        }));
        parts.push(Node::text(ui.fonts.shape(version, style), style.line, theme.fg_soft));
    }
    Node::new(Style {
        display: Display::Flex,
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("title")
    .title(title.to_owned())
    .children(parts)
}

/// The four reactions, in the order the interface shows them (lib/pod.ts, REACTIONS).
const REACTIONS: [(&str, Icon); 4] =
    [("love", Icon::Heart), ("fire", Icon::Fire), ("laugh", Icon::Laugh), ("wow", Icon::Wow)];

/// The type of the title and the artist: they grow with the stage's width, `cqi`
/// (`--text-title`, `--text-subtitle`).
pub fn title_style(width: f32) -> (TextStyle, TextStyle) {
    let title = (5.6 * width / 100.0).clamp(34.0, 48.0);
    let subtitle = (2.0 * width / 100.0).clamp(15.0, 20.0);
    (
        TextStyle::new(Face::Display, 600.0, title, snap(title * 1.12)).spacing(-0.01 * title),
        TextStyle::new(Face::Sans, 400.0, subtitle, snap(subtitle * 1.4)),
    )
}

/// What the names take under the cover: the title, the byline of 32, the reactions of 32 and
/// the empty dedication, 4 apart. The stage keeps at least 98.
pub fn names_height(width: f32) -> f32 {
    let (title, _) = title_style(width);
    (title.line + 4.0 + 32.0 + 4.0 + 32.0 + 4.0).max(98.0)
}

/// The reactions: four buttons of 44 by 32 on a faint outline.
fn reactions(ui: &mut Ui, view: &PodView, waiting: [bool; 4]) -> Node {
    let theme = ui.theme;
    let item = view.queue.current.as_ref();
    let on = view.reactions;
    let mut row = Vec::new();
    for (at, (name, icon)) in REACTIONS.iter().enumerate() {
        let count = item
            .map(|item| item.reactions.iter().filter(|r| r.reaction == *name).count())
            .unwrap_or(0);
        let own = item.is_some_and(|item| {
            item.reactions.iter().any(|r| r.reaction == *name && r.who == view.you)
        });
        let id = sub(keys::REACTION, at as u64);
        let state = ui.state(id);
        let pointed = on && ui.frame.hovered == Some(id);
        // `.reactions__one:hover` takes the faint rule for a ground and the full ink.
        let ground = if own || pointed { theme.rule_soft } else { CLEAR };
        let ink = if own || pointed { theme.fg } else { theme.fg_soft };
        let border = if own { theme.rule } else { theme.rule_soft };
        let shown = if own && *name == "love" { Icon::HeartOn } else { *icon };
        let mut inside = vec![Node::icon(shown, 18.0, ink)];
        if count > 0 {
            inside.push(Node::text(
                ui.fonts.shape(&count.to_string(), &crate::theme::text::META.tabular()),
                crate::theme::text::META.line,
                ink,
            ));
        }
        let label = words::reaction_name(name);
        row.push(
            Node::new(Style {
                display: Display::Flex,
                align_items: AlignItems::CENTER,
                justify_content: JustifyContent::CENTER,
                gap: Size { width: length(4.0), height: zero() },
                size: Size { width: length(44.0), height: length(32.0) },
                border: Rect::length(1.0),
                flex_shrink: 0.0,
                ..Style::default()
            })
            .name("reaction")
            .title(if on { label } else { words::REACTIONS_OFF })
            .key(id)
            .disabled(!on)
            .busy(waiting[at])
            .access(accesskit::Role::Button, label)
            .look(Look {
                ground: Some(solid(ground)),
                border: Some((1.0, border)),
                corners: Corners::orca(radius::ROW),
                scale: if on { state.scale } else { 1.0 },
                opacity: if !on || waiting[at] { 0.5 } else { 1.0 },
                outline: ui.focus_ring(state),
                ..Look::default()
            })
            .children(inside),
        );
    }
    Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S1), height: zero() },
        flex_wrap: FlexWrap::Wrap,
        ..Style::default()
    })
    .name("reactions")
    .title(if on { "" } else { words::REACTIONS_OFF })
    .children(row)
}

/// What the stage is given besides the Pod's view.
#[derive(Clone, Copy, Debug)]
pub struct Beside<'a> {
    /// The player the Pod uses can be opened from the trouble line.
    pub can_open: bool,
    /// The heart beside the artists, where the track has one.
    pub heart: Option<&'a Heart>,
    /// The reactions whose answer is late.
    pub waiting: [bool; 4],
}

/// The stage: `side` is the cover's side, `width` the stage's own width.
pub fn stage(
    ui: &mut Ui,
    view: &PodView,
    cover: Option<Cover>,
    side: f32,
    width: f32,
    beside: Beside,
) -> Node {
    let Beside { can_open, heart, waiting } = beside;
    let theme = ui.theme;
    let item = view.queue.current.as_ref();
    let (title_style, by_style) = title_style(width);
    let empty = item.is_none();
    let mut art = Node::new(Style {
        size: Size { width: length(side), height: length(side) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("cover")
    .look(Look {
        ground: Some(solid(if empty { theme.wash } else { theme.wash_strong })),
        corners: Corners::orca(radius::ART),
        shadow: (!empty).then_some(orca_ui::tree::Shadow {
            x: 0.0,
            y: 18.0,
            blur: 48.0,
            colour: theme.shadow,
        }),
        ..Look::default()
    });
    if let Some(cover) = cover {
        art = art.with(framed(cover, radius::ART));
    }
    let frame = Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::END,
        justify_items: AlignItems::START,
        min_size: Size { width: zero(), height: zero() },
        ..Style::default()
    })
    .name("cover-frame")
    .child(art);

    let mut names = Vec::new();
    match item {
        None => {
            let who = Node::new(Style {
                display: Display::Grid,
                gap: Size { width: zero(), height: length(space::S1) },
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .child(Node::text(
                ui.fonts.shape(words::NOTHING_PLAYING, &title_style),
                title_style.line,
                theme.fg_soft,
            ))
            .child(Node::new(Style {
                size: Size { width: auto(), height: length(32.0) },
                ..Style::default()
            }));
            names.push(who);
            names.push(Node::new(Style {
                size: Size { width: auto(), height: length(32.0 + space::S1) },
                ..Style::default()
            }));
            if let Some(said) = trouble_of(view) {
                let fix = fix_of(view, can_open);
                names.push(trouble_line(ui, view, fix, &said, width));
            }
        }
        Some(item) => {
            let artists = item.track.artists.join(", ");
            let who = Node::new(Style {
                display: Display::Grid,
                gap: Size { width: zero(), height: length(space::S1) },
                min_size: Size { width: zero(), height: auto() },
                ..Style::default()
            })
            .child(title_line(ui, &item.track.title, item.track.version.as_deref(), &title_style))
            .child(
                Node::new(Style {
                    display: Display::Flex,
                    align_items: AlignItems::CENTER,
                    gap: Size { width: length(space::S2), height: zero() },
                    min_size: Size { width: zero(), height: length(32.0) },
                    ..Style::default()
                })
                .children({
                    let mut line = vec![
                        Node::ellipsis(artists.clone(), ui.fonts, by_style, theme.fg_soft)
                            .title(artists.clone()),
                    ];
                    if let Some(heart) = heart {
                        line.extend(heart_nodes(ui, heart, &item.track.title));
                    }
                    line
                }),
            );
            names.push(who);
            names.push(reactions(ui, view, waiting));
            // The dedication's place: its element is there with or without a card.
            names.push(Node::new(Style::default()).name("dedication"));
            if let Some(said) = trouble_of(view) {
                let fix = fix_of(view, can_open);
                names.push(trouble_line(ui, view, fix, &said, width));
            }
        }
    }
    let names = Node::new(Style {
        display: Display::Grid,
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(space::S1) },
        min_size: Size { width: zero(), height: auto() },
        ..Style::default()
    })
    .name("names")
    .children(names);

    Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![minmax(zero(), fr(1.0)), minmax(length(98.0), auto())],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        gap: Size { width: zero(), height: length(space::S5) },
        min_size: Size { width: zero(), height: zero() },
        size: Size { width: length(width), height: percent(1.0) },
        ..Style::default()
    })
    .name("stage")
    .children([frame, names])
}

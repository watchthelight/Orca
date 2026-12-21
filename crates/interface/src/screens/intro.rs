// <wtl> project: orca | file: crates/interface/src/screens/intro.rs | author: watchthelight </wtl>
//! The intro (screens/Intro.svelte): who made Orca, then what it does, the choices about the
//! sky, friends and privacy. This is its first page, the way the laboratory shows it, with
//! the dots of the pages and the buttons that move between them.

use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::text::{Face, Shaped, Style as TextStyle};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Look, Node, solid};

use crate::controls::Ui;
use crate::screens::doc;
use crate::screens::settings::Profile;
use crate::screens::settings::picture::{PictureView, picture_choices};
use crate::theme::{radius, space, text};
use crate::transition::Effect;
use crate::widgets::{Button, Kind, button, checkbox, icon_button};
use orca_ui::icon::Icon;
use orca_ui::tree::Corners;

pub mod keys {
    use super::{Key, key};
    pub const SKIP: Key = key("intro.skip");
    pub const NEXT: Key = key("intro.next");
    pub const BACK: Key = key("intro.back");
    pub const ARTIST: Key = key("intro.artist");
    pub const LOCATE: Key = key("intro.sky.locate");
    pub const FRIENDS_YES: Key = key("intro.friends.yes");
    pub const FRIENDS_NO: Key = key("intro.friends.no");
    pub const USAGE: Key = key("intro.usage");
    pub const DISCORD: Key = key("intro.discord");
    pub const TERMS: Key = key("intro.terms");
    pub const PRIVACY: Key = key("intro.privacy");
    /// The way back from a document read in place.
    pub const READ_BACK: Key = key("intro.read-back");
}

/// The words of the intro (strings/intro.ts).
pub mod words {
    pub const LABEL: &str = "Introduction";
    pub const MADE_BY: &str = "Made with love, by Bash";
    pub const CREDIT: &str = "Credit:";
    pub const ARTIST: &str = "sobakazmiy";
    pub const ARTIST_TITLE: &str = "Opens the artist's page in your browser";
    pub const NEXT: &str = "Next";
    pub const BACK: &str = "Back";
    pub const SKIP: &str = "Skip";
    pub const START: &str = "Done";
    pub const ABOUT_TITLE: &str = "How Orca works";
    pub const ABOUT_LINES: [&str; 3] = [
        "Orca plays the same music for up to eight people at the same moment, each on their own Spotify, TIDAL, YouTube Music, Qobuz, Apple Music or SoundCloud.",
        "Start a Pod and send the invitation, or join a Pod with one you got.",
        "No audio is sent between you. Each of you hears the music from your own app.",
    ];
    pub const SKY_TITLE: &str = "Follow the sun";
    pub const SKY_LINE: &str = "The light behind Orca's window can follow the real sun, from daylight through sunset to night. For that, Orca needs to know where you are.";
    pub const SKY_USE_LOCATION: &str = "Use my location";
    pub const SKY_LOCATING: &str = "Locating\u{2026}";
    pub const SKY_OFF: &str = "Turn off";
    pub const SKY_ON: &str = "On. The sky follows the sun where you are.";
    pub const SKY_FAILED_OFF: &str = "Windows location is off, or off for desktop apps. Turn it on in Windows Settings and try again, or enter a place in Orca's Settings.";
    pub const SKY_FAILED: &str = "Couldn't read your location. You can enter a place in Settings.";
    pub const SKY_NOTE: &str = "Windows gives Orca your latitude and longitude once, when you press the button. They stay on this computer and are never sent anywhere. You can change this in Settings.";
    pub const PICTURE_TITLE: &str = "Your picture";
    pub const PICTURE_LINE: &str = "Use the profile picture of your music account in Orca. The people in your Pod see it next to your name.";
    pub const PICTURE_LATER: &str =
        "You can change it, or refresh your Discord picture, anytime in Settings > Profile.";
    pub const FRIENDS_TITLE: &str = "Friends";
    pub const FRIENDS_LINE: &str = "Friends use Orca's report service: it keeps your name, color and picture, your friends and whether you are online. What you play is sent only if you keep your time together there (below).";
    pub const FRIENDS_YES: &str = "Use friends";
    pub const FRIENDS_NO: &str = "Not now";
    pub const FRIENDS_ON: &str = "Friends are on.";
    pub const FRIENDS_OFF: &str = "Friends are off.";
    pub const FRIENDS_NOTE: &str = "You can change this in Settings, under Friends.";
    pub const PRIVACY_TITLE: &str = "Your privacy";
    pub const USAGE_CHOICE: &str = "Send usage counts to help improve Orca";
    pub const DISCORD_NAME: &str = "Show Orca in my Discord status";
    pub const DISCORD_UNAVAILABLE: &str = "This copy of Orca can't show itself in Discord: it was built without Orca's Discord app id.";
    pub const AGREE_BEFORE: &str = "By using Orca you agree to the ";
    pub const AGREE_TERMS: &str = "terms of use";
    pub const AGREE_MIDDLE: &str = ". The ";
    pub const AGREE_PRIVACY: &str = "privacy policy";
    pub const AGREE_AFTER: &str = " says what happens to your data.";
    pub const FRIENDS_UNREAD: &str =
        "Couldn't read your friends choice. Choose again, or later in Settings.";
    pub const SAVED: &str = "Saved";

    pub fn not_saved(reason: &str) -> String {
        format!("Not saved ({reason}). Try again.")
    }

    pub fn usage_not_read(detail: &str) -> String {
        format!("Couldn't read this choice: {detail}")
    }

    pub fn usage_not_saved(detail: &str) -> String {
        format!("Couldn't save this choice: {detail}")
    }
}

/// The privacy policy and the terms, which came with Orca (docs/legal).
const PRIVACY_TEXT: &str = include_str!("../../../../docs/legal/privacy.md");
const TERMS_TEXT: &str = include_str!("../../../../docs/legal/terms.md");

/// Which choice was saved last, for the moment of "Saved" beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Friends,
    Usage,
    Discord,
}

/// The document read in place of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Reading {
    Terms,
    Privacy,
}

/// The picture of the first page, as the owner supplied it, decoded (apps/desktop/src/assets,
/// made-by.webp: this copy is the same picture as a PNG, which Skia can read).
const PORTRAIT: &[u8] = include_bytes!("../../assets/made-by.png");

/// How far an underline is cut back from the ink it skips, in pixels.
const DILATION: f32 = 1.0;

/// The title of a page: Cormorant, 34 pixels, tightened by `--track-title`.
const TITLE: TextStyle = TextStyle::new(Face::Display, 600.0, 34.0, 40.0).spacing(-0.34);

/// What the intro shows: which of its pages, and where it stands among them, with what the
/// choices on the pages stand at.
#[derive(Clone, Debug, Default)]
pub struct Intro {
    /// The page on show, from 0: the welcome, how Orca works, the sky, friends, the picture,
    /// privacy.
    pub at: usize,
    /// How many pages there are.
    pub pages: usize,
    /// The sky follows the sun where the listener is.
    pub sky_on: bool,
    /// Windows is being asked for the place.
    pub locating: bool,
    /// The friends choice if it was made: on or off.
    pub friends: Option<bool>,
    /// Usage counts are sent.
    pub usage: bool,
    /// Whether this copy can show itself in Discord; `None` until known.
    pub discord_available: Option<bool>,
    /// The Discord choice.
    pub discord_on: bool,
    /// Only the pages that are new to somebody who saw an earlier intro: the sky, alone
    /// (lib/intro.ts, `NEW_PAGES`). `at` and `pages` then count that one page.
    pub new_only: bool,
    /// Why the place could not be read, under the sky's button.
    pub sky_note: Option<&'static str>,
    /// Why the friends choice could not be read or saved, under its buttons.
    pub friends_note: Option<String>,
    /// The friends choice is on its way: its buttons wait.
    pub friends_busy: bool,
    /// Why the usage choice could not be read or saved, under its box.
    pub usage_note: Option<String>,
    /// Why the Discord choice could not be saved, under its box.
    pub discord_note: Option<String>,
    /// The choice that was saved last and how long ago, in milliseconds: its moment of
    /// "Saved" is on.
    pub saved: Option<(Saved, f32)>,
    /// A document is read in place of the page.
    pub reading: Option<Reading>,
    /// What the picture page shows: who the listener is and the picture choices as Settings
    /// has them. `None` leaves the page with its words only (a build with no accounts to ask).
    pub picture: Option<Pictured>,
}

/// The picture page's content: the same choices as Settings' Profile (`PictureChoice`).
#[derive(Clone, Debug)]
pub struct Pictured {
    pub profile: Profile,
    pub view: PictureView,
}

impl Intro {
    /// The whole intro at its first page.
    pub fn first() -> Self {
        Self { at: 0, pages: 6, discord_available: Some(false), ..Self::default() }
    }

    /// The intro of a build with no picture page, as the browser's laboratory shows it (its
    /// intro is given no picture snippet): five pages.
    pub fn without_picture() -> Self {
        Self { pages: 5, ..Self::first() }
    }

    /// The pages that came after the intro somebody saw before: the sky.
    pub fn new_pages() -> Self {
        Self { pages: 1, new_only: true, ..Self::first() }
    }

    /// Which of the six pages of the whole intro is on show. Without the picture page the
    /// ones after the friends page are one further on.
    fn page(&self) -> usize {
        if self.new_only {
            2 + self.at
        } else if self.picture.is_none() && self.at >= 4 {
            self.at + 1
        } else {
            self.at
        }
    }
}

fn portrait(ui: &Ui) -> Node {
    let rule = ui.theme.rule_soft;
    let image = sk::Image::from_encoded(sk::Data::new_copy(PORTRAIT));
    Node::drawing(
        112.0,
        112.0,
        Box::new(move |canvas, rect| {
            // `box-shadow: 0 0 0 1px`: a ring on the outside of the disc.
            let mut ring = sk::Paint::new(rule, None);
            ring.set_anti_alias(true);
            let centre = rect.center();
            let disc = sk::Path::circle(centre, rect.width() / 2.0, None);
            let outer = sk::Path::circle(centre, rect.width() / 2.0 + 1.0, None);
            if let Some(band) = outer.op(&disc, sk::PathOp::Difference) {
                canvas.draw_path(&band, &ring);
            }
            if let Some(image) = &image {
                canvas.save();
                canvas.clip_path(&disc, sk::ClipOp::Intersect, true);
                let sampling =
                    sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest);
                let mut paint = sk::Paint::default();
                paint.set_anti_alias(true);
                canvas.draw_image_rect_with_sampling_options(image, None, rect, sampling, &paint);
                canvas.restore();
            }
        }),
    )
    .name("portrait")
}

/// A word drawn as a link: the text, and under it a line (`text-decoration: underline;
/// text-underline-offset: 2px`), cut around the descenders that reach it
/// (`text-decoration-skip-ink: auto`).
fn draw_link(canvas: &sk::Canvas, shaped: &Shaped, cuts: &[f32], at: (f32, f32), fg: sk::Color4f) {
    let (x, baseline) = at;
    shaped.draw(canvas, x, baseline, fg);
    let y = (baseline + 2.0).round();
    let mut paint = sk::Paint::new(fg, None);
    paint.set_anti_alias(false);
    let mut from = 0.0;
    for gap in cuts.chunks(2) {
        if let [a, b] = *gap {
            let (a, b) = (a - DILATION, b + DILATION);
            if a > from {
                canvas.draw_rect(sk::Rect::new(x + from, y, x + a, y + 1.0), &paint);
            }
            from = from.max(b);
        }
    }
    if from < shaped.width {
        canvas.draw_rect(sk::Rect::new(x + from, y, x + shaped.width, y + 1.0), &paint);
    }
}

/// The credit line: "Credit:" and the artist's name as a link, on the middle line.
fn credit(ui: &Ui) -> Node {
    let theme = ui.theme;
    let style = text::META;
    let before = ui.fonts.shape(&format!("{} ", words::CREDIT), &style);
    let name = ui.fonts.shape(words::ARTIST, &style);
    let (width, fg) = (name.width, theme.fg);
    let cuts = name.intercepts([2.0, 3.0]);
    let line = style.line;
    let mut link = Node::drawing(
        (width * 64.0).ceil() / 64.0,
        line,
        Box::new(move |canvas, rect| {
            draw_link(canvas, &name, &cuts, (rect.left, name.baseline(rect.top, line)), fg);
        }),
    )
    .name("artist")
    .title(words::ARTIST_TITLE)
    .key(keys::ARTIST)
    .access(accesskit::Role::Button, words::ARTIST_TITLE);
    link.style.flex_shrink = 0.0;
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::BASELINE,
        ..Style::default()
    })
    .name("credit")
    .child(Node::text(before, line, theme.fg_soft))
    .child(link)
}

/// One page (`.intro__step`): 460 wide, its parts centered and 12 apart.
fn step(parts: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        align_self: Some(AlignItems::CENTER),
        justify_self: Some(AlignItems::CENTER),
        size: Size { width: length(460.0), height: auto() },
        max_size: Size { width: percent(1.0), height: auto() },
        gap: Size { width: zero(), height: length(space::S3) },
        ..Style::default()
    })
    .name("step")
    .children(parts)
}

/// The first page: the portrait, the title and the credit.
fn welcome(ui: &Ui) -> Node {
    let mut face = portrait(ui);
    face.style.margin.bottom = length(space::S3);
    let title = Node::text(ui.fonts.shape(words::MADE_BY, &TITLE), TITLE.line, ui.theme.fg);
    step(vec![face, title, credit(ui)])
}

fn title(ui: &Ui, words: &str) -> Node {
    Node::text(ui.fonts.shape(words, &TITLE), TITLE.line, ui.theme.fg)
}

/// `.intro__line`: soft, centered, no wider than 44 characters.
fn line(ui: &Ui, words: &str) -> Node {
    let one = ui.fonts.shape("0", &text::BODY).width;
    let mut node = Node::paragraph(words, text::BODY, ui.theme.fg_soft, Align::Center);
    node.style.max_size.width = length((one * 44.0 * 64.0).round() / 64.0);
    node
}

/// `.intro__small`: small and soft, centered.
fn small(ui: &Ui, words: &str) -> Node {
    Node::paragraph(words, text::META, ui.theme.fg_soft, Align::Center)
}

/// A small line a screen reader is told of as it comes (`role="status"`, or `role="alert"`).
fn said(ui: &Ui, words: &str, alert: bool) -> Node {
    small(ui, words)
        .access(if alert { accesskit::Role::Alert } else { accesskit::Role::Status }, words)
        .live(if alert { orca_ui::tree::Live::Assertive } else { orca_ui::tree::Live::Polite })
}

/// A small line with nothing in it yet (a status the page keeps a place for): no height, but
/// the page's gap still stands round it.
fn status(ui: &Ui, words: &str) -> Node {
    if words.is_empty() {
        Node::new(Style { size: Size { width: auto(), height: length(0.0) }, ..Style::default() })
            .name("status")
    } else {
        said(ui, words, false)
    }
}

/// `.intro__picture`: a control centered on the page's line.
fn centered(child: Node) -> Node {
    Node::new(Style {
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        size: Size { width: percent(1.0), height: auto() },
        ..Style::default()
    })
    .name("centered")
    .child(child)
}

fn about(ui: &Ui) -> Node {
    let mut parts = vec![title(ui, words::ABOUT_TITLE)];
    parts.extend(words::ABOUT_LINES.iter().map(|each| line(ui, each)));
    step(parts)
}

fn sky(ui: &mut Ui, intro: &Intro) -> Node {
    let (label, key, name) = if intro.sky_on {
        (words::SKY_OFF, keys::LOCATE, "sky-off")
    } else if intro.locating {
        (words::SKY_LOCATING, keys::LOCATE, "locate")
    } else {
        (words::SKY_USE_LOCATION, keys::LOCATE, "locate")
    };
    let go = button(
        ui,
        Button::new(key, name, Kind::Line, label).disabled(intro.locating && !intro.sky_on),
    );
    step(vec![
        title(ui, words::SKY_TITLE),
        line(ui, words::SKY_LINE),
        centered(go),
        status(ui, if intro.sky_on { words::SKY_ON } else { intro.sky_note.unwrap_or_default() }),
        small(ui, words::SKY_NOTE),
    ])
}

/// The picture page (`step === "picture"`): the choices on the middle line, and a small word
/// that they can be changed later.
fn picture(ui: &mut Ui, intro: &Intro) -> Node {
    let mut parts = vec![title(ui, words::PICTURE_TITLE), line(ui, words::PICTURE_LINE)];
    if let Some(Pictured { profile, view }) = &intro.picture {
        parts.push(centered(picture_choices(ui, profile, view, true)));
    }
    parts.push(small(ui, words::PICTURE_LATER));
    step(parts)
}

fn friends(ui: &mut Ui, intro: &Intro) -> Node {
    let (yes, no) = (words::FRIENDS_YES, words::FRIENDS_NO);
    // Two choices of one width, so the space between them is on the middle line.
    let width = {
        let w = |label: &str| ui.fonts.shape(label, &text::STRONG).width;
        (w(yes).max(w(no)) * 64.0).ceil() / 64.0 + 2.0 * (space::S4 + 1.0)
    };
    let choice = |ui: &mut Ui, key: Key, name: &'static str, label: &str, on: bool| {
        let chosen = intro.friends == Some(on);
        let mut node = button(
            ui,
            Button::new(key, name, if chosen { Kind::Solid } else { Kind::Line }, label)
                .disabled(intro.friends_busy),
        );
        node.style.size.width = length(width);
        // The two choices are a radio group (`role="radio"`, `aria-checked`).
        node.access(accesskit::Role::RadioButton, label).toggled(chosen)
    };
    let yes_button = choice(ui, keys::FRIENDS_YES, "friends-yes", yes, true);
    let no_button = choice(ui, keys::FRIENDS_NO, "friends-no", no, false);
    let choices = Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S3), height: zero() },
        margin: Rect { top: length(space::S3), ..Rect::zero() },
        ..Style::default()
    })
    .name("choices")
    .children([yes_button, no_button]);
    let felt = Node::new(Style {
        display: Display::Flex,
        justify_content: JustifyContent::CENTER,
        size: Size { width: percent(1.0), height: auto() },
        min_size: Size { width: auto(), height: length(24.0) },
        ..Style::default()
    })
    .name("felt")
    .child(saved(intro, Saved::Friends).map_or_else(chip_room, |ms| chip(ui, ms)));
    let said = match (&intro.friends_note, intro.friends) {
        (Some(note), _) => note.as_str(),
        (None, Some(true)) => words::FRIENDS_ON,
        (None, Some(false)) => words::FRIENDS_OFF,
        (None, None) => "",
    };
    step(vec![
        title(ui, words::FRIENDS_TITLE),
        line(ui, words::FRIENDS_LINE),
        choices,
        felt,
        status(ui, said),
        small(ui, words::FRIENDS_NOTE),
    ])
}

/// The moment a success is felt (`Confirm.svelte`): a check and a word on a wash, `ms` into it.
fn chip(ui: &Ui, ms: f32) -> Node {
    confirm_chip(ui, words::SAVED, ms)
}

/// The same moment with other words (`Signed in to Spotify`).
pub fn confirm_chip(ui: &Ui, said: &str, ms: f32) -> Node {
    let theme = ui.theme;
    let style = text::META.weight(600.0);
    let node = Node::new(Style {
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
    .look(Look {
        ground: Some(solid(theme.wash_strong)),
        corners: Corners::orca(radius::CONTROL),
        ..Look::default()
    })
    .children([
        Node::icon(Icon::Check, 14.0, theme.fg),
        Node::text(ui.fonts.shape(said, &style), style.line, theme.fg),
    ]);
    Effect::chip(ms).apply(node)
}

/// The room the moment keeps where it is not on (`.confirm` with nothing in it).
fn chip_room() -> Node {
    Node::new(Style {
        size: Size { width: length(2.0 * space::S2), height: length(space::S2) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("confirm")
}

/// `.intro__switch`: a check box and what it chooses, with the room the moment of "Saved"
/// keeps at its end.
fn switch(ui: &Ui, key: Key, label: &str, on: bool, disabled: bool, saved: Option<f32>) -> Node {
    let confirm = saved.map_or_else(chip_room, |ms| chip(ui, ms));
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        margin: Rect { top: length(space::S3), ..Rect::zero() },
        ..Style::default()
    })
    .name("switch")
    .key(key)
    .disabled(disabled)
    .access(accesskit::Role::CheckBox, label)
    .toggled(on)
    .children([
        checkbox(on, disabled),
        Node::text(ui.fonts.shape(label, &text::BODY), text::BODY.line, ui.theme.fg),
        confirm,
    ])
}

/// A small line with links in it, centered, broken into lines as text is: `parts` are the
/// pieces in order, each with whether it is a link.
fn linked(ui: &Ui, parts: &[(&str, u8)], width: f32) -> Node {
    let style = text::META;
    let fonts = ui.fonts;
    // Words stick to what follows them up to the next space, across the pieces.
    let mut words_: Vec<Vec<(String, u8)>> = vec![Vec::new()];
    for (piece, link) in parts {
        for ch in piece.chars() {
            let word = words_.last_mut().expect("one word at least");
            match word.last_mut() {
                Some((so_far, on)) if *on == *link => so_far.push(ch),
                _ => word.push((ch.to_string(), *link)),
            }
            if ch == ' ' {
                words_.push(Vec::new());
            }
        }
    }
    let measure = |line: &[(String, u8)]| -> f32 {
        let mut total = 0.0;
        let mut merged: Vec<(String, u8)> = Vec::new();
        for (piece, link) in line {
            match merged.last_mut() {
                Some((so_far, on)) if on == link => so_far.push_str(piece),
                _ => merged.push((piece.clone(), *link)),
            }
        }
        if let Some((last, _)) = merged.last_mut() {
            *last = last.trim_end().to_string();
        }
        for (piece, _) in &merged {
            total += fonts.shape(piece, &style).width;
        }
        total
    };
    let mut lines: Vec<Vec<(String, u8)>> = Vec::new();
    let mut now: Vec<(String, u8)> = Vec::new();
    for word in words_ {
        let mut candidate = now.clone();
        candidate.extend(word.iter().cloned());
        if !now.is_empty() && measure(&candidate) > width + 1.0 / 128.0 {
            lines.push(std::mem::take(&mut now));
            now = word;
        } else {
            now = candidate;
        }
    }
    lines.push(now);
    // Each line as pieces of one kind, shaped, ready to draw.
    type Piece = (Shaped, Vec<f32>, u8);
    let shaped: Vec<Vec<Piece>> = lines
        .iter()
        .map(|line| {
            let mut merged: Vec<(String, u8)> = Vec::new();
            for (piece, link) in line {
                match merged.last_mut() {
                    Some((so_far, on)) if on == link => so_far.push_str(piece),
                    _ => merged.push((piece.clone(), *link)),
                }
            }
            if let Some((last, _)) = merged.last_mut() {
                *last = last.trim_end().to_string();
            }
            merged
                .into_iter()
                .map(|(piece, link)| {
                    let one = fonts.shape(&piece, &style);
                    let cuts = if link != 0 { one.intercepts([2.0, 3.0]) } else { Vec::new() };
                    (one, cuts, link)
                })
                .collect()
        })
        .collect();
    // Where each link stands on the node, for the presses that follow it.
    let mut hits = Vec::new();
    for (index, pieces) in shaped.iter().enumerate() {
        let total: f32 = pieces.iter().map(|(one, _, _)| one.width).sum();
        let mut x = (width - (total * 64.0).ceil() / 64.0) / 2.0;
        for (one, _, link) in pieces {
            if *link != 0 {
                hits.push((*link, x, style.line * index as f32, one.width));
            }
            x += one.width;
        }
    }
    let (soft, strong, line) = (ui.theme.fg_soft, ui.theme.fg, style.line);
    let mut node = Node::drawing(
        width,
        line * shaped.len() as f32,
        Box::new(move |canvas, rect| {
            for (index, pieces) in shaped.iter().enumerate() {
                let top = rect.top + line * index as f32;
                let total: f32 = pieces.iter().map(|(one, _, _)| one.width).sum();
                let mut x = rect.left + (rect.width() - (total * 64.0).ceil() / 64.0) / 2.0;
                for (one, cuts, link) in pieces {
                    let baseline = one.baseline(top, line);
                    if *link != 0 {
                        draw_link(canvas, one, cuts, (x, baseline), strong);
                    } else {
                        one.draw(canvas, x, baseline, soft);
                    }
                    x += one.width;
                }
            }
        }),
    )
    .name("agree");
    node.style.size.width = percent(1.0);
    for (link, x, y, wide) in hits {
        let (key, name, label) = if link == 1 {
            (keys::TERMS, "terms", words::AGREE_TERMS)
        } else {
            (keys::PRIVACY, "privacy", words::AGREE_PRIVACY)
        };
        let hit = Node::new(Style {
            position: Position::Absolute,
            inset: Rect { left: length(x), top: length(y), right: auto(), bottom: auto() },
            size: Size { width: length(wide), height: length(line) },
            ..Style::default()
        })
        .name(name)
        .key(key)
        .access(accesskit::Role::Link, label);
        node = node.child(hit);
    }
    node
}

/// How far into its moment a choice's "Saved" is, if it is the one saved last.
fn saved(intro: &Intro, which: Saved) -> Option<f32> {
    intro.saved.filter(|(at, _)| *at == which).map(|(_, ms)| ms)
}

fn privacy(ui: &Ui, intro: &Intro) -> Node {
    let blocked = intro.discord_available == Some(false);
    let mut parts = vec![
        title(ui, words::PRIVACY_TITLE),
        switch(
            ui,
            keys::USAGE,
            words::USAGE_CHOICE,
            intro.usage,
            false,
            saved(intro, Saved::Usage),
        ),
        switch(
            ui,
            keys::DISCORD,
            words::DISCORD_NAME,
            intro.discord_on,
            blocked,
            saved(intro, Saved::Discord),
        ),
    ];
    if let Some(note) = &intro.usage_note {
        parts.insert(2, said(ui, note, true));
    }
    if blocked {
        parts.push(small(ui, words::DISCORD_UNAVAILABLE));
    }
    if let Some(note) = &intro.discord_note {
        parts.push(said(ui, note, true));
    }
    parts.push(linked(
        ui,
        &[
            (words::AGREE_BEFORE, 0),
            (words::AGREE_TERMS, 1),
            (words::AGREE_MIDDLE, 0),
            (words::AGREE_PRIVACY, 2),
            (words::AGREE_AFTER, 0),
        ],
        460.0,
    ));
    step(parts)
}

/// The row of dots, the page on show drawn out into a short bar.
fn dots(ui: &Ui, intro: &Intro) -> Node {
    let theme = ui.theme;
    let shown = if intro.pages > 1 { intro.pages } else { 0 };
    let each = (0..shown).map(|index| {
        let on = index == intro.at;
        Node::new(Style {
            size: Size { width: length(if on { 18.0 } else { 6.0 }), height: length(6.0) },
            flex_shrink: 0.0,
            ..Style::default()
        })
        .look(Look {
            ground: Some(solid(if on { theme.fg } else { theme.rule })),
            corners: orca_ui::tree::Corners::Round(3.0),
            ..Look::default()
        })
    });
    Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("dots")
    .children(each)
}

/// The intro at one of its pages.
pub fn intro(ui: &mut Ui, intro: &Intro) -> Node {
    intro_with(ui, intro, &super::installation::Installation::default())
}

pub fn intro_with(
    ui: &mut Ui,
    intro: &Intro,
    installation: &super::installation::Installation,
) -> Node {
    let (way, way_name, way_key) = if intro.at > 0 {
        (words::BACK, "back", keys::BACK)
    } else {
        (words::SKIP, "skip", keys::SKIP)
    };
    let last = intro.at + 1 >= intro.pages;
    // One page has no place among others to show, and nothing to skip to.
    let alone = intro.pages <= 1;
    let skip = (!(alone && intro.at == 0))
        .then(|| button(ui, Button::new(way_key, way_name, Kind::Quiet, way)));
    let next = button(
        ui,
        Button::new(keys::NEXT, "next", Kind::Solid, if last { words::START } else { words::NEXT }),
    );
    let mut page = match intro.page() {
        0 => welcome(ui),
        1 => about(ui),
        2 => sky(ui, intro),
        3 => friends(ui, intro),
        4 => picture(ui, intro),
        _ => privacy(ui, intro),
    };
    if intro.at == 0 && intro.reading.is_none() {
        page = page.children(installation.controls(ui, false));
    }
    let actions = Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("actions")
    .children(skip.into_iter().chain([next]));
    let mut bar = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        margin: Rect { top: length(space::S6), ..Rect::zero() },
        ..Style::default()
    })
    .name("bar")
    .children([dots(ui, intro), actions]);
    if intro.reading.is_some() {
        bar.item.look.opacity = 0.0;
        bar.item.inert = true;
    }
    // The dots are drawn when there is more than one page.
    // A document read in place of the page (`.intro__reading`): the way back, then the text,
    // in a column no wider than 720 pixels. The bar steps aside meanwhile.
    let reading = intro.reading.map(|which| {
        let source = if which == Reading::Privacy { PRIVACY_TEXT } else { TERMS_TEXT };
        let back = icon_button(ui, keys::READ_BACK, "read-back", Icon::ArrowLeft, words::BACK);
        let article = doc::article(ui, &doc::parse(source));
        Node::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FLEX_START,
            gap: Size { width: zero(), height: length(space::S4) },
            size: Size { width: length(720.0), height: auto() },
            max_size: Size { width: percent(1.0), height: auto() },
            justify_self: Some(AlignItems::CENTER),
            ..Style::default()
        })
        .name("step")
        .children([back, article])
    });
    let reading_on = reading.is_some();
    let mut stage = Node::new(Style {
        display: Display::Grid,
        min_size: Size { width: auto(), height: zero() },
        ..Style::default()
    })
    .name("stage")
    .child(reading.unwrap_or(page));
    if reading_on {
        // A block as tall as its row, so the document scrolls inside it and stops above the
        // bar; the column centres itself with automatic margins.
        stage.style.display = Display::Block;
        stage.style.size.height = percent(1.0);
        stage.style.min_size = Size { width: zero(), height: zero() };
        if let Some(column) = stage.children.first_mut() {
            column.style.margin.left = auto();
            column.style.margin.right = auto();
        }
        stage = stage.scrolls(0.0).scrollbar(ui.theme.rule);
    }
    // A document is longer than the window: the page is then as tall as the window under the
    // title bar, so that its row is the room the document scrolls in.
    let high =
        if reading_on { length(ui.frame.size.1 - crate::theme::BAR_HEIGHT) } else { percent(1.0) };
    Node::new(Style {
        size: Size { width: percent(1.0), height: high },
        display: Display::Grid,
        grid_template_rows: vec![minmax(zero(), fr(1.0)), auto()],
        padding: Rect {
            left: length(space::S12),
            right: length(space::S12),
            top: length(space::S8),
            bottom: length(space::S6),
        },
        ..Style::default()
    })
    .name("intro")
    .access(accesskit::Role::Group, words::LABEL)
    .children([stage, bar])
}

#[cfg(test)]
mod tests {
    use super::{Intro, PictureView, Profile};

    #[test]
    fn the_whole_intro_has_six_pages_and_the_new_ones_are_the_sky_alone() {
        let all = Intro::first();
        assert_eq!((all.pages, all.page()), (6, 0));
        assert_eq!(Intro { at: 3, ..all }.page(), 3);
        let new = Intro::new_pages();
        // The one page is the sky's, the third of the whole intro.
        assert_eq!((new.pages, new.page()), (1, 2));
    }

    #[test]
    fn the_picture_page_stands_before_privacy_and_a_build_without_it_has_five_pages() {
        let none = Intro::without_picture();
        assert_eq!((none.pages, Intro { at: 4, ..none.clone() }.page()), (5, 5));
        let with = Intro {
            at: 4,
            picture: Some(super::Pictured {
                profile: Profile {
                    saved: "Ada".into(),
                    hue: 30.0,
                    source: crate::screens::settings::Source::Color,
                    signed_in: Vec::new(),
                    missing: Vec::new(),
                    discord_available: false,
                    in_pod: false,
                },
                view: PictureView::default(),
            }),
            ..Intro::first()
        };
        assert_eq!(with.page(), 4);
        assert_eq!(Intro { at: 5, ..with }.page(), 5);
    }
}

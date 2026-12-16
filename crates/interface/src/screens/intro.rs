// <wtl> project: orca | file: crates/interface/src/screens/intro.rs | author: watchthelight </wtl>
//! The intro (screens/Intro.svelte): who made Orca, then what it does, the choices about the
//! sky, friends and privacy. This is its first page, the way the laboratory shows it, with
//! the dots of the pages and the buttons that move between them.

use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::text::{Face, Style as TextStyle};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Look, Node, solid};

use crate::controls::Ui;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, button};

pub mod keys {
    use super::{Key, key};
    pub const SKIP: Key = key("intro.skip");
    pub const NEXT: Key = key("intro.next");
    pub const BACK: Key = key("intro.back");
    pub const ARTIST: Key = key("intro.artist");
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
}

/// The picture of the first page, as the owner supplied it, decoded (apps/desktop/src/assets,
/// made-by.webp: this copy is the same picture as a PNG, which Skia can read).
const PORTRAIT: &[u8] = include_bytes!("../../assets/made-by.png");

/// How far an underline is cut back from the ink it skips, in pixels.
const DILATION: f32 = 1.0;

/// The title of a page: Cormorant, 34 pixels, tightened by `--track-title`.
const TITLE: TextStyle = TextStyle::new(Face::Display, 600.0, 34.0, 40.0).spacing(-0.34);

/// What the intro shows: which of its pages, and where it stands among them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intro {
    /// The page on show, from 0.
    pub at: usize,
    /// How many pages there are.
    pub pages: usize,
}

impl Intro {
    /// The whole intro at its first page.
    pub fn first() -> Self {
        Self { at: 0, pages: 5 }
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
            name.draw(canvas, rect.left, name.baseline(rect.top, line), fg);
            // `text-decoration: underline; text-underline-offset: 2px`, cut around the
            // descenders that reach it (`text-decoration-skip-ink: auto`).
            let y = (name.baseline(rect.top, line) + 2.0).round();
            let mut paint = sk::Paint::new(fg, None);
            paint.set_anti_alias(false);
            let mut from = 0.0;
            for gap in cuts.chunks(2) {
                if let [a, b] = *gap {
                    let (a, b) = (a - DILATION, b + DILATION);
                    if a > from {
                        canvas.draw_rect(
                            sk::Rect::new(rect.left + from, y, rect.left + a, y + 1.0),
                            &paint,
                        );
                    }
                    from = from.max(b);
                }
            }
            if from < width {
                canvas.draw_rect(
                    sk::Rect::new(rect.left + from, y, rect.left + width, y + 1.0),
                    &paint,
                );
            }
        }),
    )
    .name("artist")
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

/// The first page: the portrait, the title and the credit.
fn welcome(ui: &Ui) -> Node {
    let mut face = portrait(ui);
    face.style.margin.bottom = length(space::S3);
    let title = Node::text(ui.fonts.shape(words::MADE_BY, &TITLE), TITLE.line, ui.theme.fg);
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
    .children([face, title, credit(ui)])
}

/// The row of dots, the page on show drawn out into a short bar.
fn dots(ui: &Ui, intro: &Intro) -> Node {
    let theme = ui.theme;
    let each = (0..intro.pages).map(|index| {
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
    let skip = button(ui, Button::new(keys::SKIP, "skip", Kind::Quiet, words::SKIP));
    let next = button(ui, Button::new(keys::NEXT, "next", Kind::Solid, words::NEXT));
    let actions = Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("actions")
    .children([skip, next]);
    let bar = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        margin: Rect { top: length(space::S6), ..Rect::zero() },
        ..Style::default()
    })
    .name("bar")
    .children([dots(ui, intro), actions]);
    let stage = Node::new(Style {
        display: Display::Grid,
        min_size: Size { width: auto(), height: zero() },
        ..Style::default()
    })
    .name("stage")
    .child(welcome(ui));
    Node::new(Style {
        size: Size { width: percent(1.0), height: percent(1.0) },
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

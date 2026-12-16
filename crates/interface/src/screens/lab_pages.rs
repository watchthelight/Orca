// <wtl> project: orca | file: crates/interface/src/screens/lab_pages.rs | author: watchthelight </wtl>
//! The design laboratory's two pages about the window itself: the type specimen
//! (lab/Type.svelte) and what the engine can draw (lab/Support.svelte). Both are development
//! pages; they are built here so that every laboratory state has a picture to lay over 2.5.6's.

use orca_ui::sk;
use orca_ui::text::{Face, Style as TextStyle};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use crate::controls::Ui;
use crate::theme::{BAR_HEIGHT, space, text};

/// The WebView2 build the 2.5.6 pictures were taken with (its major number).
const ENGINE: u32 = 159;

/// The width of the browser's scroll bar on Windows.
const SCROLL: f32 = 15.0;

/// The one line the type page measures every face with.
const SAMPLE: &str = "Hamburgefonstiv 0123456789 RAGagy";

/// What one face's line reads in the page, as the page words it.
fn shipped(own: f32, fallback: f32) -> String {
    format!("drawn from the shipped file ({own} px wide; the fallback alone is {fallback} px)")
}

/// A width as the page reads it from a laid out box: up to the next 64th, to two places.
fn measured(width: f32) -> f32 {
    (((width * 64.0).ceil() / 64.0) * 100.0).round() / 100.0
}

/// A token's size or line height as the page prints it: one place, no trailing zero.
fn one_place(value: f32) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 { format!("{rounded:.0}") } else { format!("{rounded}") }
}

/// The width of the scroll bar in CSS pixels: 15 device pixels at 100 percent, and as many
/// whole device pixels as hold that at any other scale (23 of them at 150 percent).
fn scroll_width(scale: f32) -> f32 {
    (SCROLL * scale).ceil() / scale
}

/// Draws the scroll bar of a page that is taller than its window: Chromium's on Windows 11, a
/// 15 pixel track, an arrow button at each end and the thumb between them. Read off the
/// 2.5.6 pictures of the type page at 100 and at 150 percent (colours, sizes, where the arrows
/// and the thumb stand), at the top of the scrolled content.
fn scroll_bar(scale: f32, top: f32, height: f32, view: f32, whole: f32) -> Node {
    let s = scale;
    let mut node = Node::drawing(
        scroll_width(s),
        height,
        Box::new(move |canvas, rect| {
            let track = sk::Paint::new(orca_ui::tree::hex(0xfcfcfc), None);
            canvas.draw_rect(rect, &track);
            let mut ink = sk::Paint::new(orca_ui::tree::hex(0x8b8b8b), None);
            ink.set_anti_alias(true);
            let middle = rect.left + rect.width() / 2.0;
            // The arrows: seven pixels tall, nine wide at the base, in 17 pixel buttons.
            let mut up = sk::PathBuilder::new();
            up.move_to((middle, rect.top + 5.0));
            up.line_to((middle - 4.5, rect.top + 12.0));
            up.line_to((middle + 4.5, rect.top + 12.0));
            up.close();
            canvas.draw_path(&up.detach(), &ink);
            let mut down = sk::PathBuilder::new();
            down.move_to((middle, rect.bottom - 4.0));
            down.line_to((middle - 4.5, rect.bottom - 11.0));
            down.line_to((middle + 4.5, rect.bottom - 11.0));
            down.close();
            canvas.draw_path(&down.detach(), &ink);
            // The thumb: about nine wide, ends round, a pixel in from the buttons.
            let track_length = rect.height() - 34.0;
            let length = ((track_length * view / whole) * s).round() / s - 1.0 / s;
            let left = (3.0 * s).round() / s;
            let width = 9.0 + 0.5 * (s - 1.0) / s;
            let thumb = sk::Rect::from_xywh(rect.left + left, rect.top + 18.0, width, length);
            canvas.draw_round_rect(thumb, width / 2.0, width / 2.0, &ink);
        }),
    );
    node.style.position = Position::Absolute;
    node.style.inset = Rect { right: zero(), top: length(top), left: auto(), bottom: auto() };
    node
}

/// One line in a token's own type, with the two lines that name it.
struct Token {
    name: &'static str,
    face: &'static str,
    style: TextStyle,
    sample: &'static str,
}

const SUBTITLE: TextStyle = TextStyle::new(Face::Sans, 400.0, 20.0, 28.0);
const TITLE: TextStyle = TextStyle::new(Face::Display, 600.0, 48.0, 53.76);

fn tokens() -> Vec<Token> {
    const SANS: &str = "DM Sans Variable";
    const SERIF: &str = "Cormorant Garamond Variable";
    const MONO: &str = "DM Mono";
    vec![
        Token { name: "--text-meta", face: SANS, style: text::META, sample: "Added by Kai, 3:42" },
        Token {
            name: "--text-body",
            face: SANS,
            style: text::BODY,
            sample: "The people in your Pod see this name.",
        },
        Token {
            name: "--text-strong",
            face: SANS,
            style: text::STRONG,
            sample: "A distant horizon",
        },
        Token { name: "--text-action", face: SANS, style: text::ACTION, sample: "Create a Pod" },
        Token { name: "--text-label", face: SANS, style: text::LABEL, sample: "Spotify" },
        Token { name: "--text-heading", face: SANS, style: text::HEADING, sample: "Queue" },
        Token { name: "--text-subtitle", face: SANS, style: SUBTITLE, sample: "Northern Lights" },
        Token {
            name: "--text-title",
            face: SERIF,
            style: TITLE,
            sample: "A distant horizon, 1979",
        },
        Token {
            name: "--text-display",
            face: SERIF,
            style: text::DISPLAY,
            sample: "Follow the sun",
        },
        Token { name: "--text-code", face: MONO, style: text::CODE, sample: "K7VX4P" },
        Token { name: "--text-code-small", face: MONO, style: text::CODE_SMALL, sample: "4827" },
        Token {
            name: "--text-instrument",
            face: MONO,
            style: text::INSTRUMENT,
            sample: "P2P, RTT 38ms, Drift -15ms",
        },
    ]
}

/// The type page, and the height of what it holds (for the scroll bar).
pub fn type_page(ui: &mut Ui) -> Node {
    let theme = ui.theme;
    let fonts = ui.fonts;
    let (width, height) = ui.frame.size;
    let view = height - BAR_HEIGHT;
    let column = width - scroll_width(ui.frame.scale);
    let meta = text::META;
    let strong = meta.weight(600.0);
    let mono = text::INSTRUMENT;
    let line = |words: &str, style: &TextStyle, colour: sk::Color4f| {
        Node::text(fonts.shape(words, style), style.line, colour)
    };

    // The three faces and how they were drawn. The widths of the lines are Orca's own; the
    // fallback widths and the optical size's are the 2.5.6 page's measurements on this
    // computer (scripts/ab, the `type` state), since the fallback faces are not Orca's.
    let own = |face: Face, weight: f32, size: f32| {
        measured(fonts.shape(SAMPLE, &TextStyle::new(face, weight, size, size)).width)
    };
    let facts: [(&str, &str, String); 5] = [
        ("DM Sans", "interface and text", shipped(own(Face::Sans, 400.0, 14.0), 236.78)),
        (
            "Cormorant Garamond",
            "large titles, 28 px and up",
            shipped(own(Face::Display, 600.0, 34.0), 676.14),
        ),
        ("DM Mono", "codes and measured numbers", shipped(own(Face::Mono, 400.0, 12.0), 232.03)),
        (
            "Optical size",
            "DM Sans, set by the engine from the font size",
            "active (12 px text is 214.14 px wide with it, 215.23 px without)".to_string(),
        ),
        (
            "Numerals",
            "Cormorant Garamond, in a title",
            "lining (ink 2 px under the line at 100 px)".to_string(),
        ),
    ];
    let mut cells = Vec::new();
    for (name, role, state) in &facts {
        cells.push(line(name, &strong, theme.fg));
        cells.push(line(role, &meta, theme.fg_soft));
        cells.push(line(state, &meta, theme.fg_soft));
    }
    let faces = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![max_content(), max_content(), fr(1.0)],
        gap: Size { width: length(space::S5), height: length(space::S1) },
        ..Style::default()
    })
    .name("faces")
    .children(cells);

    let mut rows = Vec::new();
    for token in tokens() {
        let computed = format!(
            "{}, {}, {}/{} px",
            token.face,
            token.style.weight,
            one_place(token.style.size),
            one_place(token.style.line)
        );
        let words = format!("{}\n{}", token.name, computed);
        // `align-items: baseline`: the one whose first baseline is higher up is moved down.
        let base_name = fonts.shape("x", &mono).baseline(0.0, mono.line);
        let base_sample = fonts.shape("x", &token.style).baseline(0.0, token.style.line);
        let mut name = Node::paragraph(words, mono, theme.fg_soft, orca_ui::tree::Align::Start);
        name.style.size.width = length(220.0);
        name.style.flex_shrink = 0.0;
        let mut sample =
            Node::text(fonts.shape(token.sample, &token.style), token.style.line, theme.fg);
        if base_sample > base_name {
            name.style.margin.top = length(base_sample - base_name);
        } else {
            sample.style.margin.top = length(base_name - base_sample);
        }
        rows.push(
            Node::new(Style {
                display: Display::Flex,
                gap: Size { width: length(space::S5), height: zero() },
                padding: Rect { top: length(space::S2), ..Rect::zero() },
                border: Rect { top: length(1.0), ..Rect::zero() },
                ..Style::default()
            })
            .name("token")
            // `border-top`: a line along the top edge only.
            .child(
                Node::new(Style {
                    position: Position::Absolute,
                    inset: Rect { left: zero(), right: zero(), top: zero(), bottom: auto() },
                    size: Size { width: length(column - 2.0 * space::S8), height: length(1.0) },
                    ..Style::default()
                })
                .name("rule")
                .look(Look { ground: Some(solid(theme.rule_soft)), ..Look::default() }),
            )
            .children([name, sample]),
        );
    }
    let list = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![fr(1.0)],
        gap: Size { width: zero(), height: length(space::S2) },
        ..Style::default()
    })
    .name("rows")
    .children(rows);

    let page = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![fr(1.0)],
        align_content: AlignContent::START,
        gap: Size { width: zero(), height: length(space::S4) },
        size: Size { width: length(column), height: length(view) },
        padding: Rect {
            left: length(space::S8),
            right: length(space::S8),
            top: length(space::S5),
            bottom: length(space::S5),
        },
        ..Style::default()
    })
    .name("type")
    .child(line("Type", &text::HEADING, theme.fg))
    .child(faces)
    .child(list);
    // What the page is tall enough to be, for the thumb of its scroll bar.
    let whole = page_height(ui);
    Node::new(Style {
        position: Position::Relative,
        size: Size { width: percent(1.0), height: percent(1.0) },
        ..Style::default()
    })
    .name("type-page")
    .child(page)
    .child(scroll_bar(ui.frame.scale, 0.0, view, view, whole))
}

/// How tall the type page is inside its padding, worked out from the same numbers the page is
/// built from.
fn page_height(ui: &Ui) -> f32 {
    let fonts = ui.fonts;
    let mono = text::INSTRUMENT;
    let mut total = space::S5 + 24.0 + space::S4;
    total += 5.0 * 16.0 + 4.0 * space::S1 + space::S4;
    let tokens = tokens();
    let count = tokens.len() as f32;
    for token in &tokens {
        let computed = format!(
            "{}, {}, {}/{} px",
            token.face,
            token.style.weight,
            one_place(token.style.size),
            one_place(token.style.line)
        );
        let lines = fonts.wrap(&format!("{}\n{}", token.name, computed), &mono, 220.0).len() as f32;
        let base_name = fonts.shape("x", &mono).baseline(0.0, mono.line);
        let base_sample = fonts.shape("x", &token.style).baseline(0.0, token.style.line);
        let name = lines * mono.line + (base_sample - base_name).max(0.0);
        let sample = token.style.line + (base_name - base_sample).max(0.0);
        total += 1.0 + space::S2 + name.max(sample);
    }
    total + (count - 1.0) * space::S2 + space::S5
}

/// The support page: what the engine answers, and the two corner blocks.
pub fn support_page(ui: &mut Ui) -> Node {
    let theme = ui.theme;
    let fonts = ui.fonts;
    let mono = text::INSTRUMENT;
    let ratio = format!("{}", ui.frame.scale);
    // The answers of 2.5.6's engine, read by the `support` state of the laboratory on
    // WebView2 159. The window drawn here answers the same: it draws every one of them.
    let answers: [(&str, String); 13] = [
        ("Engine", format!("{ENGINE}.0.0.0")),
        ("Device pixel ratio", ratio),
        ("corner-shape: superellipse(1.7)", "yes".to_string()),
        ("corner-shape: squircle", "yes".to_string()),
        ("anchor-name, position-anchor", "yes".to_string()),
        ("popover attribute", "yes".to_string()),
        ("@property", "yes".to_string()),
        ("linear-gradient(in oklab, ...)", "yes".to_string()),
        ("mask shorthand", "yes".to_string()),
        ("backdrop-filter: blur()", "yes".to_string()),
        ("container-type: size, cqw", "yes".to_string()),
        ("font-variation-settings", "yes".to_string()),
        ("prefers-reduced-motion: reduce", "off".to_string()),
    ];
    let mut cells = Vec::new();
    for (what, answer) in &answers {
        cells.push(Node::text(fonts.shape(what, &mono), mono.line, theme.fg_soft));
        cells.push(Node::text(fonts.shape(answer, &mono), mono.line, theme.fg));
    }
    let rows = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![max_content(), max_content()],
        gap: Size { width: length(space::S8), height: length(space::S2) },
        ..Style::default()
    })
    .name("rows")
    .children(cells);
    let block = |corners: Corners, caption: &str| {
        // A `figure` has the browser's margins: 1em above and below (14 pixels, the page's
        // size) and 40 on each side.
        let block = Node::new(Style {
            size: Size { width: length(180.0), height: length(180.0) },
            ..Style::default()
        })
        .name("block")
        .look(Look { ground: Some(solid(theme.solid)), corners, ..Look::default() });
        let mut caption = Node::text(fonts.shape(caption, &mono), mono.line, theme.fg_soft);
        caption.style.margin.top = length(space::S2);
        Node::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            margin: Rect {
                left: length(40.0),
                right: length(40.0),
                top: length(14.0),
                bottom: length(14.0),
            },
            ..Style::default()
        })
        .name("figure")
        .children([block, caption])
    };
    let corners = Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(space::S6), height: zero() },
        ..Style::default()
    })
    .name("corners")
    .children([
        block(Corners::orca(40.0), ".corner, design radius 40"),
        block(Corners::Round(40.0), "border-radius 40"),
    ]);
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::FLEX_START,
        gap: Size { width: length(space::S12), height: zero() },
        size: Size { width: percent(1.0), height: percent(1.0) },
        padding: Rect {
            left: length(space::S12),
            right: length(space::S12),
            top: length(space::S6),
            bottom: length(space::S6),
        },
        ..Style::default()
    })
    .name("support")
    .children([rows, corners])
}

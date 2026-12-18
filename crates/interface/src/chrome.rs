// <wtl> project: orca | file: crates/interface/src/chrome.rs | author: watchthelight </wtl>
//! The window as one surface (chrome/Frame.svelte, chrome/TitleBar.svelte): the sky behind,
//! the screen, and the title bar over it with the mark, the name, the sun dial's button and
//! the window's three controls.

use orca_ui::anim::Key;
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use crate::controls::{Ui, mix};

use crate::sky::Painted;
use crate::strings;
use crate::sundial::DialView;
use crate::theme::{BAR_HEIGHT, radius, space, text};

/// The side the light falls from when no place for the sun is known (tokens.css,
/// `--sky-angle`).
pub const STILL_ANGLE: f64 = 128.0;

fn colour(rgb: [u8; 3]) -> sk::Color4f {
    sk::Color4f::new(
        f32::from(rgb[0]) / 255.0,
        f32::from(rgb[1]) / 255.0,
        f32::from(rgb[2]) / 255.0,
        1.0,
    )
}

/// Paints the sky's light over a box as base.css draws the page's ground:
/// `linear-gradient(in oklab <angle>, six stops at 0, 20, 40, 60, 82 and 100 percent)` over
/// the third colour.
pub fn paint_ground(canvas: &sk::Canvas, rect: sk::Rect, painted: &Painted) {
    canvas.draw_rect(rect, &sk::Paint::new(colour(painted.stops[2]), None));
    let turn = (painted.angle.unwrap_or(STILL_ANGLE) as f32).to_radians();
    // A CSS angle points up at 0 and turns clockwise. The line runs through the middle and is
    // as long as the box is wide along it.
    let (dx, dy) = (turn.sin(), -turn.cos());
    let half = ((rect.width() * dx).abs() + (rect.height() * dy).abs()) / 2.0;
    let middle = rect.center();
    let from = (middle.x - dx * half, middle.y - dy * half);
    let to = (middle.x + dx * half, middle.y + dy * half);
    let colours: Vec<sk::Color4f> = painted.stops.iter().map(|stop| colour(*stop)).collect();
    let places = [0.0, 0.2, 0.4, 0.6, 0.82, 1.0];
    let interpolation = sk::gradient::Interpolation {
        in_premul: sk::gradient::interpolation::InPremul::Yes,
        color_space: sk::gradient::interpolation::ColorSpace::OKLab,
        hue_method: sk::gradient::interpolation::HueMethod::Shorter,
    };
    let gradient = sk::gradient::Gradient::new(
        sk::gradient::Colors::new(&colours, Some(&places), sk::TileMode::Clamp, None),
        interpolation,
    );
    let mut paint = sk::Paint::default();
    paint.set_shader(sk::gradient::shaders::linear_gradient((from, to), &gradient, None));
    canvas.draw_rect(rect, &paint);
}

/// The Orca mark (assets/mark.svg), its outline as the owner supplied it.
const MARK_SVG: &str = include_str!("../../../apps/desktop/src/assets/mark.svg");
/// The mark's own box.
const MARK_BOX: (f32, f32) = (187.5, 197.89);

/// The mark's outline, read from its picture.
fn mark_path() -> Option<sk::Path> {
    let from = MARK_SVG.find(" d=\"")? + 4;
    let to = from + MARK_SVG[from..].find('"')?;
    let mut path = sk::Path::from_svg(&MARK_SVG[from..to])?;
    path.set_fill_type(sk::PathFillType::EvenOdd);
    Some(path)
}

/// The mark drawn into a box in a colour, as `mask: url(mark.svg) center / contain`.
pub fn paint_mark(canvas: &sk::Canvas, rect: sk::Rect, colour: sk::Color4f) {
    let Some(path) = mark_path() else { return };
    // `contain` gives the picture's box in the element; the browser draws the picture into
    // that box put on whole pixels, fitted again inside it.
    let k = (rect.width() / MARK_BOX.0).min(rect.height() / MARK_BOX.1);
    let (w, h) = (MARK_BOX.0 * k, MARK_BOX.1 * k);
    let (x, y) = (rect.left + (rect.width() - w) / 2.0, rect.top + (rect.height() - h) / 2.0);
    let snapped = sk::Rect::new(x.round(), y.round(), (x + w).round(), (y + h).round());
    let k = (snapped.width() / MARK_BOX.0).min(snapped.height() / MARK_BOX.1);
    let (w, h) = (MARK_BOX.0 * k, MARK_BOX.1 * k);
    canvas.save();
    canvas.translate((
        snapped.left + (snapped.width() - w) / 2.0,
        snapped.top + (snapped.height() - h) / 2.0,
    ));
    canvas.scale((k, k));
    let mut paint = sk::Paint::new(colour, None);
    paint.set_anti_alias(true);
    canvas.draw_path(&path, &paint);
    canvas.restore();
}

/// The sun in the dial's button at rest (chrome/Sundial.svelte): the disc, its rays drawn in
/// as the sun is up and the crescent it fades to under the horizon, at seven tenths of its
/// size on the ring.
pub fn paint_resting_sun(
    canvas: &sk::Canvas,
    middle: sk::Point,
    elevation: f64,
    colour: sk::Color4f,
) {
    crate::sundial::paint_sun(canvas, middle, crate::sundial::SMALL, elevation, colour, None);
}

/// The keys of the title bar's controls.
pub mod keys {
    use orca_ui::anim::{Key, key};
    pub const MINIMIZE: Key = key("bar.minimize");
    pub const MAXIMIZE: Key = key("bar.maximize");
    pub const CLOSE: Key = key("bar.close");
    pub const SUNDIAL: Key = key("bar.sundial");
}

/// A square control of the title bar: 32 pixels, an icon of 20 in the middle. Its ground is
/// the wash under a pointer, the close button's the red Windows uses; while another window
/// has the focus it steps back to 55 percent unless pointed at.
fn cap(ui: &mut Ui, name: &'static str, key: Key, icon: Icon, label: &str) -> Node {
    let state = ui.state(key);
    let theme = ui.theme;
    let hovered = ui.frame.hovered == Some(key);
    let close = key == keys::CLOSE;
    let rest = sk::Color4f::new(0.0, 0.0, 0.0, 0.0);
    let (hover, press) =
        if close { (theme.close, theme.close_press) } else { (theme.wash, theme.wash_strong) };
    let ground = mix(mix(rest, hover, state.hover), press, state.press);
    let ink = if close && hovered {
        sk::Color4f::new(1.0, 1.0, 1.0, 1.0)
    } else if hovered {
        theme.fg
    } else {
        theme.fg_soft
    };
    let opacity = if ui.frame.active || hovered { 1.0 } else { 0.55 };
    Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(32.0), height: length(32.0) },
        ..Style::default()
    })
    .name(name)
    .key(key)
    .access(accesskit::Role::Button, label)
    .look(Look {
        ground: Some(solid(ground)),
        corners: Corners::orca(radius::ROW),
        opacity,
        // `.cap:focus-visible` draws the outline inside: 2 pixels in from the edge.
        outline: ui.focus_ring(state).map(|(w, _, c)| (w, -2.0, c)),
        ..Look::default()
    })
    .child(Node::icon(icon, 20.0, ink))
}

/// Draws the sun at rest the way the browser does, in a layer of its own smoothed by
/// coverage and not by samples, and lays it on.
fn sun_layer(
    canvas: &sk::Canvas,
    rect: sk::Rect,
    elevation: f64,
    colour: sk::Color4f,
    opacity: f32,
) {
    // The whole sun at one opacity, as the page's element has, and not each part of it.
    if opacity < 1.0 {
        canvas.save_layer_alpha(rect, (opacity * 255.0).round() as u32);
    }
    orca_ui::layer::coverage(canvas, rect, |canvas| {
        paint_resting_sun(canvas, rect.center(), elevation, colour);
    });
    if opacity < 1.0 {
        canvas.restore();
    }
}

/// The title bar. Its free space moves the window and a double click there maximizes it.
pub fn title_bar(ui: &mut Ui, elevation: f64, before: Vec<Node>) -> Node {
    title_bar_with(ui, elevation, before, None, false)
}

/// The title bar over the artwork of a cover: the sun at rest stands back.
pub fn title_bar_over(ui: &mut Ui, elevation: f64, before: Vec<Node>, covered: bool) -> Node {
    title_bar_with(ui, elevation, before, None, covered)
}

/// The title bar with the sun dial's panel in the state `dial` gives, if it is open or on its
/// way. `covered` says the artwork of a cover is the light behind the window, so the sun at
/// rest stands at 0.45 (`.sundial[data-covered="true"] .sundial__sun`, chrome/Sundial.svelte).
pub fn title_bar_with(
    ui: &mut Ui,
    elevation: f64,
    before: Vec<Node>,
    dial_view: Option<&DialView>,
    covered: bool,
) -> Node {
    let theme = ui.theme;
    let back = if ui.frame.active { 1.0 } else { 0.55 };
    let row = |gap: f32| Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(gap), height: length(0.0) },
        ..Style::default()
    };
    let fg = theme.fg;
    let mark = Node::drawing(
        24.0 * 187.0 / 198.0,
        24.0,
        Box::new(move |canvas, rect| paint_mark(canvas, rect, fg)),
    );
    let identity =
        Node::new(Style { padding: Rect { left: length(space::S4), ..Rect::zero() }, ..row(10.0) })
            .name("identity")
            .look(Look { opacity: back, ..Look::default() })
            .child(mark)
            .child(Node::text(
                ui.fonts.shape(strings::BRAND, &text::LABEL),
                text::LABEL.line,
                theme.fg,
            ));
    let pointed = ui.frame.hovered == Some(keys::SUNDIAL);
    let sun_ink = if pointed { theme.fg } else { theme.fg_soft };
    let standing = if covered { 0.45 } else { 1.0 };
    let rest_sun = Node::drawing(
        32.0,
        32.0,
        Box::new(move |canvas, rect| sun_layer(canvas, rect, elevation, sun_ink, standing)),
    )
    .access(accesskit::Role::Button, strings::chrome::DIAL);
    let sun = crate::sundial::slot(ui, dial_view, rest_sun);
    let actions = Node::new(Style {
        flex_grow: 1.0,
        justify_content: JustifyContent::FLEX_END,
        padding: Rect { right: length(space::S2), ..Rect::zero() },
        min_size: Size { width: length(0.0), height: auto() },
        ..row(space::S1)
    })
    .name("bar-actions")
    .children(before)
    .child(sun);
    let maximize = if ui.frame.maximized {
        (Icon::Restore, strings::chrome::RESTORE)
    } else {
        (Icon::Maximize, strings::chrome::MAXIMIZE)
    };
    let controls = Node::new(Style {
        padding: Rect { right: length(space::S1), ..Rect::zero() },
        ..row(space::S1)
    })
    .name("bar-controls")
    .children([
        cap(ui, "minimize", keys::MINIMIZE, Icon::Minimize, strings::chrome::MINIMIZE),
        cap(ui, "maximize", keys::MAXIMIZE, maximize.0, maximize.1),
        cap(ui, "close", keys::CLOSE, Icon::X, strings::chrome::CLOSE),
    ]);
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::STRETCH,
        size: Size { width: auto(), height: length(BAR_HEIGHT) },
        grid_row: line(1),
        min_size: Size { width: length(0.0), height: auto() },
        ..Style::default()
    })
    .name("bar")
    .drag()
    .children([identity, actions, controls])
}

/// The window: the screen under the title bar, on the sky.
pub fn window(painted: Painted, screen: Node, bar: Option<Node>) -> Node {
    window_with_night(painted, screen, bar, crate::nightsky::current())
}

/// Off-screen rehearsal supplies its own sky without changing the visible one.
pub(crate) fn window_with_night(
    mut painted: Painted,
    screen: Node,
    bar: Option<Node>,
    night: Option<crate::nightsky::Night>,
) -> Node {
    // The night sky of the thread, if one is set (nightsky.rs): behind the screen, over the
    // ground, as Stars.svelte sits in Frame.svelte. The held time of the dial also gives the
    // light its side.
    if let Some(angle) = night.as_ref().and_then(|night| night.angle) {
        painted.angle = Some(angle);
    }
    let screen = Node::new(Style {
        grid_row: line(if bar.is_some() { 2 } else { 1 }),
        position: Position::Relative,
        min_size: Size { width: auto(), height: length(0.0) },
        display: Display::Grid,
        ..Style::default()
    })
    .name("screen")
    .child(screen);
    let rows = if bar.is_some() { vec![length(BAR_HEIGHT), fr(1.0)] } else { vec![fr(1.0)] };
    let mut root = Node::new(Style {
        display: Display::Grid,
        grid_template_rows: rows,
        grid_template_columns: vec![fr(1.0)],
        size: Size { width: percent(1.0), height: percent(1.0) },
        ..Style::default()
    })
    .name("app")
    .child(
        Node {
            style: Style {
                position: Position::Absolute,
                inset: Rect::length(0.0),
                ..Style::default()
            },
            ..Node::default()
        }
        .name("ground")
        .look(Look::default())
        .with(Box::new(move |canvas, rect| {
            paint_ground(canvas, rect, &painted);
            if let Some(night) = &night {
                night.paint(canvas, rect);
            }
        })),
    )
    .child(screen);
    if let Some(bar) = bar {
        root = root.child(bar);
    }
    root
}

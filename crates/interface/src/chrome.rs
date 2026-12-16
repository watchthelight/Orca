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

use crate::dial::sun_shape;
use crate::sky::Painted;
use crate::strings;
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
    const SMALL: f32 = 0.7;
    let (rays, moon) = sun_shape(elevation);
    let (rays, moon) = (rays as f32, moon as f32);
    canvas.save();
    canvas.translate(middle);
    canvas.scale((SMALL, SMALL));
    let mut paint = sk::Paint::new(colour, None);
    paint.set_anti_alias(true);
    // The crescent: the disc with a bite out of it, always there.
    let disc = sk::Path::circle((0.0, 0.0), 6.5, None);
    let bite = sk::Path::circle((4.0, -3.5), 6.0, None);
    if let Some(crescent) = disc.op(&bite, sk::PathOp::Difference) {
        canvas.draw_path(&crescent, &paint);
    }
    // The rest of the disc over it, fading as the sun goes under.
    let mut full = paint.clone();
    full.set_alpha_f(colour.a * (1.0 - moon));
    canvas.draw_circle((0.0, 0.0), 6.5, &full);
    if rays > 0.0 {
        let mut ray = paint.clone();
        ray.set_alpha_f(colour.a * rays);
        ray.set_style(sk::PaintStyle::Stroke);
        ray.set_stroke_width(1.75);
        ray.set_stroke_cap(sk::PaintCap::Round);
        let grow = 0.82 + 0.18 * rays;
        canvas.save();
        canvas.scale((grow, grow));
        for step in 0..8 {
            canvas.save();
            canvas.rotate(step as f32 * 45.0, None);
            canvas.draw_line((0.0, -9.5), (0.0, -12.0), &ray);
            canvas.restore();
        }
        canvas.restore();
    }
    canvas.restore();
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
fn sun_layer(canvas: &sk::Canvas, rect: sk::Rect, elevation: f64, colour: sk::Color4f) {
    let scale = canvas.local_to_device_as_3x3().scale_x();
    let size = (rect.width() * scale).round() as i32;
    let info = sk::ImageInfo::new_n32_premul((size, size), None);
    let layer = match canvas.direct_context() {
        Some(mut card) => sk::gpu::surfaces::render_target(
            &mut card,
            sk::gpu::Budgeted::Yes,
            &info,
            1,
            sk::gpu::SurfaceOrigin::TopLeft,
            Some(&orca_ui::text::surface_props()),
            false,
            None,
        ),
        None => canvas.new_surface(&info, Some(&orca_ui::text::surface_props())),
    };
    let Some(mut layer) = layer else {
        paint_resting_sun(canvas, rect.center(), elevation, colour);
        return;
    };
    layer.canvas().scale((scale, scale));
    paint_resting_sun(
        layer.canvas(),
        sk::Point::new(rect.width() / 2.0, rect.height() / 2.0),
        elevation,
        colour,
    );
    let image = layer.image_snapshot();
    canvas.save();
    canvas.translate(rect.tl());
    canvas.scale((1.0 / scale, 1.0 / scale));
    canvas.draw_image(&image, (0.0, 0.0), None);
    canvas.restore();
}

/// The title bar. Its free space moves the window and a double click there maximizes it.
pub fn title_bar(ui: &mut Ui, elevation: f64, before: Vec<Node>) -> Node {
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
    let dial = ui.state(keys::SUNDIAL);
    let pointed = ui.frame.hovered == Some(keys::SUNDIAL);
    let sun_ink = if pointed { theme.fg } else { theme.fg_soft };
    let rest = sk::Color4f::new(0.0, 0.0, 0.0, 0.0);
    let sun = Node::drawing(
        32.0,
        32.0,
        Box::new(move |canvas, rect| sun_layer(canvas, rect, elevation, sun_ink)),
    )
    .name("sundial")
    .key(keys::SUNDIAL)
    .access(accesskit::Role::Button, strings::chrome::DIAL)
    .look(Look {
        ground: Some(solid(mix(mix(rest, theme.wash, dial.hover), theme.wash_strong, dial.press))),
        corners: Corners::orca(radius::ROW),
        outline: ui.focus_ring(dial),
        ..Look::default()
    });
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
        .with(Box::new(move |canvas, rect| paint_ground(canvas, rect, &painted))),
    )
    .child(screen);
    if let Some(bar) = bar {
        root = root.child(bar);
    }
    root
}

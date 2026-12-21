// <wtl> project: orca | file: crates/interface/src/sundial.rs | author: watchthelight </wtl>
//! The sun dial's panel (chrome/Sundial.svelte): the button of the title bar that grows into a
//! square with a ring of the sky's colours through the day, the hours, the time and its name,
//! and the sun on the ring. The button and the panel are one thing: a number `p` from 0 (the
//! button) to 1 (the panel) runs on a spring, and the plate's size and corner, the face on it
//! and the sun's place are all read from it. The arithmetic of the day is in [`crate::dial`].

use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, Shadow, solid};

use crate::controls::{Ui, mix};
use crate::dial::{Day, Phase, angle_of, phase_of, ring_colours, spring_step, sun_shape};
use crate::motion::{SPRING_SMOOTH, SPRING_SNAPPY};
use crate::sky::{Rgb, mix_colour};
use crate::theme::{Theme, radius, space, text};
use crate::widgets::{Button, Kind, button as widget};

/// The panel's side, the button's, the ring's inset, the ring's own radius for the sun.
pub const SIZE: f32 = 280.0;
pub const BUTTON: f32 = 32.0;
const RING_INSET: f32 = 26.0;
const RING_SUN: f64 = 106.0;
const MIDDLE: f64 = SIZE as f64 / 2.0;
/// The sun's size on the button, as a share of its size on the ring.
pub const SMALL: f32 = 0.7;
/// The width of the ring's band, in pixels.
const RING_BAND: f32 = 16.0;
/// Colours painted between two of the ring's colours, so that the mix is Oklab's.
const RING_BETWEEN: usize = 8;

/// What the panel is made from: how far it is open, the day, the time on the ring and what
/// the sky is doing.
#[derive(Clone, Debug)]
pub struct DialView {
    /// How far the button has grown into the panel, 0 to 1.
    pub p: f32,
    /// Whether it is open, or going to be.
    pub open: bool,
    pub day: Day,
    /// The time of day the sun stands at, in minutes.
    pub minutes: f64,
    /// A cover is the light behind the window: the sun and ring stand back.
    pub covered: bool,
    /// The words under the time: the kind of light.
    pub light: String,
    /// Whether a pointer is over the dial.
    pub hovered: bool,
    /// The switch between the sky and the cover, named by what a press does next: there only
    /// while a cover could light the window.
    pub toggle: Option<&'static str>,
    /// The sun's way back, once it was moved off the sky the window would show.
    pub back: Option<&'static str>,
}

/// The words the panel names the light with (strings/sky.ts).
pub mod words {
    pub const COVERED: &str = "Behind the cover";
    pub const REST: &str = "Sunrise";
    pub const CLOSE: &str = "Close";
    pub const SHOW: &str = "Show the sky";
    pub const HIDE: &str = "Hide the sky";
    pub const FOLLOW: &str = "Follow the sun";
    pub const BACK_TO_SUNRISE: &str = "Back to Sunrise";
    pub fn phase(phase: super::Phase) -> &'static str {
        match phase {
            super::Phase::Day => "Day",
            super::Phase::Golden => "Golden hour",
            super::Phase::Dawn => "Dawn",
            super::Phase::Dusk => "Dusk",
            super::Phase::Twilight => "Twilight",
            super::Phase::Night => "Night",
        }
    }
}

impl DialView {
    /// The panel open and at rest, on the sun's own place on the even day that the light Orca
    /// starts with is keyed to.
    pub fn at_rest(day: Day) -> Self {
        let minutes = day.still;
        Self {
            p: 1.0,
            open: true,
            light: words::REST.into(),
            day,
            minutes,
            covered: false,
            hovered: false,
            toggle: None,
            back: None,
        }
    }

    /// The kind of light at the time on the ring.
    pub fn named(&self) -> &'static str {
        words::phase(phase_of(&self.day, self.minutes))
    }
}

/// The clock at a time of day, as `Intl.DateTimeFormat` gives it in English with two digits
/// for the hour and the minute: `06:37 AM`.
pub fn clock(minutes: f64) -> String {
    let whole = (crate::dial::wrap_minutes(minutes).round() as u32) % 1440;
    let (hour, minute) = (whole / 60, whole % 60);
    let twelve = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{twelve:02}:{minute:02} {}", if hour < 12 { "AM" } else { "PM" })
}

/// The spring the open amount runs on: it turns round from where it is, with the speed it has.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opening {
    at: f64,
    pace: f64,
}

impl Opening {
    /// Moves on by `dt` seconds toward open or closed, as the script's frame does
    /// (`Sundial.svelte`, `step`): the smooth spring going out, the snappy one coming back.
    /// Gives how far open it is and whether it is still going.
    pub fn step(&mut self, open: bool, dt: f64) -> (f32, bool) {
        let target = if open { 1.0 } else { 0.0 };
        let mut busy = false;
        if self.at != target || self.pace != 0.0 {
            let spring = if open { SPRING_SMOOTH } else { SPRING_SNAPPY };
            (self.at, self.pace) = spring_step(spring.response, self.at, self.pace, target, dt);
            if (self.at - target).abs() < 0.0005 && self.pace.abs() < 0.01 {
                self.at = target;
                self.pace = 0.0;
            } else {
                busy = true;
            }
        }
        (self.at.clamp(0.0, 1.0) as f32, busy)
    }

    /// At its end at once, as with less motion asked for: open or closed, with no speed.
    pub fn jump(&mut self, open: bool) -> f32 {
        self.at = if open { 1.0 } else { 0.0 };
        self.pace = 0.0;
        self.at as f32
    }

    /// How far open the panel is `ms` after it was told to open or close from its other end,
    /// stepped at 60 frames a second as the browser runs it, the first frame one 60th.
    pub fn after(open: bool, ms: f64) -> f32 {
        let mut here = Self { at: if open { 0.0 } else { 1.0 }, pace: 0.0 };
        let mut p = here.at as f32;
        let mut left = ms / 1000.0;
        while left > 0.0 {
            let dt = left.min(1.0 / 60.0);
            p = here.step(open, dt).0;
            left -= dt;
        }
        p
    }
}

/// Where the sun stands on the panel's own square (`Sundial.svelte`, `place`): from the
/// button's centre it settles onto the ring over the first 60 percent of the opening.
pub fn sun_place(minutes: f64, p: f32) -> (f32, f32, f32) {
    let p = f64::from(p);
    let size = f64::from(SIZE);
    let scale = f64::from(BUTTON) / size + (1.0 - f64::from(BUTTON) / size) * p;
    let angle = angle_of(minutes).to_radians();
    let on_ring = (
        size + (MIDDLE + RING_SUN * angle.sin() - size) * scale,
        (MIDDLE - RING_SUN * angle.cos()) * scale,
    );
    let t = (p / 0.6).min(1.0);
    let lock = t * t * (3.0 - 2.0 * t);
    let rest = (size - f64::from(BUTTON) / 2.0, f64::from(BUTTON) / 2.0);
    (
        (rest.0 + (on_ring.0 - rest.0) * lock) as f32,
        (rest.1 + (on_ring.1 - rest.1) * lock) as f32,
        (f64::from(SMALL) + (1.0 - f64::from(SMALL)) * p) as f32,
    )
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn rgb(c: Rgb) -> sk::Color4f {
    sk::Color4f::new(f32::from(c[0]) / 255.0, f32::from(c[1]) / 255.0, f32::from(c[2]) / 255.0, 1.0)
}

// A day's ring never changes during a drag. Keep one shader on the UI thread,
// in dial coordinates so it also works at another scale or window position.
fn ring_shader(day: &Day) -> Option<sk::Shader> {
    thread_local! {
        static LAST: std::cell::RefCell<Option<(Day, sk::Shader)>> = const { std::cell::RefCell::new(None) };
    }
    LAST.with_borrow_mut(|last| {
        if let Some((saved, shader)) = last
            && saved == day
        {
            return Some(shader.clone());
        }
        let shader = make_ring(&ring_colours(day))?;
        *last = Some((day.clone(), shader.clone()));
        Some(shader)
    })
}

fn make_ring(colours: &[Rgb]) -> Option<sk::Shader> {
    // Round the two steep changes around sunrise and sunset. The last stop
    // repeats the first, so the same filter crosses midnight without a seam.
    let n = colours.len() - 1;
    let colours: Vec<_> = (0..=n)
        .map(|i| {
            let neighbours = mix_colour(colours[(i + n - 1) % n], colours[(i + 1) % n], 0.5);
            mix_colour(colours[i], neighbours, 0.25)
        })
        .collect();
    let steps = (colours.len() - 1) * RING_BETWEEN;
    let mut stops: Vec<sk::Color4f> = Vec::with_capacity(steps + 1);
    let mut places: Vec<f32> = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let at = (step / RING_BETWEEN).min(colours.len() - 2);
        let part = step as f64 / RING_BETWEEN as f64 - at as f64;
        stops.push(rgb(mix_colour(colours[at], colours[at + 1], part)));
        places.push(step as f32 / steps as f32);
    }
    let gradient = sk::gradient::Gradient::new(
        sk::gradient::Colors::new(&stops, Some(&places), sk::TileMode::Clamp, None),
        sk::gradient::Interpolation::default(),
    );
    sk::gradient::shaders::sweep_gradient((0.0, 0.0), (0.0, 360.0), &gradient, None)
}

fn paint_ring(canvas: &sk::Canvas, rect: sk::Rect, shader: &sk::Shader) {
    let middle = sk::Point::new(0.0, 0.0);
    let outer = rect.width() / 2.0;
    let mut ring = sk::PathBuilder::new();
    ring.add_circle(middle, outer, None);
    ring.add_circle(middle, outer - RING_BAND, None);
    ring.set_fill_type(sk::PathFillType::EvenOdd);
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    paint.set_shader(shader.clone());
    orca_ui::layer::coverage(canvas, rect, |canvas| {
        canvas.save();
        // A conic gradient on a canvas starts at three o'clock; the ring starts at the top.
        canvas.translate(rect.center());
        canvas.rotate(-90.0, None);
        canvas.draw_path(&ring.detach(), &paint);
        canvas.restore();
    });
}

fn stroke(colour: sk::Color4f, width: f32) -> sk::Paint {
    let mut paint = sk::Paint::new(colour, None);
    paint.set_anti_alias(true);
    paint.set_style(sk::PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint.set_stroke_cap(sk::PaintCap::Round);
    paint
}

/// Keep the horizon on the band so it never cuts across the clock or its buttons.
fn paint_marks(canvas: &sk::Canvas, rect: sk::Rect, day: &Day, theme: Theme) {
    canvas.save();
    canvas.translate((rect.left, rect.top));
    let point = |angle: f64, radius: f64| {
        let (sin, cos) = angle.to_radians().sin_cos();
        ((MIDDLE + radius * sin) as f32, (MIDDLE - radius * cos) as f32)
    };
    let rule = stroke(theme.rule, 1.0);
    canvas.draw_circle((MIDDLE as f32, MIDDLE as f32), 114.0, &rule);
    canvas.draw_circle((MIDDLE as f32, MIDDLE as f32), 98.0, &rule);
    let major = stroke(theme.fg_soft, 1.5);
    for hour in 0..24 {
        let quarter = hour % 6 == 0;
        let angle = f64::from(hour) * 15.0;
        canvas.draw_line(
            point(angle, if quarter { 80.0 } else { 83.0 }),
            point(angle, 87.0),
            if quarter { &major } else { &rule },
        );
    }
    if day.real() {
        let marker = stroke(theme.fg, 1.5);
        for minutes in [day.rise, day.set].into_iter().flatten() {
            let angle = angle_of(minutes);
            canvas.draw_line(point(angle, 101.0), point(angle, 111.0), &marker);
        }
    }
    canvas.restore();
}

/// The sun drawn about `middle` at `k` times its size on the ring: the crescent that is always
/// there, the rest of the disc fading over it as the sun goes under, and the rays coming out
/// as it rises. `halo` is a little of the panel's ground round it so the rays stand clear of
/// the ring.
pub fn paint_sun(
    canvas: &sk::Canvas,
    middle: sk::Point,
    k: f32,
    elevation: f64,
    colour: sk::Color4f,
    halo: Option<sk::Color4f>,
) {
    let (rays, moon) = sun_shape(elevation);
    let (rays, moon) = (rays as f32, moon as f32);
    canvas.save();
    canvas.translate(middle);
    canvas.scale((k, k));
    if let Some(halo) = halo {
        let mut paint = sk::Paint::new(halo, None);
        paint.set_anti_alias(true);
        canvas.draw_circle((0.0, 0.0), 10.0, &paint);
    }
    let mut paint = sk::Paint::new(colour, None);
    paint.set_anti_alias(true);
    let disc = sk::Path::circle((0.0, 0.0), 6.5, None);
    let bite = sk::Path::circle((4.0, -3.5), 6.0, None);
    if let Some(crescent) = disc.op(&bite, sk::PathOp::Difference) {
        canvas.draw_path(&crescent, &paint);
    }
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

/// The clock, the kind of light, and the buttons under it: the sky's switch and the sun's way
/// back. Both are lower than a button elsewhere, so that two of them fit inside the ring.
fn read_rows(ui: &mut Ui, view: &DialView) -> Vec<Node> {
    let theme = ui.theme;
    let mut rows = vec![
        text_node(ui, &clock(view.minutes), &text::HEADING.tabular(), theme.fg),
        text_node(ui, &view.light, &text::META, theme.fg_soft),
    ];
    let small = orca_ui::text::Style::new(orca_ui::text::Face::Sans, 600.0, 12.0, 16.0);
    let mut put = |ui: &mut Ui, words: &'static str, name, key, kind, style, margin| {
        let mut b = Button::new(key, name, kind, words);
        b.height = 28.0;
        b.pad = Some(space::S3);
        b.style = style;
        let mut node = widget(ui, b);
        node.style.margin = Rect { top: length(margin), ..Rect::zero() };
        rows.push(node);
    };
    if let Some(words) = view.toggle {
        put(ui, words, "dial-toggle", keys::TOGGLE, Kind::Line, small, space::S1);
    }
    if let Some(words) = view.back {
        let margin = if view.toggle.is_some() { 2.0 } else { space::S1 };
        let kind = if view.toggle.is_none() { Kind::Line } else { Kind::Quiet };
        put(ui, words, "dial-back", keys::BACK, kind, text::META, margin);
    }
    rows
}

/// The keys of the panel's buttons.
pub mod keys {
    use orca_ui::anim::{Key, key};
    pub const TOGGLE: Key = key("dial.toggle");
    pub const BACK: Key = key("dial.back");
    /// The sun, a handle to take it by (`onpointerdown` of the sun), and the face, whose ring
    /// a press sends the sun to (`pressRing`).
    pub const SUN: Key = key("dial.sun");
    pub const RING: Key = key("dial.ring");
}

fn text_node(ui: &Ui, words: &str, style: &orca_ui::text::Style, colour: sk::Color4f) -> Node {
    Node::text(ui.fonts.shape(words, style), style.line, colour)
}

fn absolute(inset: Rect<LengthPercentageAuto>, size: Size<Dimension>) -> Style {
    Style { position: Position::Absolute, inset, size, ..Style::default() }
}

fn fill() -> Rect<LengthPercentageAuto> {
    Rect { left: length(0.0), right: length(0.0), top: length(0.0), bottom: length(0.0) }
}

/// The panel, hung from the corner of the button: the plate, the face on it and the sun.
pub fn panel(ui: &mut Ui, view: &DialView) -> Node {
    panel_at(ui, view, if view.covered { 0.45 } else { 1.0 })
}

fn panel_at(ui: &mut Ui, view: &DialView, standing: f32) -> Node {
    let theme = ui.theme;
    let p = view.p;
    let grown = BUTTON / SIZE + (1.0 - BUTTON / SIZE) * p;
    let side = Size { width: length(SIZE), height: length(SIZE) };
    // The plate: the panel's ground at the button's size, grown from the corner. Its corner is
    // kept at a design radius while it grows: 8 pixels as the button, 12 as the panel.
    let r = (8.0 + 4.0 * p) / grown;
    let plate = Node::new(absolute(fill(), side)).name("dial-plate").look(Look {
        ground: Some(solid(theme.panel)),
        border: Some((1.0, theme.rule_soft)),
        backdrop: theme.panel_blur(),
        corners: Corners::orca(r),
        shadow: Some(Shadow { x: 0.0, y: 14.0, blur: 36.0, colour: theme.shadow }),
        opacity: clamp01(p * 5.0),
        scale: grown,
        pivot: (1.0, 0.0),
        ..Look::default()
    });
    let shader = ring_shader(&view.day);
    let ring = Node::drawing(
        SIZE - 2.0 * RING_INSET,
        SIZE - 2.0 * RING_INSET,
        Box::new(move |canvas, rect| {
            if let Some(shader) = &shader {
                paint_ring(canvas, rect, shader);
            }
        }),
    )
    .look(Look { opacity: standing, ..Look::default() });
    let mut ring = ring;
    ring.style.position = Position::Absolute;
    ring.style.inset =
        Rect { left: length(RING_INSET), top: length(RING_INSET), right: auto(), bottom: auto() };
    let day = view.day.clone();
    let marks_theme = theme;
    let marks = Node::new(absolute(fill(), side)).with(Box::new(move |canvas, rect| {
        paint_marks(canvas, rect, &day, marks_theme);
    }));
    let read = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { left: length(0.0), right: length(0.0), top: length(84.0), bottom: auto() },
        display: Display::Grid,
        justify_items: AlignItems::CENTER,
        gap: Size { width: zero(), height: length(2.0) },
        ..Style::default()
    })
    .name("dial-read")
    .children(read_rows(ui, view));
    // The face grows with the plate, as if printed on it, and comes up once the plate is large
    // enough to read it on.
    let mut face = Node::new(absolute(fill(), side))
        .name("dial-face")
        .look(Look {
            opacity: clamp01((p - 0.3) * 2.0),
            scale: grown,
            pivot: (1.0, 0.0),
            layer: true,
            ..Look::default()
        })
        .children([ring, marks, read]);
    // Behind a cover the sun is not to be taken and the ring takes no press.
    if !view.covered {
        face = face.key(keys::RING).carry();
    }
    // The sun: one for the button's and the ring's, put where script puts it.
    let (x, y, k) = sun_place(view.minutes, p);
    let elevation = view.day.elevation_at(view.minutes);
    let lit = view.open || view.hovered;
    let ink = if lit { theme.fg } else { mix(theme.fg_soft, theme.fg, p) };
    let ink = sk::Color4f::new(ink.r, ink.g, ink.b, ink.a * standing);
    let halo = {
        let cover = ((p - 0.5) * 2.0).clamp(0.0, 0.9);
        sk::Color4f::new(theme.panel.r, theme.panel.g, theme.panel.b, theme.panel.a * cover)
    };
    // The sun's own box, 44 pixels as drawn at its size: the handle a press takes it by.
    let reach = 44.0 * k;
    let mut sun = Node::new(Style {
        position: Position::Absolute,
        inset: Rect {
            left: length(x - reach / 2.0),
            top: length(y - reach / 2.0),
            right: auto(),
            bottom: auto(),
        },
        size: Size { width: length(reach), height: length(reach) },
        ..Style::default()
    })
    .name("dial-sun")
    .with(Box::new(move |canvas, rect| {
        let middle = rect.center();
        let around = sk::Rect::from_xywh(middle.x - 22.0, middle.y - 22.0, 44.0, 44.0);
        orca_ui::layer::coverage(canvas, around, |canvas| {
            paint_sun(canvas, middle, k, elevation, ink, Some(halo));
        });
    }));
    if !view.covered {
        // A slider of the day (`role="slider"`, `aria-valuetext`).
        sun = sun
            .key(keys::SUN)
            .carry()
            .tabbable()
            .access(accesskit::Role::Slider, "Time of day")
            .value_text(format!("{}, {}", clock(view.minutes), view.light));
        // `.sundial__sun:focus-visible`: the ring sits 4 pixels inside the round box.
        sun.item.look.corners = orca_ui::tree::Corners::Round(22.0 * k);
        let sun_state = ui.state(keys::SUN);
        sun.item.look.outline = ui.focus_ring(sun_state).map(|(w, _, c)| (w, -4.0, c));
    }
    let mut panel = Node::new(Style {
        position: Position::Absolute,
        inset: Rect { top: length(0.0), right: length(0.0), left: auto(), bottom: auto() },
        size: side,
        ..Style::default()
    })
    .name("dial-panel")
    .children([plate, face, sun]);
    // The panel takes nothing while it is shut or on its way shut (`inert={!open}`).
    panel.item.inert = !view.open;
    // Open, the panel is in the top layer, so a press on its plate is not a press on bare
    // ground ([`orca_ui::window::Event::Away`] closes it, as a press away shuts a popover).
    if view.open {
        panel = panel.top();
    }
    panel
}

/// The button, at the corner of the panel: closed, the small square with the sun in it; open,
/// the corner that closes the panel, its mark coming in as the sun leaves.
pub fn button(
    ui: &mut Ui,
    view: Option<&DialView>,
    key: orca_ui::anim::Key,
    rest_sun: Node,
) -> Node {
    let dial = ui.state(key);
    let theme = ui.theme;
    let clear = sk::Color4f::new(0.0, 0.0, 0.0, 0.0);
    let p = view.map_or(0.0, |v| v.p);
    // The corner the button shares with the plate has the plate's own curve at every moment of
    // the way; the two on the plate's straight edges lose their rounding as it opens.
    let r = radius::ROW;
    let edge = r * (1.0 - p);
    let shared = 8.0 + 4.0 * p;
    let mut node = if p > 0.0 {
        let mut icon = Node::icon(Icon::X, 18.0, mix(theme.fg_soft, theme.fg, dial.hover));
        icon.item.look.opacity = clamp01((p - 0.6) * 2.5);
        let mut node = Node::new(Style {
            display: Display::Grid,
            align_items: AlignItems::CENTER,
            justify_items: AlignItems::CENTER,
            size: Size { width: length(BUTTON), height: length(BUTTON) },
            ..Style::default()
        })
        .child(icon);
        if view.is_some_and(|v| v.open) {
            node = node.access(accesskit::Role::Button, words::CLOSE);
        }
        node
    } else {
        rest_sun
    };
    node = node
        .name("sundial")
        .title(if view.is_some_and(|v| v.open) {
            words::CLOSE
        } else {
            crate::strings::chrome::DIAL
        })
        .key(key)
        .expanded(view.is_some_and(|v| v.open));
    node.item.look = Look {
        ground: Some(solid(mix(mix(clear, theme.wash, dial.hover), theme.wash_strong, dial.press))),
        corners: Corners::Orca([edge, shared, edge, r]),
        outline: ui.focus_ring(dial),
        ..Look::default()
    };
    node
}

/// Opening times in ms covering the slow frames seen in examples/dial_frames
/// as the shadow, blur, ring, text and sun appear, plus the settled panel.
/// Use the real window geometry so the scaled clips match a visible frame.
pub fn rehearsal(ui: &mut Ui, day: Day, elevation: f64) -> Vec<Node> {
    let mut view = DialView::at_rest(day);
    let ground = crate::sky::painted(&crate::sky::sky_at(elevation), None);
    [6, 8, 17, 25, 42, 58, 67, 75, 92, 133, 142, 225, 258, 750]
        .into_iter()
        .map(|ms| {
            view.p = Opening::after(true, f64::from(ms));
            let bar = crate::chrome::title_bar_with(ui, elevation, Vec::new(), Some(&view), 0.0);
            crate::chrome::window(ground.clone(), Node::default(), Some(bar))
        })
        .collect()
}

/// The GPU sees three different draws on the way into night. Compiling
/// SkSL alone leaves pipeline creation and texture uploads for the first drag.
pub fn night_rehearsal(ui: &mut Ui, day: Day) -> Vec<Node> {
    // Dark acrylic, then the star mesh alone, then the Milky Way beneath it.
    [-8.0, -17.0, -22.0]
        .into_iter()
        .map(|elevation| night_frame(ui, day.clone(), elevation))
        .collect()
}

/// Paint a complete dial over the simulated sky at this elevation.
pub fn night_frame(ui: &mut Ui, day: Day, elevation: f64) -> Node {
    night_panel(ui, DialView::at_rest(day), elevation)
}

/// The dark plate shrinks over the stars, then the closed button replaces it.
pub fn night_dismissal(ui: &mut Ui, day: Day) -> Vec<Node> {
    // dial_frames --prepare --dismiss at 300 and 360 Hz found separate
    // first-use costs at 25 and 27 ms, then again at 80 and 100 ms.
    [12.0, 25.0, 27.0, 33.0, 58.0, 80.0, 100.0, 400.0]
        .into_iter()
        .map(|ms| {
            let mut view = DialView::at_rest(day.clone());
            view.open = false;
            view.p = Opening::after(false, ms);
            night_panel(ui, view, -22.0)
        })
        .collect()
}

fn night_panel(ui: &mut Ui, mut view: DialView, elevation: f64) -> Node {
    use crate::nightsky::{self, Night};
    use crate::sky::{painted, sky_at};
    let saved = ui.theme;
    view.minutes = 0.0;
    view.light = words::phase(Phase::Night).into();
    view.back = Some(words::BACK_TO_SUNRISE);
    let sky = sky_at(elevation);
    ui.theme = Theme::of(&sky);
    let fg = ui.theme.fg;
    let night = move |canvas: &sk::Canvas, rect| {
        if sky.stars == 0.0 {
            return;
        }
        let sky = match nightsky::shared_maps(nightsky::default_sky_dir()) {
            Ok(maps) => Night::at(
                maps,
                nightsky::REFERENCE_DAY,
                nightsky::REFERENCE_PLACE,
                sky.stars,
                elevation,
            ),
            Err(_) => Night::seeded(sky.stars, fg),
        };
        sky.paint(canvas, rect);
    };
    let bar = crate::chrome::title_bar_with(ui, elevation, Vec::new(), Some(&view), 0.0);
    ui.theme = saved;
    crate::chrome::window_with_night(painted(&sky, None), Node::default(), Some(bar), night)
}

/// The sun dial's place in the title bar: the button alone while it is closed, and the panel
/// hung from the button's corner, under it, while it is open or on its way.
pub fn slot(ui: &mut Ui, view: Option<&DialView>, rest_sun: Node, standing: f32) -> Node {
    let open_view = view.filter(|v| v.p > 0.0);
    let button = button(ui, open_view, crate::chrome::keys::SUNDIAL, rest_sun);
    match open_view {
        Some(view) => Node::new(Style {
            position: Position::Relative,
            flex_shrink: 0.0,
            size: Size { width: length(BUTTON), height: length(BUTTON) },
            ..Style::default()
        })
        .name("sundial-slot")
        .children([panel_at(ui, view, standing), if view.open { button.top() } else { button }]),
        None => button,
    }
}

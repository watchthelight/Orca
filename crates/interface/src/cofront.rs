// <wtl> project: orca | file: crates/interface/src/cofront.rs | author: watchthelight </wtl>
//! The merged picture of the members who are fronting together
//! (docs/decisions/0027-liminal-profile-sync.md, "Co-fronting picture").
//!
//! Two or more members fronting make one round picture, cut into slices. Geometry, in the
//! picture's own pixels with y down and angles in degrees clockwise from east (so 90 is down):
//!
//! - 1: no cut; the one picture fills the circle.
//! - 2: one diagonal cut from the top left to the bottom right (the ray at 45 and the ray at
//!   225). Slice 0 is the half above and right of it (225 to 405), slice 1 the half below and
//!   left (45 to 225).
//! - 3: a Y. Three rays from the centre at 210, 330 and 90 (the stem points down) and three
//!   wedges of 120 degrees: slice 0 on top (210 to 330), slice 1 lower right (330 to 450),
//!   slice 2 lower left (90 to 210).
//! - 4: an X. Rays at 225, 315, 45 and 135 and four wedges of 90 degrees, clockwise from the
//!   top: slice 0 top (225 to 315), 1 right (315 to 405), 2 bottom (45 to 135), 3 left (135
//!   to 225).
//! - 5 or more: the first four as the X, and a badge reading "+N" (N the ones beyond four) on
//!   the rim at the lower right, where the right and bottom slices meet.
//!
//! There is no face detection. Each member's picture is cut to its middle square, scaled to
//! cover the slice's bounding area, and put with its centre on the slice's centroid, so that
//! the middle of the picture, where a face usually is, sits in the middle of its slice.
//! Between slices run thin seams in the one dark colour the theme has (`theme::DARK`), 1.5
//! pixels at one device pixel to the CSS pixel and more as the screen's scale rises. The
//! whole is cut to the circle the avatars are drawn in; outside it is transparent. A member
//! without a picture has the app's own avatar for the slice: the initial on the soft colour
//! of their hue.
//!
//! The slices follow the order they are given in, which is Liminal's order of the front, so
//! that they do not move about.

use orca_ui::sk;
use orca_ui::text::{Face, Fonts, Style as TextStyle};

use crate::theme::{DARK, PALE};

/// A seam's width at one device pixel to the CSS pixel.
pub const SEAM_1X: f32 = 1.5;
/// How many slices there can be; members beyond them are a "+N".
pub const SLICES: usize = 4;
/// The side of the picture that is sent, in pixels (what every picture of Orca is).
pub const SENT_SIZE: u32 = 96;
/// The scale the sent picture is made at: it is shown at about 48 CSS pixels, so its pixels
/// are two to the CSS pixel, and its seams are `seam_width(SENT_SCALE)` wide.
pub const SENT_SCALE: f32 = 2.0;

/// A seam's width in device pixels at this scale (device pixels to a CSS pixel).
pub fn seam_width(scale: f32) -> f32 {
    SEAM_1X * scale.max(1.0)
}

/// A picture as pixels: RGBA, straight (not premultiplied) alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}

/// One member's slice: the picture when there is one, else the initial of the name on the
/// colour of the hue.
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub name: String,
    /// The hue of the member's avatar, in degrees, for the soft colour of the initial.
    pub hue: f64,
    pub picture: Option<Picture>,
}

/// The merged picture: `size` by `size` RGBA pixels, straight alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composed {
    pub size: u32,
    pub rgba: Vec<u8>,
}

/// The angles a slice covers, clockwise from east: from `from` up to `to` (more than `from`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wedge {
    pub from: f32,
    pub to: f32,
}

impl Wedge {
    /// Whether the direction `angle` (degrees, any value) is inside the wedge.
    pub fn holds(&self, angle: f32) -> bool {
        (angle - self.from).rem_euclid(360.0) < self.to - self.from
    }
}

/// How `count` members are cut: the wedges, in the order of the members, and the angles of
/// the rays the seams run along.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub wedges: Vec<Wedge>,
    pub rays: Vec<f32>,
}

/// The cut for `count` members (five or more are cut as four).
pub fn cut(count: usize) -> Cut {
    let wedge = |from, to| Wedge { from, to };
    match count {
        0 | 1 => Cut { wedges: vec![wedge(0.0, 360.0)], rays: Vec::new() },
        2 => Cut { wedges: vec![wedge(225.0, 405.0), wedge(45.0, 225.0)], rays: vec![45.0, 225.0] },
        3 => Cut {
            wedges: vec![wedge(210.0, 330.0), wedge(330.0, 450.0), wedge(90.0, 210.0)],
            rays: vec![210.0, 330.0, 90.0],
        },
        _ => Cut {
            wedges: vec![
                wedge(225.0, 315.0),
                wedge(315.0, 405.0),
                wedge(45.0, 135.0),
                wedge(135.0, 225.0),
            ],
            rays: vec![225.0, 315.0, 45.0, 135.0],
        },
    }
}

/// What the badge says for `count` members: "+N" for the ones past the fourth.
pub fn badge_text(count: usize) -> Option<String> {
    (count > SLICES).then(|| format!("+{}", count - SLICES))
}

/// The direction of an angle in degrees, clockwise from east, y down.
fn direction(angle: f32) -> (f32, f32) {
    let radians = angle.to_radians();
    (radians.cos(), radians.sin())
}

/// A slice's area in the picture: its bounding box and its centroid, in pixels, counted from
/// the pixels whose centres lie inside the circle and the wedge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub centroid: (f32, f32),
    /// Left, top, right, bottom edges of the pixels counted.
    pub bounds: (f32, f32, f32, f32),
}

/// The area of `wedge` in a circle that fills a `size` square.
pub fn area(wedge: &Wedge, size: u32) -> Option<Area> {
    let r = size as f32 / 2.0;
    let (mut sum, mut count) = ((0.0_f64, 0.0_f64), 0.0_f64);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            if dx * dx + dy * dy > r * r {
                continue;
            }
            if !wedge.holds(dy.atan2(dx).to_degrees()) {
                continue;
            }
            sum.0 += f64::from(x as f32 + 0.5);
            sum.1 += f64::from(y as f32 + 0.5);
            count += 1.0;
            x0 = x0.min(x as f32);
            y0 = y0.min(y as f32);
            x1 = x1.max(x as f32 + 1.0);
            y1 = y1.max(y as f32 + 1.0);
        }
    }
    (count > 0.0).then(|| Area {
        centroid: ((sum.0 / count) as f32, (sum.1 / count) as f32),
        bounds: (x0, y0, x1, y1),
    })
}

/// Where a picture goes in its slice: the middle square of the picture is drawn into a square
/// that is centred on the centroid and large enough to cover the bounding area.
pub fn cover_square(area: &Area) -> sk::Rect {
    let (cx, cy) = area.centroid;
    let (left, top, right, bottom) = area.bounds;
    let half = (cx - left).max(right - cx).max(cy - top).max(bottom - cy);
    sk::Rect::new(cx - half, cy - half, cx + half, cy + half)
}

fn image_of(picture: &Picture) -> Option<sk::Image> {
    if picture.width <= 0 || picture.height <= 0 {
        return None;
    }
    let info = sk::ImageInfo::new(
        (picture.width, picture.height),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Unpremul,
        None,
    );
    sk::images::raster_from_data(
        &info,
        sk::Data::new_copy(&picture.rgba),
        picture.width as usize * 4,
    )
}

fn colour(hex: u32) -> sk::Color {
    sk::Color::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The path of a wedge, reaching far past the circle.
fn wedge_path(wedge: &Wedge, centre: f32, reach: f32) -> sk::Path {
    let mut points = vec![sk::Point::new(centre, centre)];
    let steps = ((wedge.to - wedge.from) / 30.0).ceil().max(1.0) as usize;
    // The points on the far circle are pushed out so that the chords stay outside the picture.
    let far = reach / (15.0_f32.to_radians().cos());
    for step in 0..=steps {
        let angle = wedge.from + (wedge.to - wedge.from) * step as f32 / steps as f32;
        let (dx, dy) = direction(angle);
        points.push(sk::Point::new(centre + dx * far, centre + dy * far));
    }
    sk::Path::polygon(&points, true, None, None)
}

fn draw_picture(canvas: &sk::Canvas, picture: &Picture, into: sk::Rect) {
    let Some(image) = image_of(picture) else { return };
    let side = image.width().min(image.height()) as f32;
    let from = sk::Rect::from_xywh(
        (image.width() as f32 - side) / 2.0,
        (image.height() as f32 - side) / 2.0,
        side,
        side,
    );
    let down = side > into.width();
    let sampling = if down {
        sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest)
    } else {
        sk::SamplingOptions::from(sk::CubicResampler::mitchell())
    };
    let image = if down { image.with_default_mipmaps().unwrap_or(image) } else { image };
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        &image,
        Some((&from, sk::canvas::SrcRectConstraint::Strict)),
        into,
        sampling,
        &paint,
    );
}

/// The app's avatar in a slice: the initial on the soft colour of the hue (widgets.rs).
fn draw_initial(canvas: &sk::Canvas, fonts: &Fonts, slice: &Slice, area: &Area, size: f32) {
    let [r, g, b] = crate::sky::oklch(0.73, 0.045, slice.hue);
    canvas.draw_paint(&sk::Paint::new(sk::Color4f::from(sk::Color::from_rgb(r, g, b)), None));
    let [r, g, b] = crate::sky::oklch(0.3, 0.03, slice.hue);
    let letter = crate::pod::initial(&slice.name);
    let font = (size * 0.34).round().max(8.0);
    let style = TextStyle::new(Face::Sans, 600.0, font, font);
    let shaped = fonts.shape(&letter, &style);
    let (cx, cy) = area.centroid;
    let baseline = shaped.baseline(cy - font / 2.0, font);
    shaped.draw(
        canvas,
        cx - shaped.width / 2.0,
        baseline,
        sk::Color4f::from(sk::Color::from_rgb(r, g, b)),
    );
}

/// Draws the "+N" badge on the rim at the lower right.
fn draw_badge(canvas: &sk::Canvas, fonts: &Fonts, text: &str, size: f32) {
    let r = size / 2.0;
    let (dx, dy) = direction(45.0);
    let (cx, cy) = (r + dx * r * 0.52, r + dy * r * 0.52);
    let radius = r * 0.44;
    let mut paint = sk::Paint::new(sk::Color4f::from(colour(DARK)), None);
    paint.set_anti_alias(true);
    canvas.draw_circle((cx, cy), radius, &paint);
    // The text is as large as fits: at most half the badge high, and inside its width.
    let mut font = (radius * 1.0).round().max(8.0);
    let mut shaped = fonts.shape(text, &TextStyle::new(Face::Sans, 600.0, font, font));
    while shaped.width > radius * 1.5 && font > 6.0 {
        font -= 1.0;
        shaped = fonts.shape(text, &TextStyle::new(Face::Sans, 600.0, font, font));
    }
    let baseline = shaped.baseline(cy - font / 2.0, font);
    shaped.draw(canvas, cx - shaped.width / 2.0, baseline, sk::Color4f::from(colour(PALE)));
}

/// Makes the merged picture of `slices`, in the order given, `size` pixels square, with seams
/// `seam` pixels wide. `None` when there is nothing to draw or no surface to draw on.
pub fn compose(slices: &[Slice], size: u32, seam: f32, fonts: &Fonts) -> Option<Composed> {
    if slices.is_empty() || size == 0 {
        return None;
    }
    let shown = &slices[..slices.len().min(SLICES)];
    let layout = cut(slices.len());
    let mut surface = sk::surfaces::raster_n32_premul((size as i32, size as i32))?;
    let canvas = surface.canvas();
    canvas.clear(sk::Color::TRANSPARENT);
    let side = size as f32;
    let centre = side / 2.0;
    canvas.save();
    canvas.clip_rrect(
        sk::RRect::new_oval(sk::Rect::from_wh(side, side)),
        sk::ClipOp::Intersect,
        true,
    );
    // Dark under the slices, so the soft edges where two meet show the seam's colour and never
    // a gap.
    let mut dark = sk::Paint::new(sk::Color4f::from(colour(DARK)), None);
    dark.set_anti_alias(true);
    canvas.draw_paint(&dark);
    for (slice, wedge) in shown.iter().zip(&layout.wedges) {
        let Some(area) = area(wedge, size) else { continue };
        canvas.save();
        if slices.len() > 1 {
            canvas.clip_path(&wedge_path(wedge, centre, side * 2.0), sk::ClipOp::Intersect, true);
        }
        match &slice.picture {
            Some(picture) => draw_picture(canvas, picture, cover_square(&area)),
            None => draw_initial(canvas, fonts, slice, &area, side),
        }
        canvas.restore();
    }
    if !layout.rays.is_empty() {
        let mut line = sk::Paint::new(sk::Color4f::from(colour(DARK)), None);
        line.set_anti_alias(true);
        line.set_style(sk::PaintStyle::Stroke);
        line.set_stroke_width(seam);
        line.set_stroke_cap(sk::PaintCap::Butt);
        for angle in &layout.rays {
            let (dx, dy) = direction(*angle);
            canvas.draw_line((centre, centre), (centre + dx * side, centre + dy * side), &line);
        }
        line.set_style(sk::PaintStyle::Fill);
        canvas.draw_circle((centre, centre), seam / 2.0, &line);
    }
    if let Some(text) = badge_text(slices.len()) {
        draw_badge(canvas, fonts, &text, side);
    }
    canvas.restore();
    let info = sk::ImageInfo::new(
        (size as i32, size as i32),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Unpremul,
        None,
    );
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    surface
        .read_pixels(&info, &mut rgba, (size * 4) as usize, (0, 0))
        .then_some(Composed { size, rgba })
}

#[cfg(test)]
#[path = "cofront_tests.rs"]
mod tests;

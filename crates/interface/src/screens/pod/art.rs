// <wtl> project: orca | file: crates/interface/src/screens/pod/art.rs | author: watchthelight </wtl>
//! Covers, and the artwork environment behind the window (pod/Backdrop.svelte, lib/art.ts).
//!
//! A cover is anything that draws itself into a square: the laboratory's test covers are
//! vectors, a real one will be the picture the shell fetched. The backdrop is made as the page
//! makes it: the cover is measured on a 24 pixel copy for how far to darken and how far to
//! strengthen it, blurred on a 40 pixel copy, and that copy is drawn larger than the window,
//! smoothed again in proportion to the window, darkened, strengthened and shaded.

use std::rc::Rc;

use orca_ui::shape::{CORNER_K, CORNER_SCALE, Rounded, curvature};
use orca_ui::sk;
use orca_ui::tree::Node;
use orca_ui::tree::taffy::prelude::*;

/// What draws a cover into a square.
type Drawer = Rc<dyn Fn(&sk::Canvas, sk::Rect)>;

/// A picture that draws itself filling a square.
#[derive(Clone)]
pub struct Cover(Drawer);

impl std::fmt::Debug for Cover {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cover")
    }
}

impl Cover {
    pub fn new(draw: impl Fn(&sk::Canvas, sk::Rect) + 'static) -> Self {
        Self(Rc::new(draw))
    }

    /// Draws the cover into a square.
    pub fn draw(&self, canvas: &sk::Canvas, rect: sk::Rect) {
        (self.0)(canvas, rect);
    }
}

/// A box's edges as the browser paints it: on whole pixels.
pub fn snapped(rect: sk::Rect) -> sk::Rect {
    sk::Rect::new(rect.left.round(), rect.top.round(), rect.right.round(), rect.bottom.round())
}

/// Orca's corner of this design radius round a box.
pub fn orca_path(rect: sk::Rect, radius: f32) -> sk::Path {
    Rounded::new(rect, [radius * CORNER_SCALE; 4]).path(curvature(CORNER_K))
}

/// A box of this size that shows a cover inside Orca's corner (`overflow: hidden` on a box
/// with a corner, a picture filling it).
pub fn framed(cover: Cover, radius: f32) -> orca_ui::tree::Drawing {
    Box::new(move |canvas, rect| {
        let rect = snapped(rect);
        canvas.save();
        canvas.clip_path(&orca_path(rect, radius), sk::ClipOp::Intersect, true);
        cover.draw(canvas, rect);
        canvas.restore();
    })
}

/// How far the blurred copy is darkened, so pale text stays readable, and how far its colours
/// are strengthened, with the small blurred copy itself.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub brightness: f32,
    pub saturation: f32,
    soft: sk::Image,
}

/// What the lightest parts of the blurred artwork are darkened to, as relative luminance.
const BACKDROP_LUMINANCE: f32 = 0.08;
/// The share of the picture that counts as its lightest parts.
const LIGHTEST: f32 = 0.04;
/// Luminous's own darkening, which is the least that is applied.
const BASE_BRIGHTNESS: f32 = 0.75;
/// The sides of the small blurred copy, and the blur in its own pixels.
const SOFT_SIDE: i32 = 40;
const SOFT_BLUR: f32 = 4.0;
/// The side of the copy that is measured.
const MEASURE_SIDE: i32 = 24;

fn linear(value: f32) -> f32 {
    let part = value / 255.0;
    if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
}

/// Brightness and saturation from the RGBA pixels of a small copy (lib/art.ts, measure).
pub fn measure(pixels: &[u8]) -> (f32, f32) {
    let mut cells = Vec::new();
    let mut chroma = 0.0;
    for p in pixels.as_chunks::<4>().0 {
        let (r, g, b) = (f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
        cells.push(0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b));
        chroma += (r.max(g).max(b) - r.min(g).min(b)) / 255.0;
    }
    if cells.is_empty() {
        return (BASE_BRIGHTNESS, 1.0);
    }
    cells.sort_by(|a, b| b.total_cmp(a));
    let take = ((cells.len() as f32 * LIGHTEST).round() as usize).max(1);
    let light = cells[..take].iter().sum::<f32>() / take as f32;
    let wanted = if light <= 0.0 { 1.0 } else { (BACKDROP_LUMINANCE / light).powf(1.0 / 2.2) };
    let mean = chroma / cells.len() as f32;
    (BASE_BRIGHTNESS.min(wanted.max(0.3)), (1.2 - 0.7 * mean).clamp(0.85, 1.15))
}

/// Measures and softens a cover for the backdrop (lib/art.ts, readCover and softCopy).
pub fn prepare(cover: &Cover) -> Option<Prepared> {
    let side = MEASURE_SIDE;
    let info =
        sk::ImageInfo::new((side, side), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let mut small =
        sk::surfaces::raster(&sk::ImageInfo::new_n32_premul((side, side), None), None, None)?;
    cover.draw(small.canvas(), sk::Rect::from_wh(side as f32, side as f32));
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    if !small.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)) {
        return None;
    }
    let (brightness, saturation) = measure(&pixels);
    // The cover blurred on a small canvas, drawn with a margin so the blur does not pull the
    // edges toward transparent.
    let mut soft = sk::surfaces::raster(
        &sk::ImageInfo::new_n32_premul((SOFT_SIDE, SOFT_SIDE), None),
        None,
        None,
    )?;
    let margin = SOFT_BLUR * 2.0;
    let canvas = soft.canvas();
    let blur = sk::image_filters::blur((SOFT_BLUR, SOFT_BLUR), sk::TileMode::Decal, None, None);
    let mut paint = sk::Paint::default();
    paint.set_image_filter(blur);
    canvas.save_layer(&sk::canvas::SaveLayerRec::default().paint(&paint));
    let whole = SOFT_SIDE as f32 + 2.0 * margin;
    cover.draw(canvas, sk::Rect::from_xywh(-margin, -margin, whole, whole));
    canvas.restore();
    Some(Prepared { brightness, saturation, soft: soft.image_snapshot() })
}

/// `filter: brightness() saturate()` as one colour matrix, brightness first.
fn tone(brightness: f32, saturation: f32) -> sk::ColorFilter {
    let b = brightness;
    let s = saturation;
    #[rustfmt::skip]
    let matrix = [
        b * (0.213 + 0.787 * s), b * (0.715 - 0.715 * s), b * (0.072 - 0.072 * s), 0.0, 0.0,
        b * (0.213 - 0.213 * s), b * (0.715 + 0.285 * s), b * (0.072 - 0.072 * s), 0.0, 0.0,
        b * (0.213 - 0.213 * s), b * (0.715 - 0.715 * s), b * (0.072 + 0.928 * s), 0.0, 0.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    sk::color_filters::matrix_row_major(&matrix, None)
}

/// Paints the backdrop over a window of this box: the ground, the blurred copy larger than the
/// window and fitted to cover it, and the shade that gives the lower edge more depth.
pub fn paint_backdrop(
    canvas: &sk::Canvas,
    rect: sk::Rect,
    prepared: &Prepared,
    ground: sk::Color4f,
) {
    paint_crossing(canvas, rect, prepared, None, 1.0, ground);
}

/// The backdrop while one cover gives way to the next (pod/Backdrop.svelte): the picture behind
/// stays whole and the one in front fades in over it by `front_alpha`; the shade lies over both.
pub fn paint_crossing(
    canvas: &sk::Canvas,
    rect: sk::Rect,
    front: &Prepared,
    behind: Option<&Prepared>,
    front_alpha: f32,
    ground: sk::Color4f,
) {
    canvas.save();
    canvas.clip_rect(rect, None, false);
    canvas.draw_rect(rect, &sk::Paint::new(ground, None));
    if let Some(behind) = behind {
        paint_picture(canvas, rect, behind);
    }
    if front_alpha >= 1.0 {
        paint_picture(canvas, rect, front);
    } else if front_alpha > 0.0 {
        canvas.save_layer_alpha_f(None, front_alpha);
        paint_picture(canvas, rect, front);
        canvas.restore();
    }
    let colours = [sk::Color4f::new(0.0, 0.0, 0.0, 0.06), sk::Color4f::new(0.0, 0.0, 0.0, 0.22)];
    let gradient = sk::gradient::Gradient::new(
        sk::gradient::Colors::new(&colours, None, sk::TileMode::Clamp, None),
        sk::gradient::Interpolation::default(),
    );
    let mut shade = sk::Paint::default();
    shade.set_shader(sk::gradient::shaders::linear_gradient(
        ((rect.left, rect.top), (rect.left, rect.bottom)),
        &gradient,
        None,
    ));
    canvas.draw_rect(rect, &shade);
    canvas.restore();
}

/// One picture of the backdrop: the blurred copy 124 percent of the window, 12 percent out on
/// every side, fitted to cover its box and blurred again in proportion to the window.
fn paint_picture(canvas: &sk::Canvas, rect: sk::Rect, prepared: &Prepared) {
    // The picture is 124 percent of the window, 12 percent out on every side, drawn to cover
    // its box. Its blur grows with the window: 1.6vmax between 16 and 40 pixels.
    let (w, h) = (rect.width(), rect.height());
    let dst = sk::Rect::from_xywh(rect.left - 0.12 * w, rect.top - 0.12 * h, 1.24 * w, 1.24 * h);
    let sigma = (1.6 * w.max(h) / 100.0).clamp(16.0, 40.0);
    let side = SOFT_SIDE as f32;
    let scale = (dst.width() / side).max(dst.height() / side);
    let seen = (dst.width() / scale, dst.height() / scale);
    let src = sk::Rect::from_xywh((side - seen.0) / 2.0, (side - seen.1) / 2.0, seen.0, seen.1);
    let blur = sk::image_filters::blur((sigma, sigma), sk::TileMode::Decal, None, None);
    let filter =
        sk::image_filters::color_filter(tone(prepared.brightness, prepared.saturation), blur, None);
    let mut layer = sk::Paint::default();
    layer.set_image_filter(filter);
    canvas.save_layer(&sk::canvas::SaveLayerRec::default().bounds(&dst).paint(&layer));
    canvas.draw_image_rect_with_sampling_options(
        &prepared.soft,
        Some((&src, sk::canvas::SrcRectConstraint::Strict)),
        dst,
        sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::None),
        &sk::Paint::default(),
    );
    canvas.restore();
}

/// The backdrop as a box over the whole window, under the screen.
pub fn backdrop(prepared: Prepared, ground: sk::Color4f) -> Node {
    Node::new(Style { position: Position::Absolute, inset: Rect::length(0.0), ..Style::default() })
        .name("backdrop")
        .inert()
        .with(Box::new(move |canvas, rect| paint_backdrop(canvas, rect, &prepared, ground)))
}

/// The track crossfade and the dial's cover-to-sky fade are independent.
#[derive(Clone, Debug)]
pub struct Backdrop {
    pub front: Prepared,
    pub behind: Option<Prepared>,
    pub progress: f32,
    pub light: f32,
}

impl Backdrop {
    /// Fade the whole composite, including the opaque ground and the shade.
    pub fn node(self, ground: sk::Color4f) -> Node {
        let mut node = Node::new(Style {
            position: Position::Absolute,
            inset: Rect::length(0.0),
            ..Style::default()
        })
        .name("backdrop")
        .inert();
        node.item.look.opacity = self.light;
        node.with(Box::new(move |canvas, rect| {
            paint_crossing(canvas, rect, &self.front, self.behind.as_ref(), self.progress, ground)
        }))
    }
}

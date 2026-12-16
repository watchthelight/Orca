// <wtl> project: orca | file: crates/ui/src/shape.rs | author: watchthelight </wtl>
//! The outlines the style sheet draws: rectangles with round or superellipse corners, and the
//! inner edge of a border round them, built the way Chromium builds them so that the edges
//! fall on the same pixels.
//!
//! Orca's corners are CSS `corner-shape: superellipse(1.7)` on a radius half as large again as
//! the design radius (styles/ui.css, `.corner`). Chromium turns `superellipse(k)` into a
//! curvature of 2 to the power k and draws each corner as two cubic Bezier curves that meet at
//! 45 degrees, from a fitted formula (third_party/blink/renderer/platform/graphics/
//! path_builder.cc, `ApproximateSuperellipseHalfCornerAsBezierCurve`, and geometry/
//! contoured_rect.cc). This file follows those functions step by step.

use skia_safe as sk;

/// The curvature of a round corner. `superellipse(1)`.
pub const ROUND: f32 = 2.0;

/// The curvature of `superellipse(k)`.
pub fn curvature(k: f32) -> f32 {
    k.exp2()
}

/// The curvature of Orca's corners, `superellipse(1.7)`, and how much larger the radius is
/// drawn than the design radius (styles/tokens.css, `--corner-k` and `--corner-scale`).
pub const CORNER_K: f32 = 1.7;
pub const CORNER_SCALE: f32 = 1.5;

/// A box with a radius at each corner, given clockwise from the top left as CSS gives them,
/// each as horizontal and vertical radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rounded {
    pub rect: sk::Rect,
    pub radii: [(f32, f32); 4],
}

impl Rounded {
    /// The same radius at every corner, made smaller where the box is too small for it, as CSS
    /// does (all radii by one factor).
    pub fn uniform(rect: sk::Rect, radius: f32) -> Self {
        Self::new(rect, [radius; 4])
    }

    /// One radius per corner, top left, top right, bottom right, bottom left.
    pub fn new(rect: sk::Rect, radii: [f32; 4]) -> Self {
        let mut out = Self { rect, radii: radii.map(|r| (r.max(0.0), r.max(0.0))) };
        out.constrain();
        out
    }

    /// CSS Backgrounds 3, "Overlapping Curves": one factor for all radii, so that no two on one
    /// side together are longer than the side.
    fn constrain(&mut self) {
        let [tl, tr, br, bl] = self.radii;
        let (w, h) = (self.rect.width(), self.rect.height());
        let mut factor: f32 = 1.0;
        for (sum, side) in [(tl.0 + tr.0, w), (bl.0 + br.0, w), (tl.1 + bl.1, h), (tr.1 + br.1, h)]
        {
            if sum > side && sum > 0.0 {
                factor = factor.min(side / sum);
            }
        }
        if factor < 1.0 {
            for radius in &mut self.radii {
                *radius = (radius.0 * factor, radius.1 * factor);
            }
        }
    }

    /// The box made smaller by `by` on every side, the radii with it (never under 0): the
    /// inner edge of a border that wide.
    pub fn inset(&self, by: f32) -> Self {
        Self {
            rect: sk::Rect::new(
                self.rect.left + by,
                self.rect.top + by,
                self.rect.right - by,
                self.rect.bottom - by,
            ),
            radii: self.radii.map(|(x, y)| ((x - by).max(0.0), (y - by).max(0.0))),
        }
    }

    /// The four corners as Chromium's `Corner` takes them, clockwise from the top right.
    fn corners(&self, curvature: f32) -> [Corner; 4] {
        let r = self.rect;
        let [tl, tr, br, bl] = self.radii;
        let corner_box = |x: f32, y: f32, w: f32, h: f32| sk::Rect::from_xywh(x, y, w, h);
        [
            Corner::from_rect(corner_box(r.right - tr.0, r.top, tr.0, tr.1), 0, curvature),
            Corner::from_rect(
                corner_box(r.right - br.0, r.bottom - br.1, br.0, br.1),
                1,
                curvature,
            ),
            Corner::from_rect(corner_box(r.left, r.bottom - bl.1, bl.0, bl.1), 2, curvature),
            Corner::from_rect(corner_box(r.left, r.top, tl.0, tl.1), 3, curvature),
        ]
    }

    /// The outline of the box with corners of this curvature.
    pub fn path(&self, curvature: f32) -> sk::Path {
        let corners = self.corners(curvature);
        let mut path = sk::PathBuilder::new();
        path.move_to(corners[0].start());
        for corner in &corners {
            add_corner(&mut path, corner);
        }
        path.close();
        path.detach()
    }

    /// The inner edge of a border that runs from `self` in to `inner`, as Chromium cuts it:
    /// the inner box, with each corner cut out along a curve kept at the border's thickness
    /// (CSS Borders 4, "border-aligned corner clip-out path").
    pub fn inner_path(&self, inner: &Rounded, curvature: f32) -> sk::Path {
        if (curvature - ROUND).abs() < f32::EPSILON {
            return inner.path(curvature);
        }
        let origins = self.corners(curvature);
        let targets = inner.corners(curvature);
        let (o, t) = (self.rect, inner.rect);
        let insets = [
            (t.top - o.top, o.right - t.right),
            (o.right - t.right, o.bottom - t.bottom),
            (o.bottom - t.bottom, t.left - o.left),
            (t.left - o.left, t.top - o.top),
        ];
        let mut result = sk::Path::rect(t, None);
        for ((origin, target), (start, end)) in origins.iter().zip(&targets).zip(insets) {
            if let Some(cut) = clip_out(origin, target, start, end) {
                match result.op(&cut, sk::PathOp::Difference) {
                    Some(clipped) => result = clipped,
                    None => return inner.path(curvature),
                }
            }
        }
        result
    }
}

type Point = sk::Point;

fn length(v: Point) -> f32 {
    (v.x * v.x + v.y * v.y).sqrt()
}

fn normalize(v: Point) -> Point {
    let l = length(v);
    if l == 0.0 { v } else { Point::new(v.x / l, v.y / l) }
}

fn scale(v: Point, by: f32) -> Point {
    Point::new(v.x * by, v.y * by)
}

/// Chromium's `ContouredRect::Corner`: a corner box with its points in order (start, outer,
/// end, center) and a curvature.
#[derive(Clone, Copy, Debug)]
struct Corner {
    vertices: [Point; 4],
    curvature: f32,
}

const STRAIGHT: f32 = 1000.0;
const NOTCH: f32 = 1.0 / STRAIGHT;
const BEVEL: f32 = 1.0;

impl Corner {
    fn from_rect(rect: sk::Rect, rotation: usize, curvature: f32) -> Self {
        let mut vertices = [
            Point::new(rect.left, rect.top),
            Point::new(rect.right, rect.top),
            Point::new(rect.right, rect.bottom),
            Point::new(rect.left, rect.bottom),
        ];
        vertices.rotate_left(rotation);
        Self { vertices, curvature }
    }

    fn new(vertices: [Point; 4], curvature: f32) -> Self {
        Self { vertices, curvature: curvature.clamp(NOTCH, STRAIGHT) }
    }

    fn start(&self) -> Point {
        self.vertices[0]
    }
    fn outer(&self) -> Point {
        self.vertices[1]
    }
    fn end(&self) -> Point {
        self.vertices[2]
    }
    fn center(&self) -> Point {
        self.vertices[3]
    }
    fn v1(&self) -> Point {
        self.outer() - self.start()
    }
    fn v2(&self) -> Point {
        self.end() - self.outer()
    }
    fn v3(&self) -> Point {
        self.center() - self.end()
    }
    fn v4(&self) -> Point {
        self.start() - self.center()
    }

    fn is_empty(&self) -> bool {
        length(self.v1()) == 0.0 || length(self.v2()) == 0.0
    }
    fn is_concave(&self) -> bool {
        self.curvature < BEVEL
    }

    fn inverse(&self) -> Self {
        Self::new([self.start(), self.center(), self.end(), self.outer()], 1.0 / self.curvature)
    }

    fn map(&self, n: Point) -> Point {
        self.center() + scale(self.v1(), n.x) + scale(self.v4(), n.y)
    }

    /// Chromium's `Corner::AlignedToOrigin`, for the convex curvatures Orca uses: this corner
    /// moved so that the band between it and `origin` keeps one thickness all along.
    fn aligned_to(&self, origin: &Corner, inset_start: f32, inset_end: f32) -> Corner {
        if origin.is_empty() {
            return *self;
        }
        let start_radius = length(origin.v2());
        let end_radius = length(origin.v3());
        let start_inset = if inset_start >= 0.0 && length(self.v2()) == 0.0 {
            inset_start
        } else {
            start_radius - length(self.v2())
        };
        let end_inset = if inset_end >= 0.0 && length(self.v3()) == 0.0 {
            inset_end
        } else {
            end_radius - length(self.v3())
        };
        let parameter = origin.curvature.log2();
        let exponent = parameter.abs().exp2();
        let convex_half = 0.5f32.powf(1.0 / exponent);
        let half = if parameter < 0.0 { 1.0 - convex_half } else { convex_half };
        let sqrt2 = std::f32::consts::SQRT_2;
        let control_x = (half / (sqrt2 - 1.0) - 1.0 / sqrt2).clamp(0.0, 1.0);
        let inset_difference = (end_inset - start_inset).clamp(-start_radius, end_radius);
        let (mut start_control_x, mut end_control_x) = (control_x, control_x);
        if inset_difference != 0.0 {
            let delta = (start_radius * start_radius + end_radius * end_radius
                - inset_difference * inset_difference)
                .sqrt();
            let normal_x = end_radius * inset_difference + start_radius * delta;
            let normal_y = -start_radius * inset_difference + end_radius * delta;
            let bevel_x =
                start_radius * normal_y / (start_radius * normal_y + end_radius * normal_x);
            start_control_x = if parameter < 0.0 {
                bevel_x * (2.0 * control_x)
            } else {
                1.0 - (1.0 - bevel_x) * (2.0 * (1.0 - control_x))
            };
            end_control_x = 2.0 * control_x - start_control_x;
        }
        let unmapped_start = normalize(Point::new(
            (1.0 - start_control_x) * start_radius,
            start_control_x * end_radius,
        ));
        let unmapped_end =
            normalize(Point::new(end_control_x * start_radius, (1.0 - end_control_x) * end_radius));
        let n3 = normalize(origin.v3());
        let n2 = normalize(origin.v2());
        let start_normal = scale(n3, unmapped_start.x) + scale(n2, unmapped_start.y);
        let end_normal = scale(n3, unmapped_end.x) + scale(n2, unmapped_end.y);
        let original_outer = self.outer() - scale(n3, end_inset) - scale(n2, start_inset);
        let mut start = original_outer + scale(n3, end_radius) + scale(start_normal, start_inset);
        let mut end = original_outer + scale(n2, start_radius) + scale(end_normal, end_inset);
        let start_tangent = Point::new(-start_normal.y, start_normal.x);
        let end_tangent = Point::new(-end_normal.y, end_normal.x);
        if parameter >= 0.0 && start_inset < 0.0 {
            start = intersect(start, start - start_tangent, self.outer() + n3, self.outer())
                .unwrap_or(start);
        }
        if parameter >= 0.0 && end_inset < 0.0 {
            end = intersect(end, end + end_tangent, self.outer() + n2, self.outer()).unwrap_or(end);
        }
        let height = (end - start).dot(n2);
        let outer = end - scale(n2, height);
        let center = start + scale(n2, height);
        Corner::new([start, outer, end, center], origin.curvature)
    }
}

/// Where the line through a0 and a1 meets the line through b0 and b1.
fn intersect(a0: Point, a1: Point, b0: Point, b1: Point) -> Option<Point> {
    let a = a1 - a0;
    let b = b1 - b0;
    let cross = a.x * b.y - a.y * b.x;
    if cross.abs() < f32::EPSILON {
        return None;
    }
    let t = ((b0.x - a0.x) * b.y - (b0.y - a0.y) * b.x) / cross;
    Some(a0 + scale(a, t))
}

/// The two control points and the end of a cubic Bezier curve that follows half a convex
/// superellipse corner, in the square from -1 to 1 (Chromium's fitted formula).
fn half_corner_curve(curvature: f32) -> [Point; 3] {
    const P: [f64; 7] = [
        1.243_092_094_272_424_8,
        2.010_479_023_614_843,
        0.329_229_011_794_437_53,
        0.282_302_314_221_207_3,
        1.347_370_426_105_542_1,
        2.914_946_863_794_981_4,
        0.910_650_710_291_708_6,
    ];
    let s = curvature.log2();
    let slope = (P[0] + (P[6] - P[0]) * 0.5 * (1.0 + (P[5] * (f64::from(s) - P[1])).tanh())) as f32;
    let base = 1.0 / (1.0 + (-slope * (0.0 - P[1] as f32)).exp());
    let logistic = 1.0 / (1.0 + (-slope * (s - P[1] as f32)).exp());
    let a = (logistic - base) / (1.0 - base);
    let b = (P[2] * (-P[3] * f64::from(s).powf(P[4])).exp()) as f32;
    let half = 0.5f32.powf(1.0 / curvature.clamp(NOTCH, STRAIGHT));
    [Point::new(a, 1.0), Point::new(half - b, half + b), Point::new(half, half)]
}

/// Chromium's `AddCurvedCorner`.
fn add_corner(path: &mut sk::PathBuilder, corner: &Corner) {
    if corner.is_concave() {
        add_corner(path, &corner.inverse());
        return;
    }
    path.line_to(corner.start());
    if corner.curvature >= STRAIGHT || corner.is_empty() {
        path.line_to(corner.outer());
        path.line_to(corner.end());
    } else if corner.curvature <= BEVEL {
        path.line_to(corner.end());
    } else if corner.curvature == ROUND {
        path.conic_to(corner.outer(), corner.end(), std::f32::consts::FRAC_1_SQRT_2);
    } else {
        let [c0, c1, c2] = half_corner_curve(corner.curvature);
        let flip = |p: Point| Point::new(p.y, p.x);
        path.cubic_to(corner.map(c0), corner.map(c1), corner.map(c2));
        path.cubic_to(corner.map(flip(c1)), corner.map(flip(c0)), corner.end());
    }
}

/// Chromium's `CornerClipOutPath`, for convex curvatures.
fn clip_out(
    origin: &Corner,
    target: &Corner,
    inset_start: f32,
    inset_end: f32,
) -> Option<sk::Path> {
    let start_radius = length(origin.v2());
    let end_radius = length(origin.v3());
    if start_radius == 0.0 || end_radius == 0.0 || origin.curvature >= STRAIGHT {
        return None;
    }
    let aligned = target.aligned_to(origin, inset_start, inset_end);
    let mut path = sk::PathBuilder::new();
    path.move_to(aligned.start());
    add_corner(&mut path, &aligned);
    path.line_to(aligned.end());
    path.line_to(target.outer());
    path.close();
    Some(path.detach())
}

// <wtl> project: orca | file: crates/ui/src/scrollbar.rs | author: watchthelight </wtl>
//! The thin scroll bar WebView2 draws for `scrollbar-width: thin` on Windows: 10 pixels wide
//! at the right edge of the list, an arrow at each end in a button of 12 pixels, and between
//! them a thumb 6 pixels wide with round ends. Its colour is `scrollbar-color`'s thumb colour;
//! the track is transparent. Measured on 2.5.6's sync panel at 100 percent.

use skia_safe as sk;

/// The bar's width, which a list that needs it loses from its own.
pub const WIDTH: f32 = 10.0;
/// The height of the button at each end.
const BUTTON: f32 = 12.0;

/// Draws the bar for a list whose box is `rect`, whose content is `content` tall and which is
/// scrolled `scroll` pixels. Nothing is drawn when the content fits.
pub fn paint(canvas: &sk::Canvas, rect: sk::Rect, content: f32, scroll: f32, colour: sk::Color4f) {
    let height = rect.height();
    if content <= height + 0.01 {
        return;
    }
    let mut paint = sk::Paint::new(colour, None);
    paint.set_anti_alias(true);
    let left = rect.right - WIDTH;
    let middle = left + WIDTH / 2.0;
    let track = height - 2.0 * BUTTON;
    let length = track * height / content;
    let travel = track - length;
    let at = (scroll / (content - height)).clamp(0.0, 1.0);
    let top = (rect.top + BUTTON + travel * at).round();
    let thumb = sk::Rect::from_xywh(left + 2.0, top, 6.0, length.round());
    canvas.draw_rrect(sk::RRect::new_rect_xy(thumb, 3.0, 3.0), &paint);
    let arrow = |points: [(f32, f32); 3]| {
        let points: Vec<sk::Point> = points.iter().map(|&p| sk::Point::from(p)).collect();
        canvas.draw_path(&sk::Path::polygon(&points, true, None, None), &paint);
    };
    let (up, down) = (rect.top, rect.bottom);
    arrow([(middle, up + 2.2), (middle + 3.4, up + 7.2), (middle - 3.4, up + 7.2)]);
    arrow([(middle - 3.2, down - 7.2), (middle + 3.2, down - 7.2), (middle, down - 2.4)]);
}

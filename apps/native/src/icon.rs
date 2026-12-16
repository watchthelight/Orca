// <wtl> project: orca | file: apps/native/src/icon.rs | author: watchthelight </wtl>
//! The program's own picture for the taskbar and the tray: the mark of the title bar in the
//! pale ink of the dark themes, on a deep rounded square. It is drawn with Skia from the same
//! path the title bar uses, so there is no picture file to ship or to keep in step.

use orca_interface::chrome::paint_mark;
use orca_ui::sk;

/// RGBA pixels, not premultiplied, of the icon at `side` pixels a side.
pub fn rgba(side: u32) -> Option<Vec<u8>> {
    let side_i = i32::try_from(side).ok()?;
    let mut surface = sk::surfaces::raster_n32_premul((side_i, side_i))?;
    let canvas = surface.canvas();
    canvas.clear(sk::Color::TRANSPARENT);
    let all = sk::Rect::from_wh(side as f32, side as f32);
    let mut ground = sk::Paint::new(sk::Color4f::new(0.122, 0.149, 0.165, 1.0), None);
    ground.set_anti_alias(true);
    canvas.draw_round_rect(all, side as f32 * 0.22, side as f32 * 0.22, &ground);
    let inset = side as f32 * 0.2;
    let mark = sk::Rect::new(inset, inset, side as f32 - inset, side as f32 - inset);
    paint_mark(canvas, mark, sk::Color4f::new(0.969, 0.949, 0.914, 1.0));
    let info = sk::ImageInfo::new(
        (side_i, side_i),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Unpremul,
        None,
    );
    let mut pixels = vec![0_u8; (side * side * 4) as usize];
    surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)).then_some(pixels)
}

#[cfg(test)]
mod tests {
    use super::rgba;

    #[test]
    fn the_icon_has_a_picture_in_its_middle_and_none_in_its_corner() {
        let side = 32_usize;
        let pixels = rgba(32).expect("drawn");
        assert_eq!(pixels.len(), side * side * 4);
        let alpha = |x: usize, y: usize| pixels[(y * side + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0, "the corner is clear");
        assert_eq!(alpha(16, 3), 255, "the square is solid");
        let lit = (0..side * side).filter(|at| pixels[at * 4] > 200).count();
        assert!(lit > 20, "the mark is drawn in pale ink");
    }
}

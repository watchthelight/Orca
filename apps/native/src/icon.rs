// <wtl> project: orca | file: apps/native/src/icon.rs | author: watchthelight </wtl>
//! The program's own picture for the taskbar and the tray: the same icon file the program file
//! carries (apps/desktop/src-tauri/icons/icon.ico), as 2.5.6 used it for its window and tray.
//! The frame nearest the size asked for is decoded and scaled with Skia.

use orca_ui::sk;

/// The icon file, as the program file's resources carry it (apps/native/build.rs).
const ICON: &[u8] = include_bytes!("../../desktop/src-tauri/icons/icon.ico");

/// RGBA pixels, not premultiplied, of the icon at `side` pixels a side.
pub fn rgba(side: u32) -> Option<Vec<u8>> {
    let dir = ico::IconDir::read(std::io::Cursor::new(ICON)).ok()?;
    // The smallest frame at least as large as asked for, else the largest there is.
    let entry = dir
        .entries()
        .iter()
        .filter(|e| e.width() >= side)
        .min_by_key(|e| e.width())
        .or_else(|| dir.entries().iter().max_by_key(|e| e.width()))?;
    let image = entry.decode().ok()?;
    let (w, h) = (image.width(), image.height());
    let source = sk::images::raster_from_data(
        &sk::ImageInfo::new(
            (i32::try_from(w).ok()?, i32::try_from(h).ok()?),
            sk::ColorType::RGBA8888,
            sk::AlphaType::Unpremul,
            None,
        ),
        sk::Data::new_copy(image.rgba_data()),
        (w * 4) as usize,
    )?;
    let side_i = i32::try_from(side).ok()?;
    let mut surface = sk::surfaces::raster_n32_premul((side_i, side_i))?;
    let canvas = surface.canvas();
    canvas.clear(sk::Color::TRANSPARENT);
    let all = sk::Rect::from_wh(side as f32, side as f32);
    let sampling = sk::SamplingOptions::from(sk::CubicResampler::catmull_rom());
    canvas.draw_image_rect_with_sampling_options(
        &source,
        None,
        all,
        sampling,
        &sk::Paint::default(),
    );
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

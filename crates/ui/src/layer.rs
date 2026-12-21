// <wtl> project: orca | file: crates/ui/src/layer.rs | author: watchthelight </wtl>
//! Drawing smoothed by coverage, not by samples. The browser's pages are drawn with four
//! samples a pixel, but some things are not: a part in a compositor layer of its own (the
//! title bar's sun) and an image used as a mask (the Orca mark). Those are drawn here into a
//! surface of one sample that lines up with the device's pixels, and laid on.

use skia_safe as sk;

use crate::text::{surface_props, surface_props_lcd};

/// Draws `draw` in the canvas' own coordinates, smoothed by coverage, over the box `rect`.
pub fn coverage(canvas: &sk::Canvas, rect: sk::Rect, draw: impl FnOnce(&sk::Canvas)) {
    coverage_with(canvas, rect, &surface_props(), draw);
}

/// The same with a layout of the display's pixels named, so that text in it is drawn with
/// real ClearType colour fringes (what the browser does for a layer that is opaque where its
/// text is).
pub fn coverage_lcd(canvas: &sk::Canvas, rect: sk::Rect, draw: impl FnOnce(&sk::Canvas)) {
    let props = sk::SurfaceProps::new_with_text_properties(
        sk::SurfacePropsFlags::empty(),
        sk::PixelGeometry::RGBH,
        1.0,
        0.0,
    );
    coverage_with(canvas, rect, &props, draw);
}

fn coverage_with(
    canvas: &sk::Canvas,
    rect: sk::Rect,
    props: &sk::SurfaceProps,
    draw: impl FnOnce(&sk::Canvas),
) {
    let matrix = canvas.local_to_device_as_3x3();
    let (device, _) = matrix.map_rect(rect);
    let left = device.left.floor();
    let top = device.top.floor();
    let width = (device.right.ceil() - left).max(1.0) as i32;
    let height = (device.bottom.ceil() - top).max(1.0) as i32;
    let info = sk::ImageInfo::new_n32_premul((width, height), None);
    let layer = match canvas.direct_context() {
        Some(mut card) => sk::gpu::surfaces::render_target(
            &mut card,
            sk::gpu::Budgeted::Yes,
            &info,
            1,
            sk::gpu::SurfaceOrigin::TopLeft,
            Some(props),
            false,
            None,
        ),
        None => canvas.new_surface(&info, Some(props)),
    };
    let Some(mut layer) = layer else {
        draw(canvas);
        return;
    };
    {
        let inner = layer.canvas();
        inner.translate((-left, -top));
        inner.concat(&matrix);
        draw(inner);
    }
    let image = layer.image_snapshot();
    canvas.save();
    canvas.reset_matrix();
    canvas.draw_image(&image, (left, top), None);
    canvas.restore();
}

/// Draws `draw` over the box `rect` into a surface whose pixel order is known and that has
/// `samples` samples a pixel, so text in it is drawn with ClearType's colour fringes, and lays
/// it on. The browser draws a layer that is opaque all through this way. What `draw` paints
/// must cover the box. Returns false if the caller should paint directly.
pub fn lcd(
    canvas: &sk::Canvas,
    rect: sk::Rect,
    samples: usize,
    draw: impl FnOnce(&sk::Canvas),
) -> bool {
    let matrix = canvas.local_to_device_as_3x3();
    let (device, _) = matrix.map_rect(rect);
    let left = device.left.floor();
    let top = device.top.floor();
    let width = (device.right.ceil() - left).max(1.0) as i32;
    let height = (device.bottom.ceil() - top).max(1.0) as i32;
    let info = sk::ImageInfo::new_n32_premul((width, height), None);
    let layer = match canvas.direct_context() {
        Some(mut card) => sk::gpu::surfaces::render_target(
            &mut card,
            sk::gpu::Budgeted::Yes,
            &info,
            samples,
            sk::gpu::SurfaceOrigin::TopLeft,
            Some(&surface_props_lcd()),
            false,
            None,
        ),
        None => canvas.new_surface(&info, Some(&surface_props_lcd())),
    };
    let Some(mut layer) = layer else {
        return false;
    };
    {
        let inner = layer.canvas();
        if inner.props().is_none_or(|p| p.pixel_geometry() == sk::PixelGeometry::Unknown) {
            return false;
        }
        inner.translate((-left, -top));
        inner.concat(&matrix);
        draw(inner);
    }
    let image = layer.image_snapshot();
    canvas.save();
    canvas.reset_matrix();
    canvas.draw_image(&image, (left, top), None);
    canvas.restore();
    true
}

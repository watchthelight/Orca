// <wtl> project: orca | file: apps/native/src/picture.rs | author: watchthelight </wtl>
//! The small picture a listener keeps (lib/picture.ts): a square WebP, 96 pixels wide, cut from
//! the middle of the account picture, under the protocol's 32 KiB. The page makes it with a
//! canvas and `toBlob("image/webp", quality)` for the qualities 0.86, 0.7 and 0.5 in turn, and
//! keeps the first that fits. The Skia build here has no WebP encoder and no decoder, so the
//! picture is drawn with Skia and written, and read back, by the `image-webp` crate: pure Rust,
//! MIT or Apache-2.0, with a lossy VP8 encoder whose quality runs 0 to 100 as `toBlob`'s runs 0
//! to 1. The bytes are not the bytes Chromium's libwebp makes (no encoder makes another's), but
//! they are the same kind of file at the same qualities, and the same limits are kept.

use std::io::Cursor;

use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use orca_ui::sk;

/// The side of the kept picture, in pixels.
pub const SIZE: u32 = 96;
/// The most a picture may weigh, as the protocol says.
pub const MAX_BYTES: usize = 32 * 1024;
/// The qualities tried in turn, as `shrink` of lib/picture.ts tries them (0.86, 0.7, 0.5).
pub const QUALITIES: [u8; 3] = [86, 70, 50];

/// Draws the middle square of `original` (any picture Skia can read) into 96 by 96 pixels, as
/// unpremultiplied RGBA.
fn square(original: &[u8]) -> Result<Vec<u8>, String> {
    let image = sk::Image::from_encoded(sk::Data::new_copy(original))
        .ok_or_else(|| "the picture is not one this program can read".to_owned())?;
    let side = image.width().min(image.height()) as f32;
    let from = sk::Rect::from_xywh(
        (image.width() as f32 - side) / 2.0,
        (image.height() as f32 - side) / 2.0,
        side,
        side,
    );
    let into = sk::Rect::from_wh(SIZE as f32, SIZE as f32);
    let mut surface = sk::surfaces::raster_n32_premul((SIZE as i32, SIZE as i32))
        .ok_or_else(|| "no drawing surface".to_owned())?;
    // `imageSmoothingQuality = "high"`: a smaller copy is taken from the picture's mipmaps, a
    // larger one is drawn cubic.
    let sampling = if side > SIZE as f32 {
        sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest)
    } else {
        sk::SamplingOptions::from(sk::CubicResampler::mitchell())
    };
    let image =
        if side > SIZE as f32 { image.with_default_mipmaps().unwrap_or(image) } else { image };
    surface.canvas().draw_image_rect_with_sampling_options(
        &image,
        Some((&from, sk::canvas::SrcRectConstraint::Strict)),
        into,
        sampling,
        &sk::Paint::default(),
    );
    let info = sk::ImageInfo::new(
        (SIZE as i32, SIZE as i32),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Unpremul,
        None,
    );
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    if !surface.read_pixels(&info, &mut pixels, (SIZE * 4) as usize, (0, 0)) {
        return Err("the picture could not be read back".to_owned());
    }
    Ok(pixels)
}

/// One WebP of `rgba` at `quality`.
fn encode(rgba: &[u8], quality: u8) -> Result<Vec<u8>, String> {
    let opaque = rgba.chunks(4).all(|pixel| pixel[3] == 255);
    let mut out = Vec::new();
    let mut encoder = WebPEncoder::new(&mut out);
    let mut params = EncoderParams::default();
    params.use_lossy = true;
    params.lossy_quality = quality;
    encoder.set_params(params);
    if opaque {
        let rgb: Vec<u8> =
            rgba.chunks(4).flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect();
        encoder.encode(&rgb, SIZE, SIZE, ColorType::Rgb8)
    } else {
        encoder.encode(rgba, SIZE, SIZE, ColorType::Rgba8)
    }
    .map_err(|error| format!("the picture could not be written: {error}"))?;
    Ok(out)
}

/// Shrinks any picture Skia can read into the WebP Orca keeps: the first of the qualities that
/// is under 32 KiB. CPU work: call it off the window's thread.
pub fn shrink(original: &[u8]) -> Result<Vec<u8>, String> {
    let rgba = square(original)?;
    for quality in QUALITIES {
        let bytes = encode(&rgba, quality)?;
        if bytes.len() <= MAX_BYTES {
            return Ok(bytes);
        }
    }
    Err("the picture stays too large".to_owned())
}

/// A kept WebP as pixels: width, height and unpremultiplied RGBA. Plain data, so it can be made
/// off the window's thread; `image_of` makes the picture on it.
pub fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    let alpha = decoder.has_alpha();
    let mut buffer = vec![0u8; decoder.output_buffer_size()?];
    decoder.read_image(&mut buffer).ok()?;
    let rgba: Vec<u8> = if alpha {
        buffer
    } else {
        buffer.chunks(3).flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255]).collect()
    };
    Some((width, height, rgba))
}

/// Pixels as a picture to draw.
pub fn image_of(width: u32, height: u32, rgba: &[u8]) -> Option<sk::Image> {
    let info = sk::ImageInfo::new(
        (width as i32, height as i32),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Unpremul,
        None,
    );
    sk::images::raster_from_data(&info, sk::Data::new_copy(rgba), width as usize * 4)
}

/// A kept WebP as a picture to draw, or `None` for bytes that are no WebP this crate reads.
#[cfg(test)]
pub fn decode(bytes: &[u8]) -> Option<sk::Image> {
    let (width, height, rgba) = decode_rgba(bytes)?;
    image_of(width, height, &rgba)
}

#[cfg(test)]
mod tests {
    use super::{MAX_BYTES, SIZE, decode, encode, shrink};
    use orca_ui::sk;

    /// A picture made up here, 200 by 120, with a hard edge and a gradient: nothing is read from
    /// a service.
    fn made_up() -> Vec<u8> {
        let mut surface = sk::surfaces::raster_n32_premul((200, 120)).expect("a surface");
        let canvas = surface.canvas();
        canvas.clear(sk::Color::from_rgb(200, 90, 40));
        let mut paint = sk::Paint::default();
        paint.set_color(sk::Color::from_rgb(20, 60, 160));
        canvas.draw_circle((100.0, 60.0), 45.0, &paint);
        surface
            .image_snapshot()
            .encode(None, sk::EncodedImageFormat::PNG, None)
            .expect("a PNG")
            .as_bytes()
            .to_vec()
    }

    #[test]
    fn a_picture_comes_out_as_a_square_webp_the_shell_library_takes() {
        let webp = shrink(&made_up()).expect("it shrinks");
        assert!(webp.len() <= MAX_BYTES);
        orca_app::avatar::check(&webp).expect("the shell library's own check passes");
        let image = decode(&webp).expect("it reads back");
        assert_eq!((image.width(), image.height()), (SIZE as i32, SIZE as i32));
    }

    #[test]
    fn a_lower_quality_is_a_smaller_file() {
        let rgba: Vec<u8> = (0..SIZE * SIZE)
            .flat_map(|at| {
                let (x, y) = (at % SIZE, at / SIZE);
                [(x * 2) as u8, (y * 2) as u8, ((x * y) % 256) as u8, 255]
            })
            .collect();
        let high = encode(&rgba, 86).expect("encodes");
        let low = encode(&rgba, 50).expect("encodes");
        assert!(low.len() < high.len());
    }

    #[test]
    fn what_is_no_picture_is_refused_and_no_webp_is_not_drawn() {
        assert!(shrink(b"not a picture").is_err());
        assert!(decode(b"RIFF0000WEBP").is_none());
    }
}

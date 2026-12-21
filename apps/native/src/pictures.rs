// <wtl> project: orca | file: apps/native/src/pictures.rs | author: watchthelight </wtl>
//! The small WebP pictures of friends and listed hosts: decoded to pixels off the window's
//! thread, made into images on it. The Skia build has no WebP decoder of its own.

use orca_ui::sk;

/// Decodes a WebP picture to width, height and RGBA pixels.
pub fn decode(bytes: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    // A compressed profile picture can describe a much larger canvas. Bound
    // both the final RGBA image and the decoder's working allocation.
    const MAX_BYTES: usize = 64 * 1024 * 1024;
    decoder.set_memory_limit(MAX_BYTES);
    if u64::from(w) * u64::from(h) > (MAX_BYTES / 4) as u64 {
        return None;
    }
    let mut data = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut data).ok()?;
    let rgba = if decoder.has_alpha() {
        data
    } else {
        data.as_chunks::<3>().0.iter().flat_map(|px| [px[0], px[1], px[2], 255]).collect()
    };
    Some((i32::try_from(w).ok()?, i32::try_from(h).ok()?, rgba))
}

/// An image from decoded pixels.
pub fn image(w: i32, h: i32, rgba: &[u8]) -> Option<sk::Image> {
    let info = sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    sk::images::raster_from_data(&info, sk::Data::new_copy(rgba), w as usize * 4)
}

#[cfg(test)]
mod tests {
    use super::{decode, image};

    #[test]
    fn what_is_no_picture_makes_none() {
        assert!(decode(b"not a picture").is_none());
        assert!(image(2, 2, &[0; 16]).is_some());
    }

    #[test]
    fn the_artist_picture_of_the_intro_decodes() {
        let bytes = include_bytes!("../../desktop/src/assets/made-by.webp");
        let (w, h, rgba) = decode(bytes).expect("a WebP picture");
        assert!(w > 0 && h > 0);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        assert!(image(w, h, &rgba).is_some());
    }
}

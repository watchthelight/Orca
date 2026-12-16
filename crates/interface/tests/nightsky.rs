// <wtl> project: orca | file: crates/interface/tests/nightsky.rs | author: watchthelight </wtl>
//! The night sky drawn on the processor into a small window: that the Milky Way and the stars
//! show where the sky is dark, that nothing shows in daylight, that the same instant gives the
//! same picture, and that the seeded stars stand in. The pictures of the real window against
//! 2.5.6's are `scripts/ab/compare.py`'s.

use orca_interface::heavens;
use orca_interface::nightsky::{self, Night};
use orca_ui::sk;

const W: i32 = 360;
const H: i32 = 240;

fn draw(night: &Night, scale: f32) -> Vec<u8> {
    let (w, h) = ((W as f32 * scale) as i32, (H as f32 * scale) as i32);
    let info = sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let mut surface = sk::surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(sk::Color::BLACK);
    surface.canvas().scale((scale, scale));
    night.paint(surface.canvas(), sk::Rect::from_wh(W as f32, H as f32));
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    assert!(surface.read_pixels(&info, &mut pixels, (w * 4) as usize, (0, 0)));
    pixels
}

fn night_at(stars: f64, elevation: f64) -> Night {
    let maps = nightsky::shared_maps(None).expect("the maps that ship");
    Night::at(maps, nightsky::REFERENCE_DAY, nightsky::REFERENCE_PLACE, stars, elevation)
}

fn lit(pixels: &[u8]) -> usize {
    pixels.as_chunks::<4>().0.iter().filter(|p| p[0] > 24 || p[1] > 24 || p[2] > 24).count()
}

#[test]
fn a_dark_sky_has_stars_and_a_glow() {
    let pixels = draw(&night_at(1.0, -50.0), 1.0);
    // Stars are points: some pixels well lit, most of the window dark.
    assert!(lit(&pixels) > 20, "no stars");
    assert!(lit(&pixels) < pixels.len() / 4 / 10, "more stars than a sky has");
    let total: u64 = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum();
    assert!(total > 0);
}

#[test]
fn the_glow_alone_is_faint_and_has_no_points() {
    let glow_only = draw(&night_at(0.0, -50.0), 1.0);
    assert!(lit(&glow_only) < 10, "the glow lies behind text and is all but under 24 of 255");
    assert!(glow_only.as_chunks::<4>().0.iter().any(|p| p[0] > 0));
}

#[test]
fn nothing_shows_in_daylight() {
    let day = night_at(0.0, 30.0);
    assert!(!day.is_lit());
    assert_eq!(draw(&day, 1.0).iter().map(|b| u64::from(*b)).sum::<u64>(), 255 * (W * H) as u64);
}

#[test]
fn the_same_instant_gives_the_same_picture() {
    let night = night_at(1.0, -50.0);
    assert_eq!(draw(&night, 1.0), draw(&night, 1.0));
}

#[test]
fn the_sky_turns_with_the_clock() {
    let maps = nightsky::shared_maps(None).expect("maps");
    let at = |unix| Night::at(maps.clone(), unix, nightsky::REFERENCE_PLACE, 1.0, -50.0);
    assert_ne!(
        draw(&at(nightsky::REFERENCE_DAY), 1.0),
        draw(&at(nightsky::REFERENCE_DAY + 3600.0), 1.0)
    );
}

#[test]
fn a_bigger_screen_draws_the_same_stars_sharper_not_more() {
    let night = night_at(1.0, -50.0);
    let (small, big) = (draw(&night, 1.0), draw(&night, 2.0));
    assert_eq!(small.len() * 4, big.len());
    assert!(lit(&big) > lit(&small));
}

#[test]
fn the_stars_come_out_the_bright_ones_first() {
    let few = lit(&draw(&night_at(0.4, -50.0), 1.0));
    let many = lit(&draw(&night_at(1.0, -50.0), 1.0));
    assert!(few < many, "{few} against {many}");
}

#[test]
fn the_seeded_stars_stand_in() {
    let colour = sk::Color4f::new(1.0, 1.0, 1.0, 1.0);
    let pixels = draw(&Night::seeded(1.0, colour), 1.0);
    assert!(lit(&pixels) > 20);
    assert_eq!(lit(&draw(&Night::seeded(0.0, colour), 1.0)), 0);
}

#[test]
fn the_shipped_catalogue_is_the_one_of_2_5_6() {
    let maps = nightsky::shared_maps(None).expect("maps");
    // stars.bin is 177480 bytes of five floats each.
    assert_eq!(maps.star_count(), 177_480 / 20);
    assert!(heavens::glow_of(-50.0) > 0.99);
}

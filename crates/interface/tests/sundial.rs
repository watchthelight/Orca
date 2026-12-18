// <wtl> project: orca | file: crates/interface/tests/sundial.rs | author: watchthelight </wtl>
//! The sun dial panel's arithmetic: the clock's words, where the sun stands while the button
//! grows into the panel, and how the opening runs on its spring.

use orca_interface::dial::even_day;
use orca_interface::motion::SPRING_SMOOTH;
use orca_interface::sundial::{BUTTON, Opening, SIZE, SMALL, clock, sun_place};

#[test]
fn the_clock_is_written_as_the_page_writes_it() {
    assert_eq!(clock(0.0), "12:00 AM");
    assert_eq!(clock(397.0), "06:37 AM");
    assert_eq!(clock(720.0), "12:00 PM");
    assert_eq!(clock(13.0 * 60.0 + 5.0), "01:05 PM");
    assert_eq!(clock(1439.6), "12:00 AM");
    // The still sun of the even day is at 06:37.
    assert_eq!(clock(even_day().still), "06:37 AM");
}

#[test]
fn the_sun_goes_from_the_button_to_the_ring() {
    // Closed it is at the middle of the 32 pixel button in the panel's corner, small.
    let (x, y, k) = sun_place(720.0, 0.0);
    assert_eq!((x, y, k), (SIZE - BUTTON / 2.0, BUTTON / 2.0, SMALL));
    // Open at noon it is at the top of the ring, 106 pixels from the middle, full size.
    let (x, y, k) = sun_place(720.0, 1.0);
    assert!((x - 140.0).abs() < 1e-4 && (y - 34.0).abs() < 1e-4 && k == 1.0);
    // At midnight, at the bottom.
    let (x, y, _) = sun_place(0.0, 1.0);
    assert!((x - 140.0).abs() < 1e-3 && (y - 246.0).abs() < 1e-3);
    // It is on the ring from 60 percent of the way.
    let (x, y, _) = sun_place(720.0, 0.6);
    let scale = f64::from(BUTTON / SIZE) + (1.0 - f64::from(BUTTON / SIZE)) * 0.6;
    assert!((f64::from(x) - (280.0 + (140.0 - 280.0) * scale)).abs() < 1e-3);
    assert!((f64::from(y) - 34.0 * scale).abs() < 1e-3);
}

#[test]
fn the_panel_opens_on_the_smooth_spring_without_overshoot() {
    assert_eq!(Opening::after(true, 0.0), 0.0);
    let mut before = 0.0;
    for ms in (0..=1200).step_by(20) {
        let p = Opening::after(true, f64::from(ms));
        assert!(p >= before - 1e-6 && p <= 1.0, "{ms} ms: {p}");
        before = p;
    }
    assert_eq!(Opening::after(true, 1200.0), 1.0);
    // The spring is the closed form, stepped exactly.
    for ms in [100, 250, 400] {
        let p = f64::from(Opening::after(true, f64::from(ms)));
        assert!((p - SPRING_SMOOTH.at(f64::from(ms) / 1000.0)).abs() < 2e-3, "{ms} ms");
    }
    // Closing is the snappy spring, quicker.
    assert!(Opening::after(false, 150.0) < 0.5);
    assert!(Opening::after(false, 150.0) < 1.0 - Opening::after(true, 150.0));
    assert_eq!(Opening::after(false, 1200.0), 0.0);
}

#[test]
fn the_close_button_is_above_the_open_plate_at_every_scale() {
    use orca_ui::{anim::Tweens, text::Fonts, tree::Tree, window::Frame};
    let fonts = Fonts::new().expect("fonts");
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut tweens = Tweens::default();
        let mut commands = vec![];
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), scale, &mut commands);
        let root =
            orca_interface::lab::build(&mut frame, &fonts, "dial-moved", -15.0).expect("dial");
        let mut tree = Tree::new(root).expect("tree");
        tree.layout(&fonts, 1100.0, 740.0).expect("layout");
        let corner = tree.find("sundial").expect("button");
        assert_eq!(tree.hit(corner.center()).key, Some(orca_interface::chrome::keys::SUNDIAL));
        let sun = tree.find("dial-sun").expect("sun");
        assert_eq!(tree.hit(sun.center()).key, Some(orca_interface::sundial::keys::SUN));
    }
}

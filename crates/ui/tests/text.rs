// <wtl> project: orca | file: crates/ui/tests/text.rs | author: watchthelight </wtl>
//! Text set as the browser sets it: the widths and heights WebView2 gave the words of the
//! home screen of 2.5.6 (`scripts/ab/reference.mjs`, the sky at 30 degrees, 100 percent).

use orca_ui::text::{Face, Fonts, Style, baseline, snap};

#[test]
fn has_the_widths_the_browser_gives() {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let sans = |weight, size, line| Style::new(Face::Sans, weight, size, line);
    let cases = [
        ("Create a Pod", sans(500.0, 16.0, 22.0), 96.796875, 21.0),
        ("Join a Pod", sans(500.0, 16.0, 22.0), 77.03125, 21.0),
        ("Spotify", sans(600.0, 16.0, 22.0), 55.375, 21.0),
        ("Orca", sans(600.0, 16.0, 22.0), 37.390625, 21.0),
        ("Connected", sans(400.0, 12.0, 16.0), 61.9375, 16.0),
        ("Settings", sans(400.0, 14.0, 20.0), 53.046875, 18.0),
        ("Friends", sans(400.0, 14.0, 20.0), 47.828125, 18.0),
        ("2.5.6", sans(400.0, 12.0, 16.0).tabular(), 26.296875, 16.0),
        ("06:37 AM", sans(600.0, 18.0, 24.0).tabular(), 81.140625, 24.0),
        ("Sunrise", sans(400.0, 12.0, 16.0), 41.078125, 16.0),
        ("Hide the sky", sans(600.0, 12.0, 16.0), 72.03125, 16.0),
        ("Back to Sunrise", sans(400.0, 12.0, 16.0), 85.96875, 16.0),
    ];
    let mut wrong = Vec::new();
    for (text, style, width, height) in cases {
        let shaped = fonts.shape(text, &style);
        if (snap(shaped.width) - width).abs() > 1.0 / 64.0
            || shaped.ascent + shaped.descent != height
        {
            wrong.push(format!(
                "{text:?}: width {} against {width}, height {} against {height}",
                shaped.width,
                shaped.ascent + shaped.descent
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn puts_the_baseline_where_the_line_box_does() {
    // DM Sans at 16 px: 16 over the baseline, 5 under. In a line of 22 the pixel left over
    // goes under the text.
    assert_eq!(baseline(366.0, 22.0, 16.0, 5.0), 382.0);
    // At 14 px in a line of 20: one pixel over, one under.
    assert_eq!(baseline(702.0, 20.0, 14.0, 4.0), 717.0);
}

#[test]
fn a_cut_line_with_its_ellipsis_fits_the_room_and_a_whole_one_is_left() {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let style = Style::new(Face::Sans, 400.0, 14.0, 20.0);
    let text = "A very long name that cannot fit in the room it was given";
    let whole = fonts.shape(text, &style).width;
    assert!(fonts.fit(text, &style, whole + 1.0).is_none());
    let room = 120.0;
    let (head, tail) = fonts.fit(text, &style, room).expect("it is cut");
    assert!(head.width + tail.width <= room);
    assert!(head.width + tail.width > room - 14.0);
    assert!(head.width < whole);
}

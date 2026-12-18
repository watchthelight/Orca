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

#[test]
fn a_clamped_block_keeps_its_lines_and_cuts_the_last_with_an_ellipsis() {
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let body = Style::new(Face::Sans, 400.0, 14.0, 21.0);
    let long = "Couldn't reach the host. Check the code and both internet connections. Then try \
                again in a little while, or ask the host for a new code or link to join with.";
    let width = 150.0;
    let whole = fonts.wrap(long, &body, width);
    assert!(whole.len() > 3, "the text is longer than the clamp");
    let (shown, tail) = fonts.clamp(long, &body, width, 3);
    assert_eq!(shown.len(), 3);
    let tail = tail.expect("cut, so an ellipsis follows");
    // The last line and the ellipsis together fit the width; the first lines are the unclamped.
    assert!(shown[2].width + tail.width <= width + 0.01);
    assert_eq!(shown[0].width, whole[0].width);
    // Text that fits in the clamp is left whole, with no ellipsis.
    let (fits, none) = fonts.clamp("Short.", &body, width, 3);
    assert_eq!(fits.len(), 1);
    assert!(none.is_none());
}

#[test]
fn a_line_that_all_but_its_last_character_fits_is_cut_without_a_panic() {
    // The cut is searched among the counts of characters up to all of them. A text whose last
    // character is the only one that does not fit asks for the one before the last, and the
    // search once ran past the end (seen in a Pod with a title of 19 characters, 2026-12-17).
    let fonts = Fonts::new().expect("the shipped fonts are read");
    let style = Style::new(Face::Sans, 400.0, 14.0, 20.0);
    let tail = fonts.shape("\u{2026}", &style).width;
    let mut cut = 0;
    let cyrillic =
        "\u{412}\u{438}\u{440}\u{442}\u{443}\u{430}\u{43b}\u{44c}\u{43d}\u{430}\u{44f} WW";
    for text in ["Piano jazz WWW", "Tanin Jazz MMMMM", cyrillic, "ab"] {
        let last = text.char_indices().last().map_or(0, |(at, _)| at);
        let room = fonts.shape(&text[..last], &style).width + tail;
        if let Some((head, ellipsis)) = fonts.fit(text, &style, room) {
            cut += 1;
            assert!(head.width + ellipsis.width <= room + 1.0 / 128.0);
        }
        let _ = fonts.elide(text, &style, room);
    }
    assert!(cut >= 1, "at least one of the lines is cut");
}

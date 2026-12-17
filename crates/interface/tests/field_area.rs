// <wtl> project: orca | file: crates/interface/tests/field_area.rs | author: watchthelight </wtl>
//! How a text area (`Field::area`) breaks its text into the lines it shows.

use orca_interface::field::Field;
use orca_interface::theme::text;
use orca_ui::text::Fonts;

fn lines(text_in: &str, room: f32) -> Option<Vec<String>> {
    let fonts = Fonts::new().expect("fonts");
    let field = Field::area(text_in);
    Some(
        field
            .wrap(&fonts, &text::BODY, room)
            .into_iter()
            .map(|(a, b)| text_in[a..b].to_owned())
            .collect(),
    )
}

#[test]
fn a_hard_break_ends_a_line_and_a_trailing_one_opens_another() {
    let Some(got) = lines("one\ntwo\n", 400.0) else { return };
    assert_eq!(got, ["one\n", "two\n", ""]);
}

#[test]
fn a_line_too_long_breaks_before_the_word_that_does_not_fit() {
    let Some(got) = lines("alpha beta gamma delta", 90.0) else { return };
    assert!(got.len() >= 2, "{got:?}");
    assert_eq!(got.concat(), "alpha beta gamma delta");
    // Every line but the last ends after a space: it hangs at the line's end.
    for line in &got[..got.len() - 1] {
        assert!(line.ends_with(' '), "{got:?}");
    }
}

#[test]
fn an_empty_area_has_one_empty_line() {
    let Some(got) = lines("", 400.0) else { return };
    assert_eq!(got, [""]);
}

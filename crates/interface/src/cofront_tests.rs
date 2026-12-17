// <wtl> project: orca | file: crates/interface/src/cofront_tests.rs | author: watchthelight </wtl>
//! The merged picture's geometry, checked by pixels at known points. The pictures are made up:
//! flat colours with a small square of another colour in the middle, so that where each one
//! lands, and where its middle lands, can be told.

use super::*;
use crate::theme::DARK;

const SIZE: u32 = 200;
const SEAM: f32 = 3.0;
/// How far out a point is taken to read the colour of a slice: away from its middle mark.
const BODY: f32 = 0.85;
const MARK: [u8; 3] = [255, 255, 255];
const COLOURS: [[u8; 3]; 6] =
    [[220, 30, 30], [30, 200, 40], [40, 60, 230], [230, 200, 20], [30, 200, 210], [200, 40, 200]];

fn fonts() -> Fonts {
    Fonts::new().expect("the fonts are in the program")
}

/// A 64 by 64 picture of one colour with a 4 by 4 mark of white in the middle.
fn flat(rgb: [u8; 3]) -> Picture {
    let mut rgba = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let mark = (30..34).contains(&x) && (30..34).contains(&y);
            let c = if mark { MARK } else { rgb };
            rgba.extend([c[0], c[1], c[2], 255]);
        }
    }
    Picture { width: 64, height: 64, rgba }
}

fn slice(at: usize) -> Slice {
    Slice { name: format!("Member {at}"), hue: 40.0 * at as f64, picture: Some(flat(COLOURS[at])) }
}

fn slices(count: usize) -> Vec<Slice> {
    (0..count).map(slice).collect()
}

fn made(count: usize) -> Composed {
    compose(&slices(count), SIZE, SEAM, &fonts()).expect("a picture")
}

fn at(picture: &Composed, x: f32, y: f32) -> [u8; 4] {
    let (x, y) =
        ((x.floor() as u32).min(picture.size - 1), (y.floor() as u32).min(picture.size - 1));
    let i = ((y * picture.size + x) * 4) as usize;
    [picture.rgba[i], picture.rgba[i + 1], picture.rgba[i + 2], picture.rgba[i + 3]]
}

/// The point `distance` of the radius from the centre, towards `angle`.
fn toward(angle: f32, distance: f32) -> (f32, f32) {
    let r = SIZE as f32 / 2.0;
    let (dx, dy) = direction(angle);
    (r + dx * r * distance, r + dy * r * distance)
}

fn near(got: [u8; 4], want: [u8; 3], tolerance: i32) -> bool {
    got[3] == 255 && (0..3).all(|c| (i32::from(got[c]) - i32::from(want[c])).abs() <= tolerance)
}

fn dark() -> [u8; 3] {
    [(DARK >> 16) as u8, (DARK >> 8) as u8, DARK as u8]
}

#[test]
fn every_direction_belongs_to_one_wedge_and_the_wedges_are_equal() {
    for count in 2..=6 {
        let layout = cut(count);
        let shown = count.min(4);
        assert_eq!(layout.wedges.len(), shown);
        assert_eq!(layout.rays.len(), if count == 2 { 2 } else { shown });
        for tenth in 0..3600 {
            let angle = tenth as f32 / 10.0 + 0.05;
            let holding = layout.wedges.iter().filter(|wedge| wedge.holds(angle)).count();
            assert_eq!(holding, 1, "{count} members, direction {angle}");
        }
        let width = 360.0 / shown as f32;
        for wedge in &layout.wedges {
            assert!((wedge.to - wedge.from - width).abs() < 1e-3, "{count}: {wedge:?}");
        }
    }
    assert_eq!(cut(1).rays.len(), 0);
    assert_eq!(cut(0).wedges.len(), 1);
}

#[test]
fn five_or_more_are_cut_as_four_and_the_rest_are_a_count() {
    assert_eq!(cut(5), cut(4));
    assert_eq!(cut(9), cut(4));
    assert_eq!(badge_text(1), None);
    assert_eq!(badge_text(4), None);
    assert_eq!(badge_text(5).as_deref(), Some("+1"));
    assert_eq!(badge_text(6).as_deref(), Some("+2"));
    assert_eq!(badge_text(14).as_deref(), Some("+10"));
}

#[test]
fn two_are_cut_by_one_diagonal_from_the_top_left_to_the_bottom_right() {
    let two = made(2);
    // The first is above and right of the cut, the second below and left of it.
    let (x, y) = toward(315.0, BODY);
    assert!(near(at(&two, x, y), COLOURS[0], 6), "upper right");
    let (x, y) = toward(135.0, BODY);
    assert!(near(at(&two, x, y), COLOURS[1], 6), "lower left");
    // The seam runs along the diagonal both ways, and not along the other one.
    for angle in [45.0, 225.0] {
        let (x, y) = toward(angle, 0.6);
        assert!(near(at(&two, x, y), dark(), 6), "the cut at {angle}");
    }
    for angle in [135.0, 315.0] {
        let (x, y) = toward(angle, 0.6);
        assert!(!near(at(&two, x, y), dark(), 30), "no cut at {angle}");
    }
    // The top left corner of the circle's box is on the cut's line, and so is the bottom right.
    let (x, y) = toward(225.0, 0.9);
    assert!(near(at(&two, x, y), dark(), 6));
}

#[test]
fn three_are_a_y_with_its_stem_down() {
    let three = made(3);
    // Wedges: top, lower right, lower left, in the order of the members.
    for (member, angle) in [(0, 270.0), (1, 30.0), (2, 150.0)] {
        let (x, y) = toward(angle, BODY);
        assert!(near(at(&three, x, y), COLOURS[member], 6), "member {member}");
    }
    // The three seams: down (the stem), up and left, up and right.
    for angle in [90.0, 210.0, 330.0] {
        let (x, y) = toward(angle, 0.6);
        assert!(near(at(&three, x, y), dark(), 6), "the seam at {angle}");
    }
    // Straight up is not a seam: that is the middle of the top wedge.
    let (x, y) = toward(270.0, 0.6);
    assert!(!near(at(&three, x, y), dark(), 30));
}

#[test]
fn four_are_an_x() {
    let four = made(4);
    for (member, angle) in [(0, 270.0), (1, 0.0), (2, 90.0), (3, 180.0)] {
        let (x, y) = toward(angle, BODY);
        assert!(near(at(&four, x, y), COLOURS[member], 6), "member {member}");
    }
    for angle in [45.0, 135.0, 225.0, 315.0] {
        let (x, y) = toward(angle, 0.6);
        assert!(near(at(&four, x, y), dark(), 6), "the seam at {angle}");
    }
}

#[test]
fn five_or_more_keep_the_first_four_and_add_a_badge() {
    let four = made(4);
    let five = made(5);
    let six = made(6);
    for (member, angle) in [(0, 270.0), (1, 0.0), (2, 90.0), (3, 180.0)] {
        let (x, y) = toward(angle, BODY);
        assert!(near(at(&five, x, y), COLOURS[member], 6), "five, member {member}");
        assert!(near(at(&six, x, y), COLOURS[member], 6), "six, member {member}");
    }
    // The fifth and sixth members are not drawn as slices: only the badge tells.
    let differs = |a: &Composed, b: &Composed| a.rgba != b.rgba;
    assert!(differs(&four, &five) && differs(&five, &six));
    // The badge is dark with light writing, on the rim at the lower right.
    let (bx, by) = toward(45.0, 0.52);
    assert!(near(at(&five, bx - 20.0, by - 20.0), dark(), 6), "the badge is dark");
    let light = |picture: &Composed| {
        let mut count = 0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (dx, dy) = (x as f32 - bx, y as f32 - by);
                if dx * dx + dy * dy < 24.0 * 24.0 {
                    let p = at(picture, x as f32, y as f32);
                    if p[0] > 180 && p[1] > 180 && p[2] > 150 && p[3] == 255 {
                        count += 1;
                    }
                }
            }
        }
        count
    };
    assert!(light(&five) > 20, "the writing of the badge is there: {}", light(&five));
    // Nothing of the four's slices is that light there, so the four has no writing.
    assert_eq!(light(&four), 0);
}

#[test]
fn the_picture_is_a_circle_with_nothing_outside_it() {
    for count in 1..=6 {
        let picture = made(count);
        for (x, y) in [(0.0, 0.0), (199.0, 0.0), (0.0, 199.0), (199.0, 199.0), (4.0, 20.0)] {
            assert_eq!(at(&picture, x, y)[3], 0, "{count} members, corner {x},{y}");
        }
        let (x, y) = toward(270.0, 0.8);
        assert_eq!(at(&picture, x, y)[3], 255, "{count} members, inside");
    }
}

#[test]
fn a_seam_is_as_wide_as_asked_and_grows_with_the_scale() {
    assert!((seam_width(1.0) - 1.5).abs() < f32::EPSILON);
    assert!((seam_width(1.5) - 2.25).abs() < f32::EPSILON);
    assert!((seam_width(2.0) - 3.0).abs() < f32::EPSILON);
    assert!((seam_width(0.0) - 1.5).abs() < f32::EPSILON, "never thinner than at 1x");
    // On the row a fifth of the way down, the X's diagonal crosses at the middle and the dark
    // run there is the seam's width over the sine of the slant: 3 / sin 45 degrees is 4.2.
    let width_of = |seam: f32| {
        let picture = compose(&slices(4), SIZE, seam, &fonts()).expect("a picture");
        let y = 60.5;
        (0..SIZE).filter(|x| near(at(&picture, *x as f32 + 0.5, y), dark(), 40)).count()
    };
    let (thin, thick) = (width_of(1.5), width_of(6.0));
    assert!((2..=7).contains(&thin), "{thin}");
    assert!((12..=19).contains(&thick), "{thick}");
}

#[test]
fn each_face_is_centred_on_the_centroid_of_its_slice() {
    // The centroid of a half disc of radius 100 is 4 r / (3 pi) from the middle.
    let half = area(&cut(2).wedges[0], SIZE).expect("an area");
    let want = (
        100.0 + 42.44 * 315.0_f32.to_radians().cos(),
        100.0 + 42.44 * 315.0_f32.to_radians().sin(),
    );
    assert!((half.centroid.0 - want.0).abs() < 1.0 && (half.centroid.1 - want.1).abs() < 1.0);
    // A 120 degree sector's is 4 r sin 60 / (3 * 2 pi / 3) = 55.1, a quarter's 60.0.
    let third = area(&cut(3).wedges[0], SIZE).expect("an area");
    assert!(
        (third.centroid.0 - 100.0).abs() < 1.0 && (third.centroid.1 - (100.0 - 55.1)).abs() < 1.0
    );
    let quarter = area(&cut(4).wedges[1], SIZE).expect("an area");
    assert!((quarter.centroid.0 - 160.0).abs() < 1.0 && (quarter.centroid.1 - 100.0).abs() < 1.0);
    // The middle of each picture, its white mark, lands there.
    for count in 2..=4 {
        let picture = made(count);
        for (member, wedge) in cut(count).wedges.iter().enumerate() {
            let centroid = area(wedge, SIZE).expect("an area").centroid;
            let got = at(&picture, centroid.0, centroid.1);
            assert!(near(got, MARK, 4), "{count} members, member {member}: {got:?}");
        }
    }
    // The square a picture is drawn into covers all of its slice.
    for count in 2..=4 {
        for wedge in &cut(count).wedges {
            let area = area(wedge, SIZE).expect("an area");
            let square = cover_square(&area);
            assert!(square.left <= area.bounds.0 && square.top <= area.bounds.1);
            assert!(square.right >= area.bounds.2 && square.bottom >= area.bounds.3);
            assert!((square.width() - square.height()).abs() < 1e-3);
        }
    }
}

#[test]
fn a_member_without_a_picture_has_the_initial_on_the_soft_colour() {
    let mut list = slices(3);
    list[1] = Slice { name: "zed".into(), hue: 200.0, picture: None };
    let picture = compose(&list, SIZE, SEAM, &fonts()).expect("a picture");
    let [r, g, b] = crate::sky::oklch(0.73, 0.045, 200.0);
    // Away from the letter, in the lower right wedge, the colour of the avatar's disc.
    let (x, y) = toward(30.0, 0.85);
    assert!(near(at(&picture, x, y), [r, g, b], 3), "{:?}", at(&picture, x, y));
    // The letter is drawn at the slice's centroid, in the ink of the avatar: some pixels there
    // are darker than the disc.
    let centroid = area(&cut(3).wedges[1], SIZE).expect("an area").centroid;
    let mut darker = 0;
    for dy in -20..20 {
        for dx in -20..20 {
            let p = at(&picture, centroid.0 + dx as f32, centroid.1 + dy as f32);
            if i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
                < i32::from(r) + i32::from(g) + i32::from(b) - 150
            {
                darker += 1;
            }
        }
    }
    assert!(darker > 20, "the letter: {darker}");
    // The others keep their pictures.
    let (x, y) = toward(270.0, BODY);
    assert!(near(at(&picture, x, y), COLOURS[0], 6));
}

#[test]
fn the_same_members_in_the_same_order_make_the_same_picture_and_another_order_another() {
    let again = made(3);
    assert_eq!(made(3), again);
    let mut swapped = slices(3);
    swapped.swap(0, 1);
    let other = compose(&swapped, SIZE, SEAM, &fonts()).expect("a picture");
    assert_ne!(other, again);
    // The first of the swapped list is on top, where the first was.
    let (x, y) = toward(270.0, BODY);
    assert!(near(at(&other, x, y), COLOURS[1], 6));
    // The third slice stays where it was.
    let (x, y) = toward(150.0, BODY);
    assert!(near(at(&other, x, y), COLOURS[2], 6));
}

#[test]
fn nothing_to_draw_is_no_picture() {
    assert!(compose(&[], SIZE, SEAM, &fonts()).is_none());
    assert!(compose(&slices(2), 0, SEAM, &fonts()).is_none());
}

#[test]
fn one_member_fills_the_circle_without_a_seam() {
    let one = made(1);
    let (x, y) = toward(45.0, BODY);
    assert!(near(at(&one, x, y), COLOURS[0], 6));
    let got = at(&one, 100.0, 100.0);
    assert!(near(got, MARK, 4), "the mark is in the middle: {got:?}");
}

#[test]
fn the_sent_size_and_seam_agree_with_the_picture_every_avatar_is() {
    assert_eq!(SENT_SIZE, 96);
    assert!((seam_width(SENT_SCALE) - 3.0).abs() < f32::EPSILON);
}

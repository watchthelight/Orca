// <wtl> project: orca | file: crates/interface/src/lab/cofront.rs | author: watchthelight </wtl>
//! The laboratory's states of the merged picture of members who front together
//! (docs/decisions/0027-liminal-profile-sync.md): `cofront-<count>-<place>`, with the place one of
//! `seat` (the invitation's seats), `chat` (the people row and Pod Chat) or `friends` (Friends).
//! The pictures are drawn here, as made-up heads on flat colors: no member's own picture is in
//! the repository. The sixth fronter of `cofront-6-*` has no picture, so the state shows the
//! initial on its color in its slice.

use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::cofront::{self, Picture, Slice};
use crate::controls::Ui;
use crate::field::Field;
use crate::pod::{Faces, PodView};
use crate::screens::friends;
use crate::screens::invite;
use crate::sky::{painted, sky_at};
use crate::theme::Theme;

/// What a state of this file shows, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Seat,
    Chat,
    Friends,
}

/// The count and the place of a state of this file.
pub fn parse(state: &str) -> Option<(usize, Place)> {
    let rest = state.strip_prefix("cofront-")?;
    let (count, place) = rest.split_once('-')?;
    let place = match place {
        "seat" => Place::Seat,
        "chat" => Place::Chat,
        "friends" => Place::Friends,
        _ => return None,
    };
    let count: usize = count.parse().ok()?;
    (1..=8).contains(&count).then_some((count, place))
}

/// Whether the state is one of the Pod's with the chat open.
pub fn is_chat(state: &str) -> bool {
    matches!(parse(state), Some((_, Place::Chat)))
}

/// The made-up members: name, the color of the picture's ground, the skin and the hair.
/// A made-up member: the name and the colors of the head.
struct Made {
    name: &'static str,
    ground: [u8; 3],
    skin: [u8; 3],
    hair: [u8; 3],
}

const fn made(name: &'static str, ground: [u8; 3], skin: [u8; 3], hair: [u8; 3]) -> Made {
    Made { name, ground, skin, hair }
}

const MEMBERS: [Made; 8] = [
    made("Ada", [64, 128, 140], [236, 190, 160], [70, 40, 30]),
    made("Bram", [128, 80, 130], [200, 150, 110], [30, 30, 40]),
    made("Cyd", [200, 150, 60], [150, 100, 70], [20, 20, 20]),
    made("Dov", [70, 90, 150], [240, 205, 180], [190, 140, 60]),
    made("Edda", [190, 90, 110], [120, 80, 55], [40, 25, 20]),
    made("Fen", [110, 140, 90], [225, 175, 140], [140, 60, 40]),
    made("Gil", [90, 90, 100], [210, 170, 140], [60, 60, 70]),
    made("Hux", [160, 110, 90], [175, 125, 95], [25, 25, 30]),
];

/// A made-up head and shoulders on a flat ground, 96 pixels square, as straight RGBA.
fn portrait(at: usize) -> Picture {
    let Made { ground, skin, hair, .. } = MEMBERS[at % MEMBERS.len()];
    let mut surface = sk::surfaces::raster_n32_premul((96, 96)).expect("a surface");
    let canvas = surface.canvas();
    let paint = |rgb: [u8; 3]| {
        let mut p =
            sk::Paint::new(sk::Color4f::from(sk::Color::from_rgb(rgb[0], rgb[1], rgb[2])), None);
        p.set_anti_alias(true);
        p
    };
    canvas.clear(sk::Color::from_rgb(ground[0], ground[1], ground[2]));
    // Shoulders, the neck, the head, the hair over its top, and two eyes.
    canvas.draw_oval(sk::Rect::from_xywh(14.0, 66.0, 68.0, 50.0), &paint([240, 236, 230]));
    canvas.draw_rect(sk::Rect::from_xywh(42.0, 52.0, 12.0, 20.0), &paint(skin));
    canvas.draw_oval(sk::Rect::from_xywh(32.0, 20.0, 32.0, 38.0), &paint(skin));
    canvas.draw_arc(sk::Rect::from_xywh(30.0, 16.0, 36.0, 34.0), 180.0, 180.0, true, &paint(hair));
    canvas.draw_circle((42.0, 41.0), 2.2, &paint([30, 30, 40]));
    canvas.draw_circle((54.0, 41.0), 2.2, &paint([30, 30, 40]));
    let info = sk::ImageInfo::new((96, 96), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let mut rgba = vec![0u8; 96 * 96 * 4];
    assert!(surface.read_pixels(&info, &mut rgba, 96 * 4, (0, 0)));
    Picture { width: 96, height: 96, rgba }
}

fn image_of(width: i32, height: i32, rgba: &[u8]) -> Option<sk::Image> {
    let info =
        sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    sk::images::raster_from_data(&info, sk::Data::new_copy(rgba), width as usize * 4)
}

/// A picture file decoded to straight RGBA, or `None` when it is not a picture.
fn decoded(bytes: &[u8]) -> Option<Picture> {
    let image = sk::Image::from_encoded(sk::Data::new_copy(bytes))?;
    let (width, height) = (image.width(), image.height());
    let mut surface = sk::surfaces::raster_n32_premul((width, height))?;
    surface.canvas().draw_image(&image, (0, 0), None);
    let info =
        sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    surface.read_pixels(&info, &mut rgba, width as usize * 4, (0, 0)).then_some(Picture {
        width,
        height,
        rgba,
    })
}

/// Development only: `ORCA_DEV_COFRONT_DIR` names a folder (outside the repository) with
/// `names.txt`, one member's name a line, and `<n>.png`, the picture of member n (a member
/// with no file has the initial on a color). The states then draw those members instead of the
/// made-up heads, for a look at real pictures. The `liminal-live` example of orca-app saves
/// the pictures as `<n>.webp`; this build of Skia has no WebP decoder, so convert them to PNG
/// first. `None` when the variable is unset or the folder has fewer than `count` names.
fn real_slices(count: usize) -> Option<Vec<Slice>> {
    let dir = std::path::PathBuf::from(std::env::var_os("ORCA_DEV_COFRONT_DIR")?);
    let names = std::fs::read_to_string(dir.join("names.txt")).ok()?;
    let names: Vec<&str> = names.lines().collect();
    if names.len() < count {
        return None;
    }
    Some(
        (0..count)
            .map(|at| Slice {
                name: names[at].into(),
                hue: 50.0 * at as f64 + 20.0,
                picture: std::fs::read(dir.join(format!("{at}.png")))
                    .ok()
                    .and_then(|bytes| decoded(&bytes)),
            })
            .collect(),
    )
}

/// The slices of `count` made-up members in order; the sixth has no picture.
pub fn slices(count: usize) -> Vec<Slice> {
    if let Some(real) = real_slices(count) {
        return real;
    }
    (0..count)
        .map(|at| Slice {
            name: MEMBERS[at % MEMBERS.len()].name.into(),
            hue: 50.0 * at as f64 + 20.0,
            picture: (count != 6 || at != 2).then(|| portrait(at)),
        })
        .collect()
}

/// The merged picture of `count` members as the program sends it (96 pixels, the seams of a
/// scale of 2), as an image.
pub fn merged(count: usize, fonts: &Fonts) -> Option<sk::Image> {
    let slices = slices(count);
    let made = cofront::compose(
        &slices,
        cofront::SENT_SIZE,
        cofront::seam_width(cofront::SENT_SCALE),
        fonts,
    )?;
    image_of(made.size as i32, made.size as i32, &made.rgba)
}

/// The pictures the Pod's people have in a state: this side (seat 0) is the merged picture, the
/// first guest has a plain head.
pub fn dress(view: &mut PodView, fonts: &Fonts, state: &str) {
    let Some((count, _)) = parse(state) else { return };
    let mut faces = Faces::default();
    if let Some(image) = merged(count, fonts) {
        faces.0.insert(0, image);
    }
    let single = portrait(3);
    if let Some(image) = image_of(single.width, single.height, &single.rgba) {
        faces.0.insert(1, image);
    }
    view.faces = faces;
}

/// The whole window in a state of the seats or of Friends, or `None` for any other state (the
/// chat's is the Pod's, `lab::pod`).
pub fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    let (count, place) = parse(state)?;
    let sky = sky_at(elevation);
    let mut ui = Ui { fonts, theme: Theme::of(&sky), frame };
    let (screen, bar_actions) = match place {
        Place::Seat => {
            let mut view = super::fixture("playing");
            dress(&mut view, fonts, state);
            let actions = invite::bar_actions(&mut ui, &view);
            (invite::invite(&mut ui, &view, None), actions)
        }
        Place::Friends => {
            let mut view = super::settings::lab_friends();
            if let Some(first) = view.friends.first_mut() {
                first.person.picture = merged(count, fonts);
                first.person.id = "lab-friend".into();
            }
            (friends::friends(&mut ui, &view, &mut Field::new("")), Vec::new())
        }
        Place::Chat => return None,
    };
    let bar = crate::chrome::title_bar(&mut ui, elevation, bar_actions);
    Some(crate::chrome::window(painted(&sky, None), screen, Some(bar)))
}

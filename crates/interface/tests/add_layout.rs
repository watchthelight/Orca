// <wtl> project: orca | file: crates/interface/tests/add_layout.rs | author: watchthelight </wtl>
//! Fading between Add tracks pages must leave the rows in their final positions.

use std::rc::Rc;

use orca_interface::controls::Ui;
use orca_interface::field::Field;
use orca_interface::screens::pod::add::{Add, Done, Leaving, Row, Tab, add, keys};
use orca_interface::screens::pod::found::{BarLeft, Part, Picture, ShelfRow};
use orca_interface::sky::sky_at;
use orca_interface::theme::Theme;
use orca_ui::anim::Tweens;
use orca_ui::text::Fonts;
use orca_ui::tree::Tree;
use orca_ui::window::Frame;

fn layout(
    fonts: &Fonts,
    width: f32,
    tab: Tab,
    parts: &[Part],
    arriving: f32,
    leaving: Option<f32>,
) -> Tree {
    let size = (width, 640.0);
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(fonts, &mut tweens, size, 1.0, &mut commands);
    let mut ui = Ui { fonts, theme: Theme::of(&sky_at(30.0)), frame: &mut frame };
    let parts = Rc::new(parts.to_vec());
    let mut root = add(
        &mut ui,
        Add {
            tab,
            search: &mut Field::new(""),
            note: &mut Field::new(""),
            library: true,
            notes: true,
            room: width,
            opened: (tab == Tab::Library).then(|| "Playlist".into()),
            said: None,
            body: if leaving.is_some() { Rc::default() } else { parts.clone() },
            leaving: leaving.map(|width| Leaving {
                parts,
                width: Some(width),
                shift: 0.0,
                opacity: 0.5,
            }),
            arriving,
            hint: None,
            chip: None,
            results: 0,
        },
    );
    // The Pod panel normally sets the width of this grid.
    root.style.size.width = orca_ui::tree::taffy::prelude::length(width);
    let mut tree = Tree::new(root).expect("build Add tracks");
    tree.layout(fonts, width, size.1).expect("layout Add tracks");
    tree
}

#[test]
fn add_tracks_keeps_rows_in_place_through_the_crossfade() {
    let fonts = Fonts::new().expect("fonts");
    let tracks = |count| Part::Tracks {
        rows: vec![Row::plain("Song", "Artist", "3:00", None, Done::Nothing); count].into(),
        dim: false,
    };
    let bar = Part::Bar {
        left: BarLeft::Note("Playlist, By Spotify".into()),
        all: Some(false),
        why: None,
    };
    let artists = Part::Shelves {
        rows: vec![ShelfRow {
            picture: Picture::Round(None),
            name: "Artist".into(),
            fade: 1.0,
            by: None,
        }],
        base: keys::FOUND_ARTISTS,
        dim: false,
    };
    for (tab, parts, section) in [
        (Tab::Library, vec![bar.clone(), tracks(2)], "add-bar"),
        (Tab::Library, vec![bar, tracks(20)], "add-bar"),
        (Tab::Search, vec![Part::Group("Tracks".into()), tracks(2), artists], "shelf"),
    ] {
        for width in [360.0, 640.0] {
            let settled = layout(&fonts, width, tab, &parts, 1.0, None);
            let previous = settled.find("add-probe").expect("content").width();
            for (opacity, leaving) in [(0.0, None), (0.5, None), (0.5, Some(previous))] {
                let frame = layout(&fonts, width, tab, &parts, opacity, leaving);
                if leaving.is_some() {
                    // The outgoing list cannot reserve a scrollbar on an empty page.
                    assert_eq!(frame.find("add-probe").expect("content").width(), width);
                }
                for name in ["hit", "thumb", "hit-actions", section] {
                    assert_eq!(
                        frame.find(name).expect(name),
                        settled.find(name).expect(name),
                        "{tab:?} {name} at width {width}, opacity {opacity}, leaving {leaving:?}"
                    );
                }
            }
        }
    }
}

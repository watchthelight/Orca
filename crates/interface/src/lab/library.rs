// <wtl> project: orca | file: crates/interface/src/lab/library.rs | author: watchthelight </wtl>
//! The laboratory's states of the add panel with the listener's library in it, over the
//! playing fixture, with this side's service Spotify (`add&reach=spotify` in 2.5.6's
//! laboratory) and made-up answers from `apps/desktop/fixtures/library.json`, the same file
//! `scripts/ab/extra/add.mjs` answers the page's calls from:
//!
//! `add-library` (the tab), `add-liked`, `add-playlist` and `add-artist` (one opened in
//! place), `add-found` (a search with albums and artists), `add-menu` (the way into a
//! playlist open on a row), `add-chip` (the chip after a like) and `add-said` (a like that
//! the service refused). Each is what a person sees after pressing what the entry of the same
//! name in `add.mjs` presses.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use orca_ui::sk;
use orca_ui::tree::Node;
use serde::Deserialize;

use super::pod::cover_of;
use crate::controls::Ui;
use crate::field::Field;
use crate::pod::{PodView, ProviderRef, Track};
use crate::screens::pod::BAR;
use crate::screens::pod::add::{self, Add, Done, Row, Tab};
use crate::screens::pod::art::Cover;
use crate::screens::pod::found::{Has, Mark, Part, says};
use crate::screens::pod::library::{
    self, ArtistRef, Extras, Hit, Library, Opened, OpenedArtist, Results, Shelf, ShelfPage, extras,
};
use crate::screens::pod::panel::room;

const FILE: &str = include_str!("../../../../apps/desktop/fixtures/library.json");

/// The states this file builds.
pub fn wanted(state: &str) -> bool {
    matches!(
        state,
        "add-library"
            | "add-liked"
            | "add-playlist"
            | "add-artist"
            | "add-found"
            | "add-menu"
            | "add-chip"
            | "add-said"
    )
}

#[derive(Deserialize)]
struct Made {
    title: String,
    artists: Vec<String>,
    duration_ms: u64,
}

#[derive(Deserialize)]
struct FoundIds {
    tracks: Vec<String>,
    albums: Vec<String>,
    artists: Vec<ArtistRef>,
}

#[derive(Deserialize)]
struct ArtistIds {
    artist: ArtistRef,
    top: Vec<String>,
    albums: Vec<String>,
}

#[derive(Deserialize)]
struct Answers {
    tracks: HashMap<String, Made>,
    playlists: ShelfPage,
    albums: ShelfPage,
    albums_more: ShelfPage,
    liked: Vec<String>,
    shelf_tracks: HashMap<String, Vec<String>>,
    find: HashMap<String, FoundIds>,
    artist: HashMap<String, ArtistIds>,
}

impl Answers {
    fn read() -> Self {
        serde_json::from_str(FILE).unwrap_or_else(|error| panic!("library.json: {error}"))
    }

    /// A track as the service answers it: its id on the service, and nothing else it had to say.
    fn hit(&self, id: &str) -> Hit {
        let made = &self.tracks[id];
        Hit {
            track: Track {
                title: made.title.clone(),
                artists: made.artists.clone(),
                duration_ms: made.duration_ms,
                refs: vec![ProviderRef { provider: "spotify".into(), id: id.into() }],
                ..Track::default()
            },
            artwork: None,
        }
    }

    fn hits(&self, ids: &[String]) -> Vec<Hit> {
        ids.iter().map(|id| self.hit(id)).collect()
    }

    fn shelf(&self, id: &str) -> Shelf {
        [&self.playlists.items, &self.albums.items, &self.albums_more.items]
            .into_iter()
            .flatten()
            .find(|shelf| shelf.id == id)
            .cloned()
            .unwrap_or_else(|| panic!("library.json has no shelf {id}"))
    }

    fn shelves(&self, ids: &[String]) -> Vec<Shelf> {
        ids.iter().map(|id| self.shelf(id)).collect()
    }
}

/// `hsl()` as the style sheet writes it, as an sRGB colour.
fn hsl(h: f32, s: f32, l: f32) -> sk::Color4f {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let byte = |v: f32| ((v + m) * 255.0).round() / 255.0;
    sk::Color4f::new(byte(r), byte(g), byte(b), 1.0)
}

/// The laboratory's cover of a title (lab/art/index.ts, `made`): two flat shapes in a hue the
/// title picks, 600 by 600 and drawn at the size shown.
fn made_cover(title: &str) -> Cover {
    let mut hue: u32 = 0;
    for letter in title.chars() {
        hue = (hue * 31 + letter as u32) % 360;
    }
    Cover::new(move |canvas, rect| {
        canvas.save();
        canvas.clip_rect(rect, None, true);
        canvas.translate((rect.left, rect.top));
        canvas.scale((rect.width() / 600.0, rect.height() / 600.0));
        let h = hue as f32;
        let mut paint = sk::Paint::new(hsl(h, 0.30, 0.36), None);
        paint.set_anti_alias(true);
        canvas.draw_rect(sk::Rect::from_xywh(0.0, 0.0, 600.0, 600.0), &paint);
        paint.set_color4f(hsl((h + 40.0) % 360.0, 0.44, 0.64), None);
        canvas.draw_circle(((180 + hue % 240) as f32, (210 + hue % 150) as f32), 150.0, &paint);
        paint.set_color4f(hsl(h, 0.34, 0.22), None);
        canvas.draw_rect(sk::Rect::from_xywh(0.0, 440.0, 600.0, 160.0), &paint);
        canvas.restore();
    })
}

/// The cover the laboratory gives a title: the test cover of one of the six, a made one for
/// any other, and none for the one that has none.
fn lab_cover(title: &str) -> Option<Cover> {
    if title == "Harbour lights" {
        return None;
    }
    Some(cover_of(title).unwrap_or_else(|| made_cover(title)))
}

/// What the Pod's people say of a track, as the laboratory's own answers do (lab/pod.svelte.ts,
/// `answerLater`): this side's service has every track, the others' lack one in five and have
/// another version of one in five, which of them follows from the title and the seat, and the
/// last seat of a Pod of four or more never answers.
fn has_of(title: &str, seat: u8, you: u8, seats: usize, last: u8) -> Has {
    if seat == you {
        return Has::Yes;
    }
    if seats >= 4 && seat == last {
        return Has::Unknown;
    }
    let weight: u32 = title.encode_utf16().map(u32::from).sum();
    match (weight + u32::from(seat) * 3) % 5 {
        0 => Has::No,
        1 => Has::Other,
        _ => Has::Yes,
    }
}

/// The marks of a row: everyone in the Pod, this side first, each by what they answered, or
/// not known for a row that is not on show (nobody was asked about it).
fn marks_of(view: &PodView, title: &str, asked: bool) -> (Vec<Mark>, String) {
    let mut people: Vec<_> = view.host.iter().chain(view.guests.iter()).collect();
    people.sort_by_key(|person| (person.id != view.you, person.id));
    let last = view.guests.last().map_or(0, |guest| guest.id);
    let seats = people.len();
    let list: Vec<Mark> = people
        .iter()
        .map(|person| Mark {
            name: person.name.clone(),
            hue: person.avatar.hue,
            has: if asked { has_of(title, person.id, view.you, seats, last) } else { Has::Unknown },
            you: person.id == view.you,
            picture: None,
        })
        .collect();
    let said = says(&list);
    (list, said)
}

/// How the rows of tracks stand.
struct Tracks<'a> {
    view: &'a PodView,
    /// The ids of tracks the listener liked, among those read.
    liked: &'a HashSet<String>,
    /// The names of the playlists tracks can be added to.
    editable: Rc<[String]>,
    menu: Option<usize>,
    /// How many rows, from the first, are on show: the others were not asked about.
    visible: usize,
    /// The only tracks the page asks about, by id. 2.5.6 asks about the rows of the search's
    /// results (and a search remembered while a list is open), never about those of an opened
    /// playlist, album or Liked Songs: the list is filled in place, which its question does not
    /// watch (AddTracks.svelte, the effect above `onShow`). None: all.
    asks: Option<Vec<String>>,
}

fn rows(hits: &[Hit], t: &Tracks) -> Vec<Row> {
    hits.iter()
        .enumerate()
        .map(|(index, hit)| {
            let title = &hit.track.title;
            let id = hit.track.refs.first().map(|r| r.id.clone()).unwrap_or_default();
            let clock = crate::screens::pod::words::clock(hit.track.duration_ms);
            let mut row = Row::plain(
                title,
                &hit.track.artists.join(", "),
                &clock,
                lab_cover(title),
                Done::Nothing,
            );
            extras(
                &mut row,
                &Extras {
                    liked: Some(t.liked.contains(&id)),
                    heart_room: true,
                    plus_room: true,
                    playlists: Some(Rc::clone(&t.editable)),
                    menu_open: t.menu == Some(index),
                },
            );
            let asked = index < t.visible && t.asks.as_ref().is_none_or(|only| only.contains(&id));
            row.marks = Some(marks_of(t.view, title, asked));
            row
        })
        .collect()
}

/// The shelves and artists, with the cover the laboratory gives their names.
fn named(mut shelves: Vec<Shelf>) -> Vec<Shelf> {
    for shelf in &mut shelves {
        shelf.artwork = Some(shelf.name.clone());
    }
    shelves
}

fn cover_by_name(address: &str) -> Option<Cover> {
    lab_cover(address)
}

/// How many rows of a list that begins `top` pixels down the list are asked about: those whose
/// marks (18 pixels tall, 19 down their row of 56) begin above the list's bottom.
fn on_show(top: f32, height: f32) -> usize {
    (0..).take_while(|i| top + 56.0 * *i as f32 + 19.0 < height).count()
}

/// The panel in one of the states.
pub fn panel(ui: &mut Ui, view: &PodView, state: &str) -> Node {
    let answers = Answers::read();
    let (width, main_h) = room(ui, BAR);
    let liked: HashSet<String> = answers.liked.iter().cloned().collect();
    let editable: Rc<[String]> = answers
        .playlists
        .items
        .iter()
        .filter(|shelf| shelf.editable)
        .map(|shelf| shelf.name.clone())
        .collect();
    let mut search = Field::new("");
    let mut note = Field::new("");
    let mut tab = Tab::Search;
    let mut opened = None;
    let mut said = None;
    let mut chip = None;
    let found = &answers.find["blue"];

    // The list's height: the column less the head, the tabs and the field when they are there,
    // the list's margin and the note under it.
    let note_h = 8.0 + 16.0 + 2.0 + 44.0 + 4.0;
    let tabs_h = 8.0 + 32.0;
    let entry_h = 8.0 + 40.0;
    let list_h = |tabs: bool, entry: bool| {
        main_h
            - 40.0
            - if tabs { tabs_h } else { 0.0 }
            - if entry { entry_h } else { 0.0 }
            - 12.0
            - note_h
    };

    let body: Vec<Part> = match state {
        "add-library" => {
            tab = Tab::Library;
            let lib = Library {
                reachable: true,
                service: "Spotify".into(),
                read: true,
                playlists: named(answers.playlists.items.clone()),
                albums: named(answers.albums.items.clone()),
                more_albums: answers.albums.next.is_some(),
                ..Library::default()
            };
            library::library_body(&lib, &cover_by_name)
        }
        "add-liked" | "add-playlist" => {
            let (shelf, ids) = if state == "add-liked" {
                (
                    Shelf { kind: "liked".into(), name: "Liked Songs".into(), ..Shelf::default() },
                    &answers.shelf_tracks["liked:"],
                )
            } else {
                (answers.shelf("p1"), &answers.shelf_tracks["playlist:p1"])
            };
            opened = Some(shelf.name.clone());
            let hits = answers.hits(ids);
            // The bar over the rows: 28 pixels of button and 8 under it.
            let visible = on_show(36.0, list_h(false, false));
            let t = Tracks {
                view,
                liked: &liked,
                editable: Rc::clone(&editable),
                menu: None,
                visible,
                asks: Some(Vec::new()),
            };
            library::shelf_body(Opened { shelf, rows: rows(&hits, &t).into(), ..Opened::default() })
        }
        "add-artist" => {
            let page = &answers.artist["ar1"];
            opened = Some(page.artist.name.clone());
            let hits = answers.hits(&page.top);
            let visible = on_show(28.0, list_h(false, false));
            let asks = Some(found.tracks.clone());
            let t = Tracks {
                view,
                liked: &liked,
                editable: Rc::clone(&editable),
                menu: None,
                visible,
                asks,
            };
            let albums = named(answers.shelves(&page.albums));
            library::artist_body(
                OpenedArtist {
                    rows: rows(&hits, &t).into(),
                    albums,
                    loaded: true,
                    ..OpenedArtist::default()
                },
                &cover_by_name,
            )
        }
        _ => {
            // The search for "blue", answered.
            search = Field::new("blue");
            let mut hits = answers.hits(&found.tracks);
            let mut liked = liked;
            let mut menu = None;
            let mut said_by = None;
            match state {
                "add-menu" => menu = Some(1),
                "add-chip" => {
                    // The second row was liked from its heart.
                    liked.insert("t2".into());
                    chip = Some(("Liked".to_owned(), 600.0));
                }
                "add-said" => said_by = Some("Spotify refused the request.".to_owned()),
                _ => {}
            }
            said = said_by;
            hits.truncate(4);
            // The group heading over the tracks: 16 line, 16 above and 4 under.
            let top = 16.0 + 16.0 + 4.0 + if said.is_some() { 32.0 } else { 0.0 };
            let visible = on_show(top, list_h(true, true));
            let t = Tracks {
                view,
                liked: &liked,
                editable: Rc::clone(&editable),
                menu,
                visible,
                asks: None,
            };
            library::results_body(
                Results {
                    shown: true,
                    rows: rows(&hits, &t).into(),
                    albums: named(answers.shelves(&found.albums)),
                    artists: found
                        .artists
                        .iter()
                        .cloned()
                        .map(|mut person| {
                            person.artwork = Some(person.name.clone());
                            person
                        })
                        .collect(),
                    ..Results::default()
                },
                &cover_by_name,
            )
        }
    };
    add::add(
        ui,
        Add {
            tab,
            search: &mut search,
            note: &mut note,
            library: true,
            notes: view.reactions,
            room: width,
            opened,
            said,
            body: std::rc::Rc::new(body),
            leaving: None,
            arriving: 1.0,
            hint: None,
            chip,
            results: 0,
        },
    )
}

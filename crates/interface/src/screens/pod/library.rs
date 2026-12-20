// <wtl> project: orca | file: crates/interface/src/screens/pod/library.rs | author: watchthelight </wtl>
//! What the add panel's body is made of when the listener's library is in it
//! (pod/AddTracks.svelte, strings/library.ts): the search's results with their albums and
//! artists, the library's shelves, and a playlist, an album, an artist or Liked Songs opened in
//! place. The program keeps what the service answered and the laboratory reads the same answers
//! from a file; both build the parts from these functions, so a picture of the laboratory is of
//! what the program draws.

use std::rc::Rc;

use serde::Deserialize;

use super::add::{Row, Window, keys};
use super::art::Cover;
use super::found::{BarLeft, Heart, Part, Picture, Plus, ShelfRow};
use crate::pod::Track;

/// A playlist, an album, or the liked songs, as the service lists it (`Shelf`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Shelf {
    /// "playlist", "album" or "liked".
    pub kind: String,
    pub id: String,
    pub name: String,
    pub by: Option<String>,
    pub count: Option<u32>,
    pub artwork: Option<String>,
    /// Whether tracks can be added to it.
    pub editable: bool,
}

/// An artist as a search names them (`ArtistRef`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
    pub artwork: Option<String>,
}

/// One track and the address of its cover (`Hit`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hit {
    pub track: Track,
    pub artwork: Option<String>,
}

/// One page of shelves.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ShelfPage {
    pub items: Vec<Shelf>,
    pub next: Option<String>,
}

/// One page of tracks.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrackPage {
    pub items: Vec<Hit>,
    pub next: Option<String>,
}

/// What a search found.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Found {
    pub tracks: Vec<Hit>,
    pub albums: Vec<Shelf>,
    pub artists: Vec<ArtistRef>,
}

/// An artist's page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Artist {
    pub artist: ArtistRef,
    pub top: Vec<Hit>,
    pub albums: Vec<Shelf>,
}

/// The words of the library (strings/library.ts).
pub mod words {
    pub const LIKED: &str = "Liked Songs";
    pub const PLAYLISTS: &str = "Playlists";
    pub const ALBUMS: &str = "Albums";
    pub const ARTISTS: &str = "Artists";
    pub const TRACKS: &str = "Tracks";
    pub const POPULAR: &str = "Popular";
    pub const LOADING: &str = "Loading";
    pub const EMPTY: &str = "Nothing here yet.";
    pub const ADDING_ALL: &str = "Adding";
    pub const ARTIST: &str = "Artist";

    /// `count`: "1 track", "12 tracks".
    pub fn count(count: u32) -> String {
        format!("{count} {}", if count == 1 { "track" } else { "tracks" })
    }

    /// `addedAll`.
    pub fn added_all(count: usize) -> String {
        format!("{count} {} added", if count == 1 { "track" } else { "tracks" })
    }

    /// `addAllPartly`: `why` is the Pod's reason for stopping, in its own words.
    pub fn add_all_partly(added: usize, all: usize, why: Option<&str>) -> String {
        format!(
            "{added} of {all} tracks added.{}",
            why.map_or(String::new(), |why| format!(" {why}"))
        )
    }

    /// `addedTo`: what the chip says after a track went into a playlist.
    pub fn added_to(playlist: &str) -> String {
        format!("Added to {playlist}")
    }

    /// `libraryOff`.
    pub fn library_off(service: &str) -> String {
        format!("Your {service} library shows here when Orca can reach it.")
    }

    /// What the chip says after a like (`confirm.liked`, `confirm.unliked`).
    pub const LIKED_CHIP: &str = "Liked";
    pub const UNLIKED_CHIP: &str = "Removed from liked songs";
}

/// The second line of a shelf: who made it and how many tracks it holds.
pub fn shelf_line(shelf: &Shelf) -> Option<String> {
    let parts: Vec<String> =
        [shelf.by.clone(), shelf.count.map(words::count)].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// A row of shelves.
pub fn shelf_rows(list: &[Shelf], cover: &dyn Fn(&str) -> Option<Cover>) -> Vec<ShelfRow> {
    list.iter()
        .map(|shelf| ShelfRow {
            picture: if shelf.kind == "liked" {
                Picture::Liked
            } else {
                Picture::Square(shelf.artwork.as_deref().and_then(cover))
            },
            name: shelf.name.clone(),
            fade: 1.0,
            by: shelf_line(shelf),
        })
        .collect()
}

/// A row of artists.
pub fn artist_rows(list: &[ArtistRef], cover: &dyn Fn(&str) -> Option<Cover>) -> Vec<ShelfRow> {
    list.iter()
        .map(|person| ShelfRow {
            picture: Picture::Round(person.artwork.as_deref().and_then(cover)),
            name: person.name.clone(),
            fade: 1.0,
            by: Some(words::ARTIST.to_owned()),
        })
        .collect()
}

/// What a track's row says besides its words.
#[derive(Clone, Debug, Default)]
pub struct Extras {
    /// Whether the listener liked it, where that was read.
    pub liked: Option<bool>,
    /// The track has an id on this side's service and the library can be reached: the heart
    /// keeps its room.
    pub heart_room: bool,
    /// The same for the way into a playlist.
    pub plus_room: bool,
    /// The names of the playlists tracks can be added to, once the library was read.
    pub playlists: Option<Rc<[String]>>,
    /// The menu of playlists of this row is open.
    pub menu_open: bool,
}

/// The heart and the way into a playlist of a row, from what is known of it.
pub fn extras(row: &mut Row, e: &Extras) {
    row.heart = match e.liked {
        Some(true) => Heart::On,
        Some(false) => Heart::Off,
        None if e.heart_room => Heart::Room,
        None => Heart::None,
    };
    row.plus = match &e.playlists {
        Some(names) => Plus::Menu { names: Rc::clone(names), open: e.menu_open },
        None if e.plus_room => Plus::Room,
        None => Plus::None,
    };
}

/// What the library tab stands on.
#[derive(Clone, Debug, Default)]
pub struct Library {
    /// The library can be read now.
    pub reachable: bool,
    /// Why not, or why a change failed, in words.
    pub why: Option<String>,
    /// This side's service, as it is named.
    pub service: String,
    /// The shelves were read.
    pub read: bool,
    pub busy: bool,
    pub playlists: Vec<Shelf>,
    pub more_playlists: bool,
    pub albums: Vec<Shelf>,
    pub more_albums: bool,
}

/// The body of the library tab.
pub fn library_body(lib: &Library, cover: &dyn Fn(&str) -> Option<Cover>) -> Vec<Part> {
    if !lib.reachable {
        let said = lib.why.clone().unwrap_or_else(|| words::library_off(&lib.service));
        return vec![Part::Line(said)];
    }
    let mut out = Vec::new();
    if let Some(why) = &lib.why {
        out.push(Part::Line(why.clone()));
    }
    let liked = Shelf { kind: "liked".into(), name: words::LIKED.into(), ..Shelf::default() };
    out.push(Part::Shelves { rows: shelf_rows(&[liked], cover), base: keys::LIKED, dim: false });
    out.push(Part::Group(words::PLAYLISTS.into()));
    if lib.read && lib.playlists.is_empty() {
        out.push(Part::Line(words::EMPTY.into()));
    }
    out.push(Part::Shelves {
        rows: shelf_rows(&lib.playlists, cover),
        base: keys::PLAYLISTS,
        dim: false,
    });
    if lib.more_playlists {
        out.push(Part::More { key: keys::MORE_PLAYLISTS, off: lib.busy });
    }
    out.push(Part::Group(words::ALBUMS.into()));
    if lib.read && lib.albums.is_empty() {
        out.push(Part::Line(words::EMPTY.into()));
    }
    out.push(Part::Shelves {
        rows: shelf_rows(&lib.albums, cover),
        base: keys::ALBUMS,
        dim: false,
    });
    if lib.more_albums {
        out.push(Part::More { key: keys::MORE_ALBUMS, off: lib.busy });
    }
    if lib.busy && !lib.read {
        out.push(Part::Line(words::LOADING.into()));
    }
    out
}

/// Only matching playlists, keeping the same row keys as the unfiltered list.
pub fn playlist_results(lib: &Library, cover: &dyn Fn(&str) -> Option<Cover>) -> Vec<Part> {
    if !lib.reachable {
        return library_body(lib, cover);
    }
    let mut out = Vec::new();
    if let Some(why) = &lib.why {
        out.push(Part::Line(why.clone()));
    }
    out.push(Part::Shelves {
        rows: shelf_rows(&lib.playlists, cover),
        base: keys::PLAYLISTS,
        dim: false,
    });
    if lib.busy {
        out.push(Part::Line(words::LOADING.into()));
    } else if lib.more_playlists {
        out.push(Part::More { key: keys::MORE_PLAYLISTS, off: false });
    } else if lib.playlists.is_empty() && lib.why.is_none() {
        out.push(Part::Line("No matching playlists".into()));
    }
    out
}

/// What the search's results stand on.
#[derive(Debug, Default)]
pub struct Results {
    /// The one line that says a failure, a search under way or nothing found.
    pub status: Option<String>,
    /// Results are shown (a search was answered and had no failure to say).
    pub shown: bool,
    pub rows: Window,
    pub albums: Vec<Shelf>,
    pub artists: Vec<ArtistRef>,
    /// They belong to an older text than the field's.
    pub stale: bool,
}

/// The body of the search tab.
pub fn results_body(r: Results, cover: &dyn Fn(&str) -> Option<Cover>) -> Vec<Part> {
    let mut out = Vec::new();
    if let Some(status) = r.status {
        out.push(Part::Line(status));
    }
    if r.shown {
        let others = !r.albums.is_empty() || !r.artists.is_empty();
        if r.rows.total > 0 {
            if others {
                out.push(Part::Group(words::TRACKS.into()));
            }
            out.push(Part::Tracks { rows: r.rows, dim: r.stale });
        }
        if !r.artists.is_empty() {
            out.push(Part::Group(words::ARTISTS.into()));
            out.push(Part::Shelves {
                rows: artist_rows(&r.artists, cover),
                base: keys::FOUND_ARTISTS,
                dim: r.stale,
            });
        }
        if !r.albums.is_empty() {
            out.push(Part::Group(words::ALBUMS.into()));
            out.push(Part::Shelves {
                rows: shelf_rows(&r.albums, cover),
                base: keys::FOUND_ALBUMS,
                dim: r.stale,
            });
        }
    }
    out
}

/// What an opened playlist, album or Liked Songs stands on.
#[derive(Debug, Default)]
pub struct Opened {
    pub shelf: Shelf,
    pub rows: Window,
    pub more: bool,
    pub busy: bool,
    /// Why it could not be read.
    pub notice: Option<String>,
    /// What Add all says.
    pub said: Option<String>,
    /// Add all cannot be used now: the Pod will not take tracks, or one is under way.
    pub off: bool,
    /// Why, as the tooltip of Add all.
    pub why: Option<String>,
}

/// The body of an opened shelf.
pub fn shelf_body(o: Opened) -> Vec<Part> {
    if !o.more
        && let Some(notice) = &o.notice
    {
        return vec![Part::Line(notice.clone())];
    }
    let left = if o.shelf.kind == "liked" {
        String::new()
    } else {
        let kind = if o.shelf.kind == "album" { "Album" } else { "Playlist" };
        match &o.shelf.by {
            Some(by) => format!("{kind}, By {by}"),
            None => kind.to_owned(),
        }
    };
    let mut out = vec![Part::Bar {
        left: BarLeft::Note(left),
        all: (o.rows.total > 0).then_some(o.off),
        why: o.why,
    }];
    if let Some(said) = o.said {
        out.push(Part::Line(said));
    }
    if o.rows.total > 0 {
        out.push(Part::Tracks { rows: o.rows, dim: false });
    } else if !o.busy && !o.more {
        out.push(Part::Line(words::EMPTY.into()));
    }
    if let Some(notice) = o.notice {
        out.push(Part::Line(notice));
    }
    if o.busy {
        out.push(Part::Line(words::LOADING.into()));
    } else if o.more {
        out.push(Part::More { key: keys::MORE_TRACKS, off: false });
    }
    out
}

/// What an opened artist stands on.
#[derive(Debug, Default)]
pub struct OpenedArtist {
    pub rows: Window,
    pub albums: Vec<Shelf>,
    pub busy: bool,
    pub loaded: bool,
    pub notice: Option<String>,
    pub said: Option<String>,
    pub off: bool,
    pub why: Option<String>,
}

/// The body of an opened artist.
pub fn artist_body(o: OpenedArtist, cover: &dyn Fn(&str) -> Option<Cover>) -> Vec<Part> {
    if let Some(notice) = o.notice {
        return vec![Part::Line(notice)];
    }
    if o.busy {
        return vec![Part::Line(words::LOADING.into())];
    }
    let mut out = Vec::new();
    if !o.loaded {
        return out;
    }
    if o.rows.total > 0 {
        out.push(Part::Bar {
            left: BarLeft::Group(words::POPULAR.into()),
            all: Some(o.off),
            why: o.why,
        });
        if let Some(said) = o.said {
            out.push(Part::Line(said));
        }
        out.push(Part::Tracks { rows: o.rows, dim: false });
    }
    if !o.albums.is_empty() {
        out.push(Part::Group(words::ALBUMS.into()));
        out.push(Part::Shelves {
            rows: shelf_rows(&o.albums, cover),
            base: keys::ARTIST_ALBUMS,
            dim: false,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<Cover> {
        None
    }

    fn shelf(kind: &str, name: &str) -> Shelf {
        Shelf { kind: kind.into(), id: name.into(), name: name.into(), ..Shelf::default() }
    }

    #[test]
    fn a_shelf_says_who_made_it_and_how_many_tracks_it_holds() {
        let mut s = shelf("playlist", "Road Trip Mix");
        assert_eq!(shelf_line(&s), None);
        s.by = Some("Sam".into());
        assert_eq!(shelf_line(&s).as_deref(), Some("Sam"));
        s.count = Some(1);
        assert_eq!(shelf_line(&s).as_deref(), Some("Sam, 1 track"));
        s.by = None;
        s.count = Some(42);
        assert_eq!(shelf_line(&s).as_deref(), Some("42 tracks"));
    }

    #[test]
    fn the_library_tab_is_a_line_until_the_library_can_be_reached() {
        let lib = Library { service: "Spotify".into(), ..Library::default() };
        let body = library_body(&lib, &none);
        assert!(matches!(&body[..], [Part::Line(said)]
            if said == "Your Spotify library shows here when Orca can reach it."));
        let lib =
            Library { why: Some("Open Spotify from Orca to see your library.".into()), ..lib };
        assert!(matches!(&library_body(&lib, &none)[..], [Part::Line(said)]
            if said.starts_with("Open Spotify")));
    }

    #[test]
    fn the_library_tab_lists_liked_songs_then_playlists_then_albums() {
        let lib = Library {
            reachable: true,
            read: true,
            playlists: vec![shelf("playlist", "A")],
            albums: Vec::new(),
            more_albums: true,
            ..Library::default()
        };
        let body = library_body(&lib, &none);
        let shape: Vec<&str> = body
            .iter()
            .map(|part| match part {
                Part::Line(_) => "line",
                Part::Group(_) => "group",
                Part::Shelves { .. } => "shelves",
                Part::More { .. } => "more",
                _ => "other",
            })
            .collect();
        // Liked Songs, Playlists and its row, Albums, the empty line, no rows, Show more.
        assert_eq!(shape, ["shelves", "group", "shelves", "group", "line", "shelves", "more"]);
    }

    #[test]
    fn the_library_is_asked_to_load_while_it_is_being_read_and_not_after() {
        let lib = Library { reachable: true, busy: true, ..Library::default() };
        assert!(
            matches!(library_body(&lib, &none).last(), Some(Part::Line(said)) if said == "Loading")
        );
        let lib = Library { read: true, ..lib };
        assert!(
            !matches!(library_body(&lib, &none).last(), Some(Part::Line(said)) if said == "Loading")
        );
    }

    #[test]
    fn results_name_their_tracks_only_when_albums_or_artists_come_with_them() {
        let row = || Row::plain("a", "b", "1:00", None, super::super::add::Done::Nothing);
        let only = Results { shown: true, rows: vec![row()].into(), ..Results::default() };
        assert!(matches!(&results_body(only, &none)[..], [Part::Tracks { .. }]));
        let both = Results {
            shown: true,
            rows: vec![row()].into(),
            albums: vec![shelf("album", "x")],
            artists: vec![ArtistRef { id: "1".into(), name: "n".into(), artwork: None }],
            ..Results::default()
        };
        let body = results_body(both, &none);
        let heads: Vec<&str> = body
            .iter()
            .filter_map(|part| match part {
                Part::Group(words) => Some(words.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(heads, ["Tracks", "Artists", "Albums"]);
    }

    #[test]
    fn an_opened_shelf_names_its_kind_and_maker_and_offers_add_all_only_with_tracks() {
        let mut s = shelf("album", "Blue Hour");
        s.by = Some("The Marlowes".into());
        let empty = Opened { shelf: s.clone(), ..Opened::default() };
        let body = shelf_body(empty);
        assert!(matches!(&body[0], Part::Bar { left: BarLeft::Note(left), all: None, .. }
            if left == "Album, By The Marlowes"));
        assert!(matches!(&body[1], Part::Line(said) if said == "Nothing here yet."));
        let liked = Opened { shelf: shelf("liked", "Liked Songs"), ..Opened::default() };
        assert!(matches!(&shelf_body(liked)[0], Part::Bar { left: BarLeft::Note(left), .. }
            if left.is_empty()));
    }

    #[test]
    fn a_shelf_that_could_not_be_read_says_so_and_nothing_else() {
        let o = Opened { notice: Some("Spotify didn't answer (x).".into()), ..Opened::default() };
        assert!(matches!(&shelf_body(o)[..], [Part::Line(_)]));
    }

    #[test]
    fn an_artist_shows_popular_tracks_then_albums() {
        let row = Row::plain("a", "b", "1:00", None, super::super::add::Done::Nothing);
        let o = OpenedArtist {
            rows: vec![row].into(),
            albums: vec![shelf("album", "x")],
            loaded: true,
            ..OpenedArtist::default()
        };
        let body = artist_body(o, &none);
        assert!(
            matches!(&body[0], Part::Bar { left: BarLeft::Group(g), all: Some(false), .. } if g == "Popular")
        );
        assert!(matches!(&body[1], Part::Tracks { .. }));
        assert!(matches!(&body[2], Part::Group(g) if g == "Albums"));
    }

    #[test]
    fn a_rows_heart_and_playlists_follow_what_is_known() {
        let mut row = Row::plain("a", "b", "1:00", None, super::super::add::Done::Nothing);
        extras(&mut row, &Extras { heart_room: true, plus_room: true, ..Extras::default() });
        assert_eq!(row.heart, Heart::Room);
        assert_eq!(row.plus, Plus::Room);
        extras(
            &mut row,
            &Extras {
                liked: Some(true),
                playlists: Some(Rc::from(vec!["P".to_owned()])),
                menu_open: true,
                ..Extras::default()
            },
        );
        assert_eq!(row.heart, Heart::On);
        assert_eq!(row.plus, Plus::Menu { names: Rc::from(vec!["P".to_owned()]), open: true });
    }

    #[test]
    fn the_words_of_adding_all_read_as_the_page_reads_them() {
        assert_eq!(words::added_all(1), "1 track added");
        assert_eq!(words::added_all(12), "12 tracks added");
        assert_eq!(
            words::add_all_partly(3, 5, Some("The host has locked the queue.")),
            "3 of 5 tracks added. The host has locked the queue."
        );
        assert_eq!(words::add_all_partly(3, 5, None), "3 of 5 tracks added.");
    }
}

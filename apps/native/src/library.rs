// <wtl> project: orca | file: apps/native/src/library.rs | author: watchthelight </wtl>
//! The listener's own library in the add panel (pod/AddTracks.svelte): the shelves of the
//! Your library tab, a playlist, an album, an artist or Liked Songs opened in place, Add all,
//! the heart and the way into a playlist on a row, and the chip in the panel's head. Every call
//! to the service runs on the runtime and answers through the inbox; what the window keeps is
//! here, and what it draws is built by `orca_interface::screens::pod::library` so that the
//! laboratory draws the same.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use orca_app::players::Player;
use orca_app::pod::Hit;
use orca_interface::pod::PodView;
use orca_interface::screens::pod::add::{Leaving, Row, Tab, Window, keys};
use orca_interface::screens::pod::found::{self, Part};
use orca_interface::screens::pod::library::{
    self as view, ArtistRef, Extras, Library, Opened as OpenedShelf, OpenedArtist, Results, Shelf,
    ShelfPage, words,
};
use orca_interface::screens::pod::standing::queue_off;
use orca_interface::screens::pod::words::clock;
use orca_ui::anim::{Key, key};
use orca_ui::window::Command;
use serde_json::json;

use crate::finds::{BATCH, key_of, library_failure};
use crate::inbox::Msg;
use crate::shell::{Shell, display_name};
use crate::whohas::{Questions, asks, people, ref_key, seat_sign};

/// What one chip of the head is shown for in all: in, held and out (`Effect::chip`).
pub const CHIP_MS: u64 = 220 + 900 + 150;

/// One page of tracks, as the program has it.
pub type Tracks = (Vec<Hit>, Option<String>);

/// What came back for the add panel from the library, or from the program's own work for it.
#[derive(Debug)]
pub enum Answered {
    /// The first page of the playlists or of the saved albums.
    Shelves { playlists: bool, result: Result<ShelfPage, String> },
    /// A later page of them.
    More { playlists: bool, result: Result<ShelfPage, String> },
    /// A page of the tracks of what was opened (`turn` says which opening).
    Tracks { turn: u64, result: Result<Tracks, String> },
    /// An artist's page: their top tracks and albums.
    Artist { turn: u64, result: Result<(Vec<Hit>, Vec<Shelf>), String> },
    /// Which of these tracks the listener liked.
    Liked { ids: Vec<String>, flags: Vec<bool> },
    /// A like, or the like taken back, went through or did not.
    Like { id: String, want: bool, result: Result<(), String> },
    /// Tracks went into a playlist of the listener's, or did not.
    AddedTo { name: String, result: Result<(), String> },
    /// These tracks are on their way into the queue.
    Sending { keys: Vec<String> },
    /// An Add all came to an end: how many of how many the Pod took, and why it stopped.
    AddedAll { turn: u64, count: usize, total: usize, why: Option<String> },
}

/// What is open in place.
#[derive(Debug)]
pub enum What {
    Shelf(Shelf),
    Artist { who: ArtistRef, albums: Vec<Shelf>, loaded: bool },
}

/// A playlist, an album, Liked Songs or an artist, open in place of the lists.
#[derive(Debug)]
pub struct Open {
    /// Which opening this is: an answer for an earlier one is dropped.
    pub turn: u64,
    pub what: What,
    /// The tracks, as far as they were read (an artist's top tracks).
    pub hits: Vec<Hit>,
    pub next: Option<String>,
    pub busy: bool,
    pub notice: Option<String>,
    /// What Add all said.
    pub said: Option<String>,
}

/// What the add panel keeps of the library.
#[derive(Debug, Default)]
pub struct Stock {
    pub lib: Library,
    pub filter: orca_interface::field::Field,
    searched: HashSet<String>,
    // A cursor can advance even when every item on that page was unavailable.
    track_pages: HashSet<String>,
    liked_rows: HashSet<String>,
    pub playlists_next: Option<String>,
    pub albums_next: Option<String>,
    /// How many of the two first pages are still on their way, and what came.
    reading: u8,
    failed: bool,
    pub open: Option<Open>,
    turn: u64,
    /// Whether each track id is liked, once read.
    pub liked: HashMap<String, bool>,
    /// What the last library change that failed came to, in words.
    pub said: Option<String>,
    /// The last library change that went through, felt in the panel's head, and when.
    pub chip: Option<(String, Instant)>,
    /// The row whose menu of playlists is open.
    pub menu: Option<usize>,
    /// An Add all is under way.
    pub adding_all: bool,
    /// An Add all that waits for the rest of an open list: the opening it belongs to.
    whole: Option<u64>,
    /// Where the first list stood when something in it was opened, and what was pressed: Back
    /// puts the list and the keyboard's focus there again.
    came_from: Option<(f32, Option<Key>)>,
    pub questions: Questions,
    /// How the body on show crosses with the one before (`transition:body`) and which rows
    /// have come in (`rowIn`).
    cross: Cross,
    /// The rows of the list that were built last: the first and one past the last.
    built: std::cell::Cell<(usize, usize)>,
    /// The pictures of the people in the Pod, decoded once: the text they came as, and the
    /// picture drawn filling a square.
    pictures: HashMap<u8, Held>,
    /// The pictures that can be drawn, by seat, for the marks of every row.
    drawn: HashMap<u8, orca_interface::screens::pod::Cover>,
}

/// One person's picture of the Pod, decoded: the text it came as, the cover for the marks and
/// the image for the avatars.
#[derive(Debug)]
struct Held {
    text: String,
    cover: Option<orca_interface::screens::pod::Cover>,
    image: Option<orca_ui::sk::Image>,
}

/// How long a body or a row takes to come in (`DURATION.state`).
const FADE_MS: f32 = 150.0;

/// The body that crosses with another, and the rows that came in.
#[derive(Default)]
struct Cross {
    key: u64,
    started: Option<Instant>,
    reduced: bool,
    arriving: bool,
    progress: f32,
    parts: Option<Rc<Vec<Part>>>,
    old: Option<Leaving>,
    rows: std::cell::RefCell<HashMap<String, Instant>>,
    fading: std::cell::Cell<bool>,
}

impl std::fmt::Debug for Cross {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cross").field("key", &self.key).finish()
    }
}

/// How tall a row of tracks is, and how many rows are built each side of the part on show, and
/// how many before the first picture says where the list stands.
const ROW_HEIGHT: f32 = 56.0;
const MARGIN_ROWS: usize = 6;
const FIRST_ROWS: usize = 24;

/// The rows that touch the part of the list on show, the first and one past the last: the list
/// shows `top` to `bottom` and its first row begins at `tracks`, all in the window's pixels.
fn rows_between(top: f32, bottom: f32, tracks: f32) -> (usize, usize) {
    let first = ((top - tracks).max(0.0) / ROW_HEIGHT).floor() as usize;
    let end = ((bottom - tracks).max(0.0) / ROW_HEIGHT).ceil() as usize;
    (first, end)
}

/// The name of the scrolling region of the panel's list.
const REGION: &str = "add-results";

/// The track's id on this side's service, for the heart and for playlists.
fn id_on(hit: &Hit, player: Option<Player>) -> Option<String> {
    let name = serde_json::to_value(player?).ok()?;
    hit.track.refs.iter().find_map(|reference| {
        let provider = serde_json::to_value(reference.provider).ok()?;
        (provider == name).then(|| reference.id.clone())
    })
}

fn page_of(page: &orca_app::library::ShelfPage) -> ShelfPage {
    serde_json::to_value(page).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

impl Shell {
    /// This side's service, when it has a library Orca can read.
    fn lib_player(&self) -> Option<Player> {
        self.finds.player()
    }

    /// The tracks on show in the list: the search's results, or what is open.
    pub fn shown_hits(&self) -> &[Hit] {
        match &self.stock.open {
            Some(open) => &open.hits,
            None if self.add_tab == Tab::Search => self.finds.hits.as_deref().unwrap_or(&[]),
            None => &[],
        }
    }

    /// The tracks on show are the search's results, which an older text can make stale.
    pub fn shows_search(&self) -> bool {
        self.stock.open.is_none() && self.add_tab == Tab::Search
    }

    /// Names the list on show, so rows are asked about for the list they are of.
    pub fn results_id(&self) -> u64 {
        match &self.stock.open {
            Some(open) => 1_000_000 + open.turn,
            None if self.add_tab == Tab::Search => 2_000_000 + self.finds.shown_turn,
            None => 0,
        }
    }

    /// A new answer starts at its first match. A reply while browsing
    /// a shelf must leave the shelf's menu and scroll position alone.
    pub fn reset_search_rows(&mut self) {
        if self.shows_search() {
            self.stock.menu = None;
            self.out.push(Command::ScrollTo(key(REGION), 0.0));
        }
    }

    /// Begins a frame of the add panel's body: finds whether the body changed since the last frame
    /// (one crossing, 150 ms) and forgets what is over.
    pub fn body_begin(&mut self, now: Instant, reduced: bool) {
        let key = self.body_key();
        let cross = &mut self.stock.cross;
        // open_add resets Stock. A pause in drawing can simply be the
        // listener reading the results, so only a new body resets the rows.
        if cross.key != key {
            cross.rows.get_mut().clear();
            cross.arriving = false;
            cross.old = None;
            if !reduced {
                cross.old = cross.parts.take().map(|parts| {
                    let last = found::seen::last();
                    Leaving {
                        parts,
                        shift: last.offset().unwrap_or(0.0),
                        width: last.width,
                        opacity: 1.0,
                    }
                });
                cross.arriving = cross.old.is_some();
                cross.started = Some(now);
            }
            cross.key = key;
        }
        cross.reduced = reduced;
        cross.fading.set(false);
        let elapsed = cross
            .started
            .map_or(FADE_MS, |at| now.saturating_duration_since(at).as_millis() as f32);
        if elapsed >= FADE_MS {
            cross.old = None;
            cross.arriving = false;
        }
        cross.progress = (elapsed / FADE_MS).min(1.0);
    }

    /// Ends the body: keeps what was built to be the one that leaves next, and gives what the
    /// panel needs to draw the crossing.
    pub fn body_end(&mut self, parts: Vec<Part>) -> (Rc<Vec<Part>>, Option<Leaving>, f32) {
        let offset = found::seen::last().offset();
        let cross = &mut self.stock.cross;
        let parts = Rc::new(parts);
        cross.parts = Some(parts.clone());
        let arriving = if cross.arriving { cross.progress } else { 1.0 };
        let new_offset = offset.unwrap_or(0.0);
        let leaving = cross.old.as_ref().map(|old| Leaving {
            shift: old.shift - new_offset,
            opacity: 1.0 - cross.progress,
            ..old.clone()
        });
        (parts, leaving, arriving)
    }

    /// How far a row has come in fading in (`rowIn`: from 0.4 to 1, linear, 150 ms); rows of a
    /// body that arrives as one do not fade a second time.
    fn row_fade(&self, name: &str, now: Instant) -> f32 {
        let cross = &self.stock.cross;
        if cross.reduced {
            return 1.0;
        }
        let mut rows = cross.rows.borrow_mut();
        let begun = *rows.entry(name.to_owned()).or_insert(if cross.arriving {
            now.checked_sub(Duration::from_millis(1000)).unwrap_or(now)
        } else {
            now
        });
        let part = (now.saturating_duration_since(begun).as_millis() as f32 / FADE_MS).min(1.0);
        if part < 1.0 {
            cross.fading.set(true);
        }
        0.4 + 0.6 * part
    }

    /// Names the body on show: the tab, or the one opened.
    fn body_key(&self) -> u64 {
        match &self.stock.open {
            Some(open) => 1_000_000 + open.turn,
            None => self.add_tab as u64 + 1,
        }
    }

    /// Reads the shelves of the library once, as the tab is opened or the library found
    /// reachable.
    pub fn read_library(&mut self) {
        let Some(player) = self.lib_player() else { return };
        let lib = &mut self.stock.lib;
        if !self.finds.reachable || lib.read || lib.busy {
            return;
        }
        lib.busy = true;
        self.stock.reading = 2;
        lib.why = None;
        self.stock.searched.clear();
        self.stock.failed = false;
        for playlists in [true, false] {
            self.spawn_add(move |core, inbox, generation| {
                Box::pin(async move {
                    let page = if playlists {
                        core.library_playlists(player, None).await
                    } else {
                        core.library_albums(player, None).await
                    };
                    let result = page
                        .map(|page| page_of(&page))
                        .map_err(|failure| library_failure(&failure, display_name(player)));
                    inbox.post(Msg::Library(generation, Answered::Shelves { playlists, result }));
                })
            });
        }
    }

    pub(crate) fn filter_playlists(&mut self) {
        self.out.push(Command::ScrollTo(key(REGION), 0.0));
        self.search_more_playlists();
    }

    // Search the listener's own shelves, without sending the query to a catalog.
    // Fetch at most one page at a time and stop on a repeated cursor or error.
    fn search_more_playlists(&mut self) {
        if self.panel == Some(orca_interface::screens::pod::Panel::Add)
            && self.add_tab == Tab::Library
            && self.stock.open.is_none()
            && !self.stock.filter.text.trim().is_empty()
            && !self.stock.lib.busy
            && let Some(next) = self.stock.playlists_next.clone()
            && self.stock.searched.insert(next)
        {
            self.more_of(true);
        }
    }

    fn matching_playlists(&self) -> impl Iterator<Item = &Shelf> {
        let query = self.stock.filter.text.trim().to_lowercase();
        self.stock.lib.playlists.iter().filter(move |p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.by.as_ref().is_some_and(|by| by.to_lowercase().contains(&query))
        })
    }

    /// Show more under the playlists or the saved albums.
    pub fn more_of(&mut self, playlists: bool) {
        let Some(player) = self.lib_player() else { return };
        let next = if playlists {
            self.stock.playlists_next.clone()
        } else {
            self.stock.albums_next.clone()
        };
        let Some(next) = next else { return };
        self.stock.lib.busy = true;
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                let page = if playlists {
                    core.library_playlists(player, Some(next)).await
                } else {
                    core.library_albums(player, Some(next)).await
                };
                let result = page
                    .map(|page| page_of(&page))
                    .map_err(|failure| library_failure(&failure, display_name(player)));
                inbox.post(Msg::Library(generation, Answered::More { playlists, result }));
            })
        });
    }

    /// What was pressed to open something: where the first list stood is kept for Back, and what
    /// was opened begins at its top.
    fn leave_list(&mut self, pressed: Key) {
        if self.stock.open.is_none() {
            let at = orca_interface::screens::pod::found::seen::last().offset().unwrap_or(0.0);
            self.stock.came_from = Some((at, Some(pressed)));
        }
        self.out.push(Command::ScrollTo(key(REGION), 0.0));
    }

    fn opening(&mut self, what: What) -> u64 {
        self.stock.track_pages.clear();
        self.stock.liked_rows.clear();
        self.stock.turn += 1;
        let turn = self.stock.turn;
        self.stock.menu = None;
        self.stock.open = Some(Open {
            turn,
            what,
            hits: Vec::new(),
            next: None,
            busy: true,
            notice: None,
            said: None,
        });
        turn
    }

    /// Opens a playlist, an album or Liked Songs in place of the lists.
    pub fn open_shelf(&mut self, shelf: Shelf, pressed: Key) {
        if self.lib_player().is_none() {
            return;
        }
        self.leave_list(pressed);
        self.opening(What::Shelf(shelf));
        self.request_tracks();
    }

    /// Reads the next page of the tracks of what is open.
    pub fn more_tracks(&mut self) {
        if self.stock.open.as_ref().is_some_and(|o| !o.busy && o.next.is_some()) {
            self.request_tracks();
        }
    }

    fn request_tracks(&mut self) {
        let Some(player) = self.lib_player() else { return };
        let Some(open) = self.stock.open.as_mut() else { return };
        let What::Shelf(shelf) = &open.what else { return };
        open.busy = true;
        open.notice = None;
        let from = open.next.clone();
        let (turn, id, kind) = (open.turn, shelf.id.clone(), shelf.kind.clone());
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                let kind = serde_json::from_value(json!(kind));
                let result = match kind {
                    Ok(kind) => core
                        .library_tracks(player, kind, id, from)
                        .await
                        .map(|page| (page.items, page.next))
                        .map_err(|failure| library_failure(&failure, display_name(player))),
                    Err(error) => Err(error.to_string()),
                };
                inbox.post(Msg::Library(generation, Answered::Tracks { turn, result }));
            })
        });
    }

    /// Opens an artist in place of the lists.
    pub fn open_artist(&mut self, who: ArtistRef, pressed: Key) {
        let Some(player) = self.lib_player() else { return };
        self.leave_list(pressed);
        let id = who.id.clone();
        let turn = self.opening(What::Artist { who, albums: Vec::new(), loaded: false });
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                let result = core
                    .library_artist(player, id)
                    .await
                    .map(|page| {
                        let albums = serde_json::to_value(&page.albums)
                            .ok()
                            .and_then(|v| serde_json::from_value(v).ok())
                            .unwrap_or_default();
                        (page.top, albums)
                    })
                    .map_err(|failure| library_failure(&failure, display_name(player)));
                inbox.post(Msg::Library(generation, Answered::Artist { turn, result }));
            })
        });
    }

    /// The way back: what was open closes and the list is as it stood, and the press that opened
    /// it has the focus again. Whether something was open.
    pub fn back_from_open(&mut self) -> bool {
        if self.stock.open.take().is_none() {
            return false;
        }
        self.stock.menu = None;
        self.stock.whole = None;
        if let Some((at, opener)) = self.stock.came_from.take() {
            self.out.push(Command::ScrollTo(key(REGION), at));
            if let Some(opener) = opener {
                self.out.push(Command::Focus(opener));
            }
        }
        true
    }

    /// Asks which of these tracks the listener liked, fifty at a time, where the library can be
    /// reached. The hearts of those that fail stay hidden.
    pub fn read_liked(&mut self, hits: &[Hit]) {
        let Some(player) = self.lib_player() else { return };
        if !self.finds.reachable {
            return;
        }
        let mut ids: Vec<String> = Vec::new();
        for hit in hits {
            if let Some(id) = id_on(hit, Some(player))
                && !self.stock.liked.contains_key(&id)
                && !ids.contains(&id)
            {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return;
        }
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                for part in ids.chunks(50) {
                    let Ok(flags) = core.library_liked(player, part.to_vec()).await else { return };
                    inbox.post(Msg::Library(
                        generation,
                        Answered::Liked { ids: part.to_vec(), flags },
                    ));
                }
            })
        });
    }

    /// The heart of a row: likes the track, or takes the like back.
    pub fn toggle_like(&mut self, index: usize) {
        let Some(player) = self.lib_player() else { return };
        let Some(id) = self.shown_hits().get(index).and_then(|hit| id_on(hit, Some(player))) else {
            return;
        };
        let want = !self.stock.liked.get(&id).copied().unwrap_or(false);
        self.stock.said = None;
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                let result = core
                    .library_like(player, id.clone(), want)
                    .await
                    .map_err(|failure| library_failure(&failure, display_name(player)));
                inbox.post(Msg::Library(generation, Answered::Like { id, want, result }));
            })
        });
    }

    /// The playlists tracks can be added to, once the library was read, in the order the menu
    /// lists them.
    pub fn editable(&self) -> Option<Vec<&Shelf>> {
        (self.finds.reachable && (self.stock.lib.read || !self.stock.lib.playlists.is_empty()))
            .then(|| self.stock.lib.playlists.iter().filter(|shelf| shelf.editable).collect())
    }

    /// A name of the menu of a row: adds the track to that playlist.
    pub fn add_to(&mut self, index: usize, name: usize) {
        let Some(player) = self.lib_player() else { return };
        let Some(id) = self.shown_hits().get(index).and_then(|hit| id_on(hit, Some(player))) else {
            return;
        };
        let Some((playlist, label)) =
            self.editable().and_then(|list| list.get(name).map(|s| (s.id.clone(), s.name.clone())))
        else {
            return;
        };
        self.stock.menu = None;
        self.stock.said = None;
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                let result = core
                    .library_add(player, playlist, vec![id])
                    .await
                    .map_err(|failure| library_failure(&failure, display_name(player)));
                inbox.post(Msg::Library(generation, Answered::AddedTo { name: label, result }));
            })
        });
    }

    /// Takes in the pictures of the people in the Pod: one that is new or changed is decoded,
    /// and none is decoded twice.
    pub fn take_pictures(&mut self, view: &mut PodView) {
        let stock = &mut self.stock;
        stock.pictures.retain(|seat, _| view.pictures.iter().any(|p| p.of == *seat));
        for picture in &view.pictures {
            let same = stock
                .pictures
                .get(&picture.of)
                .is_some_and(|held| held.text == picture.webp_base64);
            if !same {
                // The pictures are WebP, which the Skia build cannot read: they are decoded
                // here (pictures.rs), and an image of the pixels is what is drawn.
                let image = picture
                    .bytes()
                    .and_then(|bytes| crate::pictures::decode(&bytes))
                    .and_then(|(w, h, rgba)| crate::pictures::image(w, h, &rgba));
                let cover = image.clone().map(crate::covers::fill_cover);
                stock
                    .pictures
                    .insert(picture.of, Held { text: picture.webp_base64.clone(), cover, image });
            }
        }
        stock.drawn = stock
            .pictures
            .iter()
            .filter_map(|(seat, held)| Some((*seat, held.cover.clone()?)))
            .collect();
        // The seats, the people row and the chat draw the same pictures as images, which
        // cross-fade when one is replaced.
        view.faces = orca_interface::pod::Faces(
            stock
                .pictures
                .iter()
                .filter_map(|(seat, held)| Some((*seat, held.image.clone()?)))
                .collect(),
        );
    }

    /// Feels a success in the panel's head.
    fn feel(&mut self, said: String) {
        self.stock.chip = Some((said, Instant::now()));
    }

    /// Add all: puts every track of what is open into the queue. An open playlist, album or
    /// Liked Songs is read to its end first: the service sends it a page at a time, and Add all
    /// means every track, not the ones on show.
    pub fn add_all(&mut self, view: &PodView) {
        if queue_off(view).is_some() || self.stock.adding_all {
            return;
        }
        let Some(open) = self.stock.open.as_mut() else { return };
        if open.busy {
            return;
        }
        self.stock.adding_all = true;
        open.said = Some(words::ADDING_ALL.to_owned());
        let turn = open.turn;
        if matches!(open.what, What::Shelf(_)) && open.next.is_some() {
            self.stock.whole = Some(turn);
            self.more_tracks();
        } else {
            self.send_all(view);
        }
    }

    /// Puts what is open into the queue, a batch at a time, to the end or the first refusal.
    fn send_all(&mut self, view: &PodView) {
        let Some(open) = self.stock.open.as_ref() else { return };
        let (turn, hits) = (open.turn, open.hits.clone());
        let note = self.add_note.text.trim().to_owned();
        let note = (view.reactions && !note.is_empty()).then_some(note);
        let (note_on, total) = (view.reactions, hits.len());
        let mut batches = Vec::new();
        for (at, chunk) in hits.chunks(BATCH).enumerate() {
            let keys: Vec<String> = chunk.iter().map(key_of).collect();
            let said = if at == 0 && note_on { note.clone() } else { None };
            let used = said.is_some();
            let tracks: Vec<serde_json::Value> =
                chunk.iter().filter_map(crate::adding::send_form).collect();
            let command =
                json!({"do": "add", "tracks": tracks, "place": {"at": "end"}, "note": said});
            if let Ok(command) = serde_json::from_value::<orca_engine::Command>(command) {
                batches.push((keys, command, used));
            }
        }
        let pod_turn = self.turn;
        self.spawn_add(move |core, inbox, generation| {
            Box::pin(async move {
                let (mut count, mut why) = (0, None);
                for (keys, command, used) in batches {
                    let size = keys.len();
                    inbox.post(Msg::Library(generation, Answered::Sending { keys: keys.clone() }));
                    let refused = core.pod_command(command).await.err();
                    let ok = refused.is_none();
                    if let Some(refusal) = refused {
                        let said = serde_json::to_value(&refusal).unwrap_or_default();
                        why = Some(crate::words::refusal(&said));
                        inbox.post(Msg::Declined(pod_turn, said));
                    }
                    inbox.post(Msg::Added { generation, keys, ok, note_used: ok && used });
                    if !ok {
                        break;
                    }
                    count += size;
                }
                inbox
                    .post(Msg::Library(generation, Answered::AddedAll { turn, count, total, why }));
            })
        });
    }

    fn store_shelves(&mut self, playlists: bool, page: ShelfPage, replace: bool) {
        let (rows, next) = if playlists {
            (&mut self.stock.lib.playlists, &mut self.stock.playlists_next)
        } else {
            (&mut self.stock.lib.albums, &mut self.stock.albums_next)
        };
        if replace {
            rows.clear();
        }
        let mut ids: HashSet<_> = rows.iter().map(|s| s.id.clone()).collect();
        rows.extend(page.items.into_iter().filter(|s| ids.insert(s.id.clone())));
        *next = page.next;
    }

    /// Takes in an answer.
    pub fn take_library(&mut self, answered: Answered, view: Option<&PodView>) {
        match answered {
            Answered::Shelves { playlists, result } => {
                self.stock.reading = self.stock.reading.saturating_sub(1);
                match result {
                    Ok(page) => self.store_shelves(playlists, page, true),
                    Err(said) => {
                        self.stock.lib.why = Some(said);
                        self.stock.failed = true;
                    }
                }
                if self.stock.reading == 0 {
                    self.stock.lib.read = !self.stock.failed;
                    self.stock.lib.busy = false;
                    self.search_more_playlists();
                }
                self.sync_more();
            }
            Answered::More { playlists, result } => {
                self.stock.lib.busy = false;
                match result {
                    Ok(page) => {
                        if !self.stock.failed {
                            self.stock.lib.why = None;
                        }
                        self.store_shelves(playlists, page, false);
                        self.search_more_playlists();
                    }
                    Err(said) => self.stock.lib.why = Some(said),
                }
                self.sync_more();
            }
            Answered::Tracks { turn, result } => self.take_tracks(turn, result, view),
            Answered::Artist { turn, result } => {
                let Some(open) = self.stock.open.as_mut().filter(|open| open.turn == turn) else {
                    return;
                };
                let mut fresh = Vec::new();
                match result {
                    Ok((top, shelves)) => {
                        fresh.clone_from(&top);
                        open.hits = top;
                        if let What::Artist { albums, loaded, .. } = &mut open.what {
                            *albums = shelves;
                            *loaded = true;
                        }
                    }
                    Err(said) => open.notice = Some(said),
                }
                open.busy = false;
                self.read_liked(&fresh);
            }
            Answered::Liked { ids, flags } => {
                // Reads only ask about unknown tracks. A second read can arrive
                // after the listener has already changed the heart.
                for (id, flag) in ids.into_iter().zip(flags) {
                    self.stock.liked.entry(id).or_insert(flag);
                }
            }
            Answered::Like { id, want, result } => match result {
                Ok(()) => {
                    self.stock.liked.insert(id, want);
                    self.feel(
                        if want { words::LIKED_CHIP } else { words::UNLIKED_CHIP }.to_owned(),
                    );
                }
                Err(said) => self.stock.said = Some(said),
            },
            Answered::AddedTo { name, result } => match result {
                Ok(()) => self.feel(words::added_to(&name)),
                Err(said) => self.stock.said = Some(said),
            },
            Answered::Sending { keys } => {
                let now = Instant::now();
                for key in keys {
                    self.finds.sending.insert(key, now);
                }
            }
            Answered::AddedAll { turn, count, total, why } => {
                self.stock.adding_all = false;
                self.stock.whole = None;
                if let Some(open) = self.stock.open.as_mut().filter(|open| open.turn == turn) {
                    open.said = Some(if count == total {
                        words::added_all(count)
                    } else {
                        words::add_all_partly(count, total, why.as_deref())
                    });
                }
            }
        }
    }

    /// Whether Show more is offered under each list.
    fn sync_more(&mut self) {
        self.stock.lib.more_playlists = self.stock.playlists_next.is_some();
        self.stock.lib.more_albums = self.stock.albums_next.is_some();
    }

    fn take_tracks(&mut self, turn: u64, result: Result<Tracks, String>, view: Option<&PodView>) {
        let Some(open) = self.stock.open.as_mut().filter(|open| open.turn == turn) else {
            return;
        };
        let mut fresh = Vec::new();
        match result {
            Ok((mut items, next)) => {
                open.notice = None;
                if matches!(&open.what, What::Shelf(s) if s.kind == "liked") {
                    // A new like can shift the page boundary. Playlist copies
                    // and album sequencing must stay exactly as published.
                    items.retain(|hit| {
                        ref_key(hit).is_none_or(|id| self.stock.liked_rows.insert(id))
                    });
                }
                fresh.clone_from(&items);
                open.hits.extend(items);
                open.next = next.filter(|cursor| self.stock.track_pages.insert(cursor.clone()));
            }
            Err(said) => {
                open.notice = Some(said);
                open.said = None;
            }
        }
        open.busy = false;
        let (more, failed) = (open.next.is_some(), open.notice.is_some());
        self.read_liked(&fresh);
        if self.stock.whole != Some(turn) {
            return;
        }
        // Follow advancing cursors even across a page of unavailable rows.
        if failed {
            self.stock.whole = None;
            self.stock.adding_all = false;
        } else if more {
            self.more_tracks();
        } else {
            self.stock.whole = None;
            if let Some(view) = view {
                self.send_all(view);
            } else {
                self.stock.adding_all = false;
            }
        }
    }

    /// The rows of the list that stand in the part on show, from the last picture's account of
    /// where the list and its rows were: the first and one past the last. The picture is a frame
    /// old, so a margin of rows is built each side; a list that was not drawn yet, or is another
    /// one, begins at its top.
    fn seen_rows(&self) -> Option<(usize, usize)> {
        self.track_range(&found::seen::last())
    }

    fn track_range(&self, at: &found::seen::Geometry) -> Option<(usize, usize)> {
        if at.generation != self.results_id() {
            return None;
        }
        let ((top, bottom), tracks) = (at.list?, at.tracks?);
        Some(rows_between(top, bottom, tracks))
    }

    /// Build only the rows near the viewport, leaving space for the rest.
    pub(crate) fn track_rows_in(
        &self,
        hits: &[Hit],
        view: &PodView,
        now: Instant,
        seen: Option<(usize, usize)>,
    ) -> Window {
        let total = hits.len();
        let (first, end) = match seen {
            Some((first, end)) => (first.saturating_sub(MARGIN_ROWS), end + MARGIN_ROWS),
            None => (0, FIRST_ROWS),
        };
        let end = end.min(total);
        let first = first.min(end);
        self.stock.built.set((first, end));
        Window { rows: self.rows_of(&hits[first..end], first, view, now), first, total }
    }

    /// Whether the part on show reaches rows that were not built: another frame is due.
    fn rows_missing(&self) -> bool {
        let Some((first, end)) = self.seen_rows() else { return false };
        let (built_first, built_end) = self.stock.built.get();
        let total = self.shown_hits().len();
        let end = end.min(total);
        first < end && (first < built_first || end > built_end)
    }

    fn rows_of(&self, hits: &[Hit], first: usize, view: &PodView, now: Instant) -> Vec<Row> {
        let player = self.lib_player();
        let reachable = self.finds.reachable;
        let reason = queue_off(view).map(str::to_owned).or_else(|| {
            (self.shows_search() && self.finds.stale()).then(|| "Searching\u{2026}".to_owned())
        });
        let off = reason.is_some();
        let editable: Option<Rc<[String]>> =
            self.editable().map(|list| list.iter().map(|shelf| shelf.name.clone()).collect());
        let marked = asks(view);
        let pictures = &self.stock.drawn;
        hits.iter()
            .enumerate()
            .map(|(at, hit)| {
                let index = first + at;
                let name = key_of(hit);
                let mut row = Row::plain(
                    &hit.track.title,
                    &hit.track.artists.join(", "),
                    &clock(u64::from(hit.track.duration_ms)),
                    hit.artwork.as_deref().and_then(|address| self.covers.cover(address)),
                    self.finds.done(&name, now),
                );
                row.off = off;
                row.why = reason.clone();
                row.fade = self.row_fade(&name, now);
                let id = id_on(hit, player);
                view::extras(
                    &mut row,
                    &Extras {
                        liked: id.as_ref().and_then(|id| self.stock.liked.get(id)).copied(),
                        heart_room: id.is_some() && player.is_some() && reachable,
                        plus_room: id.is_some() && reachable,
                        playlists: id.as_ref().and(editable.clone()),
                        menu_open: self.stock.menu == Some(index),
                    },
                );
                if marked {
                    row.marks = Some(crate::whohas::marks_of(
                        ref_key(hit).as_deref(),
                        &self.stock.questions.known,
                        view,
                        pictures,
                    ));
                }
                row
            })
            .collect()
    }

    /// The body of the panel and the name of what is open.
    pub fn add_body(
        &self,
        view: &PodView,
        now: Instant,
        seen: Option<(usize, usize)>,
    ) -> (Vec<Part>, Option<String>) {
        let cover = |address: &str| self.covers.cover(address);
        let off = queue_off(view).is_some()
            || self.stock.adding_all
            || self.stock.open.as_ref().is_some_and(|o| o.busy);
        let why = queue_off(view).map(str::to_owned);
        if let Some(open) = &self.stock.open {
            let rows = self.track_rows_in(&open.hits, view, now, seen);
            return match &open.what {
                What::Shelf(shelf) => (
                    view::shelf_body(OpenedShelf {
                        shelf: shelf.clone(),
                        rows,
                        more: open.next.is_some(),
                        busy: open.busy,
                        notice: open.notice.clone(),
                        said: open.said.clone(),
                        off,
                        why,
                    }),
                    Some(shelf.name.clone()),
                ),
                What::Artist { who, albums, loaded } => (
                    view::artist_body(
                        OpenedArtist {
                            rows,
                            albums: albums.clone(),
                            busy: open.busy,
                            loaded: *loaded,
                            notice: open.notice.clone(),
                            said: open.said.clone(),
                            off,
                            why,
                        },
                        &cover,
                    ),
                    Some(who.name.clone()),
                ),
            };
        }
        if self.add_tab == Tab::Library {
            let lib = Library {
                reachable: self.finds.reachable,
                service: self.lib_player().map_or(String::new(), |p| display_name(p).to_owned()),
                why: self.stock.lib.why.clone(),
                read: self.stock.lib.read,
                busy: self.stock.lib.busy,
                playlists: self.matching_playlists().cloned().collect(),
                more_playlists: self.stock.playlists_next.is_some(),
                albums: self.stock.lib.albums.clone(),
                more_albums: self.stock.albums_next.is_some(),
            };
            let mut parts = if self.stock.filter.text.trim().is_empty() {
                view::library_body(&lib, &cover)
            } else {
                view::playlist_results(&lib, &cover)
            };
            self.fade_shelves(&mut parts, now);
            return (parts, None);
        }
        let hits = self.finds.hits.as_deref().unwrap_or(&[]);
        let results = Results {
            status: self.finds.status(),
            shown: self.finds.notice.is_none() && self.finds.hits.is_some(),
            rows: self.track_rows_in(hits, view, now, seen),
            albums: self.finds.albums.clone(),
            artists: self.finds.artists.clone(),
            stale: self.finds.stale(),
        };
        let mut parts = view::results_body(results, &cover);
        self.fade_shelves(&mut parts, now);
        (parts, None)
    }

    /// Gives the shelves and artists of a body their arrival (`rowIn`).
    fn fade_shelves(&self, parts: &mut [Part], now: Instant) {
        for part in parts {
            if let Part::Shelves { rows, .. } = part {
                for row in rows {
                    row.fade = self.row_fade(&format!("shelf:{}", row.name), now);
                }
            }
        }
    }

    /// Move the last measured row positions by this frame's scroll delta.
    /// The same rows need both controls and artwork, even on a jump to End.
    pub fn prepare_library(&mut self, frame: &orca_ui::window::Frame) -> Option<(usize, usize)> {
        let player = self.pod_player();
        let mut geometry = found::seen::last();
        let (offset, _) = frame.scroll_of(key(REGION));
        if let Some(previous) = geometry.offset()
            && let Some(top) = &mut geometry.tracks
        {
            *top += previous - offset;
        }
        let seen = self.track_range(&geometry);
        for address in self.library_artwork(seen, offset) {
            self.covers.want(&self.core, &self.inbox, &address, player);
        }
        seen
    }

    pub(crate) fn library_artwork(&self, seen: Option<(usize, usize)>, offset: f32) -> Vec<String> {
        let mut addresses: Vec<String> = Vec::new();
        let hits = self.shown_hits();
        // Move the prefetch window with the list. Keep a margin above it on a reverse scroll.
        let start = seen.map_or(0, |(first, _)| first.saturating_sub(MARGIN_ROWS));
        addresses.extend(hits.iter().skip(start).take(48).filter_map(|hit| hit.artwork.clone()));
        if self.stock.open.is_none()
            && self.add_tab == Tab::Library
            && !self.stock.filter.text.trim().is_empty()
        {
            let start = ((offset / ROW_HEIGHT) as usize).saturating_sub(16);
            return self
                .matching_playlists()
                .skip(start)
                .take(96)
                .filter_map(|s| s.artwork.clone())
                .collect();
        }
        let (first, second, start): (&[Shelf], &[Shelf], usize) = match &self.stock.open {
            Some(Open { what: What::Artist { albums, .. }, .. }) => (albums, &[], 0),
            Some(_) => (&[], &[], 0),
            None if self.add_tab == Tab::Search => (&self.finds.albums, &[], 0),
            None => {
                // The offset includes Liked Songs, headings and Show more between shelves.
                let start = ((offset / ROW_HEIGHT) as usize).saturating_sub(16);
                (&self.stock.lib.playlists, &self.stock.lib.albums, start)
            }
        };
        addresses.extend(
            first.iter().chain(second).skip(start).take(96).filter_map(|s| s.artwork.clone()),
        );
        if self.stock.open.is_none() && self.add_tab == Tab::Search {
            addresses
                .extend(self.finds.artists.iter().take(48).filter_map(|who| who.artwork.clone()));
        }
        addresses
    }

    /// A press anywhere else than on the open menu or its button closes the menu, as a popover
    /// does (`light dismiss`): `pressed` is the control pressed, or none for the empty ground.
    pub fn dismiss_menu(&mut self, pressed: Option<Key>) {
        let Some(row) = self.stock.menu else { return };
        let inside = pressed.is_some_and(|pressed| {
            pressed == orca_ui::anim::sub(keys::PLUS, row as u64)
                || (0..self.editable().map_or(0, |list| list.len()))
                    .any(|name| pressed == orca_interface::screens::pod::add::item_key(row, name))
        });
        if !inside {
            self.stock.menu = None;
        }
    }

    /// A press in the add panel that is the library's: a tab, a shelf, Add all, Show more, a
    /// heart or the way into a playlist. Whether the key was one of theirs.
    pub fn library_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        self.dismiss_menu(Some(pressed));
        if pressed == keys::REFRESH_LIBRARY {
            if !self.stock.lib.busy {
                self.stock.lib.read = false;
                self.read_library();
                self.out.push(Command::ScrollTo(key(REGION), 0.0));
            }
            return true;
        }
        if pressed == keys::LIBRARY {
            self.add_tab = Tab::Library;
            self.read_library();
            self.search_more_playlists();
            return true;
        }
        if pressed == keys::ALL {
            self.add_all(view);
            return true;
        }
        if pressed == keys::MORE_PLAYLISTS || pressed == keys::MORE_ALBUMS {
            if !self.stock.lib.busy {
                self.more_of(pressed == keys::MORE_PLAYLISTS);
            }
            return true;
        }
        if pressed == keys::MORE_TRACKS {
            self.more_tracks();
            return true;
        }
        let count = self.shown_hits().len();
        for index in 0..count {
            if pressed == orca_ui::anim::sub(keys::HEART, index as u64) {
                self.toggle_like(index);
                return true;
            }
            if pressed == orca_ui::anim::sub(keys::PLUS, index as u64) {
                self.stock.menu = if self.stock.menu == Some(index) { None } else { Some(index) };
                return true;
            }
        }
        // Only the open row owns playlist actions. A queued press from a
        // dismissed menu must not select a replacement track at that index.
        if let Some(row) = self.stock.menu
            && let Some(name) = (0..self.editable().map_or(0, |list| list.len()))
                .find(|name| pressed == orca_interface::screens::pod::add::item_key(row, *name))
        {
            self.add_to(row, name);
            return true;
        }
        self.shelf_keys(pressed)
    }

    /// A press on a row of playlists, albums or artists.
    fn shelf_keys(&mut self, pressed: Key) -> bool {
        use orca_ui::anim::sub;
        let liked = Shelf { kind: "liked".into(), name: words::LIKED.into(), ..Shelf::default() };
        if pressed == sub(keys::LIKED, 0) {
            self.open_shelf(liked, pressed);
            return true;
        }
        let from = |list: &[Shelf], base: Key| {
            (0..list.len()).find(|i| pressed == sub(base, *i as u64)).map(|i| list[i].clone())
        };
        let found = self
            .matching_playlists()
            .enumerate()
            .find(|(i, _)| pressed == sub(keys::PLAYLISTS, *i as u64))
            .map(|(_, shelf)| shelf.clone())
            .or_else(|| from(&self.stock.lib.albums, keys::ALBUMS))
            .or_else(|| from(&self.finds.albums, keys::FOUND_ALBUMS))
            .or_else(|| match &self.stock.open {
                Some(Open { what: What::Artist { albums, .. }, .. }) => {
                    from(albums, keys::ARTIST_ALBUMS)
                }
                _ => None,
            });
        if let Some(shelf) = found {
            self.open_shelf(shelf, pressed);
            return true;
        }
        let who = (0..self.finds.artists.len())
            .find(|i| pressed == sub(keys::FOUND_ARTISTS, *i as u64))
            .map(|i| self.finds.artists[i].clone());
        if let Some(who) = who {
            self.open_artist(who, pressed);
            return true;
        }
        false
    }

    /// The question about who in the Pod has the rows on show (`ask`), and its end.
    pub fn follow_ask(&mut self, now: Instant) {
        let Some(view) = self.view.take() else { return };
        self.follow_ask_with(&view, now);
        self.view = Some(view);
    }

    fn follow_ask_with(&mut self, view: &PodView, now: Instant) {
        if self.panel != Some(orca_interface::screens::pod::Panel::Add) {
            if self.stock.questions.close() {
                self.send_ask(Vec::new());
            }
            return;
        }
        if !asks(view) {
            return;
        }
        self.stock.questions.take(view);
        let results = self.results_id();
        let geometry = orca_interface::screens::pod::found::seen::last();
        // The picture is of the list on show, or the rows are of another one: wait for the next.
        let stale = self.finds.stale();
        let seats: String = people(view)
            .iter()
            .map(|person| format!("{}:{}", person.id, seat_sign(person)))
            .collect::<Vec<_>>()
            .join("\n");
        let mine = geometry.generation == results;
        let scroll = mine.then(|| geometry.offset()).flatten();
        if !self.stock.questions.follow(now, results, scroll, seats, stale || !mine) {
            return;
        }
        let on_show = orca_interface::screens::pod::found::seen::on_show(&geometry);
        let rows: Vec<Hit> =
            on_show.iter().filter_map(|at| self.shown_hits().get(*at as usize).cloned()).collect();
        let shown: Vec<Option<String>> = rows.iter().map(ref_key).collect();
        let ids: Vec<u8> = people(view).iter().map(|person| person.id).collect();
        let picked = self.stock.questions.pick(now, &shown, &ids);
        let tracks: Vec<serde_json::Value> = picked
            .iter()
            .filter_map(|at| rows.get(*at))
            .filter_map(|hit| serde_json::to_value(&hit.track).ok())
            .collect();
        if !tracks.is_empty() {
            self.send_ask(tracks);
        }
    }

    /// Sends the question: this side's older one is replaced, none takes it back.
    fn send_ask(&mut self, tracks: Vec<serde_json::Value>) {
        let Ok(command) =
            serde_json::from_value::<orca_engine::Command>(json!({"do": "ask", "tracks": tracks}))
        else {
            return;
        };
        self.spawn(move |core, _inbox| {
            Box::pin(async move {
                // A question that is refused leaves the rows as not known.
                let _ = core.pod_command(command).await;
            })
        });
    }

    /// How far the chip of the head is in its moment, if it is still on.
    pub fn chip_ms(&self, now: Instant) -> Option<(String, f32)> {
        let (words, since) = self.stock.chip.as_ref()?;
        let ms = now.saturating_duration_since(*since).as_millis() as u64;
        (ms < CHIP_MS).then(|| (words.clone(), ms as f32))
    }

    /// When the window next has to be drawn for the library's own motion.
    pub fn library_wake(&self, now: Instant) -> Option<Instant> {
        let mut at: Option<Instant> = None;
        let mut soonest = |when: Instant| at = Some(at.map_or(when, |was| was.min(when)));
        if let Some((_, since)) = &self.stock.chip
            && now.saturating_duration_since(*since) < Duration::from_millis(CHIP_MS)
        {
            soonest(now + Duration::from_millis(8));
        }
        if let Some(due) = self.stock.questions.due() {
            soonest(due.max(now));
        }
        // A body crossing, or rows coming in: draw as it moves.
        if self.panel == Some(orca_interface::screens::pod::Panel::Add)
            && (self.stock.cross.old.is_some() || self.stock.cross.fading.get())
        {
            soonest(now + Duration::from_millis(8));
        }
        // The part on show reaches rows that stand as space: draw again with them built.
        if self.panel == Some(orca_interface::screens::pod::Panel::Add) && self.rows_missing() {
            soonest(now);
        }
        // A picture of the list on show is not in yet: look again when it is.
        let geometry = orca_interface::screens::pod::found::seen::last();
        if self.panel == Some(orca_interface::screens::pod::Panel::Add)
            && self.view.as_ref().is_some_and(asks)
            && geometry.generation != self.results_id()
        {
            soonest(now + Duration::from_millis(16));
        }
        at
    }
}

#[cfg(test)]
impl Stock {
    /// Where the first list stood, for a test of the way back.
    pub fn set_reading(&mut self, pages: u8) {
        self.reading = pages;
    }

    /// Where the first list stood, for a test of the way back.
    pub fn set_came_from(&mut self, at: f32, opener: Option<Key>) {
        self.came_from = Some((at, opener));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(provider: orca_protocol::ProviderKind, id: &str) -> Hit {
        Hit {
            track: orca_protocol::Track {
                isrc: None,
                title: "t".into(),
                artists: Vec::new(),
                album: None,
                version: None,
                duration_ms: 0,
                explicit: None,
                year: None,
                refs: vec![orca_protocol::ProviderRef { provider, id: id.into() }],
                artwork: None,
            },
            artwork: None,
        }
    }

    #[test]
    fn a_tracks_id_is_the_one_on_this_sides_service() {
        let found = hit(orca_protocol::ProviderKind::Spotify, "abc");
        assert_eq!(id_on(&found, Some(Player::Spotify)).as_deref(), Some("abc"));
        assert_eq!(id_on(&found, Some(Player::Tidal)), None);
        assert_eq!(id_on(&found, None), None);
    }

    #[test]
    fn the_rows_on_show_are_those_between_the_lists_edges_whole_rows_of_56() {
        // A list begun at its top: 300 pixels show rows 0 to 5 (the sixth is cut).
        assert_eq!(rows_between(100.0, 400.0, 100.0), (0, 6));
        // Scrolled 120 pixels: the first row on show is the third (its top is 8 pixels in).
        assert_eq!(rows_between(100.0, 400.0, -20.0), (2, 8));
        // Scrolled far: row 1000 begins at the top.
        assert_eq!(rows_between(100.0, 400.0, 100.0 - 56_000.0), (1000, 1006));
        // The list begins below the top of the part on show: from its first row.
        assert_eq!(rows_between(100.0, 400.0, 150.0), (0, 5));
    }

    #[test]
    fn a_chip_lasts_its_moment_and_no_longer() {
        assert_eq!(CHIP_MS, 1270);
    }

    #[test]
    fn plain_conversion_of_a_page_keeps_the_shelves() {
        let json = json!({"items": [{"kind": "playlist", "id": "p", "name": "N", "by": null,
            "count": 3, "artwork": null, "editable": true}], "next": "x"});
        let page: ShelfPage = serde_json::from_value(json).unwrap_or_default();
        assert_eq!(page.items[0].name, "N");
        assert_eq!(page.next.as_deref(), Some("x"));
    }
}

// <wtl> project: orca | file: apps/native/src/finds.rs | author: watchthelight </wtl>
//! The add panel's search, as pod/AddTracks.svelte runs it: the field rests 280 ms before a
//! search goes out, an answer for an older text is dropped, a pasted link is asked of
//! `track_link`, a signed-in library of `library_find` and otherwise the Pod's catalog of
//! `track_search`; a track goes into the queue through the `add` command, and its row says
//! "Adding" if the host takes longer than a moment and "Added" once it did.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use orca_app::library::LibraryFailure;
use orca_app::players::Player;
use orca_app::pod::{FindFailure, Hit, Reach};
use orca_interface::screens::pod::library::{ArtistRef, Shelf};

/// How long the field has to rest before a search goes out (`REST_MS`).
pub const REST: Duration = Duration::from_millis(280);
/// A track on its way into the queue says so after this long (`WAIT_MS`).
pub const SLOW: Duration = Duration::from_millis(180);
/// Most tracks one add carries, as the protocol allows (`ADD_BATCH`).
pub const BATCH: usize = 50;

const NO_CATALOG: &str = "Can't search in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings.";
const LINK_NEEDS_CATALOG: &str = "Can't read that link in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings.";
const SEARCHING: &str = "Searching\u{2026}";
const NO_RESULTS: &str = "No tracks found";

/// Where a search is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// There is nothing to ask.
    Nothing,
    /// A pasted link.
    Link,
    /// The listener's own library, on their sign-in.
    Library(Player),
    /// The Pod's catalog.
    Catalog,
}

/// What a search found: tracks, and the albums and artists a library finds with them.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub hits: Vec<Hit>,
    pub albums: Vec<Shelf>,
    pub artists: Vec<ArtistRef>,
}

impl Answer {
    /// Tracks alone, as a catalog or a pasted link gives them.
    pub fn tracks(hits: Vec<Hit>) -> Self {
        Self { hits, ..Self::default() }
    }

    fn is_empty(&self) -> bool {
        self.hits.is_empty() && self.albums.is_empty() && self.artists.is_empty()
    }
}

/// What the panel knows of its searching.
#[derive(Debug, Default)]
pub struct Finds {
    /// The search last sent: an answer for another is dropped.
    pub turn: u64,
    /// The request that supplied the visible rows. They keep their layout
    /// while the field changes and a replacement is on the way.
    pub shown_turn: u64,
    /// The text the field held when it was last looked at.
    pub watched: String,
    /// When the field's rest is over and the search for `watched` goes out.
    pub rest_until: Option<Instant>,
    /// The text the results on show were found for.
    pub shown_for: String,
    pub busy: bool,
    pub notice: Option<String>,
    pub hits: Option<Vec<Hit>>,
    /// The albums and artists the library found with them.
    pub albums: Vec<Shelf>,
    pub artists: Vec<ArtistRef>,
    /// Keys of results that went into the queue, so the row can say so.
    pub added: HashSet<String>,
    /// Rows whose add has no answer yet, and since when. A second press on one is not a
    /// second add.
    pub sending: HashMap<String, Instant>,
    /// What this side can look things up in, once the Pod answered.
    pub reach: Option<Reach>,
    pub reach_read: bool,
    /// The library can be read now.
    pub reachable: bool,
}

/// The key of a result: where it is on its first service, or else its title (`keyOf`).
pub fn key_of(hit: &Hit) -> String {
    match hit.track.refs.first() {
        Some(found) => {
            let service = serde_json::to_value(found.provider)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default();
            format!("{service}:{}", found.id)
        }
        None => hit.track.title.clone(),
    }
}

fn looks_like_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["http://", "https://", "spotify:", "tidal:"].iter().any(|start| lower.starts_with(start))
}

impl Finds {
    /// This side's service, when it has a library Orca can read.
    pub fn player(&self) -> Option<Player> {
        let provider = serde_json::to_value(self.reach?.provider).ok()?;
        crate::shell::player_named(provider.as_str()?)
            .filter(|player| matches!(player, Player::Spotify | Player::Tidal))
    }

    /// A search is possible in the Pod's catalog.
    pub fn can_search(&self) -> bool {
        self.reach.is_some_and(|reach| reach.search.is_some())
    }

    /// The line above the results that says why a search is not what it seems: no catalog, or
    /// another service's (`hint`).
    pub fn hint(&self) -> Option<String> {
        let reach = self.reach?;
        if reach.search.is_none() && !self.reachable {
            return Some(NO_CATALOG.to_owned());
        }
        if let Some(search) = reach.search
            && search != reach.provider
            && !self.reachable
        {
            let name = serde_json::to_value(search)
                .ok()
                .and_then(|value| value.as_str().and_then(crate::shell::player_named))
                .map_or("another service", crate::shell::display_name);
            return Some(format!("Search uses the {name} catalog."));
        }
        None
    }

    /// Looks at the field: a new text starts the rest.
    pub fn watch(&mut self, text: &str, now: Instant) {
        if text != self.watched {
            // The next request starts only after REST. Retire this one immediately.
            if self.busy {
                self.turn += 1;
                self.busy = false;
            }
            self.watched = text.to_owned();
            self.rest_until = Some(now + REST);
        }
    }

    /// The text to search for, if its rest is over.
    pub fn due(&mut self, now: Instant) -> Option<String> {
        if self.rest_until.is_some_and(|until| until <= now) {
            self.rest_until = None;
            return Some(self.watched.clone());
        }
        None
    }

    /// The results on show belong to another text than the one in the field.
    pub fn stale(&self) -> bool {
        self.busy || self.watched.trim() != self.shown_for
    }

    /// Begins a search for this text and says where to ask.
    pub fn begin(&mut self, text: &str) -> (u64, String, Plan) {
        let query = text.trim().to_owned();
        self.turn += 1;
        self.notice = None;
        if query.is_empty() {
            self.hits = None;
            self.albums = Vec::new();
            self.artists = Vec::new();
            self.busy = false;
            self.shown_for = String::new();
            return (self.turn, query, Plan::Nothing);
        }
        let plan = if looks_like_link(&query) {
            Plan::Link
        } else if let Some(player) = self.player().filter(|_| self.reachable) {
            Plan::Library(player)
        } else if self.can_search() {
            Plan::Catalog
        } else {
            self.hits = Some(Vec::new());
            self.albums = Vec::new();
            self.artists = Vec::new();
            self.shown_for.clone_from(&query);
            self.notice = Some(NO_CATALOG.to_owned());
            self.busy = false;
            return (self.turn, query, Plan::Nothing);
        };
        self.busy = true;
        (self.turn, query, plan)
    }

    /// An answer: kept when it is for the search last sent.
    pub fn answer(&mut self, turn: u64, query: String, result: Result<Answer, String>, link: bool) {
        if turn != self.turn {
            return;
        }
        self.shown_turn = turn;
        self.busy = false;
        match result {
            Ok(found) => {
                if link && found.is_empty() {
                    self.notice = Some(LINK_NEEDS_CATALOG.to_owned());
                }
                self.hits = Some(found.hits);
                self.albums = found.albums;
                self.artists = found.artists;
                self.shown_for = query;
            }
            Err(said) => {
                self.hits = None;
                self.albums = Vec::new();
                self.artists = Vec::new();
                self.notice = Some(said);
            }
        }
    }

    /// What the one status line says: a failure, the search under way, or nothing found.
    pub fn status(&self) -> Option<String> {
        if let Some(notice) = &self.notice {
            return Some(notice.clone());
        }
        // A search under way over results that are still shown is said by the dimming alone.
        let empty = self.hits.as_ref().is_some_and(Vec::is_empty)
            && self.albums.is_empty()
            && self.artists.is_empty();
        let over = self.hits.as_ref().is_some_and(|_| !empty);
        if self.busy {
            return (!over).then(|| SEARCHING.to_owned());
        }
        empty.then(|| NO_RESULTS.to_owned())
    }

    /// The rows that are on their way into the queue, as the page marks them, and the ones
    /// that went in.
    pub fn done(&self, key: &str, now: Instant) -> Done {
        if self.sending.get(key).is_some_and(|since| now.duration_since(*since) >= SLOW) {
            Done::Adding
        } else if self.added.contains(key) {
            Done::Added
        } else {
            Done::Nothing
        }
    }
}

pub use orca_interface::screens::pod::add::Done;

/// A failure of the Pod's catalog, in words (`findFailure`).
pub fn find_failure(failure: &FindFailure, service: Option<&str>) -> String {
    match failure {
        FindFailure::NoPod => "The Pod has ended.".into(),
        FindFailure::NoCatalog => NO_CATALOG.into(),
        FindFailure::NotALink => {
            "That isn't a Spotify, TIDAL, YouTube Music, Qobuz, Apple Music or SoundCloud track link.".into()
        }
        FindFailure::NoSuchTrack => "The service has no track for that link.".into(),
        FindFailure::Refused => match service {
            Some("TIDAL") => {
                "TIDAL refused the request. Sign out of TIDAL in Settings and sign in again.".into()
            }
            Some(name) => format!("{name} refused the request."),
            None => "The music service refused the request.".into(),
        },
        FindFailure::Failed { detail } => format!("The catalog didn't answer ({detail})."),
    }
}

/// A failure of the library, in words (`library.failure`).
pub fn library_failure(failure: &LibraryFailure, service: &str) -> String {
    match failure {
        LibraryFailure::NotSignedIn => {
            format!("Sign in to {service} in Settings to see your library.")
        }
        LibraryFailure::PlayerClosed => format!("Open {service} from Orca to see your library."),
        LibraryFailure::SignInAgain => {
            format!("Sign in to {service} again in Settings to see your library.")
        }
        LibraryFailure::Refused => format!("{service} refused the request."),
        LibraryFailure::Missing => format!("{service} no longer has that."),
        LibraryFailure::Failed { detail } => format!("{service} didn't answer ({detail})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(title: &str) -> Hit {
        Hit {
            track: orca_protocol::Track {
                isrc: None,
                title: title.to_owned(),
                artists: Vec::new(),
                album: None,
                version: None,
                duration_ms: 0,
                explicit: None,
                year: None,
                refs: Vec::new(),
                artwork: None,
            },
            artwork: None,
        }
    }

    #[test]
    fn a_text_rests_280_ms_before_it_is_searched_and_a_new_one_starts_the_rest_again() {
        let mut finds = Finds::default();
        let start = Instant::now();
        finds.watch("blu", start);
        assert_eq!(finds.due(start + Duration::from_millis(100)), None);
        finds.watch("blue", start + Duration::from_millis(100));
        assert_eq!(finds.due(start + Duration::from_millis(300)), None);
        assert_eq!(finds.due(start + Duration::from_millis(381)).as_deref(), Some("blue"));
        assert_eq!(finds.due(start + Duration::from_millis(500)), None);
    }

    #[test]
    fn typing_again_discards_a_reply_during_the_debounce() {
        let mut finds = Finds::default();
        let start = Instant::now();
        let first = "https://example.org/one";
        finds.watch(first, start);
        let (turn, query, _) = finds.begin(first);
        finds.watch("https://example.org/two", start + Duration::from_millis(300));
        finds.answer(turn, query, Ok(Answer::tracks(vec![hit("old")])), true);
        assert!(finds.hits.is_none());
        assert!(finds.stale());
        assert_eq!(
            finds.due(start + Duration::from_millis(590)).as_deref(),
            Some("https://example.org/two")
        );
    }

    #[test]
    fn an_answer_for_an_older_text_is_dropped() {
        let mut finds = Finds { reach_read: true, ..Finds::default() };
        let (first, _, _) = finds.begin("https://example.org/track");
        let (second, query, plan) = finds.begin("https://example.org/other");
        assert_eq!(plan, Plan::Link);
        finds.answer(first, "x".into(), Ok(Answer::tracks(vec![hit("old")])), true);
        assert!(finds.hits.is_none() && finds.busy, "the older answer changed nothing");
        finds.answer(second, query, Ok(Answer::tracks(vec![hit("new")])), true);
        assert_eq!(finds.hits.as_ref().map(Vec::len), Some(1));
        assert!(!finds.busy);
    }

    #[test]
    fn a_search_with_no_catalog_says_so_and_asks_nobody() {
        let mut finds = Finds::default();
        let (_, _, plan) = finds.begin("blue");
        assert_eq!(plan, Plan::Nothing);
        assert_eq!(finds.status().as_deref(), Some(NO_CATALOG));
    }

    #[test]
    fn albums_or_artists_alone_are_results_and_nothing_at_all_is_no_tracks_found() {
        let mut finds = Finds { reach_read: true, ..Finds::default() };
        let (turn, query, _) = finds.begin("https://example.org/track");
        let album = Shelf { kind: "album".into(), name: "A".into(), ..Shelf::default() };
        let found = Answer { albums: vec![album], ..Answer::default() };
        finds.answer(turn, query, Ok(found), false);
        assert_eq!(finds.status(), None);
        assert!(finds.hits.as_ref().is_some_and(Vec::is_empty));
        finds.albums.clear();
        assert_eq!(finds.status().as_deref(), Some(NO_RESULTS));
    }

    #[test]
    fn an_empty_field_clears_the_results() {
        let mut finds = Finds { hits: Some(vec![hit("a")]), ..Finds::default() };
        let (_, _, plan) = finds.begin("  ");
        assert_eq!(plan, Plan::Nothing);
        assert!(finds.hits.is_none());
        assert_eq!(finds.status(), None);
    }

    #[test]
    fn a_row_says_adding_after_a_moment_and_added_when_it_went_in() {
        let mut finds = Finds::default();
        let now = Instant::now();
        finds.sending.insert("k".into(), now);
        assert_eq!(finds.done("k", now), Done::Nothing);
        assert_eq!(finds.done("k", now + SLOW), Done::Adding);
        finds.sending.clear();
        finds.added.insert("k".into());
        assert_eq!(finds.done("k", now + SLOW), Done::Added);
    }

    #[test]
    fn the_catalog_failures_read_as_the_page_reads_them() {
        assert_eq!(
            find_failure(&FindFailure::Refused, Some("TIDAL")),
            "TIDAL refused the request. Sign out of TIDAL in Settings and sign in again."
        );
        assert_eq!(
            library_failure(&LibraryFailure::PlayerClosed, "Spotify"),
            "Open Spotify from Orca to see your library."
        );
    }
}

// <wtl> project: orca | file: apps/native/src/adding.rs | author: watchthelight </wtl>
//! What the add panel does on the window's thread: opens, looks at its field, sends a search,
//! builds its rows and puts tracks into the queue (pod/AddTracks.svelte, pod/TrackRow.svelte).
//! The state is `finds.rs`; every call that can take time runs on the runtime and answers
//! through the inbox.

use std::time::Instant;

use orca_app::library::LibraryFailure;
use orca_app::pod::Hit;
use orca_interface::field::Field;
use orca_interface::pod::PodView;
use orca_interface::screens::pod::Panel;
use orca_interface::screens::pod::add::{Tab, keys};
use orca_interface::screens::pod::standing::queue_off;
use orca_ui::anim::{Key, sub};
use serde_json::json;

use crate::finds::{Answer, BATCH, Plan, find_failure, key_of, library_failure};
use crate::inbox::Msg;
use crate::shell::{Shell, display_name, player_named};

/// A track as the add command carries it: with the cover shown here, so the others show it
/// before their own catalog has answered.
pub fn send_form(hit: &Hit) -> Option<serde_json::Value> {
    let mut track = serde_json::to_value(&hit.track).ok()?;
    if let Some(address) = hit.artwork.as_deref().filter(|a| sendable(a)) {
        track["artwork"] = json!(address);
    }
    Some(track)
}

/// A cover address the protocol takes along with a track: https, at most 256 characters, and
/// only characters the page's own check allows (`sendable`).
fn sendable(url: &str) -> bool {
    url.len() <= 256
        && url.starts_with("https://")
        && url.bytes().all(|b| matches!(b, b'!' | b'#'..=b'[' | b']'..=b'~'))
}

impl Shell {
    /// Opens the panel with nothing in it, and asks the Pod what this side can look things up
    /// in and whether the library can be read.
    pub fn open_add(&mut self) {
        self.add_generation += 1;
        self.panel = Some(Panel::Add);
        self.finds = crate::finds::Finds::default();
        self.stock = crate::library::Stock::default();
        self.add_search = Field::new("");
        self.add_note = Field::new("");
        self.add_tab = Tab::Search;
        self.spawn_add(|core, inbox, generation| {
            Box::pin(async move {
                let reach = core.pod_reach().await;
                let player = reach
                    .and_then(|reach| serde_json::to_value(reach.provider).ok())
                    .and_then(|value| value.as_str().and_then(player_named))
                    .filter(|player| {
                        matches!(
                            player,
                            orca_app::players::Player::Spotify | orca_app::players::Player::Tidal
                        )
                    });
                let (mut reachable, mut why) = (false, None);
                if let Some(player) = player {
                    let state = core.library_state(player).await;
                    reachable = state.signed_in && !state.sign_in_again;
                    if !reachable {
                        let failure = if state.signed_in {
                            LibraryFailure::SignInAgain
                        } else if state.through_player {
                            LibraryFailure::PlayerClosed
                        } else {
                            LibraryFailure::NotSignedIn
                        };
                        why = Some(library_failure(&failure, display_name(player)));
                    }
                }
                inbox.post(Msg::Reach { generation, reach, reachable, why });
            })
        });
    }

    /// Looks at the field and sends the search once it has rested.
    pub fn follow_add(&mut self, now: Instant) {
        self.follow_ask(now);
        if self.panel != Some(Panel::Add) {
            return;
        }
        let text = self.add_search.text.clone();
        self.finds.watch(&text, now);
        // Reach wakes the window when the service is known. Keep early input pending.
        if self.finds.reach_read
            && let Some(text) = self.finds.due(now)
        {
            self.search(&text);
        }
    }

    /// Sends the search for a text: a link, the library's or the Pod's catalog. An answer for
    /// an older search is dropped when it comes.
    fn search(&mut self, text: &str) {
        if self.shows_search() {
            self.stock.menu = None;
        }
        let (turn, query, plan) = self.finds.begin(text);
        let service = self
            .finds
            .reach
            .and_then(|reach| reach.search)
            .and_then(|search| serde_json::to_value(search).ok())
            .and_then(|value| value.as_str().and_then(player_named))
            .map(display_name);
        match plan {
            Plan::Nothing => {}
            Plan::Link => self.spawn_add(move |core, inbox, generation| {
                Box::pin(async move {
                    let result = match core.track_link(&query).await {
                        Ok(linked) => Ok(Answer::tracks(linked.found.into_iter().collect())),
                        Err(failure) => Err(find_failure(&failure, service)),
                    };
                    inbox.post(Msg::Found { generation, turn, query, link: true, result });
                })
            }),
            Plan::Library(player) => self.spawn_add(move |core, inbox, generation| {
                Box::pin(async move {
                    let result = match core.library_find(player, query.clone()).await {
                        Ok(found) => Ok(Answer {
                            hits: found.tracks,
                            albums: serde_json::to_value(&found.albums)
                                .ok()
                                .and_then(|v| serde_json::from_value(v).ok())
                                .unwrap_or_default(),
                            artists: serde_json::to_value(&found.artists)
                                .ok()
                                .and_then(|v| serde_json::from_value(v).ok())
                                .unwrap_or_default(),
                        }),
                        Err(failure) => Err(library_failure(&failure, display_name(player))),
                    };
                    inbox.post(Msg::Found { generation, turn, query, link: false, result });
                })
            }),
            Plan::Catalog => self.spawn_add(move |core, inbox, generation| {
                Box::pin(async move {
                    let result = match core.track_search(&query).await {
                        Ok(found) => Ok(Answer::tracks(found)),
                        Err(failure) => Err(find_failure(&failure, service)),
                    };
                    inbox.post(Msg::Found { generation, turn, query, link: false, result });
                })
            }),
        }
    }

    /// A press on a row's Play next or Add, or on what the library puts on it. Returns whether
    /// the key was one of theirs.
    pub fn row_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        if self.library_keys(pressed, view) {
            return true;
        }
        let count = self.shown_hits().len();
        for index in 0..count {
            let next = pressed == sub(keys::NEXT, index as u64);
            if next || pressed == sub(keys::ADD, index as u64) {
                let place = if next { json!({"at": "next"}) } else { json!({"at": "end"}) };
                self.add_one(index, place, view);
                return true;
            }
        }
        false
    }

    /// Puts one result into the queue. The results of an older text stay on show while a new
    /// search runs, and are not added then; a second press while the first has no answer is
    /// not a second add.
    fn add_one(&mut self, index: usize, place: serde_json::Value, view: &PodView) {
        if (self.shows_search() && self.finds.stale()) || queue_off(view).is_some() {
            return;
        }
        let Some(hit) = self.shown_hits().get(index).cloned() else {
            return;
        };
        let key = key_of(&hit);
        if self.finds.sending.contains_key(&key) {
            return;
        }
        self.add_hits(vec![hit], place, view);
    }

    /// Sends the add: at most `BATCH` tracks, each carrying the cover shown here, the note
    /// with the first, used up once the Pod took it.
    fn add_hits(&mut self, hits: Vec<Hit>, place: serde_json::Value, view: &PodView) {
        let now = Instant::now();
        let note = self.add_note.text.trim().to_owned();
        let note = (view.reactions && !note.is_empty()).then_some(note);
        for (part, chunk) in hits.chunks(BATCH).enumerate() {
            let keys: Vec<String> = chunk.iter().map(key_of).collect();
            for key in &keys {
                self.finds.sending.insert(key.clone(), now);
            }
            let tracks: Vec<serde_json::Value> = chunk.iter().filter_map(send_form).collect();
            let said = if part == 0 { note.clone() } else { None };
            let used = said.is_some();
            let command = json!({"do": "add", "tracks": tracks, "place": place, "note": said});
            let Ok(command) = serde_json::from_value::<orca_engine::Command>(command) else {
                for key in &keys {
                    self.finds.sending.remove(key);
                }
                continue;
            };
            let turn = self.turn;
            self.spawn_add(move |core, inbox, generation| {
                Box::pin(async move {
                    let refused = core.pod_command(command).await.err();
                    let ok = refused.is_none();
                    if let Some(refusal) = refused {
                        let said = serde_json::to_value(&refusal).unwrap_or_default();
                        inbox.post(Msg::Declined(turn, said));
                    }
                    inbox.post(Msg::Added { generation, keys, ok, note_used: ok && used });
                })
            });
        }
    }
}

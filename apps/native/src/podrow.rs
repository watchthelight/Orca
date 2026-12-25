// <wtl> project: orca | file: apps/native/src/podrow.rs | author: watchthelight </wtl>
//! What the Pod's people row keeps between frames (pod/People.svelte): the guest's menu that is
//! open, the question before ending a Pod, an offer of the Pod that was accepted and not yet
//! carried out, and how the last offer came out. Also the Pod as it last stood, which the card
//! at the end of a Pod and the fade of a screen whose Pod is gone are drawn from.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use orca_interface::controls::Ui;
use orca_interface::pod::{Participant, PodView, Seat};
use orca_interface::screens::pod::people::{GuestMenu, INVITE_SEAT, Row, can_befriend, keys};
use orca_interface::screens::pod::{lines, standing};
use orca_interface::transition::ways;
use orca_ui::anim::{Key, key, sub};
use orca_ui::window::Command;
use winit::keyboard::NamedKey;

use crate::shell::Shell;

/// The row's own state.
#[derive(Debug, Default)]
pub struct PodRow {
    /// Whose menu it is. Kept while the menu goes out, which is why it is not cleared on close.
    pub seat: Option<Seat>,
    /// The menu is open.
    pub open: bool,
    /// Remove from Pod was chosen once: the item now asks to be chosen again.
    pub removing: bool,
    /// End Pod was chosen once with others in the Pod.
    pub ending: bool,
    /// Accept was pressed and the Pod has not yet moved.
    pub accepting: bool,
    /// The number of the last offer that was told.
    pub offer_seen: Option<u64>,
    /// The Pod as it last stood while open, for the card at its end (lib/recap.ts).
    pub last_open: Option<PodView>,
    /// The Pod as it last stood in any stage: what a screen whose Pod is gone is drawn from
    /// while it fades out.
    pub gone: Option<PodView>,
    /// The seats that have been drawn since the Pod's screen came, each fading in once.
    pub seen: HashSet<Seat>,
    /// Which offer's words are on show: 0 none, 1 asked of this side, 2 made by this side.
    pub offer_mode: u8,
    /// This side's Orca id while friends are on, read when the Pod opens.
    pub my_id: Option<String>,
    pub friends_read: bool,
    /// The ids asked to be friends from this Pod, kept with the friends and the asked.
    pub asked: Vec<String>,
    /// What came of asking, and until when it is shown (6 s, as `NOTICE_MS`).
    pub friend_notice: Option<(String, Instant)>,
    /// The press being handled was a pointer's, not a key's.
    pub pointer: bool,
}

/// What the row needs of the friends, owned for the frame.
#[derive(Debug, Default)]
pub struct FriendCtx {
    pub mine: Option<String>,
    pub known: Vec<String>,
    pub notice: Option<String>,
}

impl PodRow {
    /// A new Pod, or none: what belonged to the last one goes.
    pub fn reset(&mut self) {
        *self = Self { gone: self.gone.take(), ..Self::default() };
    }

    pub fn close(&mut self) {
        self.open = false;
        self.removing = false;
    }
}

/// The menu's own time, `:popover-open` in and `[popover]` out.
const MENU_T: Key = key("pod.guest-menu.t");

/// The keys of the guest menu's items, in the order they are reached with the arrows.
const ITEMS: [Key; 5] =
    [keys::ALLOW_QUEUE, keys::ALLOW_PLAY, keys::MENU_FRIEND, keys::OFFER, keys::REMOVE];
/// The times of a seat and of the offer coming in.
const SEAT_T: Key = key("pod.seat.t");
const OFFER_T: Key = key("pod.offer.t");
/// How long what came of asking somebody to be friends stays (People.svelte, 6000).
const FRIEND_NOTICE: Duration = Duration::from_millis(6000);

impl Shell {
    /// The row as the frame draws it: the menu with how far it has come, and the questions.
    pub(crate) fn people_row<'a>(
        &mut self,
        ui: &mut Ui,
        view: &PodView,
        notice: Option<&'a str>,
        friends: &'a FriendCtx,
    ) -> Row<'a> {
        let hosting = view.role == "host" && view.stage == "open";
        let seat_here = self.row.seat.is_some_and(|seat| view.guests.iter().any(|g| g.id == seat));
        // A guest who left, or a Pod this side no longer hosts, has no menu.
        if self.row.open && !(hosting && seat_here) {
            self.row.close();
        }
        let t = ui.frame.tweens.presence(MENU_T, self.row.open, ways::MENU_IN, ways::MENU_OUT);
        let menu =
            self.row.seat.filter(|_| seat_here && (self.row.open || t > 0.0)).map(|seat| {
                GuestMenu { seat, removing: self.row.removing, open: self.row.open, t }
            });
        let others = standing::others(view).len();
        let to_me = view.offer == Some(view.you) && view.role == "guest";
        if !to_me {
            self.row.accepting = false;
        }
        // A seat that arrives, or the empty one that comes back, fades in where it stands; so
        // does the offer (`@starting-style`). What was drawn before does not play again.
        let mut seat_t = Vec::new();
        let mut seats: Vec<Seat> = view.host.iter().map(|p| p.id).collect();
        seats.extend(view.guests.iter().map(|p| p.id));
        if hosting && !view.full() {
            seats.push(INVITE_SEAT);
        }
        for seat in seats {
            let key = sub(SEAT_T, u64::from(seat));
            if self.row.seen.insert(seat) {
                ui.frame.tweens.set(key, 0.0);
            }
            let t = ui.frame.tweens.presence(key, true, ways::SEAT_IN, ways::SEAT_IN);
            seat_t.push((seat, t));
        }
        let asked_of = view.offer.and_then(|seat| view.guests.iter().find(|g| g.id == seat));
        let mode = if to_me {
            1
        } else if view.role == "host" && asked_of.is_some() {
            2
        } else {
            0
        };
        if mode != self.row.offer_mode {
            self.row.offer_mode = mode;
            if mode != 0 {
                ui.frame.tweens.set(OFFER_T, 0.0);
            }
        }
        let offer_t = if mode != 0 {
            ui.frame.tweens.presence(OFFER_T, true, ways::SEAT_IN, ways::SEAT_IN)
        } else {
            1.0
        };
        Row {
            menu,
            asking: self.row.ending && view.role == "host" && others > 0,
            accepting: self.row.accepting,
            notice,
            friend_notice: friends.notice.as_deref(),
            mine: friends.mine.as_deref(),
            known: &friends.known,
            seat_t,
            offer_t,
        }
    }

    /// What the row needs of the friends this frame: this side's id, who is friends or asked, and
    /// what came of the last asking while it is shown.
    pub(crate) fn friend_ctx(&self) -> FriendCtx {
        let now = Instant::now();
        let mut known = self.friend_ids.clone();
        known.extend(self.outgoing_ids.iter().cloned());
        known.extend(self.row.asked.iter().cloned());
        FriendCtx {
            mine: self.row.my_id.clone(),
            known,
            notice: self
                .row
                .friend_notice
                .as_ref()
                .filter(|(_, until)| *until > now)
                .map(|(text, _)| text.clone()),
        }
    }

    fn can_friend(&self, view: &PodView, person: &Participant) -> bool {
        let mut known = self.friend_ids.clone();
        known.extend(self.outgoing_ids.iter().cloned());
        known.extend(self.row.asked.iter().cloned());
        can_befriend(view, self.row.my_id.as_deref(), &known, person)
    }

    /// Asks somebody in the Pod to be friends, by their Orca id (`friends_ask`).
    pub(crate) fn befriend(&mut self, view: &PodView, seat: Seat) {
        let Some(person) = view.host.iter().chain(view.guests.iter()).find(|p| p.id == seat) else {
            return;
        };
        let Some(id) = person.orca_id.clone() else { return };
        let name = person.name.clone();
        self.row.friend_notice = None;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = core.friends_ask(None, Some(id.clone())).await.map(|asked| {
                    serde_json::to_value(asked).ok().as_ref().and_then(|v| v.as_str())
                        == Some("friends")
                });
                inbox.post(crate::inbox::Msg::Befriended { id, name, result });
            })
        });
    }

    /// The service answered: the button goes, and the words say what became of it.
    pub(crate) fn befriended(&mut self, id: String, name: &str, result: Result<bool, String>) {
        let text = match result {
            Ok(friends) => {
                self.row.asked.push(id);
                if friends { lines::friends_with(name) } else { lines::friend_asked(name) }
            }
            Err(reason) => crate::words::friends_failed(&reason),
        };
        self.row.friend_notice = Some((text, Instant::now() + FRIEND_NOTICE));
    }

    /// When the line about a friend request is to go, for the window's wake.
    pub(crate) fn friend_notice_until(&self) -> Option<Instant> {
        self.row.friend_notice.as_ref().map(|(_, until)| *until)
    }

    /// Whether a press of the row's own is a key of the menu or of a guest's button.
    pub(crate) fn row_owns(&self, pressed: Key, view: &PodView) -> bool {
        ITEMS.contains(&pressed)
            || view.guests.iter().any(|guest| pressed == sub(keys::GUEST, u64::from(guest.id)))
    }

    /// A control of the people row was pressed. Whether it was one of its own.
    pub(crate) fn people_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        let hosting = view.role == "host";
        for person in view.host.iter().chain(view.guests.iter()) {
            if pressed == sub(keys::BEFRIEND, u64::from(person.id)) {
                self.befriend(view, person.id);
                return true;
            }
        }
        if hosting {
            for guest in &view.guests {
                if pressed == sub(keys::GUEST, u64::from(guest.id)) {
                    if self.row.open && self.row.seat == Some(guest.id) {
                        self.row.close();
                    } else {
                        self.row.seat = Some(guest.id);
                        self.row.open = true;
                        self.row.removing = false;
                        // The menu opens with the focus on its first item, drawn only when a
                        // key opened it: after a pointer press `:focus-visible` shows no ring.
                        self.out.push(if self.row.pointer {
                            Command::FocusQuiet(keys::ALLOW_QUEUE)
                        } else {
                            Command::Focus(keys::ALLOW_QUEUE)
                        });
                    }
                    return true;
                }
            }
            if self.row.open && self.menu_item(pressed, view) {
                return true;
            }
        }
        if pressed == keys::ACCEPT {
            self.row.accepting = true;
            self.send(serde_json::json!({"do": "answer_offer", "accept": true}));
        } else if pressed == keys::DECLINE {
            self.row.accepting = false;
            self.send(serde_json::json!({"do": "answer_offer", "accept": false}));
        } else if pressed == keys::TAKE_BACK {
            self.send(serde_json::json!({"do": "offer_host", "to": null}));
        } else if pressed == keys::START_WITHOUT {
            self.send(serde_json::json!({"do": "play"}));
        } else if pressed == keys::END_NO {
            self.row.ending = false;
        } else if pressed == keys::END_YES {
            self.row.ending = false;
            self.leave(crate::shell::Screen::Home, false);
        } else if pressed == keys::LEAVE {
            // Ending a Pod somebody else is in is asked about once.
            if hosting && !standing::others(view).is_empty() && !self.row.ending {
                self.row.ending = true;
            } else {
                self.row.ending = false;
                self.leave(crate::shell::Screen::Home, false);
            }
        } else {
            return false;
        }
        true
    }

    /// An item of the open guest menu was pressed. Whether it was one.
    fn menu_item(&mut self, pressed: Key, view: &PodView) -> bool {
        let Some(seat) = self.row.seat else { return false };
        if let Some((queue, playback)) =
            orca_interface::screens::pod::people::flipped(view, pressed)
        {
            // What guests may do holds for every guest; the menu stays open.
            self.send(serde_json::json!({
                "do": "permissions",
                "permissions": {"queue": queue, "playback": playback},
            }));
        } else if pressed == keys::MENU_FRIEND {
            self.row.close();
            self.befriend(view, seat);
        } else if pressed == keys::OFFER {
            if view.offer == Some(seat) {
                self.row.close();
                self.send(serde_json::json!({"do": "offer_host", "to": null}));
            } else if view.can_offer.as_deref() == Some("yes") {
                self.row.close();
                self.send(serde_json::json!({"do": "offer_host", "to": seat}));
            }
        } else if pressed == keys::REMOVE {
            // Taking somebody out of the Pod is asked about once, as clearing the queue is.
            if self.row.removing {
                self.row.close();
                self.send(serde_json::json!({"do": "remove_guest", "who": seat}));
            } else {
                self.row.removing = true;
            }
        } else {
            return false;
        }
        true
    }

    /// The arrows, for the open guest menu, when the Pod has a view.
    pub(crate) fn menu_arrow_now(
        &mut self,
        key: &winit::keyboard::Key,
        focused: Option<Key>,
    ) -> bool {
        if !self.row.open {
            return false;
        }
        let Some(view) = self.view.clone() else { return false };
        self.menu_arrow(key, focused, &view)
    }

    /// The arrows move the focus along the open menu's items, round the ends.
    pub(crate) fn menu_arrow(
        &mut self,
        key: &winit::keyboard::Key,
        focused: Option<Key>,
        view: &PodView,
    ) -> bool {
        if !self.row.open {
            return false;
        }
        let friend = self
            .row
            .seat
            .and_then(|seat| view.guests.iter().find(|g| g.id == seat))
            .is_some_and(|guest| self.can_friend(view, guest));
        let items: Vec<Key> =
            ITEMS.iter().copied().filter(|item| friend || *item != keys::MENU_FRIEND).collect();
        let step: isize = match key {
            winit::keyboard::Key::Named(NamedKey::ArrowDown) => 1,
            winit::keyboard::Key::Named(NamedKey::ArrowUp) => -1,
            _ => return false,
        };
        let at = focused.and_then(|key| items.iter().position(|item| *item == key));
        let at = at.map_or(-1, |at| at as isize);
        let len = items.len() as isize;
        let next = (at + step + len).rem_euclid(len) as usize;
        self.out.push(Command::Focus(items[next]));
        true
    }

    /// The Pod as it stands now, for the words about an offer that has come out and for the
    /// card at the end. Called with each view the Pod sends.
    pub(crate) fn row_takes(&mut self, view: &PodView) {
        if view.stage == "open" {
            self.row.last_open = Some(view.clone());
        }
        self.row.gone = Some(view.clone());
        // Who can be asked to be friends is read when the Pod opens (People.svelte, `onMount`).
        if !self.row.friends_read {
            self.row.friends_read = true;
            let state = self.core.friends_state();
            if state.on {
                self.row.my_id = state.id;
                self.load_friends();
            }
        }
        // How an offer came out is said once, and the number the first view carries is the
        // one already past (People.svelte, `offerSeen`).
        let n = view.offer_past.as_ref().map_or(0, |past| past.n);
        match self.row.offer_seen {
            None => self.row.offer_seen = Some(n),
            Some(seen) if seen != n => {
                self.row.offer_seen = Some(n);
                if let Some(past) = &view.offer_past
                    && let Some(text) = lines::offer_past(
                        &past.outcome,
                        &past.name,
                        past.yours,
                        view.role == "host",
                    )
                {
                    self.say(text);
                }
            }
            Some(_) => {}
        }
    }
}

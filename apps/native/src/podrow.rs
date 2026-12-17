// <wtl> project: orca | file: apps/native/src/podrow.rs | author: watchthelight </wtl>
//! What the Pod's people row keeps between frames (pod/People.svelte): the guest's menu that is
//! open, the question before ending a Pod, an offer of the Pod that was accepted and not yet
//! carried out, and how the last offer came out. Also the Pod as it last stood, which the card
//! at the end of a Pod and the fade of a screen whose Pod is gone are drawn from.

use orca_interface::controls::Ui;
use orca_interface::pod::{PodView, Seat};
use orca_interface::screens::pod::people::{GuestMenu, Row, keys};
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
const ITEMS: [Key; 4] = [keys::ALLOW_QUEUE, keys::ALLOW_PLAY, keys::OFFER, keys::REMOVE];

impl Shell {
    /// The row as the frame draws it: the menu with how far it has come, and the questions.
    pub(crate) fn people_row<'a>(
        &mut self,
        ui: &mut Ui,
        view: &PodView,
        notice: Option<&'a str>,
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
        Row {
            menu,
            asking: self.row.ending && view.role == "host" && others > 0,
            accepting: self.row.accepting,
            notice,
        }
    }

    /// Whether a press of the row's own is a key of the menu or of a guest's button.
    pub(crate) fn row_owns(&self, pressed: Key, view: &PodView) -> bool {
        ITEMS.contains(&pressed)
            || view.guests.iter().any(|guest| pressed == sub(keys::GUEST, u64::from(guest.id)))
    }

    /// A control of the people row was pressed. Whether it was one of its own.
    pub(crate) fn people_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        let hosting = view.role == "host";
        if hosting {
            for guest in &view.guests {
                if pressed == sub(keys::GUEST, u64::from(guest.id)) {
                    if self.row.open && self.row.seat == Some(guest.id) {
                        self.row.close();
                    } else {
                        self.row.seat = Some(guest.id);
                        self.row.open = true;
                        self.row.removing = false;
                        // The menu opens with the focus on its first item.
                        self.out.push(Command::Focus(keys::ALLOW_QUEUE));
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

    /// The arrows move the focus along the open menu's items, round the ends.
    pub(crate) fn menu_arrow(&mut self, key: &winit::keyboard::Key, focused: Option<Key>) -> bool {
        if !self.row.open {
            return false;
        }
        let step: isize = match key {
            winit::keyboard::Key::Named(NamedKey::ArrowDown) => 1,
            winit::keyboard::Key::Named(NamedKey::ArrowUp) => -1,
            _ => return false,
        };
        let at = focused.and_then(|key| ITEMS.iter().position(|item| *item == key));
        let at = at.map_or(-1, |at| at as isize);
        let len = ITEMS.len() as isize;
        let next = (at + step + len).rem_euclid(len) as usize;
        self.out.push(Command::Focus(ITEMS[next]));
        true
    }

    /// The Pod as it stands now, for the words about an offer that has come out and for the
    /// card at the end. Called with each view the Pod sends.
    pub(crate) fn row_takes(&mut self, view: &PodView) {
        if view.stage == "open" {
            self.row.last_open = Some(view.clone());
        }
        self.row.gone = Some(view.clone());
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

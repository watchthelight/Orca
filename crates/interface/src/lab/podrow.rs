// <wtl> project: orca | file: crates/interface/src/lab/podrow.rs | author: watchthelight </wtl>
//! The laboratory's states of the people row, the stage's trouble line and the card at the end
//! of a Pod. Where 2.5.6's laboratory has a wish for a state (`offer=1`, `offer=you`,
//! `offer=update`, `three=1`, `people=n`, `long=1`, `ad=1`, `fail=timeout`, `absent=1`) the
//! state is written the same way, as `playing&offer=1`; the views that a person has to press
//! their way to (the guest's menu, the question before ending a Pod, the card) are named here
//! and in scripts/ab/extra/pod.mjs under the same names.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::pod::{Avatar, Faces, Participant, PodView, Reacted};
use crate::screens::pod::people::{GuestMenu, Row};
use crate::screens::pod::recap;
use crate::screens::standby;
use crate::sky::{painted, sky_at};
use crate::theme::Theme;

/// The title of `longtitle=1`. The track keeps its cover, which follows the item and not the
/// words (Artwork.svelte reads only the id), so the cover of the title it had is drawn for it.
pub const LONG_TITLE: &str = "A very long title that goes on and on, past the width of the stage and well beyond a second line of the title, so that it has to be cut";

/// A state of the open Pod that this file knows how to make.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub view: &'static str,
    pub telemetry: &'static str,
    wishes: Vec<(String, String)>,
    menu: Option<Menu>,
    asking: bool,
}

#[derive(Clone, Copy, Debug)]
enum Menu {
    Open,
    Removing,
}

fn base(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "playing" => ("playing", "telemetry-host"),
        "pod-empty" => ("open-empty", "telemetry-idle"),
        "playing-guest" => ("playing-guest", "telemetry-guest"),
        _ => return None,
    })
}

/// The state's base and its wishes, from `playing&offer=1` and the named states.
pub fn resolve(state: &str) -> Option<Resolved> {
    let named = |name: &str, wishes: &str, menu, asking| {
        let (view, telemetry) = base(name)?;
        Some(Resolved { view, telemetry, wishes: split(wishes), menu, asking })
    };
    match state {
        "guest-menu" => return named("playing", "", Some(Menu::Open), false),
        "guest-menu-remove" => return named("playing", "", Some(Menu::Removing), false),
        "guest-menu-offered" => return named("playing", "offer=1", Some(Menu::Open), false),
        "guest-menu-update" => return named("playing", "offer=update", Some(Menu::Open), false),
        "guest-menu-friend" => return named("playing", "orcaid=1", Some(Menu::Open), false),
        "end-question" => return named("playing", "", None, true),
        "end-question-three" => return named("playing", "three=1", None, true),
        _ => {}
    }
    let (name, wishes) = state.split_once('&').unwrap_or((state, ""));
    named(name, wishes, None, false).filter(|made| !made.wishes.is_empty())
}

fn split(wishes: &str) -> Vec<(String, String)> {
    wishes
        .split('&')
        .filter(|each| !each.is_empty())
        .map(|each| {
            let (key, value) = each.split_once('=').unwrap_or((each, ""));
            (key.to_owned(), value.to_owned())
        })
        .collect()
}

/// The pictures of `faces=1` (and of `chat-faces`): the made-by portrait for every seat but the
/// third, which keeps the initial on its color. 2.5.6's laboratory gives the same seats the same
/// picture in the same wish (lab/Lab.svelte); the portrait is the artist's, from the intro.
pub fn lab_faces() -> Faces {
    thread_local! {
        static PORTRAIT: Option<orca_ui::sk::Image> = orca_ui::sk::Image::from_encoded(
            orca_ui::sk::Data::new_copy(include_bytes!("../../assets/made-by.png")),
        );
    }
    let Some(image) = PORTRAIT.with(Clone::clone) else { return Faces::default() };
    Faces((0..8u8).filter(|seat| *seat != 2).map(|seat| (seat, image.clone())).collect())
}

/// A person added by `three=1` or `people=n` (lab/Lab.svelte): the first guest's copy under
/// another name, service and hue.
fn invented(first: &Participant, at: usize) -> Participant {
    const NAMES: [&str; 7] = ["Kai", "Ren", "Ash", "Kit", "Lee", "Max", "Ivy"];
    const SERVICES: [&str; 6] =
        ["spotify", "youtube_music", "tidal", "qobuz", "apple_music", "soundcloud"];
    Participant {
        id: (at + 1) as u8,
        name: NAMES.get(at).copied().unwrap_or(&first.name).to_owned(),
        provider: SERVICES[at % 6].to_owned(),
        avatar: Avatar { hue: ((40 + 47 * at) % 360) as f64 },
        presence: "here".into(),
        ..first.clone()
    }
}

impl Resolved {
    fn wish(&self, key: &str) -> Option<&str> {
        self.wishes.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Makes the wishes of the state in the view, and gives the row that goes with it.
    pub fn apply(&self, view: &mut PodView) -> Staged {
        let people = if self.wish("three").is_some() {
            3
        } else {
            self.wish("people").and_then(|n| n.parse().ok()).unwrap_or(0)
        };
        if people > 2
            && let Some(first) = view.guests.first().or(view.host.as_ref()).cloned()
        {
            let mut guests: Vec<Participant> =
                view.guests.iter().filter(|guest| guest.id == 1).cloned().collect();
            for at in guests.len()..people.min(8) - 1 {
                guests.push(invented(&first, at));
            }
            view.guests = guests;
        }
        // `service=soundcloud` puts the first guest on another service, as the people row names it.
        if let Some(service) = self.wish("service")
            && let Some(guest) = view.guests.first_mut()
        {
            guest.provider = service.to_owned();
        }
        if self.wish("long").is_some() {
            let long = |stem: &str| format!("{stem}{}", "x".repeat(40)).chars().take(40).collect();
            if let Some(host) = &mut view.host {
                host.name = long("Robin");
            }
            for guest in &mut view.guests {
                guest.name = long(&guest.name);
            }
        }
        match self.wish("offer") {
            Some("update") => view.can_offer = Some("needs_update".into()),
            Some("you") => {
                view.offer = Some(view.you);
                view.can_host = true;
            }
            Some(seat) => {
                if let Ok(seat) = seat.parse::<u8>()
                    && (1..=7).contains(&seat)
                {
                    view.offer = Some(seat);
                }
            }
            None => {}
        }
        if let Some(seats) = self.wish("ad") {
            view.adverts = seats.split(',').filter_map(|seat| seat.parse().ok()).collect();
            view.can_start_without = view.is_host() && !view.adverts.is_empty();
        }
        if self.wish("faces").is_some() {
            view.faces = lab_faces();
        }
        if self.wish("longtitle").is_some()
            && let Some(current) = &mut view.queue.current
        {
            current.track.title = LONG_TITLE.into();
        }
        if let Some(failure) = self.wish("fail") {
            view.playback.failure = Some(failure.to_owned());
        }
        if self.wish("absent").is_some() {
            view.player.state = "absent".into();
        }
        if self.wish("orcaid").is_some() {
            // Everybody has an Orca id, as in the page's laboratory with friends on.
            for person in view.host.iter_mut().chain(view.guests.iter_mut()) {
                person.orca_id = Some(format!("orca-seat-{}", person.id));
            }
        }
        if self.wish("independent").is_some() {
            view.player.follow = "independent".into();
        }
        let seat = view.guests.first().map_or(1, |guest| guest.id);
        let menu = self.menu.map(|how| GuestMenu {
            seat,
            removing: matches!(how, Menu::Removing),
            open: true,
            t: 1.0,
        });
        Staged {
            row: Row {
                menu,
                asking: self.asking,
                mine: self.wish("orcaid").map(|_| "orca-me"),
                ..Row::default()
            },
            // 2.5.6's picture is taken after the focus was let go: no ring, no wash on an item.
            focus: None,
        }
    }
}

/// What the row holds in a state, and where the focus stands.
#[derive(Debug)]
pub struct Staged {
    pub row: Row<'static>,
    pub focus: Option<orca_ui::anim::Key>,
}

/// The card at the end of a Pod (`recap`, with a reaction on the track; `recap-plain`
/// without), as the Pod's standby screen shows it.
pub fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    if state != "recap" && state != "recap-plain" {
        return None;
    }
    let mut view = super::fixture("playing");
    if state == "recap"
        && let Some(item) = &mut view.queue.current
    {
        item.reactions = vec![Reacted { who: 0, reaction: "love".into() }];
    }
    let card = recap::recap_of(&view)?;
    view.stage = "over".into();
    view.over = Some(crate::pod::Over { kind: "ended".into(), reason: Some("host_ended".into()) });
    let sky = sky_at(elevation);
    let mut ui = Ui { fonts, theme: Theme::of(&sky), frame };
    let node = recap::recap(&mut ui, &card);
    let screen = standby::standby(&mut ui, Some(&view), false, Some(node));
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wishes_of_the_page_are_read_as_it_reads_them() {
        let made = resolve("playing&offer=1").expect("a state");
        assert_eq!(made.view, "playing");
        assert_eq!(made.wish("offer"), Some("1"));
        assert!(resolve("playing").is_none(), "no wish, no state of this file");
        assert!(resolve("playing-guest&three=1&offer=2").is_some());
        assert!(resolve("nothing&offer=1").is_none());
    }

    #[test]
    fn a_made_up_third_person_is_the_pages() {
        let made = resolve("playing&three=1").expect("a state");
        let mut view = super::super::fixture("playing");
        made.apply(&mut view);
        assert_eq!(view.guests.len(), 2);
        assert_eq!(view.guests[1].id, 2);
        assert_eq!(view.guests[1].name, "Ren");
        assert_eq!(view.guests[1].provider, "youtube_music");
    }

    #[test]
    fn the_menu_states_hold_the_menu_open_on_the_first_guest() {
        let made = resolve("guest-menu-remove").expect("a state");
        let mut view = super::super::fixture("playing");
        let staged = made.apply(&mut view);
        let menu = staged.row.menu.expect("a menu");
        assert_eq!((menu.seat, menu.removing, menu.open), (1, true, true));
        assert_eq!(staged.focus, None);
    }
}

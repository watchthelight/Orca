// <wtl> project: orca | file: crates/interface/src/lab/gaps.rs | author: watchthelight </wtl>
//! The laboratory states of the smaller gaps: Home while a Pod is made (`home-creating`, after
//! the connection has taken long enough that the screen says so), Join while it connects and
//! with the Pods hosts listed, and Friends with a notice. Each has an entry of the same name in
//! scripts/ab/extra/screens.mjs that takes 2.5.6's picture of it. The intro's own pages
//! (`intro`, `intro-2` to `intro-5`) are in settings.rs.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::marks::Player;
use crate::screens::friends::{self, words as friend_words};
use crate::screens::home::{Home, Wait, home_with};
use crate::screens::intro::{self, Intro};
use crate::screens::name::{self, Hosted, Join, ListedPod};
use crate::sky::{painted, sky_at};
use crate::strings::players;
use crate::theme::Theme;

/// The Pods the laboratory lists under Join a Pod; scripts/ab/extra/screens.mjs answers
/// 2.5.6's `listed_pods` with the same three.
fn listed() -> Vec<ListedPod> {
    let pod = |name: &str, hue, provider: &str, people, friend| ListedPod {
        name: name.into(),
        hue,
        provider: provider.into(),
        people,
        seats: 8,
        friend,
    };
    vec![
        pod("Maya", 200.0, "spotify", 2, true),
        pod("Jonas", 40.0, "tidal", 8, false),
        pod("Priya", 300.0, "youtube_music", 3, false),
    ]
}

/// The whole window in one of these states, or `None` for any other.
pub fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    let sky = sky_at(elevation);
    let mut ui = Ui { fonts, theme: Theme::of(&sky), frame };
    let screen = match state {
        "home-creating" => {
            let model = Home {
                player: Player::Spotify,
                presence: players::CONNECTED,
                version: Some("2.5.6".into()),
                act: None,
                menu: None,
                failure: None,
            };
            home_with(&mut ui, &model, Wait { creating: true, waiting: true }, None)
        }
        "join-listed" | "join-busy" => {
            let busy = state == "join-busy";
            let mut field = Field::new("");
            field.caret_off();
            let join = Join {
                friends_on: Some(!busy),
                waiting: busy,
                connecting: busy,
                hosted: Hosted { pods: (!busy).then(listed), ..Hosted::default() },
                ..Join::default()
            };
            name::join(&mut ui, &mut field, &join)
        }
        "friends-sent" | "friends-stale" | "friends-already" => {
            let sam = friends::Person { name: "Sam".into(), hue: 300.0 };
            let rin = friends::Person { name: "Rin".into(), hue: 60.0 };
            let mut view = super::settings::lab_friends();
            view.outgoing = vec![sam];
            match state {
                "friends-stale" => {
                    view.notice = Some(friend_words::REQUEST_SENT.into());
                    view.stale = true;
                }
                "friends-already" => {
                    view.notice = Some(friend_words::NOW_FRIENDS.into());
                    view.outgoing.push(rin);
                }
                _ => {
                    view.notice = Some(friend_words::REQUEST_SENT.into());
                    view.outgoing.push(rin);
                }
            }
            friends::friends(&mut ui, &view, &mut Field::new(""))
        }
        // The intro's own choices as they stand once made, and the intro of somebody who saw an
        // earlier one: its new pages only.
        "intro-new" => intro::intro(&mut ui, &Intro::new_pages()),
        "intro-sky-on" => intro::intro(&mut ui, &Intro { at: 2, sky_on: true, ..Intro::first() }),
        "intro-friends-yes" => {
            intro::intro(&mut ui, &Intro { at: 3, friends: Some(true), ..Intro::first() })
        }
        "intro-usage-on" => intro::intro(&mut ui, &Intro { at: 4, usage: true, ..Intro::first() }),
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

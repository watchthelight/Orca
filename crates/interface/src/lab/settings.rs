// <wtl> project: orca | file: crates/interface/src/lab/settings.rs | author: watchthelight </wtl>
//! The laboratory's `settings`, `friends` and `intro` states (lab/Lab.svelte): Settings at its
//! Profile tab, the Friends page with its made-up people, and the first page of the intro.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::screens::friends::{self, Friend, Friends, Hosting, Person};
use crate::screens::intro;
use crate::screens::settings::{self, Pane, Profile, Settings, Source};
use crate::sky::{painted, sky_at};
use crate::theme::Theme;

/// The whole window in one of these states, or `None` for any other.
pub fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    let sky = sky_at(elevation);
    let theme = Theme::of(&sky);
    let mut ui = Ui { fonts, theme, frame };
    let screen = match state {
        "settings" => {
            let mut name = Field::new("Bash");
            name.caret_off();
            settings::settings(&mut ui, &lab_settings(), &mut name)
        }
        "friends" => friends::friends(&mut ui, &lab_friends(), &mut Field::new("")),
        "intro" => intro::intro(&mut ui, &intro::Intro::first()),
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

/// The people of the laboratory's Friends screen (lab/Lab.svelte, `friendsDesk`): Kai, who
/// hosts a Pod and has listened with this side, a friend with a name too long for the line,
/// one request each way.
fn lab_friends() -> Friends {
    let person = |name: &str, hue: f64| Person { name: name.into(), hue };
    Friends {
        on: true,
        code: None,
        incoming: vec![person("Noor", 120.0)],
        friends: vec![
            Friend {
                person: person("Kai", 200.0),
                online: true,
                hosting: Some(Hosting { provider: "spotify".into(), people: 2, seats: 8 }),
                together: Some((12_000_000, 7)),
            },
            Friend {
                person: person("A friend with a very long name that does not fit", 30.0),
                online: false,
                hosting: None,
                together: None,
            },
        ],
        outgoing: vec![person("Sam", 300.0)],
    }
}

/// Settings as the laboratory opens it (lab/Lab.svelte): Profile, for a listener called Bash
/// whose disc is of hue 30, signed in to Spotify through its app, in a build without Discord's
/// client id.
fn lab_settings() -> Settings {
    Settings {
        pane: Pane::Profile,
        profile: Profile {
            saved: "Bash".into(),
            hue: 30.0,
            source: Source::Color,
            signed_in: vec!["Spotify".into()],
            missing: Vec::new(),
            discord_available: false,
            in_pod: false,
        },
    }
}

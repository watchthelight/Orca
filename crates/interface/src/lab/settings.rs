// <wtl> project: orca | file: crates/interface/src/lab/settings.rs | author: watchthelight </wtl>
//! The laboratory's `settings`, `friends` and `intro` states (lab/Lab.svelte): Settings at its
//! Profile tab, the Friends page with its made-up people, and the first page of the intro.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::marks::Player;
use crate::screens::friends::{self, Friend, Friends, Hosting, Person};
use crate::screens::intro;
use crate::screens::settings::picture::{DiscordChoice, PictureView, Service};
use crate::screens::settings::{self, Pane, Profile, Settings, Source};
use crate::screens::settings_panes::{
    Beyond, Extra, FriendsPane, HelpPane, Info, Month, PlayerPane, PlayerRow, Presence, Preview,
    PrivacyPane, Runtime, SignIn, SkyPane, Update, UpdatesPane, Usage,
};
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
            let mut code = Field::new("");
            settings::settings_with(
                &mut ui,
                &lab_settings(),
                &mut name,
                &mut code,
                &mut lab_beyond(),
            )
        }
        // The tabs after Profile, as the laboratory opens them with a press on the tab.
        "settings-1" | "settings-2" | "settings-3" | "settings-4" | "settings-5" | "settings-6" => {
            let at = (state.as_bytes()[state.len() - 1] - b'0') as usize;
            let mut view = lab_settings();
            view.pane = Pane::ALL[at];
            let mut name = Field::new("Bash");
            name.caret_off();
            let mut code = Field::new("");
            code.caret_off();
            settings::settings_with(&mut ui, &view, &mut name, &mut code, &mut lab_beyond())
        }
        // Help and about as the native program fills it: its renderer row in place of
        // WebView2's, with the card this picture was drawn on. No 2.5.6 picture to match.
        "settings-6-native" => {
            let mut view = lab_settings();
            view.pane = Pane::ALL[6];
            if let Some(info) = view.help.info.as_mut() {
                info.runtime = Runtime::Native(orca_ui::gpu::chosen().map(str::to_owned));
            }
            let mut name = Field::new("Bash");
            name.caret_off();
            let mut code = Field::new("");
            code.caret_off();
            settings::settings_with(&mut ui, &view, &mut name, &mut code, &mut lab_beyond())
        }
        "friends" => friends::friends(&mut ui, &lab_friends(), &mut Field::new("")),
        "intro" | "intro-installed" | "intro-portable" => intro::intro_with(
            &mut ui,
            &intro::Intro::without_picture(),
            &super::installation(state),
        ),
        "intro-2" | "intro-3" | "intro-4" | "intro-5" => {
            let at = (state.as_bytes()[state.len() - 1] - b'0') as usize - 1;
            intro::intro(&mut ui, &intro::Intro { at, ..intro::Intro::without_picture() })
        }
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

/// The people of the laboratory's Friends screen (lab/Lab.svelte, `friendsDesk`): Kai, who
/// hosts a Pod and has listened with this side, a friend with a name too long for the line,
/// one request each way.
pub(super) fn lab_friends() -> Friends {
    let person = |name: &str, hue: f64| Person { name: name.into(), hue, ..Person::default() };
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
                changed: false,
            },
            Friend {
                person: person("A friend with a very long name that does not fit", 30.0),
                online: false,
                hosting: None,
                together: None,
                changed: false,
            },
        ],
        outgoing: vec![person("Sam", 300.0)],
        ..Friends::default()
    }
}

/// Settings as the laboratory opens it (lab/Lab.svelte): Profile, for a listener called Bash
/// whose disc is of hue 30, signed in to Spotify through its app, in a build without Discord's
/// client id.
pub(super) fn lab_settings() -> Settings {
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
        player: lab_players(),
        sky: SkyPane { cover_light: true, ..SkyPane::default() },
        friends: lab_friends_pane(),
        privacy: PrivacyPane {
            usage: Some(Usage { enabled: false }),
            discord_on: false,
            lyrics: None,
            discord_available: Some(false),
            discord_shown: false,
            discord_retrying: false,
            discord_connection_failed: false,
            preview: Preview::Off,
            see_open: false,
        },
        updates: UpdatesPane {
            update: Update::Idle,
            auto_checks: true,
            shortcut: None,
            shortcut_notice: None,
            progress: None,
        },
        help: HelpPane {
            info: Some(Info {
                version: "2.5.6".into(),
                debug: true,
                runtime: Runtime::WebView(None),
                protocol: "orca/pod/1".into(),
                protocol_minor: 0,
            }),
            in_pod: false,
            license_notice: None,
        },
    }
}

/// The picture choices of the laboratory: signed in to Spotify through its app, TIDAL not signed
/// in, the color in use, and a build without Discord's client id.
pub(super) fn lab_picture() -> PictureView {
    PictureView {
        ready: true,
        image: None,
        from: None,
        services: vec![
            Service { name: "Spotify".into(), available: true, signed_in: true },
            Service { name: "TIDAL".into(), available: true, signed_in: false },
        ],
        discord: Some(DiscordChoice { available: false, signed_in: false }),
        ..PictureView::default()
    }
}

/// The picture page's content in the laboratory: the listener and the choices of Settings.
pub(super) fn lab_pictured() -> intro::Pictured {
    intro::Pictured { profile: lab_settings().profile, view: lab_picture() }
}

/// What Settings holds beyond its tabs in the laboratory: only the picture choices.
pub(super) fn lab_beyond() -> Beyond {
    Beyond { picture: lab_picture(), ..Beyond::default() }
}

/// Music player in the laboratory: Spotify and TIDAL connected and Spotify chosen, the other
/// three not running. The services reached through their app open with a button; TIDAL, which
/// has a sign-in, is not signed in.
fn lab_players() -> PlayerPane {
    let row = |player, presence, open| PlayerRow { player, presence, open };
    PlayerPane {
        spotify_queue: false,
        selected: Player::Spotify,
        rows: vec![
            row(Player::Spotify, Presence::Connected, false),
            row(Player::Tidal, Presence::Connected, false),
            row(Player::YoutubeMusic, Presence::NotRunning, true),
            row(Player::Qobuz, Presence::NotRunning, true),
            row(Player::AppleMusic, Presence::NotRunning, true),
            row(Player::SoundCloud, Presence::NotRunning, true),
        ],
        accounts: vec![(Player::Tidal, SignIn::SignedOut)],
        in_pod: false,
    }
}

/// Settings > Friends in the laboratory: the friends of `lab_friends`, this month's Pod time
/// (2 h 30 min), most of it with Kai.
fn lab_friends_pane() -> FriendsPane {
    FriendsPane {
        list: lab_friends(),
        month: Some(Month {
            pod_ms: 9_000_000,
            most: Some(("Kai".into(), 5_400_000)),
            local: false,
        }),
        extra: vec![Extra { last_day: Some("Dec 14, 2026".into()), streak: 4 }, Extra::default()],
    }
}

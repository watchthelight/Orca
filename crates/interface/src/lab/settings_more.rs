// <wtl> project: orca | file: crates/interface/src/lab/settings_more.rs | author: watchthelight </wtl>
//! The laboratory states of what Settings holds beyond its seven tabs: Sky's place, the
//! install's progress, the long texts, the friend settings and a friend's page, the logs dialog
//! with text in it and the picture choices. Each name is also a key of
//! scripts/ab/extra/settings.mjs, which has the steps that bring 2.5.6 to the same view.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use super::settings::{lab_beyond, lab_settings};
use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::longtext::LongText;
use crate::screens::settings::liminal::{LiminalView, Link, SignView};
use crate::screens::settings::picture::DiscordChoice;
use crate::screens::settings::{self, Pane};
use crate::screens::settings_panes::{
    Facts, FriendChoices, FriendPage, FriendSettings, Inner, PageState, Preview, Update,
};
use crate::sky::{painted, sky_at};
use crate::theme::Theme;

/// The license text the laboratory shows: the MIT text, as scripts/notices/build.mjs prints it.
/// scripts/ab/extra/settings.mjs hands the same to 2.5.6.
pub const LICENSE_SAMPLE: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files (the \"Software\"), to deal\nin the Software without restriction, including without limitation the rights\nto use, copy, modify, merge, publish, distribute, sublicense, and/or sell\ncopies of the Software, and to permit persons to whom the Software is\nfurnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all\ncopies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\nIMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\nFITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\nAUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\nLIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\nOUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\nSOFTWARE.";

/// What the next report holds in the laboratory, as the page prints it.
pub const USAGE_SAMPLE: &str = "{\n  \"pods\": [],\n  \"searches\": 2,\n  \"links_pasted\": 0,\n  \"compact_player\": 1,\n  \"crashes\": 0\n}";

/// What the laboratory's log holds, as scripts/ab/extra/settings.mjs hands it to 2.5.6.
pub const LOG_SAMPLE: &str = "12:00:01 INFO orca::shell started\n12:00:02 INFO orca::players looked for the players\n12:00:03 WARN orca::update the check did not answer\n";

/// The dialog of "Send logs" with a few words typed and the log open to read, over Home.
fn logs_state(ui: &mut Ui, elevation: f64, sky: &crate::sky::Sky) -> Node {
    use crate::marks::Player;
    use crate::screens::home::{Home, home};
    use crate::screens::report::{self, Logs, LogsMore};
    use crate::strings::players;
    use crate::textarea::TextArea;

    let h = Home {
        player: Player::Spotify,
        presence: players::CONNECTED,
        version: Some("2.5.6".into()),
        act: None,
        menu: None,
        failure: None,
        said: None,
    };
    let under = home(ui, &h);
    let bar = title_bar(ui, elevation, Vec::new());
    let mut root = window(painted(sky, None), under, Some(bar));
    let mut note = TextArea::new("The queue skipped two songs.");
    note.caret_off();
    let mut reply = Field::new("");
    reply.caret_off();
    let mut long = LongText::new(LOG_SAMPLE);
    let logs = Logs {
        note: note.text.clone(),
        sending: false,
        more: LogsMore {
            open: true,
            preview: Some(("2.5.6".into(), "26200".into(), LOG_SAMPLE.into())),
            failure: None,
            sent: None,
        },
    };
    root.children.push(report::logs_with(ui, &logs, &mut note, &mut reply, &mut long));
    root
}

/// A Liminal profile that is connected and read, with somebody fronting.
fn held_view(follow: bool) -> LiminalView {
    LiminalView {
        connected: Some("geministarlights".into()),
        link: Link::Held,
        system: "A Stellar Constellation".into(),
        members: 4,
        shares_front: true,
        fronting: vec!["Sage".into()],
        follow,
        typed_ok: true,
        typed_any: true,
        sign: SignView::Off,
        ..Default::default()
    }
}

/// The friend settings of the laboratory: friends on, shown online, kept time together.
fn lab_choices() -> FriendChoices {
    FriendChoices { on: true, show_online: true, list_pod: false, share_stats: true, has_id: true }
}

/// A friend's numbers of the laboratory, as the service keeps them for both.
fn lab_facts() -> Facts {
    Facts {
        this_computer: false,
        listened_ms: 12_000_000,
        pods: 7,
        first: Some("Oct 3, 2026".into()),
        loved: 9,
        streak: 4,
        longest: 11,
        shared: true,
        tracks: vec![
            ("Blue hour".into(), "Lune".into(), 1_800_000),
            ("Weightless".into(), "Marconi Union".into(), 1_200_000),
        ],
        artists: vec![("Lune".into(), 2_400_000)],
    }
}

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
    let mut view = lab_settings();
    let mut name = Field::new("Bash");
    name.caret_off();
    let mut code = Field::new("");
    code.caret_off();
    let mut beyond = lab_beyond();
    beyond.sky.lat.caret_off();
    beyond.sky.lon.caret_off();
    beyond.liminal_url.caret_off();
    if state == "logs-text" {
        return Some(logs_state(&mut ui, elevation, &sky));
    }
    match state {
        // Spotify signed in as in the laboratory of 2.5.6, Discord available and not signed in.
        "settings-picture-signed-out" => {
            beyond.picture.discord = Some(DiscordChoice { available: true, signed_in: false });
        }
        // A music account and Discord both signed in, the color in use.
        "settings-picture-discord" => {
            beyond.picture.discord = Some(DiscordChoice { available: true, signed_in: true });
        }
        // Follow the sun on, no place kept: the fields show empty.
        "settings-sky-on" => {
            view.pane = Pane::Sky;
            view.sky.follow_sun = true;
        }
        // A place typed and kept.
        "settings-sky-placed" => {
            view.pane = Pane::Sky;
            view.sky.follow_sun = true;
            beyond.sky.lat = Field::new("40.7128");
            beyond.sky.lon = Field::new("-74.006");
            beyond.sky.lat.caret_off();
            beyond.sky.lon.caret_off();
            view.sky.said = Some("Saved: 40.7128, -74.006.".into());
        }
        // An install under way, a few seconds into the download.
        "settings-updates-installing" => {
            view.pane = Pane::Updates;
            view.updates.update = Update::Installing { version: "2.6.0".into() };
            // The capture of 2.5.6 (Lab wish `install=pending`) is of an install that has been
            // told nothing yet: an empty bar and "Downloading".
            view.updates.progress = None;
        }
        "settings-licenses" => {
            view.pane = Pane::Help;
            beyond.inner = Some(Inner::Licenses);
            beyond.licenses = LongText::new(LICENSE_SAMPLE);
        }
        "settings-privacy-policy" => {
            view.pane = Pane::Privacy;
            beyond.inner = Some(Inner::Privacy);
        }
        "settings-terms" => {
            view.pane = Pane::Privacy;
            beyond.inner = Some(Inner::Terms);
        }
        // What the next report holds, open, with counts in it.
        "settings-usage-open" => {
            view.pane = Pane::Privacy;
            view.privacy.usage = Some(crate::screens::settings_panes::Usage { enabled: true });
            view.privacy.preview = Preview::Counted;
            view.privacy.see_open = true;
            beyond.usage_preview = Some(LongText::new(USAGE_SAMPLE));
        }
        // The row for synced lyrics (decision 0029), on and off.
        "settings-privacy-lyrics" | "settings-privacy-lyrics-off" => {
            view.pane = Pane::Privacy;
            view.privacy.lyrics = Some(state == "settings-privacy-lyrics");
        }
        "settings-friend-settings" => {
            view.pane = Pane::Friends;
            beyond.inner = Some(Inner::FriendSettings);
            beyond.friend_settings =
                FriendSettings { choices: Some(lab_choices()), ..FriendSettings::default() };
        }
        // Liminal, nothing typed: the section as a listener who has no Liminal sees it.
        "settings-liminal-empty" => {}
        // An address typed that is not a profile's.
        "settings-liminal-typed-wrong" => {
            beyond.liminal_url = Field::new("https://example.org/x");
            beyond.liminal.typed_any = true;
        }
        // An address typed that can be read, not yet connected.
        "settings-liminal-typed" => {
            beyond.liminal_url = Field::new("liminaldid.com/public/geministarlights");
            beyond.liminal.typed_any = true;
            beyond.liminal.typed_ok = true;
        }
        // Connected, and nothing read yet.
        "settings-liminal-reading" => {
            beyond.liminal_url = Field::new("geministarlights");
            beyond.liminal.connected = Some("geministarlights".into());
            beyond.liminal.link = Link::Reading;
        }
        // Connected to a system that shares who is fronting, the front not used for the Pod.
        "settings-liminal-held" => {
            beyond.liminal_url = Field::new("geministarlights");
            beyond.liminal = held_view(false);
        }
        // The same, with the fronting member standing for the listener.
        "settings-liminal-following" => {
            beyond.liminal_url = Field::new("geministarlights");
            beyond.liminal = held_view(true);
        }
        // A system that does not share who is fronting.
        "settings-liminal-no-front" => {
            beyond.liminal_url = Field::new("geministarlights");
            beyond.liminal =
                LiminalView { fronting: Vec::new(), shares_front: false, ..held_view(false) };
        }
        // The address names no public profile.
        "settings-liminal-not-public" => {
            beyond.liminal_url = Field::new("nobody-here");
            beyond.liminal.connected = Some("nobody-here".into());
            beyond.liminal.link = Link::NotPublic;
        }
        // Sign-in: the window is not open, is open and waiting, or is signed in.
        "settings-liminal-sign-closed" => {
            beyond.liminal.sign = SignView::Closed;
        }
        "settings-liminal-sign-waiting" => {
            beyond.liminal.sign = SignView::Waiting;
        }
        "settings-liminal-sign-on" => {
            beyond.liminal_url = Field::new("geministarlights");
            beyond.liminal = LiminalView { sign: SignView::On, members: 9, ..held_view(true) };
        }
        "settings-friend-page" => {
            view.pane = Pane::Friends;
            beyond.friend = Some(FriendPage {
                id: "kai".into(),
                name: "Kai".into(),
                hue: 200.0,
                state: PageState::Ready(lab_facts()),
                busy: false,
            });
        }
        _ => return None,
    }
    beyond.liminal_url.caret_off();
    let screen = settings::settings_with(&mut ui, &view, &mut name, &mut code, &mut beyond);
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

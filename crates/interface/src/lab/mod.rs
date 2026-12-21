// <wtl> project: orca | file: crates/interface/src/lab/mod.rs | author: watchthelight </wtl>
//! The design laboratory's states (lab/Lab.svelte): each one built as the window would show
//! it, from the laboratory's own fixtures, for the pictures laid over 2.5.6's. Each area of the
//! interface has a file here; `build` asks them in turn.

pub mod extras;
mod gaps;
mod motion;
mod settings;
mod settings_more;

pub use motion::{Enter, Options};

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

pub mod cofront;
mod library;
mod panels;
mod pod;
mod podrow;
pub mod queue;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::marks::Player;
use crate::pod::PodView;
use crate::screens::home::{Act, Home, Wait, home_with};
use crate::screens::installation::{CopyState, Installation};
use crate::screens::{invite, name, standby};
use crate::sky::{painted, sky_at};
use crate::strings::players;
use crate::theme::Theme;

/// A laboratory fixture of the Pod (apps/desktop/fixtures/pod), read from the repository.
pub fn fixture(name: &str) -> PodView {
    let path =
        format!("{}/../../apps/desktop/fixtures/pod/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    PodView::from_json(&text).unwrap_or_default()
}

/// The whole window in a laboratory state, or `None` for a state no area knows.
pub fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    build_with(frame, fonts, state, elevation, &Options::default())
}

/// The whole window in a laboratory state, with the state of one movement if one is asked
/// for (see [`motion`]).
pub fn build_with<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
    options: &Options,
) -> Option<Node> {
    motion::build(frame, fonts, state, elevation, options)
}

/// The states themselves, without a movement.
fn build_state<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    // Any Pod state as the compact player shows it (`asking&compact=1`): the wishes after the
    // state's name belong to the state, and the Pod's own screen would take them as its own.
    if state.ends_with("&compact=1")
        && let Some(root) = extras::build(frame, fonts, state, elevation)
    {
        return Some(root);
    }
    if let Some(root) = cofront::build(frame, fonts, state, elevation) {
        return Some(root);
    }
    if let Some(root) = pod::build(frame, fonts, state, elevation) {
        return Some(root);
    }
    if let Some(root) = podrow::build(frame, fonts, state, elevation) {
        return Some(root);
    }
    if let Some(root) = first(frame, fonts, state, elevation) {
        return Some(root);
    }
    if let Some(root) = extras::build(frame, fonts, state, elevation) {
        return Some(root);
    }
    if let Some(root) = settings_more::build(frame, fonts, state, elevation) {
        return Some(root);
    }
    if let Some(root) = gaps::build(frame, fonts, state, elevation) {
        return Some(root);
    }
    settings::build(frame, fonts, state, elevation)
}

fn installation(state: &str) -> Installation {
    let copy = if state.ends_with("-installed") {
        CopyState::Installed("2.5.0".into())
    } else if state.ends_with("-portable") {
        CopyState::Portable
    } else {
        CopyState::Hidden
    };
    Installation { copy, ..Installation::default() }
}

/// The screens before a Pod and the Pod's own screens without a queue.
fn first<'a>(frame: &mut Frame<'a>, fonts: &'a Fonts, state: &str, elevation: f64) -> Option<Node> {
    let sky = sky_at(elevation);
    let theme = Theme::of(&sky);
    let mut ui = Ui { fonts, theme, frame };
    let mut bar_actions = Vec::new();
    let screen = match state {
        "home" | "home-tidal" | "home-closed" | "home-failed" | "home-menu" | "home-replaced"
        | "home-installed" | "home-portable" => {
            let mut h = Home {
                player: Player::Spotify,
                presence: players::CONNECTED,
                version: Some("2.5.6".into()),
                act: None,
                menu: None,
                failure: None,
                said: None,
            };
            match state {
                "home-installed" | "home-portable" => {
                    h.version = Some(env!("CARGO_PKG_VERSION").into())
                }
                "home-replaced" => h.said = Some(crate::strings::home::replaced("0.1.0")),
                "home-tidal" => h.player = Player::Tidal,
                "home-closed" => {
                    h.presence = players::NOT_RUNNING;
                    h.act = Some(Act::Open);
                }
                "home-failed" => {
                    h.failure = Some(
                        "Orca can't see Spotify. Open Spotify and try again (no media session)."
                            .into(),
                    );
                }
                "home-menu" => {
                    use Player::*;
                    h.menu = Some(vec![
                        (Spotify, players::CONNECTED),
                        (Tidal, players::CONNECTED),
                        (YoutubeMusic, players::NOT_RUNNING),
                        (Qobuz, players::NOT_RUNNING),
                        (AppleMusic, players::NOT_RUNNING),
                        (SoundCloud, players::NOT_RUNNING),
                    ]);
                    // The reference is taken after the focus was let go: no ring, no wash.
                }
                _ => {}
            }
            home_with(&mut ui, &h, Wait::default(), None, &installation(state))
        }
        "name" | "join" => {
            ui.frame.focused = Some(name::keys::FIELD);
            ui.frame.focus_visible = true;
            let mut field = Field::new("");
            field.caret_off();
            if state == "name" {
                name::name(&mut ui, &mut field)
            } else {
                name::join(
                    &mut ui,
                    &mut field,
                    &name::Join { friends_on: Some(false), ..name::Join::default() },
                )
            }
        }
        pod_state if fixture_of(pod_state).is_some() => {
            let (fixture_name, invite_face) = fixture_of(pod_state).unwrap_or_default();
            let view = fixture(fixture_name);
            if invite_face {
                bar_actions = invite::bar_actions(&mut ui, &view);
                invite::invite(&mut ui, &view, None)
            } else {
                standby::standby(&mut ui, Some(&view), view.role == "guest", None)
            }
        }
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, bar_actions);
    Some(window(painted(&sky, None), screen, Some(bar)))
}

/// The laboratory's Pod states and the fixture each shows (lab/pod.svelte.ts), with whether
/// the host's invitation face is up.
fn fixture_of(state: &str) -> Option<(&'static str, bool)> {
    Some(match state {
        "hosting" => ("host-waiting", true),
        "asking" => ("host-asking", true),
        "connecting" => ("guest-connecting", false),
        "waiting" => ("guest-waiting", false),
        "over-left" => ("over-left", false),
        "over-ended" => ("over-ended", false),
        "over-unreachable" => ("over-unreachable", false),
        _ => return None,
    })
}

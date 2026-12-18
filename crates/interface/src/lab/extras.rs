// <wtl> project: orca | file: crates/interface/src/lab/extras.rs | author: watchthelight </wtl>
//! The laboratory states of the compact player, the two reports and the two pages about the
//! window itself: `playing&compact=1`, `crash`, `logs`, `type` and `support`.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::marks::Player;
use crate::screens::compact::{Art, Feel, Which, compact, luminous};
use crate::screens::home::{Home, home};
use crate::screens::lab_pages::{support_page, type_page};
use crate::screens::report::{self, Crash, Logs};
use crate::sky::{painted, sky_at};
use crate::strings::players;
use crate::theme::Theme;

/// What `crash-typed` holds.
pub const NOTE: &str = "I pressed Next while a Pod was starting and the window went away.\nIt has happened twice today.";
pub const REPLY: &str = "listener@example.com";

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
        "crash" | "logs" | "crash-typed" => {
            let h = Home {
                player: Player::Spotify,
                presence: players::CONNECTED,
                version: Some("2.5.6".into()),
                act: None,
                menu: None,
                failure: None,
                said: None,
            };
            let under = home(&mut ui, &h);
            let bar = title_bar(&mut ui, elevation, Vec::new());
            let mut root = window(painted(&sky, None), under, Some(bar));
            let dialog = if state == "crash" || state == "crash-typed" {
                // 1797184937812 ms, as the page writes a date in the laboratory's language.
                let when = "Dec 13, 2026, 6:02 PM".to_string();
                let crash =
                    Crash { when, with_log: true, sending: false, failure: None, sent: None };
                if state == "crash-typed" {
                    // What the reference types (scripts/ab/extra/screens.mjs): a note of two
                    // lines and an address; the page does not show a ring on either afterwards.
                    let mut note = Field::area(NOTE);
                    let mut reply = Field::new(REPLY);
                    note.caret_off();
                    reply.caret_off();
                    report::crash_with(&mut ui, &crash, &mut note, &mut reply)
                } else {
                    report::crash(&mut ui, &crash)
                }
            } else {
                report::logs(&mut ui, &Logs::default())
            };
            root.children.push(dialog);
            return Some(root);
        }
        other if other.ends_with("&compact=1") => {
            // Any Pod state of the laboratory, in the compact player: the state's own name, as
            // the reference takes it (`asking&compact=1`), or a fixture with wishes
            // (`playing-guest&offer=you&compact=1`).
            let inner = other.strip_suffix("&compact=1").unwrap_or(other);
            let view = match super::podrow::resolve(inner) {
                Some(made) => {
                    let mut view = crate::lab::fixture(made.view);
                    made.apply(&mut view);
                    view
                }
                None => {
                    let name = super::fixture_of(inner).map_or(inner, |(fixture, _)| fixture);
                    let mut view = crate::lab::fixture(name);
                    view.can_host = view.can_host || !view.is_host();
                    view
                }
            };
            let telemetry = std::fs::read_to_string(format!(
                "{}/../../apps/desktop/fixtures/pod/telemetry-host.json",
                env!("CARGO_MANIFEST_DIR")
            ))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(serde_json::Value::Null);
            // The environment is an opaque ground, so the browser draws this text with the
            // color fringes of ClearType: the whole window is one such layer.
            // With a track on the artwork is the light; with none the window stands on the sky
            // and the person asking has the tile (2.5.6's laboratory, `asking`).
            // The artwork is the environment only while the Pod is open (Lab.svelte): at its
            // end the sky is back, and the tile keeps the cover of the track.
            let has_track = view.queue.current.is_some();
            let playing = has_track && view.stage != "over";
            let theme = if playing { luminous(&theme) } else { theme };
            let mut ui = Ui { fonts, theme, frame: ui.frame };
            let art = if playing {
                Art::Lab
            } else {
                let cover = has_track.then(|| {
                    crate::screens::pod::Cover::new(crate::screens::compact::paint_horizon)
                });
                Art::Live { cover, environment: None }
            };
            let faces = [(Which::of(&view), 1.0)];
            let feel = Feel { faces: &faces, notice: None, accepting: false };
            let mut root =
                compact(&mut ui, &painted(&sky, None), &view, &telemetry, false, art, &feel);
            root.item.look.lcd = true;
            return Some(root);
        }
        "type" => type_page(&mut ui),
        "support" => support_page(&mut ui),
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

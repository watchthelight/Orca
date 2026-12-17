// <wtl> project: orca | file: crates/interface/src/lab/extras.rs | author: watchthelight </wtl>
//! The laboratory states of the compact player, the two reports and the two pages about the
//! window itself: `playing&compact=1`, `crash`, `logs`, `type` and `support`.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::marks::Player;
use crate::screens::compact::{Art, compact, luminous};
use crate::screens::home::{Home, home};
use crate::screens::lab_pages::{support_page, type_page};
use crate::screens::report::{self, Crash, Logs};
use crate::sky::{painted, sky_at};
use crate::strings::players;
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
        "crash" | "logs" => {
            let h = Home {
                player: Player::Spotify,
                presence: players::CONNECTED,
                version: Some("2.5.6".into()),
                act: None,
                menu: None,
                failure: None,
            };
            let under = home(&mut ui, &h);
            let bar = title_bar(&mut ui, elevation, Vec::new());
            let mut root = window(painted(&sky, None), under, Some(bar));
            let dialog = if state == "crash" {
                // 1797184937812 ms, as the page writes a date in the laboratory's language.
                let when = "Dec 13, 2026, 6:02 PM".to_string();
                report::crash(&mut ui, &Crash { when, with_log: true, sending: false })
            } else {
                report::logs(&mut ui, &Logs::default())
            };
            root.children.push(dialog);
            return Some(root);
        }
        "playing&compact=1" => {
            let view = crate::lab::fixture("playing");
            let telemetry = std::fs::read_to_string(format!(
                "{}/../../apps/desktop/fixtures/pod/telemetry-host.json",
                env!("CARGO_MANIFEST_DIR")
            ))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(serde_json::Value::Null);
            // The environment is an opaque ground, so the browser draws this text with the
            // color fringes of ClearType: the whole window is one such layer.
            let mut ui = Ui { fonts, theme: luminous(&theme), frame: ui.frame };
            let mut root =
                compact(&mut ui, &painted(&sky, None), &view, &telemetry, false, Art::Lab);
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

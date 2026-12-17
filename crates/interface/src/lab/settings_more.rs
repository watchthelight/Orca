// <wtl> project: orca | file: crates/interface/src/lab/settings_more.rs | author: watchthelight </wtl>
//! The laboratory states of what Settings holds beyond its seven tabs: Sky's place, the
//! install's progress, the long texts, the friend settings and a friend's page, the logs dialog
//! with text in it and the picture choices. Each name is also a key of
//! scripts/ab/extra/settings.mjs, which has the steps that bring 2.5.6 to the same view.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use super::settings::lab_settings;
use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::screens::settings::{self, Pane};
use crate::screens::settings_panes::{Progress, SkyFields, Update};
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
    let mut view = lab_settings();
    let mut name = Field::new("Bash");
    name.caret_off();
    let mut code = Field::new("");
    code.caret_off();
    let mut place = SkyFields::default();
    place.lat.caret_off();
    place.lon.caret_off();
    let screen = match state {
        // Follow the sun on, no place kept: the fields show empty.
        "settings-sky-on" => {
            view.pane = Pane::Sky;
            view.sky.follow_sun = true;
            settings::settings_with(&mut ui, &view, &mut name, &mut code, &mut place)
        }
        // A place typed and kept.
        "settings-sky-placed" => {
            view.pane = Pane::Sky;
            view.sky.follow_sun = true;
            place.lat = Field::new("40.7128");
            place.lon = Field::new("-74.006");
            place.lat.caret_off();
            place.lon.caret_off();
            view.sky.said = Some("Saved: 40.7128, -74.006.".into());
            settings::settings_with(&mut ui, &view, &mut name, &mut code, &mut place)
        }
        // An install under way, a few seconds into the download.
        "settings-updates-installing" => {
            view.pane = Pane::Updates;
            view.updates.update = Update::Installing { version: "2.6.0".into() };
            view.updates.progress = Some(Progress {
                step: "downloading".into(),
                received: 3_355_443,
                total: Some(8_388_608),
            });
            settings::settings_with(&mut ui, &view, &mut name, &mut code, &mut place)
        }
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

// <wtl> project: orca | file: crates/interface/src/lab/settings.rs | author: watchthelight </wtl>
//! The laboratory's `settings`, `friends` and `intro` states (lab/Lab.svelte): Settings at its
//! Profile tab, the Friends page with its made-up people, and the first page of the intro.

use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar, window};
use crate::controls::Ui;
use crate::screens::intro;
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
        "intro" => intro::intro(&mut ui, &intro::Intro::first()),
        _ => return None,
    };
    let bar = title_bar(&mut ui, elevation, Vec::new());
    Some(window(painted(&sky, None), screen, Some(bar)))
}

// <wtl> project: orca | file: crates/interface/src/lab/panels.rs | author: watchthelight </wtl>
//! The laboratory's states with a panel over the queue (lab/pod.svelte.ts, lab/Lab.svelte):
//! `add` and `sync` over the playing fixture, `sync-guest` over the guest's, and
//! `playing&panel=chat`. Each is the open Pod with the panel as 2.5.6 shows it in the
//! laboratory: the search field has the focus and is empty, the settings are the engine's
//! balanced preset, and the chat holds the three lines the laboratory writes.

use orca_ui::tree::Node;

use super::pod::read;
use crate::controls::Ui;
use crate::field::Field;
use crate::pod::PodView;
use crate::screens::pod::add::{self, Add, Tab};
use crate::screens::pod::panel::room;
use crate::screens::pod::standing::Telemetry;
use crate::screens::pod::sync::{self, Presets};
use crate::screens::pod::{BAR, Panel, chat};

/// The panel a state opens, if it opens one.
pub fn wanted(state: &str) -> Option<Panel> {
    match state {
        "add" => Some(Panel::Add),
        "sync" | "sync-guest" => Some(Panel::Sync),
        "playing&panel=chat" => Some(Panel::Chat),
        _ => None,
    }
}

/// The fixture and the measurements of a panel state.
pub fn files(state: &str) -> Option<(&'static str, &'static str)> {
    Some(match state {
        "add" | "sync" | "playing&panel=chat" => ("playing", "telemetry-host"),
        "sync-guest" => ("playing-guest", "telemetry-guest"),
        _ => return None,
    })
}

/// The panel, built.
pub fn panel(ui: &mut Ui, view: &PodView, telemetry: Option<&Telemetry>, which: Panel) -> Node {
    let (width, _) = room(ui, BAR);
    match which {
        Panel::Add => {
            ui.frame.focused = Some(add::keys::FIELD);
            ui.frame.focus_visible = true;
            let (mut search, mut note) = (Field::new(""), Field::new(""));
            search.caret_on();
            add::add(
                ui,
                Add {
                    tab: Tab::Search,
                    search: &mut search,
                    note: &mut note,
                    library: false,
                    room: width,
                },
            )
        }
        Panel::Sync => {
            let presets = Presets::from_json(&read("presets")).ok();
            sync::sync(ui, view, telemetry, presets.as_ref())
        }
        _ => {
            ui.frame.focused = Some(chat::keys::FIELD);
            ui.frame.focus_visible = true;
            let mut typed = Field::new("");
            typed.caret_on();
            chat::chat(ui, view, &mut typed, width)
        }
    }
}

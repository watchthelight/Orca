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
use crate::screens::pod::{BAR, Panel, chat, phone};

/// The panel a state opens, if it opens one.
pub fn wanted(state: &str) -> Option<Panel> {
    match state {
        "add" | "add-results" => Some(Panel::Add),
        "sync" | "sync-guest" => Some(Panel::Sync),
        "playing&panel=chat" => Some(Panel::Chat),
        "phone" | "phone-on" | "phone-starting" | "phone-failed" => Some(Panel::Control),
        _ => None,
    }
}

/// The fixture and the measurements of a panel state.
pub fn files(state: &str) -> Option<(&'static str, &'static str)> {
    Some(match state {
        "add" | "add-results" | "sync" | "playing&panel=chat" | "phone" | "phone-on"
        | "phone-starting" | "phone-failed" => ("playing", "telemetry-host"),
        "sync-guest" => ("playing-guest", "telemetry-guest"),
        _ => return None,
    })
}

/// The address the phone panel's code is made from in the laboratory: a made-up one on a home
/// network, with a token of 32 hex digits. `scripts/ab/extra/phone.mjs` gives 2.5.6's page the
/// same, so the two codes are the same picture.
pub const PHONE_URL: &str = "http://192.168.1.20:41234/#a1b2c3d4e5f60718293a4b5c6d7e8f90"; // scan:allow a made-up address

/// The face of the phone panel in a state.
fn phone_face(state: &str) -> phone::Face {
    match state {
        "phone-on" => phone::Face::Open { url: PHONE_URL.into() },
        "phone-starting" => phone::Face::Choose { busy: true, error: None },
        "phone-failed" => phone::Face::Choose {
            busy: false,
            error: Some(phone::failed("The network is not there.")),
        },
        _ => phone::Face::Choose { busy: false, error: None },
    }
}

/// The panel, built. `state` is the laboratory's: `add-results` fills the list of the add panel
/// (a state 2.5.6's laboratory does not have), and the phone states pick the phone panel's face.
pub fn panel(
    ui: &mut Ui,
    view: &PodView,
    telemetry: Option<&Telemetry>,
    which: Panel,
    state: &str,
) -> Node {
    let results = state == "add-results";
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
                    rows: if results { sample_rows() } else { Vec::new() },
                    stale: false,
                    status: None,
                    hint: None,
                },
            )
        }
        Panel::Sync => {
            let presets = Presets::from_json(&read("presets")).ok();
            sync::sync(ui, view, telemetry, presets.as_ref())
        }
        Panel::Control => phone::phone(ui, &[(phone_face(state), 1.0)], width),
        _ => {
            ui.frame.focused = Some(chat::keys::FIELD);
            ui.frame.focus_visible = true;
            let mut typed = Field::new("");
            typed.caret_on();
            chat::chat(ui, view, &mut typed, width)
        }
    }
}

/// Four results as a search for "blue" might leave them: one already added.
fn sample_rows() -> Vec<add::Row> {
    let row = |title: &str, by: &str, time: &str, done| add::Row {
        title: title.into(),
        by: by.into(),
        time: time.into(),
        cover: None,
        done,
        off: false,
    };
    vec![
        row("Blue Hour", "The Marlowes", "3:42", add::Done::Added),
        row("Blue in Green", "Miles Davis", "5:37", add::Done::Nothing),
        row("Blue Monday", "New Order, Hot Chip", "7:29", add::Done::Nothing),
        row("Bluebird", "Paul McCartney, Wings", "3:22", add::Done::Adding),
    ]
}

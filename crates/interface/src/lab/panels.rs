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
use crate::screens::pod::found::Part;
use crate::screens::pod::panel::room;
use crate::screens::pod::standing::Telemetry;
use crate::screens::pod::sync::{self, Presets};
use crate::screens::pod::{BAR, Panel, chat, phone};
use crate::selectable::Selectable;

/// The panel a state opens, if it opens one.
pub fn wanted(state: &str) -> Option<Panel> {
    match state {
        "add" | "add-results" => Some(Panel::Add),
        state if super::library::wanted(state) => Some(Panel::Add),
        "discord-sync" => Some(Panel::Voice),
        "sync" | "sync-guest" => Some(Panel::Sync),
        "playing&panel=chat" | "chat-kept" | "chat-faces" => Some(Panel::Chat),
        "lyrics-none" => None,
        state if lyrics_state(state) => Some(Panel::Lyrics),
        state if super::cofront::is_chat(state) => Some(Panel::Chat),
        "phone" | "phone-on" | "phone-starting" | "phone-failed" => Some(Panel::Control),
        _ => None,
    }
}

/// The fixture and the measurements of a panel state.
pub fn files(state: &str) -> Option<(&'static str, &'static str)> {
    Some(match state {
        "discord-sync" | "add" | "add-results" | "sync" | "playing&panel=chat" | "chat-kept"
        | "chat-faces" | "phone" | "phone-on" | "phone-starting" | "phone-failed" => {
            ("playing", "telemetry-host")
        }
        state if super::library::wanted(state) => ("playing", "telemetry-host"),
        state if lyrics_state(state) => ("playing", "telemetry-host"),
        state if super::cofront::is_chat(state) => ("playing", "telemetry-host"),
        "sync-guest" => ("playing-guest", "telemetry-guest"),
        _ => return None,
    })
}

/// The laboratory's states of the lyrics panel (decision 0029): lines with one lit, the wait,
/// nothing found, and the switch off. 2.5.6 has none, so they are not laid over anything.
pub fn lyrics_state(state: &str) -> bool {
    matches!(state, "lyrics-on" | "lyrics-loading" | "lyrics-none" | "lyrics-off")
}

/// The lyrics panel of a state: the fixture's rhyme at 33 seconds, when its seventh line is
/// the one sung, settled (the line changed long ago).
fn lyrics_panel(ui: &mut Ui, state: &str) -> Node {
    use crate::screens::pod::lyrics::{Lyrics, Plan, Show, fixture, lyrics, width};
    let plan = Plan::new(ui, &fixture::lines(), width(ui));
    let show = match state {
        "lyrics-on" => Show::Found(&plan),
        "lyrics-loading" => Show::Loading { waited: true },
        "lyrics-none" => Show::NotFound,
        _ => Show::Off,
    };
    let panel = Lyrics {
        show,
        position_ms: 33_000,
        previous: None,
        since_ms: 10_000,
        reduced_motion: false,
    };
    lyrics(ui, &panel)
}

/// The line the Pod refused in `chat-kept`, and the one the reference types
/// (scripts/ab/extra/screens.mjs).
pub const KEPT: &str = "see you at the next one";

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
/// (a state 2.5.6's laboratory does not have), `chat-kept` puts a line the Pod refused in the
/// field, and the phone states pick the phone panel's face.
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
        Panel::Add if super::library::wanted(state) => super::library::panel(ui, view, state),
        Panel::Add => {
            // The reference lets go of the focus before the picture is taken (reference.mjs):
            // the field stands empty with no ring and no caret.
            let (mut search, mut note) = (Field::new(""), Field::new(""));
            add::add(
                ui,
                Add {
                    tab: Tab::Search,
                    search: &mut search,
                    note: &mut note,
                    library: false,
                    notes: view.reactions,
                    room: width,
                    opened: None,
                    said: None,
                    body: std::rc::Rc::new(if results {
                        vec![Part::Tracks { rows: sample_rows().into(), dim: false }]
                    } else {
                        Vec::new()
                    }),
                    leaving: None,
                    arriving: 1.0,
                    hint: None,
                    chip: None,
                    results: 0,
                },
            )
        }
        Panel::Sync => {
            let presets = Presets::from_json(&read("presets")).ok();
            sync::sync(ui, view, telemetry, presets.as_ref())
        }
        Panel::Voice => {
            use crate::screens::pod::voice;
            use std::time::{Duration, Instant};
            let mut data = voice::Timeline::default();
            let start = Instant::now();
            let mut sample = view.clone();
            for (i, ms) in [31, 38, 34, 28, 32, 35, 38, 52, 49, 41, 39, 40, 43, 36, 52, 45, 47]
                .into_iter()
                .enumerate()
            {
                let at = start + Duration::from_secs(i as u64 * 3);
                sample.voice_delay_ms = match i {
                    0..=2 => 0,
                    3..=7 => 120,
                    8..=12 => 155,
                    _ => view.voice_delay_ms,
                };
                data.delay(at, &sample);
                let buffer = [68, 70, 65, 63, 66, 70, 81, 85, 76, 72, 73, 70, 68, 65, 64, 65, 62];
                data.network(at, Some(ms), Some(buffer[i]));
            }
            voice::menu(ui, view, &data, start + Duration::from_secs(48), "", false)
        }
        Panel::Control => {
            phone::phone(ui, &[(phone_face(state), 1.0)], width, &mut Selectable::default())
        }
        Panel::Lyrics => lyrics_panel(ui, state),
        _ => {
            let kept = state == "chat-kept";
            // The reference presses Send with a script and lets go of the focus afterwards.
            if !kept {
                ui.frame.focused = Some(chat::keys::FIELD);
                ui.frame.focus_visible = true;
            }
            let mut typed = Field::new(if kept { KEPT } else { "" });
            typed.caret_on();
            let said = chat::Said { sending: false, failed: kept };
            chat::chat_said(ui, view, &mut typed, width, said)
        }
    }
}

/// Four results as a search for "blue" might leave them: one already added.
fn sample_rows() -> Vec<add::Row> {
    let row =
        |title: &str, by: &str, time: &str, done| add::Row::plain(title, by, time, None, done);
    vec![
        row("Blue Hour", "The Marlowes", "3:42", add::Done::Added),
        row("Blue in Green", "Miles Davis", "5:37", add::Done::Nothing),
        row("Blue Monday", "New Order, Hot Chip", "7:29", add::Done::Nothing),
        row("Bluebird", "Paul McCartney, Wings", "3:22", add::Done::Adding),
    ]
}

// <wtl> project: orca | file: crates/interface/examples/window.rs | author: watchthelight </wtl>
//! Opens the Rust interface in a window of its own, with the simulated state of the design
//! laboratory: `cargo run -p orca-interface --example window -- [--sky 30] [--at x,y]`.
//! Nothing in it reaches the engine yet.

use std::process::ExitCode;

use orca_interface::chrome::{keys as bar, title_bar, window};
use orca_interface::controls::Ui;
use orca_interface::marks::Player;
use orca_interface::screens::home::{Home, home};
use orca_interface::sky::{painted, sky_at};
use orca_interface::strings::players;
use orca_interface::theme::Theme;
use orca_ui::tree::Node;
use orca_ui::window::{App, Command, Event, Frame, Options, run};

struct Lab {
    elevation: f64,
    home: Home,
}

impl App for Lab {
    fn view(&mut self, frame: &mut Frame) -> Node {
        let sky = sky_at(self.elevation);
        let theme = Theme::of(&sky);
        let fonts = frame.fonts;
        let mut ui = Ui { fonts, theme, frame };
        let screen = home(&mut ui, &self.home);
        let bar = title_bar(&mut ui, self.elevation, Vec::new());
        window(painted(&sky, None), screen, Some(bar))
    }

    fn event(&mut self, event: Event, frame: &mut Frame) {
        match event {
            Event::Activate(bar::MINIMIZE) => frame.command(Command::Minimize),
            Event::Activate(bar::MAXIMIZE) => frame.command(Command::ToggleMaximize),
            Event::Activate(bar::CLOSE) | Event::CloseRequested => frame.command(Command::Close),
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        arguments.iter().position(|a| a == flag).and_then(|at| arguments.get(at + 1)).cloned()
    };
    let elevation = value("--sky").and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let at = value("--at").and_then(|v| {
        v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
    });
    let lab = Lab {
        elevation,
        home: Home {
            player: Player::Spotify,
            presence: players::CONNECTED,
            version: Some("2.5.6".into()),
            act: None,
            menu: None,
            failure: None,
            said: None,
        },
    };
    match run(Options { at, ..Options::default() }, lab, |_| {}) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

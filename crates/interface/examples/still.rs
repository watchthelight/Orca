// <wtl> project: orca | file: crates/interface/examples/still.rs | author: watchthelight </wtl>
//! Draws one screen of the Rust interface into a picture, off screen, to lay over the picture
//! 2.5.6 draws of the same state (scripts/ab/compare.py).
//!
//!   cargo run -p orca-interface --example still -- <state> <out.png> [--sky 30] [--scale 1]
//!     [--size 1100x740] [--cpu] [--samples 4]
//!     [--inactive]
//!
//! States so far: home.

use std::process::ExitCode;

use orca_interface::chrome::{title_bar, window};
use orca_interface::controls::Ui;
use orca_interface::field::Field;
use orca_interface::marks::Player;
use orca_interface::pod::PodView;
use orca_interface::screens::home::{Act, Home, home};
use orca_interface::screens::{invite, name};
use orca_interface::sky::{painted, sky_at};
use orca_interface::strings::players;
use orca_interface::theme::Theme;
use orca_ui::anim::Tweens;
use orca_ui::gpu::Card;
use orca_ui::sk;
use orca_ui::text::{Fonts, surface_props};
use orca_ui::tree::Tree;
use orca_ui::window::Frame;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        arguments.iter().position(|a| a == flag).and_then(|at| arguments.get(at + 1)).cloned()
    };
    let (Some(state), Some(out)) = (arguments.first(), arguments.get(1)) else {
        eprintln!("still <state> <out.png> [--sky 30] [--scale 1] [--size 1100x740]");
        return ExitCode::FAILURE;
    };
    let elevation: f64 = value("--sky").and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let scale: f32 = value("--scale").and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let (width, height) = value("--size")
        .and_then(|v| {
            v.split_once('x')
                .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
        })
        .unwrap_or((1100.0, 740.0));
    let fonts = match Fonts::new() {
        Ok(fonts) => fonts,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let sky = sky_at(elevation);
    let theme = Theme::of(&sky);
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (width, height), scale, &mut commands);
    frame.active = !arguments.iter().any(|a| a == "--inactive");
    let mut ui = Ui { fonts: &fonts, theme, frame: &mut frame };
    let mut bar_actions = Vec::new();
    let screen = match state.as_str() {
        "home" | "home-tidal" | "home-closed" | "home-failed" | "home-menu" => {
            let mut h = Home {
                player: Player::Spotify,
                presence: players::CONNECTED,
                version: Some("2.5.6".into()),
                act: None,
                menu: None,
                failure: None,
            };
            match state.as_str() {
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
                    ]);
                    ui.frame.focused =
                        Some(orca_ui::anim::sub(orca_interface::screens::home::keys::MENU, 0));
                    ui.frame.focus_visible = true;
                }
                _ => {}
            }
            home(&mut ui, &h)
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
        "hosting" | "asking" => {
            let fixture = if state == "hosting" {
                include_str!("../../../apps/desktop/fixtures/pod/host-waiting.json")
            } else {
                include_str!("../../../apps/desktop/fixtures/pod/host-asking.json")
            };
            let view = PodView::from_json(fixture).unwrap_or_default();
            bar_actions = invite::bar_actions(&mut ui, &view);
            invite::invite(&mut ui, &view, None)
        }
        other => {
            eprintln!("no state {other}");
            return ExitCode::FAILURE;
        }
    };
    let bar = title_bar(&mut ui, elevation, bar_actions);
    let root = window(painted(&sky, None), screen, Some(bar));
    let mut tree = match Tree::new(root) {
        Ok(tree) => tree,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = tree.layout(&fonts, width, height) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    let (w, h) = ((width * scale).round() as i32, (height * scale).round() as i32);
    let draw = |canvas: &sk::Canvas| {
        canvas.scale((scale, scale));
        tree.paint(canvas)
    };
    // The card draws by default, as in the window and in WebView2; `--cpu` draws with the
    // processor instead, to see what the card changes.
    let pixels = if arguments.iter().any(|a| a == "--cpu") {
        let info = sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
        let Some(mut surface) = sk::surfaces::raster(&info, None, Some(&surface_props())) else {
            eprintln!("no surface");
            return ExitCode::FAILURE;
        };
        if let Err(error) = draw(surface.canvas()) {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        surface.read_pixels(&info, &mut pixels, (w * 4) as usize, (0, 0));
        pixels
    } else {
        let mut card = match Card::new() {
            Ok(card) => card,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        };
        eprintln!("card: {}", card.name);
        let mut failed = None;
        let samples = value("--samples").and_then(|v| v.parse().ok()).unwrap_or(4);
        match card.picture(w, h, samples, |canvas| failed = draw(canvas).err()) {
            Ok(pixels) if failed.is_none() => pixels,
            Ok(_) => {
                eprintln!("{failed:?}");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
    };
    let image = sk::images::raster_from_data(
        &sk::ImageInfo::new((w, h), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None),
        sk::Data::new_copy(&pixels),
        (w * 4) as usize,
    );
    #[allow(deprecated)]
    let Some(data) = image.and_then(|image| image.encode_to_data(sk::EncodedImageFormat::PNG))
    else {
        eprintln!("the picture could not be encoded");
        return ExitCode::FAILURE;
    };
    if let Err(error) = std::fs::write(out, data.as_bytes()) {
        eprintln!("{out}: {error}");
        return ExitCode::FAILURE;
    }
    for name in
        ["identity", "sundial", "player-pick", "create", "join", "settings", "friends", "foot"]
    {
        if let Some(rect) = tree.find(name) {
            println!(
                "{name:12} {:8.3} {:8.3} {:8.3} {:8.3}",
                rect.left,
                rect.top,
                rect.width(),
                rect.height()
            );
        }
    }
    ExitCode::SUCCESS
}

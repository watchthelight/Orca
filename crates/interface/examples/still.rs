// <wtl> project: orca | file: crates/interface/examples/still.rs | author: watchthelight </wtl>
//! Draws one screen of the Rust interface into a picture, off screen, to lay over the picture
//! 2.5.6 draws of the same state (scripts/ab/compare.py).
//!
//!   cargo run -p orca-interface --example still -- <state> <out.png> [--sky 30] [--scale 1]
//!     [--size 1100x740] [--cpu] [--samples 4]
//!     [--inactive] [--enter <movement> [--from <state>] --at <ms>]
//!
//! `--enter` draws the state as it stands `--at` milliseconds into a movement that arrives at
//! it (see crates/interface/src/lab/motion.rs for the movements): `--enter screen --from home
//! --at 75`, `--enter dial --at 100`.
//!
//! The states are the design laboratory's (crates/interface/src/lab).

use std::process::ExitCode;

use orca_interface::lab;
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
    let mut tweens = Tweens::default();
    let mut commands = Vec::new();
    let mut frame = Frame::still(&fonts, &mut tweens, (width, height), scale, &mut commands);
    frame.active = !arguments.iter().any(|a| a == "--inactive");
    let options = lab::Options {
        enter: value("--enter").map(|what| lab::Enter {
            what,
            from: value("--from"),
            at_ms: value("--at").and_then(|v| v.parse().ok()).unwrap_or(0.0),
        }),
    };
    // The card is chosen before the screen is built, because a screen may name it (Help and
    // about's renderer row in the native program).
    let cpu = arguments.iter().any(|a| a == "--cpu");
    let card = if cpu {
        None
    } else {
        match Card::new() {
            Ok(card) => Some(card),
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
    };
    let Some(root) = lab::build_with(&mut frame, &fonts, state, elevation, &options) else {
        eprintln!("no state {state}");
        return ExitCode::FAILURE;
    };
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
    let pixels = if cpu {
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
        let Some(mut card) = card else {
            return ExitCode::FAILURE;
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
    for name in [
        "identity",
        "sundial",
        "player-pick",
        "create",
        "join",
        "settings",
        "settings-pane",
        "settings-column",
        "friends",
        "foot",
    ] {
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

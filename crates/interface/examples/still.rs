// <wtl> project: orca | file: crates/interface/examples/still.rs | author: watchthelight </wtl>
//! Draws one screen of the Rust interface into a picture, off screen, to lay over the picture
//! 2.5.6 draws of the same state (scripts/ab/compare.py).
//!
//!   cargo run -p orca-interface --example still -- <state> <out.png> [--sky 30] [--scale 1]
//!     [--size 1100x740] [--cpu] [--samples 4] [--bench 50]
//!     [--inactive] [--enter <movement> [--from <state>] --at <ms>]
//!
//! `--night <minutes>` holds the sun at a time of day on the even day (as the dial's hand does
//! in 2.5.6) and draws the night sky behind the window: the Milky Way and the stars at that
//! instant on 2026-12-16 over 40 N, 0 E (what scripts/ab/reference.mjs `--night` fixes in the
//! page). It takes the sun's height from the time, so `--sky` is not used. `--stars-seeded`
//! draws the seeded stars of before instead, `--sky-dir <folder>` says where the finer maps
//! are (the default is 2.5.6's own folder, `ORCA_DEV_SKY_DIR` first), `--when <unix seconds>`
//! and `--place <lat>,<lon>` set another instant and place for the sky.
//!
//! `--utc-offset <minutes>` with it sets the zone's clock the time of day is read by.
//!
//! `--live <unix seconds>` draws the live sky for that instant over `--place <lat>,<lon>` (the
//! sun's height from the place and time, the gradient turned by the time of day in UTC), as the
//! page draws it once Use my location was pressed under a fixed clock (scripts/ab/reference.mjs
//! `clock` of an entry of EXTRA); `--when` is not needed with it.
//!
//! `--enter` draws the state as it stands `--at` milliseconds into a movement that arrives at
//! it (see crates/interface/src/lab/motion.rs for the movements): `--enter screen --from home
//! --at 75`, `--enter dial --at 100`.
//!
//! The states are the design laboratory's (crates/interface/src/lab).

use std::process::ExitCode;

use orca_interface::lab;
use orca_interface::nightsky;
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
    let mut elevation: f64 = value("--sky").and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let mut held: Option<f64> = value("--night").and_then(|v| v.parse().ok());
    if let Some(minutes) = held {
        elevation = orca_interface::dial::even_day().elevation_at(minutes);
    }
    let live: Option<f64> = value("--live").and_then(|v| v.parse().ok());
    if let Some(unix) = live {
        let (lat, lon) = value("--place")
            .and_then(|v| {
                let (lat, lon) = v.split_once(',')?;
                Some((lat.parse().ok()?, lon.parse().ok()?))
            })
            .unwrap_or(nightsky::REFERENCE_PLACE);
        elevation = orca_interface::sun::sun_position((unix * 1000.0) as i64, lat, lon).elevation;
        // The time of day is the clock's of the zone the listener is in: `--utc-offset <minutes>`
        // (Berlin in December 60, New York -300); the sun's place in the sky is the instant's.
        let offset: f64 = value("--utc-offset").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        held = Some((unix / 60.0 + offset).rem_euclid(1_440.0));
    }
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
    if let Some(minutes) = held {
        let sky = orca_interface::sky::sky_at(elevation);
        let stars = orca_interface::sky::painted(&sky, None).stars;
        let unix = value("--when")
            .and_then(|v| v.parse().ok())
            .or(live)
            .unwrap_or(nightsky::REFERENCE_DAY + minutes * 60.0);
        let place = value("--place")
            .and_then(|v| {
                let (lat, lon) = v.split_once(',')?;
                Some((lat.parse().ok()?, lon.parse().ok()?))
            })
            .unwrap_or(nightsky::REFERENCE_PLACE);
        let dir =
            value("--sky-dir").map(std::path::PathBuf::from).or_else(nightsky::default_sky_dir);
        let seeded = || nightsky::Night::seeded(stars, orca_interface::theme::Theme::of(&sky).fg);
        let mut night = if arguments.iter().any(|a| a == "--stars-seeded") {
            seeded()
        } else {
            match nightsky::shared_maps(dir.clone()) {
                Ok(maps) => nightsky::Night::at(maps, unix, place, stars, elevation),
                Err(error) => {
                    eprintln!("night sky: {error}; the seeded stars stand in");
                    seeded()
                }
            }
        };
        night.angle =
            Some(orca_interface::sky::gradient_angle(orca_interface::dial::angle_of(minutes)));
        eprintln!(
            "night sky: sun at {elevation:.3} deg, finer maps in {}",
            nightsky::describe_dir(dir.as_deref())
        );
        nightsky::set_current(Some(night));
    }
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
    // A state that stands scrolled (a long queue) is put where it asks, kept inside the list.
    let held = frame.held_scrolls().to_vec();
    tree.scroll_to(|key, max| {
        held.iter().find(|(held, _)| *held == key).map_or(0.0, |(_, at)| at.clamp(0.0, max))
    });
    let (w, h) = ((width * scale).round() as i32, (height * scale).round() as i32);
    let samples = value("--samples")
        .or_else(|| std::env::var("ORCA_STILL_SAMPLES").ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    tree.set_samples(samples);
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
        // `--bench <n>` times n more pictures of the state and prints the median and the
        // fastest, in milliseconds: the cost of drawing it once, readback included.
        if let Some(runs) = value("--bench").and_then(|v| v.parse::<usize>().ok()) {
            let mut times = Vec::new();
            for _ in 0..runs {
                let began = std::time::Instant::now();
                let _ = card.picture(w, h, samples, |canvas| {
                    let _ = draw(canvas);
                });
                times.push(began.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            if let Some(median) = times.get(times.len() / 2) {
                eprintln!("bench: median {median:.3} ms, fastest {:.3} ms of {runs}", times[0]);
            }
        }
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

// <wtl> project: orca | file: crates/interface/examples/dial_frames.rs | author: watchthelight </wtl>
//! Off-screen dial cost including layout, GPU submission and pixel readback.
//! Run with and without --prepare in separate processes. --dark uses a dark sky.
//! --hz=120 selects the simulated refresh rate. --stars measures a first
//! turn into night after the dial opens. --dismiss measures closing over
//! the night sky. Use --prepare --dismiss --hz=360 to sample the first
//! close in small steps. Report frames over the 60 Hz budget. No live player.
//! This measures work per frame, not display latency or compositor pacing.

use orca_interface::{
    controls::Ui,
    dial::even_day,
    lab, nightsky,
    sky::sky_at,
    sundial::{night_dismissal, night_rehearsal, rehearsal},
    theme::Theme,
};
use orca_ui::{anim::Tweens, gpu::Card, text::Fonts, tree::Tree, window::Frame};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let prepare = std::env::args().any(|arg| arg == "--prepare");
    let stars = std::env::args().any(|arg| arg == "--stars");
    let dismiss = std::env::args().any(|arg| arg == "--dismiss");
    if stars && dismiss {
        return Err("choose either --stars or --dismiss".into());
    }
    let elevation = if std::env::args().any(|arg| arg == "--dark") { -20.0 } else { 30.0 };
    let hz =
        std::env::args().find_map(|s| s.strip_prefix("--hz=")?.parse::<u32>().ok()).unwrap_or(120);
    assert!((30..=360).contains(&hz));
    let fonts = Fonts::new().map_err(|e| e.to_string())?;
    let mut card = Card::new()?;
    let mut tweens = Tweens::default();
    println!("{} elevation={elevation} prepare={prepare} hz={hz}", card.name);
    let mut paint = |node| -> Result<(), Box<dyn std::error::Error>> {
        let mut tree = Tree::new(node)?;
        tree.layout(&fonts, 1100.0, 740.0)?;
        let mut result = Ok(());
        let _pixels = card.picture(1100, 740, 4, |canvas| result = tree.paint(canvas))?;
        result?;
        Ok(())
    };
    let mut draw = |state: &str, ms: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let start = Instant::now();
        tweens.frame(start);
        let mut commands = vec![];
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        if state == "sky" {
            nightsky::prepare(1100.0, 740.0);
            if prepare {
                let mut ui =
                    Ui { fonts: &fonts, frame: &mut frame, theme: Theme::of(&sky_at(elevation)) };
                for node in night_rehearsal(&mut ui, even_day()) {
                    paint(node)?;
                }
                if dismiss {
                    for node in night_dismissal(&mut ui, even_day()) {
                        paint(node)?;
                    }
                }
            }
        } else if state == "prepare" {
            let mut ui =
                Ui { fonts: &fonts, frame: &mut frame, theme: Theme::of(&sky_at(elevation)) };
            for node in rehearsal(&mut ui, even_day(), elevation) {
                paint(node)?;
            }
        } else {
            let enter = (state == "dial" || state == "dismiss").then(|| lab::Enter {
                what: if state == "dismiss" { "dial-close" } else { "dial" }.into(),
                from: None,
                at_ms: ms,
            });
            let (state, elevation) = if state == "turn" {
                let stars = sky_at(ms).stars;
                let night = if stars > 0.0 {
                    Some(nightsky::Night::at(
                        nightsky::shared_maps(nightsky::default_sky_dir())?,
                        nightsky::REFERENCE_DAY,
                        nightsky::REFERENCE_PLACE,
                        stars,
                        ms,
                    ))
                } else {
                    None
                };
                nightsky::set_current(night);
                ("dial-moved", ms)
            } else if state == "dismiss" {
                ("dial-moved", -22.0)
            } else {
                (state, elevation)
            };
            paint(
                lab::build_with(&mut frame, &fonts, state, elevation, &lab::Options { enter })
                    .ok_or("missing state")?,
            )?;
        }
        Ok(start.elapsed().as_secs_f64() * 1000.0)
    };
    for _ in 0..3 {
        draw("home", 0.0)?;
    }
    if prepare || stars {
        println!("preparation {:.3} ms", draw("prepare", 0.0)? + draw("home", 0.0)?);
    }
    if dismiss || stars {
        println!("sky preparation {:.3} ms", draw("sky", 0.0)?);
        draw("dial", 750.0)?;
    }
    if dismiss {
        draw("turn", -22.0)?;
    } else if stars {
        for run in 1..=3 {
            for sun in [2.0, -2.0, -12.0, -16.0, -17.0, -18.5, -22.0] {
                println!("turn {run} elevation {sun} {:.3} ms", draw("turn", sun)?);
            }
        }
        return Ok(());
    }
    for run in 1..=3 {
        let mut times = vec![];
        for frame in 1..=hz.div_ceil(2) {
            let at = f64::from(frame) * 1000.0 / f64::from(hz);
            let cost = draw(if dismiss { "dismiss" } else { "dial" }, at)?;
            if dismiss && cost > 1000.0 / 60.0 {
                println!("run {run} at {at:.2} ms cost {cost:.3} ms");
            }
            times.push((cost, frame));
        }
        let first = times[0].0;
        times.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (peak, frame) = times[times.len() - 1];
        println!(
            "run {run} first {first:.3} median {:.3} peak {peak:.3} ms at frame {frame}",
            times[(times.len() - 1) / 2].0
        );
    }
    Ok(())
}

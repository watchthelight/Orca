// <wtl> project: orca | file: apps/native/src/dial_gpu_tests.rs | author: watchthelight </wtl>
//! Exercise the native shell and its real opening and horizon clocks without
//! a window or player. The timings include GPU readback and exclude Present.

use orca_interface::dial::{angle_of, shortest};
use orca_ui::{
    anim::Tweens,
    gpu::Card,
    text::Fonts,
    tree::{Node, Tree},
    window::{App, Frame},
};
use std::time::{Duration, Instant};

fn pointer(minutes: f64) -> (f32, f32) {
    let (sin, cos) = angle_of(minutes).to_radians().sin_cos();
    (844.0 + 106.0 * sin as f32, 144.0 - 106.0 * cos as f32)
}

// ORCA_DEV_NIGHT_TEST: cold skips preparation, early runs only the priority
// draws, purge evicts unlocked resources after opening, full runs both passes.
#[tokio::test]
#[ignore = "requires a D3D12 adapter and an idle machine"]
async fn first_night_turn() {
    let mut shell = crate::more::tests::shell();
    shell.intro_owed = crate::store::Owed::None;
    shell.screen = crate::shell::Screen::Home;
    let fonts = Fonts::new().expect("fonts");
    let mut card = Card::new().expect("GPU");
    let mut tweens = Tweens::default();
    let mut commands = vec![];
    let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    let mode = std::env::var("ORCA_DEV_NIGHT_TEST").unwrap_or_else(|_| "full".into());
    println!("{} mode={mode} cache limit {}", card.name, card.context.resource_cache_limit());
    let paint = |card: &mut Card, node: Node, cross: bool| {
        let mut tree = Tree::new(node).expect("tree");
        tree.layout(&fonts, 1100.0, 740.0).expect("layout");
        for fade in [false, true].into_iter().take(if cross { 2 } else { 1 }) {
            let _pixels = card
                .picture(1100, 740, 4, |canvas| {
                    if fade { tree.paint_crossing(canvas, 0.6, 1.0) } else { tree.paint(canvas) }
                        .expect("paint");
                })
                .expect("picture");
        }
    };
    paint(&mut card, shell.build(&mut frame), false);
    let mut warm_tweens = Tweens::default();
    let mut scratch = vec![];
    let mut warm = Frame::still(&fonts, &mut warm_tweens, (1100.0, 740.0), 1.0, &mut scratch);
    if mode != "cold" {
        for node in shell.warm_first(&mut warm) {
            paint(&mut card, node, false);
        }
        paint(&mut card, shell.build(&mut frame), false);
        if mode != "early" {
            for node in shell.warm(&mut warm) {
                paint(&mut card, node, true);
            }
        }
    }
    for (step, at) in [None, Some(0.0), Some(397.0), Some(0.0), Some(0.0)].into_iter().enumerate() {
        if step == 1 && mode == "purge" {
            card.context
                .purge_unlocked_resources(orca_ui::sk::gpu::PurgeResourceOptions::AllResources);
        }
        println!("cache bytes {}", card.context.resource_cache_usage().resource_bytes);
        let drag = step == 4;
        if drag {
            assert!(shell.gaps.dial.take((984.0, 4.0), pointer(0.0), false));
        } else if let Some(minutes) = at {
            let effect = shell.gaps.dial.send(minutes, false, false);
            shell.dial_apply(effect);
        } else {
            shell.dial_show(true, false);
        }
        let start = Instant::now();
        let mut costs = vec![];
        let mut previous = shell.gaps.dial.minutes;
        let mut crossings = Vec::new();
        for i in 1..=90 {
            if drag {
                // Reverse at 10:00, hold at midnight and release without a fling.
                if i <= 40 {
                    shell.gaps.dial.drag(pointer(f64::from(i.min(40 - i)) * 30.0), false);
                } else if i == 70 {
                    let effect = shell.gaps.dial.let_go(false);
                    shell.dial_apply(effect);
                }
            }
            let now = start + Duration::from_secs_f64(f64::from(i) / 60.0);
            std::thread::sleep(now.saturating_duration_since(Instant::now()));
            frame.tweens.frame(now);
            shell.dial_tick(now);
            if drag {
                let minutes = shell.gaps.dial.minutes;
                let day = shell.sky_day();
                let above = day.elevation_at(minutes) >= 0.0;
                if above != (day.elevation_at(previous) >= 0.0) {
                    crossings.push(above);
                }
                assert!(shortest(previous, minutes).abs() < 60.0);
                if i == 20 {
                    assert!((420.0..=601.0).contains(&minutes), "{minutes}");
                }
                previous = minutes;
            }
            let began = Instant::now();
            let root = shell.build(&mut frame);
            let built = began.elapsed();
            paint(&mut card, root, false);
            let ms = began.elapsed().as_secs_f64() * 1000.0;
            costs.push((ms, i));
            if ms > 12.0 {
                println!("step={step} frame={i} ms={ms:.2} build={built:?}");
            }
        }
        costs.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!(
            "step={step} median={:.2} peak={:.2} frame={}",
            costs[44].0, costs[89].0, costs[89].1
        );
        assert!(shell.gaps.dial.open);
        if drag {
            assert_eq!(crossings, [true, false], "cross sunrise in both directions");
        }
        if let Some(minutes) = at {
            assert!(shortest(minutes, shell.gaps.dial.minutes).abs() < 0.1);
        }
    }
}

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

/// Exercise the dial's actual switch and measure pixels in the left margin of
/// the Pod. The cover is made locally. No player or provider is involved.
#[tokio::test]
#[ignore = "requires a D3D12 adapter"]
async fn cover_light_crosses_the_sky_without_a_colour_step() {
    use orca_ui::sk;
    let mut shell = crate::more::tests::shell();
    shell.intro_owed = crate::store::Owed::None;
    shell.open = true;
    shell.face = crate::shell::Face::Player;
    let mut pod = orca_interface::lab::fixture("playing");
    pod.queue.upcoming.clear();
    let item = pod.queue.current.as_mut().expect("playing");
    let key = "fixture:blue";
    item.track.artwork = Some(key.into());
    let mut surface = sk::surfaces::raster_n32_premul((64, 64)).expect("surface");
    surface.canvas().clear(sk::Color::from_rgb(8, 38, 126));
    let png =
        surface.image_snapshot().encode(None, sk::EncodedImageFormat::PNG, None).expect("png");
    shell.covers.put(key.into(), Some(png.as_bytes().to_vec()));
    shell.view = Some(pod);
    shell.dial_show(true, true);
    let mut card = Card::new().expect("GPU");
    println!("{} at 900x640 with four samples", card.name);
    let fonts = Fonts::new().expect("fonts");
    let mut tweens = Tweens::default();
    let start = Instant::now();
    let mut draw = |shell: &mut crate::shell::Shell, ms| {
        tweens.frame(start + Duration::from_millis(ms));
        let mut commands = vec![];
        let mut frame = Frame::still(&fonts, &mut tweens, (900.0, 640.0), 1.0, &mut commands);
        let mut tree = Tree::new(shell.build(&mut frame)).expect("tree");
        tree.layout(&fonts, 900.0, 640.0).expect("layout");
        let pixels =
            card.picture(900, 640, 4, |canvas| tree.paint(canvas).expect("paint")).expect("pixels");
        if matches!(ms, 1400 | 1750 | 1800 | 1850 | 2200)
            && let Some(dir) = std::env::var_os("ORCA_DEV_COVER_FRAMES")
        {
            let frame = crate::pictures::image(900, 640, &pixels).expect("image");
            let png = frame.encode(None, sk::EncodedImageFormat::PNG, None).expect("screenshot");
            std::fs::write(
                std::path::PathBuf::from(dir).join(format!("cover-{ms}.png")),
                png.as_bytes(),
            )
            .expect("write frame");
        }
        let at = (320 * 900 + 9) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    };
    let difference = |a: [u8; 3], b: [u8; 3]| {
        a.into_iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0)
    };
    draw(&mut shell, 0);
    let cover = draw(&mut shell, 1200);
    let mut last = cover;
    for (turn, start_ms) in [1400, 2400].into_iter().enumerate() {
        assert!(shell.dial_keys(orca_interface::sundial::keys::TOGGLE, false));
        let before = last;
        let mut largest = 0;
        for frame in 0..=40 {
            let next = draw(&mut shell, start_ms + frame * 25);
            largest = largest.max(difference(next, last));
            last = next;
        }
        println!("turn {turn}: {before:?} to {last:?}, largest channel step {largest}");
        assert!(difference(before, last) > 80, "cover and sky should be distinct");
        assert!(largest <= 18, "abrupt colour change");
    }
    assert!(difference(cover, last) <= 2, "original cover restored");
    let toggle = orca_interface::sundial::keys::TOGGLE;
    assert!(shell.dial_keys(toggle, false));
    draw(&mut shell, 3500);
    let halfway = draw(&mut shell, 3900);
    assert!(difference(cover, halfway) > 40);
    assert!(shell.dial_keys(toggle, false));
    assert!(difference(halfway, draw(&mut shell, 3900)) <= 2, "jump on reversal");
    assert!(difference(cover, draw(&mut shell, 4400)) <= 2, "reverse settled");
}

// <wtl> project: orca | file: crates/interface/tests/transition.rs | author: watchthelight </wtl>
//! The transitions' numbers against the Svelte and CSS sources they come from: each way's time,
//! wait and curve, what each one changes, and how a turn round on the way runs.

use std::time::{Duration, Instant};

use orca_interface::motion::{SPRING_SMOOTH, duration, ease};
use orca_interface::transition::{
    Crossing, Effect, SCALE_FROM, TRAVEL, spring_linear, spring_smooth, square, stagger_ms, ways,
};
use orca_ui::anim::{Tweens, Way, key};

fn source(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../apps/desktop/src/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .replace("\r\n", "\n")
}

/// The number written after `name` and its sign in the text, as `name = 28;` or `name: 28`.
fn number_after(text: &str, name: &str) -> f64 {
    let at = text.find(name).unwrap_or_else(|| panic!("no {name}")) + name.len();
    let rest = text[at..].trim_start_matches([' ', '=', ':']);
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap();
    rest[..end].parse().unwrap_or_else(|_| panic!("no number after {name}"))
}

fn bezier_of(text: &str, name: &str) -> [f64; 4] {
    let head = format!("const {name} = bezier(");
    let at = text.find(&head).unwrap() + head.len();
    let rest = &text[at..at + text[at..].find(')').unwrap()];
    let n: Vec<f64> = rest.split(',').map(|v| v.trim().parse().unwrap()).collect();
    [n[0], n[1], n[2], n[3]]
}

fn at_progress(way: Way, p: f32) -> f32 {
    (way.curve)(p)
}

#[test]
fn enter_ts_has_the_screen_and_label_ways() {
    let enter = source("lib/enter.ts");
    // The two curves the script uses are the style sheet's enter and exit.
    let arrive = bezier_of(&enter, "arrive");
    let depart = bezier_of(&enter, "depart");
    let want = |c: orca_interface::motion::Curve| [c.x1, c.y1, c.x2, c.y2];
    assert_eq!(arrive, want(ease::ENTER));
    assert_eq!(depart, want(ease::EXIT));
    // screenWays: out is screenOut on the departure, in waits screenLag and takes screen on the
    // arrival.
    assert!(enter.contains("{ duration: motionMs(DURATION.screenOut), easing: depart, css }"));
    assert!(enter.contains(
        "{ delay: back ? 0 : motionMs(DURATION.screenLag), duration: motionMs(DURATION.screen), easing: arrive, css }"
    ));
    assert_eq!(ways::SCREEN_OUT.ms, duration::SCREEN_OUT as f32);
    assert_eq!(ways::SCREEN_IN.ms, duration::SCREEN as f32);
    assert_eq!(ways::SCREEN_IN.delay_ms, duration::SCREEN_LAG as f32);
    assert_eq!(ways::SCREEN_OUT.delay_ms, 0.0);
    // label: in on the state time and the arrival curve, out on the press time and the
    // departure curve, both crossing opacity and blur.
    assert!(enter.contains("? { duration: motionMs(DURATION.state), easing: arrive, css: cross }"));
    assert!(
        enter.contains(": { duration: motionMs(DURATION.press), easing: depart, css: cross };")
    );
    assert_eq!(ways::LABEL_IN.ms, duration::STATE as f32);
    assert_eq!(ways::LABEL_OUT.ms, duration::PRESS as f32);
    // body: the state time and no easing, opacity only.
    assert!(enter.contains("{ duration: motionMs(DURATION.state), easing: (t) => t, css: fade }"));
    assert_eq!(ways::BODY.ms, duration::STATE as f32);
    assert_eq!(at_progress(ways::BODY, 0.3), 0.3);
    // dialogOut lasts a menu's closing time.
    assert!(enter.contains("duration: motionMs(DURATION.menuOut),"));
    assert_eq!(ways::DIALOG_OUT.ms, duration::MENU_OUT as f32);
}

#[test]
fn enter_ts_effects_are_what_the_effects_do() {
    let enter = source("lib/enter.ts");
    assert!(enter.contains("const fade = (t: number): string => `opacity: ${t}`;"));
    assert!(enter.contains("filter: blur(${((1 - t) * SOFT_PX).toFixed(3)}px)"));
    assert_eq!(number_after(&source("lib/motion.ts"), "SOFT_PX ="), 2.0);
    let half = Effect::cross(0.5);
    assert_eq!((half.opacity, half.blur), (0.5, 1.0));
    assert_eq!(Effect::fade(0.25).blur, 0.0);
    assert_eq!(Effect::soften(0.25).opacity, 1.0);
    assert_eq!(Effect::soften(0.0).blur, 2.0);
    assert_eq!(Effect::soften(1.0).blur, 0.0);
}

#[test]
fn pages_ts_has_the_page_numbers() {
    let pages = source("lib/pages.ts");
    assert_eq!(number_after(&pages, "SCALE_FROM =") as f32, SCALE_FROM);
    assert_eq!(number_after(&pages, "TRAVEL =") as f32, TRAVEL);
    assert!(pages.contains("duration: motionMs(DURATION.exit),"));
    assert!(pages.contains("easing: (t) => t * t,"));
    assert!(pages.contains("opacity: ${t}; transform: translateX(${-way * TRAVEL * u}px) scale(${1 - (1 - SCALE_FROM) * u})"));
    assert!(pages.contains(
        "{ opacity: 0, transform: `translateX(${way * TRAVEL}px) scale(${SCALE_FROM})` }"
    ));
    assert!(pages.contains("Math.round(DURATION.enter * 0.45 * Math.log2(1 + index))"));
    assert!(pages.contains(
        "row.animate([{ opacity: 0.4 }, { opacity: 1 }], { duration, easing: \"linear\" });"
    ));
    assert_eq!(ways::PAGE_OUT.ms, duration::EXIT as f32);
    assert_eq!(at_progress(ways::PAGE_OUT, 0.5), square(0.5));
    assert_eq!(ways::ROW_IN.ms, duration::STATE as f32);
    // A going page at the start of its going is whole, and at the end is moved, shrunk and gone.
    let start = Effect::page_out(1.0, 1.0);
    assert_eq!((start.opacity, start.shift.0, start.scale), (1.0, 0.0, 1.0));
    let end = Effect::page_out(0.0, 1.0);
    assert_eq!((end.opacity, end.shift.0, end.scale), (0.0, -TRAVEL, SCALE_FROM));
    let come = Effect::page_in(0.0, -1.0);
    assert_eq!((come.opacity, come.shift.0, come.scale), (0.0, -TRAVEL, SCALE_FROM));
    // The delays grow by a logarithm: 0, 99, 157, 198 ms for the first four.
    assert_eq!([0, 1, 2, 3].map(stagger_ms), [0, 99, 157, 198]);
    assert_eq!(Effect::row_in(0.0).opacity, 0.4);
}

#[test]
fn the_style_sheet_has_the_dialog_and_menu_ways() {
    let css = source("styles/ui.css");
    assert!(css.contains("scale: 0.97;"));
    assert!(css.contains("opacity var(--t-enter) var(--ease-enter),\n    scale var(--t-enter) var(--ease-enter),\n    overlay var(--t-enter)"));
    assert!(css.contains(
        "opacity var(--t-menu-in) var(--ease-enter),\n    scale var(--t-menu-in) var(--ease-enter),"
    ));
    assert!(css.contains(
        "opacity var(--t-menu-out) var(--ease-exit),\n    scale var(--t-menu-out) var(--ease-exit),"
    ));
    assert_eq!(ways::DIALOG_IN.ms, duration::ENTER as f32);
    assert_eq!(ways::MENU_IN.ms, duration::MENU_IN as f32);
    assert_eq!(ways::MENU_OUT.ms, duration::MENU_OUT as f32);
    assert_eq!(Effect::grow(0.0).scale, 0.97);
    assert_eq!(Effect::grow(1.0).scale, 1.0);
}

#[test]
fn the_pod_and_settings_have_their_ways() {
    let pod = source("screens/Pod.svelte");
    assert!(
        pod.contains("transition: opacity var(--t-screen) var(--ease-enter) var(--t-screen-lag);")
    );
    assert!(pod.contains("opacity var(--t-screen-out) var(--ease-exit),"));
    assert_eq!(
        (ways::QUEUE_IN.ms, ways::QUEUE_IN.delay_ms),
        (ways::SCREEN_IN.ms, ways::SCREEN_IN.delay_ms)
    );
    assert!(pod.contains(
        "{ duration: springDuration(SPRING_SMOOTH), easing: springEasing(SPRING_SMOOTH) }"
    ));
    let settings = source("screens/Settings.svelte");
    // The web page now switches tabs immediately. The native interface still
    // crossfades them, with the standard curve on its sidebar glide.
    assert!(settings.contains("transition: translate var(--t-move) var(--ease-enter);"));
    assert!(settings.contains("<div class=\"settings__page\">"));
    assert!(!settings.contains("transition:quickBlur"));
    assert_eq!(at_progress(ways::MOVE, 0.5), orca_interface::motion::curve::standard(0.5));
    assert!(settings.contains("<div class=\"settings__pages\" in:soft|global>"));
    assert_eq!(ways::MOVE.ms, duration::MOVE as f32);
    let art = source("pod/Artwork.svelte");
    assert!(art.contains("animation: artwork-in var(--t-art) var(--ease-ambient);"));
    assert!(art.contains("transition: opacity var(--t-exit) var(--ease-exit);"));
    let back = source("pod/Backdrop.svelte");
    assert!(back.contains("transition: opacity var(--t-art) var(--ease-ambient);"));
    assert_eq!(ways::ART_IN.ms, duration::ART as f32);
    assert_eq!(ways::ART_OUT.ms, duration::EXIT as f32);
    let swap = source("ui/Swap.svelte");
    assert!(swap.contains("transition:label"));
    let surface = source("ui/Surface.svelte");
    assert!(surface.contains("transition:screen"));
}

#[test]
fn the_spring_is_the_css_linear_function() {
    // `springEasing` rounds 41 points to four places and the style sheet runs straight lines
    // between them: the points are met exactly, and between them it is a line.
    let total = SPRING_SMOOTH.duration_ms() as f32;
    for i in 0..=40u32 {
        let want = if i == 40 {
            1.0
        } else {
            ((SPRING_SMOOTH.at(f64::from(total) / 1000.0 * f64::from(i) / 40.0) * 10_000.0).round()
                / 10_000.0) as f32
        };
        let got = spring_linear(SPRING_SMOOTH, total, i as f32 / 40.0);
        assert!((got - want).abs() < 1e-5, "point {i}: {got} against {want}");
    }
    assert_eq!(spring_smooth(0.0), 0.0);
    assert_eq!(spring_smooth(1.0), 1.0);
    // No overshoot.
    assert!((0..=100).all(|i| spring_smooth(i as f32 / 100.0) <= 1.0));
    assert!(
        (0..100).all(|i| spring_smooth((i + 1) as f32 / 100.0) >= spring_smooth(i as f32 / 100.0))
    );
}

#[test]
fn a_screen_arrives_after_its_lag_and_turns_round_where_it_is() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut tweens = Tweens::default();
    let k = key("test.screen");
    tweens.frame(t0);
    assert_eq!(tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT), 1.0);
    // Put at nothing, it arrives: nothing for the 50 ms of lag, then along the enter curve.
    tweens.set(k, 0.0);
    tweens.frame(t0);
    tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT);
    tweens.frame(at(50));
    assert_eq!(tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT), 0.0);
    tweens.frame(at(150));
    let half = tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT);
    let want = orca_interface::motion::curve::enter(0.5);
    assert!((half - want).abs() < 1e-4, "{half} against {want}");
    tweens.frame(at(250));
    assert_eq!(tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT), 1.0);

    // Turned round at the half way point it leaves from there, in the share of the exit time
    // that is left to cover, and it does not jump.
    let mut tweens = Tweens::default();
    tweens.set(k, 0.0);
    tweens.frame(t0);
    tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT);
    tweens.frame(at(150));
    let here = tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT);
    let turned = tweens.presence(k, false, ways::SCREEN_IN, ways::SCREEN_OUT);
    assert!((turned - here).abs() < 1e-6);
    // The way back takes 140 ms times the distance, so it is gone by then.
    tweens.frame(at(150 + (140.0 * f64::from(here)).ceil() as u64 + 1));
    assert_eq!(tweens.presence(k, false, ways::SCREEN_IN, ways::SCREEN_OUT), 0.0);
    // And called back again while it leaves, it does not wait for the lag.
    let mut tweens = Tweens::default();
    tweens.set(k, 1.0);
    tweens.frame(t0);
    tweens.presence(k, false, ways::SCREEN_IN, ways::SCREEN_OUT);
    tweens.frame(at(70));
    let low = tweens.presence(k, false, ways::SCREEN_IN, ways::SCREEN_OUT);
    assert!(low < 1.0);
    tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT);
    tweens.frame(at(80));
    assert!(tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT) > low);
}

#[test]
fn what_is_replaced_stays_until_it_has_gone() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut tweens = Tweens::default();
    let mut screens: Crossing<&'static str> = Crossing::default();
    let base = key("test.crossing");
    tweens.frame(t0);
    let shown = screens.show(&mut tweens, base, 1, "home", ways::SCREEN_IN, ways::SCREEN_OUT);
    assert_eq!(shown, vec![("home", 1.0)]);
    tweens.frame(at(10));
    let shown = screens.show(&mut tweens, base, 2, "settings", ways::SCREEN_IN, ways::SCREEN_OUT);
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[1], ("settings", 0.0));
    tweens.frame(at(100));
    let shown = screens.show(&mut tweens, base, 2, "settings", ways::SCREEN_IN, ways::SCREEN_OUT);
    assert_eq!(shown.len(), 2);
    assert!(shown[0].1 < 1.0 && shown[0].1 > 0.0 && shown[1].1 > 0.0);
    tweens.frame(at(400));
    let shown = screens.show(&mut tweens, base, 2, "settings", ways::SCREEN_IN, ways::SCREEN_OUT);
    assert_eq!(shown, vec![("settings", 1.0)]);
}

#[test]
fn whoever_asked_for_less_motion_gets_every_change_at_once() {
    let t0 = Instant::now();
    let mut tweens = Tweens::default();
    tweens.reduced = true;
    let k = key("test.reduced");
    tweens.set(k, 0.0);
    tweens.frame(t0);
    assert_eq!(tweens.presence(k, true, ways::SCREEN_IN, ways::SCREEN_OUT), 1.0);
    assert!(!tweens.moving());
}

#[test]
fn the_stage_move_and_the_chip_and_the_parts_of_a_page() {
    // `moveStage`: translate and scale about the top left from where it was, to none.
    let start = Effect::flip(30.0, -10.0, 0.6, 0.0);
    assert_eq!((start.shift, start.scale, start.pivot), ((30.0, -10.0), 0.6, Some((0.0, 0.0))));
    let end = Effect::flip(30.0, -10.0, 0.6, 1.0);
    assert_eq!((end.shift, end.scale), ((0.0, 0.0), 1.0));
    // The chip of `Confirm.svelte`: 220 in, 900 held, 150 out.
    let confirm = source("ui/Confirm.svelte");
    assert!(confirm.contains("const total = enter + DURATION.hold + exit;"));
    assert_eq!(Effect::chip(0.0).opacity, 0.0);
    assert_eq!(Effect::chip(0.0).scale, SCALE_FROM);
    assert_eq!(Effect::chip(500.0), Effect::REST);
    assert_eq!(Effect::chip(220.0 + 900.0 + 150.0).opacity, 0.0);
    let half_out = Effect::chip(220.0 + 900.0 + 75.0).opacity;
    assert!((half_out - (1.0 - orca_interface::motion::curve::exit(0.5))).abs() < 1e-5);
    // The parts of an arriving page: the first at once, later ones after their delays, all
    // there when the spring has run.
    assert_eq!(Effect::part_in(0, 1.0, 0.0).opacity, 0.0);
    assert!(Effect::part_in(0, 1.0, 100.0).opacity > 0.0);
    assert_eq!(Effect::part_in(2, 1.0, 100.0).opacity, 0.0);
    assert_eq!(Effect::part_in(2, 1.0, 157.0 + 2000.0), Effect::page_in(1.0, 1.0));
}

#[test]
fn rows_move_from_where_they_were_on_the_spring() {
    use orca_interface::transition::Reflow;
    let t0 = Instant::now();
    let mut tweens = Tweens::default();
    let mut flow = Reflow::default();
    let base = key("test.rows");
    tweens.frame(t0);
    let at_rest = flow.play(&mut tweens, base, &[(1, 0.0), (2, 56.0)]);
    assert!(at_rest.iter().all(|row| row.dy == 0.0 && row.opacity == 1.0));
    // The rows swap: each starts from where it was drawn.
    tweens.frame(t0 + Duration::from_millis(1000));
    let swapped = flow.play(&mut tweens, base, &[(2, 0.0), (1, 56.0)]);
    assert_eq!((swapped[0].id, swapped[0].dy), (2, 56.0));
    assert_eq!((swapped[1].id, swapped[1].dy), (1, -56.0));
    // Part of the way through, turned round again: it bends from where it is.
    tweens.frame(t0 + Duration::from_millis(1100));
    let mid = flow.play(&mut tweens, base, &[(2, 0.0), (1, 56.0)]);
    assert!(mid[0].dy > 0.0 && mid[0].dy < 56.0);
    let back = flow.play(&mut tweens, base, &[(1, 0.0), (2, 56.0)]);
    let (one, two) = (back[0].dy, back[1].dy);
    assert!((one - (mid[1].dy + 56.0)).abs() < 1e-3, "{one}");
    assert!((two - (mid[0].dy - 56.0)).abs() < 1e-3, "{two}");
    // A new row fades in where it is.
    tweens.frame(t0 + Duration::from_millis(3000));
    flow.play(&mut tweens, base, &[(1, 0.0), (2, 56.0)]);
    let fresh = flow.play(&mut tweens, base, &[(1, 0.0), (2, 56.0), (3, 112.0)]);
    assert_eq!((fresh[2].id, fresh[2].opacity), (3, 0.0));
    tweens.frame(t0 + Duration::from_millis(3000 + u64::from(duration::ENTER)));
    let there = flow.play(&mut tweens, base, &[(1, 0.0), (2, 56.0), (3, 112.0)]);
    assert_eq!(there[2].opacity, 1.0);
}

#[test]
fn a_label_that_changes_keeps_both_for_a_moment() {
    use orca_interface::transition::swap;
    use orca_ui::tree::Node;
    let t0 = Instant::now();
    let mut tweens = Tweens::default();
    let mut crossing: Crossing<String> = Crossing::default();
    let base = key("test.swap");
    tweens.frame(t0);
    let node = swap(&mut tweens, &mut crossing, base, "Create", |_| Node::default(), true);
    assert_eq!(node.children.len(), 1);
    tweens.frame(t0 + Duration::from_millis(20));
    let node = swap(&mut tweens, &mut crossing, base, "Connecting", |_| Node::default(), true);
    assert_eq!(node.children.len(), 2);
    tweens.frame(t0 + Duration::from_millis(400));
    let node = swap(&mut tweens, &mut crossing, base, "Connecting", |_| Node::default(), true);
    assert_eq!(node.children.len(), 1);
}

#[test]
fn rows_that_leave_are_reported_where_they_were_drawn_and_rows_out_of_view_only_noted() {
    use orca_interface::transition::Reflow;
    let t0 = Instant::now();
    let mut tweens = Tweens::default();
    let mut flow = Reflow::default();
    let base = key("test.leave");
    let all = |_: usize| true;
    let flat = |_: u64| 0.0;
    tweens.frame(t0);
    flow.play_beside(&mut tweens, base, &[(1, 0.0), (2, 56.0), (3, 112.0)], &all, &flat, None);
    assert_eq!(flow.drawn_top(2), Some(56.0));
    assert!(flow.gone.is_empty());
    // The middle row leaves: it is reported at its place, and the row under it starts there.
    tweens.frame(t0 + Duration::from_millis(1000));
    let out = flow.play_beside(&mut tweens, base, &[(1, 0.0), (3, 56.0)], &all, &flat, None);
    assert_eq!(flow.gone, vec![(2, 56.0)]);
    assert_eq!((out[1].id, out[1].dy), (3, 56.0));
    assert_eq!(flow.drawn_top(3), Some(112.0));
    // A row far below the view is noted at its place and given no movement.
    tweens.frame(t0 + Duration::from_millis(2000));
    let near = |at: usize| at < 2;
    let rows = [(1, 0.0), (3, 56.0), (4, 5000.0)];
    let out = flow.play_beside(&mut tweens, base, &rows, &near, &flat, None);
    assert_eq!((out[2].dy, out[2].opacity), (0.0, 1.0));
    assert_eq!(flow.drawn_top(4), None);
    // It comes into view, and is not taken for a new row: it travels in from where it was.
    tweens.frame(t0 + Duration::from_millis(3000));
    let rows = [(1, 0.0), (3, 56.0), (4, 112.0)];
    let out = flow.play_beside(&mut tweens, base, &rows, &all, &flat, None);
    assert_eq!((out[2].id, out[2].opacity), (4, 1.0));
    assert_eq!(out[2].dy, 4888.0);
}

#[test]
fn a_finished_departure_between_frames_keeps_the_next_screen_delay() {
    let mut tweens = Tweens::default();
    let start = std::time::Instant::now();
    let mut show = |ms, here| {
        tweens.frame(start + std::time::Duration::from_millis(ms));
        tweens.presence(17, here, ways::SCREEN_IN, ways::SCREEN_OUT)
    };
    show(0, true);
    show(10, false);
    show(200, true);
    assert_eq!(show(240, true), 0.0);
    assert!(show(260, true) > 0.0);
}

#[test]
fn screen_blur_and_fade_follow_elapsed_time_across_refresh_rates() {
    for hz in [30, 60, 90, 120, 144, 165, 240] {
        let mut tweens = Tweens::default();
        let start = Instant::now();
        tweens.set(1, 0.0);
        let mut soft = false;
        for frame in 0..=hz / 3 {
            let elapsed = Duration::from_secs_f64(f64::from(frame) / f64::from(hz));
            tweens.frame(start + elapsed);
            let t = tweens.presence(1, true, ways::SCREEN_IN, ways::SCREEN_OUT);
            let age = ((elapsed.as_secs_f64() - 0.05) / 0.2).clamp(0.0, 1.0);
            // The enter curve in enter.ts has x = u^3 and y = 3u^2 - 2u^3.
            let expected = (3.0 * age.cbrt().powi(2) - 2.0 * age) as f32;
            let effect = Effect::cross(t);
            assert!((effect.opacity - expected).abs() < 0.0001, "{hz} Hz at {elapsed:?}");
            assert!((effect.blur - 2.0 * (1.0 - expected)).abs() < 0.0002);
            soft |= effect.opacity > 0.0 && effect.blur > 1.0;
        }
        assert!(soft, "{hz} Hz skipped the visible blur");
        assert!(!tweens.moving());
    }
}

// <wtl> project: orca | file: crates/interface/tests/motion.rs | author: watchthelight </wtl>
//! The motion numbers against the style sheet the WebView interface runs on, and the curves
//! and springs against what the TypeScript gives
//! (`node crates/interface/tests/motion-points.mjs`).

use orca_interface::motion::{
    Curve, SPRING_SMOOTH, SPRING_SNAPPY, Spring, duration, ease, motion_ms,
};

/// The value of a custom property in the WebView interface's tokens.css.
fn css_value(name: &str) -> String {
    let tokens = include_str!("../../../apps/desktop/src/styles/tokens.css").replace("\r\n", "\n");
    let at =
        tokens.find(&format!("\n  {name}:")).unwrap_or_else(|| panic!("tokens.css has no {name}"));
    let value = &tokens[at + name.len() + 4..];
    value[..value.find(';').unwrap()].trim().to_string()
}

fn written(curve: Curve) -> String {
    format!("cubic-bezier({}, {}, {}, {})", curve.x1, curve.y1, curve.x2, curve.y2)
}

#[test]
fn has_the_numbers_the_style_sheet_has() {
    for (name, ms) in [
        ("press", duration::PRESS),
        ("state", duration::STATE),
        ("enter", duration::ENTER),
        ("exit", duration::EXIT),
        ("menu-in", duration::MENU_IN),
        ("menu-out", duration::MENU_OUT),
        ("screen", duration::SCREEN),
        ("screen-out", duration::SCREEN_OUT),
        ("screen-lag", duration::SCREEN_LAG),
        ("move", duration::MOVE),
        ("art", duration::ART),
        ("hold", duration::HOLD),
        ("sky", duration::SKY),
    ] {
        assert_eq!(css_value(&format!("--t-{name}")), format!("{ms}ms"), "{name}");
    }
    assert_eq!(css_value("--ease"), written(ease::STANDARD));
    assert_eq!(css_value("--ease-enter"), written(ease::ENTER));
    assert_eq!(css_value("--ease-exit"), written(ease::EXIT));
    assert_eq!(css_value("--ease-ambient"), written(ease::AMBIENT));
}

// Something leaves faster than it arrives. The numbers are constants, so this is held when
// the test is built.
const _: () = assert!(
    duration::EXIT < duration::ENTER
        && duration::MENU_OUT < duration::MENU_IN
        && duration::SCREEN_OUT < duration::SCREEN
);

#[test]
fn stands_still_for_whoever_asked_for_less_motion() {
    assert_eq!(motion_ms(duration::ENTER, false), 220);
    assert_eq!(motion_ms(duration::ENTER, true), 0);
}

#[test]
fn gives_what_the_typescript_gives() {
    let mut seen = 0;
    for line in include_str!("motion-points.txt").lines().filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        let number = |at: usize| words[at].parse::<f64>().unwrap();
        match words[0] {
            "curve" => {
                let curve = Curve::new(number(2), number(3), number(4), number(5));
                let ours = match words[1] {
                    "standard" => ease::STANDARD,
                    "enter" => ease::ENTER,
                    "exit" => ease::EXIT,
                    "ambient" => ease::AMBIENT,
                    other => panic!("no curve named {other}"),
                };
                assert_eq!(curve, ours, "{}", words[1]);
                for (index, theirs) in words[6..].iter().enumerate() {
                    let x = (index as f64 - 1.0) / 40.0;
                    let theirs: f64 = theirs.parse().unwrap();
                    assert!(
                        (curve.at(x) - theirs).abs() < 1e-8,
                        "{} at {x}: ours {}",
                        words[1],
                        curve.at(x)
                    );
                }
                assert_eq!(words.len() - 6, 43);
            }
            "spring" => {
                let spring = Spring { response: number(2) };
                assert_eq!(
                    spring,
                    if words[1] == "smooth" { SPRING_SMOOTH } else { SPRING_SNAPPY }
                );
                assert_eq!(spring.duration_ms(), number(3) as u32, "{}", words[1]);
                for (index, theirs) in words[4..].iter().enumerate() {
                    let theirs: f64 = theirs.parse().unwrap();
                    assert!(
                        (spring.at(index as f64 / 50.0) - theirs).abs() < 1e-8,
                        "{} at step {index}",
                        words[1]
                    );
                }
            }
            other => panic!("a line of a kind the test does not know: {other}"),
        }
        seen += 1;
    }
    assert_eq!(seen, 6);
}

#[test]
fn a_spring_never_passes_its_target() {
    for spring in [SPRING_SMOOTH, SPRING_SNAPPY] {
        let mut before = 0.0;
        for step in 0..=2000 {
            let here = spring.at(step as f64 / 1000.0);
            assert!(here >= before && here <= 1.0);
            before = here;
        }
    }
}

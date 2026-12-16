// <wtl> project: orca | file: crates/interface/tests/sky.rs | author: watchthelight </wtl>
//! The sky ramp, as `apps/desktop/src/lib/sky.test.ts` holds it, and one thing more: every
//! elevation gives what the TypeScript gives, colour for colour.

use orca_interface::sky::{
    Ink, Rgb, SUNRISE_ELEVATION, TEXT_CONTRAST, TURN, contrast_on, firm_of, foreground,
    gradient_angle, hold_of, mix_ink, mix_sky, painted, sky_at,
};

fn hex(colour: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2])
}

fn hexes(stops: &[Rgb; 6]) -> Vec<String> {
    stops.iter().map(|stop| hex(*stop)).collect()
}

/// A rough lightness of a colour, 0 to 255.
fn lightness(colour: Rgb) -> f64 {
    (colour[0] as f64 + colour[1] as f64 + colour[2] as f64) / 3.0
}

fn solid(colour: Rgb) -> [f64; 3] {
    [colour[0] as f64, colour[1] as f64, colour[2] as f64]
}

/// Every elevation from straight overhead to the middle of the night, a tenth of a degree
/// apart, and close to the turn on both sides of it.
fn every_elevation() -> Vec<f64> {
    let mut all = vec![TURN + 0.001, TURN - 0.001];
    all.extend((-900..=900).rev().map(|tenth| tenth as f64 / 10.0));
    all
}

#[test]
fn gives_what_the_typescript_gives_at_every_elevation() {
    // The count and the checksum are what `node crates/interface/tests/sky-checksum.mjs`
    // prints for apps/desktop/src/lib/sky.ts. With ORCA_SKY_LINES set, the lines are printed,
    // to lay next to `sky-checksum.mjs lines` when the two part.
    let ink = |ink: Ink| match ink {
        Ink::Blue => "blue",
        Ink::Warm => "warm",
        Ink::Pale => "pale",
    };
    let mut lines = Vec::new();
    for elevation in every_elevation() {
        let sky = sky_at(elevation);
        lines.push(format!(
            "{elevation:.3} {} {} {} {} {:.6} {} {:.1}",
            hexes(&sky.stops).join(" "),
            hex(sky.backing),
            hex(sky.ground),
            ink(sky.ink),
            sky.stars,
            firm_of(&sky),
            hold_of(&sky)
        ));
    }
    for step in 0..=20 {
        let between = mix_sky(&sky_at(TURN), &sky_at(TURN - 0.001), step as f64 / 20.0);
        lines.push(format!(
            "turn {step} {} {} {}",
            hexes(&between.stops).join(" "),
            hex(between.backing),
            hex(between.ground)
        ));
    }
    let mut bearing = -360.0;
    while bearing <= 720.0 {
        lines.push(format!("bearing {bearing:.1} {:.2}deg", gradient_angle(bearing)));
        bearing += 7.5;
    }
    let text = lines.join("\n");
    if std::env::var_os("ORCA_SKY_LINES").is_some() {
        println!("{text}");
    }
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    assert_eq!(lines.len(), 1969);
    assert_eq!(hash, 0xb880_2a38_7006_10cc, "the Rust sky and the TypeScript sky have parted");
}

#[test]
fn keeps_a_dark_foreground_by_day_and_a_pale_one_at_night() {
    assert!(!sky_at(50.0).pale());
    assert!(!sky_at(10.0).pale());
    assert!(sky_at(-18.0).pale());
    assert!(sky_at(-30.0).pale());
}

#[test]
fn darkens_from_day_to_night() {
    let day = lightness(sky_at(50.0).stops[0]);
    let dusk = lightness(sky_at(0.0).stops[0]);
    let night = lightness(sky_at(-18.0).stops[0]);
    assert!(day > dusk && dusk > night);
}

#[test]
fn holds_the_brightest_day_and_darkest_night_past_the_ends() {
    assert_eq!(sky_at(90.0).stops, sky_at(60.0).stops);
    assert_eq!(sky_at(-90.0).stops, sky_at(-18.0).stops);
}

#[test]
fn is_blue_by_day_with_the_cool_dark_foreground() {
    for elevation in [24.0, 35.0, 50.0, 90.0] {
        let sky = sky_at(elevation);
        assert!(sky.backing[2] > sky.backing[1] && sky.backing[1] > sky.backing[0]);
        assert_eq!(sky.ink, Ink::Blue);
    }
    assert_eq!(sky_at(12.0).ink, Ink::Warm);
    assert_eq!(sky_at(0.0).ink, Ink::Warm);
    assert_eq!(sky_at(-9.0).ink, Ink::Pale);
}

#[test]
fn is_the_static_sunrise_where_the_dial_rests_the_sun() {
    let sunrise = sky_at(SUNRISE_ELEVATION);
    assert_eq!(
        hexes(&sunrise.stops),
        ["#fffbe9", "#fff7d9", "#fff1d2", "#ffe8bf", "#f8d4ac", "#f2c8ae"]
    );
    assert_eq!(hex(sunrise.backing), "#fff7d9");
    assert_eq!(sunrise.ink, Ink::Warm);
}

#[test]
fn brings_the_stars_out_only_once_the_sky_is_all_but_black() {
    for elevation in [50.0, 0.0, -6.0, -12.0, -15.5] {
        assert_eq!(sky_at(elevation).stars, 0.0);
    }
    assert!(sky_at(-18.0).stars > 0.0 && sky_at(-18.0).stars < 1.0);
    for elevation in [-21.0, -30.0, -90.0] {
        assert_eq!(sky_at(elevation).stars, 1.0);
    }
    assert!(lightness(sky_at(-15.5).stops[0]) < 40.0);
}

#[test]
fn puts_the_light_on_the_side_the_sun_is_on() {
    // Noon is at the top of the dial: the gradient runs from the top down.
    assert_eq!(painted(&sky_at(50.0), Some(0.0)).angle, Some(180.0));
    // Six in the evening is on the right: it runs from the right to the left.
    assert_eq!(painted(&sky_at(0.0), Some(90.0)).angle, Some(270.0));
    assert_eq!(painted(&sky_at(-40.0), Some(180.0)).angle, Some(0.0));
    // With no place for the sun the light keeps the side the static Sunrise has.
    assert_eq!(painted(&sky_at(50.0), None).angle, None);
}

/// The value a token has inside one rule of the WebView interface's tokens.css.
fn token_in(rule: &str, name: &str) -> String {
    let tokens = include_str!("../../../apps/desktop/src/styles/tokens.css").replace("\r\n", "\n");
    let from = tokens
        .find(&format!("{rule} {{"))
        .unwrap_or_else(|| panic!("tokens.css has no rule {rule}"));
    let body = &tokens[from..from + tokens[from..].find("\n}").unwrap()];
    let at = body.find(&format!("\n  {name}:")).unwrap_or_else(|| panic!("{rule} has no {name}"));
    let value = &body[at + name.len() + 4..];
    value[..value.find(';').unwrap()].trim().to_string()
}

/// A colour as tokens.css writes it, `#rrggbb` or `rgb(r g b / a)`, a tint with its strength
/// taken out of `calc(a * var(--tint-hold))`.
fn colour_of(text: &str) -> [f64; 4] {
    if let Some(six) = text.strip_prefix('#') {
        let n = u32::from_str_radix(six, 16).unwrap();
        return [(n >> 16) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64, 1.0];
    }
    let inner = text
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("not a colour: {text}"));
    let (channels, strength) = inner.split_once(" / ").unwrap_or((inner, "1"));
    let strength = strength
        .strip_prefix("calc(")
        .and_then(|rest| rest.strip_suffix(" * var(--tint-hold))"))
        .unwrap_or(strength);
    let mut parts = channels.split(' ').map(|part| part.parse::<f64>().unwrap());
    [parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap(), strength.parse().unwrap()]
}

#[test]
fn has_the_foregrounds_the_style_sheet_has() {
    for (ink, rule) in [
        (Ink::Warm, ":root"),
        (Ink::Blue, ":root[data-sky=\"blue\"]"),
        (Ink::Pale, ":root[data-sky=\"night\"]"),
    ] {
        let ours = foreground(ink);
        assert_eq!(colour_of(&token_in(rule, "--fg")), ours.fg);
        assert_eq!(colour_of(&token_in(rule, "--fg-soft-drawn")), ours.soft);
        assert_eq!(colour_of(&token_in(rule, "--wash")), ours.wash);
        assert_eq!(colour_of(&token_in(rule, "--wash-strong")), ours.wash_strong);
    }
    // Without the live sky the window wears the static Sunrise, with its numbers.
    let sunrise = sky_at(SUNRISE_ELEVATION);
    assert_eq!(token_in(":root", "--soft-firm"), format!("{}%", firm_of(&sunrise)));
    assert_eq!(token_in(":root", "--tint-hold"), format!("{}", hold_of(&sunrise)));
    assert_eq!(painted(&sunrise, None).soft_firm, firm_of(&sunrise));
    assert_eq!(painted(&sunrise, None).tint_hold, hold_of(&sunrise));
}

/// One colour laid over a solid one.
fn laid(tint: [f64; 4], part: f64, ground: Rgb) -> [f64; 3] {
    let under = solid(ground);
    let strength = tint[3] * part;
    [0, 1, 2].map(|i| tint[i] * strength + under[i] * (1.0 - strength))
}

#[test]
fn reads_on_every_colour_of_the_sky_at_every_elevation_on_a_tinted_row_too() {
    for elevation in every_elevation() {
        let sky = sky_at(elevation);
        let ink = foreground(sky.ink);
        let hold = hold_of(&sky);
        let soft = mix_ink(ink.fg, ink.soft, firm_of(&sky) as f64 / 100.0);
        for ground in sky.stops.iter().chain(std::iter::once(&sky.backing)) {
            let now = [
                ("fg", contrast_on(ink.fg, solid(*ground))),
                ("soft", contrast_on(soft, solid(*ground))),
                // A row under the pointer, and the row that plays, whose time is in the strong one.
                ("soft on hover", contrast_on(soft, laid(ink.wash, hold, *ground))),
                (
                    "fg on the playing row",
                    contrast_on(ink.fg, laid(ink.wash_strong, hold, *ground)),
                ),
            ];
            for (name, value) in now {
                assert!(
                    value >= TEXT_CONTRAST,
                    "at {elevation} degrees on {}: {name} is {value:.2} to 1",
                    hex(*ground)
                );
            }
        }
    }
}

#[test]
fn leaves_the_soft_foreground_as_drawn_where_the_sky_lets_it() {
    assert_eq!(firm_of(&sky_at(-18.0)), 0);
    assert_eq!(firm_of(&sky_at(-40.0)), 0);
    for elevation in [90.0, 50.0, 24.0, 12.0, SUNRISE_ELEVATION, 3.0, TURN + 0.001, -9.0, -18.0] {
        assert_eq!(hold_of(&sky_at(elevation)), 1.0);
    }
    // Right under the horizon the afterglow is as light as a sky gets under the pale
    // foreground: there the tint all but goes, for the minutes it lasts.
    let under = hold_of(&sky_at(TURN - 0.001));
    assert!(under < 0.5 && under > 0.0);
}

#[test]
fn turns_at_the_horizon_and_mixes_nothing_across() {
    assert!(!sky_at(TURN).pale());
    assert!(!sky_at(TURN + 0.001).pale());
    assert!(sky_at(TURN - 0.001).pale());
    assert_eq!(
        hexes(&sky_at(TURN).stops),
        ["#ffd9a8", "#ffc083", "#ffab6b", "#fea365", "#fd9e61", "#fc9b5f"]
    );
    assert_eq!(hex(sky_at(TURN - 0.001).stops[0]), "#b43a4e");
    assert!(lightness(sky_at(TURN + 0.5).stops[5]) > 150.0);
    assert!(lightness(sky_at(TURN - 0.5).stops[0]) < 110.0);
}

#[test]
fn is_darker_the_further_the_colour_is_from_the_sun() {
    for elevation in [3.0, 1.0, TURN, -0.5, -2.0, -4.0, -9.0] {
        let stops: Vec<f64> = sky_at(elevation)
            .stops
            .iter()
            .map(|stop| contrast_on([0.0, 0.0, 0.0, 1.0], solid(*stop)))
            .collect();
        for pair in stops.windows(2) {
            assert!(pair[1] <= pair[0]);
        }
    }
}

#[test]
fn a_sky_between_two_is_the_first_at_0_and_the_second_at_1() {
    let light = sky_at(TURN);
    let dark = sky_at(TURN - 0.001);
    assert_eq!(mix_sky(&light, &dark, 0.0).stops, light.stops);
    assert_eq!(mix_sky(&light, &dark, 1.0).stops, dark.stops);
    assert_eq!(mix_sky(&light, &dark, 1.0).backing, dark.backing);
    assert!(mix_sky(&light, &dark, 0.2).pale());
    assert_eq!(mix_sky(&light, &dark, -1.0).stops, light.stops);
    assert_eq!(mix_sky(&light, &dark, 2.0).stops, dark.stops);
    let half = lightness(mix_sky(&light, &dark, 0.5).stops[0]);
    assert!(half < lightness(light.stops[0]) && half > lightness(dark.stops[0]));
}

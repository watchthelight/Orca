// <wtl> project: orca | file: crates/interface/tests/dial.rs | author: watchthelight </wtl>
//! The sun dial's arithmetic against what the TypeScript gives
//! (`node crates/interface/tests/dial-points.mjs`, the clock on UTC), and the few things
//! `apps/desktop/src/lib/dial.test.ts` says in words.

use orca_interface::dial::{
    DAY_MIN, Day, Phase, angle_of, coast, day_of, even_day, follow, minutes_of, phase_of,
    ring_colours, shortest, slow_at, spring_step, sun_shape, wrap_minutes,
};

/// Days from 1970 to a date of the civil calendar (Howard Hinnant's days-from-civil).
fn days_to(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468
}

/// The day of a place on a date, the computer's clock on UTC.
fn day_on(date: &str, latitude: f64, longitude: f64) -> Day {
    let mut parts = date.split('-').map(|part| part.parse::<i64>().unwrap());
    let midnight =
        days_to(parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap()) * 86_400_000;
    day_of((latitude, longitude), |minute| midnight + minute as i64 * 60_000)
}

fn near(ours: f64, theirs: &str, line: &str) {
    let theirs: f64 = theirs.parse().unwrap();
    assert!((ours - theirs).abs() < 1e-6, "{line}: ours {ours}");
}

fn near_or_none(ours: Option<f64>, theirs: &str, line: &str) {
    match ours {
        None => assert_eq!(theirs, "none", "{line}"),
        Some(value) => near(value, theirs, line),
    }
}

#[test]
fn gives_what_the_typescript_gives() {
    let mut day = even_day();
    let mut seen = 0;
    for line in include_str!("dial-points.txt").lines().filter(|line| !line.starts_with('#')) {
        let words: Vec<&str> = line.split(' ').collect();
        let number = |at: usize| words[at].parse::<f64>().unwrap();
        match words[0] {
            "clock" => {
                near(wrap_minutes(number(1)), words[2], line);
                near(angle_of(number(1)), words[3], line);
                near(minutes_of(number(1) / 4.0), words[4], line);
                near(shortest(number(1), 300.0), words[5], line);
            }
            "day" => {
                day = if words[1] == "even" {
                    even_day()
                } else {
                    day_on(words[1], number(2), number(3))
                };
                assert_eq!(day.real(), words[1] != "even");
                let rest = &words[words.len() - 3..];
                near_or_none(day.rise, rest[0], line);
                near_or_none(day.set, rest[1], line);
                near(day.still, rest[2], line);
            }
            "ring" => {
                let ours: Vec<String> = ring_colours(&day)
                    .iter()
                    .map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                    .collect();
                assert_eq!(ours, words[1..], "{line}");
            }
            "at" => {
                near(day.elevation_at(number(1)), words[2], line);
                let phase = match phase_of(&day, number(1)) {
                    Phase::Day => "day",
                    Phase::Golden => "golden",
                    Phase::Dawn => "dawn",
                    Phase::Dusk => "dusk",
                    Phase::Twilight => "twilight",
                    Phase::Night => "night",
                };
                assert_eq!(phase, words[3], "{line}");
            }
            "shape" => {
                let (rays, moon) = sun_shape(number(1));
                near(rays, words[2], line);
                near(moon, words[3], line);
            }
            "spring" => {
                let (at, speed) =
                    spring_step(number(1), number(2), number(3), number(4), number(5));
                near(at, words[6], line);
                near(speed, words[7], line);
            }
            "follow" => near(follow(number(1), number(2), number(3)), words[4], line),
            "slow" => near(slow_at(number(1), number(2)), words[3], line),
            "coast" => {
                let (travel, left) = coast(number(1), number(2));
                near(travel, words[3], line);
                near(left, words[4], line);
            }
            other => panic!("a line of a kind the test does not know: {other}"),
        }
        seen += 1;
    }
    assert_eq!(seen, 105);
}

#[test]
fn has_noon_at_the_top_and_midnight_at_the_bottom() {
    assert_eq!(angle_of(DAY_MIN / 2.0), 0.0);
    assert_eq!(angle_of(0.0), 180.0);
    assert_eq!(minutes_of(90.0), 1080.0);
    assert_eq!(shortest(1430.0, 10.0), 20.0);
    assert_eq!(shortest(10.0, 1430.0), -20.0);
}

#[test]
fn rests_the_sun_in_the_morning_of_the_even_day() {
    let day = even_day();
    assert!(!day.real());
    assert!(day.still > 360.0 && day.still < 720.0);
    assert!((day.elevation_at(day.still) - 7.0).abs() < 1e-9);
}

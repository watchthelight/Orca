// <wtl> project: orca | file: crates/interface/src/dial.rs | author: watchthelight </wtl>
//! The arithmetic of the sun dial in the title bar (docs/design/sun-dial.md). The dial is a
//! clock of one day: noon at the top, midnight at the bottom, the hours running clockwise.
//! Where the sun stands on it is a time of day, and the sky for that time is the live sky's
//! own ([`crate::sky`]) at the elevation the sun has then.
//!
//! This is `apps/desktop/src/lib/dial.ts` in Rust, without the part that painted the ring
//! into a canvas, which belongs to whoever draws. `tests/dial.rs` holds it to what the
//! TypeScript gives.

use crate::sky::{Rgb, SUNRISE_ELEVATION, sky_at};
use crate::sun::sun_position;

/// The minutes of a day, which is once round the dial.
pub const DAY_MIN: f64 = 1440.0;

/// Minutes of the day to one degree of the dial.
const MIN_PER_DEG: f64 = 4.0;

/// A time of day brought into one day: 0 up to, not including, 1440.
pub fn wrap_minutes(minutes: f64) -> f64 {
    ((minutes % DAY_MIN) + DAY_MIN) % DAY_MIN
}

/// Where a time of day is on the dial, in degrees clockwise from the top. Noon is 0.
pub fn angle_of(minutes: f64) -> f64 {
    wrap_minutes(minutes - DAY_MIN / 2.0) / MIN_PER_DEG
}

/// The time of day at a place on the dial, given in degrees clockwise from the top.
pub fn minutes_of(angle: f64) -> f64 {
    wrap_minutes(angle * MIN_PER_DEG + DAY_MIN / 2.0)
}

/// The shorter way round from one time to another, in minutes: from -720 up to 720.
pub fn shortest(from: f64, to: f64) -> f64 {
    let ahead = wrap_minutes(to - from);
    if ahead > DAY_MIN / 2.0 { ahead - DAY_MIN } else { ahead }
}

/// The latitude of the even day. At an equinox the sun stands 50 degrees high at noon there,
/// which is where the live sky is at its brightest.
const EVEN_LATITUDE: f64 = 40.0;

/// The sun's elevation through one day: a real place's, minute by minute, or the even day's.
#[derive(Clone, Debug, PartialEq)]
enum Path {
    Even,
    /// The elevation at every whole minute of the clock's day, 0 to 1440, and what gives the
    /// elevation between them.
    Real {
        place: (f64, f64),
        midnight: std::rc::Rc<[i64]>,
    },
}

/// One day of the sun, as the dial shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    path: Path,
    /// When the sun comes over the horizon, in minutes after midnight. None where it does not.
    pub rise: Option<f64>,
    /// When it goes under. None where it does not.
    pub set: Option<f64>,
    /// The time of the morning at which the sky is the static Sunrise, colour for colour: where
    /// the sun rests on the dial while Sunrise shows. Noon on a day the sun never stands so
    /// high or so low.
    pub still: f64,
}

impl Day {
    /// True for the day of a real place. False for the even day used when no place is set.
    pub fn real(&self) -> bool {
        matches!(self.path, Path::Real { .. })
    }

    /// The sun's elevation in degrees at a time of day.
    pub fn elevation_at(&self, minutes: f64) -> f64 {
        match &self.path {
            Path::Even => {
                let hour_angle =
                    ((wrap_minutes(minutes) - DAY_MIN / 2.0) / MIN_PER_DEG).to_radians();
                (EVEN_LATITUDE.to_radians().cos() * hour_angle.cos()).asin().to_degrees()
            }
            Path::Real { place, midnight } => {
                // The clock's own time that day, to the millisecond, as the TypeScript asks its
                // date for it: an hour the clock skips or repeats falls where the clock puts it.
                let after = (wrap_minutes(minutes) * 60_000.0).round() as i64;
                let whole = (after / 60_000).min(DAY_MIN as i64) as usize;
                sun_position(midnight[whole] + after % 60_000, place.0, place.1).elevation
            }
        }
    }
}

/// The even day: an equinox at 40 degrees north, with the sun up at six, highest at noon and
/// down at six in the evening. It is what the dial turns through when no place is set. It is
/// a model, so the dial marks no sunrise or sunset on it.
pub fn even_day() -> Day {
    let still = DAY_MIN / 2.0
        - (SUNRISE_ELEVATION.to_radians().sin() / EVEN_LATITUDE.to_radians().cos())
            .acos()
            .to_degrees()
            * MIN_PER_DEG;
    Day { path: Path::Even, rise: Some(360.0), set: Some(1080.0), still }
}

/// The day the dial shows for a place (degrees north, degrees east): today there by this
/// computer's clock. `clock` gives the instant, in milliseconds since 1970, at which the
/// computer's clock shows a whole minute of that day, 0 to 1440; the clock belongs to the
/// caller, so that the time zone and its skipped and repeated hours are Windows' own.
pub fn day_of(place: (f64, f64), clock: impl Fn(u32) -> i64) -> Day {
    let midnight: std::rc::Rc<[i64]> = (0..=DAY_MIN as u32).map(clock).collect();
    let mut day =
        Day { path: Path::Real { place, midnight }, rise: None, set: None, still: DAY_MIN / 2.0 };
    let (mut rise, mut set, mut still) = (None, None, None);
    let mut before = day.elevation_at(0.0);
    for minute in 1..=DAY_MIN as u32 {
        // The last minute is the clock's midnight again, which `elevation_at` wraps to 0.
        let here = day.elevation_at(minute as f64);
        if (before < 0.0) != (here < 0.0) {
            // Within one minute the sun's path is as good as straight.
            let crossing = wrap_minutes((minute - 1) as f64 + before / (before - here));
            if here >= 0.0 {
                rise.get_or_insert(crossing);
            } else {
                set.get_or_insert(crossing);
            }
        }
        if before < SUNRISE_ELEVATION && here >= SUNRISE_ELEVATION {
            still.get_or_insert(wrap_minutes(
                (minute - 1) as f64 + (SUNRISE_ELEVATION - before) / (here - before),
            ));
        }
        before = here;
    }
    day.rise = rise;
    day.set = set;
    day.still = still.unwrap_or(DAY_MIN / 2.0);
    day
}

/// How many colours the ring is drawn from: one every 5 degrees, 20 minutes of the day.
const RING_STOPS: u32 = 72;

/// The colours of the dial's ring: at every place on it, the colour the sky has at that time
/// of day, from the top clockwise and back to the top.
pub fn ring_colours(day: &Day) -> Vec<Rgb> {
    (0..=RING_STOPS)
        .map(|i| sky_at(day.elevation_at(minutes_of((i * 360) as f64 / RING_STOPS as f64))).backing)
        .collect()
}

/// The parts of a day the dial names, by the twilight bands the sky is keyed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Day,
    Golden,
    Dawn,
    Dusk,
    Twilight,
    Night,
}

/// The part of the day a time falls in.
pub fn phase_of(day: &Day, minutes: f64) -> Phase {
    let elevation = day.elevation_at(minutes);
    if elevation >= 6.0 {
        Phase::Day
    } else if elevation >= 0.0 {
        Phase::Golden
    } else if elevation >= -6.0 {
        if day.elevation_at(minutes + 1.0) > elevation { Phase::Dawn } else { Phase::Dusk }
    } else if elevation >= -18.0 {
        Phase::Twilight
    } else {
        Phase::Night
    }
}

fn smooth(from: f64, to: f64, value: f64) -> f64 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How the sun itself is drawn at an elevation: how far its rays are out and how far the
/// disc has faded to a crescent, both 0 to 1, changing with every fraction of a degree.
pub fn sun_shape(elevation: f64) -> (f64, f64) {
    (smooth(-4.0, 6.0, elevation), 1.0 - smooth(-12.0, -2.0, elevation))
}

/// A critically damped spring of this response, in seconds, moved on by `dt` seconds: where
/// it is and how fast it goes afterwards. A movement that is turned round keeps the speed it
/// had and never jumps, and it does not swing back.
pub fn spring_step(response: f64, at: f64, speed: f64, target: f64, dt: f64) -> (f64, f64) {
    let omega = (2.0 * std::f64::consts::PI) / response;
    let away = at - target;
    let drift = speed + omega * away;
    let decay = (-omega * dt).exp();
    (target + (away + drift * dt) * decay, (drift - omega * (away + drift * dt)) * decay)
}

/// How quickly a sun that was let go while moving loses its speed: the time, in seconds, in
/// which the speed falls to 37 percent.
pub const COAST_S: f64 = 0.28;

/// How closely the sun keeps to the hand that turns it, in seconds: the time in which what
/// lies between them falls to about a third.
pub const FOLLOW_S: f64 = 0.08;

/// How much longer the sun takes to follow a hand that is nearer the middle than the ring is,
/// up to four times.
pub fn slow_at(radius: f64, ring: f64) -> f64 {
    (ring / radius.max(1.0)).clamp(1.0, 4.0)
}

/// A sun that follows the hand: how far it goes in `dt` seconds toward a place `left` minutes
/// of the day away. The last twentieth of a minute is closed in one step.
pub fn follow(left: f64, dt: f64, slow: f64) -> f64 {
    if left.abs() < 0.05 {
        return left;
    }
    left * (1.0 - (-dt / (FOLLOW_S * slow)).exp())
}

/// A sun let go at `speed`, `dt` seconds on: how far it went and the speed it has left.
pub fn coast(speed: f64, dt: f64) -> (f64, f64) {
    let left = (-dt / COAST_S).exp();
    (speed * COAST_S * (1.0 - left), speed * left)
}

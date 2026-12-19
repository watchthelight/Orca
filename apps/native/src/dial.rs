// <wtl> project: orca | file: apps/native/src/dial.rs | author: watchthelight </wtl>
//! The sun dial's hand (chrome/Sundial.svelte, lib/livesky.ts): what moves the sun on the ring
//! and the sky with it. The sun can be taken and turned, let go with the speed it had, sent to
//! a place on the ring, stepped by the keys, and given back to where the real sun is. The
//! arithmetic is the interface crate's (`orca_interface::dial`); this is the script's state
//! machine, with no window in it, so that its rules can be tested.
//!
//! The sky is kept at the time the sun stands at: while the sun is under way that time is
//! `hand` (not kept), when it stops it is kept as `sky.held`, and when it is given back the
//! kept time is cleared. The dial says what to keep in [`Effects`]; the shell keeps it.

use std::time::Instant;

use orca_interface::dial::{
    DAY_MIN, FOLLOW_S, coast, follow, minutes_of, shortest, slow_at, spring_step, wrap_minutes,
};
use orca_interface::motion::SPRING_SMOOTH;
use orca_interface::sundial::{BUTTON, Opening, SIZE};

/// The middle line of the ring the sun rides on (`RING` in the script).
const RING: f64 = 106.0;
/// A press nearer the middle than this takes nothing: a hair's breadth would be half a day.
const DEAD: f64 = 14.0;
/// A press on the ring away from the sun sends the sun there between these radii.
const RING_NEAR: f64 = 90.0;
const RING_FAR: f64 = 122.0;
/// Noon, where Home sends the sun.
const NOON: f64 = DAY_MIN / 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moving {
    Rest,
    Hand,
    Settle,
    Coast,
    Travel,
}

/// What the sky is at when nothing moves the sun: a time kept, the real sun's, or the static
/// Sunrise's (`sky.minutes ?? sky.day.still`).
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    pub held: Option<f64>,
    /// The sky follows the real sun: it is on and there is a place.
    pub follows: bool,
    /// The time of day on this computer's clock, with its seconds.
    pub now: f64,
    /// Where the sun rests while the static Sunrise shows.
    pub still: f64,
}

impl Rest {
    pub fn minutes(&self) -> f64 {
        match (self.held, self.follows) {
            (Some(held), _) => held,
            (None, true) => self.now,
            (None, false) => self.still,
        }
    }
}

/// What the shell is to keep: the time the sun stopped at, or that the sky is given back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effects {
    pub hold: Option<f64>,
    pub release: bool,
}

impl Effects {
    fn merge(&mut self, other: Effects) {
        if other.hold.is_some() || other.release {
            *self = other;
        }
    }
}

/// How the keys move the sun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Forward,
    Back,
    HourForward,
    HourBack,
    Noon,
    Midnight,
}

/// Where the face of the panel is and how large it is drawn, as read when a press begins.
#[derive(Clone, Copy, Debug)]
struct Face {
    x: f32,
    y: f32,
    /// The face's own pixels to the window's, inverted: the ring's radius is counted in the
    /// face's own.
    k: f64,
}

#[derive(Debug)]
pub struct Dial {
    pub open: bool,
    opening: Opening,
    /// How far the button has become the panel, as drawn.
    pub p: f32,
    /// The time of day the sun stands at on the dial.
    pub minutes: f64,
    moving: Moving,
    /// Where a sent sun is, counted on without wrapping, and where it goes.
    way: f64,
    goal: f64,
    /// Minutes of the day per second, while the sun moves by itself.
    speed: f64,
    /// Where the hand has the sun, counted on without wrapping. The sun follows on every frame.
    aim: f64,
    /// How much longer the sun takes to follow a hand nearer the middle than the ring.
    slow: f64,
    /// How far round the hand took hold of the sun from its middle, in degrees.
    grip: f64,
    /// A sun that arrives somewhere is given back to the sky there, not kept.
    then_release: bool,
    /// The time the sky is at while the sun is under way. Not kept until it is let go.
    pub hand: Option<f64>,
    face: Face,
    /// A frame loop is running: the opening or the sun is not at rest.
    running: bool,
    last: Option<Instant>,
}

impl Default for Dial {
    fn default() -> Self {
        Self {
            open: false,
            opening: Opening::default(),
            p: 0.0,
            minutes: NOON,
            moving: Moving::Rest,
            way: 0.0,
            goal: 0.0,
            speed: 0.0,
            aim: 0.0,
            slow: 1.0,
            grip: 0.0,
            then_release: false,
            hand: None,
            face: Face { x: 0.0, y: 0.0, k: 1.0 },
            running: false,
            last: None,
        }
    }
}

/// The face's size as drawn against its own, for a panel `p` open (`scale` in the script).
pub fn grown(p: f32) -> f32 {
    BUTTON / SIZE + (1.0 - BUTTON / SIZE) * p
}

impl Dial {
    /// Whether frames are wanted now: the panel is opening or closing, or the sun is moving.
    pub fn running(&self) -> bool {
        self.running
    }

    /// Whether the sun was moved off what the sky would show by itself.
    pub fn apart(&self, held: bool) -> bool {
        held || self.moving != Moving::Rest
    }

    /// The sun is under the hand or on its own way: the time the sky is shown at is the sun's.
    pub fn moving(&self) -> bool {
        self.moving != Moving::Rest
    }

    /// The sun rests where the sky puts it (a reading of the sky came in).
    pub fn sync(&mut self, rest: Rest) {
        if self.moving == Moving::Rest {
            self.minutes = rest.minutes();
        }
    }

    fn run(&mut self) {
        if !self.running {
            self.running = true;
            // The first refresh may be only a few milliseconds away.
            self.last = Some(Instant::now());
        }
    }

    /// Opens or closes the panel (`show`).
    pub fn show(&mut self, wanted: bool, reduced: bool) {
        if self.open == wanted {
            return;
        }
        self.open = wanted;
        if reduced {
            self.p = self.opening.jump(wanted);
        } else {
            self.run();
        }
    }

    /// Animation effects were switched off during a turn. Keep a held sun under
    /// the pointer and let a thrown sun stop where it is.
    pub fn finish_motion(&mut self) -> Effects {
        self.running = false;
        self.last = None;
        self.p = self.opening.jump(self.open);
        match self.moving {
            Moving::Travel => self.send(self.goal, self.then_release, true),
            Moving::Coast => self.rest(),
            Moving::Hand | Moving::Settle => {
                self.turn(self.aim - self.way);
                self.way = self.aim;
                if self.moving == Moving::Settle {
                    return self.rest();
                }
                Effects::default()
            }
            Moving::Rest => Effects::default(),
        }
    }

    /// One frame (`step`): the opening, then what moves the sun. Whether another is wanted,
    /// and what to keep.
    pub fn frame(&mut self, now: Instant) -> Effects {
        let mut out = Effects::default();
        if !self.running {
            return out;
        }
        let dt = self
            .last
            .map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f64().min(0.05));
        self.last = Some(now);
        let mut busy = false;
        let (p, opening) = self.opening.step(self.open, dt);
        self.p = p;
        busy |= opening;
        match self.moving {
            Moving::Hand | Moving::Settle => {
                let go = follow(self.aim - self.way, dt, self.slow);
                self.way = if go == self.aim - self.way { self.aim } else { self.way + go };
                if go != 0.0 {
                    self.turn(go);
                }
                if self.way != self.aim {
                    busy = true;
                } else if self.moving == Moving::Settle {
                    out.merge(self.rest());
                }
            }
            Moving::Coast => {
                let (travel, left) = coast(self.speed, dt);
                self.speed = left;
                self.turn(travel);
                // Under two degrees a second, four pixels of the ring, nothing is seen to move.
                if self.speed.abs() < 8.0 {
                    out.merge(self.rest());
                } else {
                    busy = true;
                }
            }
            Moving::Travel => {
                let before = self.way;
                (self.way, self.speed) =
                    spring_step(SPRING_SMOOTH.response, self.way, self.speed, self.goal, dt);
                if (self.way - self.goal).abs() < 0.2 && self.speed.abs() < 4.0 {
                    self.way = self.goal;
                }
                self.turn(self.way - before);
                if self.way == self.goal {
                    out.merge(self.arrive());
                } else {
                    busy = true;
                }
            }
            Moving::Rest => {}
        }
        if !busy {
            self.running = false;
            self.last = None;
        }
        out
    }

    /// Moves the sun on by some minutes of the day, and the sky with it.
    fn turn(&mut self, by: f64) {
        self.minutes = wrap_minutes(self.minutes + by);
        self.hand = Some(self.minutes);
    }

    /// The sun stops where it is, and the sky stays at that time.
    fn rest(&mut self) -> Effects {
        self.moving = Moving::Rest;
        self.speed = 0.0;
        self.hand = None;
        Effects { hold: Some(self.minutes), release: false }
    }

    fn arrive(&mut self) -> Effects {
        self.speed = 0.0;
        if self.then_release {
            self.then_release = false;
            self.moving = Moving::Rest;
            self.hand = None;
            Effects { hold: None, release: true }
        } else {
            self.rest()
        }
    }

    /// Sends the sun the shorter way round to a time of day (`send`). With `release` the sky
    /// is given back there; without it the sky is held at that time.
    pub fn send(&mut self, to: f64, release: bool, reduced: bool) -> Effects {
        self.then_release = release;
        if reduced {
            self.minutes = wrap_minutes(to);
            self.hand = Some(self.minutes);
            return self.arrive();
        }
        // A sun that was already moving keeps its speed and bends toward the new place.
        if !matches!(self.moving, Moving::Coast | Moving::Travel) {
            self.speed = 0.0;
        }
        self.way = self.minutes;
        self.goal = self.minutes + shortest(self.minutes, to);
        self.moving = Moving::Travel;
        self.run();
        Effects::default()
    }

    /// Where the face is in the window and how large it is drawn, from where the panel's top
    /// right corner is. Read once for a press, not for every move after it.
    pub fn measure(&mut self, corner: (f32, f32)) {
        let g = grown(self.p);
        let size = SIZE;
        // The face is scaled about the panel's top right corner.
        self.face = Face {
            x: corner.0 - (size / 2.0) * g,
            y: corner.1 + (size / 2.0) * g,
            k: 1.0 / f64::from(g),
        };
    }

    /// Where a pointer is on the dial, in degrees clockwise from the top, and how far from
    /// the middle in the face's own pixels. None in the very middle.
    fn angle_at(&self, pointer: (f32, f32)) -> Option<(f64, f64)> {
        let dx = f64::from(pointer.0 - self.face.x);
        let dy = f64::from(pointer.1 - self.face.y);
        let radius = dx.hypot(dy) * self.face.k;
        if radius < DEAD {
            return None;
        }
        Some((dx.atan2(-dy).to_degrees(), radius))
    }

    /// The sun was pressed (`take`). `covered`: behind a cover the sun is not to be taken.
    pub fn take(&mut self, corner: (f32, f32), pointer: (f32, f32), covered: bool) -> bool {
        if !self.open || covered || self.p < 0.95 {
            return false;
        }
        self.measure(corner);
        let Some((angle, _)) = self.angle_at(pointer) else { return false };
        self.then_release = false;
        self.speed = 0.0;
        self.moving = Moving::Hand;
        self.grip = angle - orca_interface::dial::angle_of(self.minutes);
        self.way = self.minutes;
        self.aim = self.minutes;
        self.slow = 1.0;
        true
    }

    /// The hand moved: where it has the sun now. The sun goes there on the frames that follow,
    /// so the sky changes once a frame however often the pointer reports.
    pub fn drag(&mut self, pointer: (f32, f32), reduced: bool) {
        if self.moving != Moving::Hand {
            return;
        }
        let Some((angle, radius)) = self.angle_at(pointer) else { return };
        self.aim += shortest(self.aim, minutes_of(angle - self.grip));
        self.slow = slow_at(radius, RING);
        if reduced {
            // With less motion asked for the sun is where the hand is, with no way between.
            let by = self.aim - self.way;
            self.way = self.aim;
            if by != 0.0 {
                self.turn(by);
            }
        } else {
            self.run();
        }
    }

    /// The hand let go (`letGo`): put down, or thrown.
    pub fn let_go(&mut self, reduced: bool) -> Effects {
        if self.moving != Moving::Hand {
            return Effects::default();
        }
        // The speed the sun has on its way to the hand, in minutes of the day per second: at a
        // steady turn it is the hand's own.
        let thrown = (self.aim - self.way) / (FOLLOW_S * self.slow);
        // Slower than 10 degrees a second it was put down, not thrown. Never faster than twice
        // round in a second.
        if thrown.abs() < 40.0 || reduced {
            self.moving = Moving::Settle;
            if reduced {
                return self.rest();
            }
        } else {
            self.speed = thrown.clamp(-2.0 * DAY_MIN, 2.0 * DAY_MIN);
            self.moving = Moving::Coast;
        }
        self.run();
        Effects::default()
    }

    /// A press on the ring away from the sun sends the sun there (`pressRing`).
    pub fn press_ring(
        &mut self,
        corner: (f32, f32),
        pointer: (f32, f32),
        covered: bool,
        reduced: bool,
    ) -> Option<Effects> {
        if !self.open || covered || self.p < 0.95 {
            return None;
        }
        self.measure(corner);
        let (angle, radius) = self.angle_at(pointer)?;
        if !(RING_NEAR..=RING_FAR).contains(&radius) {
            return None;
        }
        Some(self.send(minutes_of(angle), false, reduced))
    }

    /// A key on the sun (`key`): ten minutes, an hour, noon or midnight, on the ten.
    pub fn key(&mut self, press: Press, covered: bool, reduced: bool) -> Effects {
        if covered {
            return Effects::default();
        }
        let by = match press {
            Press::Forward => 10.0,
            Press::Back => -10.0,
            Press::HourForward => 60.0,
            Press::HourBack => -60.0,
            Press::Noon => return self.send(NOON, false, reduced),
            Press::Midnight => return self.send(0.0, false, reduced),
        };
        // A key that is held sends the sun on from where it was last sent to.
        let from =
            if self.moving == Moving::Travel { wrap_minutes(self.goal) } else { self.minutes };
        self.send(wrap_minutes(((from + by) / 10.0).round() * 10.0), false, reduced)
    }

    /// Gives the sun back (`giveBack`): it goes to where the real sun is, or to where it rests
    /// for the static Sunrise, and the sky is let go there.
    pub fn give_back(&mut self, rest: Rest, reduced: bool) -> Effects {
        let to = if rest.follows { rest.now } else { rest.still };
        self.send(to, true, reduced)
    }

    /// A cover came while the sun was under way: it is put down where it is.
    pub fn covered(&mut self) -> Effects {
        self.then_release = false;
        if self.moving == Moving::Rest { Effects::default() } else { self.rest() }
    }
}

/// Where the panel's top right corner is in the window, from where the sun's box is (its
/// middle) while the sun stands at `minutes` and the panel is `p` open.
pub fn corner_from_sun(middle: (f32, f32), minutes: f64, p: f32) -> (f32, f32) {
    let (x, y, _) = orca_interface::sundial::sun_place(minutes, p);
    (middle.0 - x + SIZE, middle.1 - y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Runs frames at 60 a second until the dial stops wanting them, and gives what it asked
    /// to keep. At most `limit` frames.
    fn run_out(dial: &mut Dial, limit: usize) -> (Effects, usize) {
        let mut at = Instant::now();
        let mut out = Effects::default();
        let mut frames = 0;
        while dial.running() && frames < limit {
            at += Duration::from_micros(16_667);
            out.merge(dial.frame(at));
            frames += 1;
        }
        (out, frames)
    }

    /// A dial with the sun at a time of day.
    fn at(minutes: f64) -> Dial {
        Dial { minutes, ..Dial::default() }
    }

    fn open(dial: &mut Dial) {
        dial.show(true, false);
        run_out(dial, 600);
        assert!((dial.p - 1.0).abs() < 1e-6, "the panel opens: {}", dial.p);
    }

    #[test]
    fn the_panel_opens_and_closes_on_the_spring_and_then_asks_for_no_more_frames() {
        let mut dial = Dial::default();
        assert!(!dial.running());
        dial.show(true, false);
        assert!(dial.running());
        let (_, frames) = run_out(&mut dial, 600);
        assert!(frames > 5 && frames < 120, "{frames}");
        assert_eq!(dial.p, 1.0);
        assert!(!dial.running(), "nothing moves: no frames");
        dial.show(false, false);
        run_out(&mut dial, 600);
        assert_eq!(dial.p, 0.0);
    }

    #[test]
    fn first_step_uses_the_actual_interval_even_on_fast_displays() {
        for hz in [60, 90, 120, 144, 165, 240] {
            let mut dial = Dial::default();
            dial.show(true, false);
            let start = dial.last.expect("start of press");
            let dt = Duration::from_secs_f64(1.0 / f64::from(hz));
            dial.frame(start + dt);
            let expected = Opening::after(true, dt.as_secs_f64() * 1000.0);
            assert!((dial.p - expected).abs() < 0.00001);
            dial.frame(start + dt * 2);
            assert!(dial.p > expected);
        }
    }

    #[test]
    fn reducing_motion_midway_keeps_the_grip_and_stops_a_throw() {
        let mut dial = at(1430.0);
        dial.moving = Moving::Hand;
        dial.way = 1430.0;
        dial.aim = 1450.0;
        dial.run();
        assert_eq!(dial.finish_motion(), Effects::default());
        assert_eq!(dial.hand, Some(10.0));
        assert_eq!(dial.moving, Moving::Hand);
        assert_eq!(dial.let_go(true).hold, Some(10.0));
        dial.moving = Moving::Coast;
        dial.speed = 600.0;
        dial.run();
        assert_eq!(dial.finish_motion().hold, Some(10.0));
        assert!(!dial.running());
        assert_eq!(dial.speed, 0.0);
    }

    #[test]
    fn less_motion_opens_at_once() {
        let mut dial = Dial::default();
        dial.show(true, true);
        assert_eq!(dial.p, 1.0);
        assert!(!dial.running());
    }

    #[test]
    fn a_key_sends_the_sun_ten_minutes_on_and_keeps_that_time() {
        let mut dial = Dial::default();
        open(&mut dial);
        dial.minutes = 400.0;
        assert_eq!(dial.key(Press::Forward, false, false), Effects::default());
        let (effects, _) = run_out(&mut dial, 600);
        assert!((effects.hold.unwrap_or(0.0) - 410.0).abs() < 1e-6, "{effects:?}");
        assert!(!effects.release);
        assert_eq!(dial.hand, None);
        // Held keys go on from where the sun was last sent to, on the ten.
        dial.key(Press::HourForward, false, false);
        dial.key(Press::HourForward, false, false);
        let (effects, _) = run_out(&mut dial, 600);
        assert!((effects.hold.unwrap_or(0.0) - 530.0).abs() < 1e-6, "{effects:?}");
    }

    #[test]
    fn home_and_end_send_the_sun_to_noon_and_midnight() {
        let mut dial = at(100.0);
        let effects = dial.key(Press::Noon, false, true);
        assert_eq!((effects.hold, dial.minutes), (Some(720.0), 720.0));
        let effects = dial.key(Press::Midnight, false, true);
        assert_eq!((effects.hold, dial.minutes), (Some(0.0), 0.0));
    }

    #[test]
    fn keys_do_nothing_behind_a_cover() {
        let mut dial = at(100.0);
        assert_eq!(dial.key(Press::Forward, true, true), Effects::default());
        assert_eq!(dial.minutes, 100.0);
    }

    #[test]
    fn the_sun_goes_the_short_way_round_midnight() {
        let mut dial = at(1430.0);
        dial.key(Press::Forward, false, true);
        assert_eq!(dial.minutes, 0.0);
    }

    #[test]
    fn giving_the_sun_back_releases_the_sky_where_the_real_sun_is() {
        let mut dial = at(100.0);
        let rest = Rest { held: Some(100.0), follows: true, now: 600.0, still: 400.0 };
        let effects = dial.give_back(rest, true);
        assert!(effects.release && effects.hold.is_none());
        assert_eq!(dial.minutes, 600.0);
        // Without a sun to follow it goes to where the static Sunrise rests.
        let rest = Rest { follows: false, ..rest };
        let effects = dial.give_back(rest, true);
        assert!(effects.release);
        assert_eq!(dial.minutes, 400.0);
    }

    #[test]
    fn a_sun_given_back_on_the_spring_arrives_and_lets_the_sky_go() {
        let mut dial = at(100.0);
        let rest = Rest { held: Some(100.0), follows: false, now: 0.0, still: 300.0 };
        assert_eq!(dial.give_back(rest, false), Effects::default());
        assert!(dial.running());
        let (effects, _) = run_out(&mut dial, 600);
        assert!(effects.release);
        assert!((dial.minutes - 300.0).abs() < 1e-6);
    }

    #[test]
    fn a_press_on_the_sun_takes_it_and_a_press_in_the_middle_takes_nothing() {
        let mut dial = Dial::default();
        open(&mut dial);
        // The panel's corner at (300, 0): the face's middle is 140 left and 140 down.
        let corner = (300.0, 0.0);
        assert!(!dial.take(corner, (160.0, 140.0), false), "the very middle");
        assert!(!dial.take(corner, (160.0, 20.0), true), "behind a cover");
        dial.minutes = 720.0;
        assert!(dial.take(corner, (160.0, 20.0), false), "at the top of the ring");
        assert!(dial.moving());
    }

    #[test]
    fn a_hand_turns_the_sun_with_it_and_a_slow_hand_puts_it_down() {
        let mut dial = Dial::default();
        open(&mut dial);
        dial.minutes = 720.0;
        let corner = (300.0, 0.0);
        assert!(dial.take(corner, (160.0, 34.0), false));
        // The hand goes a quarter turn clockwise, to the right of the middle.
        dial.drag((160.0 + 106.0, 140.0), false);
        assert!(dial.running());
        let mut at = Instant::now();
        // Frames that follow the hand; it is held still at the end, so the sun is put down.
        for _ in 0..30 {
            at += Duration::from_micros(16_667);
            dial.frame(at);
        }
        let effects = dial.let_go(false);
        assert_eq!(effects, Effects::default());
        let (effects, _) = run_out(&mut dial, 600);
        let held = effects.hold.expect("the sun stops and the time is kept");
        // A quarter of the day further than noon: 18:00.
        assert!((held - 1080.0).abs() < 1.0, "{held}");
        assert_eq!(dial.hand, None);
    }

    #[test]
    fn a_hand_that_lets_go_fast_throws_the_sun_which_slows_and_stops() {
        let mut dial = Dial::default();
        open(&mut dial);
        dial.minutes = 720.0;
        let corner = (300.0, 0.0);
        assert!(dial.take(corner, (160.0, 34.0), false));
        let mut at = Instant::now();
        // The hand keeps going round: each frame its place is a little further on.
        for step in 1..=20 {
            let angle = f64::from(step) * 12.0_f64.to_radians();
            let pointer =
                (160.0 + (106.0 * angle.sin()) as f32, 140.0 - (106.0 * angle.cos()) as f32);
            dial.drag(pointer, false);
            at += Duration::from_micros(16_667);
            dial.frame(at);
        }
        dial.let_go(false);
        assert!(dial.moving());
        let (effects, frames) = run_out(&mut dial, 2000);
        assert!(effects.hold.is_some(), "it came to rest");
        assert!(frames < 600, "{frames}");
        assert!(!dial.running());
    }

    #[test]
    fn a_press_on_the_ring_sends_the_sun_there() {
        let mut dial = Dial::default();
        open(&mut dial);
        dial.minutes = 720.0;
        let corner = (300.0, 0.0);
        // At the bottom of the ring: midnight.
        let sent = dial.press_ring(corner, (160.0, 140.0 + 106.0), false, true);
        assert_eq!(sent.map(|effects| effects.hold), Some(Some(0.0)));
        // Off the ring nothing is sent.
        assert!(dial.press_ring(corner, (160.0, 140.0 + 60.0), false, true).is_none());
    }

    #[test]
    fn a_cover_that_comes_puts_a_moving_sun_down_where_it_is() {
        let mut dial = at(100.0);
        dial.key(Press::HourForward, false, false);
        assert!(dial.moving());
        let effects = dial.covered();
        assert_eq!(effects.hold, Some(100.0));
        assert!(!dial.moving());
    }

    #[test]
    fn the_sun_rests_where_the_sky_puts_it_unless_it_is_moving() {
        let mut dial = Dial::default();
        let rest = Rest { held: None, follows: false, now: 0.0, still: 360.0 };
        dial.sync(rest);
        assert_eq!(dial.minutes, 360.0);
        dial.key(Press::Forward, false, false);
        dial.sync(Rest { held: Some(0.0), ..rest });
        assert_eq!(dial.minutes, 360.0, "a moving sun is not moved by a reading");
    }
}

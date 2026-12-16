// <wtl> project: orca | file: crates/ui/src/anim.rs | author: watchthelight </wtl>
//! Transitions, as CSS runs them: a value that is told a new target goes there over a
//! duration along a curve, starting from wherever it is at that moment, so a transition that
//! is turned round on the way never jumps. A screen asks for each animated value by a key on
//! every frame it builds; the window keeps drawing frames while any of them is on its way.

use std::collections::HashMap;
use std::time::Instant;

/// What a box, a value or a control is known by from one frame to the next.
pub type Key = u64;

/// A key made from a name, the same every time (FNV-1a).
pub const fn key(name: &str) -> Key {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut at = 0;
    while at < bytes.len() {
        hash ^= bytes[at] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        at += 1;
    }
    hash
}

/// A key made from another and a number: the rows of a list, the parts of a control.
pub const fn sub(parent: Key, part: u64) -> Key {
    (parent ^ part.wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_mul(0x0100_0000_01b3)
}

#[derive(Clone, Copy, Debug)]
struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    /// Seconds.
    duration: f32,
    /// Seconds the change waits before it starts (`transition-delay`).
    delay: f32,
    curve: fn(f32) -> f32,
}

impl Tween {
    fn at(&self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32() - self.delay;
        if elapsed <= 0.0 {
            return (self.from, true);
        }
        if self.duration <= 0.0 || elapsed >= self.duration {
            return (self.to, false);
        }
        let t = (self.curve)(elapsed / self.duration);
        (self.from + (self.to - self.from) * t, true)
    }
}

/// The values on their way, by key.
#[derive(Debug)]
pub struct Tweens {
    running: HashMap<Key, Tween>,
    settled: HashMap<Key, f32>,
    now: Instant,
    moving: bool,
    /// Whoever asked Windows for less motion gets every change at once.
    pub reduced: bool,
}

impl Default for Tweens {
    fn default() -> Self {
        Self {
            running: HashMap::new(),
            settled: HashMap::new(),
            now: Instant::now(),
            moving: false,
            reduced: false,
        }
    }
}

/// A straight line from 0 to 1, for a curve that is not eased.
pub fn linear(t: f32) -> f32 {
    t
}

impl Tweens {
    /// Begins a frame at this moment.
    pub fn frame(&mut self, now: Instant) {
        self.now = now;
        self.moving = false;
    }

    /// Whether a value asked for in this frame is still on its way: another frame is needed.
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// The value under `key`, going to `target` over `ms` along `curve`. A key seen for the
    /// first time starts at its target.
    pub fn to(&mut self, key: Key, target: f32, ms: f32, curve: fn(f32) -> f32) -> f32 {
        self.to_after(key, target, ms, 0.0, curve)
    }

    /// The same with a wait before the change begins.
    pub fn to_after(
        &mut self,
        key: Key,
        target: f32,
        ms: f32,
        delay_ms: f32,
        curve: fn(f32) -> f32,
    ) -> f32 {
        let now = self.now;
        let (ms, delay_ms) = if self.reduced { (0.0, 0.0) } else { (ms, delay_ms) };
        let current = match self.running.get(&key) {
            Some(tween) => {
                if tween.to == target {
                    let (value, going) = tween.at(now);
                    if going {
                        self.moving = true;
                    } else {
                        self.running.remove(&key);
                        self.settled.insert(key, value);
                    }
                    return value;
                }
                tween.at(now).0
            }
            None => match self.settled.get(&key) {
                Some(&value) if value == target => return value,
                Some(&value) => value,
                None => {
                    self.settled.insert(key, target);
                    return target;
                }
            },
        };
        let tween = Tween {
            from: current,
            to: target,
            start: now,
            duration: ms / 1000.0,
            delay: delay_ms / 1000.0,
            curve,
        };
        let (value, going) = tween.at(now);
        if going {
            self.running.insert(key, tween);
            self.settled.remove(&key);
            self.moving = true;
        } else {
            self.running.remove(&key);
            self.settled.insert(key, value);
        }
        value
    }

    /// Puts a value where it is told, with no transition.
    pub fn set(&mut self, key: Key, value: f32) {
        self.running.remove(&key);
        self.settled.insert(key, value);
    }

    /// The value under a key as it stands, if it has one.
    pub fn get(&self, key: Key) -> Option<f32> {
        self.running
            .get(&key)
            .map(|tween| tween.at(self.now).0)
            .or_else(|| self.settled.get(&key).copied())
    }
}

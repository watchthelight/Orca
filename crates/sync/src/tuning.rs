// <wtl> project: orca | file: crates/sync/src/tuning.rs | author: watchthelight </wtl>
//! The numbers that decide how tightly a player is held to the timeline.
//!
//! The starting values come from what was measured in G0 on the two players
//! (docs/research/provider-capabilities.md): a seek takes 30 to 129 ms to show, a start about
//! 40 ms plus the player's own buffer. They are starting values. The live tests of G4 replace
//! them, and docs/architecture/synchronization.md says which numbers have been confirmed.

use serde::{Deserialize, Serialize};

/// A named set of values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    /// The default: corrects what can be heard, leaves the rest alone.
    Balanced,
    /// Corrects sooner and more often. Each correction is a short break in the sound.
    Precision,
    /// Corrects late and seldom. The two sides may be further apart for longer.
    Smooth,
    /// Values the listener set by hand.
    Custom,
}

/// The least and most a value may be, and the step a control moves it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Limit {
    /// Smallest allowed value.
    pub least: i64,
    /// Largest allowed value.
    pub most: i64,
    /// Step of the control.
    pub step: i64,
}

impl Limit {
    const fn new(least: i64, most: i64, step: i64) -> Self {
        Self { least, most, step }
    }

    fn hold(self, value: i64) -> i64 {
        value.clamp(self.least, self.most)
    }
}

/// The allowed range of every value in [`Tuning`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Limits {
    /// See [`Tuning::clock_interval_ms`].
    pub clock_interval_ms: Limit,
    /// See [`Tuning::clock_window`].
    pub clock_window: Limit,
    /// See [`Tuning::observe_interval_ms`].
    pub observe_interval_ms: Limit,
    /// See [`Tuning::deadband_ms`].
    pub deadband_ms: Limit,
    /// See [`Tuning::threshold_ms`].
    pub threshold_ms: Limit,
    /// See [`Tuning::cooldown_ms`].
    pub cooldown_ms: Limit,
    /// See [`Tuning::start_lead_ms`].
    pub start_lead_ms: Limit,
    /// See [`Tuning::corrections_per_minute`].
    pub corrections_per_minute: Limit,
    /// See [`Tuning::offset_ms`].
    pub offset_ms: Limit,
}

/// The ranges the settings screen offers and [`Tuning::clamped`] enforces.
pub const LIMITS: Limits = Limits {
    clock_interval_ms: Limit::new(250, 5000, 250),
    clock_window: Limit::new(4, 64, 1),
    observe_interval_ms: Limit::new(100, 2000, 50),
    deadband_ms: Limit::new(10, 200, 5),
    threshold_ms: Limit::new(40, 1000, 10),
    cooldown_ms: Limit::new(1000, 60_000, 500),
    start_lead_ms: Limit::new(200, 3000, 50),
    corrections_per_minute: Limit::new(1, 20, 1),
    offset_ms: Limit::new(-1000, 1000, 5),
};

/// How one side keeps its player on the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    /// Time between clock exchanges with the host, in milliseconds.
    pub clock_interval_ms: u32,
    /// How many clock exchanges the estimate is chosen from.
    pub clock_window: u32,
    /// Time between two comparisons of the player with the timeline, in milliseconds.
    pub observe_interval_ms: u32,
    /// A position error up to this size counts as in sync, in milliseconds. Once a correction
    /// is wanted, it stays wanted until the error is back under this.
    pub deadband_ms: u32,
    /// A position error above this size is corrected with a seek, in milliseconds.
    pub threshold_ms: u32,
    /// The least time between two corrections, in milliseconds. It doubles, up to four times,
    /// while corrections keep being needed.
    pub cooldown_ms: u32,
    /// How far ahead the host sets the moment a track starts, in milliseconds. Both sides need
    /// the time to hear of it and to tell their players.
    pub start_lead_ms: u32,
    /// The most corrections in any one minute.
    pub corrections_per_minute: u32,
    /// Shifts this side against the timeline by hand, in milliseconds. Positive plays later.
    /// It makes up for what cannot be measured: the time between the position a player reports
    /// and the sound that leaves the speakers.
    pub offset_ms: i32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self::BALANCED
    }
}

impl Tuning {
    /// The default values.
    pub const BALANCED: Self = Self {
        clock_interval_ms: 1000,
        clock_window: 16,
        observe_interval_ms: 500,
        deadband_ms: 40,
        threshold_ms: 120,
        cooldown_ms: 8000,
        start_lead_ms: 600,
        corrections_per_minute: 4,
        offset_ms: 0,
    };

    /// Tighter: sooner and more frequent corrections.
    pub const PRECISION: Self = Self {
        observe_interval_ms: 250,
        deadband_ms: 25,
        threshold_ms: 70,
        cooldown_ms: 4000,
        start_lead_ms: 800,
        corrections_per_minute: 8,
        ..Self::BALANCED
    };

    /// Looser: fewer breaks in the sound.
    pub const SMOOTH: Self = Self {
        observe_interval_ms: 1000,
        deadband_ms: 80,
        threshold_ms: 250,
        cooldown_ms: 15_000,
        corrections_per_minute: 2,
        ..Self::BALANCED
    };

    /// The values of a preset. `Custom` has none of its own and gives the default.
    pub const fn preset(preset: Preset) -> Self {
        match preset {
            Preset::Balanced | Preset::Custom => Self::BALANCED,
            Preset::Precision => Self::PRECISION,
            Preset::Smooth => Self::SMOOTH,
        }
    }

    /// Which preset these values are. The hand-set shift is left out of the comparison, because
    /// it belongs to the listener's equipment and not to a preset.
    pub fn which(&self) -> Preset {
        let plain = Self { offset_ms: 0, ..*self };
        [Preset::Balanced, Preset::Precision, Preset::Smooth]
            .into_iter()
            .find(|preset| Self::preset(*preset) == plain)
            .unwrap_or(Preset::Custom)
    }

    /// The same values, each brought inside its allowed range, with the deadband below the
    /// threshold.
    pub fn clamped(self) -> Self {
        let within =
            |limit: Limit, value: u32| u32::try_from(limit.hold(i64::from(value))).unwrap_or(value);
        let threshold_ms = within(LIMITS.threshold_ms, self.threshold_ms);
        Self {
            clock_interval_ms: within(LIMITS.clock_interval_ms, self.clock_interval_ms),
            clock_window: within(LIMITS.clock_window, self.clock_window),
            observe_interval_ms: within(LIMITS.observe_interval_ms, self.observe_interval_ms),
            deadband_ms: within(LIMITS.deadband_ms, self.deadband_ms).min(threshold_ms / 2),
            threshold_ms,
            cooldown_ms: within(LIMITS.cooldown_ms, self.cooldown_ms),
            start_lead_ms: within(LIMITS.start_lead_ms, self.start_lead_ms),
            corrections_per_minute: within(
                LIMITS.corrections_per_minute,
                self.corrections_per_minute,
            ),
            offset_ms: i32::try_from(LIMITS.offset_ms.hold(i64::from(self.offset_ms))).unwrap_or(0),
        }
    }

    /// How many comparisons in a row a decision rests on. They cover about a second, so that a
    /// player falling out of step is noticed within two.
    pub fn confirmations(&self) -> usize {
        let per_second = 1000usize.div_ceil(self.observe_interval_ms.max(1) as usize);
        (per_second + 1).clamp(2, 5)
    }
}

#[cfg(test)]
mod tests {
    use super::{LIMITS, Preset, Tuning};

    #[test]
    fn presets_are_inside_the_limits_and_recognized() {
        for preset in [Preset::Balanced, Preset::Precision, Preset::Smooth] {
            let tuning = Tuning::preset(preset);
            assert_eq!(tuning.clamped(), tuning, "{preset:?} is outside the limits");
            assert_eq!(tuning.which(), preset);
            assert_eq!(Tuning { offset_ms: 35, ..tuning }.which(), preset);
        }
        assert_eq!(Tuning { threshold_ms: 130, ..Tuning::BALANCED }.which(), Preset::Custom);
    }

    #[test]
    fn values_are_brought_inside_their_ranges() {
        let wild = Tuning {
            clock_interval_ms: 1,
            clock_window: 900,
            observe_interval_ms: 0,
            deadband_ms: 5000,
            threshold_ms: 60,
            cooldown_ms: 0,
            start_lead_ms: 99_999,
            corrections_per_minute: 0,
            offset_ms: -40_000,
        };
        let held = wild.clamped();
        assert_eq!(i64::from(held.clock_interval_ms), LIMITS.clock_interval_ms.least);
        assert_eq!(i64::from(held.clock_window), LIMITS.clock_window.most);
        assert_eq!((held.threshold_ms, held.deadband_ms), (60, 30));
        assert_eq!(i64::from(held.offset_ms), LIMITS.offset_ms.least);
        assert_eq!(held.clamped(), held);
    }

    #[test]
    fn a_decision_rests_on_about_a_second_of_comparisons() {
        assert_eq!(Tuning::PRECISION.confirmations(), 5);
        assert_eq!(Tuning::BALANCED.confirmations(), 3);
        assert_eq!(Tuning::SMOOTH.confirmations(), 2);
    }
}

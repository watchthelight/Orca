// <wtl> project: orca | file: crates/sync/src/lib.rs | author: watchthelight </wtl>
//! Clock estimation between host and guest, and the controller that keeps a player on the
//! timeline.
//!
//! Three parts, none of which does input or output or reads a clock:
//!
//! - [`Clock`]: the guest's estimate of the host's clock, from ping and pong.
//! - [`Controller`]: decides when a player has left the timeline far enough, for long enough,
//!   to be worth a seek.
//! - [`Tuning`]: the numbers both work with, their presets and their allowed ranges.
//!
//! The reasoning is in `docs/architecture/synchronization.md`.

pub mod clock;
pub mod drift;
pub mod latency;
pub mod tuning;

pub use clock::{Clock, ClockConfig, ClockEstimate, ClockStats, Rejected, Sample};
pub use drift::{Advice, Controller, Reading};
pub use latency::Latency;
pub use tuning::{LIMITS, Limit, Limits, Preset, Tuning};

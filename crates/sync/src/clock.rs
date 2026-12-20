// <wtl> project: orca | file: crates/sync/src/clock.rs | author: watchthelight </wtl>
//! The guest's estimate of the host's clock.
//!
//! The guest sends a ping with its own time `t0`. The host notes when it arrived (`t1`) and when
//! the answer left (`t2`), both on the host clock. The guest notes when the answer arrived (`t3`).
//! From the four:
//!
//! ```text
//! round trip   d = (t3 - t0) - (t2 - t1)
//! offset       o = ((t1 - t0) + (t2 - t3)) / 2        host time minus guest time
//! ```
//!
//! The round trip says nothing about how it divides into the way there and the way back. All
//! that follows from the four numbers is that the true offset lies within `o` plus or minus
//! `d / 2`. Intersect the intervals widened for clock drift. The shortest outbound and
//! return delays may occur on different exchanges. A slow leg cannot widen the result.

use std::collections::VecDeque;

use orca_protocol::clock::{Ping, Pong, UtcAnchor};

/// How the estimator is run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockConfig {
    /// Samples kept. The estimate is chosen among them.
    pub window: usize,
    /// Time between pings once the window holds `burst` samples, in milliseconds.
    pub interval_ms: u32,
    /// Time between pings before that, in milliseconds.
    pub burst_ms: u32,
    /// Samples to gather quickly after a start or a reset.
    pub burst: usize,
    /// Answers slower than this are counted as lost, in microseconds.
    pub max_rtt_us: u64,
    /// How fast the two clocks are allowed to move apart, in parts per million. A sample's
    /// interval is widened by this much for every second of its age.
    pub tolerance_ppm: u32,
    /// An estimate whose newest sample is older than this is stale, in microseconds.
    pub stale_us: u64,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            window: 16,
            interval_ms: 1000,
            burst_ms: 120,
            burst: 6,
            max_rtt_us: 2_000_000,
            tolerance_ppm: 100,
            stale_us: 10_000_000,
        }
    }
}

/// One ping and its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// Guest time halfway between sending and receiving.
    pub at_us: u64,
    /// Host time minus guest time, as this exchange saw it.
    pub offset_us: i64,
    /// The round trip without the time the host held the packet.
    pub rtt_us: u64,
}

/// What the guest believes about the host's clock at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockEstimate {
    /// Host time minus guest time.
    pub offset_us: i64,
    /// Half the width of the interval the true offset lies in.
    pub uncertainty_us: u64,
    /// The middle value of the recent round trips.
    pub rtt_us: u64,
    /// How fast the two clocks move apart, in parts per billion. Positive: the host's runs
    /// faster. Absent until enough time has been watched.
    pub drift_ppb: Option<i64>,
    /// Age of the newest sample.
    pub age_us: u64,
    /// True when no answer has come for longer than the configured time.
    pub stale: bool,
    /// Both sides have fresh UTC references consistent with the direct clock.
    pub utc_checked: bool,
}

impl ClockEstimate {
    /// UTC at local zero minus UTC at host zero gives host minus local monotonic time.
    /// Never believe a reference outside the bounds established by the Pod itself.
    pub fn with_utc(mut self, now: u64, local: UtcAnchor, host: UtcAnchor) -> Self {
        let Some(host_now) = now.checked_add_signed(self.offset_us) else { return self };
        if self.stale
            || !(1..=300_000).contains(&local.uncertainty_us)
            || !(1..=300_000).contains(&host.uncertainty_us)
            || local.measured_us > now
            || host.measured_us > host_now.saturating_add(self.uncertainty_us)
        {
            return self;
        }
        let local_age = now - local.measured_us;
        let host_age = host_now.abs_diff(host.measured_us);
        if local_age.max(host_age) > 75_000_000 {
            return self;
        }
        let Ok(offset) =
            i64::try_from(i128::from(local.unix_zero_us) - i128::from(host.unix_zero_us))
        else {
            return self;
        };
        if offset.abs_diff(self.offset_us) > self.uncertainty_us.min(100_000) {
            return self;
        }
        // Allow 100 ppm drift on each device since its measurement. Keep the direct
        // estimate when both trips to the time services cost more than the Pod trip.
        let error = u64::from(local.uncertainty_us)
            + u64::from(host.uncertainty_us)
            + (local_age + host_age).div_ceil(10_000);
        self.utc_checked = true;
        if error < self.uncertainty_us {
            // Intersect the two bounds. Even a recent external estimate must not
            // move playback outside the interval allowed by the direct exchange.
            let low = self
                .offset_us
                .saturating_sub_unsigned(self.uncertainty_us)
                .max(offset.saturating_sub_unsigned(error));
            let high = self
                .offset_us
                .saturating_add_unsigned(self.uncertainty_us)
                .min(offset.saturating_add_unsigned(error));
            self.offset_us = i64::midpoint(low, high);
            self.uncertainty_us = high.abs_diff(low).div_ceil(2);
        }
        self
    }
}

/// Counters and spreads for the inspector. Every number is counted or measured here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockStats {
    /// Pings sent.
    pub sent: u64,
    /// Answers that became samples.
    pub accepted: u64,
    /// Pings that got no answer in time.
    pub lost: u64,
    /// Answers that were dropped: not asked for, impossible times, or outside the interval the
    /// other samples agree on.
    pub rejected: u64,
    /// Times the window was thrown away because new samples kept disagreeing with it.
    pub resets: u64,
    /// Smallest round trip in the window.
    pub rtt_min_us: Option<u64>,
    /// Middle round trip in the window.
    pub rtt_median_us: Option<u64>,
    /// Largest round trip in the window.
    pub rtt_max_us: Option<u64>,
    /// The newest round trip.
    pub rtt_last_us: Option<u64>,
    /// Mean difference between one round trip and the next, over the window.
    pub jitter_us: Option<u64>,
    /// Range of accepted offset estimates in the window, including path asymmetry.
    pub offset_span_us: Option<u64>,
}

/// Why an answer did not become a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Rejected {
    /// No ping with that number and send time is waiting for an answer.
    #[error("the answer matches no ping that is waiting")]
    Unasked,
    /// The four times cannot be true together.
    #[error("the four times cannot be true together")]
    Impossible,
    /// The round trip took longer than the configured limit.
    #[error("the answer came too late")]
    Late,
    /// The sample's interval does not meet the interval the estimate lies in.
    #[error("the sample disagrees with the current estimate")]
    Disagrees,
}

/// Samples in a row that must disagree with the estimate before the estimate is given up.
const DISAGREEMENTS_BEFORE_RESET: u32 = 4;
/// Pings that may wait for an answer at once.
const MAX_WAITING: usize = 32;
/// One best sample is kept per this much time for the drift estimate, in microseconds.
const ANCHOR_SPAN_US: u64 = 8_000_000;
/// Anchors kept: ten minutes of them.
const MAX_ANCHORS: usize = 75;
/// The drift is not reported before this many anchors over this much time.
const MIN_ANCHORS: usize = 5;
const MIN_DRIFT_SPAN_US: u64 = 40_000_000;
/// A drift beyond this is not a crystal's: the estimate is withheld. Parts per billion.
const MAX_DRIFT_PPB: i64 = 500_000;

/// The estimator. It does no input or output: the caller sends the pings it makes and hands it
/// the answers, with the guest's own clock reading each time.
#[derive(Clone, Debug)]
pub struct Clock {
    config: ClockConfig,
    next_seq: u32,
    waiting: VecDeque<Ping>,
    samples: VecDeque<Sample>,
    anchors: VecDeque<Sample>,
    disagreements: u32,
    stats: ClockStats,
}

impl Clock {
    /// An estimator with no samples.
    pub fn new(config: ClockConfig) -> Self {
        Self {
            config: ClockConfig { window: config.window.clamp(4, 64), ..config },
            next_seq: 0,
            waiting: VecDeque::new(),
            samples: VecDeque::new(),
            anchors: VecDeque::new(),
            disagreements: 0,
            stats: ClockStats::default(),
        }
    }

    /// How the estimator is run.
    pub const fn config(&self) -> ClockConfig {
        self.config
    }

    /// Change how the estimator is run. Samples are kept.
    pub fn set_config(&mut self, config: ClockConfig) {
        self.config = ClockConfig { window: config.window.clamp(4, 64), ..config };
        while self.samples.len() > self.config.window {
            self.samples.pop_front();
        }
    }

    /// The next ping to send, stamped with the guest's clock.
    pub fn ping(&mut self, now_us: u64) -> Ping {
        self.expire(now_us);
        if self.waiting.len() == MAX_WAITING {
            self.waiting.pop_front();
            self.stats.lost += 1;
        }
        let ping = Ping { seq: self.next_seq, t0: now_us };
        self.next_seq = self.next_seq.wrapping_add(1);
        self.waiting.push_back(ping);
        self.stats.sent += 1;
        ping
    }

    /// How long to wait before the next ping, in milliseconds.
    pub fn pace_ms(&self) -> u32 {
        if self.samples.len() < self.config.burst {
            self.config.burst_ms
        } else {
            self.config.interval_ms
        }
    }

    /// Take an answer that arrived at `now_us` on the guest's clock.
    pub fn pong(&mut self, pong: &Pong, now_us: u64) -> Result<Sample, Rejected> {
        let result = self.take(pong, now_us);
        if result.is_err() {
            self.stats.rejected += 1;
        }
        result
    }

    fn take(&mut self, pong: &Pong, now_us: u64) -> Result<Sample, Rejected> {
        let index = self
            .waiting
            .iter()
            .position(|ping| ping.seq == pong.seq && ping.t0 == pong.t0)
            .ok_or(Rejected::Unasked)?;
        self.waiting.remove(index);

        let (t0, t1, t2, t3) =
            (i128::from(pong.t0), i128::from(pong.t1), i128::from(pong.t2), i128::from(now_us));
        let rtt = (t3 - t0) - (t2 - t1);
        if t3 < t0 || t2 < t1 || rtt < 0 {
            return Err(Rejected::Impossible);
        }
        let rtt_us = u64::try_from(rtt).map_err(|_| Rejected::Impossible)?;
        if rtt_us > self.config.max_rtt_us {
            return Err(Rejected::Late);
        }
        let offset_us =
            i64::try_from(((t1 - t0) + (t2 - t3)) / 2).map_err(|_| Rejected::Impossible)?;
        let sample = Sample { at_us: pong.t0 + (now_us - pong.t0) / 2, offset_us, rtt_us };

        if let Some(estimate) = self.estimate(now_us) {
            let apart = sample.offset_us.abs_diff(estimate.offset_us);
            if apart > sample.rtt_us.div_ceil(2).saturating_add(estimate.uncertainty_us) {
                self.disagreements += 1;
                if self.disagreements < DISAGREEMENTS_BEFORE_RESET {
                    return Err(Rejected::Disagrees);
                }
                // The clocks or the path changed for good. Start again from this sample.
                self.samples.clear();
                self.anchors.clear();
                self.stats.resets += 1;
            }
        }
        self.disagreements = 0;
        self.keep(sample);
        self.stats.accepted += 1;
        Ok(sample)
    }

    fn keep(&mut self, sample: Sample) {
        if self.samples.len() == self.config.window {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);

        match self.anchors.back_mut() {
            Some(anchor) if sample.at_us / ANCHOR_SPAN_US == anchor.at_us / ANCHOR_SPAN_US => {
                if sample.rtt_us < anchor.rtt_us {
                    *anchor = sample;
                }
            }
            _ => {
                if self.anchors.len() == MAX_ANCHORS {
                    self.anchors.pop_front();
                }
                self.anchors.push_back(sample);
            }
        }
    }

    /// Pings that have waited too long are lost.
    fn expire(&mut self, now_us: u64) {
        while self
            .waiting
            .front()
            .is_some_and(|ping| now_us.saturating_sub(ping.t0) > self.config.max_rtt_us)
        {
            self.waiting.pop_front();
            self.stats.lost += 1;
        }
    }

    /// Forget everything measured. The counters stay.
    pub fn reset(&mut self) {
        self.samples.clear();
        self.anchors.clear();
        self.waiting.clear();
        self.disagreements = 0;
        self.stats.resets += 1;
    }

    /// The estimate at `now_us` on the guest's clock. None before the first sample.
    pub fn estimate(&self, now_us: u64) -> Option<ClockEstimate> {
        let newest = self.samples.back()?;
        let mut low = i128::MIN;
        let mut high = i128::MAX;
        let mut best = (0, i128::MAX);
        for sample in &self.samples {
            let age = i128::from(now_us.abs_diff(sample.at_us));
            let drift = (age * i128::from(self.config.tolerance_ppm) + 999_999) / 1_000_000;
            let radius = i128::from(sample.rtt_us.div_ceil(2)) + drift;
            let offset = i128::from(sample.offset_us);
            if radius < best.1 {
                best = (offset, radius);
            }
            low = low.max(offset - radius);
            high = high.min(offset + radius);
        }
        // Avoid moving the target on small differences in scheduling. Only switch
        // when the common interval cuts uncertainty by at least half.
        let radius = (high - low + 1) / 2;
        let (center, radius) = if low <= high && radius * 2 <= best.1 {
            (i128::midpoint(low, high), radius)
        } else {
            best
        };
        let age_us = now_us.saturating_sub(newest.at_us);
        Some(ClockEstimate {
            offset_us: i64::try_from(center).ok()?,
            uncertainty_us: u64::try_from(radius).ok()?,
            rtt_us: self.median_rtt()?,
            drift_ppb: self.drift_ppb(),
            age_us,
            stale: age_us > self.config.stale_us,
            utc_checked: false,
        })
    }

    /// The host time that belongs to a guest time. None before the first sample.
    pub fn host_time(&self, local_us: u64) -> Option<u64> {
        let estimate = self.estimate(local_us)?;
        u64::try_from(i128::from(local_us) + i128::from(estimate.offset_us)).ok()
    }

    /// The guest time that belongs to a host time, as estimated at `now_us`.
    pub fn local_time(&self, host_us: u64, now_us: u64) -> Option<u64> {
        let estimate = self.estimate(now_us)?;
        u64::try_from(i128::from(host_us) - i128::from(estimate.offset_us)).ok()
    }

    /// The samples in the window, oldest first.
    pub fn samples(&self) -> impl ExactSizeIterator<Item = &Sample> {
        self.samples.iter()
    }

    /// Counters and spreads.
    pub fn stats(&self) -> ClockStats {
        let mut rtts: Vec<u64> = self.samples.iter().map(|sample| sample.rtt_us).collect();
        let steps = rtts.windows(2).map(|pair| pair[0].abs_diff(pair[1]));
        let count = u64::try_from(steps.len()).unwrap_or(u64::MAX);
        let jitter_us = (count > 0).then(|| steps.sum::<u64>() / count);
        let offset_span_us = (count > 0).then(|| {
            let (low, high) = self
                .samples
                .iter()
                .map(|s| s.offset_us)
                .fold((i64::MAX, i64::MIN), |(lo, hi), n| (lo.min(n), hi.max(n)));
            high.abs_diff(low)
        });
        let rtt_last_us = rtts.last().copied();
        rtts.sort_unstable();
        ClockStats {
            rtt_min_us: rtts.first().copied(),
            rtt_median_us: rtts.get(rtts.len() / 2).copied(),
            rtt_max_us: rtts.last().copied(),
            rtt_last_us,
            jitter_us,
            offset_span_us,
            ..self.stats
        }
    }

    fn median_rtt(&self) -> Option<u64> {
        let mut rtts: Vec<u64> = self.samples.iter().map(|sample| sample.rtt_us).collect();
        rtts.sort_unstable();
        rtts.get(rtts.len() / 2).copied()
    }

    /// The slope of a straight line through the anchors, as parts per billion.
    fn drift_ppb(&self) -> Option<i64> {
        let first = self.anchors.front()?;
        let last = self.anchors.back()?;
        if self.anchors.len() < MIN_ANCHORS || last.at_us - first.at_us < MIN_DRIFT_SPAN_US {
            return None;
        }
        // Times relative to the first anchor and in seconds keep the sums small and exact enough.
        let points: Vec<(f64, f64)> = self
            .anchors
            .iter()
            .map(|anchor| {
                (
                    micros(anchor.at_us - first.at_us) / 1e6,
                    micros_signed(anchor.offset_us - first.offset_us),
                )
            })
            .collect();
        let count = points.len() as f64;
        let mean_x = points.iter().map(|point| point.0).sum::<f64>() / count;
        let mean_y = points.iter().map(|point| point.1).sum::<f64>() / count;
        let spread: f64 = points.iter().map(|point| (point.0 - mean_x).powi(2)).sum();
        if spread <= 0.0 {
            return None;
        }
        let slope_us_per_s =
            points.iter().map(|point| (point.0 - mean_x) * (point.1 - mean_y)).sum::<f64>()
                / spread;
        // Microseconds per second are parts per million.
        let ppb = (slope_us_per_s * 1000.0).round();
        (ppb.abs() <= MAX_DRIFT_PPB as f64).then_some(ppb as i64)
    }
}

fn micros(value: u64) -> f64 {
    value as f64
}

fn micros_signed(value: i64) -> f64 {
    value as f64
}

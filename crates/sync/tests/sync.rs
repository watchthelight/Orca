// <wtl> project: orca | file: crates/sync/tests/sync.rs | author: watchthelight </wtl>
//! The clock estimator against simulated paths, and the drift controller against a simulated
//! player. Everything here is simulation: no network and no real player is involved.

use orca_protocol::LockState;
use orca_sync::{Advice, Clock, ClockConfig, Controller, Reading, Rejected, Tuning};

/// A small generator of repeatable numbers, so that a failing run can be run again.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 =
            self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }
}

/// Two clocks and the path between them.
struct World {
    /// Host time minus guest time at guest time zero, in microseconds.
    offset_us: i64,
    /// How much faster the host's clock runs, in parts per million.
    drift_ppm: f64,
}

impl World {
    fn host(&self, guest_us: u64) -> u64 {
        let drifted = guest_us as f64 * (1.0 + self.drift_ppm / 1e6);
        (drifted as i64 + self.offset_us) as u64
    }

    /// One exchange that leaves the guest at `now_us` and takes `out_us` there, `hold_us` on the
    /// host and `back_us` back. Returns the guest time of the answer.
    fn exchange(
        &self,
        clock: &mut Clock,
        now_us: u64,
        out_us: u64,
        hold_us: u64,
        back_us: u64,
    ) -> (u64, Result<i64, Rejected>) {
        let ping = clock.ping(now_us);
        let arrived = now_us + out_us + hold_us + back_us;
        let pong = ping.answer(self.host(now_us + out_us), self.host(now_us + out_us + hold_us));
        (arrived, clock.pong(&pong, arrived).map(|sample| sample.offset_us))
    }
}

#[test]
fn an_even_path_gives_the_offset_exactly() {
    let world = World { offset_us: 5_000_000, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    assert!(clock.estimate(0).is_none());
    let (at, sample) = world.exchange(&mut clock, 1_000_000, 20_000, 300, 20_000);
    assert_eq!(sample, Ok(5_000_000));
    let estimate = clock.estimate(at).expect("one sample is an estimate");
    assert_eq!((estimate.offset_us, estimate.rtt_us), (5_000_000, 40_000));
    assert!(estimate.uncertainty_us >= 20_000 && estimate.uncertainty_us < 20_010);
    assert_eq!(clock.host_time(2_000_000), Some(7_000_000));
    assert_eq!(clock.local_time(7_000_000, at), Some(2_000_000));
}

#[test]
fn offset_range_distinguishes_a_fixed_fifty_ms_difference_from_path_changes() {
    for offset_us in [-50_000, 50_000] {
        let world = World { offset_us, drift_ppm: 0.0 };
        let mut clock = Clock::new(ClockConfig { window: 4, ..ClockConfig::default() });
        let mut at = 1_000_000;
        let mut exchange = |clock: &mut Clock, out, back| {
            let (now, sample) = world.exchange(clock, at, out, 900, back);
            at = now + 1_000_000;
            sample.expect("valid sample");
            now
        };
        let now = exchange(&mut clock, 10_000, 10_000);
        assert_eq!(clock.host_time(now), Some(world.host(now)));
        assert_eq!(clock.stats().offset_span_us, None);
        exchange(&mut clock, 10_000, 10_000);
        assert_eq!(clock.stats().offset_span_us, Some(0));
        // The same round trip in opposite directions produces different offsets.
        exchange(&mut clock, 60_000, 10_000);
        let now = exchange(&mut clock, 10_000, 60_000);
        assert_eq!(clock.stats().offset_span_us, Some(50_000));
        assert_eq!(clock.host_time(now), Some(world.host(now)));
        for _ in 0..4 {
            exchange(&mut clock, 10_000, 10_000);
        }
        assert_eq!(clock.stats().offset_span_us, Some(0));
        clock.reset();
        assert_eq!(clock.stats().offset_span_us, None);
    }
}

#[test]
fn the_true_offset_is_always_inside_the_stated_interval() {
    let world = World { offset_us: -3_250_000, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let mut dice = Dice(7);
    let mut now = 10_000_000;
    for _ in 0..400 {
        // An uneven path: up to 180 ms one way and up to 35 ms the other, swapping at times.
        let (slow, fast) = (1_000 + dice.below(180_000), 1_000 + dice.below(35_000));
        let (out, back) = if dice.below(4) == 0 { (fast, slow) } else { (slow, fast) };
        let (at, _) = world.exchange(&mut clock, now, out, dice.below(2_000), back);
        let estimate = clock.estimate(at).expect("samples were taken");
        let off_by = estimate.offset_us.abs_diff(world.offset_us);
        assert!(
            off_by <= estimate.uncertainty_us,
            "off by {off_by} us, stated {} us",
            estimate.uncertainty_us
        );
        now = at + 1_000_000;
    }
    let stats = clock.stats();
    assert_eq!((stats.sent, stats.accepted, stats.rejected, stats.lost), (400, 400, 0, 0));
    assert!(stats.jitter_us.is_some_and(|jitter| jitter > 0));
}

#[test]
fn opposite_queues_give_a_tighter_bound_than_either_round_trip() {
    let world = World { offset_us: 50_000, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let (at, _) = world.exchange(&mut clock, 1_000_000, 95_000, 0, 5_000);
    let first = clock.estimate(at).expect("first");
    assert_eq!(first.offset_us.abs_diff(world.offset_us), 45_000);
    let (at, _) = world.exchange(&mut clock, 2_000_000, 5_000, 0, 95_000);
    let pair = clock.estimate(at).expect("pair");
    assert!(pair.uncertainty_us <= 5_100);
    assert!(pair.offset_us.abs_diff(world.offset_us) <= 100);
}

#[test]
fn utc_must_be_fresh_consistent_and_more_precise_to_steer_playback() {
    use orca_protocol::clock::UtcAnchor;
    let world = World { offset_us: 50_000, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let (now, _) = world.exchange(&mut clock, 100_000_000, 80_000, 0, 10_000);
    let raw = clock.estimate(now).expect("first");
    let local =
        UtcAnchor { unix_zero_us: 1_700_000_000_000_000, measured_us: now, uncertainty_us: 4000 };
    let host = UtcAnchor {
        unix_zero_us: local.unix_zero_us - 50_000,
        measured_us: world.host(now),
        ..local
    };
    let refined = raw.with_utc(now, local, host);
    assert!(refined.utc_checked);
    assert_eq!(refined.offset_us, world.offset_us);
    assert!(refined.uncertainty_us < 8100);
    let slow = raw.with_utc(now, UtcAnchor { uncertainty_us: 80_000, ..local }, host);
    assert!(slow.utc_checked);
    assert_eq!(slow.offset_us, raw.offset_us);
    assert_eq!(slow.uncertainty_us, raw.uncertainty_us);
    for invalid in [
        UtcAnchor { measured_us: 0, ..host },
        UtcAnchor { measured_us: now + 2_000_000, ..host },
        UtcAnchor { unix_zero_us: host.unix_zero_us + 1_000_000, ..host },
    ] {
        assert_eq!(raw.with_utc(now, local, invalid), raw);
    }
    let stale = clock.estimate(now + 11_000_000).expect("stale");
    assert_eq!(stale.with_utc(now + 11_000_000, local, host), stale);
}

#[test]
fn the_narrowest_recent_sample_is_the_estimate() {
    let world = World { offset_us: 1_000_000, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let mut now = 0;
    for (out, back) in [(90_000, 10_000), (4_000, 5_000), (10_000, 120_000), (60_000, 15_000)] {
        now = world.exchange(&mut clock, now, out, 0, back).0 + 500_000;
    }
    let estimate = clock.estimate(now).expect("samples were taken");
    // The sample with the 9 ms round trip: half a millisecond off, and nothing worse.
    assert_eq!(estimate.offset_us, 999_500);
    assert!(estimate.uncertainty_us < 5_000);
}

#[test]
fn answers_nobody_asked_for_and_impossible_times_are_dropped() {
    let world = World { offset_us: 0, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let ping = clock.ping(1_000);
    let pong = ping.answer(1_500, 1_600);
    assert!(clock.pong(&pong, 2_000).is_ok());
    assert_eq!(clock.pong(&pong, 2_100), Err(Rejected::Unasked), "the same answer twice");

    let ping = clock.ping(10_000);
    let held_longer_than_the_round_trip = ping.answer(10_100, 30_000);
    assert_eq!(clock.pong(&held_longer_than_the_round_trip, 10_500), Err(Rejected::Impossible));

    let forged = orca_protocol::clock::Pong { seq: 99, t0: 5, t1: 6, t2: 7 };
    assert_eq!(clock.pong(&forged, 20_000), Err(Rejected::Unasked));

    let (_, late) = world.exchange(&mut clock, 100_000, 1_500_000, 0, 1_500_000);
    assert_eq!(late, Err(Rejected::Late));
    assert_eq!(clock.stats().rejected, 4);
}

#[test]
fn pings_without_an_answer_are_counted_as_lost() {
    let mut clock = Clock::new(ClockConfig::default());
    for second in 0..5u64 {
        clock.ping(second * 1_000_000);
    }
    clock.ping(10_000_000);
    assert_eq!(clock.stats().lost, 5);
}

#[test]
fn a_clock_that_jumps_is_followed_after_a_few_samples() {
    let mut world = World { offset_us: 2_000_000, drift_ppm: 0.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let mut now = 0;
    for _ in 0..10 {
        now = world.exchange(&mut clock, now, 8_000, 0, 8_000).0 + 1_000_000;
    }
    world.offset_us += 750_000;
    let mut outcomes = Vec::new();
    for _ in 0..6 {
        let (at, sample) = world.exchange(&mut clock, now, 8_000, 0, 8_000);
        outcomes.push(sample.is_ok());
        now = at + 1_000_000;
    }
    assert_eq!(outcomes, [false, false, false, true, true, true]);
    assert_eq!(clock.estimate(now).map(|estimate| estimate.offset_us), Some(2_750_000));
    assert_eq!(clock.stats().resets, 1);
}

#[test]
fn drift_between_the_clocks_is_measured_and_staleness_is_flagged() {
    let world = World { offset_us: 0, drift_ppm: 50.0 };
    let mut clock = Clock::new(ClockConfig::default());
    let mut dice = Dice(3);
    let mut now = 0;
    for second in 0..120 {
        let (at, _) = world.exchange(
            &mut clock,
            now,
            3_000 + dice.below(4_000),
            0,
            3_000 + dice.below(4_000),
        );
        let drift = clock.estimate(at).and_then(|estimate| estimate.drift_ppb);
        assert!(second >= 30 || drift.is_none(), "a drift was reported after {second} s");
        now = at + 1_000_000;
    }
    let estimate = clock.estimate(now).expect("samples were taken");
    let drift = estimate.drift_ppb.expect("two minutes are enough to see 50 ppm");
    assert!((40_000..=60_000).contains(&drift), "measured {drift} ppb for a true 50000");
    assert!(!estimate.stale);
    assert!(clock.estimate(now + 11_000_000).is_some_and(|later| later.stale));
}

/// A reading that rests on a report made just now.
fn read(now: u64, error_ms: i64) -> Reading {
    Reading { error_ms, trusted: true, reported_us: now, place_ms: error_ms }
}

#[test]
fn a_controller_settles_then_locks_and_ignores_one_wild_reading() {
    let mut controller = Controller::new(Tuning::BALANCED);
    assert_eq!(controller.observe(0, read(0, 900)), Advice::Keep);
    assert_eq!(controller.lock(), LockState::Idle);

    controller.restart(0);
    assert_eq!(controller.observe(500_000, read(500_000, 900)), Advice::Keep);
    assert_eq!(controller.lock(), LockState::Stabilizing);
    let mut now = 1_500_000;
    for error in [12, -8, 15] {
        assert_eq!(controller.observe(now, read(now, error)), Advice::Keep);
        now += 500_000;
    }
    assert_eq!((controller.lock(), controller.error_ms()), (LockState::Locked, Some(12)));

    assert_eq!(controller.observe(now, read(now, 260)), Advice::Keep, "one reading is not a drift");
    assert_eq!(controller.lock(), LockState::Locked);
    assert_eq!(controller.observe(now + 500_000, read(now + 500_000, 9)), Advice::Keep);
    assert_eq!(controller.corrections(), 0);
}

#[test]
fn a_lasting_error_is_corrected_once_and_then_left_to_cool_down() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let mut now = 2_000_000;
    let mut advice = Advice::Keep;
    for _ in 0..3 {
        advice = controller.observe(now, read(now, -180));
        now += 500_000;
    }
    assert_eq!(advice, Advice::Seek { lead_ms: 30 });
    controller.corrected(now);
    assert_eq!((controller.lock(), controller.corrections()), (LockState::Correcting, 1));

    // Still off afterwards: nothing more is done until the cooldown of eight seconds is over.
    let corrected_at = now;
    let mut second = None;
    while second.is_none() && now < corrected_at + 20_000_000 {
        now += 500_000;
        if let Advice::Seek { .. } = controller.observe(now, read(now, -170)) {
            second = Some(now - corrected_at);
        }
    }
    assert_eq!(second, Some(8_000_000));
    assert_eq!(controller.lock(), LockState::Correcting);
}

/// Three readings of one error, a half second apart, from `now` on. Returns the last advice.
fn thrice(controller: &mut Controller, now: &mut u64, error_ms: i64) -> Advice {
    let mut advice = Advice::Keep;
    for _ in 0..3 {
        advice = controller.observe(*now, read(*now, error_ms));
        *now += 500_000;
    }
    advice
}

#[test]
fn the_lead_is_learned_from_a_move_that_missed() {
    // A player that takes 220 ms to act on a seek, as Spotify did in the live run of
    // 2026-12-12, moved with the 30 ms the controller starts from.
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.aligned(0);
    let mut now = 2_000_000;
    // The first seek of all missed by far, so what it showed is taken for the lead. A move
    // leaves no cooldown behind, and the correction can follow at once.
    assert_eq!(thrice(&mut controller, &mut now, 30 - 220), Advice::Seek { lead_ms: 220 });
    controller.corrected(now);
    now += 1_500_000;
    assert_eq!(thrice(&mut controller, &mut now, 4), Advice::Keep);
    assert_eq!((controller.lock(), controller.lead_ms()), (LockState::Locked, 220));

    // One slow seek moves the lead a part of the way. A second one like it is believed.
    controller.aligned(now);
    now += 1_500_000;
    assert_eq!(thrice(&mut controller, &mut now, 220 - 400), Advice::Seek { lead_ms: 274 });
    controller.corrected(now);
    now += 1_500_000;
    thrice(&mut controller, &mut now, 274 - 400);
    assert_eq!(controller.lead_ms(), 400);

    // A starting value from outside counts only until a seek was judged.
    let mut fresh = Controller::new(Tuning::BALANCED);
    fresh.set_lead_guess(220);
    assert_eq!(fresh.lead_ms(), 220);
    controller.set_lead_guess(30);
    assert_eq!(controller.lead_ms(), 400);
}

#[test]
fn a_correction_stays_wanted_until_the_error_is_back_inside_the_deadband() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let mut now = 2_000_000;
    for _ in 0..3 {
        controller.observe(now, read(now, 150));
        now += 500_000;
    }
    controller.corrected(now);
    now += 1_500_000;
    // 90 ms is under the threshold of 120 but over the deadband of 40.
    for _ in 0..3 {
        controller.observe(now, read(now, 90));
        now += 500_000;
    }
    assert_eq!(controller.lock(), LockState::Locked, "under the threshold nothing new is wanted");

    // The same 90 ms while a correction is owed: it stays owed, and is made when it may be.
    let mut owing = Controller::new(Tuning::BALANCED);
    owing.restart(0);
    let mut now = 2_000_000;
    let mut advice = Advice::Keep;
    for _ in 0..3 {
        advice = owing.observe(now, read(now, 150));
        now += 500_000;
    }
    assert!(matches!(advice, Advice::Seek { .. }));
    owing.failed(now);
    for _ in 0..3 {
        assert_eq!(owing.observe(now, read(now, 90)), Advice::Keep);
        now += 500_000;
    }
    assert_eq!(owing.lock(), LockState::Cooldown);
    assert!(matches!(
        owing.observe(now + 8_000_000, read(now + 8_000_000, 90)),
        Advice::Seek { .. }
    ));
    assert_eq!(owing.corrections(), 0, "a seek that could not be sent is not a correction");
}

#[test]
fn readings_that_cannot_be_trusted_put_the_controller_on_hold() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let mut now = 2_000_000;
    for _ in 0..2 {
        controller.observe(now, read(now, 400));
        now += 500_000;
    }
    assert_eq!(controller.observe(now, Reading { trusted: false, ..read(now, 400) }), Advice::Keep);
    assert_eq!(controller.lock(), LockState::Holding);
    assert_eq!(
        controller.observe(now + 500_000, read(now + 500_000, 400)),
        Advice::Keep,
        "the count starts again"
    );
    controller.stop();
    assert_eq!(controller.lock(), LockState::Idle);
}

#[test]
fn corrections_are_limited_per_minute() {
    let tuning = Tuning { cooldown_ms: 1000, corrections_per_minute: 2, ..Tuning::BALANCED };
    let mut controller = Controller::new(tuning);
    controller.restart(0);
    let mut now = 2_000_000;
    while now < 50_000_000 {
        if let Advice::Seek { .. } = controller.observe(now, read(now, 500)) {
            controller.corrected(now);
        }
        now += 500_000;
    }
    assert_eq!(controller.corrections(), 2);
    assert!(controller.limited());
    assert_eq!(controller.lock(), LockState::Cooldown);
}

/// Reads a controller twice a second until it wants a seek. `reports` lists when the player
/// publishes and what error each report shows; the newest one before `now` counts.
fn until_seek(
    controller: &mut Controller,
    from: u64,
    to: u64,
    reports: &[(u64, i64)],
) -> Option<u64> {
    let mut now = from;
    while now <= to {
        let (reported_us, error_ms) =
            *reports.iter().rfind(|(at, _)| *at <= now).expect("a report before the first look");
        let reading = Reading { error_ms, trusted: true, reported_us, place_ms: error_ms };
        if let Advice::Seek { .. } = controller.observe(now, reading) {
            return Some(now);
        }
        now += 500_000;
    }
    None
}

const S: u64 = 1_000_000;

#[test]
fn one_report_that_is_off_by_itself_moves_nobody() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    // Spotify's cadence on 2026-12-25, with the report that was 125 ms ahead and one more.
    let reports = [(1, 5), (4 * S, -3), (8 * S, 125), (12 * S, 2), (16 * S, -240), (20 * S, 0)];
    assert_eq!(until_seek(&mut controller, 2 * S, 24 * S, &reports), None);

    // The same error in two reports in a row is a drift. So is a large one in one report.
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let reports = [(1, 5), (4 * S, -150), (8 * S, -155), (12 * S, -150)];
    let at = until_seek(&mut controller, 2 * S, 24 * S, &reports).expect("a correction");
    assert!((8 * S..=9 * S).contains(&at), "{at}");
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let reports = [(1, 5), (4 * S, -600)];
    let at = until_seek(&mut controller, 2 * S, 8 * S, &reports).expect("a correction");
    assert!((5 * S..=6 * S).contains(&at), "{at}");
}

#[test]
fn a_player_that_publishes_only_changes_is_still_corrected() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let at = until_seek(&mut controller, 2 * S, 20 * S, &[(1, -180)]).expect("a correction");
    assert!((5 * S..=6 * S).contains(&at), "{at}");
}

#[test]
fn a_seek_that_nothing_was_published_about_is_not_judged_by_the_report_before_it() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let old = [(1, -400)];
    let first = until_seek(&mut controller, 2 * S, 20 * S, &old).expect("a correction");
    controller.moved(first);
    controller.corrected(first + 100_000);
    let lead = controller.lead_ms();
    // The old report goes on saying 400 ms. The next try waits for the cooldown, and nothing
    // was learned about how long this player takes.
    let second = until_seek(&mut controller, first + S, first + 20 * S, &old).expect("another");
    assert!(second >= first + 8 * S);
    assert_eq!(controller.lead_ms(), lead);
}

#[test]
fn one_slow_seek_is_not_taken_for_what_the_player_is_like() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.set_lead_guess(180);
    controller.aligned(0);
    let mut now = 2 * S;
    // The computer was busy, and the first seek of all took 700 ms.
    assert_eq!(thrice(&mut controller, &mut now, 180 - 700), Advice::Seek { lead_ms: 180 });
    controller.corrected(now);
    now += 1_500_000;
    assert_eq!(thrice(&mut controller, &mut now, 3), Advice::Keep);
    assert_eq!((controller.lock(), controller.lead_ms()), (LockState::Locked, 180));
}

#[test]
fn a_seek_that_was_never_read_back_counts_and_teaches_nothing() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let mut now = 2 * S;
    assert!(matches!(thrice(&mut controller, &mut now, -200), Advice::Seek { .. }));
    controller.moved(now);
    controller.unsure(now);
    assert_eq!(controller.corrections(), 1);
    let lead = controller.lead_ms();
    now += 1_500_000;
    thrice(&mut controller, &mut now, -190);
    assert_eq!((controller.lead_ms(), controller.lock()), (lead, LockState::Cooldown));
}

#[test]
fn corrections_that_do_not_help_stop() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let mut at = Vec::new();
    let mut now = 2 * S;
    while now < 180 * S {
        if let Advice::Seek { .. } = controller.observe(now, read(now, -500)) {
            controller.moved(now);
            controller.corrected(now);
            at.push(now / S);
        }
        now += 500_000;
    }
    // Two tries, one more with what they taught, then a minute of rest before each further one.
    // It was four a minute.
    assert!((4..=5).contains(&at.len()), "{at:?}");
    assert!(at[2..].windows(2).all(|two| two[1] - two[0] >= 60), "{at:?}");
    // The next track starts fresh.
    controller.restart(now);
    now += 2 * S;
    assert!(matches!(thrice(&mut controller, &mut now, -500), Advice::Seek { .. }));
}

#[test]
fn a_slow_player_is_understood_before_it_is_left_alone() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    // Every seek takes 500 ms and the first two are aimed 30 ms ahead.
    let (mut now, mut error, mut seeks) = (2 * S, -500, 0);
    while now < 25 * S {
        if let Advice::Seek { lead_ms } = controller.observe(now, read(now, error)) {
            controller.moved(now);
            controller.corrected(now);
            error = i64::from(lead_ms) - 500;
            seeks += 1;
        }
        now += 500_000;
    }
    assert_eq!((error, seeks, controller.lead_ms()), (0, 3, 500));
}

#[test]
fn a_new_stall_ends_the_rest() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    // Seeks that land somewhere else each time teach nothing and do not help.
    let (mut now, mut error, mut at) = (2 * S, -500, Vec::new());
    while now < 60 * S {
        if let Advice::Seek { .. } = controller.observe(now, read(now, error)) {
            controller.moved(now);
            controller.corrected(now);
            error = if at.len() % 2 == 0 { -420 } else { -600 };
            at.push(now);
        }
        now += 500_000;
        if now == 40 * S {
            assert_eq!(at.len(), 2, "{at:?}");
            error = -2_500;
        }
    }
    assert!(at.get(2).is_some_and(|at| *at <= 43 * S), "{at:?}");
}

#[test]
fn seeks_that_are_never_seen_to_land_stop_too() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let (mut now, mut at) = (2 * S, Vec::new());
    while now < 60 * S {
        let reading = Reading { reported_us: 1, ..read(now, -400) };
        if let Advice::Seek { .. } = controller.observe(now, reading) {
            controller.moved(now);
            controller.unsure(now);
            at.push(now / S);
        }
        now += 500_000;
    }
    assert_eq!(at.len(), 2, "{at:?}");
}

#[test]
fn a_late_report_is_not_judged_with_the_readings_before_it() {
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let mut now = 2 * S;
    assert!(matches!(thrice(&mut controller, &mut now, -200), Advice::Seek { .. }));
    let moved = now;
    controller.moved(moved);
    controller.corrected(moved);
    let lead = controller.lead_ms();
    // Two readings on the old report, and then the player says that the seek landed.
    for (at, reported_us, error_ms) in [(1_600, 1, -200), (2_100, 1, -200), (2_600, 2_500, 0)] {
        let at = moved + at * 1000;
        let reported_us = if reported_us == 1 { 1 } else { moved + reported_us * 1000 };
        let reading = Reading { reported_us, ..read(at, error_ms) };
        assert_eq!(controller.observe(at, reading), Advice::Keep);
    }
    now = moved + 3 * S;
    thrice(&mut controller, &mut now, 0);
    assert_eq!((controller.lead_ms(), controller.lock()), (lead, LockState::Locked));
}

#[test]
fn a_player_that_publishes_every_wobble_is_corrected_all_the_same() {
    // The web players publish when the position is 60 ms from the last report.
    let mut controller = Controller::new(Tuning::BALANCED);
    controller.restart(0);
    let reports: Vec<(u64, i64)> =
        (0..10u64).map(|n| (1 + n * 3 * S, if n % 2 == 0 { -160 } else { -230 })).collect();
    let at = until_seek(&mut controller, 2 * S, 25 * S, &reports).expect("a correction");
    assert!(at <= 6 * S, "{at}");
}

/// A player whose clock runs fast or slow, whose seeks take a while, and whose reports wobble.
struct Player {
    position_ms: f64,
    rate: f64,
    seek_ms: f64,
}

/// Run a controller against a player for some minutes. Returns the largest settled error, the
/// number of corrections and the lead the controller ended with.
fn follow(
    tuning: Tuning,
    rate_ppm: f64,
    seek_ms: f64,
    noise_ms: u64,
    minutes: u64,
) -> (i64, u32, i32) {
    let mut player = Player { position_ms: 0.0, rate: 1.0 + rate_ppm / 1e6, seek_ms };
    let mut controller = Controller::new(tuning);
    let mut dice = Dice(11);
    let step_ms = u64::from(tuning.observe_interval_ms);
    controller.restart(0);
    let (mut now_ms, mut worst) = (0u64, 0i64);
    while now_ms < minutes * 60_000 {
        now_ms += step_ms;
        player.position_ms += step_ms as f64 * player.rate;
        let expected = now_ms as f64;
        let wobble = dice.below(2 * noise_ms + 1) as i64 - noise_ms as i64;
        let error = (player.position_ms - expected).round() as i64 + wobble;
        match controller.observe(now_ms * 1000, read(now_ms * 1000, error)) {
            Advice::Seek { lead_ms } => {
                // The seek lands where it was aimed, and the player then needs its time to act.
                player.position_ms = expected + f64::from(lead_ms) - player.seek_ms;
                controller.corrected(now_ms * 1000);
            }
            Advice::Keep => {
                if controller.lock() == LockState::Locked {
                    worst = worst.max(controller.error_ms().map_or(0, i64::abs));
                }
            }
        }
    }
    (worst, controller.corrections(), controller.lead_ms())
}

#[test]
fn a_player_that_runs_fast_is_held_within_the_threshold_with_few_seeks() {
    // 300 parts per million is 18 ms a minute: far more than any player was seen to drift.
    let (worst, corrections, _) = follow(Tuning::BALANCED, 300.0, 90.0, 15, 30);
    assert!(worst <= 120, "settled error reached {worst} ms");
    assert!((3..=8).contains(&corrections), "{corrections} corrections in 30 minutes");
}

#[test]
fn the_lead_is_learned_from_what_a_correction_missed_by() {
    // Seeks that take 400 ms leave the player behind by more than the deadband at first.
    let (_, _, lead) = follow(Tuning::PRECISION, 2000.0, 400.0, 5, 30);
    assert!((300..=460).contains(&lead), "the lead ended at {lead} ms for seeks that take 400");
}

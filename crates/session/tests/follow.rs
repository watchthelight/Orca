// <wtl> project: orca | file: crates/session/tests/follow.rs | author: watchthelight </wtl>
//! The follower against a player that exists only in the test.
//!
//! Every number asserted here is about that player. What the follower does with Spotify and
//! TIDAL is measured on the real programs, not here.

mod support;

use orca_protocol::{
    Action, ItemId, LoadFailure, PlayState, PlayerState, Ready, ReadyOutcome, Timeline,
};
use orca_session::{Command, Playable};
use support::{Disc, Manners, On, Report, Rig};

const A: ItemId = ItemId::from_u128(0xA);
const B: ItemId = ItemId::from_u128(0xB);
const LENGTH: u32 = 200_000;
const BOTH: [Manners; 2] = [Manners::LIKE_SPOTIFY, Manners::LIKE_TIDAL];

fn preparing(generation: u64, item: ItemId, at: u64) -> Timeline {
    Timeline { generation, item: Some(item), state: PlayState::Preparing, position_ms: 0, at }
}

fn playing(generation: u64, item: ItemId, position_ms: u32, at: u64) -> Timeline {
    Timeline { generation, item: Some(item), state: PlayState::Playing, position_ms, at }
}

fn paused(generation: u64, item: ItemId, position_ms: u32, at: u64) -> Timeline {
    Timeline { generation, item: Some(item), state: PlayState::Paused, position_ms, at }
}

fn seeks(rig: &Rig) -> usize {
    rig.commands().iter().filter(|command| matches!(command, Command::Seek { .. })).count()
}

fn loads(rig: &Rig) -> usize {
    rig.commands().iter().filter(|command| matches!(command, Command::Load { .. })).count()
}

fn outcome(ready: &Ready) -> (u64, ReadyOutcome, Option<LoadFailure>) {
    (ready.generation, ready.outcome, ready.reason)
}

/// A rig whose player has played item A for eight seconds on the timeline that is returned.
fn started(manners: Manners) -> (Rig, Timeline) {
    let mut rig = Rig::new(manners);
    rig.set(preparing(1, A, rig.host()), LENGTH, Playable::Yes);
    rig.run(3_000);
    let timeline = playing(1, A, 0, rig.host_in(600));
    rig.set(timeline, LENGTH, Playable::Yes);
    rig.run(8_600);
    (rig, timeline)
}

/// The same, then paused by the Pod.
fn held(manners: Manners) -> (Rig, Timeline) {
    let (mut rig, timeline) = started(manners);
    let at = rig.host();
    let stood = paused(1, A, timeline.position_at(at, LENGTH), at);
    rig.set(stood, LENGTH, Playable::Yes);
    rig.run(4_000);
    (rig, stood)
}

#[test]
fn a_start_is_pressed_ahead_of_time_and_lands_near_the_timeline() {
    for manners in BOTH {
        let mut rig = Rig::new(manners);
        rig.set(preparing(1, A, rig.host()), LENGTH, Playable::Yes);
        rig.run(3_000);
        assert_eq!(rig.commands(), [Command::Load { item: A, start_ms: 0 }]);
        assert_eq!(
            rig.readies().iter().map(outcome).collect::<Vec<_>>(),
            [(1, ReadyOutcome::Ready, None)]
        );
        assert_eq!(rig.deck.state(), PlayerState::Paused);

        rig.forget();
        let timeline = playing(1, A, 0, rig.host_in(600));
        rig.set(timeline, LENGTH, Playable::Yes);
        rig.run(1_400);
        // One press, and the player is left alone while it finds its feet.
        assert_eq!(rig.commands(), [Command::Play]);
        // The follower starts out thinking that play takes 150 ms. This player takes 38 or 305.
        let first = rig.error_ms(&timeline);
        let off_by = 150 - i64::try_from(manners.play_us / 1000).expect("a short time");
        assert!((first - off_by).abs() <= 2, "{first} against {off_by}");

        rig.run(30_000);
        let later = rig.error_ms(&timeline);
        assert!(later.abs() <= 120, "{later}");
        assert!(seeks(&rig) <= 1, "{:?}", rig.commands());
        assert!(rig.intents().is_empty());
    }
}

#[test]
fn the_second_start_uses_what_the_first_one_showed() {
    for manners in BOTH {
        let (mut rig, _) = started(manners);
        rig.set(preparing(2, B, rig.host()), LENGTH, Playable::Yes);
        rig.run(3_000);
        rig.forget();
        let timeline = playing(2, B, 0, rig.host_in(600));
        rig.set(timeline, LENGTH, Playable::Yes);
        rig.run(1_400);
        assert_eq!(rig.commands(), [Command::Play]);
        let error = rig.error_ms(&timeline);
        assert!(error.abs() <= 5, "{error}");
        rig.run(30_000);
        assert_eq!(seeks(&rig), 0);
    }
}

#[test]
fn a_pause_from_the_pod_is_carried_out_and_not_passed_back() {
    for manners in BOTH {
        let (mut rig, timeline) = started(manners);
        rig.forget();
        let at = rig.host();
        let stood = paused(1, A, timeline.position_at(at, LENGTH), at);
        rig.set(stood, LENGTH, Playable::Yes);
        rig.run(4_000);
        assert!(rig.intents().is_empty());
        assert_eq!(rig.commands()[0], Command::Pause);
        assert_eq!(rig.deck.state(), PlayerState::Paused);
        // The player ran on while it took the pause. It is put back without a sound.
        let off = rig.error_ms(&stood);
        assert!(off.abs() <= 50, "{off}");

        rig.forget();
        let resumed = playing(1, A, stood.position_ms, rig.host());
        rig.set(resumed, LENGTH, Playable::Yes);
        rig.run(8_000);
        assert!(rig.intents().is_empty());
        assert_eq!(rig.deck.state(), PlayerState::Playing);
        let error = rig.error_ms(&resumed);
        assert!(error.abs() <= 120, "{error}");
        assert_eq!(rig.commands().iter().filter(|c| **c == Command::Play).count(), 1);
    }
}

#[test]
fn a_pause_in_the_player_pauses_the_pod() {
    for manners in BOTH {
        let (mut rig, timeline) = started(manners);
        rig.forget();
        let pressed = rig.deck.press_pause(rig.now);
        rig.take(pressed);
        assert_eq!(rig.intents(), [Action::Pause]);
        // The Pod agrees 50 ms later.
        rig.run(50);
        let at = rig.host();
        rig.set(paused(1, A, timeline.position_at(at, LENGTH), at), LENGTH, Playable::Yes);
        rig.run(6_000);
        assert_eq!(rig.intents(), [Action::Pause]);
        // At most the paused player is moved to where the Pod stopped, which makes no sound.
        assert_eq!(seeks(&rig), rig.commands().len(), "{:?}", rig.commands());
        assert!(seeks(&rig) <= 1);
        assert_eq!(rig.deck.state(), PlayerState::Paused);
    }
}

#[test]
fn a_pause_in_the_player_that_the_pod_turns_down_is_undone() {
    for manners in BOTH {
        let (mut rig, timeline) = started(manners);
        rig.forget();
        let pressed = rig.deck.press_pause(rig.now);
        rig.take(pressed);
        rig.run(80);
        rig.answered(false);
        rig.run(10_000);
        assert_eq!(rig.intents(), [Action::Pause]);
        assert_eq!(rig.deck.state(), PlayerState::Playing);
        let error = rig.error_ms(&timeline);
        assert!(error.abs() <= 120, "{error}");
    }
}

#[test]
fn a_pause_in_the_player_that_gets_no_answer_is_undone_after_a_while() {
    let (mut rig, timeline) = started(Manners::LIKE_TIDAL);
    rig.forget();
    let pressed = rig.deck.press_pause(rig.now);
    rig.take(pressed);
    rig.run(2_000);
    assert_eq!(rig.deck.state(), PlayerState::Paused, "the Pod is given time to answer");
    rig.run(10_000);
    assert_eq!(rig.intents(), [Action::Pause]);
    assert_eq!(rig.deck.state(), PlayerState::Playing);
    let error = rig.error_ms(&timeline);
    assert!(error.abs() <= 120, "{error}");
}

#[test]
fn play_in_the_player_resumes_the_pod() {
    for manners in BOTH {
        let (mut rig, stood) = held(manners);
        rig.forget();
        let pressed = rig.deck.press_play(rig.now);
        rig.take(pressed);
        assert_eq!(rig.intents(), [Action::Play]);
        rig.run(60);
        let resumed = playing(1, A, stood.position_ms, rig.host());
        rig.set(resumed, LENGTH, Playable::Yes);
        rig.run(10_000);
        assert_eq!(rig.intents(), [Action::Play]);
        // The player that started it is left running. It is ahead of the Pod by the 60 ms the
        // answer took, give or take the 50 ms that a paused player may stand off.
        assert!(rig.commands().is_empty(), "{:?}", rig.commands());
        let error = rig.error_ms(&resumed);
        assert!((10..=110).contains(&error), "{error}");
    }
}

#[test]
fn a_drag_in_a_playing_player_moves_the_pod() {
    for manners in BOTH {
        let (mut rig, _) = started(manners);
        rig.forget();
        let dragged = rig.deck.drag(rig.now, 90_000);
        rig.take(dragged);
        assert_eq!(rig.intents(), [Action::Seek { position_ms: 90_000 }]);
        rig.run(40);
        let moved = playing(1, A, 90_000, rig.host());
        rig.set(moved, LENGTH, Playable::Yes);
        rig.run(10_000);
        assert_eq!(rig.intents().len(), 1);
        assert!(rig.commands().is_empty(), "{:?}", rig.commands());
        let error = rig.error_ms(&moved);
        assert!((35..=45).contains(&error), "{error}");
    }
}

#[test]
fn a_drag_in_a_paused_player_moves_the_pod() {
    for manners in BOTH {
        let (mut rig, _) = held(manners);
        rig.forget();
        let dragged = rig.deck.drag(rig.now, 30_000);
        rig.take(dragged);
        assert_eq!(rig.intents(), [Action::Seek { position_ms: 30_000 }]);
        rig.run(40);
        rig.set(paused(1, A, 30_000, rig.host()), LENGTH, Playable::Yes);
        rig.run(5_000);
        assert_eq!(rig.intents().len(), 1);
        assert!(rig.commands().is_empty(), "{:?}", rig.commands());
    }
}

#[test]
fn another_track_in_the_player_skips_the_pod() {
    let (mut rig, _) = started(Manners::LIKE_SPOTIFY);
    rig.forget();
    let picked = rig.deck.pick_other(rig.now);
    rig.take(picked);
    // Title and length do not change in the same report, so one odd report is not enough.
    rig.run(600);
    assert!(rig.intents().is_empty());
    rig.run(200);
    assert_eq!(rig.intents(), [Action::Skip { item: A }]);
    assert!(rig.commands().is_empty());

    rig.set(preparing(2, B, rig.host()), LENGTH, Playable::Yes);
    rig.run(3_000);
    assert_eq!(rig.commands(), [Command::Load { item: B, start_ms: 0 }]);
    assert_eq!(rig.deck.on(), Some(On::Item(B)));
    assert_eq!(rig.intents().len(), 1);
}

#[test]
fn a_player_with_less_of_the_track_stops_before_its_own_end() {
    for manners in BOTH {
        // The Pod's track is 200 s long. This player has an excerpt of 30 s.
        let mut rig = Rig::new(manners);
        rig.deck.disc(A, Disc { preview: true, ..Disc::of(30_000) });
        rig.set(preparing(1, A, rig.host()), LENGTH, Playable::Yes);
        rig.run(3_000);
        let timeline = playing(1, A, 0, rig.host_in(600));
        rig.set(timeline, LENGTH, Playable::Yes);
        rig.run(40_000);
        assert_eq!(rig.deck.on(), Some(On::Item(A)), "it went on to something of its own");
        assert_eq!(rig.deck.state(), PlayerState::Paused);
        assert!(rig.intents().is_empty());
        assert_eq!(loads(&rig), 1);
        let status = rig.follower.status(rig.now);
        assert!(status.parked && status.preview);
        assert_eq!(status.error_ms, None);
    }
}

#[test]
fn a_player_that_runs_off_the_end_of_its_track_is_not_read_as_a_skip() {
    // This player needs two seconds to pause, so it is past its end before the pause lands.
    let slow = Manners { pause_us: 2_000_000, ..Manners::LIKE_SPOTIFY };
    let mut rig = Rig::new(slow);
    rig.deck.disc(A, Disc::of(20_000));
    rig.set(preparing(1, A, rig.host()), LENGTH, Playable::Yes);
    rig.run(3_000);
    rig.set(playing(1, A, 0, rig.host_in(600)), LENGTH, Playable::Yes);
    rig.run(60_000);
    assert!(matches!(rig.deck.on(), Some(On::Other(_))));
    assert_eq!(rig.deck.state(), PlayerState::Paused);
    assert!(rig.intents().is_empty(), "{:?}", rig.intents());
    assert_eq!(loads(&rig), 1, "{:?}", rig.commands());
}

#[test]
fn a_side_that_comes_late_starts_in_the_middle() {
    for manners in BOTH {
        let mut rig = Rig::new(manners);
        let timeline = playing(4, A, 0, rig.host() - 60_000_000);
        rig.set(timeline, LENGTH, Playable::Yes);
        rig.run(6_000);
        let Some(Command::Load { item: A, start_ms }) = rig.commands().first().copied() else {
            panic!("no load: {:?}", rig.commands());
        };
        // Aimed at where the timeline will be once the load is done.
        assert!((61_000..63_000).contains(&start_ms), "{start_ms}");
        assert_eq!(rig.deck.state(), PlayerState::Playing);
        rig.run(20_000);
        let error = rig.error_ms(&timeline);
        assert!(error.abs() <= 120, "{error}");
        assert!(seeks(&rig) <= 2, "{:?}", rig.commands());
    }
}

#[test]
fn a_player_that_falls_behind_is_moved_once() {
    let (mut rig, timeline) = started(Manners::LIKE_SPOTIFY);
    rig.run(10_000);
    rig.forget();
    rig.deck.stall(rig.now, 400);
    rig.run(12_000);
    assert_eq!(seeks(&rig), 1, "{:?}", rig.commands());
    let error = rig.error_ms(&timeline);
    assert!(error.abs() <= 120, "{error}");
    assert!(rig.intents().is_empty());
    rig.run(60_000);
    assert_eq!(seeks(&rig), 1);
}

#[test]
fn one_report_that_is_off_moves_nobody() {
    let (mut rig, timeline) = started(Manners::LIKE_SPOTIFY);
    rig.run(10_000);
    rig.forget();
    // Spotify, 2026-12-25: one report 125 ms ahead of the ones around it.
    let mut view = rig.deck.view();
    let place = u32::try_from(rig.deck.position_ms(rig.now)).expect("a place");
    view.position = Some((place + 125, rig.now));
    rig.take(vec![(rig.now, Report::Saw(view))]);
    rig.run(30_000);
    assert!(rig.commands().is_empty(), "{:?}", rig.commands());
    assert!(rig.intents().is_empty());
    assert!(rig.error_ms(&timeline).abs() <= 120);
}

/// The Pod goes to a new host while the music runs: the clock is unknown for a moment, and then
/// it is another computer's.
#[test]
fn a_new_host_costs_one_correction_and_only_when_it_is_off() {
    for (manners, off_ms) in BOTH.into_iter().flat_map(|one| [(one, 60), (one, 220)]) {
        let (mut rig, _) = started(manners);
        rig.run(10_000);
        rig.forget();
        let out = rig.follower.set_clock(rig.now, None);
        assert!(out.is_empty(), "{out:?}");
        rig.run(2_000);
        rig.offset = 77_000_000;
        let out = rig.follower.set_clock(rig.now, Some((rig.offset, true)));
        assert!(out.is_empty(), "{out:?}");
        let place = u32::try_from(rig.deck.position_ms(rig.now)).expect("a place");
        let handed_on = playing(1, A, place + off_ms, rig.host());
        rig.set(handed_on, LENGTH, Playable::Yes);
        rig.run(60_000);
        assert!(rig.error_ms(&handed_on).abs() <= 120, "{off_ms}: {}", rig.error_ms(&handed_on));
        let wanted = usize::from(off_ms > 120);
        assert_eq!(seeks(&rig), wanted, "{off_ms}: {:?}", rig.commands());
        assert_eq!(seeks(&rig), rig.commands().len(), "{:?}", rig.commands());
        assert!(rig.intents().is_empty());
    }
}

#[test]
fn a_seek_by_the_pod_that_the_player_acts_on_late_is_learned_from() {
    // As Spotify did in the live run of 2026-12-12: after a seek in a playing player its
    // position says that the seek took about 220 ms.
    let slow = Manners { seek_playing_us: 220_000, ..Manners::LIKE_SPOTIFY };
    let (mut rig, _) = started(slow);
    rig.run(4_000);
    rig.forget();
    let first = playing(1, A, 60_000, rig.host());
    rig.set(first, LENGTH, Playable::Yes);
    rig.run(8_000);
    // The move misses, and the correction right after it is aimed with what the move showed.
    assert_eq!(seeks(&rig), 2, "{:?}", rig.commands());
    let error = rig.error_ms(&first);
    assert!(error.abs() <= 40, "{error}");

    // The next move lands in place by itself.
    rig.forget();
    let second = playing(1, A, 120_000, rig.host());
    rig.set(second, LENGTH, Playable::Yes);
    rig.run(8_000);
    assert_eq!(seeks(&rig), 1, "{:?}", rig.commands());
    let error = rig.error_ms(&second);
    assert!(error.abs() <= 40, "{error}");
    assert!(rig.intents().is_empty());
}

#[test]
fn resync_moves_a_running_player_into_place_whatever_it_reports() {
    for manners in BOTH {
        let (mut rig, timeline) = started(manners);
        rig.run(10_000);
        rig.forget();
        rig.resync();
        rig.run(4_000);
        assert_eq!(seeks(&rig), 1, "{:?}", rig.commands());
        assert_eq!(rig.commands().len(), 1);
        let error = rig.error_ms(&timeline);
        assert!(error.abs() <= 40, "{error}");
        assert!(rig.intents().is_empty());
    }
}

#[test]
fn a_track_this_side_does_not_have_is_reported_and_left_alone() {
    let mut rig = Rig::new(Manners::LIKE_TIDAL);
    let timeline = preparing(1, A, rig.host());
    rig.set(timeline, LENGTH, Playable::Unknown);
    rig.run(2_000);
    assert!(rig.commands().is_empty() && rig.readies().is_empty());

    rig.set(timeline, LENGTH, Playable::No);
    rig.run(20_000);
    assert!(rig.commands().is_empty());
    assert_eq!(
        rig.readies().iter().map(outcome).collect::<Vec<_>>(),
        [(1, ReadyOutcome::Failed, Some(LoadFailure::Unavailable))]
    );

    rig.set(preparing(2, B, rig.host()), LENGTH, Playable::Yes);
    rig.run(3_000);
    assert_eq!(rig.commands(), [Command::Load { item: B, start_ms: 0 }]);
}

/// A load that keeps failing is tried once more by itself, then reported and left alone until
/// the listener asks for a resync (2.1.2).
#[test]
fn a_load_that_keeps_failing_is_tried_once_more_then_reported() {
    let mut rig = Rig::new(Manners::LIKE_SPOTIFY);
    rig.deck.disc(A, Disc { fail: Some(LoadFailure::Player), ..Disc::of(LENGTH) });
    rig.set(preparing(1, A, rig.host()), LENGTH, Playable::Yes);
    rig.run(60_000);
    assert_eq!(loads(&rig), 2);
    assert_eq!(
        rig.readies().iter().map(outcome).collect::<Vec<_>>(),
        [(1, ReadyOutcome::Failed, Some(LoadFailure::Player))]
    );

    rig.deck.disc(A, Disc::of(LENGTH));
    rig.resync();
    rig.run(3_000);
    assert_eq!(loads(&rig), 3);
    assert_eq!(rig.readies().last().map(outcome), Some((1, ReadyOutcome::Ready, None)));
}

/// A load that fails once and works the second time is never reported as a failure (2.1.2).
#[test]
fn a_load_that_fails_once_is_tried_again_by_itself() {
    for manners in BOTH {
        let mut rig = Rig::new(manners);
        rig.deck.disc(A, Disc { fail: Some(LoadFailure::Timeout), ..Disc::of(LENGTH) });
        rig.set(preparing(1, A, rig.host()), LENGTH, Playable::Yes);
        // Both test players are done failing by 2.5 s; the retry is due 3 s after that.
        rig.run(2_500);
        assert_eq!(loads(&rig), 1);
        assert!(rig.readies().is_empty(), "{:?}", rig.readies());
        rig.deck.disc(A, Disc::of(LENGTH));
        rig.run(6_000);
        assert_eq!(loads(&rig), 2);
        assert_eq!(
            rig.readies().iter().map(outcome).collect::<Vec<_>>(),
            [(1, ReadyOutcome::Ready, None)]
        );
        assert_eq!(rig.deck.on(), Some(On::Item(A)));
    }
}

/// A player that runs off the end of the track while the Pod is still in the middle of it gets
/// the track again, once, where the Pod is (2.1.2).
#[test]
fn a_player_that_ran_ahead_off_the_end_gets_the_track_again() {
    let (mut rig, timeline) = started(Manners::LIKE_SPOTIFY);
    // The listener drags to the end of the track and the player runs off it before the Pod has
    // answered the move, which it never does.
    let reports = rig.deck.drag(rig.now, LENGTH - 200);
    rig.take(reports);
    rig.run(10_000);
    assert_eq!(loads(&rig), 2, "{:?}", rig.commands());
    assert_eq!(rig.deck.on(), Some(On::Item(A)));
    assert_eq!(rig.deck.state(), PlayerState::Playing);
    assert!(rig.error_ms(&timeline).abs() < 300, "{}", rig.error_ms(&timeline));
}

#[test]
fn a_listener_on_their_own_is_left_alone_and_can_come_back() {
    let (mut rig, timeline) = started(Manners::LIKE_SPOTIFY);
    rig.forget();
    rig.follow(false);
    assert_eq!(
        rig.readies().iter().map(outcome).collect::<Vec<_>>(),
        [(1, ReadyOutcome::Failed, Some(LoadFailure::Independent))]
    );
    let pressed = rig.deck.press_pause(rig.now);
    rig.take(pressed);
    rig.run(3_000);
    let picked = rig.deck.pick_other(rig.now);
    rig.take(picked);
    rig.run(3_000);
    assert!(rig.intents().is_empty());
    assert!(rig.commands().is_empty());

    rig.follow(true);
    rig.run(10_000);
    assert_eq!(rig.deck.on(), Some(On::Item(A)));
    assert_eq!(rig.deck.state(), PlayerState::Playing);
    assert_eq!(rig.readies().last().map(outcome), Some((1, ReadyOutcome::Ready, None)));
    let error = rig.error_ms(&timeline);
    assert!(error.abs() <= 120, "{error}");
    assert!(rig.intents().is_empty());
}

#[test]
fn the_end_of_the_queue_stops_the_player_once() {
    let (mut rig, _) = started(Manners::LIKE_TIDAL);
    rig.forget();
    rig.set(Timeline::idle(2, rig.host()), 0, Playable::Unknown);
    rig.run(3_000);
    assert_eq!(rig.commands(), [Command::Pause]);
    // What the listener does with the player after that is their business.
    let pressed = rig.deck.press_play(rig.now);
    rig.take(pressed);
    rig.run(5_000);
    assert_eq!(rig.commands(), [Command::Pause]);
    assert!(rig.intents().is_empty());
}

#[test]
fn a_closed_player_is_reported_and_picked_up_when_it_is_back() {
    let (mut rig, timeline) = started(Manners::LIKE_SPOTIFY);
    rig.forget();
    let closed = rig.deck.close(rig.now);
    rig.take(closed);
    rig.run(5_000);
    assert!(rig.commands().is_empty());
    assert_eq!(
        rig.readies().iter().map(outcome).collect::<Vec<_>>(),
        [(1, ReadyOutcome::Failed, Some(LoadFailure::Player))]
    );

    let opened = rig.deck.open(rig.now);
    rig.take(opened);
    rig.run(10_000);
    assert_eq!(rig.deck.on(), Some(On::Item(A)));
    assert_eq!(rig.deck.state(), PlayerState::Playing);
    assert_eq!(rig.readies().last().map(outcome), Some((1, ReadyOutcome::Ready, None)));
    let error = rig.error_ms(&timeline);
    assert!(error.abs() <= 120, "{error}");
}

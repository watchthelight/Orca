// <wtl> project: orca | file: crates/session/tests/together.rs | author: watchthelight </wtl>
//! A whole Pod: host and guest, a player each, and a link between them.
//!
//! The players are the test's own, with the play, pause and seek times that were measured on
//! Spotify and TIDAL. A number that comes out of here is a simulation result: it says how the
//! rules behave on those times and nothing about the real programs. The test `measured` prints
//! the numbers that `docs/architecture/synchronization.md` quotes.

mod support;

use orca_protocol::{
    Action, EndReason, Event, GuestMessage, HostMessage, ItemId, LoadFailure, Outcome,
    ParticipantId, PlayState, PlayerState, Readiness, RepeatMode, TimelineCause, TransitionReason,
};
use orca_session::{Command, Finish, GuestOutput, HostOutput, Observed, Stage, TrackMark};
use support::{
    Disc, Manners, On,
    world::{Link, World, print},
};

const A: ItemId = ItemId::from_u128(0xA1);
const B: ItemId = ItemId::from_u128(0xB2);
const C: ItemId = ItemId::from_u128(0xC3);
const LONG: u32 = 200_000;
const S: Manners = Manners::LIKE_SPOTIFY;
const T: Manners = Manners::LIKE_TIDAL;
const PAIRS: [(Manners, Manners, &str); 4] = [
    (S, T, "Spotify-like host, TIDAL-like guest"),
    (T, S, "TIDAL-like host, Spotify-like guest"),
    (S, S, "both Spotify-like"),
    (T, T, "both TIDAL-like"),
];

/// A Pod with the guest in it and the guest's clock estimate settled.
fn pod(host: Manners, guest: Manners) -> World {
    let mut world = World::new(host, guest);
    world.join();
    world.run(2_000);
    world
}

/// Run until the current item has been playing for `ms` milliseconds.
fn playing_for(world: &mut World, ms: u64) {
    for _ in 0..(ms / 10 + 2_000) {
        let timeline = world.timeline();
        if timeline.state == PlayState::Playing && world.now >= timeline.at + ms * 1000 {
            return;
        }
        world.run(10);
    }
    panic!("nothing played for {ms} ms: {:?}", world.timeline());
}

/// A Pod that plays item A, with both players settled on it.
fn playing(host: Manners, guest: Manners) -> World {
    let mut world = pod(host, guest);
    world.add(&[(A, LONG), (B, LONG), (C, LONG)]);
    playing_for(&mut world, 9_000);
    world.sent_down.clear();
    world.sent_up.clear();
    world.host_deck.given.clear();
    world.guest_deck.given.clear();
    world
}

fn events(world: &World) -> Vec<&Event> {
    world
        .sent_down
        .iter()
        .filter_map(|message| match message {
            HostMessage::Event(envelope) => Some(&envelope.ev),
            _ => None,
        })
        .collect()
}

fn retimings(world: &World) -> Vec<TimelineCause> {
    events(world)
        .into_iter()
        .filter_map(|event| match event {
            Event::Timeline { cause, .. } => Some(*cause),
            _ => None,
        })
        .collect()
}

fn transitions(world: &World) -> Vec<TransitionReason> {
    events(world)
        .into_iter()
        .filter_map(|event| match event {
            Event::Transition { reason, .. } => Some(*reason),
            _ => None,
        })
        .collect()
}

fn guest_intents(world: &World) -> Vec<Action> {
    world
        .sent_up
        .iter()
        .filter_map(|message| match message {
            GuestMessage::Intent(intent) => Some(intent.action.clone()),
            _ => None,
        })
        .collect()
}

fn ms(value: Option<u64>) -> String {
    value.map_or_else(|| "no".to_owned(), |ms| ms.to_string())
}

fn worst(apart: &[i64]) -> i64 {
    apart.iter().map(|ms| ms.abs()).max().unwrap_or(0)
}

fn seeks(given: &[(u64, Command)]) -> usize {
    given.iter().filter(|(_, command)| matches!(command, Command::Seek { .. })).count()
}

#[test]
fn both_players_start_together_whoever_uses_what() {
    for (host, guest, pair) in PAIRS {
        let mut world = pod(host, guest);
        world.add(&[(A, LONG), (B, LONG)]);
        playing_for(&mut world, 1_000);
        assert!(world.both_on(A), "{pair}");
        assert_eq!(world.host_deck.state(), PlayerState::Playing, "{pair}");
        assert_eq!(world.guest_deck.state(), PlayerState::Playing, "{pair}");
        // Neither side has started this player before, so both go by a guess.
        let first = world.apart_ms();
        assert!(first.abs() <= 300, "{pair}: {first} ms apart at the first start");
        playing_for(&mut world, 9_000);
        let apart = world.watch(60_000, 250);
        assert!(worst(&apart) <= 150, "{pair}: {} ms apart", worst(&apart));
        assert!(guest_intents(&world).is_empty(), "{pair}: {:?}", guest_intents(&world));
        assert_eq!(retimings(&world), [TimelineCause::Start], "{pair}");
        assert!(seeks(&world.host_deck.given) <= 1 && seeks(&world.guest_deck.given) <= 1);
    }
}

#[test]
fn a_pause_and_a_play_in_one_player_reach_the_other_and_nobody_answers_back() {
    for (host, guest, pair) in PAIRS {
        let mut world = playing(host, guest);
        let pressed = world.guest_deck.press_pause(world.guest_now());
        world.at_guest(pressed);
        world.run(3_000);
        assert_eq!(world.timeline().state, PlayState::Paused, "{pair}");
        assert_eq!(world.host_deck.state(), PlayerState::Paused, "{pair}");
        assert_eq!(guest_intents(&world), [Action::Pause], "{pair}");
        assert!(world.apart_ms().abs() <= 60, "{pair}: {} ms", world.apart_ms());

        let pressed = world.host_deck.press_play(world.now);
        world.at_host(pressed);
        world.run(4_000);
        assert_eq!(world.timeline().state, PlayState::Playing, "{pair}");
        assert_eq!(world.guest_deck.state(), PlayerState::Playing, "{pair}");
        // A start that is off by less than 300 ms is corrected once a second report bears it
        // out, or the first has stood for five seconds.
        world.run(4_000);
        let apart = world.watch(30_000, 250);
        assert!(worst(&apart) <= 150, "{pair}: {} ms apart", worst(&apart));
        // One pause and one play went through the Pod. Nothing came back from either player.
        assert_eq!(retimings(&world), [TimelineCause::Pause, TimelineCause::Play], "{pair}");
        assert_eq!(guest_intents(&world), [Action::Pause], "{pair}");
    }
}

#[test]
fn a_drag_in_one_player_moves_the_other() {
    for (host, guest, pair) in PAIRS {
        let mut world = playing(host, guest);
        let dragged = world.host_deck.drag(world.now, 90_000);
        world.at_host(dragged);
        world.run(6_000);
        assert_eq!(retimings(&world), [TimelineCause::Seek], "{pair}");
        assert!((95_000..97_000).contains(&world.guest_deck.position_ms(world.guest_now())));
        let apart = world.watch(20_000, 250);
        assert!(worst(&apart) <= 150, "{pair}: {} ms apart", worst(&apart));

        let dragged = world.guest_deck.drag(world.guest_now(), 30_000);
        world.at_guest(dragged);
        world.run(6_000);
        assert_eq!(guest_intents(&world), [Action::Seek { position_ms: 30_000 }], "{pair}");
        let apart = world.watch(20_000, 250);
        assert!(worst(&apart) <= 150, "{pair}: {} ms apart", worst(&apart));
        assert_eq!(retimings(&world), [TimelineCause::Seek, TimelineCause::Seek], "{pair}");
    }
}

#[test]
fn another_track_in_the_guests_player_skips_for_both() {
    let mut world = playing(S, T);
    let picked = world.guest_deck.pick_other(world.guest_now());
    world.at_guest(picked);
    world.run(1_000);
    assert_eq!(guest_intents(&world), [Action::Skip { item: A }]);
    playing_for(&mut world, 9_000);
    assert!(world.both_on(B));
    assert_eq!(transitions(&world), [TransitionReason::Skip]);
    let apart = world.watch(20_000, 250);
    assert!(worst(&apart) <= 150, "{} ms apart", worst(&apart));
    assert_eq!(guest_intents(&world).len(), 1);
}

/// YouTube Music in the middle of a song (2026-12-24), Spotify by a millisecond, and TIDAL when
/// its media session was replaced: the length moves and the song does not.
#[test]
fn a_length_that_moves_under_the_same_name_does_not_skip() {
    let mut world = playing(S, T);
    let mark = print(On::Item(A));
    for (length_ms, skips) in [(200_001, 0), (198_600, 0), (0, 0), (230_000, 1)] {
        let seen = Observed {
            state: PlayerState::Playing,
            track: Some(TrackMark { length_ms, ..mark }),
            position: world.guest_deck.view().position,
        };
        let effects = world.guest.saw(world.guest_now(), seen);
        world.guest_effects(effects);
        world.run(1_500);
        let asked = guest_intents(&world);
        assert_eq!(asked.len(), skips, "a length of {length_ms}: {asked:?}");
    }
}

#[test]
fn the_queue_plays_through_and_stops_both_players_at_its_end() {
    for (host, guest, pair) in PAIRS {
        let mut world = pod(host, guest);
        world.add(&[(A, 20_000), (B, 20_000), (C, 20_000)]);
        world.run(90_000);
        let reasons = transitions(&world);
        let ended = TransitionReason::Ended;
        assert_eq!(reasons, [TransitionReason::Start, ended, ended, ended], "{pair}");
        assert_eq!(world.timeline().state, PlayState::Idle, "{pair}");
        assert_eq!(world.host.session().queue().history().count(), 3, "{pair}");
        // Neither player went on to something of its own, and neither is left running.
        assert_eq!(world.host_deck.on(), Some(On::Item(C)), "{pair}");
        assert_eq!(world.guest_deck.on(), Some(On::Item(C)), "{pair}");
        assert_eq!(world.host_deck.state(), PlayerState::Paused, "{pair}");
        assert_eq!(world.guest_deck.state(), PlayerState::Paused, "{pair}");
        assert!(guest_intents(&world).is_empty(), "{pair}: {:?}", guest_intents(&world));
    }
}

#[test]
fn repeat_plays_the_same_track_again_on_both() {
    let mut world = pod(S, T);
    world.add(&[(A, 20_000), (B, 20_000)]);
    assert_eq!(world.host_act(Action::Repeat { mode: RepeatMode::Track }), Ok(Outcome::Applied));
    world.run(50_000);
    let reasons = transitions(&world);
    assert_eq!(
        reasons[..3],
        [TransitionReason::Start, TransitionReason::Repeat, TransitionReason::Repeat]
    );
    assert!(world.both_on(A));
    assert_eq!(world.guest_deck.state(), PlayerState::Playing);
    assert!(world.apart_ms().abs() <= 150);
}

#[test]
fn a_dropped_link_is_not_heard_and_the_guest_comes_back() {
    let mut world = playing(S, T);
    world.cut();
    assert_eq!(world.guest.session().stage(), Stage::Away);
    world.run(5_000);
    assert_eq!(world.guest.session().stage(), Stage::Joined);
    assert!(world.host.session().here(ParticipantId::GUEST));
    // The guest's player was left alone the whole time.
    assert!(world.guest_deck.given.is_empty(), "{:?}", world.guest_deck.given);
    let apart = world.watch(20_000, 250);
    assert!(worst(&apart) <= 150, "{} ms apart", worst(&apart));

    // A guest that stays away loses the seat, and the Pod goes on for the host.
    world.redial_ms = None;
    world.cut();
    world.run(125_000);
    assert!(world.host.session().guests().is_empty());
    assert!(world.host_log.iter().any(|output| matches!(output, HostOutput::SeatFree(_))));
    assert_eq!(world.guest.session().over(), Some(Finish::HostLost));
    assert_eq!(world.host_deck.state(), PlayerState::Playing);
}

#[test]
fn a_track_that_one_side_lacks_plays_on_the_other_and_one_that_nobody_has_is_passed_over() {
    let mut world = pod(S, T);
    world.guest_cannot.insert(A);
    world.host_cannot.insert(B);
    world.guest_cannot.insert(B);
    world.add(&[(A, 20_000), (B, 20_000), (C, 20_000)]);
    playing_for(&mut world, 5_000);
    // A: the host hears it, the guest's player stays as it was.
    assert_eq!(world.host_deck.on(), Some(On::Item(A)));
    assert_eq!(world.guest_deck.on(), None);
    let readiness = world.host.session().readiness();
    assert_eq!(*readiness.get(ParticipantId::GUEST), Readiness::Failed);
    assert_eq!(world.host.session().failure(ParticipantId::GUEST), Some(LoadFailure::Unavailable));
    world.run(30_000);
    // B was passed over without anybody doing anything, and C plays on both.
    assert_eq!(
        transitions(&world),
        [TransitionReason::Start, TransitionReason::Ended, TransitionReason::Unplayable]
    );
    assert!(world.both_on(C));
    assert_eq!(world.guest_deck.state(), PlayerState::Playing);
    assert!(world.apart_ms().abs() <= 300);
}

#[test]
fn the_end_of_the_pod_leaves_both_players_as_they_are() {
    let mut world = playing(T, S);
    let effects = world.host.end(world.now, EndReason::HostEnded);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        orca_session::HostEffect::Session(HostOutput::Over(EndReason::HostEnded))
    )));
    // The test carries out the sending by hand here: the guest is told and the link closes.
    for effect in effects {
        if let orca_session::HostEffect::Session(HostOutput::Send(_, message)) = effect {
            let told = world.guest.receive(world.guest_now(), message);
            assert!(told.iter().any(|effect| matches!(
                effect,
                orca_session::GuestEffect::Session(GuestOutput::Over(Finish::Ended(
                    EndReason::HostEnded
                )))
            )));
        }
    }
    world.run(10_000);
    assert!(world.host_deck.given.is_empty() && world.guest_deck.given.is_empty());
    assert_eq!(world.host_deck.state(), PlayerState::Playing);
    assert_eq!(world.guest_deck.state(), PlayerState::Playing);
    assert_eq!(world.host.deadline(), None);
    assert_eq!(world.guest.deadline(), None);
}

/// Prints the numbers that the synchronization document quotes. Run it with
/// `cargo test -p orca-session --test together measured -- --nocapture`.
#[test]
fn measured() {
    println!("simulated players; apart = host position minus guest position, in ms");
    for (host, guest, pair) in PAIRS {
        for (late_us, timers) in [(0, "exact timers"), (15_000, "timers up to 15 ms late")] {
            let mut world = World::new(host, guest);
            world.late_us = late_us;
            world.join();
            world.run(2_000);
            world.add(&[(A, 30_000), (B, 30_000), (C, LONG)]);
            playing_for(&mut world, 1_000);
            let first = (world.host_error_ms(), world.guest_error_ms(), world.apart_ms());
            playing_for(&mut world, 9_000);
            let settled = worst(&world.watch(15_000, 100));
            let corrections = (seeks(&world.host_deck.given), seeks(&world.guest_deck.given));
            // The second and third items start with what the first start showed. The silence
            // between two tracks is counted from the moment the first player stops.
            let mut stopped_at = None;
            for _ in 0..8_000 {
                world.run(1);
                let stopped = world.host_deck.state() != PlayerState::Playing
                    || world.guest_deck.state() != PlayerState::Playing;
                if stopped {
                    stopped_at = Some(world.now);
                    break;
                }
            }
            let stopped_at = stopped_at.expect("the first track ends");
            let cut_ms = 30_000 - world.host_deck.position_ms(world.now);
            playing_for(&mut world, 1_000);
            assert!(world.both_on(B), "{pair}");
            let gap_ms = (world.timeline().at.saturating_sub(stopped_at)) / 1000;
            let second = (world.host_error_ms(), world.guest_error_ms(), world.apart_ms());
            let rest = worst(&world.watch(20_000, 100));
            let later = (
                seeks(&world.host_deck.given) - corrections.0,
                seeks(&world.guest_deck.given) - corrections.1,
            );
            println!(
                "{pair}, {timers}: first start host {:+} guest {:+} apart {:+}; \
                 after correction worst {settled} (seeks host {} guest {}); \
                 second start host {:+} guest {:+} apart {:+}, worst {rest} \
                 (seeks host {} guest {}); the first track stops {cut_ms} before its end, \
                 silence between tracks {gap_ms}",
                first.0,
                first.1,
                first.2,
                corrections.0,
                corrections.1,
                second.0,
                second.1,
                second.2,
                later.0,
                later.1,
            );
        }
    }

    // How long a pause, a play and a drag take to reach the other player.
    for (host, guest, pair) in PAIRS {
        let mut world = playing(host, guest);
        let at = world.now;
        let pressed = world.guest_deck.press_pause(world.guest_now());
        world.at_guest(pressed);
        let mut pause_ms = None;
        for _ in 0..3_000 {
            world.run(1);
            if world.host_deck.state() == PlayerState::Paused {
                pause_ms = Some((world.now - at) / 1000);
                break;
            }
        }
        world.run(3_000);
        let at = world.now;
        let pressed = world.guest_deck.press_play(world.guest_now());
        world.at_guest(pressed);
        let mut play_ms = None;
        for _ in 0..5_000 {
            world.run(1);
            if world.host_deck.state() == PlayerState::Playing {
                play_ms = Some((world.now - at) / 1000);
                break;
            }
        }
        world.run(1_500);
        let resumed = world.apart_ms();
        let resumed_worst = worst(&world.watch(15_000, 100));
        println!(
            "{pair}: a pause in the guest's player stops the host's after {} ms; \
             a play starts it after {} ms, {resumed:+} apart, worst {resumed_worst}",
            ms(pause_ms),
            ms(play_ms)
        );
    }

    // A player that falls behind without saying so. How soon that is seen depends on how often
    // the player publishes its position. A player that publishes on changes only cannot show
    // it at all.
    for (every_us, cadence) in [(3_000_000, "every 3 s"), (250_000, "every 250 ms")] {
        let manners = Manners { publish_every_us: Some(every_us), ..S };
        let mut world = pod(manners, manners);
        world.add(&[(A, 20_000), (B, LONG)]);
        world.run(22_000);
        playing_for(&mut world, 9_000);
        assert!(world.both_on(B));
        let before = seeks(&world.guest_deck.given);
        let at = world.now;
        world.guest_deck.stall(world.guest_now(), 400);
        let mut corrected_ms = None;
        for _ in 0..20_000 {
            world.run(1);
            if seeks(&world.guest_deck.given) > before {
                corrected_ms = Some((world.now - at) / 1000);
                break;
            }
        }
        world.run(2_000);
        println!(
            "a stall of 400 ms in a player that publishes its position {cadence} is corrected \
             after {} ms, {:+} apart afterwards",
            ms(corrected_ms),
            world.apart_ms()
        );
    }

    // The link goes away and the guest's transport has a new connection a second later.
    let mut world = playing(S, T);
    world.redial_ms = Some(1_000);
    let at = world.now;
    let apart_before = world.apart_ms();
    world.cut();
    let mut back_ms = None;
    for _ in 0..10_000 {
        world.run(1);
        if world.guest.session().stage() == Stage::Joined {
            back_ms = Some((world.now - at) / 1000);
            break;
        }
    }
    world.run(5_000);
    println!(
        "a link that is cut and dialled again after 1 s: back in the Pod {} ms after \
         the cut, {} commands to the players, {apart_before:+} apart before and {:+} after",
        ms(back_ms),
        world.host_deck.given.len() + world.guest_deck.given.len(),
        world.apart_ms()
    );

    // A link that is slower one way than the other shifts the guest by half the difference,
    // and nothing either side can measure shows it.
    let mut world = World::new(S, S);
    world.link = Link { up_us: 60_000, down_us: 10_000, jitter_us: 0 };
    world.join();
    world.run(2_000);
    world.add(&[(A, LONG)]);
    playing_for(&mut world, 9_000);
    let status = world.guest.status(world.guest_now());
    println!(
        "link 60 ms up and 10 ms down: apart {:+}, the guest reports an error of {:+} ms",
        world.apart_ms(),
        status.error_ms.unwrap_or(0)
    );

    // A track that the guest's player has only an excerpt of.
    let mut world = pod(S, T);
    world.guest_deck.disc(A, Disc { preview: true, ..Disc::of(30_000) });
    world.add(&[(A, LONG)]);
    playing_for(&mut world, 40_000);
    println!(
        "an excerpt of 30 s on the guest: the guest's player is {:?} at {} ms while the Pod \
         is at {} ms",
        world.guest_deck.state(),
        world.guest_deck.position_ms(world.guest_now()),
        world.host.session().position(world.now)
    );
}

// <wtl> project: orca | file: crates/session/tests/pod.rs | author: watchthelight </wtl>
//! Who gets into a Pod, and what a guest can do to it once inside.

mod support;

use orca_protocol::{
    Action, Admit, GuestMessage, HostMessage, ItemId, NewItem, Outcome, ParticipantId, Permissions,
    Place, PlayState, Proof, RefuseReason, RejectReason,
};
use orca_session::{ANSWER_MS, Door, Finish, HostEffect, HostOutput, Proven, Stage, To};
use support::{
    Manners,
    world::{World, track},
};

const A: ItemId = ItemId::from_u128(0xA1);
const B: ItemId = ItemId::from_u128(0xB2);
const C: ItemId = ItemId::from_u128(0xC3);
const D: ItemId = ItemId::from_u128(0xD4);
const LONG: u32 = 200_000;

fn new() -> World {
    World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_TIDAL)
}

/// A Pod with the guest in it and three tracks, the first of them playing.
fn pod() -> World {
    let mut world = new();
    world.join();
    world.add(&[(A, LONG), (B, LONG), (C, LONG)]);
    world.run(4_000);
    world
}

/// Both sides hold the same queue.
fn same_queue(world: &World) -> bool {
    let guest = world.guest.session().queue().expect("the guest has the queue");
    let host = world.host.session().queue();
    host.snapshot() == guest.snapshot() && host.check() == guest.check()
}

fn upcoming(world: &World) -> Vec<ItemId> {
    world.host.session().queue().upcoming().map(|item| item.id).collect()
}

#[test]
fn discord_delays_only_the_listener_and_releases_a_disconnected_singer() {
    use orca_protocol::VoiceMode::*;
    let mut world = pod();
    world.run(4000);
    let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: Some(80) };
    let tuning = orca_sync::Tuning { offset_ms: 40, ..orca_sync::Tuning::BALANCED };
    world.guest.set_tuning(tuning);
    let timeline = world.timeline();
    world.host_act(mode(Sing)).expect("host sings");
    world.guest_act(mode(Listen));
    world.run(1800);
    assert_eq!(world.guest.follower().voice_delay_ms(), 160);
    let before = world.apart_ms();
    world.run(6500);
    let after = world.apart_ms();
    println!("host sings: target 200 ms, before {before} ms, after {after} ms");
    assert!((after - 200).abs() < (before - 200).abs());
    assert_eq!(i64::from(world.guest.follower().voice_delay_ms()), 160 - world.host_error_ms());
    assert_eq!(world.host.follower().voice_delay_ms(), 0);
    assert_eq!(world.timeline(), timeline);
    assert!((after - 200).abs() < 60, "relative delay {after}");
    world.guest_act(mode(Sing));
    world.host_act(mode(Listen)).expect("pass the turn");
    world.run(3000);
    assert_eq!(world.guest.follower().voice_delay_ms(), 0);
    assert_eq!(world.guest.follower().tuning(), &tuning);
    // The new singer hears the beat 40 ms late due to their manual offset.
    assert_eq!(world.host.follower().voice_delay_ms(), 200);
    assert!((world.host_error_ms() + 200).abs() < 60, "host error {}", world.host_error_ms());
    world.cut();
    world.run(100);
    assert_eq!(world.host.follower().voice_delay_ms(), 0);
    assert_eq!(world.host.session().voices().active, 0);
}

#[test]
fn discord_listener_resync_moves_playback_by_the_signed_offset() {
    use orca_protocol::VoiceMode::*;
    let mut world = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_SPOTIFY);
    world.join();
    world.add(&[(A, LONG)]);
    world.run(8000);
    let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: None };
    world.host_act(mode(Sing)).expect("host sings");
    world.guest_act(mode(Listen));
    world.run(12000);
    let timeline = world.timeline();
    for offset_ms in [50, -50, 0] {
        world.guest.set_tuning(orca_sync::Tuning { offset_ms, ..Default::default() });
        let effects = world.guest.resync(world.guest_now());
        world.guest_effects(effects);
        world.run(4000);
        let target = 120 + i64::from(offset_ms);
        let gap = world.apart_ms();
        println!("manual {offset_ms}, target {target}, simulated gap {gap}");
        assert!(gap.abs_diff(target) <= 40);
        assert_eq!(world.guest.follower().tuning().offset_ms, offset_ms);
        assert_eq!(world.timeline(), timeline);
    }
}

#[test]
fn discord_output_estimates_and_confirmation_follow_the_active_singer() {
    use orca_protocol::VoiceMode::*;
    for host_sings in [false, true] {
        let mut world = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_SPOTIFY);
        world.join();
        world.add(&[(A, LONG)]);
        world.run(8000);
        let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: Some(80) };
        world.host_act(mode(if host_sings { Sing } else { Listen })).expect("host");
        world.guest_act(mode(if host_sings { Listen } else { Sing }));
        assert_ne!(world.host.voice_synced(world.now), Some(true));
        for _ in 0..8 {
            world.host.set_voice_output(world.now, if host_sings { 125 } else { 0 }, 0);
            world.guest.set_voice_output(world.guest_now(), if host_sings { 0 } else { 125 }, 0);
            world.run(3000);
        }
        let gap = if host_sings { world.apart_ms() } else { -world.apart_ms() };
        let synced =
            (world.host.voice_synced(world.now), world.guest.voice_synced(world.guest_now()));
        println!("host sings {host_sings}, target 285, gap {gap}, confirmed {synced:?}");
        assert!(gap.abs_diff(285) <= 40);
        assert_eq!(synced, (Some(true), Some(true)));
        world.run(26000);
        let gap = if host_sings { world.apart_ms() } else { -world.apart_ms() };
        assert!(gap.abs_diff(160) <= 40, "expired gap {gap}");
        world.guest_act(mode(Off));
        world.run(1000);
        assert_eq!(world.host.voice_synced(world.now), None);
        assert_eq!(world.guest.voice_synced(world.guest_now()), None);
    }
}

#[test]
fn discord_verifies_both_players_as_receiver_delay_rises_and_falls() {
    use orca_protocol::VoiceMode::*;
    for host_sings in [true, false] {
        let mut w = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_SPOTIFY);
        w.join();
        w.add(&[(A, LONG)]);
        w.run(8000);
        let choose = |singing| Action::Voice {
            mode: Some(if singing { Sing } else { Listen }),
            ping_ms: Some(if singing { 30 } else { 50 }),
        };
        w.host_act(choose(host_sings)).expect("host role");
        w.guest_act(choose(!host_sings));
        let timeline = w.timeline();
        // Measured gap includes the voice path plus the two output terms.
        // 40 framing + (30 + 50) / 2 + 125 singer - 20 listener = 185.
        for buffer in [40, 940, 40] {
            for _ in 0..8 {
                w.host.set_voice_output(w.now, 125, -20);
                w.guest.set_voice_output(w.guest_now(), 125, -20);
                w.host.voice_scan(Some(if host_sings { 30 } else { 50 }), true, true);
                w.guest.voice_scan(Some(if host_sings { 50 } else { 30 }), true, true);
                w.host.set_voice_buffer(Some(if host_sings { 800 } else { buffer }));
                w.guest.set_voice_buffer(Some(if host_sings { buffer } else { 800 }));
                w.run(3000);
            }
            let gap = if host_sings { w.apart_ms() } else { -w.apart_ms() };
            println!("host sings {host_sings}, buffer {buffer}, gap {gap}");
            assert!(gap.abs_diff(185 + i64::from(buffer)) <= 40);
            assert_eq!(w.host.voice_synced(w.now), Some(true));
            assert_eq!(w.guest.voice_synced(w.guest_now()), Some(true));
            assert!(w.host.voice_complete(w.now) && w.guest.voice_complete(w.guest_now()));
            assert_eq!(w.timeline(), timeline);
        }
        // Player positions still agree but the listener lost Call Debug.
        w.host.voice_scan(Some(if host_sings { 30 } else { 50 }), true, false);
        w.guest.voice_scan(Some(if host_sings { 50 } else { 30 }), true, false);
        w.run(2500);
        assert!(!w.host.voice_complete(w.now) && !w.guest.voice_complete(w.guest_now()));
    }
}

fn error_summary(mut v: Vec<i64>) -> (usize, i64, i64, i64) {
    v.sort_unstable();
    let n = v.len();
    (n, i64::midpoint(v[(n - 1) / 2], v[n / 2]), v[(n * 95).div_ceil(100) - 1], v[n - 1])
}

#[test]
fn discord_tracks_singers_ahead_and_behind_across_jitter_and_seek_costs() {
    use orca_protocol::VoiceMode::*;
    let mut errors = [Vec::new(), Vec::new()];
    for host_sings in [false, true] {
        for play_us in [45_000, 85_000, 135_000, 195_000, 245_000] {
            for seek_playing_us in [60_000, 110_000, 150_000] {
                for jitter_us in [4_000, 30_000] {
                    for (i, bucket) in errors.iter_mut().enumerate() {
                        let singer = Manners { play_us, ..Manners::LIKE_SPOTIFY };
                        let listener = Manners { seek_playing_us, ..Manners::LIKE_SPOTIFY };
                        let mut world = if host_sings {
                            World::new(singer, listener)
                        } else {
                            World::new(listener, singer)
                        };
                        world.hide_voice_timing = i == 0;
                        world.link.jitter_us = jitter_us;
                        world.late_us = 4_000;
                        world.host.set_seek_lead_guess(105);
                        world.guest.set_seek_lead_guess(105);
                        world.join();
                        world.add(&[(A, LONG)]);
                        world.run(8000);
                        let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: Some(80) };
                        world.host_act(mode(if host_sings { Sing } else { Listen })).expect("host");
                        world.guest_act(mode(if host_sings { Listen } else { Sing }));
                        world.run(15000);
                        let gap = if host_sings { world.apart_ms() } else { -world.apart_ms() };
                        bucket.push((gap - 160).abs());
                    }
                }
            }
        }
    }
    let measures = errors.map(error_summary);
    println!("cases, median, p95, max (ms), network only and with player reports: {measures:?}");
    assert!(measures[1].1 < measures[0].1);
    assert!(measures[1].2 < measures[0].2);
}

#[test]
fn discord_handles_asymmetry_and_changing_seek_costs_without_constant_seeks() {
    use orca_protocol::VoiceMode::*;
    let mut errors = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut clock_errors = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut most = 0;
    for host_sings in [false, true] {
        for up_us in [12_000, 45_000, 82_000] {
            for phase in 0..4 {
                for (i, bucket) in errors.iter_mut().enumerate() {
                    let mut world = World::new(Manners::LIKE_SPOTIFY, Manners::LIKE_SPOTIFY);
                    world.hide_voice_timing = i == 0;
                    world.exact_clock = i == 2;
                    world.link.up_us = up_us;
                    world.link.down_us = 95_000 - up_us;
                    world.link.jitter_us = 15_000;
                    world.late_us = 5_000;
                    world.host.set_seek_lead_guess(180);
                    world.guest.set_seek_lead_guess(180);
                    world.join();
                    world.add(&[(A, LONG)]);
                    world.run(8000);
                    world.host_deck.given.clear();
                    world.guest_deck.given.clear();
                    let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: Some(100) };
                    world.host_act(mode(if host_sings { Sing } else { Listen })).expect("host");
                    world.guest_act(mode(if host_sings { Listen } else { Sing }));
                    for second in 0..60 {
                        // Independent local references with a combined 5 ms residual bias.
                        // First available after two checks. Refresh after 32 seconds.
                        if i == 3 && matches!(second, 9 | 41) {
                            let host = orca_protocol::clock::UtcAnchor {
                                unix_zero_us: 1_700_000_000_000_000,
                                measured_us: world.now,
                                uncertainty_us: 10_000,
                            };
                            world.host.set_utc(Some(host));
                            world.guest.set_utc(Some(orca_protocol::clock::UtcAnchor {
                                unix_zero_us: host.unix_zero_us - world.ahead + 5000,
                                measured_us: world.guest_now(),
                                ..host
                            }));
                        }
                        let cost = [115_000, 152_000, 203_000, 240_000][(phase + second) % 4];
                        world.host_deck.manners.seek_playing_us = cost;
                        world.guest_deck.manners.seek_playing_us = cost;
                        world.run(1000);
                        if second >= 10 {
                            let gap = if host_sings { world.apart_ms() } else { -world.apart_ms() };
                            bucket.push((gap - 180).abs());
                            let host =
                                world.guest.session().host_time(world.guest_now()).expect("clock");
                            clock_errors[i]
                                .push(i64::try_from(host.abs_diff(world.now)).expect("us"));
                        }
                    }
                    let commands =
                        if host_sings { &world.guest_deck.given } else { &world.host_deck.given };
                    most = most.max(commands.len());
                    // Initial delay, singer adjustment and the normal limit of four corrections.
                    assert!(commands.len() <= 6, "{host_sings} {up_us} {phase} {i} {commands:?}");
                }
            }
        }
    }
    let results = errors.map(error_summary);
    let clocks = clock_errors.map(error_summary);
    println!("No singer reports / automatic / exact clock / UTC references");
    println!("clock error, n/median/p95/max (us) {clocks:?}");
    println!("variable seek costs, n/median/p95/max (ms) {results:?}, most commands {most}");
    assert_eq!(clocks[2], (1200, 0, 0, 0));
    assert!(clocks[3].2 < clocks[1].2);
    assert!(results[3].1 <= results[1].1 && results[3].2 <= results[1].2);
    assert!(results[3].3 <= 130, "worst transient {:?}", results[3]);
    assert!(results[1].1 < results[0].1);
    assert!(results[1].2 < results[0].2);
}

#[test]
fn discord_utc_anchors_correct_an_uneven_path_and_expire() {
    use orca_protocol::{VoiceMode::*, clock::UtcAnchor};
    let mut world = new();
    world.link.up_us = 82_000;
    world.link.down_us = 12_000;
    world.link.jitter_us = 0;
    world.join();
    world.run(3000);
    let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: Some(40) };
    let host = UtcAnchor {
        unix_zero_us: 1_700_000_000_000_000,
        measured_us: world.now,
        uncertainty_us: 3000,
    };
    let guest = UtcAnchor {
        unix_zero_us: host.unix_zero_us - world.ahead,
        measured_us: world.guest_now(),
        ..host
    };
    let estimate = |w: &World| w.guest.session().clock_estimate(w.guest_now()).expect("clock");
    world.host.set_utc(Some(host));
    world.guest.set_utc(Some(guest));
    world.host_act(mode(Sing)).expect("singer");
    world.run(2000);
    assert!(!world.guest.session().wants_utc());
    assert!(world.guest.session().host_status().expect("report").utc_anchor.is_none());
    assert!(!estimate(&world).utc_checked);
    let error =
        |w: &World| w.guest.session().host_time(w.guest_now()).expect("host time").abs_diff(w.now);
    assert_eq!(error(&world), 35_000);
    world.guest_act(mode(Listen));
    world.run(2000);
    assert!(world.guest.session().wants_utc());
    assert!(estimate(&world).utc_checked);
    assert_eq!(error(&world), 0);
    world.run(76000);
    assert!(!estimate(&world).utc_checked);
    assert_eq!(error(&world), 35_000);
    world.guest_act(mode(Off));
    assert!(!world.guest.session().wants_utc());
}

#[test]
fn discord_lead_is_sent_only_to_capable_listeners() {
    use orca_protocol::VoiceMode::*;
    let mut world = pod();
    let mut hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("hello");
    hello.minor = orca_protocol::MINOR_VOICE;
    let key = [56; 32];
    assert_eq!(world.host.knock(world.now, key, &hello).0, Door::Proof);
    assert_eq!(world.host.proof(world.now, key, &hello, Proven::Link).0, Door::Open);
    let mode = |mode| Action::Voice { mode: Some(mode), ping_ms: Some(40) };
    world.host_act(mode(Sing)).expect("singer");
    let legacy = ParticipantId::ALL[2];
    let generation = world.timeline().generation;
    let listen = || {
        GuestMessage::Intent(orca_protocol::Intent {
            op: orca_protocol::OpId::random(),
            base_rev: 0,
            generation,
            action: mode(Listen),
        })
    };
    world.host.receive(world.now, legacy, listen());
    assert!(world.host.session().voices().seats.iter().any(|s| s.who == legacy));
    let mut status = *world.guest.session().host_status().expect("report");
    status.utc_anchor = Some(orca_protocol::clock::UtcAnchor {
        unix_zero_us: 1_700_000_000_000_000,
        measured_us: world.now,
        uncertainty_us: 2000,
    });
    status.singer_lead_ms = Some(-55);
    status.voice_timing =
        Some(orca_protocol::VoiceTiming { output_ms: 125, synced: true, check: None });
    let recipients = |world: &World| {
        world
            .host
            .session()
            .report(status)
            .into_iter()
            .filter_map(|out| match out {
                HostOutput::Send(To::One(id), HostMessage::Status(s)) => {
                    assert_eq!(s.voice_timing.is_some(), s.singer_lead_ms.is_some());
                    assert_eq!(s.utc_anchor.is_some(), s.singer_lead_ms.is_some());
                    s.singer_lead_ms.map(|_| id)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(recipients(&world).is_empty());
    // Apply this directly so the simulated transport still has a single guest.
    world.host.receive(world.now, ParticipantId::GUEST, listen());
    assert_eq!(recipients(&world), [ParticipantId::GUEST]);
}

#[test]
fn discord_turns_are_never_sent_to_an_older_guest() {
    let mut world = pod();
    let mut hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("hello");
    hello.minor = 9;
    let key = [55; 32];
    assert_eq!(world.host.knock(world.now, key, &hello).0, Door::Proof);
    assert_eq!(world.host.proof(world.now, key, &hello, Proven::Link).0, Door::Open);
    let (_, effects) = world.host.act(
        world.now,
        Action::Voice { mode: Some(orca_protocol::VoiceMode::Sing), ping_ms: None },
    );
    let updates = effects
        .iter()
        .filter_map(|e| match e {
            HostEffect::Session(HostOutput::Send(to, HostMessage::Voices(_))) => Some(*to),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(updates, [To::One(ParticipantId::GUEST)]);
}

#[test]
fn a_link_joins_automatically_and_a_code_waits_when_approval_is_enabled() {
    let mut world = new();
    world.add(&[(A, LONG), (B, LONG)]);
    world.run(3_000);
    world.join();
    assert_eq!(world.guest.session().stage(), Stage::Joined);
    assert!(world.host.session().here(ParticipantId::GUEST));
    // The guest came into a Pod that was already playing and has all of it.
    assert!(same_queue(&world));
    assert_eq!(world.guest.session().timeline(), Some(world.timeline()));

    let mut world = new();
    world.host.set_confirm_everyone(true);
    world.proven = Proven::Code;
    world.dial(Some(Proof([3; 32])));
    world.run(500);
    assert_eq!(world.guest.session().stage(), Stage::Waiting);
    assert!(world.host.session().asking().is_some());
    assert!(world.host.session().guests().is_empty());
    world.answer(true);
    world.run(500);
    assert_eq!(world.guest.session().stage(), Stage::Joined);
}

#[test]
fn the_host_can_say_no_or_nothing_and_a_proof_that_opens_nothing_is_refused() {
    let refused = |world: &World| match world.guest.session().over() {
        Some(Finish::Refused(reason)) => Some(reason),
        _ => None,
    };

    let mut world = new();
    world.host.set_confirm_everyone(true);
    world.proven = Proven::Code;
    world.dial(Some(Proof([3; 32])));
    world.run(500);
    world.answer(false);
    world.run(500);
    assert_eq!(refused(&world), Some(RefuseReason::Declined));
    assert!(world.host.session().guests().is_empty());

    let mut world = new();
    world.host.set_confirm_everyone(true);
    world.proven = Proven::Code;
    world.dial(Some(Proof([3; 32])));
    world.run(u64::from(ANSWER_MS) + 2_000);
    assert_eq!(refused(&world), Some(RefuseReason::NoAnswer));
    assert!(world.host.session().asking().is_none());

    let mut world = new();
    world.proven = Proven::Invalid;
    world.dial(Some(Proof([3; 32])));
    world.run(500);
    assert_eq!(refused(&world), Some(RefuseReason::Invitation));
    assert!(world.host.session().guests().is_empty());
}

#[test]
fn every_seat_fills_in_order_and_a_ninth_person_does_not_get_in() {
    let mut world = pod();
    let hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("the guest said hello");
    // Six more people, each with an invitation that is good, take the guest seats 2 to 7 in
    // order (docs/decisions/0019-eight-person-pods.md).
    for (at, seat) in ParticipantId::GUESTS.into_iter().enumerate().skip(1) {
        let key = [8 + at as u8; 32];
        let (door, _) = world.host.knock(world.now, key, &hello);
        assert_eq!(door, Door::Proof);
        let (door, effects) = world.host.proof(world.now, key, &hello, Proven::Link);
        assert_eq!(door, Door::Open);
        let welcomed = effects.iter().any(|effect| {
            matches!(
                effect,
                HostEffect::Session(HostOutput::Send(To::One(to), HostMessage::Welcome(welcome)))
                    if *to == seat && welcome.you == seat
            )
        });
        assert!(welcomed, "{effects:?}");
        // The first guest is told who came in.
        let told = effects.iter().any(|effect| {
            matches!(
                effect,
                HostEffect::Session(HostOutput::Send(
                    To::One(ParticipantId::GUEST),
                    HostMessage::Event(_)
                ))
            )
        });
        assert!(told, "{effects:?}");
        assert_eq!(world.host.session().guests().len(), at + 1);
    }
    assert_eq!(world.host.session().guests().len(), 7);

    // A ninth does not get in, with an invitation or claiming a seat.
    let stranger = [99; 32];
    let (door, effects) = world.host.knock(world.now, stranger, &hello);
    assert_eq!((door, effects.len()), (Door::Refuse(RefuseReason::Full), 0));
    let mut claim = hello.clone();
    claim.admit = Admit::Seat;
    let (door, effects) = world.host.knock(world.now, stranger, &claim);
    assert_eq!((door, effects.len()), (Door::Refuse(RefuseReason::Expired), 0));
    // The same while the first guest is away, when its seat stands empty but is kept.
    world.redial_ms = None;
    world.cut();
    let (door, _) = world.host.knock(world.now, stranger, &claim);
    assert_eq!(door, Door::Refuse(RefuseReason::Expired));
    let (door, _) = world.host.knock(world.now, stranger, &hello);
    assert_eq!(door, Door::Refuse(RefuseReason::Full));
    assert_eq!(world.host.session().guests().len(), 7);
}

#[test]
fn a_guest_of_an_older_version_is_refused() {
    let mut world = pod();
    let mut hello = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Hello(hello) => Some(hello.clone()),
            _ => None,
        })
        .expect("the guest said hello");
    hello.minor = 1;
    let (door, _) = world.host.knock(world.now, [7; 32], &hello);
    assert_eq!(door, Door::Refuse(RefuseReason::Version));
}

#[test]
fn the_guest_edits_the_queue_and_both_hold_the_same() {
    let mut world = pod();
    let items = vec![NewItem { id: D, track: track("Another", LONG), note: None }];
    let added = world.guest_act(Action::Add { items, place: Place::Next });
    let moved = world.guest_act(Action::Move { item: C, place: Place::Before { item: D } });
    let removed = world.guest_act(Action::Remove { item: B });
    // Before the host has answered, the guest already sees what it asked for, and knows that
    // three of its changes are drawn in without an answer.
    let view = world.guest.session().view(world.guest_now()).expect("joined");
    assert_eq!(view.upcoming().map(|item| item.id).collect::<Vec<_>>(), [C, D]);
    assert_eq!(world.guest.session().drawn_intents(), 3);
    world.run(500);
    assert_eq!(upcoming(&world), [C, D]);
    assert!(same_queue(&world));
    let answers: Vec<_> = world.answers.iter().map(|(op, outcome, _)| (*op, *outcome)).collect();
    assert_eq!(
        answers,
        [(added, Outcome::Applied), (moved, Outcome::Applied), (removed, Outcome::Applied)]
    );
    assert_eq!(world.guest.session().waiting_intents(), 0);
    assert_eq!(world.guest.session().drawn_intents(), 0);
}

/// The interface says what the host agreed to, so it has to know when the queue it is shown is
/// the host's own. That is when nothing of this side is drawn in without an answer: the host
/// describes a change before it answers the intent that asked for it.
#[test]
fn with_nothing_drawn_in_the_guest_shows_the_queue_of_the_host() {
    let mut world = pod();
    world.add(&[(D, LONG)]);
    world.run(500);
    assert_eq!(upcoming(&world), [B, C, D]);
    // The guest carries D up twice. Before either move arrives the host takes B out, so the
    // second move names a neighbour that is gone: the host takes the first and not the second.
    let first = world.guest_act(Action::Move { item: D, place: Place::Before { item: C } });
    let second = world.guest_act(Action::Move { item: D, place: Place::Before { item: B } });
    assert_eq!(world.host_act(Action::Remove { item: B }), Ok(Outcome::Applied));
    assert_eq!(world.guest.session().drawn_intents(), 2);
    let shown = |world: &World| -> Vec<ItemId> {
        let view = world.guest.session().view(world.guest_now()).expect("joined");
        view.upcoming().map(|item| item.id).collect()
    };
    // What was asked for shows at once: D in front.
    assert_eq!(shown(&world), [D, B, C]);
    let mut clean = 0;
    for _ in 0..200 {
        world.run(5);
        if world.guest.session().drawn_intents() == 0 {
            clean += 1;
            assert_eq!(
                shown(&world),
                upcoming(&world),
                "a queue with nothing drawn in is the host's"
            );
        }
    }
    assert!(clean > 0, "both intents were answered");
    let answers: Vec<_> = world.answers.iter().map(|(op, outcome, _)| (*op, *outcome)).collect();
    assert_eq!(answers, [(first, Outcome::Applied), (second, Outcome::Rejected)]);
    // D stands where the first move put it, not where the second asked for.
    assert_eq!(shown(&world), [D, C]);
    assert!(same_queue(&world));
}

#[test]
fn the_same_intent_twice_is_carried_out_once() {
    let mut world = pod();
    world.sent_up.clear();
    world.guest_act(Action::Remove { item: B });
    world.run(500);
    let intent = world
        .sent_up
        .iter()
        .find_map(|message| match message {
            GuestMessage::Intent(intent) => Some(intent.clone()),
            _ => None,
        })
        .expect("the intent went out");
    let before = (world.host.session().queue().rev(), world.host.session().seq());
    let effects =
        world.host.receive(world.now, ParticipantId::GUEST, GuestMessage::Intent(intent.clone()));
    let acks: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            HostEffect::Session(HostOutput::Send(_, HostMessage::Ack(ack))) => Some(*ack),
            _ => None,
        })
        .collect();
    assert_eq!(effects.len(), 1, "{effects:?}");
    assert_eq!((acks[0].op, acks[0].outcome), (intent.op, Outcome::Applied));
    assert_eq!((world.host.session().queue().rev(), world.host.session().seq()), before);
    assert_eq!(upcoming(&world), [C]);
}

#[test]
fn a_guest_without_the_right_is_told_no() {
    let mut world = pod();
    let permissions = Permissions { queue: false, playback: true };
    let effects = world.host.set_permissions(world.now, permissions);
    world.host_effects(effects);
    world.run(200);
    assert_eq!(world.guest.session().permissions(), Some(permissions));
    let add = world.guest_act(Action::Add {
        items: vec![NewItem { id: D, track: track("Another", LONG), note: None }],
        place: Place::End,
    });
    let pause = world.guest_act(Action::Pause);
    world.run(500);
    assert_eq!(
        world.answers,
        [(add, Outcome::Rejected, Some(RejectReason::NotAllowed)), (pause, Outcome::Applied, None)]
    );
    assert_eq!(upcoming(&world), [B, C]);
    // What the guest showed for a moment is gone again.
    assert!(same_queue(&world));
    let view = world.guest.session().view(world.guest_now()).expect("joined");
    assert_eq!(view.upcoming().count(), 2);
}

const E: ItemId = ItemId::from_u128(0xE5);

/// A Pod of the host's B and C and the guest's D and E to come, A playing.
fn two_people_in_the_queue() -> World {
    let mut world = pod();
    let guest_adds = |id: ItemId| Action::Add {
        items: vec![NewItem { id, track: track("The guest's", LONG), note: None }],
        place: Place::End,
    };
    world.guest_act(guest_adds(D));
    world.guest_act(guest_adds(E));
    world.run(500);
    assert_eq!(upcoming(&world), [B, C, D, E]);
    world.answers.clear();
    world
}

#[test]
fn a_guest_balances_the_queue_and_both_hold_the_order_the_host_worked_out() {
    let mut world = two_people_in_the_queue();
    let rev = world.host.session().queue().rev();
    let balance = world.guest_act(Action::Balance);
    world.run(500);
    assert_eq!(world.answers, [(balance, Outcome::Applied, None)]);
    // The host's first upcoming track stays first, and the two take turns.
    assert_eq!(upcoming(&world), [B, D, C, E]);
    assert_eq!(world.host.session().queue().rev(), rev + 1);
    assert!(same_queue(&world));
    // Both sides know who pressed it: the event says so.
    let by = Some((rev + 1, ParticipantId::GUEST));
    assert_eq!(world.host.session().reordered(), by);
    assert_eq!(world.guest.session().reordered(), by);

    // Balanced already: the host says it did nothing, and the revision stays.
    world.answers.clear();
    let again = world.guest_act(Action::Balance);
    world.run(500);
    assert_eq!(world.answers, [(again, Outcome::Noop, None)]);
    assert_eq!(world.host.session().queue().rev(), rev + 1);
    assert!(same_queue(&world));
}

#[test]
fn the_hosts_own_balance_reaches_the_guest_as_the_reordered_event() {
    let mut world = two_people_in_the_queue();
    let result = world.host_act(Action::Balance);
    assert_eq!(result, Ok(Outcome::Applied));
    world.run(500);
    assert_eq!(upcoming(&world), [B, D, C, E]);
    assert!(same_queue(&world));
    // The host's own press is the host's seat.
    assert_eq!(world.guest.session().reordered().map(|(_, who)| who), Some(ParticipantId::HOST));
}

#[test]
fn a_locked_queue_refuses_the_balance_and_nothing_moves() {
    let mut world = two_people_in_the_queue();
    let permissions = Permissions { queue: false, playback: true };
    let effects = world.host.set_permissions(world.now, permissions);
    world.host_effects(effects);
    world.run(200);
    let before = upcoming(&world);
    let balance = world.guest_act(Action::Balance);
    world.run(500);
    assert_eq!(world.answers, [(balance, Outcome::Rejected, Some(RejectReason::NotAllowed))]);
    assert_eq!(upcoming(&world), before);
    assert!(same_queue(&world));
}

/// What a host of minor 8 or less does with the word `balance`: it reads it as an action it
/// does not know and says `invalid`, changing nothing. This build's `Action::Unknown` is the
/// same arm, so the guest of 3.0 asks only a host of minor 9 (`knows_balance`).
#[test]
fn an_action_the_host_does_not_know_changes_nothing_and_is_invalid() {
    let mut world = two_people_in_the_queue();
    let before = upcoming(&world);
    let unknown = world.guest_act(Action::Unknown);
    world.run(500);
    assert_eq!(world.answers, [(unknown, Outcome::Rejected, Some(RejectReason::Invalid))]);
    assert_eq!(upcoming(&world), before);
}

#[test]
fn a_missed_event_is_made_up_from_a_snapshot() {
    let mut world = pod();
    world.lose_events = 1;
    assert_eq!(world.host_act(Action::Remove { item: B }), Ok(Outcome::Applied));
    world.run(300);
    // Nothing tells the guest yet that something is missing.
    assert!(!same_queue(&world));
    assert_eq!(world.host_act(Action::Remove { item: C }), Ok(Outcome::Applied));
    world.run(500);
    assert_eq!(world.guest.session().resyncs(), 1);
    assert!(same_queue(&world));
    assert_eq!(world.guest.session().seq(), world.host.session().seq());
}

/// YouTube Music without Premium plays an advertisement in front of a track. The side whose
/// player does so says it, and the host tells everyone, so every screen can say whose
/// advertisement the Pod waits for.
#[test]
fn everyone_hears_whose_player_plays_an_advertisement() {
    let mut world = pod();
    let guest = world.guest.session().you();
    world.guest_act(Action::Advert { on: true });
    world.run(500);
    assert_eq!(world.host.session().adverts(), [guest]);
    assert_eq!(world.guest.session().adverts(), [guest]);
    // The host's own player says it through the host's own side.
    assert_eq!(world.host_act(Action::Advert { on: true }), Ok(Outcome::Applied));
    assert_eq!(world.host_act(Action::Advert { on: true }), Ok(Outcome::Noop));
    world.run(500);
    assert_eq!(world.guest.session().adverts(), [ParticipantId::HOST, guest]);
    world.guest_act(Action::Advert { on: false });
    world.host_act(Action::Advert { on: false }).expect("taken back");
    world.run(500);
    assert!(world.host.session().adverts().is_empty());
    assert!(world.guest.session().adverts().is_empty());
}

/// Before a track is queued, a side asks who can play it. The host passes the question to
/// everyone and the answers back, and both sides hold the same record of it.
#[test]
fn a_question_about_tracks_reaches_everyone_and_so_do_the_answers() {
    use orca_protocol::AvailabilityState::{Matched, Unavailable};
    let mut world = pod();
    let guest = world.guest.session().you();
    let tracks = vec![track("One", LONG), track("Two", LONG)];
    world.guest_act(Action::Ask { n: 1, tracks: tracks.clone() });
    world.run(500);
    assert_eq!(world.host.session().asks().question(guest).map(|ask| ask.n), Some(1));
    assert_eq!(world.guest.session().asks().question(guest).map(|ask| &ask.tracks), Some(&tracks));
    // The host answers from its own side, the guest from its own.
    let found = vec![Matched, Unavailable];
    assert_eq!(
        world.host_act(Action::Answer { asker: guest, n: 1, found: found.clone() }),
        Ok(Outcome::Applied)
    );
    world.guest_act(Action::Answer { asker: guest, n: 1, found: vec![Matched, Matched] });
    world.run(500);
    for asks in [world.host.session().asks(), world.guest.session().asks()] {
        assert_eq!(
            asks.answers(guest),
            [(ParticipantId::HOST, found.as_slice()), (guest, [Matched, Matched].as_slice())]
        );
    }
    // An answer to a question that was replaced is not passed on.
    world.guest_act(Action::Ask { n: 2, tracks: vec![track("Three", LONG)] });
    world.run(500);
    assert_eq!(world.host_act(Action::Answer { asker: guest, n: 1, found }), Ok(Outcome::Noop));
    assert!(world.guest.session().asks().answers(guest).is_empty());
    // Taken back.
    world.guest_act(Action::Ask { n: 3, tracks: Vec::new() });
    world.run(500);
    assert!(world.host.session().asks().question(guest).is_none());
}

/// A question is no way to send more than a few tracks.
#[test]
fn a_question_with_too_many_tracks_is_refused() {
    let mut world = pod();
    let tracks = vec![track("One", LONG); orca_protocol::ASK_MOST + 1];
    assert_eq!(world.host_act(Action::Ask { n: 1, tracks }), Err(RejectReason::Invalid));
}

/// Tells both the guest's side and the Pod about an advertisement, as the engine does.
fn guest_advert(world: &mut World, on: bool) {
    let now = world.guest_now();
    world.guest.set_advert(now, on);
    world.guest_act(Action::Advert { on });
}

/// A Pod that goes on to a track the guest's player takes `load_ms` to hold, behind an
/// advertisement.
fn behind_an_advertisement(load_ms: u64) -> World {
    let mut world = pod();
    world.guest_deck.manners.load_us = load_ms * 1_000;
    world.host_act(Action::Skip { item: A }).expect("the host may skip");
    guest_advert(&mut world, true);
    world
}

/// The next track waits for a side whose player plays an advertisement, past the usual time
/// for a load, and starts once the advertisement is over and the track is there. One of 190 s
/// was seen on YouTube Music on 2026-12-25.
#[test]
fn the_pod_waits_for_a_long_advertisement() {
    let mut world = behind_an_advertisement(192_000);
    world.run(190_000);
    assert_eq!(world.timeline().state, PlayState::Preparing, "still waiting at 190 s");
    assert!(world.host.session().adverts().contains(&world.guest.session().you()));
    // The advertisement is over. The guest's player holds the track two seconds later, and
    // nobody starts before that.
    guest_advert(&mut world, false);
    world.run(1_000);
    assert_eq!(world.timeline().state, PlayState::Preparing, "the track is not there yet");
    world.run(5_000);
    assert_eq!(world.timeline().state, PlayState::Playing);
    assert!(world.both_on(B), "both players hold the next track");
    assert_eq!(world.guest_deck.count_loads(B), 1, "one load, and no second try");
    assert!(world.timeline().position_ms == 0);
}

/// Two advertisements in a row, with a moment between them, are waited for like one.
#[test]
fn the_pod_waits_for_a_second_advertisement() {
    let mut world = behind_an_advertisement(100_000);
    world.run(60_000);
    guest_advert(&mut world, false);
    world.run(800);
    guest_advert(&mut world, true);
    world.run(38_000);
    assert_eq!(world.timeline().state, PlayState::Preparing);
    guest_advert(&mut world, false);
    world.run(5_000);
    assert_eq!(world.timeline().state, PlayState::Playing);
    assert!(world.both_on(B));
}

/// An advertisement that never ends does not hold the Pod for ever.
#[test]
fn an_advertisement_that_stands_still_is_given_up() {
    let mut world = behind_an_advertisement(3_600_000);
    world.run(u64::from(orca_session::ADVERT_MS) + 14_000);
    assert_eq!(world.timeline().state, PlayState::Preparing);
    world.run(4_000);
    assert_eq!(world.timeline().state, PlayState::Playing, "the host plays on without the guest");
}

/// Without an advertisement a side that does not answer is waited for as long as before.
#[test]
fn a_slow_player_without_an_advertisement_has_the_usual_time() {
    let mut world = pod();
    world.guest_deck.manners.load_us = 60_000_000;
    world.host_act(Action::Skip { item: A }).expect("the host may skip");
    world.run(14_000);
    assert_eq!(world.timeline().state, PlayState::Preparing);
    assert!(!world.host.session().may_start_without());
    assert_eq!(world.host_act(Action::Play), Ok(Outcome::Noop), "nothing to start without");
    world.run(3_000);
    assert_eq!(world.timeline().state, PlayState::Playing);
}

/// The host starts without the side that hears an advertisement, and that side comes in where
/// the Pod is once it has the track.
#[test]
fn the_host_starts_without_the_side_that_hears_an_advertisement() {
    let mut world = behind_an_advertisement(42_000);
    assert!(!world.host.session().may_start_without(), "the host's player has nothing yet");
    world.run(5_000);
    assert!(world.host.session().may_start_without());
    assert_eq!(world.host_act(Action::Play), Ok(Outcome::Applied));
    world.run(3_000);
    assert_eq!(world.timeline().state, PlayState::Playing);
    assert!(!world.host.session().may_start_without());
    world.run(32_000);
    guest_advert(&mut world, false);
    world.run(12_000);
    assert!(world.both_on(B));
    assert_eq!(world.guest_deck.count_loads(B), 1);
    assert!(world.guest_error_ms().abs() < 120, "off by {} ms", world.guest_error_ms());
}

/// The Pod goes on from a track while an advertisement plays in front of it. Nobody waits for
/// that advertisement any more: the side gives the load up and takes the next track.
#[test]
fn a_skip_does_not_wait_for_the_advertisement_in_front_of_the_track_before() {
    let mut world = behind_an_advertisement(190_000);
    world.run(20_000);
    assert_eq!(world.timeline().state, PlayState::Preparing);
    world.guest_deck.manners.load_us = 1_100_000;
    world.host_act(Action::Skip { item: B }).expect("the host may skip");
    world.run(500);
    guest_advert(&mut world, false);
    world.run(5_000);
    assert_eq!(world.timeline().state, PlayState::Playing);
    assert!(world.both_on(C), "both players hold the track after it");
}

/// A guest who comes back is asked anew: what its player did meanwhile was not heard.
#[test]
fn an_advertisement_is_forgotten_when_a_guest_comes_back() {
    let mut world = pod();
    world.guest_act(Action::Advert { on: true });
    world.run(500);
    assert_eq!(world.host.session().adverts().len(), 1);
    world.cut();
    world.run(10_000);
    assert_eq!(world.guest.session().stage(), Stage::Joined, "back in the Pod");
    assert!(world.host.session().adverts().is_empty());
    assert!(world.guest.session().adverts().is_empty());
}

/// A side that leaves while its player plays an advertisement is not waited for any more.
#[test]
fn an_advertisement_goes_with_the_side_that_leaves() {
    let mut world = pod();
    world.guest_act(Action::Advert { on: true });
    world.run(500);
    assert_eq!(world.host.session().adverts().len(), 1);
    world.redial_ms = None;
    world.cut();
    world.run(u64::from(orca_session::GRACE_MS) + 2_000);
    assert!(world.host.session().adverts().is_empty());
}

// <wtl> project: orca | file: crates/session/tests/stress.rs | author: watchthelight </wtl>
//! Long Pods on simulated players that misbehave the way a busy computer makes them.
//!
//! Each run is one Pod of nine tracks with pauses in it, drawn from a seed. What comes out is a
//! simulation result: it says how the rules behave on the sizes set here and nothing about the
//! real players. `cargo test -p orca-session --test stress -- --nocapture` prints the numbers,
//! and `ORCA_STRESS_SEEDS` sets how many Pods each case runs.

mod support;

use orca_protocol::{Action, Event, HostMessage, ItemId, PlayState, PlayerState, TransitionReason};
use support::{
    Load, Manners,
    world::{Link, World},
};

/// Spotify's reports came about every 4.5 s on 2026-12-25, and a seek takes 114 to 240 ms by
/// the report that holds (docs/evidence/e2e/seek-lag-spotify.txt).
const SPOTIFY: Manners = Manners {
    publish_every_us: Some(4_500_000),
    seek_playing_us: 120_000,
    ..Manners::LIKE_SPOTIFY
};
const TIDAL: Manners = Manners::LIKE_TIDAL;
/// A web player publishes when it is not where its last report, carried forward, says.
const WEB: Manners = Manners { publish_every_us: None, ..Manners::LIKE_SPOTIFY };

const TRACKS: u32 = 9;

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    host: Manners,
    guest: Manners,
    load: Load,
    link: Link,
}

const STEADY: Load = Load {
    dice: 1,
    play_spread_us: 40_000,
    seek_spread_us: 120_000,
    late_percent: 0,
    lost_percent: 0,
    odd_percent: 0,
};
const BUSY: Load = Load {
    dice: 1,
    play_spread_us: 350_000,
    seek_spread_us: 200_000,
    late_percent: 50,
    lost_percent: 5,
    odd_percent: 4,
};
const ROUGH: Link = Link { up_us: 45_000, down_us: 45_000, jitter_us: 60_000 };

const CASES: [Case; 6] = [
    Case {
        name: "steady, TIDAL host, Spotify guest",
        host: TIDAL,
        guest: SPOTIFY,
        load: STEADY,
        link: Link::ORDINARY,
    },
    Case {
        name: "steady, web host, Spotify guest",
        host: WEB,
        guest: SPOTIFY,
        load: STEADY,
        link: Link::ORDINARY,
    },
    Case {
        name: "busy, TIDAL host, Spotify guest",
        host: TIDAL,
        guest: SPOTIFY,
        load: BUSY,
        link: Link::ORDINARY,
    },
    Case {
        name: "busy, both Spotify",
        host: SPOTIFY,
        guest: SPOTIFY,
        load: BUSY,
        link: Link::ORDINARY,
    },
    Case {
        name: "busy, web host, TIDAL guest",
        host: WEB,
        guest: TIDAL,
        load: BUSY,
        link: Link::ORDINARY,
    },
    Case {
        name: "busy, rough link, both Spotify",
        host: SPOTIFY,
        guest: SPOTIFY,
        load: BUSY,
        link: ROUGH,
    },
];

/// What one Pod came to.
#[derive(Clone, Debug, Default)]
struct Tally {
    starts: u32,
    corrections: u32,
    jumps: u32,
    skips: usize,
    /// The most corrections of one side between two starts.
    most: u32,
    /// How far each player really was from the timeline, once a second.
    off: Vec<u64>,
}

fn counted(world: &World) -> [u32; 2] {
    [world.host.status(world.now).corrections, world.guest.status(world.guest_now()).corrections]
}

/// Runs a playing Pod for `ms`, and adds what happened to the tally.
fn listen(world: &mut World, ms: u64, tally: &mut Tally) {
    let before = counted(world);
    let mut start = None;
    for _ in 0..ms / 1_000 {
        world.run(1_000);
        let timeline = world.timeline();
        if timeline.state != PlayState::Playing || world.now < timeline.at + 1_000_000 {
            continue;
        }
        start.get_or_insert(timeline.at);
        if start != Some(timeline.at) {
            break;
        }
        for (deck, off) in
            [(&world.host_deck, world.host_error_ms()), (&world.guest_deck, world.guest_error_ms())]
        {
            if deck.state() == PlayerState::Playing {
                tally.off.push(off.unsigned_abs());
            }
        }
    }
    tally.starts += 1;
    for (after, before) in counted(world).into_iter().zip(before) {
        tally.most = tally.most.max(after - before);
        tally.corrections += after - before;
    }
}

fn pod(case: &Case, seed: u64) -> Tally {
    let mut world = World::new(case.host, case.guest);
    world.link = case.link;
    world.late_us = 15_000;
    let dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    world.host_deck.load = Some(Load { dice, ..case.load });
    world.guest_deck.load = Some(Load { dice: dice.rotate_left(17) | 1, ..case.load });
    world.join();
    world.run(2_000);
    let mut tally = Tally::default();
    for number in 0..TRACKS {
        let item = ItemId::from_u128(0xA00 + u128::from(number));
        world.add(&[(item, 150_000 + 7_000 * number)]);
    }
    for number in 0..TRACKS {
        listen(&mut world, 60_000, &mut tally);
        // One pause of 71 minutes, as in the Pod of 2026-12-24, and a few short ones.
        let pause_ms = match number {
            3 => 71 * 60_000,
            1 | 6 => 9_000,
            _ => 0,
        };
        if pause_ms > 0 {
            assert!(world.host_act(Action::Pause).is_ok());
            world.run(pause_ms);
            assert!(world.host_act(Action::Play).is_ok());
            listen(&mut world, 60_000, &mut tally);
        }
        // To the next track.
        let playing = world.timeline().item;
        for _ in 0..200 {
            if world.timeline().item != playing {
                break;
            }
            world.run(1_000);
        }
    }
    tally.jumps = world.host_deck.jumps + world.guest_deck.jumps;
    tally.skips = world
        .sent_down
        .iter()
        .filter(|message| match message {
            HostMessage::Event(envelope) => {
                matches!(envelope.ev, Event::Transition { reason: TransitionReason::Skip, .. })
            }
            _ => false,
        })
        .count();
    tally
}

fn seeds() -> u64 {
    std::env::var("ORCA_STRESS_SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(12)
}

/// Runs the Pods of one case on a few threads and adds them up.
fn run(case: &Case) -> Tally {
    let next = std::sync::atomic::AtomicU64::new(1);
    let last = seeds();
    let all = std::sync::Mutex::new(Tally::default());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed > last {
                        return;
                    }
                    let one = pod(case, seed);
                    let mut all = all.lock().expect("no panic");
                    all.starts += one.starts;
                    all.corrections += one.corrections;
                    all.jumps += one.jumps;
                    all.skips += one.skips;
                    all.most = all.most.max(one.most);
                    all.off.extend(one.off);
                }
            });
        }
    });
    let mut all = all.into_inner().expect("no panic");
    all.off.sort_unstable();
    all
}

fn say(case: &Case, tally: &Tally) {
    let at = |percent: usize| tally.off[(tally.off.len() - 1) * percent / 100];
    println!(
        "{}: {} starts, {} corrections ({:.2} a start for both sides, most {} for one side), \
         {} jumps, {} skips; off by {} ms in the middle, {} at 95 percent, {} at 99",
        case.name,
        tally.starts,
        tally.corrections,
        f64::from(tally.corrections) / f64::from(tally.starts),
        tally.most,
        tally.jumps,
        tally.skips,
        at(50),
        at(95),
        at(99),
    );
}

/// On a link and players that behave, a start or a resume costs one correction at most.
#[test]
fn a_steady_pod_is_corrected_once_a_start_at_most() {
    for case in &CASES[..2] {
        let tally = run(case);
        say(case, &tally);
        assert_eq!(tally.skips, 0, "{}: nobody skipped", case.name);
        assert!(tally.most <= 1, "{}: {} after one start", case.name, tally.most);
    }
}

/// On 2026-12-25, before the rules changed, 24 Pods of each busy case came to 1.65 to 2.18
/// corrections a start and 1006 to 2075 jumps, with players 413 to 462 ms off at 95 percent.
#[test]
fn a_busy_computer_does_not_start_a_storm() {
    for case in &CASES[2..] {
        let tally = run(case);
        say(case, &tally);
        assert_eq!(tally.skips, 0, "{}: nobody skipped", case.name);
        assert!(
            tally.corrections <= tally.starts * 8 / 5,
            "{}: {} corrections in {} starts",
            case.name,
            tally.corrections,
            tally.starts
        );
        // Moves that place a player are jumps too, so there are more of them.
        assert!(tally.jumps <= tally.starts * 5 / 2, "{}: {} jumps", case.name, tally.jumps);
        let at_95 = tally.off[(tally.off.len() - 1) * 95 / 100];
        assert!(at_95 <= 200, "{}: {at_95} ms off", case.name);
    }
}

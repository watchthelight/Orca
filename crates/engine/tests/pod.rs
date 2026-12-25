// <wtl> project: orca | file: crates/engine/tests/pod.rs | author: watchthelight </wtl>
//! Two engines in one process: a host and a guest with simulated players and catalogs, joined
//! by a link in memory on tokio's paused clock, except the admission loopback test.
//! That test uses real endpoints on this machine with relays disabled. No test touches
//! a real player or a real catalog.

use std::{sync::Arc, time::Duration};

use orca_catalog::{Catalog, CatalogError, Resolver, SimCatalog};
use orca_engine::{
    CODE_LIFETIME, CanOffer, Command, Dialer, Entrance, GuestSetup, HostSetup, Lookup, Maker,
    MemoryNet, OfferOutcome, Over, Pod, PodView, Refusal, Role, Stage,
};
use orca_players::{Player, SimConfig, SimPlayer};
use orca_protocol::{
    AvailabilityState, Avatar, EndReason, ParticipantId, Permissions, Place, PlayState, Presence,
    ProviderKind, ProviderRef, Reaction, RejectReason, Track,
    invite::{Code, Invitation},
};
use orca_sync::Tuning;
use orca_transport::{Conditions, Direction};
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

const GUEST_KEY: [u8; 32] = [0x47; 32];
/// The key a host connects with once it has handed its Pod to a guest.
const FORMER_HOST_KEY: [u8; 32] = [0x46; 32];
/// The key of the door a guest opens when it takes a Pod over.
const NEXT_HOST_KEY: [u8; 32] = [0x4e; 32];

/// A door at another key of the same network, made when it is asked for.
fn next_entrance(net: &MemoryNet, key: [u8; 32]) -> Maker<dyn Entrance> {
    let net = net.clone();
    Maker::new(move || {
        let door: Arc<dyn Entrance> = Arc::new(net.another(key).entrance());
        async move { Ok(door) }
    })
}

/// An endpoint to dial with, made when it is asked for.
fn next_dialer(net: &MemoryNet, key: [u8; 32]) -> Maker<dyn Dialer> {
    let net = net.clone();
    Maker::new(move || {
        let dialer: Arc<dyn Dialer> = Arc::new(net.dialer(key));
        async move { Ok(dialer) }
    })
}

fn catalog() -> Arc<SimCatalog> {
    Arc::new(
        SimCatalog::builder(ProviderKind::Simulated)
            .entry("blue-hour", "Blue hour", &["Stillwater"], 222_000, Some("USAAA2600001"))
            .entry("weightless", "Weightless", &["Halcyon"], 246_000, Some("USAAA2600002"))
            .entry("night-drive", "Night drive", &["Afterglow"], 318_000, Some("USAAA2600003"))
            .build(),
    )
}

async fn track(catalog: &SimCatalog, id: &str) -> Track {
    catalog.by_id(id).await.expect("the catalog answers").expect("the catalog has the track").track
}

fn net() -> MemoryNet {
    let way = Direction { delay: Duration::from_millis(20), ..Direction::default() };
    MemoryNet::new(Conditions { host_to_guest: way, guest_to_host: way, ..Conditions::default() })
}

/// The time from play to sound that a setup expects of its player until it has measured it.
fn guess(player: &SimPlayer) -> Option<i32> {
    i32::try_from(player.config().start_latency.as_millis()).ok()
}

fn host_setup(net: &MemoryNet, player: &SimPlayer, resolver: Resolver) -> HostSetup {
    HostSetup {
        name: "Bash".into(),
        avatar: Avatar { hue: 24 },
        player: Arc::new(player.clone()),
        resolver: Arc::new(resolver),
        entrance: Arc::new(net.entrance()),
        tuning: Tuning::default(),
        start_delay_guess_ms: guess(player),
        first_start_delay_guess_ms: None,
        seek_lead_guess_ms: None,
        picture: None,
        seed: 7,
        code_lifetime: CODE_LIFETIME,
        confirm_everyone: false,
        permissions: Permissions::default(),
        orca_id: None,
        app: "orca-engine tests".into(),
        next_dialer: Some(next_dialer(net, FORMER_HOST_KEY)),
        next_entrance: None,
    }
}

fn guest_setup(net: &MemoryNet, player: &SimPlayer, resolver: Resolver) -> GuestSetup {
    GuestSetup {
        name: "Sam".into(),
        avatar: Avatar { hue: 200 },
        app: "orca-engine tests".into(),
        player: Arc::new(player.clone()),
        resolver: Arc::new(resolver),
        dialer: Arc::new(net.dialer(GUEST_KEY)),
        tuning: Tuning::default(),
        start_delay_guess_ms: guess(player),
        first_start_delay_guess_ms: None,
        seek_lead_guess_ms: None,
        picture: None,
        orca_id: None,
        next_entrance: Some(next_entrance(net, NEXT_HOST_KEY)),
        next_dialer: None,
        seed: 9,
        code_lifetime: CODE_LIFETIME,
    }
}

/// Waits until the view passes `test`. Time is paused, so this costs no real time.
async fn see(
    view: &mut watch::Receiver<PodView>,
    what: &str,
    test: impl Fn(&PodView) -> bool,
) -> PodView {
    let found = timeout(Duration::from_secs(120), view.wait_for(|seen| test(seen)))
        .await
        .map(|seen| seen.map(|seen| seen.clone()));
    match found {
        Ok(Ok(seen)) => seen,
        Ok(Err(_)) => {
            panic!("the engine ended before: {what}\nlast view: {:?}", view.borrow().state.over)
        }
        Err(_) => panic!("never saw: {what}\nlast view: {:#?}", *view.borrow()),
    }
}

fn playing(view: &PodView, title: &str) -> bool {
    view.state.playback.timeline.state == PlayState::Playing
        && view.state.queue.current.as_ref().is_some_and(|item| item.track.title == title)
}

/// How far apart the two players sound, in milliseconds.
fn apart(one: &SimPlayer, other: &SimPlayer) -> f64 {
    let (a, b) = (one.audible_position_ms(), other.audible_position_ms());
    (a.expect("the first player holds a track") - b.expect("the second player holds a track")).abs()
}

async fn open_pod(
    net: &MemoryNet,
    host_player: &SimPlayer,
    guest_player: &SimPlayer,
    guest_resolver: Resolver,
) -> (Pod, Pod) {
    let host = Pod::host(host_setup(net, host_player, Resolver::new(catalog()))).expect("host");
    let mut host_view = host.view();
    let invited = see(&mut host_view, "a link", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
    })
    .await;
    let link = invited.state.invitation.and_then(|invitation| invitation.link).expect("a link");
    let invitation = Invitation::parse(&link).expect("the link reads as an invitation");
    let guest =
        Pod::join(guest_setup(net, guest_player, guest_resolver), invitation).expect("guest");
    see(&mut guest.view(), "the guest in the Pod", |view| view.state.stage == Stage::Open).await;
    see(&mut host_view, "the guest at the host", |view| !view.state.guests.is_empty()).await;
    (host, guest)
}

#[tokio::test(start_paused = true)]
async fn admission_switch_controls_links_and_codes_in_the_same_pod() {
    check_admission_switch(None).await;
}

#[tokio::test]
async fn admission_switch_on_loopback() {
    use orca_transport::{Config, PodListener, Relays};
    let config = Config { relays: Relays::Disabled, relay_only: false };
    let listener = Arc::new(PodListener::bind(&config).await.expect("listener"));
    timeout(Duration::from_secs(40), check_admission_switch(Some((config, listener))))
        .await
        .expect("four local joins");
}

async fn check_admission_switch(
    local: Option<(orca_transport::Config, Arc<orca_transport::PodListener>)>,
) {
    let net = net();
    let player = SimPlayer::new(SimConfig::default());
    let mut setup = host_setup(&net, &player, Resolver::new(catalog()));
    setup.confirm_everyone = true;
    if let Some((_, listener)) = &local {
        setup.entrance = listener.clone();
    }
    let host = Pod::host(setup).expect("host");
    let mut hosts = host.view();
    for (i, (on, code)) in
        [(false, true), (false, false), (true, false), (true, true)].into_iter().enumerate()
    {
        host.command(Command::ConfirmEveryone { on }).await.expect("host switch");
        let ready = see(&mut hosts, "host choice and fresh invitations", |v| {
            v.state.confirm_everyone == on
                && v.state.guests.is_empty()
                && v.state.invitation.as_ref().is_some_and(|i| i.code.is_some() && i.link.is_some())
        })
        .await;
        let invite = ready.state.invitation.expect("invitation");
        let address = if code { invite.code } else { invite.link }.expect("address");
        let player = SimPlayer::new(SimConfig::default());
        let mut setup = guest_setup(&net, &player, Resolver::new(catalog()));
        setup.dialer = if let Some((config, listener)) = &local {
            let endpoint = orca_transport::GuestEndpoint::bind(config).await.expect("guest");
            endpoint.add_addresses(listener.key(), listener.direct_addrs());
            if code {
                let (key, addresses) = listener.doorbell_addrs().expect("doorbell");
                endpoint.add_addresses(key, addresses);
            }
            Arc::new(endpoint)
        } else {
            Arc::new(net.dialer([0x60 + i as u8; 32]))
        };
        let guest = Pod::join(setup, Invitation::parse(&address).expect("valid")).expect("dial");
        let mut guests = guest.view();
        let result = see(&mut guests, "first admission decision", |v| {
            matches!(v.state.stage, Stage::Waiting | Stage::Open)
        })
        .await;
        assert_eq!(result.state.stage == Stage::Waiting, on, "code={code}");
        let decision = see(&mut hosts, "host decision", |v| {
            v.state.asking.is_some() || !v.state.guests.is_empty()
        })
        .await;
        assert_eq!(decision.state.asking.is_some(), on);
        if on {
            host.command(Command::Answer { admit: true }).await.expect("admit");
            see(&mut guests, "guest admitted", |v| v.state.stage == Stage::Open).await;
        }
        assert_eq!(
            guest.command(Command::ConfirmEveryone { on: !on }).await,
            Err(Refusal::HostOnly)
        );
        assert_eq!(hosts.borrow().state.confirm_everyone, on);
        guest.command(Command::Leave).await.expect("leave");
        guest.ended().await;
    }
    host.command(Command::Leave).await.expect("end");
    host.ended().await;
}

#[tokio::test(start_paused = true)]
async fn a_pod_from_its_code_to_its_end() {
    let net = net();
    let tracks = catalog();
    // Two players that differ the way the two services' players do: one starts to sound soon
    // after play and loads fast, the other takes longer for both and reports with some noise.
    let host_player = SimPlayer::new(SimConfig::default());
    let guest_player = SimPlayer::new(SimConfig {
        start_latency: Duration::from_millis(300),
        load_time: Duration::from_millis(900),
        position_noise_ms: 15,
        seed: 2,
        ..SimConfig::default()
    });

    // The host wants to approve each guest.
    let mut setup = host_setup(&net, &host_player, Resolver::new(catalog()));
    setup.confirm_everyone = true;
    let host = Pod::host(setup).expect("host");
    let mut host_view = host.view();
    let invited = see(&mut host_view, "a code", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.code.is_some())
    })
    .await;
    let code = invited.state.invitation.and_then(|invitation| invitation.code).expect("a code");

    // Join by code: the host has to say yes, and both sides show the same four digits.
    let invitation = Invitation::Code(Code::parse(&code).expect("the code reads"));
    let guest = Pod::join(guest_setup(&net, &guest_player, Resolver::new(catalog())), invitation)
        .expect("guest");
    let mut guest_view = guest.view();
    let asked =
        see(&mut host_view, "somebody at the door", |view| view.state.asking.is_some()).await;
    let waiting =
        see(&mut guest_view, "the guest waiting", |view| view.state.stage == Stage::Waiting).await;
    let asking = asked.state.asking.expect("somebody asks");
    assert_eq!(asking.name, "Sam");
    assert_eq!(Some(asking.match_number), waiting.state.match_number);
    let early = guest.command(Command::Play).await;
    assert_eq!(early, Err(Refusal::Rejected { reason: RejectReason::Other }));
    host.command(Command::Answer { admit: true }).await.expect("the host says yes");
    see(&mut guest_view, "the guest in the Pod", |view| view.state.stage == Stage::Open).await;
    let seated =
        see(&mut host_view, "the guest at the host", |view| !view.state.guests.is_empty()).await;
    // The code that let the guest in is used up. A seat is still free, so a new one opens.
    let fresh = see(&mut host_view, "a new code for the second seat", |view| {
        view.state.invitation.as_ref().and_then(|invitation| invitation.code.as_ref()).is_some()
    })
    .await;
    assert_eq!(seated.state.guests.len(), 1);
    assert_ne!(fresh.state.invitation.and_then(|invitation| invitation.code), Some(code.clone()));
    assert_eq!(host.command(Command::Answer { admit: true }).await, Err(Refusal::NobodyAsking));

    // The guest adds two tracks. The first one starts on both players.
    let two = vec![track(&tracks, "blue-hour").await, track(&tracks, "weightless").await];
    guest
        .command(Command::Add { tracks: two, place: Place::End, note: None })
        .await
        .expect("tracks added");
    see(&mut host_view, "the host playing", |view| playing(view, "Blue hour")).await;
    let shown = see(&mut guest_view, "the guest playing", |view| playing(view, "Blue hour")).await;
    assert_eq!(shown.state.queue.upcoming.len(), 1);
    assert_eq!(shown.state.queue.current.expect("a current item").mine.lookup, Lookup::Ready);
    sleep(Duration::from_secs(10)).await;
    assert!(host_player.is_sounding() && guest_player.is_sounding());
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));

    // Pause in the guest's own player: the Pod pauses, and so does the host's player.
    guest_player.user_pause();
    see(&mut host_view, "the Pod paused", |view| {
        view.state.playback.timeline.state == PlayState::Paused
    })
    .await;
    sleep(Duration::from_secs(2)).await;
    assert!(!host_player.is_sounding() && !guest_player.is_sounding());
    host.command(Command::Play).await.expect("play");
    see(&mut guest_view, "the Pod playing again", |view| playing(view, "Blue hour")).await;

    // Next, asked by the host.
    host.command(Command::Next).await.expect("next");
    see(&mut host_view, "the host on the second track", |view| playing(view, "Weightless")).await;
    see(&mut guest_view, "the guest on the second track", |view| playing(view, "Weightless")).await;
    sleep(Duration::from_secs(8)).await;
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));

    // The link is lost. The guest finds its way back to its seat and the music goes on.
    net.last_link().expect("a link was made").lose();
    see(&mut guest_view, "the guest away", |view| view.state.stage == Stage::Away).await;
    see(&mut guest_view, "the guest back", |view| view.state.stage == Stage::Open).await;
    see(&mut host_view, "the guest back at the host", |view| {
        view.state.guests.first().is_some_and(|guest| guest.presence == Presence::Here)
    })
    .await;
    assert_eq!(net.links_made(), 2);
    sleep(Duration::from_secs(8)).await;
    assert!(host_player.is_sounding() && guest_player.is_sounding());
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));

    // The guest leaves. The seat is free again and a new code is open.
    guest.command(Command::Leave).await.expect("leave");
    guest.ended().await;
    assert_eq!(guest_view.borrow().state.over, Some(Over::Left));
    see(&mut host_view, "the seat free and a new code", |view| {
        view.state.guests.is_empty()
            && view.state.invitation.as_ref().is_some_and(|invitation| invitation.code.is_some())
    })
    .await;

    // End Pod.
    host.command(Command::Leave).await.expect("end");
    host.ended().await;
    let ended = host_view.borrow().clone();
    assert_eq!(ended.state.stage, Stage::Over);
    assert_eq!(ended.state.over, Some(Over::Ended { reason: EndReason::HostEnded }));
    assert_eq!(host.command(Command::Play).await, Err(Refusal::Over));
}

#[tokio::test(start_paused = true)]
async fn a_link_needs_no_answer_and_the_end_reaches_the_guest() {
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let mut guest_view = guest.view();

    // What only the host may do is refused on the guest's side, with the reason.
    assert_eq!(
        guest.command(Command::RemoveGuest { who: ParticipantId::GUEST }).await,
        Err(Refusal::HostOnly)
    );
    assert_eq!(host.command(Command::ResetClock).await, Err(Refusal::GuestOnly));
    assert_eq!(host.command(Command::Next).await, Err(Refusal::NothingCurrent));

    // The host takes the guest's rights to the queue away. The guest's request is rejected.
    let listen_only = Permissions { queue: false, playback: true };
    host.command(Command::Permissions { permissions: listen_only }).await.expect("permissions");
    see(&mut guest_view, "the new permissions", |view| view.state.permissions == listen_only).await;
    let refused = guest.command(Command::Clear).await;
    assert!(matches!(refused, Err(Refusal::Rejected { .. })), "{refused:?}");

    // Dropping every handle of the host ends the Pod for the guest too.
    drop(host);
    let over = see(&mut guest_view, "the end at the guest", |view| view.state.over.is_some()).await;
    assert_eq!(over.state.over, Some(Over::Ended { reason: EndReason::HostQuit }));
    guest.ended().await;
}

#[tokio::test(start_paused = true)]
async fn two_clocks_recover_after_seeking_with_jitter_and_datagram_loss() {
    let path = Direction {
        delay: Duration::from_millis(55),
        jitter: Duration::from_millis(25),
        loss: 0.15,
        ..Direction::default()
    };
    let net = MemoryNet::new(Conditions {
        host_to_guest: path,
        guest_to_host: path,
        ..Conditions::default()
    });
    let a = SimPlayer::default();
    let b = SimPlayer::new(SimConfig {
        start_latency: Duration::from_millis(300),
        load_time: Duration::from_millis(900),
        rate_error_ppm: 1500,
        seed: 2,
        ..SimConfig::default()
    });
    let (host, guest) = open_pod(&net, &a, &b, Resolver::new(catalog())).await;
    let (mut hosts, mut guests) = (host.view(), guest.view());
    host.append(track(&catalog(), "night-drive").await).await.expect("queued");
    see(&mut guests, "start", |v| playing(v, "Night drive")).await;
    sleep(Duration::from_secs(2)).await;
    let start = apart(&a, &b);
    sleep(Duration::from_secs(8)).await;
    let settled = apart(&a, &b);
    guest.command(Command::Pause).await.expect("pause");
    see(&mut hosts, "paused", |v| v.state.playback.timeline.state == PlayState::Paused).await;
    sleep(Duration::from_secs(2)).await;
    assert!(!a.is_sounding() && !b.is_sounding());
    let paused = apart(&a, &b);
    host.command(Command::Play).await.expect("resume");
    see(&mut guests, "resumed", |v| playing(v, "Night drive")).await;
    sleep(Duration::from_secs(4)).await;
    guest.command(Command::Seek { position_ms: 90_000 }).await.expect("seek");
    sleep(Duration::from_secs(6)).await;
    let after_seek = apart(&a, &b);
    for player in [&a, &b] {
        assert!((94_000.0..98_000.0).contains(&player.audible_position_ms().expect("position")));
    }
    let mut worst = 0.0f64;
    let before = guest.telemetry().borrow().mine.corrections;
    for _ in 0..480 {
        sleep(Duration::from_millis(250)).await;
        worst = worst.max(apart(&a, &b));
    }
    let corrections = guest.telemetry().borrow().mine.corrections - before;
    let end = apart(&a, &b);
    println!(
        "Simulated gaps in ms: start {start:.1}, settled {settled:.1}, pause {paused:.1}, seek {after_seek:.1}, worst after seek {worst:.1}, end {end:.1}, corrections {corrections}"
    );
    assert!(corrections > 0);
    assert!(
        start < 300.0 && settled < 150.0 && paused < 150.0 && after_seek < 150.0 && worst < 150.0
    );
}

#[tokio::test(start_paused = true)]
async fn replaced_cancelled_and_expired_invitations_never_seat_a_guest() {
    for action in ["replace", "cancel", "expire"] {
        let net = net();
        let (a, b) = (SimPlayer::default(), SimPlayer::default());
        let mut setup = host_setup(&net, &a, Resolver::new(catalog()));
        setup.code_lifetime = Duration::from_secs(5);
        let host = Pod::host(setup).expect("host");
        let mut hosts = host.view();
        let ready = see(&mut hosts, "link and code", |v| {
            v.state.invitation.as_ref().is_some_and(|i| i.link.is_some() && i.code.is_some())
        })
        .await;
        let invite = ready.state.invitation.expect("invitation");
        let code = invite.code.expect("code");
        let link = invite.link.expect("link");
        let mut attempts = vec![Invitation::Code(Code::parse(&code).expect("parse code"))];
        if action == "expire" {
            sleep(Duration::from_secs(6)).await;
        } else {
            attempts.push(Invitation::parse(&link).expect("parse link"));
            if action == "replace" {
                host.command(Command::NewLink).await.expect("new link");
                host.command(Command::NewCode).await.expect("new code");
            } else {
                host.command(Command::CancelInvitations).await.expect("cancel");
            }
        }
        see(&mut hosts, "old invitations gone", |v| {
            v.state.invitation.as_ref().is_none_or(|i| {
                i.code.as_ref() != Some(&code)
                    && (action == "expire" || i.link.as_ref() != Some(&link))
            })
        })
        .await;
        for invitation in attempts {
            let guest = Pod::join(guest_setup(&net, &b, Resolver::new(catalog())), invitation)
                .expect("guest");
            let mut guests = guest.view();
            let ended = see(&mut guests, "old invitation refused", |v| {
                assert!(!matches!(v.state.stage, Stage::Waiting | Stage::Open), "{action}");
                v.state.over.is_some()
            })
            .await;
            assert_eq!(ended.state.stage, Stage::Over);
            assert!(hosts.borrow().state.guests.is_empty());
            assert!(hosts.borrow().state.asking.is_none());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_code_nobody_gave_out_reaches_no_pod() {
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let host = Pod::host(host_setup(&net, &host_player, Resolver::new(catalog()))).expect("host");
    see(&mut host.view(), "a code", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.code.is_some())
    })
    .await;

    let wrong = Invitation::Code(Code::parse("222222").expect("a code"));
    let guest = Pod::join(guest_setup(&net, &guest_player, Resolver::new(catalog())), wrong)
        .expect("guest");
    guest.ended().await;
    let view = guest.view().borrow().clone();
    assert_eq!(view.state.stage, Stage::Over);
    assert!(matches!(view.state.over, Some(Over::Unreachable { .. })), "{:?}", view.state.over);
    assert!(host.view().borrow().state.guests.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_verified_manual_choice_survives_a_restart_until_the_match_file_is_cleared() {
    let path =
        std::env::temp_dir().join(format!("orca-choice-{}.json", orca_protocol::ItemId::random()));
    let mut wanted = track(&catalog(), "blue-hour").await;
    wanted.refs = vec![ProviderRef { provider: ProviderKind::Tidal, id: "4711".into() }];
    for round in 0..3 {
        let net = net();
        let (a, b) = (SimPlayer::default(), SimPlayer::default());
        let resolver = Resolver::new(catalog()).with_cache_file(&path);
        let (host, guest) = open_pod(&net, &a, &b, resolver).await;
        let mut view = guest.view();
        let item = host.append(wanted.clone()).await.expect("add");
        let ready = |v: &PodView| {
            v.state
                .queue
                .current
                .as_ref()
                .is_some_and(|i| i.id == item && i.mine.lookup == Lookup::Ready)
        };
        let shown = see(&mut view, "track resolved", ready).await;
        let mine = shown.state.queue.current.expect("current").mine;
        if round == 1 {
            assert_eq!(mine.id.as_deref(), Some("weightless"));
            assert!(mine.by_hand);
            std::fs::remove_file(&path).expect("clear");
        } else {
            assert_eq!(mine.id.as_deref(), Some("blue-hour"));
            assert!(!mine.by_hand);
        }
        if round == 0 {
            let link = ProviderRef { provider: ProviderKind::Simulated, id: "weightless".into() };
            guest.command(Command::Attach { item, link }).await.expect("choose");
            see(&mut view, "chosen track", |v| {
                v.state
                    .queue
                    .current
                    .as_ref()
                    .is_some_and(|i| i.mine.by_hand && i.mine.id.as_deref() == Some("weightless"))
            })
            .await;
        }
        guest.command(Command::Leave).await.expect("leave");
    }
    std::fs::remove_file(path).expect("remove fixture");
}

#[tokio::test(start_paused = true)]
async fn a_side_without_a_catalog_names_its_track_by_hand() {
    let net = net();
    let tracks = catalog();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    // The guest's service has no catalog to ask, and the track the host adds carries only an
    // id of another service.
    let offline = Resolver::offline(ProviderKind::Simulated);
    let (host, guest) = open_pod(&net, &host_player, &guest_player, offline).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());

    let mut wanted = track(&tracks, "night-drive").await;
    wanted.refs = vec![ProviderRef { provider: ProviderKind::Tidal, id: "4711".into() }];
    host.command(Command::Add { tracks: vec![wanted], place: Place::End, note: None })
        .await
        .expect("added");

    // The guest finds nothing, says so, and the host sees it.
    let missing = see(&mut guest_view, "nothing found", |view| {
        view.state
            .queue
            .current
            .as_ref()
            .is_some_and(|item| item.mine.lookup == Lookup::Unavailable)
    })
    .await;
    let item = missing.state.queue.current.expect("a current item").id;
    see(&mut host_view, "the host told", |view| {
        view.state.queue.current.as_ref().is_some_and(|item| {
            item.availability.get(ParticipantId::GUEST).state == AvailabilityState::Unavailable
        })
    })
    .await;

    // A link of the wrong service is refused. The right one makes the track playable.
    let foreign =
        ProviderRef { provider: ProviderKind::Spotify, id: "4uLU6hMCjMI75M1A2tKUQC".into() };
    let refused = guest.command(Command::Attach { item, link: foreign }).await;
    assert_eq!(refused, Err(Refusal::WrongService));
    let own = ProviderRef { provider: ProviderKind::Simulated, id: "night-drive-here".into() };
    guest.command(Command::Attach { item, link: own }).await.expect("attached");
    let named = see(&mut guest_view, "the track named by hand", |view| {
        view.state.queue.current.as_ref().is_some_and(|item| item.mine.lookup == Lookup::Ready)
    })
    .await;
    assert!(named.state.queue.current.expect("a current item").mine.by_hand);
    see(&mut host_view, "the host told again", |view| {
        view.state.queue.current.as_ref().is_some_and(|item| {
            item.availability.get(ParticipantId::GUEST).state == AvailabilityState::Alternative
        })
    })
    .await;
    see(&mut guest_view, "the Pod playing", |view| playing(view, "Night drive")).await;
    sleep(Duration::from_secs(10)).await;
    assert!(host_player.is_sounding() && guest_player.is_sounding());
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));
}

/// A tiny file that passes the picture rules: a WebP RIFF header and some payload.
#[tokio::test(start_paused = true)]
async fn a_player_that_is_still_starting_is_asked_until_it_answers() {
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    // The guest's player takes forty seconds to start. Until then its page has no services to
    // ask: that is no answer, and says nothing about the track.
    let starting = catalog();
    starting
        .set_failure(Some(CatalogError::Network("the services of the app were not found".into())));
    let resolver = Resolver::new(starting.clone());
    let (host, guest) = open_pod(&net, &host_player, &guest_player, resolver).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());

    let mut wanted = track(&starting_free(), "night-drive").await;
    wanted.refs = vec![ProviderRef { provider: ProviderKind::Tidal, id: "4711".into() }];
    host.command(Command::Add { tracks: vec![wanted], place: Place::End, note: None })
        .await
        .expect("added");
    see(&mut guest_view, "the item at the guest", |view| view.state.queue.current.is_some()).await;

    // In all that time neither side is told that the guest cannot play the track.
    for second in 0..40 {
        sleep(Duration::from_secs(1)).await;
        let mine = guest_view.borrow().state.queue.current.as_ref().map(|item| item.mine.lookup);
        assert_eq!(mine, Some(Lookup::Looking), "at the guest after {second} s");
        let theirs = host_view
            .borrow()
            .state
            .queue
            .current
            .as_ref()
            .map(|item| item.availability.get(ParticipantId::GUEST).state);
        assert_ne!(theirs, Some(AvailabilityState::Unavailable), "at the host after {second} s");
    }

    // The player is there. The next try finds the track, and the guest plays along.
    starting.set_failure(None);
    see(&mut guest_view, "the track found", |view| {
        view.state.queue.current.as_ref().is_some_and(|item| item.mine.lookup == Lookup::Ready)
    })
    .await;
    see(&mut host_view, "the host told", |view| {
        view.state.queue.current.as_ref().is_some_and(|item| {
            item.availability.get(ParticipantId::GUEST).state == AvailabilityState::Matched
        })
    })
    .await;
    see(&mut guest_view, "the Pod playing", |view| playing(view, "Night drive")).await;
    sleep(Duration::from_secs(10)).await;
    assert!(host_player.is_sounding() && guest_player.is_sounding());
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));
}

/// A catalog that answers, to take a track from.
fn starting_free() -> SimCatalog {
    SimCatalog::builder(ProviderKind::Simulated)
        .entry("night-drive", "Night drive", &["Afterglow"], 318_000, Some("USAAA2600003"))
        .build()
}

fn webp(fill: u8) -> Vec<u8> {
    let mut bytes = b"RIFF\x10\x00\x00\x00WEBPVP8 ".to_vec();
    bytes.extend_from_slice(&[fill; 8]);
    bytes
}

fn base64(bytes: &[u8]) -> String {
    data_encoding::BASE64.encode(bytes)
}

fn pictures(view: &PodView) -> Vec<(ParticipantId, String)> {
    view.state.pictures.iter().map(|p| (p.of, p.webp_base64.clone())).collect()
}

/// A Pod with the given pictures: the host's setup, the guest's, and both engines.
async fn open_with_pictures(
    net: &MemoryNet,
    host_picture: Option<Vec<u8>>,
    guest_picture: Option<Vec<u8>>,
) -> (Pod, Pod) {
    let (host_player, guest_player) =
        (SimPlayer::new(SimConfig::default()), SimPlayer::new(SimConfig::default()));
    let mut setup = host_setup(net, &host_player, Resolver::new(catalog()));
    setup.picture = host_picture;
    let host = Pod::host(setup).expect("host");
    let mut host_view = host.view();
    let invited = see(&mut host_view, "a link", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
    })
    .await;
    let link = invited.state.invitation.and_then(|invitation| invitation.link).expect("a link");
    let invitation = Invitation::parse(&link).expect("the link reads as an invitation");
    let mut setup = guest_setup(net, &guest_player, Resolver::new(catalog()));
    setup.picture = guest_picture;
    let guest = Pod::join(setup, invitation).expect("guest");
    see(&mut guest.view(), "the guest in the Pod", |view| view.state.stage == Stage::Open).await;
    see(&mut host_view, "the guest at the host", |view| !view.state.guests.is_empty()).await;
    (host, guest)
}

#[tokio::test(start_paused = true)]
async fn both_sides_see_both_pictures() {
    let net = net();
    let (host_image, guest_image) = (webp(1), webp(2));
    let (host, guest) =
        open_with_pictures(&net, Some(host_image.clone()), Some(guest_image.clone())).await;
    let want = vec![
        (ParticipantId::HOST, base64(&host_image)),
        (ParticipantId::GUEST, base64(&guest_image)),
    ];
    let seen =
        see(&mut host.view(), "both pictures at the host", |v| v.state.pictures.len() == 2).await;
    assert_eq!(pictures(&seen), want);
    let seen =
        see(&mut guest.view(), "both pictures at the guest", |v| v.state.pictures.len() == 2).await;
    assert_eq!(pictures(&seen), want);
}

#[tokio::test(start_paused = true)]
async fn a_guest_without_a_picture_shows_only_the_hosts() {
    let net = net();
    let host_image = webp(1);
    let (host, guest) = open_with_pictures(&net, Some(host_image.clone()), None).await;
    let want = vec![(ParticipantId::HOST, base64(&host_image))];
    let seen =
        see(&mut guest.view(), "the host picture at the guest", |v| !v.state.pictures.is_empty())
            .await;
    assert_eq!(pictures(&seen), want);
    sleep(Duration::from_secs(2)).await;
    assert_eq!(pictures(&host.view().borrow()), want);
    assert_eq!(pictures(&guest.view().borrow()), want);
}

#[tokio::test(start_paused = true)]
async fn a_picture_can_be_changed_and_removed_in_the_pod() {
    let net = net();
    let (host, guest) = open_with_pictures(&net, None, None).await;
    assert!(host.view().borrow().state.pictures.is_empty());

    guest.command(Command::SetPicture { image: Some(webp(5)) }).await.expect("set");
    let seen =
        see(&mut host.view(), "the guest picture at the host", |v| !v.state.pictures.is_empty())
            .await;
    assert_eq!(pictures(&seen), vec![(ParticipantId::GUEST, base64(&webp(5)))]);
    // The setter's own view shows it too.
    see(&mut guest.view(), "the own picture", |v| v.state.pictures.len() == 1).await;

    host.command(Command::SetPicture { image: Some(webp(6)) }).await.expect("set");
    let seen =
        see(&mut guest.view(), "the host picture at the guest", |v| v.state.pictures.len() == 2)
            .await;
    assert_eq!(seen.state.pictures[0].of, ParticipantId::HOST);

    guest.command(Command::SetPicture { image: None }).await.expect("remove");
    see(&mut host.view(), "the guest picture gone", |v| v.state.pictures.len() == 1).await;

    // What breaks the rules is refused and changes nothing.
    let refused = guest.command(Command::SetPicture { image: Some(b"GIF89a...........".to_vec()) });
    assert!(matches!(refused.await, Err(Refusal::Invalid { .. })));
    let too_big = host.command(Command::SetPicture { image: Some(vec![0; 40_000]) }).await;
    assert!(matches!(too_big, Err(Refusal::Invalid { .. })));
    sleep(Duration::from_secs(1)).await;
    assert_eq!(host.view().borrow().state.pictures.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_picture_that_breaks_the_rules_in_a_setup_is_not_sent() {
    let net = net();
    let (host, guest) = open_with_pictures(&net, Some(b"not a webp file".to_vec()), None).await;
    sleep(Duration::from_secs(2)).await;
    assert!(host.view().borrow().state.pictures.is_empty());
    assert!(guest.view().borrow().state.pictures.is_empty());
}

/// A Pod of three: the host lets two guests in, one after the other, through the links it opens.
/// A Pod of eight (docs/decisions/0019-eight-person-pods.md): seven guests take a seat one after
/// another, each on a player of its own speed and clock error. What the last guest adds plays on
/// all eight players, and they stay together for a minute. When the Pod is full no invitation is
/// open; when one guest leaves the others stay and the free seat gets a new link.
#[tokio::test(start_paused = true)]
async fn eight_people_hold_one_queue_in_time_and_a_free_seat_opens_again() {
    let net = net();
    let tracks = catalog();
    let host_player = SimPlayer::new(SimConfig::default());
    // Players that differ the way real ones do: slow and fast to start and to load, with clocks
    // that run fast or slow by up to 200 parts per million.
    let players: Vec<SimPlayer> = (0..7u64)
        .map(|at| {
            SimPlayer::new(SimConfig {
                start_latency: Duration::from_millis(40 + 50 * at),
                load_time: Duration::from_millis(200 + 120 * at),
                rate_error_ppm: [0, 120, -150, 200, -200, 60, -80][at as usize],
                seed: 2 + at,
                ..SimConfig::default()
            })
        })
        .collect();
    let names = ["Sam", "Ren", "Ash", "Kit", "Lee", "Max", "Ivy"];
    let (host, first) = open_pod(&net, &host_player, &players[0], Resolver::new(catalog())).await;
    let mut host_view = host.view();
    let mut guests = vec![first];
    for at in 1..7 {
        let invited = see(&mut host_view, "a link for the next seat", |view| {
            view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
        })
        .await;
        let link = invited.state.invitation.and_then(|invitation| invitation.link).expect("a link");
        let mut setup = guest_setup(&net, &players[at], Resolver::new(catalog()));
        setup.name = names[at].into();
        setup.dialer = Arc::new(net.dialer([0x50 + at as u8; 32]));
        let guest =
            Pod::join(setup, Invitation::parse(&link).expect("the link reads")).expect("a guest");
        let mut view = guest.view();
        let joined = see(&mut view, "the guest in the Pod", |view| {
            view.state.stage == Stage::Open && view.state.guests.len() == at + 1
        })
        .await;
        assert_eq!(joined.state.you, ParticipantId::GUESTS[at]);
        guests.push(guest);
    }
    let full =
        see(&mut host_view, "seven guests at the host", |view| view.state.guests.len() == 7).await;
    let seen: Vec<_> = full.state.guests.iter().map(|guest| guest.profile.name.as_str()).collect();
    assert_eq!(seen, names);
    // Every guest sees all the others, and the pictures list would be in seat order.
    for guest in &guests {
        let mut view = guest.view();
        see(&mut view, "a guest sees all seven", |view| view.state.guests.len() == 7).await;
    }
    // Every seat is taken: no invitation is open.
    let closed = see(&mut host_view, "no invitation while full", |view| {
        view.state.invitation.as_ref().is_none_or(|invitation| invitation.link.is_none())
    })
    .await;
    assert_eq!(closed.state.guests.len(), 7);

    // The last guest adds a track. It plays on all eight players, close together, for a minute.
    let last = guests.last().expect("a last guest");
    let added = last.append(track(&tracks, "blue-hour").await).await.expect("added");
    see(&mut host_view, "the host playing", |view| playing(view, "Blue hour")).await;
    for guest in &guests {
        let mut view = guest.view();
        let shown = see(&mut view, "a guest playing", |view| playing(view, "Blue hour")).await;
        let current = shown.state.queue.current.expect("a current item");
        assert_eq!(current.id, added);
        assert_eq!(current.added_by, ParticipantId::GUESTS[6]);
    }
    let mut widest = 0.0f64;
    for _ in 0..12 {
        sleep(Duration::from_secs(5)).await;
        for (at, player) in players.iter().enumerate() {
            let gap = apart(&host_player, player);
            assert!(gap < 60.0, "{} is {gap} ms from the host", names[at]);
            widest = widest.max(gap);
        }
    }
    // Shown with `--nocapture`. docs/decisions/0019-eight-person-pods.md quotes it.
    println!("eight players: the widest gap to the host over a minute was {widest:.1} ms");

    // The first guest leaves. The others stay, and the free seat gets a link again.
    guests.remove(0).command(Command::Leave).await.expect("the first guest leaves");
    let after = see(&mut host_view, "six guests left and a new link", |view| {
        view.state.guests.len() == 6
            && view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
    })
    .await;
    assert!(after.state.guests.iter().all(|guest| guest.id != ParticipantId::GUEST));
    for guest in &guests {
        let mut view = guest.view();
        let stays =
            see(&mut view, "a guest sees the first go", |view| view.state.guests.len() == 6).await;
        assert_eq!(stays.state.stage, Stage::Open);
        assert!(playing(&stays, "Blue hour"));
    }

    // The host takes the last guest out too.
    host.command(Command::RemoveGuest { who: ParticipantId::GUESTS[6] }).await.expect("removed");
    let mut last_view = guests.last().expect("a last guest").view();
    see(&mut last_view, "the last guest out", |view| view.state.over.is_some()).await;
    see(&mut host_view, "five guests at the host", |view| view.state.guests.len() == 5).await;
}

#[tokio::test(start_paused = true)]
async fn a_mute_is_this_computers_alone_and_the_music_stays_in_time() {
    let net = net();
    let tracks = catalog();
    let host_player = SimPlayer::new(SimConfig::default());
    let guest_player = SimPlayer::new(SimConfig { seed: 3, ..SimConfig::default() });
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());
    let two = vec![track(&tracks, "blue-hour").await, track(&tracks, "weightless").await];
    guest
        .command(Command::Add { tracks: two, place: Place::End, note: None })
        .await
        .expect("tracks added");
    see(&mut guest_view, "the guest playing", |view| playing(view, "Blue hour")).await;
    sleep(Duration::from_secs(5)).await;

    // The guest mutes: its view says so, its player goes on playing, and the host sees nothing.
    let links_before = net.links_made();
    guest.command(Command::Mute { muted: true }).await.expect("muted");
    see(&mut guest_view, "the guest muted", |view| view.state.player.muted).await;
    assert!(guest_player.muted() && !host_player.muted());
    sleep(Duration::from_secs(10)).await;
    assert!(guest_player.is_sounding(), "a muted player still plays on the timeline");
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));
    assert!(!host_view.borrow().state.player.muted);
    assert!(playing(&host_view.borrow(), "Blue hour"));

    // The Pod moves on while the guest is muted, and the guest's player with it.
    host.command(Command::Next).await.expect("next");
    see(&mut guest_view, "the guest on the second track", |view| playing(view, "Weightless")).await;
    sleep(Duration::from_secs(8)).await;
    assert!(guest_player.muted(), "a new track keeps the mute");

    // Unmuted, the guest is where the Pod is.
    guest.command(Command::Mute { muted: false }).await.expect("unmuted");
    see(&mut guest_view, "the guest unmuted", |view| !view.state.player.muted).await;
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));
    assert_eq!(net.links_made(), links_before, "muting made no new link");
    see(&mut host_view, "the host still playing", |view| playing(view, "Weightless")).await;

    // A mute left on when the guest leaves is taken off with the Pod.
    guest.command(Command::Mute { muted: true }).await.expect("muted again");
    guest.command(Command::Leave).await.expect("leave");
    guest.ended().await;
    assert!(!guest_player.muted(), "leaving the Pod takes the mute off");
}

/// A name changed during a Pod shows on the other side at once, from the host and from a
/// guest, through the `profile` intent the protocol always had, and playback stays together.
/// A name that breaks the rules is refused and nothing changes.
#[tokio::test(start_paused = true)]
async fn a_new_name_shows_in_the_pod_at_once_and_the_music_stays_in_time() {
    let net = net();
    let tracks = catalog();
    let host_player = SimPlayer::new(SimConfig::default());
    let guest_player = SimPlayer::new(SimConfig { seed: 2, ..SimConfig::default() });
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());
    let one = vec![track(&tracks, "blue-hour").await];
    host.command(Command::Add { tracks: one, place: Place::End, note: None }).await.expect("added");
    see(&mut guest_view, "the guest playing", |view| playing(view, "Blue hour")).await;

    guest.command(Command::Rename { name: "  Samuel ".into() }).await.expect("renamed");
    see(&mut host_view, "the host sees the guest's new name", |view| {
        view.state.guests.first().is_some_and(|guest| guest.profile.name == "Samuel")
    })
    .await;
    host.command(Command::Rename { name: "Robin".into() }).await.expect("renamed");
    see(&mut guest_view, "the guest sees the host's new name", |view| {
        view.state.host.as_ref().is_some_and(|host| host.profile.name == "Robin")
    })
    .await;

    let refused = guest.command(Command::Rename { name: "   ".into() }).await;
    assert!(matches!(refused, Err(Refusal::Invalid { .. })), "{refused:?}");
    let refused = host.command(Command::Rename { name: "x".repeat(41) }).await;
    assert!(matches!(refused, Err(Refusal::Invalid { .. })), "{refused:?}");
    sleep(Duration::from_secs(2)).await;
    let shown = guest_view.borrow().clone();
    assert_eq!(shown.state.host.map(|host| host.profile.name).as_deref(), Some("Robin"));

    sleep(Duration::from_secs(10)).await;
    let gap = apart(&host_player, &guest_player);
    assert!(gap < 60.0, "the guest is {gap} ms from the host after the renames");
    assert!(playing(&guest_view.borrow(), "Blue hour"));
}

/// Reactions and dedications (minor 4, Orca 2.1): a note on an added track reaches the other
/// side with the item, a reaction from the guest shows on both sides even when the guest may
/// not change the queue, and pressing it again takes it back.
#[tokio::test(start_paused = true)]
async fn a_note_travels_with_its_track_and_reactions_reach_both_sides() {
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());
    let tracks = catalog();
    let one = vec![track(&tracks, "blue-hour").await];
    let note = Some("  for the drive home  ".to_owned());
    host.command(Command::Add { tracks: one, place: Place::End, note }).await.expect("added");
    let seen = see(&mut guest_view, "the guest playing", |view| playing(view, "Blue hour")).await;
    let current = seen.state.queue.current.expect("a current item");
    assert_eq!(current.note.as_deref(), Some("for the drive home"));

    let listen_only = Permissions { queue: false, playback: false };
    host.command(Command::Permissions { permissions: listen_only }).await.expect("permissions");
    see(&mut guest_view, "the new permissions", |view| view.state.permissions == listen_only).await;
    let love = Command::React { item: current.id, reaction: Reaction::Love, on: true };
    guest.command(love.clone()).await.expect("a guest may react");
    let loved = |view: &PodView| {
        view.state.queue.current.as_ref().is_some_and(|item| {
            item.reactions
                .iter()
                .any(|r| r.who == ParticipantId::GUEST && r.reaction == Reaction::Love)
        })
    };
    see(&mut host_view, "the love at the host", loved).await;
    see(&mut guest_view, "the love at the guest", loved).await;
    let back = Command::React { item: current.id, reaction: Reaction::Love, on: false };
    guest.command(back).await.expect("taken back");
    see(&mut host_view, "no love at the host", |view| !loved(view)).await;
    let too_long = Some("x".repeat(81));
    let two = vec![track(&tracks, "weightless").await];
    let refused =
        host.command(Command::Add { tracks: two, place: Place::End, note: too_long }).await;
    assert!(matches!(refused, Err(Refusal::Invalid { .. })), "{refused:?}");
}

#[tokio::test(start_paused = true)]
async fn discord_resync_keeps_each_players_manual_offset() {
    use orca_protocol::VoiceMode::{Listen, Sing};
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let voice = |mode| Command::Voice { mode: Some(mode), ping_ms: None, buffer_ms: None };
    host.command(voice(Sing)).await.expect("singer");
    guest.command(voice(Listen)).await.expect("listener");
    for (side, offset_ms) in [(&host, -35), (&guest, 50)] {
        let tuning = Tuning { offset_ms, ..Tuning::PRECISION };
        side.command(Command::Tuning { tuning }).await.expect("tuning");
        side.command(Command::Resync).await.expect("resync");
    }
    for (singer, listener) in [(&host, &guest), (&guest, &host)] {
        listener.command(voice(Listen)).await.expect("listen");
        singer.command(voice(Sing)).await.expect("sing");
        listener.command(Command::Resync).await.expect("resync again");
        sleep(Duration::from_secs(3)).await;
        assert_eq!(host.telemetry().borrow().tuning.offset_ms, -35);
        assert_eq!(guest.telemetry().borrow().tuning.offset_ms, 50);
    }
}

#[tokio::test(start_paused = true)]
async fn discord_turns_and_local_music_delay_follow_both_ends() {
    use orca_protocol::VoiceMode::*;
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let tracks = catalog();
    let (host, guest) =
        open_pod(&net, &host_player, &guest_player, Resolver::new(tracks.clone())).await;
    let (mut h, mut g) = (host.view(), guest.view());
    let voice = |mode| Command::Voice { mode: Some(mode), ping_ms: Some(30), buffer_ms: Some(40) };
    let singers = |v: &PodView| {
        let turns = v.state.voices.as_ref().expect("supported");
        turns.seats.iter().take(turns.active.into()).map(|s| s.who).collect::<Vec<_>>()
    };
    let (a, b) = tokio::join!(host.command(voice(Sing)), guest.command(voice(Sing)));
    a.expect("host chooses");
    b.expect("guest chooses");
    let both =
        |v: &PodView| v.state.voices.as_ref().is_some_and(|s| s.seats.len() == 2 && s.active == 1);
    see(&mut h, "two choices", both).await;
    see(&mut g, "same choices", both).await;
    let first = singers(&h.borrow())[0];
    assert_eq!(singers(&g.borrow()), [first]);
    let next =
        if first == ParticipantId::HOST { ParticipantId::GUEST } else { ParticipantId::HOST };
    let items = vec![track(&tracks, "weightless").await, track(&tracks, "weightless").await];
    host.command(Command::Add { tracks: items, place: Place::End, note: None })
        .await
        .expect("tracks");
    see(&mut g, "start preserves turn", |v| {
        v.state.queue.current.is_some() && singers(v) == [first]
    })
    .await;
    host.command(Command::Next).await.expect("next track");
    see(&mut h, "next singer", |v| singers(v) == [next]).await;
    see(&mut g, "same turn", |v| singers(v) == [next]).await;
    guest.command(voice(Duet)).await.expect("legacy request");
    see(&mut h, "legacy choice listens", |v| {
        v.state.voices.as_ref().is_some_and(|s| {
            s.active == 1
                && s.seats
                    .iter()
                    .any(|seat| seat.who == ParticipantId::GUEST && seat.mode == Listen)
        })
    })
    .await;
    host.command(voice(Listen)).await.expect("steps down");
    see(&mut h, "no singer", |v| singers(v).is_empty()).await;
    host.command(voice(Sing)).await.expect("solo");
    see(&mut g, "local playout delay", |v| v.state.voice_delay_ms == 110).await;
    guest.command(voice(Off)).await.expect("stop");
    see(&mut g, "baseline restored", |v| v.state.voice_delay_ms == 0).await;
}

/// The Pod's chat (minor 4, Orca 2.1): what the host and the guest say reaches both sides in
/// order, a guest may chat whatever the host's locks say, and a line over 500 characters is
/// refused.
#[tokio::test(start_paused = true)]
async fn chat_reaches_both_sides_in_order() {
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());
    let locked = Permissions { queue: false, playback: false };
    host.command(Command::Permissions { permissions: locked }).await.expect("permissions");
    see(&mut guest_view, "the locks", |view| view.state.permissions == locked).await;
    host.command(Command::Chat { text: "  hello there  ".into() }).await.expect("the host says");
    guest.command(Command::Chat { text: "hi".into() }).await.expect("the guest says");
    let said = |view: &PodView| {
        view.state.chat.iter().map(|line| (line.who, line.text.clone())).collect::<Vec<_>>()
    };
    let both = vec![
        (ParticipantId::HOST, "hello there".to_owned()),
        (ParticipantId::GUEST, "hi".to_owned()),
    ];
    see(&mut host_view, "both lines at the host", |view| said(view) == both).await;
    see(&mut guest_view, "both lines at the guest", |view| said(view) == both).await;
    let long = guest.command(Command::Chat { text: "x".repeat(501) }).await;
    assert!(matches!(long, Err(Refusal::Rejected { .. } | Refusal::Invalid { .. })), "{long:?}");
    let empty = host.command(Command::Chat { text: "   ".into() }).await;
    assert!(empty.is_err(), "{empty:?}");
}

/// Before a track is queued, a side asks who can play it, and every side answers from its own
/// catalog. A side whose catalog cannot be asked says neither yes nor no.
#[tokio::test(start_paused = true)]
async fn a_question_about_tracks_is_answered_from_every_catalog() {
    use AvailabilityState::{Matched, Pending, Unavailable};
    let net = net();
    let tracks = catalog();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    // The guest's service has two of the three tracks.
    let fewer = Arc::new(
        SimCatalog::builder(ProviderKind::Simulated)
            .entry("blue-hour", "Blue hour", &["Stillwater"], 222_000, Some("USAAA2600001"))
            .entry("weightless", "Weightless", &["Halcyon"], 246_000, Some("USAAA2600002"))
            .build(),
    );
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(fewer)).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());
    assert!(host_view.borrow().state.can_ask && guest_view.borrow().state.can_ask);

    // The tracks as another service's search gave them: its ids, not this catalog's.
    let mut asked = vec![track(&tracks, "blue-hour").await, track(&tracks, "night-drive").await];
    for (track, id) in asked.iter_mut().zip(["11", "12"]) {
        track.refs = vec![ProviderRef { provider: ProviderKind::Tidal, id: id.into() }];
    }
    let answers = |view: &PodView| {
        view.state.who_has.as_ref().map(|has| {
            has.answers.iter().map(|answer| (answer.who, answer.found.clone())).collect::<Vec<_>>()
        })
    };
    let both = Some(vec![
        (ParticipantId::HOST, vec![Matched, Matched]),
        (ParticipantId::GUEST, vec![Matched, Unavailable]),
    ]);
    host.command(Command::Ask { tracks: asked.clone() }).await.expect("the host asks");
    let seen = see(&mut host_view, "both answers at the host", |view| answers(view) == both).await;
    let has = seen.state.who_has.expect("the host's question");
    assert_eq!(has.tracks.len(), 2);
    assert_eq!(has.tracks[0].as_ref().map(|at| at.id.as_str()), Some("11"));
    // The question is the host's: the guest answered it and shows none of its own.
    assert_eq!(guest_view.borrow().state.who_has, None);

    // The guest asks too, and the host's question stands beside it.
    guest.command(Command::Ask { tracks: asked[1..].to_vec() }).await.expect("the guest asks");
    let one =
        Some(vec![(ParticipantId::HOST, vec![Matched]), (ParticipantId::GUEST, vec![Unavailable])]);
    see(&mut guest_view, "both answers at the guest", |view| answers(view) == one).await;
    assert_eq!(answers(&host_view.borrow()), both);

    // Taken back: nothing of it is left on either side.
    host.command(Command::Ask { tracks: Vec::new() }).await.expect("taken back");
    see(&mut host_view, "no question at the host", |view| view.state.who_has.is_none()).await;
    let many = vec![asked[0].clone(); orca_protocol::ASK_MOST + 1];
    let refused = host.command(Command::Ask { tracks: many }).await;
    assert!(matches!(refused, Err(Refusal::Invalid { .. })), "{refused:?}");

    // A side with no catalog to ask does not say that it lacks the track.
    drop((host, guest));
    let other = self::net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let offline = Resolver::offline(ProviderKind::Simulated);
    let (host, guest) = open_pod(&other, &host_player, &guest_player, offline).await;
    let mut host_view = host.view();
    host.command(Command::Ask { tracks: asked[..1].to_vec() }).await.expect("the host asks");
    let unknown =
        Some(vec![(ParticipantId::HOST, vec![Matched]), (ParticipantId::GUEST, vec![Pending])]);
    see(&mut host_view, "an answer that says not known", |view| answers(view) == unknown).await;
    drop(guest);
}

/// What a guest's player did while the link was down, or before another host took over, is told
/// again: nobody waits for an advertisement that is over, and one that still plays is known.
#[tokio::test(start_paused = true)]
async fn an_advertisement_is_told_again_after_a_lost_link_and_to_a_new_host() {
    let net = net();
    let (a, b) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &a, &b, Resolver::new(catalog())).await;
    let (mut hosts, mut guests) = (host.view(), guest.view());
    let heard = |view: &PodView| !view.state.adverts.is_empty();
    b.set_advert(true);
    see(&mut hosts, "the advertisement at the host", heard).await;

    for on in [false, true] {
        net.set_reachable(false);
        net.last_link().expect("link").lose();
        see(&mut guests, "away", |v| v.state.stage == Stage::Away).await;
        b.set_advert(on);
        tokio::time::sleep(Duration::from_secs(2)).await;
        net.set_reachable(true);
        see(&mut guests, "back", |v| v.state.stage == Stage::Open).await;
        see(&mut hosts, "how it is now", |v| heard(v) == on).await;
        see(&mut guests, "how it is now, at the guest", |v| heard(v) == on).await;
    }

    // The guest takes the Pod over with the advertisement still playing.
    let offer = Command::OfferHost { to: Some(ParticipantId::GUEST) };
    host.command(offer).await.expect("offer");
    see(&mut guests, "offered", |v| v.state.offer.is_some()).await;
    guest.command(Command::AnswerOffer { accept: true }).await.expect("handoff");
    see(&mut guests, "hosting", |v| v.state.role == Role::Host && heard(v)).await;
    see(&mut hosts, "told by the new host", |v| v.state.role == Role::Guest && heard(v)).await;
}

#[tokio::test(start_paused = true)]
async fn a_dropped_offer_expires_and_an_edit_in_flight_reaches_the_new_host() {
    let net = net();
    let (a, b) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &a, &b, Resolver::new(catalog())).await;
    let (mut hosts, mut guests) = (host.view(), guest.view());
    let current = host.append(track(&catalog(), "blue-hour").await).await.expect("first");
    see(&mut guests, "playing", |v| playing(v, "Blue hour")).await;
    let offer = || Command::OfferHost { to: Some(ParticipantId::GUEST) };
    host.command(offer()).await.expect("offer");
    see(&mut guests, "offered", |v| v.state.offer.is_some()).await;
    net.set_reachable(false);
    net.last_link().expect("link").lose();
    see(&mut guests, "away", |v| v.state.stage == Stage::Away).await;
    see(&mut hosts, "offer cancelled", |v| {
        v.state.offer.is_none()
            && v.state.offer_past.as_ref().is_some_and(|o| o.outcome == OfferOutcome::Left)
    })
    .await;
    net.set_reachable(true);
    see(&mut guests, "back", |v| v.state.stage == Stage::Open && v.state.offer.is_none()).await;
    assert_eq!(guest.command(Command::AnswerOffer { accept: true }).await, Err(Refusal::NoOffer));
    host.command(offer()).await.expect("offer again");
    see(&mut guests, "offered again", |v| v.state.offer.is_some()).await;
    let song = track(&catalog(), "weightless").await;
    let (addition, accepted) =
        tokio::join!(guest.append(song), guest.command(Command::AnswerOffer { accept: true }));
    let added = addition.expect("edit");
    accepted.expect("handoff");
    for (view, role) in [(&mut hosts, Role::Guest), (&mut guests, Role::Host)] {
        let after = see(view, "both seats after handoff", |v| {
            v.state.role == role
                && v.state.stage == Stage::Open
                && v.state.queue.unanswered == 0
                && v.state.guests.len() == 1
                && v.state.guests[0].presence == Presence::Here
        })
        .await;
        let queue = after.state.queue;
        assert_eq!(queue.current.expect("current").id, current);
        assert_eq!(queue.upcoming.len(), 1);
        assert_eq!(queue.upcoming[0].id, added);
        assert_eq!(queue.upcoming[0].added_by, ParticipantId::HOST);
    }
}

#[tokio::test(start_paused = true)]
async fn concurrent_queue_changes_converge_and_survive_reconnection() {
    let net = net();
    let (a, b) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &a, &b, Resolver::new(catalog())).await;
    let (mut hosts, mut guests) = (host.view(), guest.view());
    let song = track(&catalog(), "night-drive").await;
    let current = host.append(song.clone()).await.expect("current");
    let gone = host.append(song.clone()).await.expect("remove this");
    let kept = guest.append(song.clone()).await.expect("keep this");
    let moved = host.append(song.clone()).await.expect("move this");
    see(&mut guests, "initial queue", |v| {
        v.state.queue.upcoming.len() == 3 && v.state.queue.unanswered == 0
    })
    .await;
    let (added_a, added_b, movement, removal) = tokio::join!(
        host.append(song.clone()),
        guest.append(song.clone()),
        host.command(Command::Move { item: moved, place: Place::Next }),
        guest.command(Command::Remove { item: gone })
    );
    movement.expect("move");
    removal.expect("remove");
    let added_a = added_a.expect("added by host");
    let added_b = added_b.expect("added by guest");
    let (shuffle, balance) =
        tokio::join!(host.command(Command::Shuffle), guest.command(Command::Balance));
    shuffle.expect("shuffle");
    balance.expect("balance");
    let order = |v: &PodView| v.state.queue.upcoming.iter().map(|item| item.id).collect::<Vec<_>>();
    let final_host =
        see(&mut hosts, "edits committed", |v| v.state.queue.upcoming.len() == 4).await;
    let ids = order(&final_host);
    for expected in [kept, moved, added_a, added_b] {
        assert!(ids.contains(&expected));
    }
    let agreed = |v: &PodView| {
        v.state.stage == Stage::Open
            && v.state.queue.unanswered == 0
            && v.state.queue.rev == final_host.state.queue.rev
            && order(v) == ids
            && v.state.queue.current.as_ref().is_some_and(|i| i.id == current)
    };
    see(&mut guests, "same item IDs", agreed).await;
    net.last_link().expect("link").lose();
    see(&mut guests, "dropped", |v| v.state.stage == Stage::Away).await;
    see(&mut guests, "same order after reconnect", agreed).await;
    assert!(agreed(&hosts.borrow()));
    assert_eq!(hosts.borrow().state.guests.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn appended_copies_keep_their_ids_and_owners_across_a_lost_link_and_a_lock() {
    let net = net();
    let (a, b) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &a, &b, Resolver::new(catalog())).await;
    let (mut hosts, mut guests) = (host.view(), guest.view());
    let song = track(&catalog(), "blue-hour").await;
    let first = host.append(song.clone()).await.expect("host copy");
    see(&mut guests, "the host copy", |v| playing(v, "Blue hour")).await;
    let second = guest.append(song.clone()).await.expect("guest copy");
    assert_ne!(first, second);
    let copies = |v: &PodView| {
        let q = &v.state.queue;
        q.current.iter().chain(&q.upcoming).map(|item| (item.id, item.added_by)).collect::<Vec<_>>()
    };
    let pair = [(first, ParticipantId::HOST), (second, ParticipantId::GUEST)];
    see(&mut hosts, "the guest copy at the host", |v| copies(v) == pair).await;
    see(&mut guests, "confirmed copies", |v| v.state.queue.unanswered == 0 && copies(v) == pair)
        .await;
    net.set_reachable(false);
    net.last_link().expect("link").lose();
    see(&mut guests, "guest away", |v| v.state.stage == Stage::Away).await;
    let permissions = Permissions { queue: false, playback: true };
    host.command(Command::Permissions { permissions }).await.expect("lock");
    let third = host.append(song.clone()).await.expect("host can still add");
    net.set_reachable(true);
    let back = see(&mut guests, "the locked queue on return", |v| {
        v.state.stage == Stage::Open
            && !v.state.permissions.queue
            && v.state.queue.upcoming.len() == 2
    })
    .await;
    assert_eq!(copies(&back), [pair[0], pair[1], (third, ParticipantId::HOST)]);
    let refused = guest.append(song).await;
    assert!(
        matches!(refused, Err(Refusal::Rejected { reason: RejectReason::NotAllowed })),
        "{refused:?}"
    );
    assert_eq!(copies(&hosts.borrow()), copies(&guests.borrow()));
}

/// Balance (minor 9, docs/decisions/0028-queue-balance.md): either side asks, the host works the
/// order out from its own queue, and both sides show the same turns. Balanced already is no
/// error and moves nothing, and a locked queue refuses the guest.
#[tokio::test(start_paused = true)]
async fn the_queue_is_balanced_by_the_host_and_both_sides_show_the_same_turns() {
    let net = net();
    let (host_player, guest_player) = (SimPlayer::default(), SimPlayer::default());
    let (host, guest) = open_pod(&net, &host_player, &guest_player, Resolver::new(catalog())).await;
    let (mut host_view, mut guest_view) = (host.view(), guest.view());
    assert!(host_view.borrow().state.can_balance && guest_view.borrow().state.can_balance);
    let tracks = catalog();
    let one = vec![track(&tracks, "blue-hour").await];
    host.command(Command::Add { tracks: one, place: Place::End, note: None }).await.expect("added");
    see(&mut guest_view, "the first track playing", |view| playing(view, "Blue hour")).await;

    // The host adds two, then the guest adds two: upcoming is host, host, guest, guest.
    let pair =
        || async { vec![track(&tracks, "weightless").await, track(&tracks, "night-drive").await] };
    host.command(Command::Add { tracks: pair().await, place: Place::End, note: None })
        .await
        .expect("added");
    see(&mut guest_view, "the host's two", |view| view.state.queue.upcoming.len() == 2).await;
    guest
        .command(Command::Add { tracks: pair().await, place: Place::End, note: None })
        .await
        .expect("added");
    let by = |view: &PodView| -> Vec<ParticipantId> {
        view.state.queue.upcoming.iter().map(|item| item.added_by).collect()
    };
    let (h, g) = (ParticipantId::HOST, ParticipantId::GUEST);
    see(&mut host_view, "four upcoming", |view| by(view) == [h, h, g, g]).await;
    see(&mut guest_view, "four upcoming", |view| by(view) == [h, h, g, g]).await;
    let first = host_view.borrow().state.queue.upcoming[0].id;

    guest.command(Command::Balance).await.expect("the guest asks");
    let hosts = see(&mut host_view, "turns at the host", |view| by(view) == [h, g, h, g]).await;
    let guests = see(&mut guest_view, "turns at the guest", |view| by(view) == [h, g, h, g]).await;
    // Both show the same rows in the same order, and the track that was next still is.
    let ids = |view: &PodView| -> Vec<_> {
        view.state.queue.upcoming.iter().map(|item| item.id).collect()
    };
    assert_eq!(ids(&hosts), ids(&guests));
    // Both sides heard who pressed it, from the host's event.
    assert_eq!(hosts.state.queue.reordered_by, Some(g));
    assert_eq!(guests.state.queue.reordered_by, Some(g));
    assert_eq!(hosts.state.queue.upcoming[0].id, first);

    // Balanced already: nothing is refused and nothing moves.
    let rev = host_view.borrow().state.queue.rev;
    host.command(Command::Balance).await.expect("a no-op is not an error");
    guest.command(Command::Balance).await.expect("a no-op is not an error");
    sleep(Duration::from_secs(1)).await;
    assert_eq!(host_view.borrow().state.queue.rev, rev);
    assert_eq!(guest_view.borrow().state.queue.rev, rev);

    // A lock stops the guest, not the host.
    let listen_only = Permissions { queue: false, playback: true };
    host.command(Command::Permissions { permissions: listen_only }).await.expect("permissions");
    see(&mut guest_view, "the lock", |view| view.state.permissions == listen_only).await;
    let refused = guest.command(Command::Balance).await;
    assert!(
        matches!(refused, Err(Refusal::Rejected { reason: RejectReason::NotAllowed })),
        "{refused:?}"
    );
}

/// The host hands the Pod to a guest (minor 8, docs/decisions/0024-handing-the-pod-to-a-guest.md).
/// A no leaves everything as it was. A yes makes that guest the host: the queue, the track
/// that plays and its place, the people and what they said go with it, the two swap seats,
/// the third person keeps theirs, and no player stops or starts its track again. Then the Pod
/// is handed back the same way.
#[tokio::test(start_paused = true)]
async fn the_host_hands_the_pod_to_a_guest_who_says_yes() {
    let net = net();
    let tracks = catalog();
    let host_player = SimPlayer::new(SimConfig::default());
    let sam_player = SimPlayer::new(SimConfig {
        start_latency: Duration::from_millis(300),
        load_time: Duration::from_millis(900),
        seed: 2,
        ..SimConfig::default()
    });
    let ren_player = SimPlayer::new(SimConfig {
        start_latency: Duration::from_millis(120),
        load_time: Duration::from_millis(400),
        rate_error_ppm: 150,
        seed: 3,
        ..SimConfig::default()
    });

    // Bash hosts, Sam and Ren are in the Pod. Each can open a door and dial, for both turns.
    let mut setup = host_setup(&net, &host_player, Resolver::new(catalog()));
    setup.next_entrance = Some(next_entrance(&net, [0x4f; 32]));
    let host = Pod::host(setup).expect("host");
    let mut host_view = host.view();
    let link_of = |view: &PodView| view.state.invitation.as_ref().and_then(|i| i.link.clone());
    let mut join = Vec::new();
    for (at, (name, player, key)) in
        [("Sam", &sam_player, GUEST_KEY), ("Ren", &ren_player, [0x51; 32])].into_iter().enumerate()
    {
        let invited = see(&mut host_view, "a link", |view| link_of(view).is_some()).await;
        let link = link_of(&invited).expect("a link");
        let mut setup = guest_setup(&net, player, Resolver::new(catalog()));
        setup.name = name.into();
        setup.dialer = Arc::new(net.dialer(key));
        setup.next_dialer = Some(next_dialer(&net, [0x45; 32]));
        let guest =
            Pod::join(setup, Invitation::parse(&link).expect("the link reads")).expect("in");
        see(&mut guest.view(), "the guest in the Pod", |view| {
            view.state.stage == Stage::Open && view.state.guests.len() == at + 1
        })
        .await;
        see(&mut host_view, "the guest at the host", |view| view.state.guests.len() == at + 1)
            .await;
        join.push(guest);
    }
    let (sam, ren) = (join.remove(0), join.remove(0));
    let (mut sam_view, mut ren_view) = (sam.view(), ren.view());
    let (bash_seat, ren_seat) = (ParticipantId::GUEST, ParticipantId::SECOND_GUEST);

    // Something plays, and the host says good night.
    let two = vec![track(&tracks, "blue-hour").await, track(&tracks, "weightless").await];
    host.command(Command::Add { tracks: two, place: Place::End, note: None }).await.expect("added");
    for view in [&mut host_view, &mut sam_view, &mut ren_view] {
        see(view, "the first track playing", |view| playing(view, "Blue hour")).await;
    }
    host.command(Command::Chat { text: "good night".into() }).await.expect("said");
    sleep(Duration::from_secs(6)).await;
    assert!(host_player.is_sounding() && sam_player.is_sounding() && ren_player.is_sounding());

    // Only the host offers, and a no changes nothing.
    assert_eq!(host_view.borrow().state.can_offer, CanOffer::Yes);
    assert!(sam_view.borrow().state.can_host);
    let refused = ren.command(Command::OfferHost { to: Some(ParticipantId::GUEST) }).await;
    assert_eq!(refused, Err(Refusal::HostOnly));
    let nobody = ren.command(Command::AnswerOffer { accept: true }).await;
    assert_eq!(nobody, Err(Refusal::NoOffer));
    host.command(Command::OfferHost { to: Some(ParticipantId::GUEST) }).await.expect("offered");
    for view in [&mut host_view, &mut sam_view, &mut ren_view] {
        see(view, "the offer", |view| view.state.offer == Some(ParticipantId::GUEST)).await;
    }
    sam.command(Command::AnswerOffer { accept: false }).await.expect("declined");
    let declined = see(&mut host_view, "the no at the host", |view| {
        view.state.offer.is_none() && view.state.offer_past.is_some()
    })
    .await;
    let past = declined.state.offer_past.expect("how it came out");
    assert_eq!(
        (past.name.as_str(), past.outcome, past.yours),
        ("Sam", OfferOutcome::Declined, false)
    );
    assert_eq!(declined.state.role, Role::Host);
    let told = see(&mut sam_view, "the no at Sam", |view| view.state.offer_past.is_some()).await;
    assert!(told.state.offer_past.is_some_and(|past| past.yours));

    // A yes: Sam hosts from here on. While the Pod changes hands every player goes on with
    // its track, which the positions show: none falls back to the start.
    host.command(Command::OfferHost { to: Some(ParticipantId::GUEST) })
        .await
        .expect("offered again");
    see(&mut sam_view, "the offer again", |view| view.state.offer == Some(ParticipantId::GUEST))
        .await;
    let before = [&host_player, &sam_player, &ren_player]
        .map(|player| player.audible_position_ms().expect("a track is held"));
    sam.command(Command::AnswerOffer { accept: true }).await.expect("accepted");
    let watch_players = async {
        let mut last = before;
        for _ in 0..100 {
            sleep(Duration::from_millis(50)).await;
            for (at, player) in [&host_player, &sam_player, &ren_player].into_iter().enumerate() {
                let now = player.audible_position_ms().expect("a track is held");
                assert!(player.is_sounding(), "player {at} went silent while the Pod moved");
                assert!(
                    now + 400.0 >= last[at],
                    "player {at} went back from {} to {now}",
                    last[at]
                );
                last[at] = now;
            }
        }
    };
    let moved = async {
        let sam = see(&mut sam_view, "Sam as the host", |view| {
            view.state.role == Role::Host
                && view.state.you == ParticipantId::HOST
                && view.state.guests.iter().filter(|g| g.presence == Presence::Here).count() == 2
        })
        .await;
        let bash = see(&mut host_view, "Bash as a guest", |view| {
            view.state.role == Role::Guest
                && view.state.stage == Stage::Open
                && view.state.host.as_ref().is_some_and(|host| host.profile.name == "Sam")
        })
        .await;
        let ren = see(&mut ren_view, "Ren with the new host", |view| {
            view.state.stage == Stage::Open
                && view.state.host.as_ref().is_some_and(|host| host.profile.name == "Sam")
                && view.state.guests.iter().all(|guest| guest.presence == Presence::Here)
        })
        .await;
        (sam, bash, ren)
    };
    let ((sam_now, bash_now, ren_now), ()) = tokio::join!(moved, watch_players);
    assert!(sam_now.state.confirm_everyone, "a new host starts with approval on");

    // The seats: Sam in the host's, Bash where Sam sat, Ren where Ren sat.
    assert_eq!(bash_now.state.you, bash_seat);
    assert_eq!(ren_now.state.you, ren_seat);
    let names = |view: &PodView| {
        let mut names: Vec<(ParticipantId, String)> =
            view.state.guests.iter().map(|guest| (guest.id, guest.profile.name.clone())).collect();
        names.sort();
        names
    };
    let seated = vec![(bash_seat, "Bash".to_owned()), (ren_seat, "Ren".to_owned())];
    assert_eq!(names(&sam_now), seated);
    assert_eq!(names(&bash_now), seated);
    assert_eq!(names(&ren_now), seated);
    // The Pod: the same track at the mark, playing, the second one waiting, and Bash's as
    // Bash's, both the tracks and the words.
    for view in [&sam_now, &bash_now, &ren_now] {
        assert!(playing(view, "Blue hour"), "{:?}", view.state.playback.timeline);
        assert_eq!(view.state.queue.upcoming.len(), 1);
        assert_eq!(view.state.queue.current.as_ref().map(|item| item.added_by), Some(bash_seat));
        let said: Vec<_> =
            view.state.chat.iter().map(|line| (line.who, line.text.as_str())).collect();
        assert_eq!(said, vec![(bash_seat, "good night")]);
        let past = view.state.offer_past.as_ref().expect("how the offer came out");
        assert_eq!(past.outcome, OfferOutcome::Moved);
    }
    assert!(sam_now.state.offer_past.is_some_and(|past| past.yours));
    // In time with each other again a little later, on the new host's clock.
    sleep(Duration::from_secs(8)).await;
    assert!(apart(&host_player, &sam_player) < 60.0, "{} ms", apart(&host_player, &sam_player));
    assert!(apart(&ren_player, &sam_player) < 60.0, "{} ms", apart(&ren_player, &sam_player));
    // And each player is held to the timeline again, the two that changed clocks as well.
    for pod in [&host, &sam, &ren] {
        let lock = pod.telemetry().borrow().mine.lock;
        assert_eq!(lock, orca_protocol::LockState::Locked);
    }

    // Sam runs the Pod now, and Bash is a guest like any other.
    sam.command(Command::Pause).await.expect("the new host pauses");
    for view in [&mut host_view, &mut sam_view, &mut ren_view] {
        see(view, "paused", |view| view.state.playback.timeline.state == PlayState::Paused).await;
    }
    let third = vec![track(&tracks, "night-drive").await];
    host.command(Command::Add { tracks: third, place: Place::End, note: None })
        .await
        .expect("added");
    see(&mut ren_view, "three tracks", |view| view.state.queue.upcoming.len() == 2).await;
    sam.command(Command::Play).await.expect("the new host plays");
    see(&mut host_view, "playing again", |view| playing(view, "Blue hour")).await;
    assert!(sam_view.borrow().state.invitation.as_ref().is_some_and(|i| i.link.is_some()));

    // And back: Sam offers the Pod to Bash, who takes it.
    see(&mut sam_view, "able to offer", |view| view.state.can_offer == CanOffer::Yes).await;
    sam.command(Command::OfferHost { to: Some(bash_seat) }).await.expect("offered back");
    see(&mut host_view, "the offer back", |view| view.state.offer == Some(bash_seat)).await;
    host.command(Command::AnswerOffer { accept: true }).await.expect("accepted back");
    let back = see(&mut host_view, "Bash as the host again", |view| {
        view.state.role == Role::Host
            && view.state.guests.iter().filter(|g| g.presence == Presence::Here).count() == 2
    })
    .await;
    assert_eq!(names(&back), vec![(bash_seat, "Sam".to_owned()), (ren_seat, "Ren".to_owned())]);
    assert_eq!(
        back.state.queue.current.as_ref().map(|item| item.added_by),
        Some(ParticipantId::HOST)
    );
    see(&mut sam_view, "Sam as a guest", |view| {
        view.state.role == Role::Guest
            && view.state.stage == Stage::Open
            && view.state.you == bash_seat
    })
    .await;
    see(&mut ren_view, "Ren with Bash again", |view| {
        view.state.stage == Stage::Open
            && view.state.host.as_ref().is_some_and(|host| host.profile.name == "Bash")
    })
    .await;

    // The Pod ends when its host ends it, as ever.
    host.command(Command::Leave).await.expect("ended");
    for view in [&mut sam_view, &mut ren_view] {
        see(view, "the end", |view| view.state.over.is_some()).await;
    }
    assert_eq!(sam_view.borrow().state.over, Some(Over::Ended { reason: EndReason::HostEnded }));
}

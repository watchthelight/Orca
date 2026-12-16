// <wtl> project: orca | file: crates/engine/tests/audit_2_0.rs | author: watchthelight </wtl>
//! Reproductions for docs/design/audit-2.0.md. Each test states what should hold and is marked
//! `should_panic` while the defect stands, so that the suite stays green and the day the defect
//! is fixed the mark fails and tells whoever fixed it to remove it. Simulation only.

use std::{sync::Arc, time::Duration};

use orca_catalog::{Catalog, Resolver, SimCatalog};
use orca_engine::{CODE_LIFETIME, Command, GuestSetup, HostSetup, MemoryNet, Pod, PodView, Stage};
use orca_players::{SimConfig, SimPlayer};
use orca_protocol::{Avatar, ParticipantId, Permissions, Place, ProviderKind, invite::Invitation};
use orca_sync::Tuning;
use orca_transport::{Conditions, Direction};
use tokio::{sync::watch, time::timeout};

fn catalog() -> Arc<SimCatalog> {
    Arc::new(
        SimCatalog::builder(ProviderKind::Simulated)
            .entry("blue-hour", "Blue hour", &["Stillwater"], 222_000, Some("USAAA2600001"))
            .entry("weightless", "Weightless", &["Halcyon"], 246_000, Some("USAAA2600002"))
            .build(),
    )
}

fn net() -> MemoryNet {
    let way = Direction { delay: Duration::from_millis(20), ..Direction::default() };
    MemoryNet::new(Conditions { host_to_guest: way, guest_to_host: way, ..Conditions::default() })
}

fn guess(player: &SimPlayer) -> Option<i32> {
    i32::try_from(player.config().start_latency.as_millis()).ok()
}

fn host_setup(net: &MemoryNet, player: &SimPlayer) -> HostSetup {
    HostSetup {
        name: "Bash".into(),
        avatar: Avatar { hue: 24 },
        player: Arc::new(player.clone()),
        resolver: Arc::new(Resolver::new(catalog())),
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
        next_dialer: None,
        next_entrance: None,
    }
}

fn guest_setup(net: &MemoryNet, player: &SimPlayer, name: &str, key: u8) -> GuestSetup {
    GuestSetup {
        name: name.into(),
        avatar: Avatar { hue: 200 },
        app: "audit tests".into(),
        player: Arc::new(player.clone()),
        resolver: Arc::new(Resolver::new(catalog())),
        dialer: Arc::new(net.dialer([key; 32])),
        tuning: Tuning::default(),
        start_delay_guess_ms: guess(player),
        first_start_delay_guess_ms: None,
        seek_lead_guess_ms: None,
        picture: None,
        orca_id: None,
        next_entrance: None,
        next_dialer: None,
        seed: 9,
        code_lifetime: orca_engine::CODE_LIFETIME,
    }
}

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
        _ => panic!("never saw: {what}\nlast view: {:?}", view.borrow().state.over),
    }
}

async fn join(
    net: &MemoryNet,
    host_view: &mut watch::Receiver<PodView>,
    name: &str,
    key: u8,
) -> Pod {
    let invited = see(host_view, "a link", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
    })
    .await;
    let link = invited.state.invitation.and_then(|invitation| invitation.link).expect("a link");
    let player = SimPlayer::new(SimConfig::default());
    let guest = Pod::join(
        guest_setup(net, &player, name, key),
        Invitation::parse(&link).expect("the link reads"),
    )
    .expect("a guest");
    see(&mut guest.view(), "the guest in the Pod", |view| view.state.stage == Stage::Open).await;
    guest
}

/// The name this view would put under an item added by `seat`: the same lookup the interface
/// makes (apps/desktop/src/lib/pod.ts `seat()` over `people()`), on the engine's own view.
fn credit(view: &PodView, seat: ParticipantId) -> Option<String> {
    std::iter::once(&view.state.host)
        .flatten()
        .chain(view.state.guests.iter())
        .find(|person| person.id == seat)
        .map(|person| person.profile.name.clone())
}

/// Finding 2. "Blue hour" is added by Kai (seat 1). Kai leaves, Jules takes seat 1. The item
/// is the same item, and it must not be credited to Jules.
#[tokio::test(start_paused = true)]
#[should_panic(expected = "credited to Jules")]
async fn a_replacement_guest_does_not_inherit_the_credit_of_a_track() {
    let net = net();
    let host_player = SimPlayer::new(SimConfig::default());
    let host = Pod::host(host_setup(&net, &host_player)).expect("host");
    let mut host_view = host.view();
    let kai = join(&net, &mut host_view, "Kai", 0x41).await;
    see(&mut host_view, "Kai at the host", |view| view.state.guests.len() == 1).await;

    let tracks = catalog();
    let blue = tracks.by_id("blue-hour").await.expect("answers").expect("has it").track;
    let weightless = tracks.by_id("weightless").await.expect("answers").expect("has it").track;
    kai.command(Command::Add { tracks: vec![blue], place: Place::End, note: None })
        .await
        .expect("added");
    kai.command(Command::Add { tracks: vec![weightless], place: Place::End, note: None })
        .await
        .expect("added");
    let before = see(&mut host_view, "both tracks queued", |view| {
        view.state.queue.current.is_some() && !view.state.queue.upcoming.is_empty()
    })
    .await;
    let current = before.state.queue.current.clone().expect("current");
    let upcoming = before.state.queue.upcoming[0].clone();
    assert_eq!(current.added_by, ParticipantId::GUEST);
    assert_eq!(credit(&before, current.added_by).as_deref(), Some("Kai"));

    kai.command(Command::Leave).await.expect("Kai leaves");
    let gone = see(&mut host_view, "Kai gone", |view| view.state.guests.is_empty()).await;
    // The credit has nothing to resolve to now: the interface shows no name.
    assert_eq!(credit(&gone, current.added_by), None);

    let _jules = join(&net, &mut host_view, "Jules", 0x4a).await;
    let after = see(&mut host_view, "Jules at the host", |view| view.state.guests.len() == 1).await;
    let current_after = after.state.queue.current.clone().expect("current");
    assert_eq!(current_after.id, current.id, "same item");
    assert_eq!(after.state.queue.upcoming[0].id, upcoming.id, "same upcoming item");
    // What must hold: nobody but Kai is named for Kai's tracks.
    for item in [&current_after, &after.state.queue.upcoming[0]] {
        let name = credit(&after, item.added_by);
        assert_ne!(
            name.as_deref(),
            Some("Jules"),
            "item {:?} (added_by seat {:?}) is credited to Jules",
            item.id,
            item.added_by
        );
    }
}

// <wtl> project: orca | file: crates/engine/tests/pod.rs | author: watchthelight </wtl>
//! Two engines in one process: a host and a guest with simulated players and catalogs, joined
//! by a link in memory, on tokio's paused clock.
//!
//! Nothing here touches a real player, a real catalog or a real network. What these tests show
//! is "Passed simulation" and nothing more.

use std::{sync::Arc, time::Duration};

use orca_catalog::{Catalog, Resolver, SimCatalog};
use orca_engine::{
    CODE_LIFETIME, Command, GuestSetup, HostSetup, Lookup, MemoryNet, Over, Pod, PodView, Refusal,
    Stage,
};
use orca_players::{SimConfig, SimPlayer};
use orca_protocol::{
    AvailabilityState, Avatar, EndReason, ParticipantId, Permissions, Place, PlayState, Presence,
    ProviderKind, ProviderRef, RejectReason, Track,
    invite::{Code, Invitation},
};
use orca_sync::Tuning;
use orca_transport::{Conditions, Direction};
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

const GUEST_KEY: [u8; 32] = [0x47; 32];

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

    // Create a Pod. A link and a code are open without asking.
    let host = Pod::host(host_setup(&net, &host_player, Resolver::new(catalog()))).expect("host");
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
    guest.command(Command::Add { tracks: two, place: Place::End }).await.expect("tracks added");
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
        guest.command(Command::RemoveGuest { who: ParticipantId::Guest }).await,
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
    host.command(Command::Add { tracks: vec![wanted], place: Place::End }).await.expect("added");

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
            item.availability.get(ParticipantId::Guest).state == AvailabilityState::Unavailable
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
            item.availability.get(ParticipantId::Guest).state == AvailabilityState::Alternative
        })
    })
    .await;
    see(&mut guest_view, "the Pod playing", |view| playing(view, "Night drive")).await;
    sleep(Duration::from_secs(10)).await;
    assert!(host_player.is_sounding() && guest_player.is_sounding());
    assert!(apart(&host_player, &guest_player) < 150.0, "{}", apart(&host_player, &guest_player));
}

/// A tiny file that passes the picture rules: a WebP RIFF header and some payload.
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
        (ParticipantId::Host, base64(&host_image)),
        (ParticipantId::Guest, base64(&guest_image)),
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
    let want = vec![(ParticipantId::Host, base64(&host_image))];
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
    assert_eq!(pictures(&seen), vec![(ParticipantId::Guest, base64(&webp(5)))]);
    // The setter's own view shows it too.
    see(&mut guest.view(), "the own picture", |v| v.state.pictures.len() == 1).await;

    host.command(Command::SetPicture { image: Some(webp(6)) }).await.expect("set");
    let seen =
        see(&mut guest.view(), "the host picture at the guest", |v| v.state.pictures.len() == 2)
            .await;
    assert_eq!(seen.state.pictures[0].of, ParticipantId::Host);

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
/// What one guest adds plays on all three players; when one guest leaves, the other stays and
/// the free seat gets a new link (docs/decisions/0013-three-person-pods.md).
#[tokio::test(start_paused = true)]
async fn three_people_hold_one_queue_and_a_free_seat_opens_again() {
    let net = net();
    let tracks = catalog();
    let host_player = SimPlayer::new(SimConfig::default());
    let first_player = SimPlayer::new(SimConfig { seed: 2, ..SimConfig::default() });
    let second_player = SimPlayer::new(SimConfig {
        start_latency: Duration::from_millis(250),
        load_time: Duration::from_millis(700),
        seed: 3,
        ..SimConfig::default()
    });
    let (host, first) = open_pod(&net, &host_player, &first_player, Resolver::new(catalog())).await;
    let mut host_view = host.view();

    // A seat is free, so the host has a new link open.
    let invited = see(&mut host_view, "a link for the second seat", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
    })
    .await;
    let link = invited.state.invitation.and_then(|invitation| invitation.link).expect("a link");
    let mut setup = guest_setup(&net, &second_player, Resolver::new(catalog()));
    setup.name = "Ren".into();
    setup.dialer = Arc::new(net.dialer([0x52; 32]));
    let second =
        Pod::join(setup, Invitation::parse(&link).expect("the link reads")).expect("second guest");
    let mut second_view = second.view();
    let joined = see(&mut second_view, "the second guest in the Pod", |view| {
        view.state.stage == Stage::Open && view.state.guests.len() == 2
    })
    .await;
    assert_eq!(joined.state.you, ParticipantId::SecondGuest);
    let full =
        see(&mut host_view, "both guests at the host", |view| view.state.guests.len() == 2).await;
    let names: Vec<_> = full.state.guests.iter().map(|guest| guest.profile.name.as_str()).collect();
    assert_eq!(names, ["Sam", "Ren"]);
    let mut first_view = first.view();
    see(&mut first_view, "the first guest sees the second", |view| view.state.guests.len() == 2)
        .await;
    // Both seats are taken: no invitation is open.
    let closed = see(&mut host_view, "no invitation while full", |view| {
        view.state.invitation.as_ref().is_none_or(|invitation| invitation.link.is_none())
    })
    .await;
    assert_eq!(closed.state.guests.len(), 2);

    // The second guest adds a track. It plays on all three players, close together.
    let one = vec![track(&tracks, "blue-hour").await];
    second.command(Command::Add { tracks: one, place: Place::End }).await.expect("added");
    see(&mut host_view, "the host playing", |view| playing(view, "Blue hour")).await;
    see(&mut first_view, "the first guest playing", |view| playing(view, "Blue hour")).await;
    let shown =
        see(&mut second_view, "the second guest playing", |view| playing(view, "Blue hour")).await;
    let current = shown.state.queue.current.expect("a current item");
    assert_eq!(current.added_by, ParticipantId::SecondGuest);
    sleep(Duration::from_secs(10)).await;
    for (who, player) in [("first", &first_player), ("second", &second_player)] {
        let gap = apart(&host_player, player);
        assert!(gap < 60.0, "the {who} guest is {gap} ms from the host");
    }

    // The first guest leaves. The second stays, and the free seat gets a link again.
    first.command(Command::Leave).await.expect("the first guest leaves");
    let after = see(&mut host_view, "one guest left and a new link", |view| {
        view.state.guests.len() == 1
            && view.state.invitation.as_ref().is_some_and(|invitation| invitation.link.is_some())
    })
    .await;
    assert_eq!(after.state.guests[0].id, ParticipantId::SecondGuest);
    let alone = see(&mut second_view, "the second guest sees the first go", |view| {
        view.state.guests.len() == 1
    })
    .await;
    assert_eq!(alone.state.stage, Stage::Open);
    assert!(playing(&alone, "Blue hour"));

    // The host takes the second guest out too.
    host.command(Command::RemoveGuest { who: ParticipantId::SecondGuest }).await.expect("removed");
    see(&mut second_view, "the second guest out", |view| view.state.over.is_some()).await;
    see(&mut host_view, "the host alone", |view| view.state.guests.is_empty()).await;
}

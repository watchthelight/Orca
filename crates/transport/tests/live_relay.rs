// <wtl> project: orca | file: crates/transport/tests/live_relay.rs | author: watchthelight </wtl>
//! Live checks through the public relays and the public lookup service. They need outbound internet
//! and are ignored by default: `cargo test -p orca-transport -- --ignored --nocapture`.
//!
//! Host and guest run in this one process, so the path may come out local or direct. The test
//! prints what it measured; nothing is asserted about the numbers except that they exist.

use std::time::{Duration, Instant};

use orca_protocol::{
    Avatar, GuestMessage, Hello, ProviderKind,
    frame::{self, MAX_FRAME_GUEST},
    invite::Invitation,
    message::{Admit, Profile},
};
use orca_transport::{Admission, Config, GuestEndpoint, PodListener, Relays};
use tokio::time::timeout;

/// Exercise the invitation a guest receives without a typed code or a direct local route.
/// ORCA_TEST_RELAY can select one public relay by its hostname for a regional check.
#[tokio::test]
#[ignore = "needs outbound internet: public relay"]
async fn invitation_link_over_relay_only() {
    let relays = match std::env::var("ORCA_TEST_RELAY") {
        Ok(name) => {
            let url = iroh::defaults::prod::default_relay_map()
                .urls::<Vec<iroh::RelayUrl>>()
                .into_iter()
                .find(|url| url.host_str().is_some_and(|s| s.trim_end_matches('.') == name))
                .expect("expected a public relay hostname");
            Relays::List(vec![url.to_string()])
        }
        Err(_) => Relays::Public,
    };
    let config = Config { relays, relay_only: true };
    let listener = PodListener::bind(&config).await.expect("bind listener");
    assert!(listener.ready(Duration::from_secs(20)).await, "host relay unavailable");
    let link = listener.open_link().expect("create invitation");
    let invitation = Invitation::parse(&link).expect("parse invitation");
    let guest = GuestEndpoint::bind(&config).await.expect("bind guest");
    let dialed = guest.dial(&invitation).await.expect("connect by link");
    check_link(&listener, &dialed, Admission::Link).await;
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
#[ignore = "needs outbound internet: public relays"]
async fn a_new_host_can_issue_a_reachable_link_within_the_app_wait() {
    let start = Instant::now();
    let listener = PodListener::bind(&Config::default()).await.expect("bind listener");
    assert!(listener.ready(orca_transport::HOST_RELAY_WAIT).await, "host relay unavailable");
    println!("host online after {:?}", start.elapsed());
    let link = listener.open_link().expect("create invitation");
    let invitation = Invitation::parse(&link).expect("parse invitation");
    let guest = GuestEndpoint::bind(&Config { relay_only: true, ..Config::default() })
        .await
        .expect("bind guest");
    let dialed = guest.dial(&invitation).await.expect("connect by link");
    check_link(&listener, &dialed, Admission::Link).await;
    listener.close().await;
    guest.close().await;
}

/// A link can outlive the route it named. The host listens on a working
/// public relay and the invitation names a different, trusted one.
#[tokio::test]
#[ignore = "needs outbound internet: public relays"]
async fn an_old_relay_hint_does_not_strand_an_invitation() {
    let config = Config { relay_only: true, ..Config::default() };
    let listener = PodListener::bind(&config).await.expect("host");
    assert!(listener.ready(orca_transport::HOST_RELAY_WAIT).await);
    let link = listener.open_link().expect("link");
    let Invitation::Ticket(mut ticket) = Invitation::parse(&link).expect("parse") else {
        panic!("expected a ticket");
    };
    let home =
        ticket.relay.as_deref().expect("online relay").parse::<iroh::RelayUrl>().expect("url");
    let other = iroh::defaults::prod::default_relay_map()
        .urls::<Vec<iroh::RelayUrl>>()
        .into_iter()
        .find(|url| url != &home)
        .expect("second relay");
    ticket.relay = Some(other.to_string());
    let guest = GuestEndpoint::bind(&config).await.expect("guest");
    let dialed = guest.dial(&Invitation::Ticket(ticket)).await.expect("fallback");
    let host = check_link(&listener, &dialed, Admission::Link).await;
    assert_eq!(host.remote_key(), guest.key());
    assert_eq!(dialed.link.remote_key(), listener.key());
    assert_eq!(dialed.link.path().kind, orca_transport::PathKind::Relayed);
    assert!(!dialed.relay_ignored);
    listener.close().await;
    guest.close().await;
}

async fn check_link(
    listener: &PodListener,
    dialed: &orca_transport::Dialed,
    expected: Admission,
) -> orca_transport::Link {
    let hello = Hello {
        minor: 0,
        app: "transport-live-test".into(),
        profile: Profile {
            name: "Guest".into(),
            avatar: Avatar { hue: 10 },
            provider: ProviderKind::Simulated,
            caps: Vec::new(),
            orca_id: None,
        },
        admit: Admit::Invitation { proof: dialed.proof.expect("proof") },
    };
    dialed
        .link
        .send(frame::encode(&GuestMessage::Hello(hello), MAX_FRAME_GUEST).expect("hello"))
        .await
        .expect("send hello");
    let mut incoming = timeout(Duration::from_secs(20), listener.accept())
        .await
        .expect("in time")
        .expect("incoming");
    assert_eq!(incoming.check_admission(), expected);
    assert_eq!(incoming.match_number(), dialed.match_number);
    incoming.accept()
}

#[tokio::test]
#[ignore = "needs outbound internet: public relays and the lookup service"]
async fn code_to_doorbell_to_ticket_to_admitted_link_over_the_public_relay() {
    let config = Config::default();
    let started = Instant::now();

    let listener = PodListener::bind(&config).await.expect("bind listener");
    let online = listener.ready(Duration::from_secs(30)).await;
    println!("host online: {online} after {:?}", started.elapsed());
    assert!(online, "the host reached its home relay");

    let code_started = Instant::now();
    let code = listener.open_code(Duration::from_secs(120)).await.expect("open code");
    println!("code opened (doorbell online) in {:?}", code_started.elapsed());

    let guest = GuestEndpoint::bind(&config)
        .await
        .expect("bind guest")
        .with_doorbell_patience(Duration::from_secs(40));
    let dial_started = Instant::now();
    let dialed = timeout(Duration::from_secs(60), guest.dial(&Invitation::Code(code)))
        .await
        .expect("dial in time")
        .expect("dial");
    let to_connected = dial_started.elapsed();
    println!("typed code to connected link: {to_connected:?}");

    let host = check_link(&listener, &dialed, Admission::Code).await;

    // Round trips of a small frame, now and a little later when a direct path may have formed.
    let resync = frame::encode(&GuestMessage::Resync, MAX_FRAME_GUEST).expect("resync");
    let reply = frame::encode(
        &orca_protocol::HostMessage::Refused(orca_protocol::Refused {
            reason: orca_protocol::RefuseReason::Busy,
        }),
        frame::MAX_FRAME_HOST,
    )
    .expect("reply");
    for round in 0..2 {
        let t = Instant::now();
        dialed.link.send(resync.clone()).await.expect("send");
        let got =
            timeout(Duration::from_secs(10), host.recv()).await.expect("in time").expect("frame");
        host.send(reply.clone()).await.expect("reply");
        timeout(Duration::from_secs(10), dialed.link.recv())
            .await
            .expect("in time")
            .expect("reply frame");
        drop(got);
        println!("frame round trip, round {round}: {:?}", t.elapsed());
        println!("guest path: {:?}  host path: {:?}", dialed.link.path(), host.path());
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    println!("relays ignored on guest: {}", guest.relays_ignored());

    listener.close().await;
    guest.close().await;
}

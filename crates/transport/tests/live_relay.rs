// <wtl> project: orca | file: crates/transport/tests/live_relay.rs | author: watchthelight </wtl>
//! One test through the public relays and the public lookup service. It needs outbound internet
//! and is ignored by default: `cargo test -p orca-transport -- --ignored --nocapture`.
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
use orca_transport::{Admission, Config, GuestEndpoint, PodListener};
use tokio::time::timeout;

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

    let proof = dialed.proof.expect("proof");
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
        admit: Admit::Invitation { proof },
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
    assert_eq!(incoming.check_admission(), Admission::Code);
    assert_eq!(incoming.match_number(), dialed.match_number);
    let host = incoming.accept();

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

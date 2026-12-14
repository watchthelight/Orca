// <wtl> project: orca | file: crates/transport/tests/iroh_loopback.rs | author: watchthelight </wtl>
//! The real iroh link on this machine: relays disabled, addresses handed over directly. These
//! tests cover everything except the public relays and the lookup service; the ignored test in
//! `live_relay.rs` covers those.

use std::time::Duration;

use orca_protocol::{
    Avatar, GuestMessage, Hello, HostMessage, Proof, ProviderKind, RefuseReason, Refused,
    clock::Ping,
    close,
    frame::{self, MAX_FRAME_GUEST},
    invite::{Code, Invitation},
    message::{Admit, Profile},
};
use orca_transport::{
    Admission, Closed, Config, Dialed, GuestEndpoint, Incoming, Link, LinkError, Notice, PathKind,
    PodListener, Relays, TransportError,
};
use tokio::{sync::mpsc::UnboundedReceiver, time::timeout};

const WAIT: Duration = Duration::from_secs(20);

fn offline() -> Config {
    Config { relays: Relays::Disabled, relay_only: false }
}

fn hello(admit: Admit) -> Hello {
    Hello {
        minor: 0,
        app: "transport-test".into(),
        profile: Profile {
            name: "Guest".into(),
            avatar: Avatar { hue: 200 },
            provider: ProviderKind::Simulated,
            caps: Vec::new(),
            orca_id: None,
        },
        admit,
    }
}

async fn send_hello(link: &Link, admit: Admit) {
    let bytes = frame::encode(&GuestMessage::Hello(hello(admit)), MAX_FRAME_GUEST).expect("hello");
    link.send(bytes).await.expect("send hello");
}

async fn listener_and_guest() -> (PodListener, GuestEndpoint) {
    let listener = PodListener::bind(&offline()).await.expect("bind listener");
    let guest = GuestEndpoint::bind(&offline()).await.expect("bind guest");
    guest.add_addresses(listener.key(), listener.direct_addrs());
    (listener, guest)
}

fn invitation(link: &str) -> Invitation {
    Invitation::parse(link).expect("a link the listener made")
}

/// Dials with the link, sends a hello that carries the proof, and takes the incoming connection.
async fn join_by_link(listener: &PodListener, guest: &GuestEndpoint) -> (Incoming, Dialed) {
    let link = listener.open_link().expect("open link");
    join_with(listener, guest, &invitation(&link)).await
}

async fn join_with(
    listener: &PodListener,
    guest: &GuestEndpoint,
    invitation: &Invitation,
) -> (Incoming, Dialed) {
    let dialed = timeout(WAIT, guest.dial(invitation)).await.expect("in time").expect("dial");
    let proof = dialed.proof.expect("a first dial has a proof");
    send_hello(&dialed.link, Admit::Invitation { proof }).await;
    let incoming = timeout(WAIT, listener.accept()).await.expect("in time").expect("an incoming");
    (incoming, dialed)
}

async fn notice_within(notices: &mut UnboundedReceiver<Notice>, wait: Duration) -> Option<Notice> {
    timeout(wait, notices.recv()).await.ok().flatten()
}

async fn closed_of(link: &Link) -> Closed {
    timeout(WAIT, link.closed()).await.expect("the link ends in time")
}

#[tokio::test]
async fn a_guest_with_the_link_is_admitted_and_frames_and_datagrams_cross() {
    let (listener, guest) = listener_and_guest().await;
    let (mut incoming, dialed) = join_by_link(&listener, &guest).await;

    assert_eq!(incoming.hello().app, "transport-test");
    assert_eq!(incoming.check_admission(), Admission::Link);
    assert_eq!(incoming.check_admission(), Admission::Link, "asking again gives the same answer");
    assert_eq!(incoming.match_number(), dialed.match_number, "both screens show one number");
    assert!(incoming.match_number() < 10_000);
    assert!(!dialed.relay_ignored);
    assert_eq!(dialed.host.key, listener.key());
    assert_eq!(dialed.link.remote_key(), listener.key(), "the guest's link points at the host");

    let host = incoming.accept();
    // Guest to host.
    dialed
        .link
        .send(frame::encode(&GuestMessage::Resync, MAX_FRAME_GUEST).expect("resync"))
        .await
        .expect("send");
    let got = timeout(WAIT, host.recv()).await.expect("in time").expect("a frame");
    assert_eq!(frame::decode::<GuestMessage>(&got).expect("decode"), GuestMessage::Resync);
    // Host to guest.
    let refused = HostMessage::Refused(Refused { reason: RefuseReason::Busy });
    host.send(frame::encode(&refused, frame::MAX_FRAME_HOST).expect("encode")).await.expect("send");
    let got = timeout(WAIT, dialed.link.recv()).await.expect("in time").expect("a frame");
    assert_eq!(frame::decode::<HostMessage>(&got).expect("decode"), refused);

    // Datagrams: loopback does not drop them, but a datagram is allowed to be lost, so send a few.
    let ping = Ping { seq: 1, t0: 42 }.encode();
    let mut arrived = None;
    for _ in 0..20 {
        dialed.link.send_datagram(&ping).expect("send datagram");
        if let Ok(Ok(bytes)) = timeout(Duration::from_millis(200), host.recv_datagram()).await {
            arrived = Some(bytes);
            break;
        }
    }
    assert_eq!(arrived.as_deref(), Some(&ping[..]));

    let path = host.path();
    assert_eq!(path.kind, PathKind::Local, "loopback is a local path");
    println!("loopback path: {path:?}");

    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn close_codes_reach_the_other_side() {
    for code in [close::NORMAL, close::VIOLATION, close::REFUSED, close::ENDED] {
        let (listener, guest) = listener_and_guest().await;
        let (incoming, dialed) = join_by_link(&listener, &guest).await;
        let host = incoming.accept();
        host.close(code);
        assert_eq!(closed_of(&dialed.link).await, Closed::Peer(code), "host closed with {code}");
        assert_eq!(closed_of(&host).await, Closed::Local(code));

        let (incoming, dialed) = join_by_link(&listener, &guest).await;
        let host = incoming.accept();
        dialed.link.close(code);
        assert_eq!(closed_of(&host).await, Closed::Peer(code), "guest closed with {code}");
        listener.close().await;
        guest.close().await;
    }
}

#[tokio::test]
async fn a_refusal_is_sent_and_closes_with_code_2() {
    let (listener, guest) = listener_and_guest().await;
    let (incoming, dialed) = join_by_link(&listener, &guest).await;
    incoming.refuse(RefuseReason::Full).await;
    let got = timeout(WAIT, dialed.link.recv()).await.expect("in time").expect("the refusal");
    assert_eq!(
        frame::decode::<HostMessage>(&got).expect("decode"),
        HostMessage::Refused(Refused { reason: RefuseReason::Full })
    );
    assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::REFUSED));
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn an_incoming_that_is_dropped_closes_with_code_2() {
    let (listener, guest) = listener_and_guest().await;
    let (incoming, dialed) = join_by_link(&listener, &guest).await;
    drop(incoming);
    assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::REFUSED));
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_first_frame_that_is_not_a_hello_is_a_violation() {
    let (listener, guest) = listener_and_guest().await;
    let link = listener.open_link().expect("open link");
    let dialed = guest.dial(&invitation(&link)).await.expect("dial");
    dialed
        .link
        .send(frame::encode(&GuestMessage::Resync, MAX_FRAME_GUEST).expect("resync"))
        .await
        .expect("send");
    assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::VIOLATION));
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_first_frame_over_4_kib_is_a_violation() {
    let (listener, guest) = listener_and_guest().await;
    let link = listener.open_link().expect("open link");
    let dialed = guest.dial(&invitation(&link)).await.expect("dial");
    let payload = format!("{{\"t\":\"hello\",\"pad\":\"{}\"}}", "x".repeat(5000));
    let mut bytes = u32::try_from(payload.len()).expect("fits").to_be_bytes().to_vec();
    bytes.extend_from_slice(payload.as_bytes());
    dialed.link.send(bytes).await.expect("send");
    assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::VIOLATION));
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn no_hello_in_five_seconds_closes_the_connection() {
    let (listener, guest) = listener_and_guest().await;
    let link = listener.open_link().expect("open link");
    let dialed = guest.dial(&invitation(&link)).await.expect("dial");
    let started = std::time::Instant::now();
    assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::VIOLATION));
    let took = started.elapsed();
    assert!(took >= Duration::from_secs(4) && took < Duration::from_secs(8), "took {took:?}");
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_wrong_proof_is_counted_and_the_fifth_revokes_every_invitation() {
    let (listener, guest) = listener_and_guest().await;
    let mut notices = listener.notices();
    let link = listener.open_link().expect("open link");
    let good = invitation(&link);
    for attempt in 1..=5 {
        let dialed = guest.dial(&good).await.expect("dial");
        send_hello(&dialed.link, Admit::Invitation { proof: Proof([9; 32]) }).await;
        let mut incoming =
            timeout(WAIT, listener.accept()).await.expect("in time").expect("incoming");
        assert_eq!(incoming.check_admission(), Admission::Invalid, "attempt {attempt}");
        drop(incoming);
        assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::REFUSED));
        if attempt < 5 {
            assert_eq!(notice_within(&mut notices, Duration::from_millis(100)).await, None);
        }
    }
    assert_eq!(notice_within(&mut notices, WAIT).await, Some(Notice::InvitationsRevoked));

    // The link that was right a minute ago is dead now.
    let dialed = guest.dial(&good).await.expect("dial");
    let proof = dialed.proof.expect("proof");
    send_hello(&dialed.link, Admit::Invitation { proof }).await;
    let mut incoming = timeout(WAIT, listener.accept()).await.expect("in time").expect("incoming");
    assert_eq!(incoming.check_admission(), Admission::Invalid);
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_second_link_replaces_the_first() {
    let (listener, guest) = listener_and_guest().await;
    let first = listener.open_link().expect("first");
    let second = listener.open_link().expect("second");
    assert_ne!(first, second);
    let (mut incoming, _dialed) = join_with(&listener, &guest, &invitation(&first)).await;
    assert_eq!(incoming.check_admission(), Admission::Invalid);
    drop(incoming);
    let (mut incoming, _dialed) = join_with(&listener, &guest, &invitation(&second)).await;
    assert_eq!(incoming.check_admission(), Admission::Link);
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_code_leads_through_the_doorbell_to_an_admitted_link() {
    let (listener, guest) = listener_and_guest().await;
    let code = listener.open_code(Duration::from_secs(120)).await.expect("open code");
    let (bell_key, bell_addrs) = listener.doorbell_addrs().expect("a doorbell is open");
    guest.add_addresses(bell_key, bell_addrs);
    // The guest looks for the doorbell of three days. Only today's exists here.
    let started = std::time::Instant::now();
    let (mut incoming, dialed) = join_with(&listener, &guest, &Invitation::Code(code)).await;
    println!("code to link, loopback: {:?}", started.elapsed());
    assert_eq!(incoming.check_admission(), Admission::Code);
    assert_eq!(incoming.match_number(), dialed.match_number);
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_newer_code_stops_the_older_one_at_once() {
    let (listener, guest) = listener_and_guest().await;
    let guest = guest.with_doorbell_patience(Duration::from_secs(3));
    let old = listener.open_code(Duration::from_secs(120)).await.expect("old");
    let (old_key, old_addrs) = listener.doorbell_addrs().expect("doorbell");
    let new = listener.open_code(Duration::from_secs(120)).await.expect("new");
    assert_ne!(old.as_str(), new.as_str());
    guest.add_addresses(old_key, old_addrs);
    let outcome = guest.dial(&Invitation::Code(old)).await;
    assert!(outcome.is_err(), "the old doorbell is gone: {outcome:?}");
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_code_expires_and_the_host_hears_of_it() {
    let (listener, guest) = listener_and_guest().await;
    let guest = guest.with_doorbell_patience(Duration::from_secs(2));
    let mut notices = listener.notices();
    let code = listener.open_code(Duration::from_millis(600)).await.expect("code");
    let (key, addrs) = listener.doorbell_addrs().expect("doorbell");
    guest.add_addresses(key, addrs);
    assert_eq!(notice_within(&mut notices, WAIT).await, Some(Notice::CodeExpired));
    assert!(guest.dial(&Invitation::Code(code)).await.is_err());
    assert!(listener.doorbell_addrs().is_none());
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn three_wrong_proofs_at_the_doorbell_burn_the_code() {
    use orca_protocol::{ALPN_DOORBELL, invite::DOORBELL_PROOF_LEN};
    let (listener, _guest) = listener_and_guest().await;
    let mut notices = listener.notices();
    let _code = listener.open_code(Duration::from_secs(120)).await.expect("code");
    let (bell_key, bell_addrs) = listener.doorbell_addrs().expect("doorbell");

    let stranger = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .relay_mode(iroh::RelayMode::Disabled)
        .bind()
        .await
        .expect("stranger endpoint");
    let id = iroh::EndpointId::from_bytes(&bell_key).expect("key");
    let mut addr = iroh::EndpointAddr::new(id);
    for socket in bell_addrs {
        addr = addr.with_ip_addr(socket);
    }
    for attempt in 1..=3 {
        let conn = timeout(WAIT, stranger.connect(addr.clone(), ALPN_DOORBELL))
            .await
            .expect("in time")
            .expect("connect to the doorbell");
        let (mut send, mut recv) = conn.open_bi().await.expect("stream");
        send.write_all(&[7u8; DOORBELL_PROOF_LEN]).await.expect("proof");
        send.finish().expect("finish");
        let answer = timeout(WAIT, recv.read_to_end(1024)).await.expect("in time");
        assert!(
            answer.is_err() || answer.is_ok_and(|bytes| bytes.is_empty()),
            "attempt {attempt}: no ticket"
        );
    }
    assert_eq!(notice_within(&mut notices, WAIT).await, Some(Notice::CodeBurned));
    assert!(listener.doorbell_addrs().is_none(), "the doorbell is closed");
    stranger.close().await;
    listener.close().await;
}

#[tokio::test]
async fn only_four_unadmitted_connections_at_once() {
    let (listener, guest) = listener_and_guest().await;
    let link = listener.open_link().expect("open link");
    let invitation = invitation(&link);
    let mut held = Vec::new();
    for _ in 0..4 {
        held.push(guest.dial(&invitation).await.expect("dial"));
    }
    let fifth = guest.dial(&invitation).await;
    assert!(fifth.is_err(), "a fifth unadmitted connection is turned away");
    // After five seconds without a hello the four are closed and there is room again.
    for dialed in &held {
        assert_eq!(closed_of(&dialed.link).await, Closed::Peer(close::VIOLATION));
    }
    let again = guest.dial(&invitation).await;
    assert!(again.is_ok(), "room again: {:?}", again.err());
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn ten_new_connections_in_ten_seconds_and_the_host_is_told() {
    let (listener, guest) = listener_and_guest().await;
    let mut notices = listener.notices();
    let link = listener.open_link().expect("open link");
    let invitation = invitation(&link);
    for _ in 0..10 {
        let dialed = guest.dial(&invitation).await.expect("dial");
        dialed.link.close(close::NORMAL);
        assert_eq!(closed_of(&dialed.link).await, Closed::Local(close::NORMAL));
        // Let the listener see the connection end before the next one, so the limit tested is
        // the window and not the number at once.
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(guest.dial(&invitation).await.is_err(), "the eleventh is turned away");
    assert_eq!(notice_within(&mut notices, WAIT).await, Some(Notice::TooManyConnections));
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn admitted_keys_may_come_back_and_strangers_are_closed_once_the_pod_is_full() {
    let (listener, guest) = listener_and_guest().await;
    let link = listener.open_link().expect("open link");
    let (mut incoming, dialed) = join_with(&listener, &guest, &invitation(&link)).await;
    assert_eq!(incoming.check_admission(), Admission::Link);
    let key = incoming.remote_key();
    let host = incoming.accept();
    listener.admitted(key);

    // One guest seat is still free: the host can invite somebody else.
    assert!(listener.open_link().is_ok());
    // With every seat taken (six more keys stand for guests 2 to 7), nothing new opens.
    let others: Vec<[u8; 32]> = (2..8u8).map(|seat| [seat; 32]).collect();
    for key in &others {
        listener.admitted(*key);
    }
    let second = others[0];
    assert!(matches!(listener.open_link(), Err(TransportError::SeatTaken)));
    assert!(matches!(
        listener.open_code(Duration::from_secs(60)).await,
        Err(TransportError::SeatTaken)
    ));

    // A stranger with a perfectly good old ticket is closed at once.
    let stranger = GuestEndpoint::bind(&offline()).await.expect("stranger");
    stranger.add_addresses(listener.key(), listener.direct_addrs());
    let result = stranger.dial(&invitation(&link)).await;
    if let Ok(strange) = result {
        assert_eq!(closed_of(&strange.link).await, Closed::Peer(close::REFUSED));
    }

    // The admitted guest loses the connection and returns with its own key. No proof is needed.
    drop(host);
    drop(dialed);
    let again = timeout(
        WAIT,
        guest.redial(&orca_transport::HostAddress { key: listener.key(), relay: None }),
    )
    .await
    .expect("in time")
    .expect("redial");
    assert!(again.proof.is_none());
    send_hello(&again.link, Admit::Seat).await;
    let back = timeout(WAIT, listener.accept()).await.expect("in time").expect("incoming again");
    assert_eq!(back.remote_key(), key);
    let host = back.accept();
    again
        .link
        .send(frame::encode(&GuestMessage::Resync, MAX_FRAME_GUEST).expect("resync"))
        .await
        .expect("send");
    assert!(timeout(WAIT, host.recv()).await.expect("in time").is_ok());

    // Releasing a seat lets invitations be made again.
    listener.release_seat(second);
    assert!(listener.open_link().is_ok());
    stranger.close().await;
    listener.close().await;
    guest.close().await;
}

#[tokio::test]
async fn a_relay_that_is_not_on_the_list_is_ignored_and_said_so() {
    let (listener, _) = listener_and_guest().await;
    let config = Config {
        relays: Relays::List(vec!["https://relay.example.test".into()]),
        relay_only: false,
    };
    let guest = GuestEndpoint::bind(&config).await.expect("guest");
    guest.add_addresses(listener.key(), listener.direct_addrs());
    let link = listener.open_link().expect("open link");
    let Invitation::Ticket(mut ticket) = invitation(&link) else { panic!("a link holds a ticket") };
    ticket.relay = Some("https://evil.example.test".into());
    let dialed = timeout(WAIT, guest.dial(&Invitation::Ticket(ticket)))
        .await
        .expect("in time")
        .expect("dial");
    assert!(dialed.relay_ignored);
    assert_eq!(dialed.host.relay, None);
    assert_eq!(guest.relays_ignored(), 1);
    listener.close().await;
    guest.close().await;
}

#[test]
fn no_error_or_debug_output_carries_a_secret() {
    let code = Code::random().expect("code");
    let text = format!("{:?} {:?}", Invitation::Code(code), LinkError::Closed(Closed::Lost));
    assert!(!text.contains(code.as_str()));
}

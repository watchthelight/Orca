// <wtl> project: orca | file: crates/transport/tests/memory.rs | author: watchthelight </wtl>
//! The memory link, on a paused clock. Nothing here sleeps for real.

use std::time::Duration;

use orca_protocol::{close, frame::MAX_FRAME_GUEST};
use orca_transport::{
    Closed, Conditions, Direction, IDLE_TIMEOUT, Link, LinkError, PathKind, memory_pair,
};
use tokio::time::{Instant, advance, timeout};

/// A whole frame around a payload: the length prefix, then the bytes.
fn framed(payload: &[u8]) -> Vec<u8> {
    let len = u32::try_from(payload.len()).expect("a test payload fits");
    let mut out = len.to_be_bytes().to_vec();
    out.extend_from_slice(payload);
    out
}

fn frame_of(n: u32) -> Vec<u8> {
    framed(&n.to_be_bytes())
}

fn number_of(payload: &[u8]) -> u32 {
    u32::from_be_bytes(payload.try_into().expect("a payload of this test is four bytes"))
}

async fn next(link: &Link) -> u32 {
    number_of(&link.recv().await.expect("a frame arrives"))
}

#[tokio::test(start_paused = true)]
async fn frames_arrive_in_order_after_the_delay() {
    let (host, guest, _control) = memory_pair(Conditions::symmetric(Duration::from_millis(40)));
    let start = Instant::now();
    for n in 0..20 {
        guest.send(frame_of(n)).await.expect("send");
    }
    for n in 0..20 {
        assert_eq!(next(&host).await, n);
    }
    assert_eq!(start.elapsed(), Duration::from_millis(40), "paused time moves by the delay only");

    host.send(frame_of(7)).await.expect("send");
    let before = Instant::now();
    assert_eq!(next(&guest).await, 7);
    assert_eq!(before.elapsed(), Duration::from_millis(40));
}

#[tokio::test(start_paused = true)]
async fn each_direction_has_its_own_delay() {
    let conditions = Conditions {
        host_to_guest: Direction::with_delay(Duration::from_millis(10)),
        guest_to_host: Direction::with_delay(Duration::from_millis(90)),
        ..Conditions::default()
    };
    let (host, guest, _control) = memory_pair(conditions);
    let t = Instant::now();
    host.send(frame_of(1)).await.expect("send");
    next(&guest).await;
    assert_eq!(t.elapsed(), Duration::from_millis(10));
    let t = Instant::now();
    guest.send(frame_of(2)).await.expect("send");
    next(&host).await;
    assert_eq!(t.elapsed(), Duration::from_millis(90));
}

#[tokio::test(start_paused = true)]
async fn jitter_never_reorders_frames() {
    let direction = Direction {
        delay: Duration::from_millis(20),
        jitter: Duration::from_millis(80),
        ..Direction::default()
    };
    let (host, guest, _control) = memory_pair(Conditions {
        host_to_guest: direction,
        guest_to_host: direction,
        seed: 9,
        ..Conditions::default()
    });
    for n in 0..200 {
        guest.send(frame_of(n)).await.expect("send");
    }
    for n in 0..200 {
        assert_eq!(next(&host).await, n);
    }
}

#[tokio::test(start_paused = true)]
async fn datagrams_are_lost_at_about_the_chosen_rate_and_the_same_way_for_a_seed() {
    async fn run(seed: u64) -> Vec<u32> {
        let direction = Direction { loss: 0.3, ..Direction::with_delay(Duration::from_millis(5)) };
        let (host, guest, _control) = memory_pair(Conditions {
            host_to_guest: direction,
            guest_to_host: direction,
            seed,
            ..Conditions::default()
        });
        for n in 0..1000u32 {
            guest.send_datagram(&n.to_be_bytes()).expect("datagram");
        }
        advance(Duration::from_millis(10)).await;
        let mut seen = Vec::new();
        while let Ok(bytes) = timeout(Duration::from_millis(1), host.recv_datagram()).await {
            let bytes = bytes.expect("datagram");
            seen.push(u32::from_be_bytes(bytes.try_into().expect("four bytes")));
        }
        seen
    }
    let first = run(5).await;
    let again = run(5).await;
    let other = run(6).await;
    assert_eq!(first, again, "same seed, same losses");
    assert_ne!(first, other, "another seed loses other datagrams");
    let received = first.len();
    assert!((620..=780).contains(&received), "about 70 percent arrive, got {received}");
}

#[tokio::test(start_paused = true)]
async fn datagrams_can_overtake_each_other_and_none_are_invented() {
    let direction = Direction {
        reorder: 0.3,
        reorder_extra: Duration::from_millis(50),
        ..Direction::with_delay(Duration::from_millis(5))
    };
    let (host, guest, _control) = memory_pair(Conditions {
        host_to_guest: direction,
        guest_to_host: direction,
        seed: 3,
        ..Conditions::default()
    });
    for n in 0..200u32 {
        guest.send_datagram(&n.to_be_bytes()).expect("datagram");
        advance(Duration::from_millis(1)).await;
    }
    advance(Duration::from_millis(100)).await;
    let mut seen = Vec::new();
    while let Ok(bytes) = timeout(Duration::from_millis(1), host.recv_datagram()).await {
        seen.push(u32::from_be_bytes(bytes.expect("datagram").try_into().expect("four bytes")));
    }
    assert_eq!(seen.len(), 200, "reordering loses nothing");
    assert!(seen.windows(2).any(|pair| pair[1] < pair[0]), "some datagram arrived late");
    let mut sorted = seen.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (0..200).collect::<Vec<_>>());
}

#[tokio::test(start_paused = true)]
async fn conditions_can_change_while_the_link_runs() {
    let (host, guest, control) = memory_pair(Conditions::symmetric(Duration::from_millis(10)));
    guest.send(frame_of(1)).await.expect("send");
    assert_eq!(next(&host).await, 1);
    control.set_conditions(Conditions::symmetric(Duration::from_millis(300)));
    let t = Instant::now();
    guest.send(frame_of(2)).await.expect("send");
    assert_eq!(next(&host).await, 2);
    assert_eq!(t.elapsed(), Duration::from_millis(300));
}

#[tokio::test(start_paused = true)]
async fn an_outage_holds_frames_and_a_short_one_loses_nothing() {
    let (host, guest, control) = memory_pair(Conditions::symmetric(Duration::from_millis(10)));
    control.start_outage();
    guest.send(frame_of(1)).await.expect("send");
    assert!(
        timeout(Duration::from_secs(5), host.recv()).await.is_err(),
        "nothing arrives during an outage"
    );
    control.end_outage();
    assert_eq!(next(&host).await, 1, "the frame that waited arrives");
    assert!(!control.is_lost());
}

#[tokio::test(start_paused = true)]
async fn a_long_outage_loses_the_link_on_both_ends() {
    let (host, guest, control) = memory_pair(Conditions::symmetric(Duration::from_millis(10)));
    let start = Instant::now();
    control.start_outage();
    guest.send(frame_of(1)).await.expect("send");
    assert_eq!(host.closed().await, Closed::Lost);
    assert_eq!(guest.closed().await, Closed::Lost);
    assert_eq!(start.elapsed(), IDLE_TIMEOUT, "lost after the idle timeout, not before");
    assert!(control.is_lost());
    assert!(matches!(host.recv().await, Err(LinkError::Closed(Closed::Lost))));
    assert!(matches!(guest.send(frame_of(2)).await, Err(LinkError::Closed(Closed::Lost))));
}

#[tokio::test(start_paused = true)]
async fn a_close_carries_its_code_to_the_other_end_behind_the_frames() {
    let (host, guest, _control) = memory_pair(Conditions::symmetric(Duration::from_millis(25)));
    guest.send(frame_of(1)).await.expect("send");
    guest.send(frame_of(2)).await.expect("send");
    guest.close(close::ENDED);
    assert_eq!(next(&host).await, 1);
    assert_eq!(next(&host).await, 2);
    assert!(
        matches!(host.recv().await, Err(LinkError::Closed(Closed::Peer(c))) if c == close::ENDED)
    );
    assert_eq!(host.closed().await, Closed::Peer(close::ENDED));
    assert_eq!(guest.closed().await, Closed::Local(close::ENDED));
}

#[tokio::test(start_paused = true)]
async fn each_close_code_is_seen_as_sent() {
    for code in [close::NORMAL, close::VIOLATION, close::REFUSED, close::ENDED] {
        let (host, guest, _control) = memory_pair(Conditions::default());
        host.close(code);
        assert_eq!(guest.closed().await, Closed::Peer(code));
        assert_eq!(host.closed().await, Closed::Local(code));
    }
}

#[tokio::test(start_paused = true)]
async fn dropping_every_handle_of_an_end_closes_it_normally() {
    let (host, guest, _control) = memory_pair(Conditions::default());
    drop(host);
    assert_eq!(guest.closed().await, Closed::Peer(close::NORMAL));
}

#[tokio::test(start_paused = true)]
async fn the_role_limits_apply_to_what_is_sent() {
    let (host, guest, _control) = memory_pair(Conditions::default());
    let big = framed(&vec![b'x'; MAX_FRAME_GUEST + 10]);
    assert!(matches!(guest.send(big.clone()).await, Err(LinkError::BadFrame(_))));
    host.send(big).await.expect("the host may send frames this big");
    assert!(matches!(guest.send(vec![1, 2, 3]).await, Err(LinkError::BadFrame(_))));
}

#[tokio::test(start_paused = true)]
async fn the_path_report_follows_the_conditions() {
    let conditions = Conditions {
        host_to_guest: Direction::with_delay(Duration::from_millis(20)),
        guest_to_host: Direction::with_delay(Duration::from_millis(30)),
        kind: PathKind::Relayed,
        ..Conditions::default()
    };
    let (host, guest, control) = memory_pair(conditions);
    for link in [&host, &guest] {
        let report = link.path();
        assert_eq!(report.kind, PathKind::Relayed);
        assert_eq!(report.rtt, Some(Duration::from_millis(50)));
    }
    control.start_outage();
    advance(IDLE_TIMEOUT + Duration::from_secs(1)).await;
    assert_eq!(host.path().kind, PathKind::Unavailable);
}

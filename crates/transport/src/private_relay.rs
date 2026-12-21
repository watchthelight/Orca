// <wtl> project: orca | file: crates/transport/src/private_relay.rs | author: watchthelight </wtl>
//! Local WSS tests driven by services/relay/check.py. No external DNS publisher.
use std::{
    env, fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use orca_protocol::{
    Avatar, GuestMessage, Hello, ProviderKind, close,
    frame::{self, MAX_FRAME_GUEST},
    invite::Invitation,
    message::{Admit, Profile},
};
use tokio::time::{sleep, timeout};

use crate::{
    Admission, Config, Dialed, GuestEndpoint, Link, PathKind, PodListener, Relays,
    config::RelayAllow,
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn start(relay_only: bool) -> (Vec<Server>, Config) {
    let folder =
        PathBuf::from(env::var_os("ORCA_TEST_RELAY_DIR").expect("run services/relay/check.py"));
    let mut servers = Vec::new();
    let mut urls = Vec::new();
    for item in env::var("ORCA_TEST_RELAY_PORTS").expect("test ports").split(',') {
        let port = item.parse::<u16>().expect("port");
        let mut command = Command::new(env::var_os("ORCA_TEST_RELAY_BIN").expect("relay binary"));
        command.current_dir(&folder).arg("-c").arg(format!("{port}.toml")).stdout(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        servers.push(Server(command.spawn().expect("start relay")));
        urls.push(format!("https://127.0.0.1:{port}/"));
    }
    let relays =
        Relays::Loopback { urls, root: fs::read(folder.join("ca.der")).expect("test root") };
    timeout(Duration::from_secs(8), async {
        loop {
            let checked = RelayAllow::checked(&relays).await.expect("probe");
            if checked.routes().flatten().count() == 2 {
                break;
            }
            assert!(
                servers.iter_mut().all(|s| s.0.try_wait().expect("server status").is_none()),
                "relay exited"
            );
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("both TLS probes");
    (servers, Config { relays, relay_only })
}

async fn hello(host: &PodListener, guest: &GuestEndpoint, dialed: &Dialed) -> Link {
    let admit = match dialed.proof {
        Some(proof) => Admit::Invitation { proof },
        None => Admit::Seat,
    };
    let msg = GuestMessage::Hello(Hello {
        minor: 0,
        app: "local-wss-test".into(),
        admit,
        profile: Profile {
            name: "Guest".into(),
            avatar: Avatar { hue: 24 },
            provider: ProviderKind::Simulated,
            caps: Vec::new(),
            orca_id: None,
        },
    });
    dialed
        .link
        .send(frame::encode(&msg, MAX_FRAME_GUEST).expect("encode hello"))
        .await
        .expect("send hello");
    let mut incoming = timeout(Duration::from_secs(5), host.accept())
        .await
        .expect("hello deadline")
        .expect("incoming");
    assert_eq!(incoming.remote_key(), guest.key());
    assert_eq!(incoming.match_number(), dialed.match_number);
    if dialed.proof.is_some() {
        assert_eq!(incoming.check_admission(), Admission::Link);
        host.admitted(guest.key());
    }
    let link = incoming.accept();
    let ping = frame::encode(&GuestMessage::Resync, MAX_FRAME_GUEST).expect("encode frame");
    dialed.link.send(ping.clone()).await.expect("send");
    assert_eq!(
        timeout(Duration::from_secs(5), link.recv())
            .await
            .expect("frame deadline")
            .expect("receive"),
        ping[frame::HEADER_LEN..]
    );
    link
}

#[tokio::test]
#[ignore = "run services/relay/check.py"]
async fn one_relay_fails_and_the_other_keeps_the_seat() {
    let (mut servers, config) = start(true).await;
    let host = PodListener::bind(&config).await.expect("host");
    assert!(host.ready(Duration::from_secs(12)).await);
    let guest = GuestEndpoint::bind(&config).await.expect("guest");
    let link = Invitation::parse(&host.open_link().expect("link")).expect("parse");
    let first = guest.dial(&link).await.expect("join");
    let first_host = hello(&host, &guest, &first).await;
    assert_eq!(first.link.path().kind, PathKind::Relayed);
    let Relays::Loopback { urls, .. } = &config.relays else { unreachable!() };
    let failed = urls
        .iter()
        .position(|url| Some(url) == first.host.relay.as_ref())
        .expect("advertised server");
    let lost = Instant::now();
    drop(servers.remove(failed));
    timeout(Duration::from_secs(20), first.link.closed()).await.expect("loss detected");
    println!("time to detect relay loss: {:?}", lost.elapsed());
    assert!(lost.elapsed() < crate::IDLE_TIMEOUT);
    drop(first_host);
    let start = Instant::now();
    let back = timeout(Duration::from_secs(8), guest.redial(&first.host))
        .await
        .expect("redial deadline")
        .expect("redial");
    assert!(back.proof.is_none());
    assert_ne!(first.host.relay, back.host.relay);
    let _seat = hello(&host, &guest, &back).await;
    assert_eq!(back.link.path().kind, PathKind::Relayed);
    println!("relay failover to seat and first frame: {:?}", start.elapsed());
    tokio::join!(guest.close(), host.close());
}

#[tokio::test]
#[ignore = "run services/relay/check.py"]
async fn direct_path_survives_loss_of_both_relays() {
    let (servers, config) = start(false).await;
    let host = PodListener::bind(&config).await.expect("host");
    assert!(host.ready(Duration::from_secs(12)).await);
    let guest = GuestEndpoint::bind(&config).await.expect("guest");
    let link = Invitation::parse(&host.open_link().expect("link")).expect("parse");
    let first = guest.dial(&link).await.expect("join");
    let first_host = hello(&host, &guest, &first).await;
    timeout(Duration::from_secs(8), async {
        while !matches!(first.link.path().kind, PathKind::Local | PathKind::Direct) {
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("direct path");
    drop(servers);
    let ping = frame::encode(&GuestMessage::Resync, MAX_FRAME_GUEST).expect("encode frame");
    first.link.send(ping.clone()).await.expect("send");
    assert_eq!(
        timeout(Duration::from_secs(2), first_host.recv())
            .await
            .expect("frame deadline")
            .expect("receive"),
        ping[frame::HEADER_LEN..]
    );
    first.link.close(close::NORMAL);
    first_host.close(close::NORMAL);
    let start = Instant::now();
    let back = timeout(Duration::from_secs(5), guest.redial(&first.host))
        .await
        .expect("redial deadline")
        .expect("redial");
    let _seat = hello(&host, &guest, &back).await;
    assert!(matches!(back.link.path().kind, PathKind::Local | PathKind::Direct));
    println!("direct redial to seat and first frame: {:?}", start.elapsed());
    tokio::join!(guest.close(), host.close());
}

// <wtl> project: orca | file: crates/app/src/spotify_queue/capture_tests.rs | author: watchthelight </wtl>
//! The real capture task and two engines. Only Spotify, playback and the link are simulated.
use super::*;
use orca_catalog::{Resolver, SimCatalog};
use orca_engine::{CODE_LIFETIME, Command, GuestSetup, HostSetup, MemoryNet};
use orca_players::SimPlayer;
use orca_protocol::{Avatar, Permissions, invite::Invitation};
use serde_json::json;
use std::sync::Mutex;

const SONG: &str = "AAAAAAAAAAAAAAAAAAAAAA";

#[derive(Default)]
struct Manual {
    rows: Mutex<Vec<Entry>>,
    removed: Mutex<Vec<String>>,
    offline: std::sync::atomic::AtomicBool,
}

impl Manual {
    fn snapshot(&self, ids: &[&str]) {
        let entries: Vec<_> = ids.iter().map(|uid| json!({"uid":uid,"id":SONG})).collect();
        *self.rows.lock().expect("rows") = spotify_queue::parse(&json!(entries)).expect("snapshot");
    }

    fn check(&self, remaining: &[&str], removed: &[&str]) {
        let rows = self.rows.lock().expect("rows");
        assert_eq!(rows.iter().map(Entry::uid).collect::<Vec<_>>(), remaining);
        assert_eq!(*self.removed.lock().expect("removed"), removed);
    }
}

impl ManualQueue for Manual {
    async fn read(&self) -> Option<Vec<Entry>> {
        if self.offline.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        Some(self.rows.lock().expect("rows").clone())
    }

    async fn remove(&self, entry: &Entry) -> bool {
        let mut rows = self.rows.lock().expect("rows");
        let index = rows.iter().position(|row| row == entry).expect("exact entry");
        rows.remove(index);
        self.removed.lock().expect("removed").push(entry.uid().to_owned());
        true
    }
}

async fn pair(net: &MemoryNet) -> (Pod, Pod) {
    let shared = Arc::new(Resolver::new(Arc::new(
        SimCatalog::builder(ProviderKind::Simulated)
            .entry("blue", "Blue hour", &["Stillwater"], 222_000, Some("USAAA2600001"))
            .build(),
    )));
    let host = Pod::host(HostSetup {
        name: "Host".into(),
        avatar: Avatar { hue: 24 },
        app: "test".into(),
        player: Arc::new(SimPlayer::default()),
        resolver: shared.clone(),
        entrance: Arc::new(net.entrance()),
        tuning: Default::default(),
        start_delay_guess_ms: None,
        first_start_delay_guess_ms: None,
        seek_lead_guess_ms: None,
        picture: None,
        orca_id: None,
        next_dialer: None,
        next_entrance: None,
        seed: 7,
        code_lifetime: CODE_LIFETIME,
        confirm_everyone: false,
        permissions: Permissions::default(),
    })
    .expect("host");
    let link = host
        .view()
        .wait_for(|v| v.state.invitation.as_ref().is_some_and(|i| i.link.is_some()))
        .await
        .expect("invite")
        .state
        .invitation
        .clone()
        .expect("invitation")
        .link
        .expect("link");
    let guest = Pod::join(
        GuestSetup {
            name: "Guest".into(),
            avatar: Avatar { hue: 42 },
            app: "test".into(),
            player: Arc::new(SimPlayer::default()),
            resolver: shared,
            dialer: Arc::new(net.dialer([0x47; 32])),
            tuning: Default::default(),
            start_delay_guess_ms: None,
            first_start_delay_guess_ms: None,
            seek_lead_guess_ms: None,
            picture: None,
            orca_id: None,
            next_dialer: None,
            next_entrance: None,
            seed: 9,
            code_lifetime: CODE_LIFETIME,
        },
        Invitation::parse(&link).expect("valid link"),
    )
    .expect("guest");
    wait(&guest, allowed).await;
    (host, guest)
}

async fn wait(pod: &Pod, test: impl Fn(&PodView) -> bool) {
    timeout(Duration::from_secs(10), pod.view().wait_for(test))
        .await
        .expect("timely view")
        .expect("open");
}

fn listen(pod: &Pod, source: &Arc<Manual>) -> watch::Sender<bool> {
    let catalog = SimCatalog::builder(ProviderKind::Spotify)
        .entry(SONG, "Blue hour", &["Stillwater"], 222_000, Some("USAAA2600001"))
        .build();
    let (tx, rx) = watch::channel(true);
    let pod = pod.clone();
    let source = source.clone();
    tokio::spawn(async move { capture(&pod, &catalog, rx, source.as_ref()).await });
    tx
}

async fn switch(host: &Pod, guest: &Pod, queue: bool) {
    let permissions = Permissions { queue, playback: true };
    host.command(Command::Permissions { permissions }).await.expect("permissions");
    wait(guest, |v| v.state.permissions.queue == queue).await;
    sleep(Duration::from_millis(100)).await;
}

#[tokio::test(start_paused = true)]
async fn a_short_lock_between_polls_keeps_locked_additions_in_spotify() {
    let (host, guest) = pair(&MemoryNet::new(Default::default())).await;
    let source = Arc::new(Manual::default());
    let _enabled = listen(&guest, &source);
    sleep(Duration::from_millis(100)).await;
    switch(&host, &guest, false).await;
    source.snapshot(&["locked"]);
    switch(&host, &guest, true).await;
    sleep(Duration::from_secs(3)).await;
    source.check(&["locked"], &[]);
    source.snapshot(&["locked", "later"]);
    sleep(Duration::from_secs(3)).await;
    source.check(&["locked"], &["later"]);
}

#[tokio::test(start_paused = true)]
async fn reconnect_does_not_consume_a_reappearing_copy_twice() {
    let net = MemoryNet::new(Default::default());
    let (host, guest) = pair(&net).await;
    let source = Arc::new(Manual::default());
    let _enabled = listen(&guest, &source);
    sleep(Duration::from_millis(100)).await;
    source.snapshot(&["one"]);
    sleep(Duration::from_secs(3)).await;
    source.check(&[], &["one"]);
    net.set_reachable(false);
    net.last_link().expect("connected").lose();
    wait(&guest, |v| v.state.stage == Stage::Away).await;
    sleep(Duration::from_secs(3)).await;
    source.snapshot(&["away"]);
    net.set_reachable(true);
    wait(&guest, allowed).await;
    sleep(Duration::from_secs(3)).await;
    source.snapshot(&["away", "one", "two"]);
    sleep(Duration::from_secs(3)).await;
    source.check(&["away", "one"], &["one", "two"]);
    assert_eq!(host.view().borrow().state.queue.upcoming.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn repeated_host_and_guest_copies_wait_for_their_own_acceptance() {
    use orca_transport::{Conditions, Direction};
    let net = MemoryNet::new(Conditions {
        guest_to_host: Direction::with_delay(Duration::from_millis(150)),
        host_to_guest: Direction::with_delay(Duration::from_millis(150)),
        ..Default::default()
    });
    let (host, guest) = pair(&net).await;
    let a = Arc::new(Manual::default());
    let b = Arc::new(Manual::default());
    a.snapshot(&["old"]);
    b.snapshot(&["old"]);
    let _a = listen(&host, &a);
    let _b = listen(&guest, &b);
    sleep(Duration::from_millis(100)).await;
    a.snapshot(&["old", "one", "two"]);
    sleep(Duration::from_secs(3)).await;
    a.check(&["old"], &["one", "two"]);
    b.snapshot(&["one", "old"]);
    wait(&guest, |v| v.state.queue.unanswered != 0).await;
    b.check(&["one", "old"], &[]);
    wait(&host, |v| v.state.queue.upcoming.len() == 2).await;
    b.check(&["one", "old"], &[]);
    sleep(Duration::from_secs(1)).await;
    b.check(&["old"], &["one"]);
    let copies = |pod: &Pod| {
        let view = pod.view();
        let q = &view.borrow().state.queue;
        q.current.iter().chain(&q.upcoming).map(|row| (row.id, row.added_by)).collect::<Vec<_>>()
    };
    let rows = copies(&host);
    assert_eq!(rows, copies(&guest));
    assert_eq!(rows.iter().map(|row| row.0).collect::<HashSet<_>>().len(), 3);
    assert_eq!(
        rows.iter().map(|row| row.1).collect::<Vec<_>>(),
        [ParticipantId::HOST, ParticipantId::HOST, ParticipantId::GUEST]
    );
}

#[tokio::test(start_paused = true)]
async fn losing_the_link_before_the_host_answers_leaves_the_entry_alone() {
    use orca_transport::{Conditions, Direction};
    let net = MemoryNet::new(Conditions {
        guest_to_host: Direction::with_delay(Duration::from_millis(200)),
        ..Default::default()
    });
    let (host, guest) = pair(&net).await;
    let source = Arc::new(Manual::default());
    let _enabled = listen(&guest, &source);
    sleep(Duration::from_millis(100)).await;
    source.snapshot(&["pending"]);
    wait(&guest, |v| v.state.queue.unanswered != 0).await;
    net.set_reachable(false);
    net.last_link().expect("connection").lose();
    wait(&guest, |v| v.state.stage == Stage::Away).await;
    host.command(Command::Permissions {
        permissions: Permissions { queue: false, playback: true },
    })
    .await
    .expect("lock");
    net.set_reachable(true);
    // The session retransmits unanswered intents on reconnect. Keep the lock
    // through the answer so the delayed packet really is refused.
    wait(&guest, |v| {
        v.state.stage == Stage::Open && !v.state.permissions.queue && v.state.queue.unanswered == 0
    })
    .await;
    switch(&host, &guest, true).await;
    sleep(Duration::from_secs(4)).await;
    source.check(&["pending"], &[]);
    assert!(host.view().borrow().state.queue.current.is_none());
}

#[tokio::test(start_paused = true)]
async fn enabling_again_does_not_replay_old_or_disabled_additions() {
    let (host, guest) = pair(&MemoryNet::new(Default::default())).await;
    let source = Arc::new(Manual::default());
    let enabled = listen(&host, &source);
    sleep(Duration::from_millis(100)).await;
    source.snapshot(&["first"]);
    sleep(Duration::from_secs(3)).await;
    source.check(&[], &["first"]);
    enabled.send_replace(false);
    source.snapshot(&["off"]);
    sleep(Duration::from_secs(3)).await;
    enabled.send_replace(true);
    sleep(Duration::from_millis(100)).await;
    source.snapshot(&["first", "off", "second"]);
    sleep(Duration::from_secs(3)).await;
    source.check(&["first", "off"], &["first", "second"]);
    assert_eq!(guest.view().borrow().state.queue.upcoming.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn failed_reads_do_not_forget_ids_or_import_the_recovery_snapshot() {
    use std::sync::atomic::Ordering;
    let (host, guest) = pair(&MemoryNet::new(Default::default())).await;
    let source = Arc::new(Manual::default());
    source.snapshot(&["original"]);
    let _enabled = listen(&host, &source);
    sleep(Duration::from_millis(100)).await;
    source.offline.store(true, Ordering::Relaxed);
    sleep(Duration::from_secs(3)).await;
    source.snapshot(&["offline"]);
    source.offline.store(false, Ordering::Relaxed);
    sleep(Duration::from_secs(3)).await;
    source.snapshot(&["original", "fresh", "offline"]);
    sleep(Duration::from_secs(3)).await;
    source.check(&["original", "offline"], &["fresh"]);
    let view = guest.view();
    let q = &view.borrow().state.queue;
    assert!(q.current.is_some() && q.upcoming.is_empty());
}

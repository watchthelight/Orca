// <wtl> project: orca | file: crates/engine/examples/views.rs | author: watchthelight </wtl>
//! Writes what the engine shows at the moments the interface has a screen for, as JSON.
//!
//! Two engines with simulated players and a made-up catalog run through one Pod on tokio's
//! paused clock, and each moment's view is written to a file. The interface's design laboratory
//! reads these files, so what it draws is what an engine really sends, and nothing in them
//! was measured on a real player or a real network. The named sets of sync values and their
//! limits are written beside them, as the shell hands them to the Sync panel.
//!
//! ```text
//! cargo run -p orca-engine --example views -- apps/desktop/fixtures/pod
//! ```

use std::{path::PathBuf, sync::Arc, time::Duration};

use orca_catalog::{Catalog, Resolver, SimCatalog};
use orca_engine::{
    CODE_LIFETIME, Command, GuestSetup, HostSetup, Lookup, MemoryNet, Pod, PodView, Stage,
    Telemetry,
};
use orca_players::{SimConfig, SimPlayer};
use orca_protocol::{
    Avatar, Permissions, Place, PlayState, Presence, ProviderKind, ProviderRef, Track,
    invite::{Code, Invitation},
};
use orca_sync::{LIMITS, Tuning};
use orca_transport::{Conditions, Direction};
use serde::Serialize;
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

const GUEST_KEY: [u8; 32] = [0x47; 32];

fn catalog() -> Arc<SimCatalog> {
    Arc::new(
        SimCatalog::builder(ProviderKind::Simulated)
            .entry("sim-1", "A distant horizon", &["Northern Lights"], 258_000, None)
            .entry("sim-2", "Blue hour", &["Stillwater"], 222_000, None)
            .entry("sim-3", "Weightless", &["Halcyon"], 246_000, None)
            .entry("sim-4", "Night drive", &["Afterglow"], 318_000, None)
            .entry("sim-5", "Low tide", &["Stillwater"], 185_000, None)
            .entry("sim-6", "Paper lanterns", &["Halcyon"], 168_000, None)
            .build(),
    )
}

async fn track(catalog: &SimCatalog, id: &str) -> Track {
    catalog.by_id(id).await.expect("the catalog answers").expect("the catalog has the track").track
}

fn delay(player: &SimPlayer) -> Option<i32> {
    i32::try_from(player.config().start_latency.as_millis()).ok()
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
        Ok(Err(_)) => panic!("the engine ended before: {what}"),
        Err(_) => panic!("never saw: {what}"),
    }
}

struct Out(PathBuf);

impl Out {
    fn write<T: Serialize>(&self, name: &str, value: &T) {
        let mut text = serde_json::to_string_pretty(value).expect("the view is JSON");
        text.push('\n');
        let path = self.0.join(format!("{name}.json"));
        std::fs::write(&path, text).expect("the fixture folder can be written");
        println!("{}", path.display());
    }

    fn view(&self, name: &str, pod: &Pod) {
        self.write(name, &pod.view().borrow().clone());
    }

    fn telemetry(&self, name: &str, pod: &Pod) {
        let now: Telemetry = pod.telemetry().borrow().clone();
        self.write(name, &now);
    }
}

async fn run(out: Out) {
    out.write(
        "presets",
        &serde_json::json!({
            "balanced": Tuning::BALANCED,
            "precision": Tuning::PRECISION,
            "smooth": Tuning::SMOOTH,
            "limits": LIMITS,
        }),
    );
    let way = Direction { delay: Duration::from_millis(19), ..Direction::default() };
    let net = MemoryNet::new(Conditions {
        host_to_guest: way,
        guest_to_host: way,
        ..Conditions::default()
    });
    let tracks = catalog();
    let host_player = SimPlayer::new(SimConfig::default());
    let guest_player = SimPlayer::new(SimConfig {
        start_latency: Duration::from_millis(300),
        load_time: Duration::from_millis(900),
        position_noise_ms: 15,
        seed: 2,
        ..SimConfig::default()
    });

    let host = Pod::host(HostSetup {
        name: "Bash".into(),
        avatar: Avatar { hue: 96 },
        player: Arc::new(host_player.clone()),
        resolver: Arc::new(Resolver::new(catalog())),
        entrance: Arc::new(net.entrance()),
        tuning: Tuning::default(),
        start_delay_guess_ms: delay(&host_player),
        first_start_delay_guess_ms: None,
        seek_lead_guess_ms: None,
        picture: None,
        seed: 7,
        code_lifetime: CODE_LIFETIME,
        confirm_everyone: false,
        permissions: Permissions::default(),
        orca_id: None,
        app: "orca-engine views".into(),
        next_dialer: None,
        next_entrance: None,
    })
    .expect("host");
    let mut host_view = host.view();
    let invited = see(&mut host_view, "a code", |view| {
        view.state.invitation.as_ref().is_some_and(|invitation| invitation.code.is_some())
    })
    .await;
    out.view("host-waiting", &host);
    let code = invited.state.invitation.and_then(|invitation| invitation.code).expect("a code");

    // The two names are the ones in the owner's drawings of the screens.
    let guest = Pod::join(
        GuestSetup {
            name: "Friend".into(),
            avatar: Avatar { hue: 214 },
            app: "orca-engine views".into(),
            player: Arc::new(guest_player.clone()),
            resolver: Arc::new(Resolver::new(catalog())),
            dialer: Arc::new(net.dialer(GUEST_KEY)),
            tuning: Tuning::default(),
            start_delay_guess_ms: delay(&guest_player),
            first_start_delay_guess_ms: None,
            seek_lead_guess_ms: None,
            picture: None,
            orca_id: None,
            next_entrance: None,
            next_dialer: None,
            seed: 9,
            code_lifetime: orca_engine::CODE_LIFETIME,
        },
        Invitation::Code(Code::parse(&code).expect("the code reads")),
    )
    .expect("guest");
    let mut guest_view = guest.view();
    out.view("guest-connecting", &guest);
    see(&mut host_view, "somebody at the door", |view| view.state.asking.is_some()).await;
    see(&mut guest_view, "the guest waiting", |view| view.state.stage == Stage::Waiting).await;
    out.view("host-asking", &host);
    out.view("guest-waiting", &guest);

    host.command(Command::Answer { admit: true }).await.expect("the host says yes");
    see(&mut guest_view, "the guest in the Pod", |view| view.state.stage == Stage::Open).await;
    see(&mut host_view, "the guest at the host", |view| !view.state.guests.is_empty()).await;
    sleep(Duration::from_secs(3)).await;
    out.view("open-empty", &host);
    out.telemetry("telemetry-idle", &host);

    // The host adds the first track and the guest three more.
    host.command(Command::Add {
        tracks: vec![track(&tracks, "sim-1").await],
        place: Place::End,
        note: None,
    })
    .await
    .expect("the host adds");
    let more = vec![
        track(&tracks, "sim-2").await,
        track(&tracks, "sim-3").await,
        track(&tracks, "sim-4").await,
    ];
    guest
        .command(Command::Add { tracks: more, place: Place::End, note: None })
        .await
        .expect("the guest adds");
    // A track only another service knows: this side cannot find it.
    let foreign = Track {
        artwork: None,
        isrc: None,
        title: "Harbour lights".into(),
        artists: vec!["Afterglow".into()],
        album: None,
        version: None,
        duration_ms: 201_000,
        explicit: None,
        year: None,
        refs: vec![ProviderRef { provider: ProviderKind::Tidal, id: "1".into() }],
    };
    host.command(Command::Add { tracks: vec![foreign], place: Place::End, note: None })
        .await
        .expect("the host adds a track of another service");
    see(&mut host_view, "the first track playing", |view| {
        view.state.playback.timeline.state == PlayState::Playing
            && view.state.queue.upcoming.len() == 4
            && view.state.queue.upcoming.iter().all(|item| item.mine.lookup != Lookup::Looking)
    })
    .await;
    sleep(Duration::from_secs(102)).await;
    out.view("playing", &host);
    out.view("playing-guest", &guest);
    out.telemetry("telemetry-host", &host);
    out.telemetry("telemetry-guest", &guest);

    host.command(Command::Pause).await.expect("the host pauses");
    see(&mut guest_view, "the pause at the guest", |view| {
        view.state.playback.timeline.state == PlayState::Paused
    })
    .await;
    sleep(Duration::from_secs(2)).await;
    out.view("paused", &host);

    // The link drops and comes back.
    host.command(Command::Play).await.expect("the host plays");
    sleep(Duration::from_secs(2)).await;
    net.last_link().expect("a link").lose();
    see(&mut guest_view, "the guest away from the host", |view| view.state.stage == Stage::Away)
        .await;
    out.view("away-guest", &guest);
    see(&mut host_view, "the guest away", |view| {
        view.state.guests.first().is_some_and(|guest| guest.presence == Presence::Reconnecting)
    })
    .await;
    out.view("away", &host);
    see(&mut guest_view, "the guest back", |view| view.state.stage == Stage::Open).await;
    see(&mut host_view, "the guest back at the host", |view| {
        view.state.guests.first().is_some_and(|guest| guest.presence == Presence::Here)
    })
    .await;

    guest.command(Command::Leave).await.expect("the guest leaves");
    see(&mut guest_view, "the guest gone", |view| view.state.over.is_some()).await;
    out.view("over-left", &guest);
    see(&mut host_view, "the seat free", |view| view.state.guests.is_empty()).await;
    host.command(Command::Leave).await.expect("the host ends the Pod");
    see(&mut host_view, "the end", |view| view.state.over.is_some()).await;
    out.view("over-ended", &host);

    // A code nobody gave out.
    let lost = Pod::join(
        GuestSetup {
            name: "Friend".into(),
            avatar: Avatar { hue: 214 },
            app: "orca-engine views".into(),
            player: Arc::new(guest_player.clone()),
            resolver: Arc::new(Resolver::new(catalog())),
            dialer: Arc::new(net.dialer(GUEST_KEY)),
            tuning: Tuning::default(),
            start_delay_guess_ms: delay(&guest_player),
            first_start_delay_guess_ms: None,
            seek_lead_guess_ms: None,
            picture: None,
            orca_id: None,
            next_entrance: None,
            next_dialer: None,
            seed: 9,
            code_lifetime: orca_engine::CODE_LIFETIME,
        },
        Invitation::Code(Code::parse("222222").expect("six symbols read as a code")),
    )
    .expect("guest");
    see(&mut lost.view(), "no Pod behind the code", |view| view.state.over.is_some()).await;
    out.view("over-unreachable", &lost);
}

fn main() {
    let folder = std::env::args().nth(1).expect("usage: views <folder for the JSON files>");
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .expect("a runtime")
        .block_on(run(Out(folder)));
}

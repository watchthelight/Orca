// <wtl> project: orca | file: crates/app/src/pod.rs | author: watchthelight </wtl>
//! The Pod this window is in: starting it, passing the page's requests on, and telling the page
//! what it shows.
//!
//! Every decision about a Pod is the engine's (`orca-engine`). This module puts one side
//! together from the player the person chose, the catalog this build can reach and a
//! connection, keeps the handle, and raises each new view as an event ([`crate::Event`]). The tray
//! menu's lines are kept in step with the Pod from here too ([`crate::tray`]).
//!
//! Which catalog there is: `orca-catalog` reads development credentials from the environment
//! (`ORCA_TIDAL_CLIENT_ID` and so on). Without them a side has no catalog. It can still play a
//! track that carries an id of its own service, and the listener can name a track by pasting
//! its link.

use std::{
    hash::{BuildHasher, Hasher},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use orca_catalog::{
    Artwork, AskPage, Catalog, CatalogError, Chain, PageCatalog, PageQuestion, Resolver,
    SimCatalog, SpotifyCatalog, TidalCatalog, parse_track_link,
};
use orca_engine::{
    CODE_LIFETIME, Command, Dialer, Entrance, GuestSetup, HostSetup, Maker, Pod, PodView, Refusal,
    StartError, Telemetry,
};
use orca_players::{
    Player as MediaPlayer, QobuzPlayer, SimConfig, SimPlayer, WebPlayer, WinConfig, WinMediaPlayer,
};
use orca_protocol::{
    Avatar, Permissions, Profile, ProviderKind, ProviderRef, Track, Validate, invite::Invitation,
};
use orca_sync::{LIMITS, Limits, Tuning};
use orca_transport::{Config, GuestEndpoint, PodListener};
use serde::Serialize;
use tokio::{
    sync::{Mutex, watch},
    task::JoinHandle,
    time::timeout,
};

use crate::{
    accounts::Accounts,
    app::App,
    event::{Bus, Event},
    players::Player,
    tray,
};

/// How long the host's endpoint is given to become reachable from outside before the first
/// invitation is made. An invitation made earlier works inside the local network only.
const REACHABLE: Duration = orca_transport::HOST_RELAY_WAIT;
/// How long a Pod is given to say goodbye when the page closes it.
const GOODBYE: Duration = Duration::from_secs(4);
/// The most search results that are handed to the page.
const HITS: usize = 24;
/// The longest search text that is passed on.
const MAX_QUERY_CHARS: usize = 120;

/// The time each kind of player takes from play to sound when it goes on with a track it
/// stopped in, in milliseconds, until a Pod has measured it. Spotify's is from the G0 probes
/// (docs/architecture/synchronization.md). TIDAL's is from three Pods between two computers on
/// 2026-12-13, where it took 21, 46 and 33 ms (docs/evidence/e2e/two-machines.md).
const fn start_delay_guess(provider: ProviderKind) -> Option<i32> {
    match provider {
        ProviderKind::Spotify | ProviderKind::Tidal => Some(40),
        _ => None,
    }
}

/// The same for the first start of a track the player has only just loaded, where that was
/// measured to differ. TIDAL took 310 to 551 ms in nine starts of the same Pods, 330 in the
/// middle. Spotify took 22 to 42 ms in four, which its other guess covers.
const fn first_start_delay_guess(provider: ProviderKind) -> Option<i32> {
    match provider {
        ProviderKind::Tidal => Some(330),
        _ => None,
    }
}

/// The time each kind of player takes to act on a seek while it plays, in milliseconds, until a
/// Pod has judged one. `None` leaves the controller's own starting value, which fits TIDAL
/// (19 to 43 ms). Spotify's reports settle 113 to 240 ms after a seek, about 180 in the middle
/// of 24 seeks (scripts/probes/seek-lag-probe.ps1 on 2026-12-12, docs/evidence/e2e/README.md).
const fn seek_lead_guess(provider: ProviderKind) -> Option<i32> {
    match provider {
        ProviderKind::Spotify => Some(180),
        _ => None,
    }
}

/// Why a Pod could not be created or joined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StartFailure {
    /// This window is in a Pod already.
    Busy,
    /// The text is neither a Pod code nor an invitation link.
    Invitation,
    /// A short link that was used already or is older than a day.
    LinkGone,
    /// The display name is empty or too long.
    Name,
    /// The player could not be watched.
    Player {
        /// What the player's adapter said.
        detail: String,
    },
    /// No connection could be opened on this machine.
    Network {
        /// What the transport said.
        detail: String,
    },
}

/// Why a search or a pasted link gave nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FindFailure {
    /// This window is in no Pod.
    NoPod,
    /// This build can reach no catalog.
    NoCatalog,
    /// The text is not a track link of Spotify or TIDAL.
    NotALink,
    /// The service has no track with this id.
    NoSuchTrack,
    /// The service refused the request (status 401 or 403). A sign-in that the service does
    /// not accept for Orca's app ends here.
    Refused,
    /// The catalog did not answer.
    Failed {
        /// What the catalog said.
        detail: String,
    },
}

impl From<CatalogError> for FindFailure {
    fn from(error: CatalogError) -> Self {
        match error {
            CatalogError::NotReady => Self::NoCatalog,
            CatalogError::Auth(_) | CatalogError::Status(403) => Self::Refused,
            other => Self::Failed { detail: other.to_string() },
        }
    }
}

/// A track a search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    /// The track, ready to be put into the queue.
    pub track: Track,
    /// The address of its cover on the service's image host.
    pub artwork: Option<String>,
}

/// What a pasted link names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Linked {
    /// The service and the track's id there.
    pub link: ProviderRef,
    /// The track, when a catalog this build can reach knows it.
    pub found: Option<Hit>,
}

/// The named sets of sync values and the range each value may take, for the Sync panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Presets {
    /// The default.
    pub balanced: Tuning,
    /// Corrects sooner and more often.
    pub precision: Tuning,
    /// Corrects late and seldom.
    pub smooth: Tuning,
    /// What the engine holds every value to.
    pub limits: Limits,
}

impl Presets {
    /// The values `orca-sync` defines.
    pub const fn get() -> Self {
        Self {
            balanced: Tuning::BALANCED,
            precision: Tuning::PRECISION,
            smooth: Tuning::SMOOTH,
            limits: LIMITS,
        }
    }
}

/// What this side can look things up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Reach {
    /// The service of this side's player.
    pub provider: ProviderKind,
    /// The service whose catalog a search asks. `None` when there is none to ask.
    pub search: Option<ProviderKind>,
    /// Whether tracks the other side adds are looked up for this side's player.
    pub lookup: bool,
}

#[derive(Debug)]
struct Running {
    pod: Pod,
    provider: ProviderKind,
    resolver: Arc<Resolver>,
    search: Option<Arc<dyn Catalog>>,
    others: Vec<Arc<dyn Catalog>>,
    pumps: Vec<JoinHandle<()>>,
    /// For the usage counts, when they are on: when the Pod began and the drift readings.
    started: std::time::Instant,
    drift: Arc<std::sync::Mutex<Vec<f64>>>,
    /// Dropped after the pumps have been told to stop, so its word is the last one.
    _menu: TrayPod,
}

/// Takes a Pod off the tray menu when the Pod is forgotten.
struct TrayPod {
    bus: Bus,
    number: u64,
}

impl std::fmt::Debug for TrayPod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrayPod").field("number", &self.number).finish_non_exhaustive()
    }
}

impl Drop for TrayPod {
    fn drop(&mut self) {
        self.bus.tray_end(self.number);
    }
}

impl Running {
    fn over(&self) -> bool {
        self.pod.view().borrow().state.over.is_some()
    }

    fn reach(&self) -> Reach {
        Reach {
            provider: self.provider,
            search: self.search.as_ref().map(|catalog| catalog.provider()),
            lookup: self.search.as_ref().is_some_and(|c| c.provider() == self.provider),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        for pump in &self.pumps {
            pump.abort();
        }
    }
}

/// The Pod of this window, if it is in one.
#[derive(Debug, Default)]
pub struct Pods {
    pub(crate) spotify_queue: watch::Sender<bool>,
    slot: Mutex<Option<Running>>,
    /// A Pod is running. Read by the window's close handler, which cannot wait for the lock.
    live: Arc<AtomicBool>,
    covers: std::sync::OnceLock<Option<Artwork>>,
}

impl Pods {
    /// Whether this window is in a Pod that has not ended.
    pub fn live(&self) -> bool {
        self.live.load(Ordering::Relaxed)
    }

    /// Creates a Pod, or joins the one `invitation` names.
    pub async fn start(
        &self,
        app: &App,
        player: Player,
        name: String,
        hue: u16,
        invitation: Option<String>,
    ) -> Result<(), StartFailure> {
        let mut slot = self.slot.lock().await;
        if slot.as_ref().is_some_and(|running| !running.over()) {
            return Err(StartFailure::Busy);
        }
        *slot = None;
        let invitation = match invitation {
            Some(text) => Some(
                match Invitation::parse(text.trim()).map_err(|_| StartFailure::Invitation)? {
                    // A short link is opened first: the ticket it stands for is fetched, once.
                    Invitation::Short(token) => match crate::short_link::open(&token).await {
                        Ok(ticket) => Invitation::Ticket(ticket),
                        Err(crate::short_link::OpenFailure::Gone) => {
                            return Err(StartFailure::LinkGone);
                        }
                        Err(crate::short_link::OpenFailure::Damaged) => {
                            return Err(StartFailure::Invitation);
                        }
                        Err(crate::short_link::OpenFailure::Network(detail)) => {
                            return Err(StartFailure::Network { detail });
                        }
                    },
                    other => other,
                },
            ),
            None => None,
        };
        let name = name.trim().to_owned();
        let avatar = Avatar { hue: hue % 360 };
        let folder = cache_folder(app);
        let player = media_player(player, folder.clone()).await?;
        let provider = player.provider();
        Profile {
            name: app.profile_name(&name),
            avatar,
            provider,
            caps: Vec::new(),
            orca_id: None,
        }
        .validate()
        .map_err(|_| StartFailure::Name)?;
        let shelf = Shelf::of(provider, folder.as_deref(), app.sign_ins());
        let tuning = Tuning::default();
        let guess = start_delay_guess(provider).or_else(|| sim_delay(&player));
        let network = |error: orca_transport::TransportError| StartFailure::Network {
            detail: error.to_string(),
        };
        let config = Config::default();
        let hosting = invitation.is_none();
        let orca_id = app.friends().pod_id();
        // What this side needs for the role it does not have, made only when the Pod changes
        // hands (docs/decisions/0024-handing-the-pod-to-a-guest.md): a door for the others
        // when the listener says yes to hosting, an endpoint to dial with when the host hands
        // the Pod on. Nothing listens before the listener's yes.
        let next_entrance = {
            let config = config.clone();
            Maker::new(move || {
                let config = config.clone();
                async move {
                    let listener = PodListener::bind(&config).await?;
                    listener.ready(REACHABLE).await;
                    let door: Arc<dyn Entrance> = Arc::new(listener);
                    Ok(door)
                }
            })
        };
        let next_dialer = {
            let config = config.clone();
            Maker::new(move || {
                let config = config.clone();
                async move {
                    let endpoint: Arc<dyn Dialer> = Arc::new(GuestEndpoint::bind(&config).await?);
                    Ok(endpoint)
                }
            })
        };
        let build = format!("Orca {}", env!("CARGO_PKG_VERSION"));
        let seed = || std::collections::hash_map::RandomState::new().build_hasher().finish();
        let started = match invitation {
            None => {
                let listener = PodListener::bind(&config).await.map_err(network)?;
                listener.ready(REACHABLE).await;
                Pod::host(HostSetup {
                    name: app.profile_name(&name),
                    avatar,
                    player,
                    resolver: Arc::clone(&shelf.resolver),
                    entrance: Arc::new(listener),
                    tuning,
                    start_delay_guess_ms: guess,
                    first_start_delay_guess_ms: first_start_delay_guess(provider),
                    seek_lead_guess_ms: seek_lead_guess(provider),
                    picture: crate::avatar::saved_avatar(app),
                    seed: seed(),
                    code_lifetime: CODE_LIFETIME,
                    confirm_everyone: false,
                    permissions: Permissions::default(),
                    orca_id: orca_id.clone(),
                    app: build,
                    next_dialer: Some(next_dialer),
                    next_entrance: Some(next_entrance),
                })
            }
            Some(invitation) => {
                let endpoint = GuestEndpoint::bind(&config).await.map_err(network)?;
                Pod::join(
                    GuestSetup {
                        name: app.profile_name(&name),
                        avatar,
                        app: build,
                        player,
                        resolver: Arc::clone(&shelf.resolver),
                        dialer: Arc::new(endpoint),
                        tuning,
                        start_delay_guess_ms: guess,
                        first_start_delay_guess_ms: first_start_delay_guess(provider),
                        seek_lead_guess_ms: seek_lead_guess(provider),
                        picture: crate::avatar::saved_avatar(app),
                        orca_id,
                        next_entrance: Some(next_entrance),
                        next_dialer: Some(next_dialer),
                        seed: seed(),
                        code_lifetime: CODE_LIFETIME,
                    },
                    invitation,
                )
            }
        };
        let pod = started.map_err(|error| match error {
            StartError::Profile(_) => StartFailure::Name,
            other @ StartError::WrongService { .. } => {
                StartFailure::Player { detail: other.to_string() }
            }
        })?;
        self.live.store(true, Ordering::Relaxed);
        let bus = app.bus().clone();
        let number = bus.tray_begin();
        let drift = Arc::new(std::sync::Mutex::new(Vec::new()));
        let counting = orca_diag::usage::enabled().then(|| Arc::clone(&drift));
        let mut pumps = vec![
            tokio::spawn(pump_view(bus.clone(), pod.view(), Arc::clone(&self.live))),
            tokio::spawn(pump_telemetry(bus.clone(), pod.telemetry(), counting)),
            tokio::spawn(pump_tray(bus.clone(), number, pod.view(), pod.telemetry())),
        ];
        if provider == ProviderKind::Spotify
            && let Some(catalog) = shelf.search.as_ref().filter(|c| c.provider() == provider)
        {
            pumps.push(tokio::spawn(crate::spotify_queue::run(
                pod.clone(),
                catalog.clone(),
                self.spotify_queue.subscribe(),
            )));
        }
        *slot = Some(Running {
            pod,
            provider,
            resolver: shelf.resolver,
            search: shelf.search,
            others: shelf.others,
            pumps,
            started: std::time::Instant::now(),
            drift,
            _menu: TrayPod { bus, number },
        });
        log::info!(target: "orca::pod", "pod started as {}, player {provider:?}", if hosting { "host" } else { "guest" });
        Ok(())
    }

    /// Passes a request of the page to the Pod.
    pub async fn command(&self, command: Command) -> Result<(), Refusal> {
        let pod = self.slot.lock().await.as_ref().map(|running| running.pod.clone());
        match pod {
            Some(pod) => pod.command(command).await,
            None => Err(Refusal::Over),
        }
    }

    /// The Pod as it stands, for a page that has just loaded.
    pub async fn view(&self) -> Option<PodView> {
        self.slot.lock().await.as_ref().map(|running| running.pod.view().borrow().clone())
    }

    /// The inspector's numbers as last read.
    pub async fn telemetry(&self) -> Option<Telemetry> {
        self.slot.lock().await.as_ref().map(|running| running.pod.telemetry().borrow().clone())
    }

    /// What this side can look things up in.
    pub async fn reach(&self) -> Option<Reach> {
        self.slot.lock().await.as_ref().map(Running::reach)
    }

    /// Leaves or ends the Pod, waits a moment for the goodbye to go out, and forgets it.
    pub async fn close(&self) {
        let running = self.slot.lock().await.take();
        self.live.store(false, Ordering::Relaxed);
        let Some(running) = running else { return };
        count_pod(&running);
        if !running.over() {
            let goodbye = async {
                let _ = running.pod.command(Command::Leave).await;
                running.pod.ended().await;
            };
            let _ = timeout(GOODBYE, goodbye).await;
        }
    }

    /// Tracks for a search text, best first.
    pub async fn search(&self, query: &str) -> Result<Vec<Hit>, FindFailure> {
        let catalog = {
            let slot = self.slot.lock().await;
            let running = slot.as_ref().ok_or(FindFailure::NoPod)?;
            running.search.clone().ok_or(FindFailure::NoCatalog)?
        };
        let query: String = query.trim().chars().take(MAX_QUERY_CHARS).collect();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let found = catalog.search(&query, HITS).await?;
        Ok(found
            .into_iter()
            .map(|entry| Hit { track: entry.track, artwork: entry.artwork })
            .collect())
    }

    /// What a pasted track link names.
    pub async fn link(&self, text: &str) -> Result<Linked, FindFailure> {
        let link = parse_track_link(text.trim()).ok_or(FindFailure::NotALink)?;
        let (resolver, others) = {
            let slot = self.slot.lock().await;
            let running = slot.as_ref().ok_or(FindFailure::NoPod)?;
            (Arc::clone(&running.resolver), running.others.clone())
        };
        let looked = if link.provider == resolver.provider() {
            resolver.entry(&link.id).await
        } else {
            match others.iter().find(|catalog| catalog.provider() == link.provider) {
                Some(catalog) => catalog.by_id(&link.id).await,
                None => Err(CatalogError::NotReady),
            }
        };
        // A catalog that cannot be asked is no refusal of the link. The other service's player
        // need not run on this computer: the link still names the track, and whoever is on that
        // service plays it.
        let entry = match looked {
            Ok(Some(entry)) => Some(entry),
            Ok(None) => return Err(FindFailure::NoSuchTrack),
            Err(CatalogError::NotReady) => None,
            Err(other) => return Err(other.into()),
        };
        let found = entry.map(|entry| Hit { track: entry.track, artwork: entry.artwork });
        Ok(Linked { link, found })
    }

    /// The bytes of a cover from a service's image host.
    pub async fn cover(&self, address: &str) -> Result<Vec<u8>, String> {
        let covers = self.covers.get_or_init(|| Artwork::new().ok());
        let Some(covers) = covers else { return Err("no HTTP client".into()) };
        covers.fetch(address).await.map_err(|error| error.to_string())
    }
}

/// The catalogs one side works with.
struct Shelf {
    /// Finds this side's version of a track.
    resolver: Arc<Resolver>,
    /// What a search asks: this side's own catalog, or else another one that can be reached.
    search: Option<Arc<dyn Catalog>>,
    /// Catalogs of other services, for reading a pasted link of theirs.
    others: Vec<Arc<dyn Catalog>>,
}

impl Shelf {
    /// For each service the player's own catalog is asked first, through the player's page
    /// (docs/decisions/0009-the-players-own-catalogs.md). Behind it stands the service's web
    /// API, on the listener's own sign-in or else on development credentials, for a player
    /// that does not run with its port.
    fn of(provider: ProviderKind, cache: Option<&Path>, accounts: &Accounts) -> Self {
        if provider == ProviderKind::Simulated {
            let catalog: Arc<dyn Catalog> = Arc::new(sim_catalog());
            let resolver = Arc::new(Resolver::new(Arc::clone(&catalog)));
            return Self { resolver, search: Some(catalog), others: Vec::new() };
        }
        let mut reachable: Vec<Arc<dyn Catalog>> = Vec::new();
        for kind in [
            ProviderKind::Tidal,
            ProviderKind::Spotify,
            ProviderKind::YoutubeMusic,
            ProviderKind::Qobuz,
            ProviderKind::AppleMusic,
            ProviderKind::SoundCloud,
        ] {
            let mut links: Vec<Arc<dyn Catalog>> = Vec::new();
            if let Some(page) = PageCatalog::new(kind, ask_player(kind)) {
                links.push(Arc::new(page));
            }
            if let Some(signed_in) = accounts.catalog(kind) {
                links.push(signed_in);
            } else if kind == ProviderKind::Tidal {
                links.extend(TidalCatalog::from_env().map(|c| Arc::new(c) as Arc<dyn Catalog>));
            } else if kind == ProviderKind::Spotify {
                links.extend(SpotifyCatalog::from_env().map(|c| Arc::new(c) as Arc<dyn Catalog>));
            }
            // YouTube Music, Qobuz, Apple Music and SoundCloud have no web API Orca uses: their catalog is
            // their page alone.
            if let Some(chain) = Chain::new(links) {
                reachable.push(Arc::new(chain));
            }
        }
        let own = reachable.iter().find(|catalog| catalog.provider() == provider).cloned();
        let others: Vec<_> =
            reachable.iter().filter(|catalog| catalog.provider() != provider).cloned().collect();
        let resolver = match &own {
            Some(catalog) => Resolver::new(Arc::clone(catalog)),
            None => Resolver::offline(provider),
        };
        let resolver = match (cache, provider) {
            (Some(folder), ProviderKind::Spotify) => {
                resolver.with_cache_file(folder.join(MATCHES_SPOTIFY))
            }
            (Some(folder), ProviderKind::Tidal) => {
                resolver.with_cache_file(folder.join(MATCHES_TIDAL))
            }
            (Some(folder), ProviderKind::YoutubeMusic) => {
                resolver.with_cache_file(folder.join(MATCHES_YOUTUBE_MUSIC))
            }
            (Some(folder), ProviderKind::Qobuz) => {
                resolver.with_cache_file(folder.join(MATCHES_QOBUZ))
            }
            (Some(folder), ProviderKind::SoundCloud) => {
                resolver.with_cache_file(folder.join(MATCHES_SOUNDCLOUD))
            }
            (Some(folder), ProviderKind::AppleMusic) => {
                resolver.with_cache_file(folder.join(MATCHES_APPLE_MUSIC))
            }
            _ => resolver,
        };
        let search = own.or_else(|| others.first().cloned());
        Self { resolver: Arc::new(resolver), search, others }
    }
}

/// The files that keep, for each service, which of its tracks was matched to a track of the
/// others.
const MATCHES_SPOTIFY: &str = "matches-spotify.json";
const MATCHES_TIDAL: &str = "matches-tidal.json";
const MATCHES_YOUTUBE_MUSIC: &str = "matches-youtube-music.json";
const MATCHES_QOBUZ: &str = "matches-qobuz.json";
const MATCHES_APPLE_MUSIC: &str = "matches-apple-music.json";
const MATCHES_SOUNDCLOUD: &str = "matches-soundcloud.json";

/// Removes the match files in `folder` and says how many there were. A file that is not there
/// is not a failure.
pub fn forget_matches(folder: &Path) -> std::io::Result<u32> {
    let mut removed = 0;
    for name in [
        MATCHES_SPOTIFY,
        MATCHES_TIDAL,
        MATCHES_YOUTUBE_MUSIC,
        MATCHES_QOBUZ,
        MATCHES_APPLE_MUSIC,
        MATCHES_SOUNDCLOUD,
    ] {
        match std::fs::remove_file(folder.join(name)) {
            Ok(()) => removed += 1,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(removed)
}

/// Where verified matches and the notes about a muted player are kept between runs. `None`
/// when the folder cannot be had.
pub fn cache_folder(app: &App) -> Option<PathBuf> {
    // A debug copy in a test machine can keep its own: Windows gives every copy of one user the
    // same folder, whatever LOCALAPPDATA says, so two test profiles would share their picture
    // and their friends.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("ORCA_DEV_DATA_DIR") {
        let folder = PathBuf::from(dir);
        std::fs::create_dir_all(&folder).ok()?;
        return Some(folder);
    }
    let folder = app.host().data_dir()?;
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// The player a Pod steers. `notes` is where a load keeps its note about the mute it holds.
async fn media_player(
    player: Player,
    notes: Option<PathBuf>,
) -> Result<Arc<dyn MediaPlayer>, StartFailure> {
    if dev_sim() {
        return Ok(Arc::new(SimPlayer::new(SimConfig::default())));
    }
    let provider = match player {
        Player::Spotify => ProviderKind::Spotify,
        Player::Tidal => ProviderKind::Tidal,
        // Watched and driven through its page alone; it needs no start of its own.
        Player::YoutubeMusic => {
            return Ok(Arc::new(WebPlayer::start(ProviderKind::YoutubeMusic)));
        }
        // The same for Apple Music's web player, in its own window and profile.
        Player::AppleMusic => return Ok(Arc::new(WebPlayer::start(ProviderKind::AppleMusic))),
        // And SoundCloud's, the same way.
        Player::SoundCloud => return Ok(Arc::new(WebPlayer::start(ProviderKind::SoundCloud))),
        // Watched and driven through its page; muted through the mixer, like the two above.
        Player::Qobuz => return Ok(Arc::new(QobuzPlayer::start(notes))),
    };
    let config = WinConfig { mute_notes: notes, ..WinConfig::default() };
    match WinMediaPlayer::start_with(provider, config).await {
        Ok(player) => Ok(Arc::new(player)),
        Err(error) => Err(StartFailure::Player { detail: error.to_string() }),
    }
}

/// The start delay of the simulated player, which is known exactly.
fn sim_delay(player: &Arc<dyn MediaPlayer>) -> Option<i32> {
    (player.provider() == ProviderKind::Simulated)
        .then(|| i32::try_from(SimConfig::default().start_latency.as_millis()).ok())
        .flatten()
}

/// Asks the player's own page for tracks. A player that does not run with its debugging port
/// answers "not ready", and the next catalog in the chain is asked.
fn ask_player(provider: ProviderKind) -> AskPage {
    use orca_players::attach::{self, Question};
    Arc::new(move |question: PageQuestion| {
        Box::pin(async move {
            let asked = match &question {
                PageQuestion::Search { text, limit } => Question::Search(text, *limit),
                PageQuestion::Id(id) => Question::Id(id),
            };
            attach::lookup(provider, asked).await.map_err(|error| lookup_error(&error))
        })
    })
}

/// What a failed question to a player's page means for a lookup. A player that could not be
/// asked, or did not get to answer, has not said that it lacks the track: that passes, and the
/// lookup is asked again (`CatalogError::passes`). Only an answer of a shape this version does
/// not know is an end.
fn lookup_error(error: &orca_players::attach::AttachError) -> CatalogError {
    use orca_players::attach::AttachError;
    match error {
        AttachError::Closed | AttachError::Wrong(_) => CatalogError::NotReady,
        // A page that is busy, loading a track for one, answers late or says that its service
        // did not answer. A page that is starting throws, or has no services yet.
        error if error.unanswered() => {
            CatalogError::Network(error.to_string().chars().take(200).collect())
        }
        other => CatalogError::BadResponse(other.to_string().chars().take(200).collect()),
    }
}

/// `ORCA_DEV_PLAYER=sim` puts a simulated player and a made-up catalog in place of the real
/// ones, to look at the Pod screens without a sound. Debug builds only: a release build never
/// reads it. The interface names the player as what it is.
#[cfg(debug_assertions)]
pub fn dev_sim() -> bool {
    std::env::var("ORCA_DEV_PLAYER").is_ok_and(|value| value == "sim")
}

#[cfg(not(debug_assertions))]
pub fn dev_sim() -> bool {
    false
}

/// Whether this run leaves the kept sign-ins alone. A run with the stand-in players does, and
/// so does a debug build started with `ORCA_DEV_ACCOUNTS=off`: a second copy that refreshed a
/// sign-in would end it for the copy that already runs, because a service hands out a new
/// refresh token and stops taking the old one.
#[cfg(debug_assertions)]
pub fn dev_quiet_accounts() -> bool {
    dev_sim() || std::env::var("ORCA_DEV_ACCOUNTS").is_ok_and(|value| value == "off")
}

#[cfg(not(debug_assertions))]
pub fn dev_quiet_accounts() -> bool {
    false
}

/// The made-up catalog of the simulated player. The titles are invented.
fn sim_catalog() -> SimCatalog {
    SimCatalog::builder(ProviderKind::Simulated)
        .entry("sim-1", "A distant horizon", &["Northern Lights"], 258_000, Some("ZZORC2600001"))
        .entry("sim-2", "Blue hour", &["Stillwater"], 222_000, Some("ZZORC2600002"))
        .entry("sim-3", "Weightless", &["Halcyon"], 246_000, Some("ZZORC2600003"))
        .entry("sim-4", "Night drive", &["Afterglow"], 318_000, Some("ZZORC2600004"))
        .entry("sim-5", "Low tide", &["Stillwater"], 185_000, Some("ZZORC2600005"))
        .entry("sim-6", "Paper lanterns", &["Halcyon"], 168_000, Some("ZZORC2600006"))
        .build()
}

async fn pump_view(bus: Bus, mut view: watch::Receiver<PodView>, live: Arc<AtomicBool>) {
    loop {
        let now = view.borrow_and_update().clone();
        if now.state.over.is_some() {
            live.store(false, Ordering::Relaxed);
        }
        bus.emit(Event::PodView(Box::new(now)));
        if view.changed().await.is_err() {
            break;
        }
    }
    // The engine has ended. What it published last is what the page keeps showing.
    live.store(false, Ordering::Relaxed);
    let last = view.borrow().clone();
    bus.emit(Event::PodView(Box::new(last)));
}

async fn pump_telemetry(
    bus: Bus,
    mut telemetry: watch::Receiver<Telemetry>,
    counting: Option<Arc<std::sync::Mutex<Vec<f64>>>>,
) {
    loop {
        let now = telemetry.borrow_and_update().clone();
        if let (Some(drift), Some(error)) = (&counting, now.mine.error_ms)
            && let Ok(mut readings) = drift.lock()
            && readings.len() < MAX_DRIFT_READINGS
        {
            readings.push(f64::from(error));
        }
        bus.emit(Event::PodTelemetry(Box::new(now)));
        if telemetry.changed().await.is_err() {
            break;
        }
    }
}

/// Keeps the tray menu in step with Pod `number`. The numbers arrive about once a second and
/// the lines seldom change, so the menu is touched only when one did.
async fn pump_tray(
    bus: Bus,
    number: u64,
    mut view: watch::Receiver<PodView>,
    mut telemetry: watch::Receiver<Telemetry>,
) {
    let mut sent = None;
    loop {
        let lock = telemetry.borrow_and_update().mine.lock;
        let lines = tray::lines(&tray::Facts::of(&view.borrow_and_update().state, lock));
        if sent.as_ref() != Some(&lines) {
            bus.tray_show(number, lines.clone());
            sent = Some(lines);
        }
        let more = tokio::select! {
            changed = view.changed() => changed.is_ok(),
            changed = telemetry.changed() => changed.is_ok(),
        };
        if !more {
            break;
        }
    }
    // The engine has ended.
    bus.tray_end(number);
}

/// About two hours of readings at one a second: enough for a middle, bounded in memory.
const MAX_DRIFT_READINGS: usize = 7200;

/// The provider of a participant in the view, as its name in lower case.
fn provider_of(participant: Option<&orca_protocol::Participant>) -> String {
    participant
        .and_then(|someone| serde_json::to_value(someone).ok())
        .and_then(|value| {
            value.get("provider").or_else(|| value.pointer("/profile/provider")).cloned()
        })
        .and_then(|provider| provider.as_str().map(str::to_ascii_lowercase))
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Adds the Pod that is ending to the usage counts, when they are on, and notes it in the log.
fn count_pod(running: &Running) {
    let view = running.pod.view().borrow().clone();
    let corrections = running.pod.telemetry().borrow().mine.corrections;
    let elapsed = running.started.elapsed();
    let host = orca_engine::Role::Host == view.state.role;
    // This side's service first, then the others' in the order of their seats.
    let people: Vec<_> = view.state.host.iter().chain(view.state.guests.iter()).collect();
    let mine = people.iter().find(|person| person.id == view.state.you).copied();
    let services = std::iter::once(provider_of(mine))
        .chain(
            people
                .iter()
                .filter(|person| person.id != view.state.you)
                .map(|person| provider_of(Some(person))),
        )
        .collect::<Vec<_>>()
        .join("-");
    log::info!(
        target: "orca::pod",
        "pod over after {} s, {services}, {corrections} corrections",
        elapsed.as_secs()
    );
    let mut readings = running.drift.lock().map(|r| r.clone()).unwrap_or_default();
    orca_diag::usage::count(|counts| {
        counts.pods.push(orca_diag::usage::PodCount {
            role: if host { "host" } else { "guest" }.to_owned(),
            services,
            minutes: orca_diag::usage::minutes(
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            ),
            corrections,
            median_drift_ms: orca_diag::usage::median_drift(&mut readings),
        });
    });
}
#[cfg(test)]
mod tests {
    use super::{
        CatalogError, FindFailure, MATCHES_SPOTIFY, MATCHES_TIDAL, forget_matches, lookup_error,
    };
    use orca_players::attach::AttachError;

    #[test]
    fn a_player_that_is_starting_has_not_said_no() {
        // What Spotify's page answered in its first five seconds on 2026-12-15, and the like.
        for error in [
            AttachError::Closed,
            AttachError::Wrong("another page".into()),
            AttachError::Timeout,
            AttachError::Page("TypeError: Cannot read properties of null".into()),
            AttachError::Refused("the services of the app were not found".into()),
            AttachError::Refused("the catalog service of the app was not found".into()),
            AttachError::Refused("the store of the app was not found".into()),
            AttachError::Refused("the page's service was not found".into()),
            AttachError::Refused("Spotify did not answer the search".into()),
        ] {
            assert!(lookup_error(&error).passes(), "{error} has to be asked again");
        }
    }

    #[test]
    fn an_answer_of_an_unknown_shape_is_an_end() {
        for error in [
            AttachError::Refused(
                "the services of the app have a shape this version of Orca does not know".into(),
            ),
            AttachError::Refused("a question this script does not know".into()),
            AttachError::Protocol("no result".into()),
        ] {
            assert!(!lookup_error(&error).passes(), "{error} is not asked again");
        }
    }

    /// Asks the players that run on this machine with their debugging ports, with no sign-in
    /// and no development credentials: a search in each, and each side's version of the
    /// other's first hit. Nothing is played.
    /// `cargo test -p orca-desktop --lib live_players_catalogs -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "asks the Spotify and TIDAL that run on this machine"]
    async fn live_players_catalogs() {
        use std::sync::Arc;
        use std::time::Instant;

        use orca_catalog::{Catalog, PageCatalog, Resolver};
        use orca_protocol::ProviderKind;

        let page = |kind| -> Arc<dyn Catalog> {
            Arc::new(PageCatalog::new(kind, super::ask_player(kind)).expect("a real provider"))
        };
        for (here, there) in [
            (ProviderKind::Tidal, ProviderKind::Spotify),
            (ProviderKind::Spotify, ProviderKind::Tidal),
        ] {
            let began = Instant::now();
            let found = page(here).search("C418 Dog", 5).await.expect("the search");
            let search_ms = began.elapsed().as_millis();
            let first = found.first().expect("a hit");
            let began = Instant::now();
            let report = Resolver::new(page(there)).resolve_detailed(&first.track).await;
            println!(
                "LIVE {here:?}: {} hits in {search_ms} ms, first {:?} ({} ms, isrc {:?}); on \
                 {there:?}: {:?} by {:?} id {:?} in {} ms",
                found.len(),
                first.track.title,
                first.track.duration_ms,
                first.track.isrc,
                report.resolution.availability,
                report.source,
                report.resolution.found.as_ref().and_then(|t| t.id_in(there)),
                began.elapsed().as_millis(),
            );
        }
    }

    #[test]
    fn a_refusal_by_the_service_is_told_apart_from_a_failure() {
        assert_eq!(FindFailure::from(CatalogError::Status(403)), FindFailure::Refused);
        assert_eq!(FindFailure::from(CatalogError::Auth("no".into())), FindFailure::Refused);
        assert!(matches!(FindFailure::from(CatalogError::Status(500)), FindFailure::Failed { .. }));
    }

    #[test]
    fn forgetting_removes_the_match_files_and_nothing_else() {
        let folder = std::env::temp_dir().join(format!("orca-forget-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let other = folder.join("mute-notes.json");
        for name in [MATCHES_SPOTIFY, MATCHES_TIDAL] {
            std::fs::write(folder.join(name), "{}").expect("a match file");
        }
        std::fs::write(&other, "{}").expect("another file");

        assert_eq!(forget_matches(&folder).expect("the files go"), 2);
        assert!(other.exists());
        assert_eq!(forget_matches(&folder).expect("nothing left is no failure"), 0);

        std::fs::remove_file(&other).expect("the other file goes");
        std::fs::remove_dir(&folder).expect("the folder goes");
    }

    /// The listener stays signed in to SoundCloud (decision 0026): the browser profile of its
    /// window is a folder beside Orca's data that "Clear matches" never touches, and that is the
    /// same folder on every start, restart and update.
    #[test]
    fn clearing_matches_leaves_the_kept_browser_profiles_alone() {
        let folder = std::env::temp_dir().join(format!("orca-profiles-{}", std::process::id()));
        let profile = folder.join("soundcloud");
        std::fs::create_dir_all(&profile).expect("a profile folder");
        let cookies = profile.join("Cookies");
        std::fs::write(&cookies, "kept").expect("a file of the profile");
        std::fs::write(folder.join(super::MATCHES_SOUNDCLOUD), "{}").expect("a match file");

        assert_eq!(forget_matches(&folder).expect("the match file goes"), 1);
        assert_eq!(std::fs::read_to_string(&cookies).expect("still there"), "kept");

        // Its place is a fixed one: not in the temporary folder, and the same on each call, which
        // is what a restart of Orca or of the player asks for again.
        let first = orca_players::attach::web_profile(orca_protocol::ProviderKind::SoundCloud);
        let again = orca_players::attach::web_profile(orca_protocol::ProviderKind::SoundCloud);
        assert_eq!(first, again);
        if let Some(path) = first {
            assert!(
                path.ends_with("org.watchthelight.orca/soundcloud")
                    || path.ends_with("org.watchthelight.orca\\soundcloud")
            );
            assert!(!path.starts_with(std::env::temp_dir()));
        }

        std::fs::remove_file(&cookies).expect("the file goes");
        std::fs::remove_dir(&profile).expect("the profile folder goes");
        std::fs::remove_dir(&folder).expect("the folder goes");
    }
}

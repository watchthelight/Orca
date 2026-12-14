// <wtl> project: orca | file: apps/desktop/src-tauri/src/friends.rs | author: watchthelight </wtl>
//! Friends, online status, listed Pods and time together in the shell
//! (docs/decisions/0014-friends-presence-and-listed-pods.md). Nothing here talks to the report
//! service until the person turns friends on in Settings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use orca_engine::{Command, PodView, Role, Stage};
use orca_friends::{
    FriendCode, Friends as Listed, FriendsError, Identity, KeyStore, Ledger, LedgerFile, ListedPod,
    Listing, Me, OrcaId, Service, Together,
};
use orca_protocol::{PlayState, Presence, ProviderKind};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::pod::{Pods, cache_folder};

/// How often time together is counted.
const TICK: Duration = Duration::from_secs(15);
/// How often the service hears that this person is still here: well inside its 150 s.
const HERE_EVERY: Duration = Duration::from_secs(60);
/// Seats in a Pod.
const SEATS: u8 = orca_protocol::SEATS as u8;

/// What the person chose, kept in `friends.json` in Orca's data folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    on: bool,
    show_online: bool,
    list_pod: bool,
    name: String,
    hue: u16,
}

/// What the page shows in Settings.
#[derive(Clone, Debug, Serialize)]
pub struct FriendsState {
    pub on: bool,
    pub show_online: bool,
    pub list_pod: bool,
    /// The Orca id, once one was made.
    pub id: Option<String>,
    /// Whether the person ever made the choice, on or off: the choice is kept in a file of its
    /// own from the first time. The intro shows a choice as made only when it was made.
    pub chosen: bool,
}

/// One friend and the time spent together, as this computer counted it.
#[derive(Clone, Debug, Serialize)]
pub struct FriendRow {
    #[serde(flatten)]
    pub friend: orca_friends::Friend,
    pub together: Option<Together>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FriendsPage {
    pub friends: Vec<FriendRow>,
    pub incoming: Vec<orca_friends::Person>,
    pub outgoing: Vec<orca_friends::Person>,
}

/// Why a request did not work, as a word the page turns into a sentence.
fn reason(error: &FriendsError) -> String {
    match error {
        FriendsError::Network => "network".into(),
        FriendsError::Refused { status: 404, .. } => "not_found".into(),
        FriendsError::Refused { status: 400, error } if error.contains("own code") => {
            "own_code".into()
        }
        FriendsError::Refused { status: 409, error } if error.contains("full") => "full".into(),
        FriendsError::Refused { status: 429, .. } => "busy".into(),
        FriendsError::Refused { status, .. } => format!("refused_{status}"),
        FriendsError::Store(_) | FriendsError::Random => "store".into(),
        FriendsError::BadAnswer => "bad_answer".into(),
    }
}

/// Counts what happens in the current Pod.
#[derive(Debug, Default)]
struct Counting {
    pod: Option<String>,
    /// The ids already counted as sharing this Pod.
    met: BTreeSet<OrcaId>,
    item: Option<String>,
    last: Option<Instant>,
}

#[derive(Debug, Default)]
struct Inner {
    settings: Settings,
    identity: Option<Arc<Identity>>,
    service: Option<Service>,
    ledger: Ledger,
    counting: Counting,
    /// The listing last told to the service, to tell it again at once when it changes.
    told: Option<Option<(String, u8)>>,
    told_at: Option<Instant>,
}

/// The friends part of this window.
#[derive(Debug, Default)]
pub struct Friends {
    inner: Mutex<Inner>,
    folder: Mutex<Option<PathBuf>>,
}

/// A key store in a plain file, for development copies that must not touch the Windows
/// Credential Manager (`ORCA_DEV_ACCOUNTS=off`).
#[derive(Debug)]
struct DevKeyStore(PathBuf);

impl KeyStore for DevKeyStore {
    fn load(&self) -> Result<Option<[u8; 32]>, FriendsError> {
        let Ok(text) = std::fs::read_to_string(&self.0) else { return Ok(None) };
        Ok(OrcaId::parse(text.trim()).map(|id| id.0))
    }
    fn save(&self, seed: &[u8; 32]) -> Result<(), FriendsError> {
        std::fs::write(&self.0, OrcaId(*seed).hex()).map_err(|e| FriendsError::Store(e.to_string()))
    }
    fn clear(&self) -> Result<(), FriendsError> {
        match std::fs::remove_file(&self.0) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(FriendsError::Store(e.to_string())),
        }
    }
}

fn key_store(folder: Option<&Path>) -> Box<dyn KeyStore> {
    if crate::pod::dev_quiet_accounts()
        && let Some(folder) = folder
    {
        return Box::new(DevKeyStore(folder.join("dev-identity.hex")));
    }
    #[cfg(windows)]
    {
        Box::new(orca_friends::WindowsKeyStore)
    }
    #[cfg(not(windows))]
    {
        Box::new(orca_friends::MemoryKeyStore::default())
    }
}

/// A development build's own folder for the id, the choices and the counts, so that two test
/// copies on one computer are two people: `ORCA_DEV_FRIENDS_DIR`.
fn dev_folder() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("ORCA_DEV_FRIENDS_DIR") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).ok()?;
        return Some(dir);
    }
    None
}

/// The service's address: the real one, or in a development build `ORCA_DEV_FRIENDS_AT`.
fn service_base() -> String {
    #[cfg(debug_assertions)]
    if let Ok(at) = std::env::var("ORCA_DEV_FRIENDS_AT") {
        return at;
    }
    format!("https://{}", orca_friends::HOST)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn provider_word(provider: ProviderKind) -> &'static str {
    match provider {
        ProviderKind::Spotify => "spotify",
        ProviderKind::Tidal => "tidal",
        ProviderKind::Simulated => "simulated",
        _ => "other",
    }
}

impl Friends {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder(&self) -> Option<PathBuf> {
        self.folder.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Reads what was kept. Called once when the window starts.
    pub fn open(&self, app: &AppHandle) {
        let folder = dev_folder().or_else(|| cache_folder(app));
        let settings: Settings = folder
            .as_ref()
            .and_then(|dir| std::fs::read(dir.join("friends.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let ledger =
            folder.as_deref().map(|dir| LedgerFile::in_folder(dir).read()).unwrap_or_default();
        {
            let mut inner = self.lock();
            inner.settings = settings;
            inner.ledger = ledger;
        }
        *self.folder.lock().unwrap_or_else(PoisonError::into_inner) = folder;
    }

    fn save_settings(&self, settings: &Settings) {
        if let Some(folder) = self.folder()
            && let Ok(bytes) = serde_json::to_vec_pretty(settings)
        {
            let _ = std::fs::write(folder.join("friends.json"), bytes);
        }
    }

    /// The id, made now when there is none yet.
    fn identity(&self) -> Result<Arc<Identity>, String> {
        if let Some(identity) = self.lock().identity.clone() {
            return Ok(identity);
        }
        let store = key_store(self.folder().as_deref());
        let made = Arc::new(orca_friends::load_or_make(store.as_ref()).map_err(|e| reason(&e))?);
        self.lock().identity = Some(Arc::clone(&made));
        Ok(made)
    }

    /// The id without making one: kept, or `None`.
    fn kept_id(&self) -> Option<OrcaId> {
        if let Some(identity) = &self.lock().identity {
            return Some(identity.id());
        }
        let store = key_store(self.folder().as_deref());
        store.load().ok().flatten().map(|seed| Identity::from_seed(seed).id())
    }

    fn service(&self) -> Result<Service, String> {
        if !self.lock().settings.on {
            return Err("off".into());
        }
        if let Some(service) = self.lock().service.clone() {
            return Ok(service);
        }
        let made = Service::at(&service_base(), self.identity()?).map_err(|e| reason(&e))?;
        self.lock().service = Some(made.clone());
        Ok(made)
    }

    /// The Orca id to tell the others in a Pod: only while friends are on.
    pub fn pod_id(&self) -> Option<String> {
        if !self.lock().settings.on {
            return None;
        }
        self.identity().ok().map(|identity| identity.id().hex())
    }

    pub fn state(&self) -> FriendsState {
        let settings = self.lock().settings.clone();
        FriendsState {
            on: settings.on,
            show_online: settings.show_online,
            list_pod: settings.list_pod,
            id: if settings.on { self.kept_id().map(|id| id.hex()) } else { None },
            chosen: settings.on
                || self.folder().is_some_and(|folder| folder.join("friends.json").is_file()),
        }
    }

    /// Changes the choices and tells the service: the profile when friends are on, and that
    /// this person is not online or hosting any more when a choice was taken back.
    pub async fn set(
        &self,
        app: &AppHandle,
        on: bool,
        show_online: bool,
        list_pod: bool,
        name: String,
        hue: u16,
    ) -> Result<FriendsState, String> {
        let was_on = self.lock().settings.on;
        let settings = Settings {
            on,
            show_online: on && show_online,
            list_pod: on && list_pod,
            name: name.trim().chars().take(40).collect(),
            hue: hue % 360,
        };
        if on || was_on {
            // Turning off still tells the service, once, that this person is not online.
            self.lock().settings.on = true;
            let told = async {
                let service = self.service()?;
                let me = Me {
                    name: if settings.name.is_empty() {
                        "Orca listener".into()
                    } else {
                        settings.name.clone()
                    },
                    hue: settings.hue,
                    picture: crate::avatar::saved_avatar(app),
                    show_online: settings.show_online,
                };
                service.put_me(&me).await.map_err(|e| reason(&e))?;
                let listing = if settings.list_pod { self.listing(app).await } else { None };
                service.here(listing.as_ref()).await.map_err(|e| reason(&e))
            }
            .await;
            if let Err(error) = told {
                self.lock().settings.on = was_on;
                return Err(error);
            }
        }
        {
            let mut inner = self.lock();
            inner.settings = settings.clone();
            inner.told = None;
            inner.told_at = Some(Instant::now());
        }
        self.save_settings(&settings);
        Ok(self.state())
    }

    /// Deletes everything the service holds about this id, the id itself and the counts of time
    /// together. Friends are off afterwards.
    pub async fn forget(&self) -> Result<(), String> {
        let was_on = self.lock().settings.on;
        if self.kept_id().is_some() {
            self.lock().settings.on = true;
            let service = self.service();
            self.lock().settings.on = was_on;
            match service?.forget_me().await {
                Ok(()) | Err(FriendsError::Refused { status: 404, .. }) => {}
                Err(error) => return Err(reason(&error)),
            }
        }
        key_store(self.folder().as_deref()).clear().map_err(|e| reason(&e))?;
        let settings = {
            let mut inner = self.lock();
            inner.identity = None;
            inner.service = None;
            inner.ledger = Ledger::default();
            inner.settings = Settings {
                on: false,
                show_online: false,
                list_pod: false,
                ..inner.settings.clone()
            };
            inner.settings.clone()
        };
        self.save_settings(&settings);
        if let Some(folder) = self.folder() {
            let _ = std::fs::remove_file(folder.join("together.json"));
        }
        Ok(())
    }

    pub async fn list(&self) -> Result<FriendsPage, String> {
        let Listed { friends, incoming, outgoing } =
            self.service()?.friends().await.map_err(|e| reason(&e))?;
        let inner = self.lock();
        let friends = friends
            .into_iter()
            .map(|friend| {
                let together =
                    OrcaId::parse(&friend.person.id).and_then(|id| inner.ledger.get(id).cloned());
                FriendRow { friend, together }
            })
            .collect();
        Ok(FriendsPage { friends, incoming, outgoing })
    }

    pub async fn code(&self) -> Result<FriendCode, String> {
        self.service()?.new_code().await.map_err(|e| reason(&e))
    }

    /// Asks to be friends, and says whether a request went out or the two are friends.
    pub async fn ask(
        &self,
        code: Option<String>,
        id: Option<String>,
    ) -> Result<orca_friends::Asked, String> {
        let service = self.service()?;
        match (code, id.as_deref().and_then(OrcaId::parse)) {
            (Some(code), _) => service.ask_by_code(&code).await,
            (None, Some(id)) => service.ask_by_id(id).await,
            (None, None) => return Err("not_found".into()),
        }
        .map_err(|e| reason(&e))
    }

    pub async fn answer(&self, id: &str, accept: bool) -> Result<(), String> {
        let id = OrcaId::parse(id).ok_or("not_found")?;
        self.service()?.answer(id, accept).await.map_err(|e| reason(&e))
    }

    pub async fn remove(&self, id: &str) -> Result<(), String> {
        let id = OrcaId::parse(id).ok_or("not_found")?;
        self.service()?.unfriend(id).await.map_err(|e| reason(&e))
    }

    pub async fn picture(&self, id: &str) -> Result<Vec<u8>, String> {
        let id = OrcaId::parse(id).ok_or("not_found")?;
        Ok(self.service()?.picture(id).await.map_err(|e| reason(&e))?.unwrap_or_default())
    }

    pub async fn listed(&self) -> Result<Vec<ListedPod>, String> {
        self.service()?.listed().await.map_err(|e| reason(&e))
    }

    pub async fn ask_to_join(&self, host: &str) -> Result<String, String> {
        let host = OrcaId::parse(host).ok_or("not_found")?;
        self.service()?.ask_to_join(host).await.map_err(|e| reason(&e))
    }

    /// The listing of the Pod this window hosts, while it is open and has a link.
    async fn listing(&self, app: &AppHandle) -> Option<Listing> {
        let view = app.state::<Pods>().view().await?;
        listing_of(&view)
    }

    /// Called when a Pod ends: a listed Pod comes off the list at once, not at the next tick.
    pub async fn pod_closed(&self, app: &AppHandle) {
        self.tick(app).await;
    }

    /// One tick: count time together and, when due, tell the service this person is here.
    async fn tick(&self, app: &AppHandle) {
        let view = app.state::<Pods>().view().await;
        self.count(view.as_ref());
        let settings = self.lock().settings.clone();
        if !settings.on {
            return;
        }
        let listing = if settings.list_pod { view.as_ref().and_then(listing_of) } else { None };
        // A listed Pod asks the host before anyone comes in, also with the link.
        if listing.is_some() && view.as_ref().is_some_and(|v| !v.state.confirm_everyone) {
            let _ = app.state::<Pods>().command(Command::ConfirmEveryone { on: true }).await;
        }
        let shape = listing.as_ref().map(|l| (l.invitation.clone(), l.people));
        let due = {
            let inner = self.lock();
            inner.told.as_ref() != Some(&shape)
                || inner.told_at.is_none_or(|at| at.elapsed() >= HERE_EVERY)
        };
        if !due {
            return;
        }
        let Ok(service) = self.service() else { return };
        match service.here(listing.as_ref()).await {
            Ok(()) => {
                let mut inner = self.lock();
                inner.told = Some(shape);
                inner.told_at = Some(Instant::now());
            }
            Err(error) => {
                log::debug!(target: "orca::friends", "here not told: {error}");
                self.lock().told_at = Some(Instant::now());
            }
        }
    }

    /// Adds the time since the last tick to everyone in the Pod who has an Orca id, while
    /// something plays.
    fn count(&self, view: Option<&PodView>) {
        let now = Instant::now();
        let mut inner = self.lock();
        let open = view.filter(|v| v.state.stage == Stage::Open && v.state.over.is_none());
        let Some(view) = open else {
            inner.counting = Counting::default();
            return;
        };
        let state = &view.state;
        let pod = state.pod.as_ref().map(|id| format!("{id:?}"));
        if inner.counting.pod != pod {
            inner.counting = Counting { pod, ..Counting::default() };
        }
        let others: BTreeMap<OrcaId, ()> = state
            .host
            .iter()
            .chain(state.guests.iter())
            .filter(|p| p.id != state.you && p.presence == Presence::Here)
            .filter_map(|p| p.profile.orca_id.as_deref().and_then(OrcaId::parse))
            .map(|id| (id, ()))
            .collect();
        let playing = state.playback.timeline.state == PlayState::Playing;
        let item = state.playback.timeline.item.map(|id| format!("{id:?}"));
        let new_track = playing && item.is_some() && inner.counting.item != item;
        if playing {
            inner.counting.item = item;
        }
        let elapsed = inner
            .counting
            .last
            .map_or(0, |last| now.duration_since(last).min(TICK * 2).as_millis() as u64);
        inner.counting.last = Some(now);
        if others.is_empty() {
            return;
        }
        let at = now_ms();
        let listened = if playing { elapsed } else { 0 };
        for id in others.keys() {
            let first = inner.counting.met.insert(*id);
            inner.ledger.add(*id, listened, u32::from(new_track), first, at);
        }
        let ledger = inner.ledger.clone();
        drop(inner);
        if let Some(folder) = self.folder()
            && let Err(error) = LedgerFile::in_folder(&folder).write(&ledger)
        {
            log::debug!(target: "orca::friends", "time together not kept: {error}");
        }
    }
}

fn listing_of(view: &PodView) -> Option<Listing> {
    let state = &view.state;
    if state.role != Role::Host || state.stage != Stage::Open || state.over.is_some() {
        return None;
    }
    let invitation = state.invitation.as_ref()?.link.clone()?;
    let people = 1 + state.guests.iter().filter(|g| g.presence != Presence::Gone).count();
    Some(Listing {
        invitation,
        provider: provider_word(state.player.provider).into(),
        people: u8::try_from(people).unwrap_or(SEATS).min(SEATS),
        seats: SEATS,
    })
}

/// Runs for as long as the window does.
pub async fn run(app: AppHandle) {
    loop {
        app.state::<Friends>().tick(&app).await;
        tokio::time::sleep(TICK).await;
    }
}

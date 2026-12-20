// <wtl> project: orca | file: crates/app/src/friends.rs | author: watchthelight </wtl>
//! Friends, online status, listed Pods and time together in the shell
//! (docs/decisions/0014-friends-presence-and-listed-pods.md). Nothing here talks to the report
//! service until the person turns friends on in Settings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::app::App;
use crate::pod::cache_folder;
use orca_engine::{Command, PodView, Role, Stage};
use orca_friends::{
    FriendCode, Friends as Listed, FriendsError, Identity, KeyStore, Ledger, LedgerFile, ListedPod,
    Listing, Me, OrcaId, Service, SharedStats, Together,
};
use orca_protocol::{PlayState, Presence, ProviderKind};
use serde::{Deserialize, Serialize};

/// How often time together is counted.
const TICK: Duration = Duration::from_secs(15);
/// How often the service hears that this person is still here: well inside its 150 s.
const HERE_EVERY: Duration = Duration::from_secs(60);
/// How often the running totals of Pods go to the service, with shared stats on.
const SEND_EVERY: Duration = Duration::from_secs(120);
/// Seats in a Pod.
const SEATS: u8 = orca_protocol::SEATS as u8;

/// What the person chose, kept in `friends.json` in Orca's data folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    on: bool,
    show_online: bool,
    list_pod: bool,
    hue: u16,
    /// "Keep our time together" (2.1), off until turned on.
    share_stats: bool,
}

/// What the page shows in Settings.
#[derive(Clone, Debug, Serialize)]
pub struct FriendsState {
    pub on: bool,
    pub show_online: bool,
    pub list_pod: bool,
    pub share_stats: bool,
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
    /// Days in a row together and songs both loved, as this computer counted them.
    pub local_streak: u32,
    pub local_loved: u32,
}

/// One friend's page: what the service keeps when both share stats, and what this computer
/// counted, which shows when they do not.
#[derive(Clone, Debug, Serialize)]
pub struct FriendStats {
    pub shared: Option<SharedStats>,
    pub local: Option<Together>,
    /// From this computer's count: days in a row now, the longest run, songs both loved.
    pub local_streak: u32,
    pub local_longest: u32,
    pub local_loved: u32,
}

/// The header of the Friends tab: own Pod time this month and the friend of the month, from
/// the service when shared stats are on and it answered, else from this computer.
#[derive(Clone, Debug, Serialize)]
pub struct FriendsSummary {
    pub month: String,
    pub pod_ms: u64,
    pub most: Option<MostWith>,
    /// Whether the numbers are this computer's own count.
    pub local: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct MostWith {
    pub id: String,
    /// The name as the friends list has it; empty when the friend is not in it.
    pub name: String,
    pub ms: u64,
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
    /// When the running totals last went to the service.
    sent_at: Option<Instant>,
    /// The friends list as last read, to name the friend of the month.
    names: BTreeMap<String, String>,
}

/// The friends part of this window.
#[derive(Debug, Default)]
pub struct Friends {
    inner: Mutex<Inner>,
    // Serialize profile changes, renewals and unlisting. Take the Pod snapshot
    // inside the gate so an older heartbeat cannot follow a successful close.
    presence: tokio::sync::Mutex<()>,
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

/// YYYY-MM-DD in UTC for a time in milliseconds since 1970.
fn day_of(ms: u64) -> String {
    let days = (ms / 86_400_000) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// YYYY-MM in UTC for a time in milliseconds since 1970.
fn month_of(ms: u64) -> String {
    day_of(ms)[..7].to_owned()
}

fn provider_word(provider: ProviderKind) -> &'static str {
    match provider {
        ProviderKind::Spotify => "spotify",
        ProviderKind::Tidal => "tidal",
        ProviderKind::YoutubeMusic => "youtube_music",
        ProviderKind::Qobuz => "qobuz",
        ProviderKind::AppleMusic => "apple_music",
        ProviderKind::SoundCloud => "soundcloud",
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
    pub fn open(&self, app: &App) {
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
            share_stats: settings.share_stats,
            id: if settings.on { self.kept_id().map(|id| id.hex()) } else { None },
            chosen: settings.on
                || self.folder().is_some_and(|folder| folder.join("friends.json").is_file()),
        }
    }

    /// Changes the choices and tells the service: the profile when friends are on, and that
    /// this person is not online or hosting any more when a choice was taken back.
    // Each choice is its own argument, as the page sends them.
    #[allow(clippy::too_many_arguments)]
    pub async fn set(
        &self,
        app: &App,
        on: bool,
        show_online: bool,
        list_pod: bool,
        share_stats: Option<bool>,
        name: String,
        hue: u16,
    ) -> Result<FriendsState, String> {
        let _presence = self.presence.lock().await;
        let (was_on, was_sharing) = {
            let inner = self.lock();
            (inner.settings.on, inner.settings.share_stats)
        };
        // A page that does not say keeps the choice as it was.
        let share_stats = on && share_stats.unwrap_or(was_sharing);
        let settings = Settings {
            on,
            show_online: on && show_online,
            list_pod: on && list_pod,
            hue: hue % 360,
            share_stats,
        };
        if on || was_on {
            // Turning off still tells the service, once, that this person is not online.
            self.lock().settings.on = true;
            let told = async {
                let service = self.service()?;
                // A signed-in Liminal name belongs only in the outgoing profile.
                let name: String = app.profile_name(&name).trim().chars().take(40).collect();
                let me = Me {
                    name: if name.is_empty() { "Orca listener".into() } else { name },
                    hue: settings.hue,
                    picture: crate::avatar::saved_avatar(app),
                    show_online: settings.show_online,
                    share_stats: settings.share_stats,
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
            if settings.share_stats && !was_sharing {
                // Turned on: the recent Pods and the counts from before go to the service.
                inner.ledger.send_all_again();
                inner.sent_at = None;
            }
        }
        self.save_settings(&settings);
        self.keep_ledger();
        Ok(self.state())
    }

    /// Deletes everything the service holds about this id, the id itself and the counts of time
    /// together. Friends are off afterwards.
    pub async fn forget(&self) -> Result<(), String> {
        let _presence = self.presence.lock().await;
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
                share_stats: false,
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
        let mut inner = self.lock();
        inner.names =
            friends.iter().map(|f| (f.person.id.clone(), f.person.name.clone())).collect();
        let friends = friends
            .into_iter()
            .map(|friend| {
                let together =
                    OrcaId::parse(&friend.person.id).and_then(|id| inner.ledger.get(id).cloned());
                let today = day_of(now_ms());
                let (local_streak, local_loved) =
                    together.as_ref().map_or((0, 0), |t| (t.streaks(&today).0, t.loved_count()));
                FriendRow { friend, together, local_streak, local_loved }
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

    /// Ends a friendship. The service deletes the time the two kept together, for both, and
    /// this computer forgets its own count of it.
    pub async fn remove(&self, id: &str) -> Result<(), String> {
        let id = OrcaId::parse(id).ok_or("not_found")?;
        self.service()?.unfriend(id).await.map_err(|e| reason(&e))?;
        self.lock().ledger.forget(Some(id));
        self.keep_ledger();
        Ok(())
    }

    /// One friend's page: the service's numbers when both share stats, and this computer's.
    pub async fn stats(&self, id: &str) -> Result<FriendStats, String> {
        let id = OrcaId::parse(id).ok_or("not_found")?;
        let local = self.lock().ledger.get(id).cloned();
        let sharing = self.lock().settings.share_stats;
        let shared = if sharing {
            match self.service()?.stats(id).await {
                Ok(stats) if stats.shared => Some(stats),
                Ok(_) | Err(FriendsError::Network) => None,
                Err(error) => return Err(reason(&error)),
            }
        } else {
            None
        };
        let (local_streak, local_longest) =
            local.as_ref().map_or((0, 0), |t| t.streaks(&day_of(now_ms())));
        let local_loved = local.as_ref().map_or(0, Together::loved_count);
        Ok(FriendStats { shared, local, local_streak, local_longest, local_loved })
    }

    /// The header: this month's Pod time and the friend of the month.
    pub async fn summary(&self) -> Result<FriendsSummary, String> {
        let month = month_of(now_ms());
        let (sharing, local_ms, local_most) = {
            let inner = self.lock();
            (
                inner.settings.share_stats,
                inner.ledger.month_ms(&month),
                inner.ledger.most_in(&month),
            )
        };
        if sharing && let Ok(summary) = self.service()?.summary(&month).await {
            return Ok(FriendsSummary {
                month,
                // The service has every computer's report once it took them; this one's own
                // count can be ahead of the last report.
                pod_ms: summary.pod_ms.max(local_ms),
                most: summary.most.map(|most| MostWith {
                    id: most.person.id,
                    name: most.person.name,
                    ms: most.ms,
                }),
                local: false,
            });
        }
        let names = self.lock().names.clone();
        Ok(FriendsSummary {
            month,
            pod_ms: local_ms,
            most: local_most.map(|(id, ms)| MostWith {
                name: names.get(&id.hex()).cloned().unwrap_or_default(),
                id: id.hex(),
                ms,
            }),
            local: true,
        })
    }

    fn keep_ledger(&self) {
        let ledger = self.lock().ledger.clone();
        if let Some(folder) = self.folder()
            && let Err(error) = LedgerFile::in_folder(&folder).write(&ledger)
        {
            log::debug!(target: "orca::friends", "time together not kept: {error}");
        }
    }

    /// Sends the running totals that changed, and once the counts from before 2.1, while shared
    /// stats are on. Every two minutes, and when a Pod ends.
    async fn send_totals(&self, now: bool) {
        let (sharing, due) = {
            let inner = self.lock();
            (
                inner.settings.on && inner.settings.share_stats,
                now || inner.sent_at.is_none_or(|at| at.elapsed() >= SEND_EVERY),
            )
        };
        if !sharing || !due {
            return;
        }
        let Ok(service) = self.service() else { return };
        self.lock().sent_at = Some(Instant::now());
        let (imported, rows, unsent) = {
            let inner = self.lock();
            (inner.ledger.imported(), inner.ledger.import_rows(), inner.ledger.unsent())
        };
        if !imported {
            match service.import(&rows).await {
                Ok(()) => self.lock().ledger.set_imported(),
                Err(error) => {
                    log::debug!(target: "orca::friends", "counts from before not sent: {error}");
                    return;
                }
            }
        }
        for batch in unsent.chunks(orca_friends::IMPORT_AT_ONCE) {
            match service.together(batch).await {
                Ok(()) => self.lock().ledger.sent(batch),
                Err(error) => {
                    log::debug!(target: "orca::friends", "time together not sent: {error}");
                    break;
                }
            }
        }
        self.keep_ledger();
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
    async fn listing(&self, app: &App) -> Option<Listing> {
        let view = app.pods().view().await?;
        listing_of(&view)
    }

    /// Called when a Pod ends: a listed Pod comes off the list at once, not at the next tick,
    /// and the Pod's last totals go to the service.
    pub async fn pod_closed(&self, app: &App) {
        self.publish_presence(app).await;
        self.send_totals(true).await;
    }

    /// One tick: count time together and, when due, tell the service this person is here.
    async fn publish_presence(&self, app: &App) {
        let _presence = self.presence.lock().await;
        let view = app.pods().view().await;
        self.count(view.as_ref());
        let settings = self.lock().settings.clone();
        if !settings.on {
            return;
        }
        let listing = if settings.list_pod { view.as_ref().and_then(listing_of) } else { None };
        // A listed Pod asks the host before anyone comes in, also with the link.
        if listing.is_some() && view.as_ref().is_some_and(|v| !v.state.confirm_everyone) {
            let _ = app.pods().command(Command::ConfirmEveryone { on: true }).await;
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
        // A timeout can also mean that the write succeeded but its reply
        // was lost. Reconcile even when the next shape matches the old one.
        self.lock().told = None;
        match service.here(listing.as_ref()).await {
            Ok(()) => {
                let mut inner = self.lock();
                inner.told = Some(shape);
                inner.told_at = Some(Instant::now());
            }
            Err(error) => {
                log::debug!(target: "orca::friends", "here not told: {error}");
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
        let key = state
            .pod
            .as_ref()
            .and_then(|id| serde_json::to_string(id).ok())
            .map(|text| orca_friends::pod_key(&text));
        if inner.counting.pod != pod {
            inner.counting = Counting { pod, ..Counting::default() };
        }
        // Everyone else here with an Orca id, and their seat, to read their reactions.
        let others: BTreeMap<OrcaId, orca_protocol::ParticipantId> = state
            .host
            .iter()
            .chain(state.guests.iter())
            .filter(|p| p.id != state.you && p.presence == Presence::Here)
            .filter_map(|p| Some((p.profile.orca_id.as_deref().and_then(OrcaId::parse)?, p.id)))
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
        let at = now_ms();
        let listened = if playing { elapsed } else { 0 };
        // The Pod's running totals: own time, time with each person, and the track that played.
        let playing_now = view.state.queue.current.as_ref().map(|item| {
            let track = &item.track;
            let artist = track.artists.first().map(String::as_str).unwrap_or("");
            (
                orca_friends::track_key(track.isrc.as_deref(), &track.title, artist),
                track.title.clone(),
                artist.to_owned(),
            )
        });
        if let Some(key) = key.as_deref()
            && listened > 0
        {
            let ids: Vec<OrcaId> = others.keys().copied().collect();
            let track = playing_now.as_ref().map(|(k, t, a)| (k.as_str(), t.as_str(), a.as_str()));
            inner.ledger.tally(key, &month_of(at), at, listened, &ids, track);
            let today = day_of(at);
            // A song both loved: this side and the other gave the current item a love.
            let loves = state.queue.current.as_ref().map_or(&[][..], |item| &item.reactions[..]);
            let loved_by = |who| {
                loves.iter().any(|r| r.who == who && r.reaction == orca_protocol::Reaction::Love)
            };
            for (id, seat) in &others {
                inner.ledger.day_with(key, *id, &today);
                if loved_by(state.you)
                    && loved_by(*seat)
                    && let Some((track, _, _)) = playing_now.as_ref()
                {
                    inner.ledger.loved_with(key, *id, track);
                }
            }
        }
        for id in others.keys() {
            let first = inner.counting.met.insert(*id);
            inner.ledger.add(*id, listened, u32::from(new_track), first, at);
        }
        let changed = listened > 0 || !others.is_empty();
        drop(inner);
        if changed {
            self.keep_ledger();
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
pub async fn run(app: App) {
    loop {
        app.friends().publish_presence(&app).await;
        app.friends().send_totals(false).await;
        tokio::time::sleep(TICK).await;
    }
}

#[cfg(test)]
mod tests {
    use super::{day_of, month_of};

    #[test]
    fn a_display_name_is_not_a_saved_friend_preference() {
        let settings: super::Settings =
            serde_json::from_str(r#"{"on":true,"name":"Temporary","show_online":true}"#)
                .expect("older preferences");
        let saved = serde_json::to_value(settings).expect("save");
        assert_eq!(saved["on"], true);
        assert_eq!(saved["show_online"], true);
        assert!(saved.get("name").is_none());
    }

    #[test]
    fn a_time_reads_as_its_utc_month() {
        assert_eq!(month_of(0), "1970-01");
        // 2024-02-29 12:00 UTC, a leap day.
        assert_eq!(month_of(1_709_208_000_000), "2024-02");
        // 2026-12-31 23:59:59 UTC and one second later.
        assert_eq!(month_of(1_798_761_599_000), "2026-12");
        assert_eq!(month_of(1_798_761_600_000), "2027-01");
        assert_eq!(day_of(1_709_208_000_000), "2024-02-29");
        assert_eq!(day_of(1_798_761_599_000), "2026-12-31");
    }
}

// <wtl> project: orca | file: apps/native/src/shell.rs | author: watchthelight </wtl>
//! What the window knows and what it does about it: `Shell` is the page's `App.svelte` in Rust.
//!
//! It holds the state the page held (which screen, the name, the Pod as last reported, what is
//! being asked) and moves it by the same rules: `handle` takes what other threads left in the
//! inbox, `activate` takes a control that was pressed, and every call to the shell library
//! goes out on the runtime and comes back as a message. Nothing here draws (that is
//! `scenes.rs`) and nothing waits for the shell, so the window never stops for it.
//!
//! Window requests (hide, show, compact, exit) are collected in `out` and given to the window
//! at the end of the event that made them, which also lets the rules be tested without one.

use std::sync::Arc;
use std::time::{Duration, Instant};

use orca_app::players::{Player, PlayerStatus, Presence};
use orca_app::pod::StartFailure;
use orca_app::{App, CloseAction, Event};
use orca_interface::field::Field;
use orca_interface::pod::PodView;
use orca_interface::screens::friends::{Friend, Friends, Hosting, Person};
use orca_interface::screens::intro::Intro;
use orca_interface::screens::pod::Panel;
use orca_interface::screens::pod::Telemetry;
use orca_interface::screens::pod::add::Tab;
use orca_interface::screens::pod::standing::Tuning;
use orca_interface::screens::pod::sync::Presets;
use orca_interface::screens::settings::Pane;
use orca_interface::screens::settings_panes::{Extra, Info, Month, Runtime, Update};
use orca_interface::transition::Crossing;
use orca_ui::window::Command;
use serde_json::{Value, json};

use crate::covers::Covers;
use crate::dev::Dev;
use crate::inbox::{Inbox, Msg};
use crate::store::{self, Owed, Store};
use crate::tray::Tray;
use crate::words::{self, Words};

/// How often the players are looked for while the window is on screen.
pub const LOOK_EVERY: Duration = Duration::from_millis(2500);
/// How long a Pod may take before the screen that asked says it waits (lib/motion.ts, WAIT_MS).
pub const WAIT: Duration = Duration::from_millis(180);
/// How long a line about something that did not work stays (pod/Pod.svelte, NOTICE_MS).
pub const NOTICE: Duration = Duration::from_millis(6000);
/// How often a new version is looked for (App.svelte, DAY_MS).
pub const DAY: Duration = Duration::from_secs(24 * 3600);
/// The compact player's size (src-tauri/src/compact.rs).
pub const COMPACT: (f32, f32) = (360.0, 160.0);
/// The least the full window may be (tauri.conf.json, minWidth and minHeight).
pub const LEAST: (f32, f32) = (880.0, 600.0);
/// How many seats a Pod has (`orca_protocol::SEATS`), for Discord's head count.
const SEATS: u8 = 8;

/// The screens outside a Pod that are chosen by a press (`screen` in App.svelte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Settings,
    Name,
    Join,
    Friends,
}

/// What the name was asked for, and so what follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Create,
    Join,
}

/// A Pod is being created or joined and the shell has not answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starting {
    Create,
    Join,
}

/// What the host looks at: the invitation, or the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Invite,
    Player,
}

/// A question the window asks and waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Quit,
    Link,
    Leave,
    Close,
    Remove,
    EndPodForUpdate,
    Installation,
    /// "Forget your Orca id?" in the friend settings (more_pages.rs).
    ForgetFriends,
}

/// What stands over the screen and takes the pointer first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Question(Ask),
    Crash,
    /// "Send logs", opened from Settings (more_logs.rs).
    Logs,
}

/// How long a value the person set is shown before the player's own is trusted again
/// (pod/Controls.svelte, 1500 ms).
pub const SCRUB_FOR: Duration = Duration::from_millis(1500);
/// The same for the sync settings (pod/SyncPanel.svelte, `SETTLE_MS`).
pub const SETTLE: Duration = Duration::from_millis(2500);
/// The least time between two volume requests while the knob moves (`VOLUME_EVERY_MS`).
pub const VOLUME_EVERY: Duration = Duration::from_millis(80);

/// The intro going from one page to another, and when it began.
#[derive(Clone, Copy, Debug)]
pub struct IntroMove {
    pub from: usize,
    pub to: usize,
    pub since: Instant,
}

/// A seek the person made, shown until the Pod's timeline has moved on
/// (pod/Controls.svelte, `scrub`).
#[derive(Clone, Copy, Debug)]
pub struct Scrub {
    pub ms: u64,
    pub until: Instant,
    pub generation: u64,
}

/// A volume the person set, shown until the player reports it (`level`).
#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub level: f32,
    pub until: Instant,
    /// What the player reported when the knob was first moved: a different report ends it.
    pub reported: Option<f64>,
}

/// The state of the window. Lives on the window's thread alone.
#[allow(missing_debug_implementations)]
pub struct Shell {
    pub core: App,
    pub inbox: Arc<Inbox>,
    pub store: Store,
    pub dev: Dev,
    pub covers: Covers,
    pub tray: Option<Tray>,
    /// The phone's panel (phone.rs).
    pub phone: crate::phone::Phone,
    /// Window requests made while the state moved.
    pub out: Vec<Command>,
    /// What the startup marks print (see `main`).
    pub marks: Arc<crate::marks::Marks>,

    // Which screen.
    pub screen: Screen,
    pub after: After,
    pub intro_owed: Owed,
    pub intro: Intro,
    pub pod_settings: bool,
    pub settings_pane: Pane,
    pub settings_from: Screen,
    pub menu_open: bool,
    /// The intro's page turning, for the pages that cross.
    pub intro_move: Option<IntroMove>,
    /// The panel that was open last, drawn while it goes out.
    pub last_panel: Option<Panel>,
    /// The dialog that was open last, drawn while it goes out.
    pub last_dialog: Option<(Overlay, Option<Words>)>,
    /// The screens on show, the one that is there and the ones that are leaving.
    pub screens: Crossing<u64>,
    pub pod_bar: crate::scenes::PodBar,
    /// The pages of Settings, the same.
    pub pages: Crossing<(Pane, Option<orca_interface::screens::settings_panes::Inner>)>,
    pub horizon: crate::scenes::Horizon,
    /// The compact player's side: the face on show and the ones leaving.
    pub compact_faces: Crossing<orca_interface::screens::compact::Which>,

    // Facts the screens show.
    pub version: Option<String>,
    pub statuses: Option<Vec<PlayerStatus>>,
    pub notice: Option<String>,
    pub picked: Option<Player>,
    pub name: String,
    pub accounts: Vec<orca_app::accounts::Account>,
    pub available: Option<String>,
    pub friends_on: Option<bool>,

    // Starting and leaving a Pod.
    pub starting: Option<Starting>,
    pub abandoned: bool,
    pub closing: bool,
    pub turn: u64,
    pub open: bool,
    pub create_notice: Option<String>,
    /// Said once under the buttons on Home: the older Orca the installer replaced.
    pub replaced: Option<String>,
    pub join_notice: Option<String>,
    pub connecting_since: Option<Instant>,
    pub opened: Option<String>,
    pub leave_asked: bool,
    pub quit_asked: bool,
    pub close_asked: bool,
    pub told: bool,
    pub clearing: bool,
    pub removing: Option<(String, String)>,

    // The Pod.
    pub view: Option<PodView>,
    pub view_at: Instant,
    /// The lyrics panel: what the window remembers between frames (decision 0029).
    pub lyrics: crate::lyrics::Follow,
    pub telemetry: Option<Telemetry>,
    pub telemetry_json: Value,
    /// Where the person holds the position knob, until the Pod has followed.
    pub scrub: Option<Scrub>,
    /// The volume the person is setting, until the player reports it.
    pub level: Option<Level>,
    /// The sync settings the person is setting, until the engine reports them back.
    pub draft: Option<(Tuning, Instant)>,
    sync_commands: Option<tokio::sync::mpsc::UnboundedSender<orca_engine::Command>>,
    /// When a volume was last sent while the knob moved.
    pub volume_sent: Instant,
    pub face: Face,
    pub reached: bool,
    pub had_guests: usize,
    pub was_asked: bool,
    pub ended: Option<PodView>,
    /// The people row's menu and questions, and the Pod as it last stood (podrow.rs).
    pub row: crate::podrow::PodRow,
    /// How the cover gives way to the next one (artfade.rs).
    pub art: crate::artfade::Fades,
    pub said: Option<(String, Instant)>,
    pub queue_shown: bool,
    /// The queue row in the hand, if one is.
    pub carry: Option<crate::reorder::Carried>,
    /// Moves of queue rows asked for and not yet answered by the Pod's list.
    pub moves: Vec<crate::reorder::Move>,
    /// What the queue says to a screen reader.
    pub news: crate::queue_news::Watch,
    pub moves_asked: u64,
    /// The link being pasted for a queue row, if one is.
    pub attaching: Option<crate::reorder::Attach>,
    /// How the queue's rows travel when the list changes.
    pub queue_reflow: std::cell::RefCell<orca_interface::transition::Reflow>,
    pub compact_on: bool,
    /// The window is on its way between the full size and the compact player's, since this
    /// moment: only the environment shows meanwhile (lib/compact.svelte.ts, `switching`).
    pub switching: Option<Instant>,
    pub compact_on_top: bool,
    pub last_discord: Option<(bool, Option<(u8, u8)>)>,

    // Fields.
    pub name_field: Field,
    pub join_field: Field,
    pub settings_name: Field,
    pub friends_field: Field,

    // Friends.
    pub friends: Friends,
    pub extras: Vec<Extra>,
    pub friend_ids: Vec<String>,
    pub incoming_ids: Vec<String>,
    pub outgoing_ids: Vec<String>,

    // Reports.
    pub crash: Option<orca_diag::crash::Note>,
    pub crash_sending: bool,
    pub crash_with_log: bool,

    // The settings panes' own readings.
    pub update: Update,
    pub installation: crate::installation::Manager,
    pub usage: Option<bool>,
    pub discord: Option<orca_app::discord::DiscordState>,
    pub shortcut: Option<bool>,
    pub month: Option<Month>,
    pub info: Option<Info>,
    pub presets: Option<Presets>,
    pub code_field: Field,
    /// What Settings holds beyond its tabs (more.rs).
    pub more: crate::more::More,
    pub end_pod_for_update: bool,
    pub next_discord: Instant,
    pub call: crate::discord_call::Monitor,

    // The panels beside the stage.
    pub panel: Option<Panel>,
    pub add_tab: Tab,
    pub add_search: Field,
    pub add_note: Field,
    /// Each opening can ask a different Pod or service, even for the same query.
    pub add_generation: u64,
    pub finds: crate::finds::Finds,
    pub stock: crate::library::Stock,
    /// The heart on the stage.
    pub heart: crate::heart::HeartState,
    /// The note and the crossing of names on the stage.
    pub stagefx: crate::stagefx::StageFx,
    /// The reactions that were pressed and not yet answered, by place, and when.
    pub reacting: std::collections::HashMap<usize, Instant>,
    pub chat_field: Field,
    pub chat_seen: u64,
    /// The smaller parts of the page (`gaps.rs`).
    pub gaps: crate::gaps::Gaps,

    // Timers and visibility.
    pub looker: crate::looker::Looker,
    /// Whether something the window shows changed since it last asked ([`App::changed`]).
    pub moved: bool,
    pub next_update: Instant,
    pub seen: bool,
    pub marks_page: bool,
    pub displays: Vec<(u32, u32)>,
    pub tray_lines: Option<Option<orca_app::tray::Lines>>,
}

impl Shell {
    pub fn new(
        core: App,
        inbox: Arc<Inbox>,
        mut store: Store,
        dev: Dev,
        marks: Arc<crate::marks::Marks>,
    ) -> Self {
        core.set_spotify_queue(store.flag(store::SPOTIFY_QUEUE, false));
        let name = store.name();
        let picked = store.player().and_then(player_named);
        let hue = store.hue();
        let _ = hue;
        let now = Instant::now();
        let intro_owed = store.intro_owed();
        let told = store.flag(store::TRAY_TOLD, false);
        let queue_shown = !store.flag(store::QUEUE_HIDDEN, false);
        let compact_on_top = store.flag(store::COMPACT_ON_TOP, false);
        Self {
            core,
            inbox,
            store,
            dev,
            covers: Covers::default(),
            tray: None,
            phone: crate::phone::Phone::default(),
            out: Vec::new(),
            marks,
            screen: Screen::Home,
            after: After::Create,
            intro_owed,
            intro: if intro_owed == Owed::New { Intro::new_pages() } else { Intro::first() },
            pod_settings: false,
            settings_pane: Pane::Profile,
            settings_from: Screen::Home,
            menu_open: false,
            intro_move: None,
            last_panel: None,
            last_dialog: None,
            screens: Crossing::default(),
            pod_bar: Default::default(),
            pages: Crossing::default(),
            horizon: Default::default(),
            compact_faces: Crossing::default(),
            version: None,
            statuses: None,
            notice: None,
            picked,
            name: name.clone(),
            accounts: Vec::new(),
            available: None,
            friends_on: None,
            starting: None,
            abandoned: false,
            closing: false,
            turn: 0,
            open: false,
            create_notice: None,
            replaced: None,
            join_notice: None,
            connecting_since: None,
            opened: None,
            leave_asked: false,
            quit_asked: false,
            close_asked: false,
            told,
            clearing: false,
            removing: None,
            view: None,
            view_at: now,
            lyrics: crate::lyrics::Follow::default(),
            telemetry: None,
            telemetry_json: Value::Null,
            face: Face::Invite,
            reached: false,
            had_guests: 0,
            was_asked: false,
            ended: None,
            row: crate::podrow::PodRow::default(),
            art: crate::artfade::Fades::default(),
            said: None,
            queue_shown,
            compact_on: false,
            switching: None,
            compact_on_top,
            last_discord: None,
            name_field: Field::new(name.clone()),
            join_field: Field::new(""),
            settings_name: Field::new(name),
            friends_field: Field::new(""),
            friends: Friends::default(),
            extras: Vec::new(),
            friend_ids: Vec::new(),
            incoming_ids: Vec::new(),
            outgoing_ids: Vec::new(),
            crash: None,
            crash_sending: false,
            crash_with_log: true,
            update: Update::Idle,
            installation: crate::installation::Manager::default(),
            usage: None,
            discord: None,
            shortcut: None,
            month: None,
            info: None,
            presets: None,
            code_field: Field::new(""),
            more: crate::more::More::default(),
            end_pod_for_update: false,
            next_discord: Instant::now(),
            call: Default::default(),
            panel: None,
            add_tab: Tab::Search,
            add_search: Field::new(""),
            add_note: Field::new(""),
            add_generation: 0,
            finds: crate::finds::Finds::default(),
            stock: crate::library::Stock::default(),
            heart: crate::heart::HeartState::default(),
            stagefx: crate::stagefx::StageFx::default(),
            reacting: std::collections::HashMap::new(),
            chat_field: Field::new(""),
            chat_seen: 0,
            gaps: crate::gaps::Gaps::default(),
            scrub: None,
            level: None,
            draft: None,
            sync_commands: None,
            volume_sent: now,
            looker: crate::looker::Looker::default(),
            moved: false,
            carry: None,
            moves: Vec::new(),
            news: crate::queue_news::Watch::default(),
            moves_asked: 0,
            attaching: None,
            queue_reflow: std::cell::RefCell::default(),
            next_update: now,
            seen: true,
            marks_page: false,
            displays: Vec::new(),
            tray_lines: None,
        }
    }

    // What derives from the state.

    pub fn remember_player(&mut self, player: Player) {
        if self.picked != Some(player) {
            self.picked = Some(player);
            self.store.set(store::PLAYER, store::player_id(player));
        }
    }

    /// The player in use: the one chosen, or else the first connected, then the first running,
    /// then Spotify (lib/players.ts, `choose`).
    pub fn selected(&self) -> Player {
        if let Some(player) = self.picked {
            return player;
        }
        for wanted in [Presence::Connected, Presence::Running] {
            if let Some(found) =
                self.statuses.iter().flatten().find(|status| status.presence == wanted)
            {
                return found.player;
            }
        }
        Player::Spotify
    }

    /// A guest whose Pod has not answered yet: the screen that asked stays, and says it waits.
    pub fn connecting(&self) -> bool {
        self.view.as_ref().is_some_and(|view| {
            view.role == "guest" && view.stage == "connecting" && !self.compact_on
        })
    }

    /// The Pod as far as the screens go.
    pub fn in_pod_screen(&self) -> bool {
        self.view.is_some() && !self.connecting()
    }

    pub fn show_intro(&self) -> bool {
        self.intro_owed != Owed::None
    }

    /// Whether a Pod that has not ended is open.
    pub fn in_live_pod(&self) -> bool {
        self.view.as_ref().is_some_and(|view| view.stage != "over")
    }

    /// The other people in the Pod as one phrase, or none when nobody else is in.
    pub fn others_named(&self) -> Option<String> {
        let view = self.view.as_ref()?;
        let names: Vec<String> = view
            .host
            .iter()
            .chain(view.guests.iter())
            .filter(|person| person.id != view.you)
            .map(|person| person.name.clone())
            .collect();
        (!names.is_empty()).then(|| words::together(&names))
    }

    /// The question being asked, if one is, in the order the page asks them.
    pub fn overlay(&self) -> Option<Overlay> {
        if self.quit_asked {
            return Some(Overlay::Question(Ask::Quit));
        }
        if self.opened.is_some() && self.in_live_pod() && self.starting.is_none() {
            return Some(Overlay::Question(Ask::Link));
        }
        if self.leave_asked && self.in_live_pod() {
            return Some(Overlay::Question(Ask::Leave));
        }
        if self.crash.is_some() && !self.show_intro() {
            return Some(Overlay::Crash);
        }
        if self.close_asked && !self.told && self.in_live_pod() {
            return Some(Overlay::Question(Ask::Close));
        }
        if self.removing.is_some() {
            return Some(Overlay::Question(Ask::Remove));
        }
        if self.end_pod_for_update {
            return Some(Overlay::Question(Ask::EndPodForUpdate));
        }
        if self.installation.question.is_some() {
            return Some(Overlay::Question(Ask::Installation));
        }
        if self.more.forget_asked {
            return Some(Overlay::Question(Ask::ForgetFriends));
        }
        if self.more.logs.open {
            return Some(Overlay::Logs);
        }
        None
    }

    /// The words of a question.
    pub fn words_of(&self, ask: Ask) -> Words {
        let host = self.view.as_ref().is_none_or(|view| view.role == "host");
        let other = self.others_named();
        match ask {
            Ask::Quit => words::quit_question(host, other.as_deref()),
            Ask::Link => words::link_question(host, other.as_deref()),
            Ask::Leave => words::leave_question(host, other.as_deref()),
            Ask::Close => words::close_question(),
            Ask::EndPodForUpdate => words::update_question(host),
            Ask::Installation => self.installation.words(),
            Ask::ForgetFriends => crate::more_pages::forget_question(),
            Ask::Remove => {
                let name = self.removing.as_ref().map_or("", |(_, name)| name.as_str());
                Words {
                    title: format!("Remove {name} as a friend?"),
                    line: "Your time together is deleted for both of you. You can be friends again with a new code."
                        .into(),
                    confirm: "Remove".into(),
                    cancel: "Keep",
                }
            }
        }
    }

    // Saying something under the Pod.

    pub fn say(&mut self, text: impl Into<String>) {
        self.said = Some((text.into(), Instant::now() + NOTICE));
    }

    /// What a refusal of a Pod command says, with the lock named when the view confirms it.
    pub fn refusal_words(&self, said: &Value) -> String {
        let not_allowed = said.get("kind").and_then(Value::as_str) == Some("rejected")
            && said.get("reason").and_then(Value::as_str) == Some("not_allowed");
        if not_allowed
            && let Some(locked) =
                self.view.as_ref().and_then(orca_interface::screens::pod::standing::lock_words)
        {
            return locked.to_owned();
        }
        words::refusal(said)
    }

    /// The line that stays, until its time is out.
    pub fn said_now(&self) -> Option<&str> {
        self.said
            .as_ref()
            .filter(|(_, until)| Instant::now() < *until)
            .map(|(text, _)| text.as_str())
    }

    // Asking the shell. Each call runs on the runtime and answers through the inbox.

    pub fn spawn<F>(&self, work: F)
    where
        F: FnOnce(
            App,
            Arc<Inbox>,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>,
    {
        let (core, inbox) = (self.core.clone(), Arc::clone(&self.inbox));
        let future = work(core.clone(), inbox);
        core.spawn(future);
    }

    /// Stamp replies with the panel that issued the request.
    pub fn spawn_add<F>(&self, work: F)
    where
        F: FnOnce(
            App,
            Arc<Inbox>,
            u64,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>,
    {
        self.spawn(|core, inbox| work(core, inbox, self.add_generation));
    }

    /// Looks for the players.
    pub fn look(&self) {
        self.spawn(|core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::Statuses(core.player_status().await));
            })
        });
    }

    /// Looks for a newer version.
    pub fn look_for_update(&self) {
        if !self.store.flag(store::UPDATE_CHECKS, true) {
            return;
        }
        self.spawn(|core, inbox| {
            Box::pin(async move {
                let state = core.update_check(false).await;
                inbox.post(Msg::Checked { state, asked: false });
            })
        });
    }

    /// Asks the shell for a link that was opened outside Orca.
    pub fn collect(&self) {
        let link = self.core.take_invitation();
        self.inbox.post(Msg::Link(link));
    }

    /// Tells the friends service who this side is now, while friends are on.
    pub fn tell_friends(&mut self) {
        let name = self.name.clone();
        let hue = self.store.hue();
        let state = self.core.friends_state();
        if !state.on {
            return;
        }
        self.spawn(move |core, _| {
            Box::pin(async move {
                let _ = core
                    .friends_set(true, state.show_online, state.list_pod, None, name, hue)
                    .await;
            })
        });
    }

    /// What Settings reads at the start, so that it stands complete when it opens.
    pub fn read_facts(&mut self) {
        self.friends_on = Some(self.core.friends_state().on);
        self.read_accounts();
        self.read_pane_facts();
        self.spawn(|core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::Version(core.app_info().version.to_owned()));
                inbox.post(Msg::Crash(core.crash_pending().map(Box::new)));
            })
        });
        self.collect();
        self.looker.start(&self.core, Arc::clone(&self.inbox), LOOK_EVERY);
        self.look_for_update();
        self.tell_friends();
        self.next_update = Instant::now() + DAY;
    }

    // Moving between screens.

    pub fn open_settings(&mut self, entry: &str) {
        self.settings_pane = match entry {
            "friends" => Pane::Friends,
            "update" => Pane::Updates,
            _ => Pane::Profile,
        };
        self.settings_name = Field::new(self.name.clone());
        self.more.reset(&self.store);
        self.focus_opened();
        self.read_picture();
        if entry == "pod" || (entry == "update" && self.view.is_some()) {
            self.pod_settings = true;
        } else {
            self.settings_from = if entry == "friends" { Screen::Friends } else { Screen::Home };
            self.screen = Screen::Settings;
        }
        self.read_accounts();
        self.read_pane_facts();
    }

    /// Opens a player, or starts it again with the port Orca needs.
    pub fn open_player(&self, player: Player, restart: bool) {
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = if restart {
                    core.restart_player(player).await
                } else {
                    core.open_player(player).await
                };
                let name = display_name(player);
                let note = result.err().map(|error| {
                    if restart {
                        words::not_restarted(name, &error)
                    } else {
                        words::not_opened(name, &error)
                    }
                });
                inbox.post(Msg::PlayerNote(note));
            })
        });
    }

    /// Signs in to a service through the browser.
    pub fn sign_in(&mut self, player: Player) {
        for account in &mut self.accounts {
            if account.player == player {
                account.waiting = true;
            }
        }
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                match core.account_sign_in(player).await {
                    Ok(()) => inbox.post(Msg::Felt(
                        "accounts",
                        format!("Signed in to {}", display_name(player)),
                    )),
                    Err(failure) => {
                        if let Some(text) = words::sign_in_failed(display_name(player), &failure) {
                            inbox.post(Msg::Refused(text));
                        }
                    }
                }
                inbox.post(Msg::Accounts(core.accounts().await));
            })
        });
    }

    /// Forgets the listener at a service.
    pub fn sign_out(&self, player: Player) {
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let name = display_name(player);
                match core.account_sign_out(player).await {
                    Ok(()) => inbox.post(Msg::Felt("accounts", format!("Signed out of {name}"))),
                    Err(reason) => inbox.post(Msg::Refused(format!(
                        "Sign-out from {name} failed ({reason}). Try again."
                    ))),
                }
                inbox.post(Msg::Accounts(core.accounts().await));
            })
        });
    }

    /// Gives up the sign-in that waits for its browser.
    pub fn cancel_sign_in(&self) {
        self.core.account_cancel();
        self.read_accounts();
    }

    /// Asks the release page for a newer version.
    pub fn check_updates(&mut self) {
        self.update = Update::Checking;
        self.spawn(|core, inbox| {
            Box::pin(async move {
                let state = core.update_check(false).await;
                inbox.post(Msg::Checked { state, asked: true });
            })
        });
    }

    /// Installs the version that was found. In a Pod the shell asks first, unless `end_pod`.
    pub fn install_update(&mut self, end_pod: bool) {
        let Update::Found { version, installable: true } = self.update.clone() else { return };
        self.update = Update::Installing { version };
        self.more.progress = None;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = core.update_install(end_pod.then_some(true), false).await;
                inbox.post(Msg::Installed(result));
            })
        });
    }

    /// The choice to send usage counts.
    pub fn set_usage(&mut self, on: bool) {
        self.core.usage_set(on);
        let usage = self.core.usage_state();
        self.usage = Some(usage.enabled);
        self.more_usage(&usage);
    }

    /// The choice to show Orca in the Discord status.
    pub fn set_discord(&mut self, on: bool) {
        self.store.set_flag(store::DISCORD, on);
        self.tell_discord();
        self.discord = Some(self.core.discord_state());
        self.next_discord = Instant::now() + std::time::Duration::from_secs(2);
    }

    /// Puts the desktop shortcut there or takes it away.
    pub fn set_shortcut(&self, on: bool) {
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::Shortcut(core.desktop_shortcut(Some(on))));
            })
        });
    }

    /// Reads the named sets of sync values and their ranges.
    pub fn read_presets(&mut self) {
        self.presets = serde_json::to_string(&self.core.sync_presets())
            .ok()
            .and_then(|text| Presets::from_json(&text).ok());
    }

    /// Lets go of what stood beside the stage.
    pub fn reset_panels(&mut self) {
        self.panel = None;
        self.add_tab = Tab::Search;
        self.add_search = Field::new("");
        self.add_note = Field::new("");
        self.chat_field = Field::new("");
        self.chat_seen = 0;
        self.attaching = None;
        self.gaps.chat.reset();
        self.reacting.clear();
        self.phone = crate::phone::Phone::default();
    }

    /// How each service's sign-in stands.
    pub fn read_accounts(&self) {
        self.spawn(|core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::Accounts(core.accounts().await));
            })
        });
    }

    /// What the panes beyond Profile read from the shell, as the page reads them on opening.
    pub fn read_pane_facts(&mut self) {
        let info = self.core.app_info();
        self.info = Some(Info {
            version: info.version.to_owned(),
            debug: info.debug_build,
            runtime: Runtime::Native(orca_ui::gpu::chosen().map(str::to_owned)),
            protocol: info.protocol,
            protocol_minor: u32::from(info.protocol_minor),
        });
        let usage = self.core.usage_state();
        self.usage = Some(usage.enabled);
        self.more_usage(&usage);
        self.discord = Some(self.core.discord_state());
        self.shortcut = self.core.desktop_shortcut(None).ok().flatten();
        self.read_presets();
        if self.core.friends_state().on {
            self.spawn(|core, inbox| {
                Box::pin(async move {
                    let summary = core
                        .friends_summary()
                        .await
                        .ok()
                        .and_then(|summary| serde_json::to_value(summary).ok());
                    inbox.post(Msg::Summary(summary));
                })
            });
        } else {
            self.month = None;
        }
    }

    pub fn close_settings(&mut self) {
        self.focus_closed();
        if self.pod_settings {
            self.pod_settings = false;
        } else {
            self.screen = self.settings_from;
        }
    }

    pub fn want_create(&mut self) {
        self.create_notice = None;
        if store::name_fits(&self.name) {
            self.start(None);
        } else {
            self.after = After::Create;
            self.open_name();
        }
    }

    pub fn want_join(&mut self) {
        self.join_notice = None;
        if store::name_fits(&self.name) {
            self.open_join();
        } else {
            self.after = After::Join;
            self.open_name();
        }
    }

    fn open_name(&mut self) {
        self.name_field = Field::new(self.name.clone());
        self.screen = Screen::Name;
        self.out.push(Command::Focus(orca_interface::screens::name::keys::FIELD));
    }

    pub fn open_join(&mut self) {
        self.screen = Screen::Join;
        self.clear_listed();
        self.load_listed();
        self.out.push(Command::Focus(orca_interface::screens::name::keys::FIELD));
    }

    pub fn open_friends(&mut self) {
        self.screen = Screen::Friends;
        self.clear_hosting();
        self.friends_field = Field::new("");
        self.load_friends();
    }

    /// Retire both lists and their picture requests when the listener turns
    /// Friends off or forgets their id. A late reply cannot turn it back on.
    pub(crate) fn set_friends_enabled(&mut self, on: bool) {
        self.friends_on = Some(on);
        self.friends.on = on;
        if on {
            return;
        }
        self.gaps.friends_read_id += 1;
        self.gaps.listed_read_id += 1;
        self.gaps.listed_due = None;
        self.gaps.friends_due = None;
        self.friends = Friends::default();
        self.friend_ids.clear();
        self.incoming_ids.clear();
        self.outgoing_ids.clear();
        self.extras.clear();
        self.gaps.friend_lines.clear();
        self.gaps.changed_until = None;
        self.gaps.reading_after = false;
        self.gaps.listed = None;
        self.gaps.listed_ids.clear();
        self.gaps.list_notice = None;
        self.more.beyond.friend = None;
        self.removing = None;
        self.row.my_id = None;
        self.row.asked.clear();
        self.row.friend_notice = None;
        self.pictures_wanted();
    }

    /// Reads the friends and the requests, when friends are on.
    pub fn load_friends(&mut self) {
        self.set_friends_enabled(self.core.friends_state().on);
        if !self.friends.on {
            return;
        }
        let read = self.friends_begin_load();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let page = core
                    .friends_list()
                    .await
                    .and_then(|page| serde_json::to_value(page).map_err(|e| e.to_string()));
                inbox.post(Msg::Friends(read, page));
            })
        });
    }

    /// The name was given or changed: kept, told to the friends, and the screen that asked for
    /// it goes on.
    pub fn named(&mut self, value: &str) {
        self.name = value.trim().to_owned();
        self.store.set(store::NAME, self.name.clone());
        self.tell_friends();
        if self.screen != Screen::Name {
            return;
        }
        match self.after {
            After::Create => {
                self.screen = Screen::Home;
                self.start(None);
            }
            After::Join => self.open_join(),
        }
    }

    /// A name saved in Settings: kept and, in a Pod, shown there at once.
    pub fn renamed(&mut self, value: &str) {
        self.name = value.trim().to_owned();
        self.store.set(store::NAME, self.name.clone());
        self.felt_at("name", "Saved");
        self.tell_name();
    }

    pub(crate) fn tell_name(&mut self) {
        self.tell_friends();
        if self.in_live_pod() {
            self.send(json!({"do": "rename", "name": self.name}));
        }
    }

    // Starting and leaving.

    /// Creates a Pod, or joins the one `invitation` names.
    pub fn start(&mut self, invitation: Option<String>) {
        if self.starting.is_some() || self.closing {
            return;
        }
        let player = self.selected();
        let hue = self.store.hue();
        let name = self.name.clone();
        self.starting = Some(if invitation.is_none() { Starting::Create } else { Starting::Join });
        self.connecting_since = Some(Instant::now());
        self.view = None;
        self.telemetry = None;
        self.draft = None;
        self.sync_commands = None;
        self.row.reset();
        self.reset_panels();
        self.open = true;
        self.turn += 1;
        let turn = self.turn;
        let join = invitation.is_some();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = match invitation {
                    None => core.pod_create(player, name, hue).await,
                    Some(text) => core.pod_join(player, name, hue, text).await,
                };
                inbox.post(Msg::Started { turn, player, invitation: join, result });
            })
        });
    }

    /// The shell answered a start.
    fn started(
        &mut self,
        turn: u64,
        player: Player,
        invitation: bool,
        result: Result<(), StartFailure>,
    ) {
        self.starting = None;
        self.connecting_since = None;
        if turn != self.turn {
            // Left while the shell was making the Pod: it was made after the window let go of it.
            if result.is_ok() && !self.open {
                self.close_in_shell();
            }
            self.abandoned = false;
            return;
        }
        if self.abandoned {
            self.abandoned = false;
            return;
        }
        match result {
            Ok(()) => {
                self.spawn(move |core, inbox| {
                    Box::pin(async move {
                        inbox.post(Msg::Pod(turn, core.pod_view().await.map(Box::new)));
                    })
                });
            }
            Err(failure) => {
                self.open = false;
                self.view = None;
                let why = words::start_failure(&failure, display_name(player));
                if invitation {
                    self.join_notice = Some(why);
                    self.screen = Screen::Join;
                } else {
                    self.create_notice = Some(why);
                    self.screen = Screen::Home;
                }
            }
        }
    }

    /// Gives up a Pod that is being created or joined.
    pub fn cancel_start(&mut self) {
        if self.view.is_some() {
            self.leave(Screen::Home, true);
            return;
        }
        if self.starting.is_none() || self.abandoned {
            return;
        }
        self.abandoned = true;
        self.session_close();
    }

    fn close_in_shell(&mut self) {
        self.spawn(|core, inbox| {
            Box::pin(async move {
                core.pod_close().await;
                inbox.post(Msg::Closed);
            })
        });
    }

    /// Lets go of the Pod: the window forgets it at once, the shell closes it when it can.
    pub fn session_close(&mut self) {
        self.turn += 1;
        self.open = false;
        self.view = None;
        self.telemetry = None;
        self.draft = None;
        self.sync_commands = None;
        self.row.reset();
        self.reset_panels();
        self.quit_asked = false;
        self.close_asked = false;
        self.closing = true;
        self.close_in_shell();
    }

    /// Leaves or ends the Pod and shows `next` (`Home`, or `Join` for a link). `to_join` is for
    /// the cancel of a connection, which goes home.
    pub fn leave(&mut self, next: Screen, _to_join: bool) {
        self.leave_asked = false;
        let last = self.view.clone().filter(|view| view.stage == "open");
        let recap = next == Screen::Home && last.as_ref().is_some_and(played_something);
        self.screen = next;
        self.session_close();
        self.ended = last.filter(|_| recap).map(|mut view| {
            view.stage = "over".into();
            view.over = Some(orca_interface::pod::Over { kind: "left".into(), reason: None });
            view
        });
    }

    /// Leave Pod or End Pod was chosen on the tray icon: a host who is not alone is asked.
    pub fn want_leave(&mut self) {
        if !self.in_live_pod() || self.closing {
            return;
        }
        self.quit_asked = false;
        let hosting = self.view.as_ref().is_some_and(|view| view.role == "host");
        if hosting && self.others_named().is_some() {
            self.leave_asked = true;
        } else {
            self.leave(Screen::Home, false);
        }
    }

    /// A link that was opened outside Orca goes into the code field and no further.
    pub fn follow(&mut self, link: String) {
        self.opened = None;
        self.join_field = Field::new(link);
        if self.view.is_none() {
            self.want_join();
        } else {
            self.leave(Screen::Join, false);
        }
    }

    /// The window was asked to close.
    pub fn close_requested(&mut self) {
        match self.core.close_requested() {
            CloseAction::Close => self.out.push(Command::Exit),
            CloseAction::Ask => {}
            CloseAction::Hide => self.hide(),
        }
    }

    pub fn hide(&mut self) {
        self.seen = false;
        self.looker.show(false);
        self.out.push(Command::Hide);
    }

    pub fn closing_answered(&mut self, close: bool) {
        self.close_asked = false;
        self.store.set_flag(store::TRAY_TOLD, true);
        self.told = true;
        if close {
            self.close_requested();
        }
    }

    /// Keep edits and Resync in input order, even when both arrive in the same frame.
    pub fn send_sync(&mut self, command: orca_engine::Command) {
        let turn = self.turn;
        if self.sync_commands.is_none() {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            self.sync_commands = Some(tx);
            self.spawn(move |core, inbox| {
                Box::pin(async move {
                    while let Some(command) = rx.recv().await {
                        // A closed window has dropped its sender. Never replay edits in a new Pod.
                        if rx.is_closed() {
                            break;
                        }
                        if let Err(refusal) = core.pod_command(command).await {
                            let said = serde_json::to_value(&refusal).unwrap_or(Value::Null);
                            inbox.post(Msg::Declined(turn, said));
                        }
                    }
                })
            });
        }
        if let Some(tx) = &self.sync_commands
            && tx.send(command).is_err()
        {
            self.sync_commands = None;
            self.say("Could not apply sync settings");
        }
    }

    /// Asks the Pod for something. A refusal comes back in words.
    pub fn send(&self, command: Value) {
        let Ok(command) = serde_json::from_value::<orca_engine::Command>(command) else {
            self.inbox.post(Msg::Refused("Could not send that command".into()));
            return;
        };
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                if let Err(refusal) = core.pod_command(command).await {
                    let said = serde_json::to_value(&refusal).unwrap_or(Value::Null);
                    inbox.post(Msg::Declined(turn, said));
                }
            })
        });
    }

    /// Presses a reaction: a second press on the same one waits for the first one's answer
    /// (the others can be pressed meanwhile). Late answers show the reaction as waiting.
    pub fn react(&mut self, at: usize, command: Value) {
        if self.reacting.contains_key(&at) {
            return;
        }
        let Ok(command) = serde_json::from_value::<orca_engine::Command>(command) else {
            return;
        };
        self.reacting.insert(at, Instant::now());
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                if let Err(refusal) = core.pod_command(command).await {
                    let said = serde_json::to_value(&refusal).unwrap_or(Value::Null);
                    inbox.post(Msg::Declined(turn, said));
                }
                inbox.post(Msg::Reacted(turn, at));
            })
        });
    }

    /// The window as the compact player, or the full window again.
    pub fn compact(&mut self, on: bool) {
        if on == self.compact_on {
            return;
        }
        if on {
            self.core.compact_player_used();
        }
        self.compact_on = on;
        // The side's faces start afresh with the window.
        self.compact_faces = Crossing::default();
        self.switching = Some(Instant::now());
        self.out.push(Command::Compact {
            on,
            on_top: on && self.compact_on_top,
            size: COMPACT,
            least: self.least(),
        });
    }

    /// The least size of the full window: ORCA_DEV_SIZE lowers it so a small size can be asked.
    pub fn least(&self) -> (f32, f32) {
        match self.dev.size {
            Some((w, h)) => (LEAST.0.min(w), LEAST.1.min(h)),
            None => LEAST,
        }
    }

    /// The window could not make the change that was asked of it: it is as it was, the layout
    /// is the one that fits it, and the Pod's line says why (Pod.svelte, `small` and `above`).
    pub fn compact_failed(&mut self, what: orca_ui::window::CompactAsk, why: &str) {
        use orca_ui::window::CompactAsk;
        self.switching = None;
        match what {
            // A window that could not be made small keeps the full layout; one that could not
            // be made full again gets the full layout all the same.
            CompactAsk::Open | CompactAsk::Full => {
                self.compact_on = false;
                self.compact_faces = Crossing::default();
                self.say(if what == CompactAsk::Open {
                    words::no_compact(why)
                } else {
                    words::no_full_window(why)
                });
            }
            // The layer stays as it was, and so does the choice kept for next time.
            CompactAsk::OnTop => {
                self.compact_on_top = !self.compact_on_top;
                self.store.set_flag(store::COMPACT_ON_TOP, self.compact_on_top);
                self.say(words::no_on_top(why));
            }
        }
    }

    pub fn keep_on_top(&mut self, on_top: bool) {
        self.compact_on_top = on_top;
        self.store.set_flag(store::COMPACT_ON_TOP, on_top);
        if self.compact_on {
            self.out.push(Command::Compact {
                on: true,
                on_top,
                size: COMPACT,
                least: self.least(),
            });
        }
    }

    // What the other threads left.

    /// Takes everything the inbox holds.
    pub fn drain(&mut self) {
        for message in self.inbox.take() {
            self.moved |= self.shows(&message);
            self.handle(message);
        }
        self.after_changes();
        self.moved |= !self.out.is_empty();
    }

    /// Whether the message changes anything the window shows. What is read again and found the
    /// same, and what the window never draws, leaves the window as it is: it is not drawn anew.
    fn shows(&self, message: &Msg) -> bool {
        match message {
            Msg::Statuses(Ok(list)) => {
                self.notice.is_some() || self.statuses.as_deref() != Some(list.as_slice())
            }
            Msg::Statuses(Err(error)) => {
                self.statuses.is_some()
                    || self.notice.as_deref() != Some(words::players_unreadable(error).as_str())
            }
            Msg::Event(Event::UpdateProgress(told)) => {
                self.installation.updating
                    || (self.screen == Screen::Settings || self.pod_settings)
                        && self.settings_pane == Pane::Updates
                        && matches!(self.update, Update::Installing { .. })
                        && self.more.progress_shows(told)
            }
            Msg::Event(Event::Tray(_) | Event::StartupProgress(_)) => false,
            Msg::Event(Event::PodTelemetry(telemetry)) => {
                !self.open
                    || serde_json::to_value(&**telemetry).ok().as_ref()
                        != Some(&self.telemetry_json)
            }
            Msg::Checked { state: Ok(state), asked: false } => {
                matches!(self.update, Update::Installing { .. }) || state.latest != self.available
            }
            _ => true,
        }
    }

    /// Whether the window has to be drawn anew since it was asked last, and the question
    /// answered.
    pub fn take_moved(&mut self) -> bool {
        std::mem::take(&mut self.moved)
    }

    /// What follows from the state having moved.
    fn after_changes(&mut self) {
        if self.compact_on && (self.view.is_none() || self.overlay().is_some()) {
            self.compact(false);
        }
        if self.view.is_none() {
            self.pod_settings = false;
        }
        if self.ended.is_some() && (self.view.is_some() || self.screen != Screen::Home) {
            self.ended = None;
        }
        if !self.in_live_pod() {
            self.leave_asked = false;
        }
        // A link opened outside Orca goes into the code field, out of a Pod if there is one.
        if let Some(link) = self.opened.clone()
            && self.starting.is_none()
            && !self.closing
            && !self.in_live_pod()
        {
            self.follow(link);
        }
        self.tell_discord();
        self.watch_call();
    }

    fn tell_discord(&mut self) {
        let count = self
            .view
            .as_ref()
            .filter(|view| view.stage == "open" || view.stage == "away")
            .map(|view| view.host.iter().chain(view.guests.iter()).count() as u8);
        let want =
            (self.store.flag(crate::store::DISCORD, false), count.map(|count| (count, SEATS)));
        if self.last_discord != Some(want) {
            self.last_discord = Some(want);
            self.core.discord_set(want.0, want.1);
        }
    }

    /// One message.
    pub fn handle(&mut self, message: Msg) {
        match &message {
            Msg::Pod(turn, _)
            | Msg::Phone(turn, _)
            | Msg::Declined(turn, _)
            | Msg::Reacted(turn, _)
            | Msg::ChatDone { turn, .. }
                if *turn != self.turn =>
            {
                return;
            }
            Msg::Reach { generation, .. }
            | Msg::Found { generation, .. }
            | Msg::Added { generation, .. }
            | Msg::Library(generation, _)
                if self.panel != Some(Panel::Add) || *generation != self.add_generation =>
            {
                return;
            }
            _ => {}
        }
        match message {
            Msg::Event(event) => self.event(event),
            Msg::Call(serial, reading, routes) => self.call_reading(serial, reading, routes),
            Msg::CueFailed(serial) => self.call.cue_failed(serial),
            Msg::Started { turn, player, invitation, result } => {
                self.started(turn, player, invitation, result);
            }
            Msg::Closed => self.closing = false,
            Msg::Pod(_, view) => {
                if let Some(view) = view
                    && self.open
                    && self.view.is_none()
                    && let Some(view) = read_view(&view)
                {
                    self.take_view(view);
                }
            }
            Msg::Statuses(result) => match result {
                Ok(list) => {
                    self.statuses = Some(list);
                    self.notice = None;
                }
                Err(error) => {
                    self.statuses = None;
                    self.notice = Some(words::players_unreadable(&error));
                }
            },
            Msg::PlayerNote(note) => {
                self.notice = note;
                self.look();
            }
            Msg::Version(version) => self.version = Some(version),
            Msg::Befriended { id, name, result } => self.befriended(id, &name, result),
            Msg::Declined(_, said) => {
                self.row.accepting = false;
                let text = self.refusal_words(&said);
                self.say(text);
            }
            Msg::Refused(text) => {
                // An accepted offer that the Pod refused leaves the buttons as they were.
                self.row.accepting = false;
                // A refused Let in is the Pod's again.
                self.gaps.admitted = None;
                self.say(text);
            }
            Msg::ChatDone { ok, .. } => {
                if let Some(left) = self.gaps.chat.done(ok, &self.chat_field.text) {
                    self.chat_field = Field::new(left);
                }
            }
            Msg::Crash(note) => {
                self.crash = note.map(|note| *note);
                if self.crash.is_some() {
                    // The first control takes the focus as the dialog opens.
                    self.out.push(Command::Focus(orca_interface::screens::report::keys::NOTE));
                }
            }
            Msg::Link(link) => {
                if let Some(link) = link {
                    self.opened = Some(link);
                }
            }
            Msg::Friends(read, page) => {
                if read == self.gaps.friends_read_id {
                    self.take_friends(page);
                }
            }
            Msg::Code(code) => match code {
                Ok(code) => self.friends.code = Some(code),
                Err(error) => log::info!(target: "orca::shell", "friend code: {error}"),
            },
            Msg::FriendsChanged(result) => self.friends_changed(result, None),
            Msg::Listed(read, list) => {
                if read == self.gaps.listed_read_id {
                    self.take_listed(list);
                }
            }
            Msg::IntroPlace(place) => self.intro_placed(place),
            Msg::IntroFriends(done) => self.intro_friends_done(done),
            Msg::Asked(result) => self.friend_asked(result),
            Msg::Note(note) => self.friends_note(note),
            Msg::Cover { key, bytes } => self.covers.put(key, bytes),
            Msg::Picture { id, asked, pixels } => {
                // Ignore a request retired by a newer list or picture refresh.
                if self.gaps.pictures_asked.get(&id) == Some(&asked) {
                    self.picture_came(id, pixels);
                }
            }
            Msg::Reach { reach, reachable, why, .. } => {
                self.finds.reach = reach;
                self.finds.reach_read = true;
                self.finds.reachable = reachable;
                self.stock.lib.why = why;
                if reachable {
                    self.read_library();
                }
            }
            Msg::Heart(answered) => self.take_heart(answered),
            Msg::Reacted(_, at) => {
                self.reacting.remove(&at);
            }
            Msg::Library(_, answered) => {
                let view = self.view.take();
                self.take_library(answered, view.as_ref());
                self.view = view;
            }
            Msg::Found { turn, query, link, result, .. } => {
                let mine = turn == self.finds.turn;
                if mine {
                    self.reset_search_rows();
                }
                self.finds.answer(turn, query, result, link);
                if mine && let Some(hits) = self.finds.hits.clone() {
                    self.read_liked(&hits);
                }
            }
            Msg::Added { keys, ok, note_used, .. } => {
                for key in keys {
                    self.finds.sending.remove(&key);
                    if ok {
                        self.finds.added.insert(key);
                    }
                }
                if note_used {
                    self.add_note = Field::new("");
                }
            }
            Msg::Accounts(list) => self.accounts = list,
            Msg::Checked { state, asked } => {
                if matches!(self.update, Update::Installing { .. }) {
                    return;
                }
                match state {
                    Ok(state) => {
                        self.available = state.latest.clone();
                        self.update = match state.latest {
                            Some(version) => {
                                Update::Found { version, installable: state.installable }
                            }
                            None if asked => Update::Newest,
                            None => Update::Idle,
                        };
                    }
                    Err(error) => {
                        if asked {
                            self.update = Update::Idle;
                            self.say(format!("Couldn't check for updates: {error}. Try again."));
                        }
                        log::info!(target: "orca::shell", "update check: {error}");
                    }
                }
            }
            Msg::Place(result) => self.located(result),
            Msg::Felt(at, said) => self.felt_at(at, &said),
            Msg::More(reply) => self.more_reply(reply),
            Msg::ShortcutRead(result) => match result {
                Ok(now) => self.shortcut = now,
                Err(_) => self.more.shortcut_notice = Some("Couldn't read this setting.".into()),
            },
            Msg::Shortcut(result) => match result {
                Ok(now) => self.shortcut = now,
                Err(reason) => {
                    self.more.shortcut_notice = Some(format!("Not saved ({reason}). Try again."));
                }
            },
            Msg::Installation(reply) => self.installation.reply(reply),
            Msg::Installed(result) => {
                if let Err(error) = result {
                    let found = self.available.clone();
                    self.update = match found {
                        Some(version) => Update::Found { version, installable: true },
                        None => Update::Idle,
                    };
                    if error == "in_pod" {
                        self.end_pod_for_update = true;
                    } else {
                        self.say(format!(
                            "The new version wasn't installed: {error}. This version keeps running."
                        ));
                    }
                }
            }
            Msg::Summary(page) => {
                self.month = page.map(|value| Month {
                    pod_ms: value["pod_ms"].as_u64().unwrap_or(0),
                    most: value["most"].as_object().and_then(|most| {
                        let name = most.get("name")?.as_str()?.to_owned();
                        (!name.is_empty())
                            .then(|| (name, most.get("ms").and_then(Value::as_u64).unwrap_or(0)))
                    }),
                    local: value["local"].as_bool().unwrap_or(false),
                });
            }
            Msg::Copy(text) => {
                self.out.push(Command::Copy(text));
                self.say("Copied");
            }
            Msg::Phone(_, answer) => self.phone.answer(answer),
            Msg::Moved { key, ok } => {
                if ok {
                    for each in self.moves.iter_mut().filter(|each| each.key == key) {
                        each.answered = Some(Instant::now());
                        if !each.remove {
                            self.news.accepted(&each.item);
                        }
                    }
                } else {
                    self.moves.retain(|each| each.key != key);
                }
            }
            Msg::Attached { item, result } => {
                if let Some(attach) = &mut self.attaching
                    && attach.item == item
                {
                    match result {
                        Ok(()) => self.attaching = None,
                        Err(notice) => attach.notice = Some(notice),
                    }
                }
            }
            Msg::Sent(result) => self.crash_sent(result),
        }
    }

    /// One event the shell library raised.
    fn event(&mut self, event: Event) {
        match event {
            Event::PodView(view) => {
                if self.open
                    && let Some(view) = read_view(&view)
                {
                    self.take_view(view);
                }
            }
            Event::PodTelemetry(telemetry) => {
                if self.open
                    && let Ok(text) = serde_json::to_string(&*telemetry)
                {
                    self.telemetry = Telemetry::from_json(&text).ok();
                    self.telemetry_json = serde_json::from_str(&text).unwrap_or(Value::Null);
                }
            }
            Event::PodRefused(refusal) => {
                let said = serde_json::to_value(&refusal).unwrap_or(Value::Null);
                let text = self.refusal_words(&said);
                self.say(text);
                self.out.push(Command::Show);
            }
            Event::LeaveAsked => {
                self.out.push(Command::Show);
                self.want_leave();
            }
            Event::QuitAsked => {
                self.out.push(Command::Show);
                self.quit_asked = true;
            }
            Event::CloseAsked => self.close_asked = true,
            Event::InvitationOpened => self.collect(),
            Event::Tray(lines) => self.tray_lines = Some(lines),
            Event::UpdateProgress(told) => {
                self.more.told(&told);
                if self.installation.updating {
                    self.installation.view.notice =
                        Some(orca_interface::screens::settings_panes::Progress::said(
                            self.more.progress.as_ref(),
                        ));
                }
            }
            Event::StartupProgress(_) => {}
            // The panel reads the lyrics from the library on every frame it is drawn: the
            // event is what wakes the window.
            Event::Lyrics(_) => {}
            Event::Liminal => self.liminal_changed(),
        }
    }

    /// The Pod as the shell last reported it.
    pub fn take_view(&mut self, mut view: PodView) {
        if !self.open {
            return;
        }
        self.take_pictures(&mut view);
        let first = self.view.is_none();
        self.row_takes(&view);
        self.view_at = Instant::now();
        // An automatic choice counts once the Pod opens. A failed join does
        // not count, and later updates must respect edits made in Settings.
        if view.stage == "open"
            && (first || !self.reached)
            && let Some(player) = player_named(&view.player.provider)
        {
            self.remember_player(player);
        }
        if view.stage == "open" || view.stage == "away" {
            self.reached = true;
        }
        if first {
            // A Pod that is new to this window opens on the player.
            self.face = Face::Player;
            self.reached = view.stage == "open" || view.stage == "away";
            self.had_guests = view.guests.len();
            self.was_asked = view.asking.is_some();
        }
        if view.role == "host" {
            if view.guests.len() > self.had_guests {
                self.face = Face::Player;
            }
            if view.asking.is_some() && !self.was_asked {
                self.face = Face::Invite;
            }
        }
        self.had_guests = view.guests.len();
        self.was_asked = view.asking.is_some();
        if view.stage == "open" {
            self.join_field = Field::new("");
        }
        let failed_join = view.role == "guest"
            && view.stage == "over"
            && !self.reached
            && view.over.as_ref().is_some_and(|over| {
                matches!(over.kind.as_str(), "refused" | "unreachable" | "unanswered")
            });
        if failed_join {
            self.join_notice =
                orca_interface::screens::standby::over_reason(&view).map(str::to_owned);
            self.view = Some(view);
            self.leave(Screen::Join, false);
            return;
        }
        self.view = Some(view);
        if self.view.as_ref().is_some_and(|view| view.stage == "over") {
            self.leave_asked = false;
        }
    }

    fn take_friends(&mut self, page: Result<Value, String>) {
        self.friends_read(&page);
        let Ok(page) = page else { return };
        let person = |value: &Value| Person {
            name: value["name"].as_str().unwrap_or("").to_owned(),
            hue: value["hue"].as_f64().unwrap_or(0.0),
            id: value["id"].as_str().unwrap_or("").to_owned(),
            has_picture: value["has_picture"].as_bool().unwrap_or(false),
            picture: None,
        };
        let id = |value: &Value| value["id"].as_str().unwrap_or("").to_owned();
        let list = |key: &str| page[key].as_array().cloned().unwrap_or_default();
        let friends = list("friends");
        // Whose online or hosting line is not what it was at the last reading
        // (`changedFriends`): only a row that was already on show is pointed out.
        let line_of = |value: &Value| {
            let hosting = value["hosting"].as_object().map(|hosting| {
                format!(
                    "{} {} {}",
                    hosting.get("provider").and_then(Value::as_str).unwrap_or(""),
                    hosting.get("people").and_then(Value::as_u64).unwrap_or(0),
                    hosting.get("seats").and_then(Value::as_u64).unwrap_or(0)
                )
            });
            format!(
                "{}|{}",
                value["online"].as_bool().unwrap_or(false),
                hosting.unwrap_or_default()
            )
        };
        let was = std::mem::take(&mut self.gaps.friend_lines);
        let changed: Vec<bool> = friends
            .iter()
            .map(|value| was.get(&id(value)).is_some_and(|before| *before != line_of(value)))
            .collect();
        self.gaps.friend_lines = friends.iter().map(|value| (id(value), line_of(value))).collect();
        if changed.iter().any(|one| *one) {
            self.gaps.changed_until = Some(
                Instant::now()
                    + std::time::Duration::from_millis(u64::from(
                        orca_interface::motion::duration::HOLD,
                    )),
            );
        }
        self.friend_ids = friends.iter().map(id).collect();
        self.incoming_ids = list("incoming").iter().map(id).collect();
        self.outgoing_ids = list("outgoing").iter().map(id).collect();
        self.extras = friends
            .iter()
            .map(|value| {
                let last = |key: &str| value[key].as_u64().unwrap_or(0);
                let together = value["together"]["last_ms"].as_u64().unwrap_or(0);
                let latest = last("last_together_ms").max(together);
                Extra {
                    last_day: (latest > 0).then(|| crate::scenes::day_text(latest)),
                    streak: last("streak").max(last("local_streak")) as u32,
                }
            })
            .collect();
        self.friends = Friends {
            on: true,
            code: self.friends.code.clone(),
            notice: self.friends.notice.clone(),
            stale: self.friends.stale,
            busy: self.friends.busy,
            copied: self.friends.copied,
            incoming: list("incoming").iter().map(person).collect(),
            outgoing: list("outgoing").iter().map(person).collect(),
            friends: friends
                .iter()
                .zip(changed)
                .map(|(value, changed)| Friend {
                    changed,
                    person: person(value),
                    online: value["online"].as_bool().unwrap_or(false),
                    hosting: value["hosting"].as_object().map(|hosting| Hosting {
                        provider: hosting
                            .get("provider")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        people: hosting.get("people").and_then(Value::as_u64).unwrap_or(0) as u32,
                        seats: hosting.get("seats").and_then(Value::as_u64).unwrap_or(0) as u32,
                    }),
                    together: value["together"].as_object().map(|together| {
                        (
                            together.get("listened_ms").and_then(Value::as_u64).unwrap_or(0),
                            together.get("pods").and_then(Value::as_u64).unwrap_or(0) as u32,
                        )
                    }),
                })
                .collect(),
        };
        if let Some(page) = &mut self.more.beyond.friend {
            if let Some(friend) = self.friends.friends.iter().find(|f| f.person.id == page.id) {
                page.name.clone_from(&friend.person.name);
                page.hue = friend.person.hue;
            } else {
                self.more.beyond.friend = None;
            }
        }
        if self.removing.as_ref().is_some_and(|(id, _)| !self.friend_ids.contains(id)) {
            self.removing = None;
        }
        self.pictures_wanted();
    }

    /// Puts what the tray was told on the menu. On the window's thread.
    pub fn apply_tray(&mut self) {
        if let Some(lines) = self.tray_lines.take()
            && let Some(tray) = &mut self.tray
        {
            tray.put(lines.as_ref());
        }
    }
}

/// Whether a track played in the Pod, which is what gives it a card at its end.
fn played_something(view: &PodView) -> bool {
    !view.queue.history.is_empty() || view.queue.current.is_some()
}

/// The Pod from the engine's JSON, as the interface reads it.
pub fn read_view(view: &orca_engine::PodView) -> Option<PodView> {
    PodView::from_json(&serde_json::to_string(view).ok()?).ok()
}

/// The player a file or a Pod names.
pub fn player_named(name: &str) -> Option<Player> {
    serde_json::from_value(Value::String(name.to_owned())).ok()
}

/// A player's name, as the interface shows it.
pub fn display_name(player: Player) -> &'static str {
    use orca_interface::strings::players as names;
    match player {
        Player::Spotify => names::SPOTIFY,
        Player::Tidal => names::TIDAL,
        Player::YoutubeMusic => names::YOUTUBE_MUSIC,
        Player::Qobuz => names::QOBUZ,
        Player::AppleMusic => names::APPLE_MUSIC,
        Player::SoundCloud => names::SOUNDCLOUD,
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;

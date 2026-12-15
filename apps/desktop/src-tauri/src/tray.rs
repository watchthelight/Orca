// <wtl> project: orca | file: apps/desktop/src-tauri/src/tray.rs | author: watchthelight </wtl>
//! The tray icon and its menu.
//!
//! A click on the icon opens the window. The menu opens it or quits. While this window is in a
//! Pod the menu also says how the Pod stands and offers what can be done without the window:
//! play or pause, resync, and leaving or ending the Pod.
//!
//! Every line about the Pod comes from the engine's view and from what the follower measured.
//! "In sync" stands there only while the follower of this side holds the Pod's position, which
//! is what the page's own line of measurements says. An entry that cannot work is greyed out.
//! Where the line above it does not say why, its own words do.
//!
//! The words in [`words`] are the only text the shell itself puts on screen. A word the page
//! has too is spelled as the page spells it, and a test compares the two.
//!
//! The icon has two menus for the whole run, one for each case, and is handed the one that
//! fits. The entries of the Pod menu are changed in place. No menu is made or dropped while
//! Orca runs, so one that is open while the Pod changes stays good.
//!
//! Play, pause and resync go to the engine from here and not through the page, because the
//! page of a window nobody sees runs slowly. Leaving goes through the page: it asks first when
//! somebody else is in the Pod, and it shows the screen that follows.

use std::sync::{Mutex, MutexGuard, PoisonError};

use orca_engine::{Command, PodState, Role, Stage};
use orca_protocol::{LockState, PlayState, Presence};
use tauri::menu::{Menu, MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::pod::{Pods, tell};

/// Event that tells the page somebody chose to leave or end the Pod on the tray icon. The page
/// asks first when that ends the Pod for somebody else.
const LEAVE_ASKED: &str = "leave-asked";
/// Event that carries the [`orca_engine::Refusal`] of a request made on the tray icon.
const REFUSED: &str = "pod-refused";

/// The names the entries go by in the menu events. The two menus do not share an entry.
mod entry {
    pub const OPEN: &str = "open";
    pub const QUIT: &str = "quit";
    pub const STATE: &str = "state";
    pub const POD_OPEN: &str = "pod-open";
    pub const POD_QUIT: &str = "pod-quit";
    pub const ROLE: &str = "pod-role";
    pub const STATUS: &str = "pod-status";
    pub const TOGGLE: &str = "pod-toggle";
    pub const RESYNC: &str = "pod-resync";
    pub const LEAVE: &str = "pod-leave";
}

/// Everything the tray icon says.
mod words {
    pub const OPEN: &str = "Open Orca";
    pub const QUIT: &str = "Quit";
    pub const NO_POD: &str = "Not in a Pod";
    pub const HOST: &str = "Host";
    pub const GUEST: &str = "Guest";
    pub const CONNECTING: &str = "Connecting\u{2026}";
    pub const WAITING_FOR_HOST: &str = "Waiting for host";
    pub const RECONNECTING: &str = "Reconnecting\u{2026}";
    pub const DISCONNECTED: &str = "Disconnected";
    pub const WAITING_FOR_FRIEND: &str = "Waiting for someone to join";
    pub const IN_SYNC: &str = "In sync";
    pub const SYNCING: &str = "Syncing\u{2026}";
    pub const CONNECTED: &str = "Connected";
    pub const PLAY: &str = "Play";
    pub const PAUSE: &str = "Pause";
    pub const NOTHING_PLAYING: &str = "Nothing is playing";
    pub const PLAYBACK_LOCKED: &str = "The host has locked playback.";
    pub const RESYNC: &str = "Resync";
    pub const END_POD: &str = "End Pod";
    pub const LEAVE_POD: &str = "Leave Pod";
    /// What follows the name of somebody who asks to join.
    pub const WANTS_TO_JOIN: &str = " wants to join";
}

/// What the lines of the Pod menu depend on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    role: Role,
    stage: Stage,
    /// The Pod is over for this side.
    over: bool,
    /// The name of somebody who asks the host to join.
    asking: Option<String>,
    /// How the others stand: for a host the guest who stands worst (gone, then reconnecting,
    /// then here) of up to seven, for a guest the host. `None` while nobody else is in.
    friend: Option<Presence>,
    /// Whether this side may start and stop playback.
    may_play: bool,
    /// Whether the queue has an item at its mark.
    current: bool,
    /// What the Pod does with that item.
    play: PlayState,
    /// What the follower of this side last said about holding the Pod's position.
    lock: LockState,
}

impl Facts {
    /// Reads them from the engine's view and the follower's state.
    pub(crate) fn of(state: &PodState, lock: LockState) -> Self {
        let rank = |presence: &Presence| match presence {
            Presence::Gone => 2,
            Presence::Reconnecting => 1,
            Presence::Here => 0,
        };
        let friend = match state.role {
            // The host's tray speaks of the guest who stands worst, so one dropped guest of
            // seven is not hidden behind six who are here; a guest's tray of the host.
            Role::Host => state.guests.iter().map(|guest| guest.presence).max_by_key(rank),
            Role::Guest => state.host.as_ref().map(|host| host.presence),
        };
        Self {
            role: state.role,
            stage: state.stage,
            over: state.over.is_some(),
            asking: state.asking.as_ref().map(|asking| asking.name.clone()),
            friend,
            may_play: state.role == Role::Host || state.permissions.playback,
            current: state.queue.current.is_some(),
            play: state.playback.timeline.state,
            lock,
        }
    }
}

/// The play or pause entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Toggle {
    /// Starts playback.
    Play,
    /// Stops it.
    Pause,
    /// Greyed out, with the words it shows.
    Off(&'static str),
}

/// The entries of the Pod menu that change with the Pod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lines {
    role: &'static str,
    status: String,
    toggle: Toggle,
    /// Whether resync can be asked for.
    resync: bool,
    leave: &'static str,
}

/// How the Pod stands, in the fewest words. The first case that fits is the one shown.
fn status(facts: &Facts) -> String {
    let hosting = facts.role == Role::Host;
    match facts.stage {
        Stage::Connecting => return words::CONNECTING.to_owned(),
        Stage::Waiting => return words::WAITING_FOR_HOST.to_owned(),
        Stage::Away => return words::RECONNECTING.to_owned(),
        Stage::Open | Stage::Over => {}
    }
    if hosting && let Some(name) = &facts.asking {
        return format!("{name}{}", words::WANTS_TO_JOIN);
    }
    let fixed = match facts.friend {
        Some(Presence::Reconnecting) => words::RECONNECTING,
        Some(Presence::Gone) => words::DISCONNECTED,
        None if hosting => words::WAITING_FOR_FRIEND,
        Some(Presence::Here) | None => match facts.lock {
            LockState::Locked | LockState::Cooldown => words::IN_SYNC,
            LockState::Acquiring
            | LockState::Correcting
            | LockState::Stabilizing
            | LockState::Holding => words::SYNCING,
            LockState::Idle | LockState::Other => words::CONNECTED,
        },
    };
    fixed.to_owned()
}

/// The lines of the Pod menu, or `None` when this side is in no Pod that still runs.
pub(crate) fn lines(facts: &Facts) -> Option<Lines> {
    if facts.over || facts.stage == Stage::Over {
        return None;
    }
    let hosting = facts.role == Role::Host;
    let going = matches!(facts.play, PlayState::Playing | PlayState::Preparing);
    let toggle = if !facts.current {
        Toggle::Off(words::NOTHING_PLAYING)
    } else if facts.stage != Stage::Open {
        // The status line says why: the connection is not there.
        Toggle::Off(if going { words::PAUSE } else { words::PLAY })
    } else if !facts.may_play {
        Toggle::Off(words::PLAYBACK_LOCKED)
    } else if going {
        Toggle::Pause
    } else {
        Toggle::Play
    };
    Some(Lines {
        role: if hosting { words::HOST } else { words::GUEST },
        status: status(facts),
        toggle,
        resync: matches!(facts.stage, Stage::Open | Stage::Away),
        leave: if hosting { words::END_POD } else { words::LEAVE_POD },
    })
}

/// A menu takes the character after an `&` for a keyboard shortcut and does not show the `&`.
/// A name comes from the other person, so every `&` in it is doubled, which shows one.
fn as_written(text: &str) -> String {
    text.replace('&', "&&")
}

/// What the Pod menu shows now, and which Pod it is about.
#[derive(Debug, Default)]
struct Now {
    /// How many Pods this run has started.
    count: u64,
    /// The number of the Pod whose lines count, or zero between two Pods. A report about any
    /// other Pod comes from one that is gone and is dropped.
    pod: u64,
    lines: Option<Lines>,
}

/// The icon, its two menus and the entries that change. Kept by Tauri for the whole run.
struct Tray {
    icon: TrayIcon,
    outside: Menu<tauri::Wry>,
    inside: Menu<tauri::Wry>,
    role: MenuItem<tauri::Wry>,
    status: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    resync: MenuItem<tauri::Wry>,
    leave: MenuItem<tauri::Wry>,
    now: Mutex<Now>,
}

impl Tray {
    /// Plain values, so they are still good after a panic elsewhere.
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts `lines` on the menu. On the main thread only.
    fn put(&self, now: &mut Now, lines: Option<Lines>) {
        if now.lines == lines {
            return;
        }
        let done = match &lines {
            None => self.icon.set_menu(Some(self.outside.clone())),
            Some(new) => self.write(new).and_then(|()| match now.lines {
                Some(_) => Ok(()),
                None => self.icon.set_menu(Some(self.inside.clone())),
            }),
        };
        if let Err(error) = done {
            log::warn!(target: "orca::shell", "could not change the tray menu: {error}");
        }
        now.lines = lines;
    }

    fn write(&self, lines: &Lines) -> tauri::Result<()> {
        let (toggle, works) = match lines.toggle {
            Toggle::Play => (words::PLAY, true),
            Toggle::Pause => (words::PAUSE, true),
            Toggle::Off(why) => (why, false),
        };
        self.role.set_text(lines.role)?;
        self.status.set_text(as_written(&lines.status))?;
        self.toggle.set_text(toggle)?;
        self.toggle.set_enabled(works)?;
        self.resync.set_enabled(lines.resync)?;
        self.leave.set_text(lines.leave)
    }
}

/// Makes the icon and its two menus. Called once, while the shell is set up.
pub(crate) fn build(app: &tauri::App) -> tauri::Result<()> {
    let entry = |id: &str, text: &str, works: bool| {
        MenuItemBuilder::with_id(id, text).enabled(works).build(app)
    };
    let outside = MenuBuilder::new(app)
        .item(&entry(entry::OPEN, words::OPEN, true)?)
        .separator()
        .item(&entry(entry::STATE, words::NO_POD, false)?)
        .separator()
        .item(&entry(entry::QUIT, words::QUIT, true)?)
        .build()?;
    let role = entry(entry::ROLE, words::HOST, false)?;
    let status = entry(entry::STATUS, words::CONNECTED, false)?;
    let toggle = entry(entry::TOGGLE, words::PLAY, false)?;
    let resync = entry(entry::RESYNC, words::RESYNC, false)?;
    let leave = entry(entry::LEAVE, words::LEAVE_POD, true)?;
    let inside = MenuBuilder::new(app)
        .item(&entry(entry::POD_OPEN, words::OPEN, true)?)
        .separator()
        .items(&[&role, &status])
        .separator()
        .items(&[&toggle, &resync, &leave])
        .separator()
        .item(&entry(entry::POD_QUIT, words::QUIT, true)?)
        .build()?;
    let mut icon = TrayIconBuilder::with_id("orca")
        .tooltip("Orca")
        .menu(&outside)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| chosen(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main(tray.app_handle());
            }
        });
    if let Some(picture) = app.default_window_icon() {
        icon = icon.icon(picture.clone());
    }
    let icon = icon.build(app)?;
    app.manage(Tray {
        icon,
        outside,
        inside,
        role,
        status,
        toggle,
        resync,
        leave,
        now: Mutex::default(),
    });
    Ok(())
}

/// An entry of the menu was chosen.
fn chosen(app: &AppHandle, id: &str) {
    match id {
        entry::OPEN | entry::POD_OPEN => crate::show_main(app),
        entry::QUIT | entry::POD_QUIT => crate::quit_from_tray(app),
        entry::TOGGLE => {
            // What is sent is what the entry said when it was chosen.
            let shown = app.try_state::<Tray>().and_then(|tray| tray.now().lines.clone());
            match shown.map(|lines| lines.toggle) {
                Some(Toggle::Play) => send(app, Command::Play),
                Some(Toggle::Pause) => send(app, Command::Pause),
                Some(Toggle::Off(_)) | None => {}
            }
        }
        entry::RESYNC => send(app, Command::Resync),
        entry::LEAVE => {
            crate::show_main(app);
            tell(app, LEAVE_ASKED, ());
        }
        _ => {}
    }
}

/// Passes a request to the Pod. When the Pod refuses, the window comes up and the page says
/// why, because a menu that has closed cannot.
fn send(app: &AppHandle, command: Command) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Err(refusal) = app.state::<Pods>().command(command).await else { return };
        let window = app.clone();
        if let Err(error) = app.run_on_main_thread(move || crate::show_main(&window)) {
            log::warn!(target: "orca::shell", "could not show the window for a refusal: {error}");
        }
        tell(&app, REFUSED, refusal);
    });
}

/// Runs `work` with the tray on the main thread, where every change to a menu is made. The
/// caller does not wait for it.
fn on_main(app: &AppHandle, work: impl FnOnce(&Tray) + Send + 'static) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        if let Some(tray) = handle.try_state::<Tray>() {
            work(&tray);
        }
    });
    if let Err(error) = posted {
        log::warn!(target: "orca::shell", "could not reach the tray menu: {error}");
    }
}

/// A Pod starts. Returns its number, which goes with every report about it.
pub(crate) fn begin(app: &AppHandle) -> u64 {
    let Some(tray) = app.try_state::<Tray>() else { return 0 };
    let mut now = tray.now();
    now.count += 1;
    now.pod = now.count;
    now.pod
}

/// The lines of Pod `number` changed, or it is over (`None`).
pub(crate) fn show(app: &AppHandle, number: u64, lines: Option<Lines>) {
    on_main(app, move |tray| {
        let mut now = tray.now();
        if now.pod == number {
            tray.put(&mut now, lines);
        }
    });
}

/// Pod `number` is gone: nothing about it counts from here on.
pub(crate) fn end(app: &AppHandle, number: u64) {
    on_main(app, move |tray| {
        let mut now = tray.now();
        if now.pod == number {
            now.pod = 0;
            tray.put(&mut now, None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Facts, Lines, Toggle, as_written, lines, words};
    use orca_engine::{Role, Stage};
    use orca_protocol::{LockState, PlayState, Presence};

    /// A host and a guest in a Pod that plays and is held.
    fn playing(role: Role) -> Facts {
        Facts {
            role,
            stage: Stage::Open,
            over: false,
            asking: None,
            friend: Some(Presence::Here),
            may_play: true,
            current: true,
            play: PlayState::Playing,
            lock: LockState::Locked,
        }
    }

    fn shown(facts: &Facts) -> Lines {
        lines(facts).expect("a Pod that runs has lines")
    }

    #[test]
    fn a_pod_that_plays_offers_pause_and_says_what_the_follower_measured() {
        let host = shown(&playing(Role::Host));
        assert_eq!(
            host,
            Lines {
                role: words::HOST,
                status: words::IN_SYNC.to_owned(),
                toggle: Toggle::Pause,
                resync: true,
                leave: words::END_POD,
            }
        );
        let guest = shown(&playing(Role::Guest));
        assert_eq!((guest.role, guest.leave), (words::GUEST, words::LEAVE_POD));

        let correcting = Facts { lock: LockState::Correcting, ..playing(Role::Guest) };
        assert_eq!(shown(&correcting).status, words::SYNCING);
        let paused =
            Facts { play: PlayState::Paused, lock: LockState::Idle, ..playing(Role::Guest) };
        assert_eq!(shown(&paused).status, words::CONNECTED);
        assert_eq!(shown(&paused).toggle, Toggle::Play);
    }

    #[test]
    fn the_host_reads_who_is_at_the_door_and_who_is_missing() {
        let alone = Facts { friend: None, ..playing(Role::Host) };
        assert_eq!(shown(&alone).status, words::WAITING_FOR_FRIEND);
        assert_eq!(shown(&alone).toggle, Toggle::Pause);

        let asked = Facts { asking: Some("R&B fan".to_owned()), ..alone };
        assert_eq!(shown(&asked).status, "R&B fan wants to join");
        assert_eq!(as_written(&shown(&asked).status), "R&&B fan wants to join");

        let dropped = Facts { friend: Some(Presence::Reconnecting), ..playing(Role::Host) };
        assert_eq!(shown(&dropped).status, words::RECONNECTING);
    }

    #[test]
    fn a_guest_on_the_way_in_or_cut_off_can_leave_and_not_play() {
        let connecting = Facts {
            stage: Stage::Connecting,
            friend: None,
            current: false,
            play: PlayState::Idle,
            lock: LockState::Idle,
            ..playing(Role::Guest)
        };
        let lines = shown(&connecting);
        assert_eq!(lines.status, words::CONNECTING);
        assert_eq!(lines.toggle, Toggle::Off(words::NOTHING_PLAYING));
        assert!(!lines.resync);
        assert_eq!(lines.leave, words::LEAVE_POD);

        let waiting = Facts { stage: Stage::Waiting, ..connecting };
        assert_eq!(shown(&waiting).status, words::WAITING_FOR_HOST);

        let away = Facts { stage: Stage::Away, ..playing(Role::Guest) };
        assert_eq!(shown(&away).status, words::RECONNECTING);
        assert_eq!(shown(&away).toggle, Toggle::Off(words::PAUSE));
        assert!(shown(&away).resync);
    }

    #[test]
    fn a_guest_the_host_has_locked_out_reads_why() {
        let locked = Facts { may_play: false, ..playing(Role::Guest) };
        assert_eq!(shown(&locked).toggle, Toggle::Off(words::PLAYBACK_LOCKED));
        let empty = Facts { current: false, play: PlayState::Idle, ..locked };
        assert_eq!(shown(&empty).toggle, Toggle::Off(words::NOTHING_PLAYING));
    }

    #[test]
    fn a_pod_that_is_over_has_no_lines() {
        assert_eq!(lines(&Facts { over: true, ..playing(Role::Host) }), None);
        assert_eq!(lines(&Facts { stage: Stage::Over, ..playing(Role::Guest) }), None);
    }

    /// The page's catalog writes a character outside ASCII as an escape of four hex digits.
    fn as_the_page_writes(word: &str) -> String {
        word.chars()
            .map(
                |c| if c.is_ascii() { c.to_string() } else { format!("{}u{:04x}", '\\', c as u32) },
            )
            .collect()
    }

    #[test]
    fn words_the_page_has_too_are_spelled_as_the_page_spells_them() {
        let pod = include_str!("../../src/strings/pod.ts");
        for word in [
            words::HOST,
            words::CONNECTING,
            words::WAITING_FOR_HOST,
            words::RECONNECTING,
            words::DISCONNECTED,
            words::WAITING_FOR_FRIEND,
            words::IN_SYNC,
            words::SYNCING,
            words::PLAY,
            words::PAUSE,
            words::NOTHING_PLAYING,
            words::PLAYBACK_LOCKED,
            words::RESYNC,
            words::END_POD,
            words::LEAVE_POD,
        ] {
            let quoted = format!("\"{}\"", as_the_page_writes(word));
            assert!(pod.contains(&quoted), "{quoted} is not in strings/pod.ts");
        }
        let asking = format!("${{name}}{}`", words::WANTS_TO_JOIN);
        assert!(pod.contains(&asking), "{asking} is not in strings/pod.ts");
        let players = include_str!("../../src/strings/players.ts");
        assert!(players.contains(&format!("\"{}\"", words::CONNECTED)));
    }
}

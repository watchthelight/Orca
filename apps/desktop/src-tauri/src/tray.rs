// <wtl> project: orca | file: apps/desktop/src-tauri/src/tray.rs | author: watchthelight </wtl>
//! The tray icon and its menu.
//!
//! A click on the icon opens the window. The menu opens it or quits. While this window is in a
//! Pod the menu also says how the Pod stands and offers what can be done without the window:
//! play or pause, resync, and leaving or ending the Pod.
//!
//! What the lines say, and what a chosen entry means, is decided in `orca_app::tray` and
//! [`orca_app::App`]. This module only draws them: the icon, its two menus, and the entries
//! that change.
//!
//! The icon has two menus for the whole run, one for each case, and is handed the one that
//! fits. The entries of the Pod menu are changed in place. No menu is made or dropped while
//! Orca runs, so one that is open while the Pod changes stays good.

use std::sync::Mutex;

use orca_app::App;
use orca_app::tray::{Lines, Toggle, as_written, words};
use tauri::menu::{Menu, MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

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
    /// Whether the icon has the Pod menu now.
    in_pod: Mutex<bool>,
}

impl Tray {
    /// Puts `lines` on the menu. On the main thread only.
    fn put(&self, lines: Option<Lines>) {
        let mut in_pod = self.in_pod.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let done = match &lines {
            None => self.icon.set_menu(Some(self.outside.clone())),
            Some(new) => self.write(new).and_then(|()| {
                if *in_pod { Ok(()) } else { self.icon.set_menu(Some(self.inside.clone())) }
            }),
        };
        if let Err(error) = done {
            log::warn!(target: "orca::shell", "could not change the tray menu: {error}");
        }
        *in_pod = lines.is_some();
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
        in_pod: Mutex::new(false),
    });
    Ok(())
}

/// An entry of the menu was chosen.
fn chosen(app: &AppHandle, id: &str) {
    let core = app.state::<App>();
    match id {
        entry::OPEN | entry::POD_OPEN => crate::show_main(app),
        entry::QUIT | entry::POD_QUIT => core.quit_from_tray(),
        entry::TOGGLE => core.tray_toggle(),
        entry::RESYNC => core.tray_resync(),
        entry::LEAVE => core.tray_leave(),
        _ => {}
    }
}

/// The lines of the Pod menu changed, or the Pod is over (`None`). The change is made on the
/// main thread, where every change to a menu is made. The caller does not wait for it.
pub(crate) fn apply(app: &AppHandle, lines: Option<Lines>) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        if let Some(tray) = handle.try_state::<Tray>() {
            tray.put(lines);
        }
    });
    if let Err(error) = posted {
        log::warn!(target: "orca::shell", "could not reach the tray menu: {error}");
    }
}

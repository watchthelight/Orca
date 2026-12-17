// <wtl> project: orca | file: apps/native/src/tray.rs | author: watchthelight </wtl>
//! The tray icon and its menu (apps/desktop/src-tauri/src/tray.rs, over `tray-icon` here).
//!
//! A click on the icon opens the window. The menu opens it or quits. While this window is in a
//! Pod the menu also says how the Pod stands and offers what can be done without the window:
//! play or pause, resync, and leaving or ending the Pod. The words and what an entry means are
//! decided in `orca_app::tray` and `orca_app::App`; this file draws the entries and changes
//! them.
//!
//! The icon has two menus for the whole run, one for each case, and is handed the one that
//! fits. The entries of the Pod menu are changed in place. No menu is made or dropped while
//! Orca runs, so one that is open while the Pod changes stays good. Every call here is made on
//! the window's thread, which owns the menu items.

use orca_app::App;
use orca_app::tray::{Lines, Toggle, as_written, words};
use orca_ui::window::Waker;
use tray_icon::menu::{IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The ids of the entries. The two menus do not share an entry.
mod entry {
    pub const OPEN: &str = "open";
    pub const QUIT: &str = "quit";
    pub const POD_OPEN: &str = "pod-open";
    pub const POD_QUIT: &str = "pod-quit";
    pub const TOGGLE: &str = "pod-toggle";
    pub const RESYNC: &str = "pod-resync";
    pub const LEAVE: &str = "pod-leave";
}

/// What an entry does, apart from the shell's own decisions: bring the window up, or ask the
/// shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    Show,
    Quit,
    Toggle,
    Resync,
    Leave,
}

/// The entry an id names.
pub fn chosen(id: &str) -> Option<Chosen> {
    Some(match id {
        entry::OPEN | entry::POD_OPEN => Chosen::Show,
        entry::QUIT | entry::POD_QUIT => Chosen::Quit,
        entry::TOGGLE => Chosen::Toggle,
        entry::RESYNC => Chosen::Resync,
        entry::LEAVE => Chosen::Leave,
        _ => return None,
    })
}

/// The icon, its two menus and the entries that change.
#[allow(missing_debug_implementations)]
pub struct Tray {
    icon: TrayIcon,
    outside: Menu,
    inside: Menu,
    role: MenuItem,
    status: MenuItem,
    toggle: MenuItem,
    resync: MenuItem,
    leave: MenuItem,
    in_pod: bool,
}

impl Tray {
    /// Makes the icon and its menus, and has the choices go to the shell. Clicks and choices
    /// run on the window's thread; none of them waits.
    pub fn build(core: &App, waker: &Waker) -> Result<Self, String> {
        let item = |id: &str, text: &str, works: bool| MenuItem::with_id(id, text, works, None);
        let separator = PredefinedMenuItem::separator();
        let outside = Menu::new();
        let open = item(entry::OPEN, words::OPEN, true);
        let none = item("state", words::NO_POD, false);
        let quit = item(entry::QUIT, words::QUIT, true);
        outside
            .append_items(&[&open, &separator, &none, &PredefinedMenuItem::separator(), &quit])
            .map_err(|error| error.to_string())?;
        let role = item("pod-role", words::HOST, false);
        let status = item("pod-status", words::CONNECTED, false);
        let toggle = item(entry::TOGGLE, words::PLAY, false);
        let resync = item(entry::RESYNC, words::RESYNC, false);
        let leave = item(entry::LEAVE, words::LEAVE_POD, true);
        let pod_open = item(entry::POD_OPEN, words::OPEN, true);
        let pod_quit = item(entry::POD_QUIT, words::QUIT, true);
        let inside = Menu::new();
        let parts: [&dyn IsMenuItem; 10] = [
            &pod_open,
            &PredefinedMenuItem::separator(),
            &role,
            &status,
            &PredefinedMenuItem::separator(),
            &toggle,
            &resync,
            &leave,
            &PredefinedMenuItem::separator(),
            &pod_quit,
        ];
        inside.append_items(&parts).map_err(|error| error.to_string())?;

        let picture = crate::icon::rgba(32)
            .and_then(|pixels| Icon::from_rgba(pixels, 32, 32).ok())
            .ok_or("the tray picture could not be drawn")?;
        let icon = TrayIconBuilder::new()
            .with_tooltip("Orca")
            .with_icon(picture)
            .with_menu(Box::new(outside.clone()))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|error| error.to_string())?;

        let (shell, window) = (core.clone(), waker.clone());
        let _ = MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            match chosen(event.id().as_ref()) {
                Some(Chosen::Show) => window.show(),
                Some(Chosen::Quit) => shell.quit_from_tray(),
                Some(Chosen::Toggle) => shell.tray_toggle(),
                Some(Chosen::Resync) => shell.tray_resync(),
                Some(Chosen::Leave) => shell.tray_leave(),
                None => {}
            }
        })));
        let window = waker.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window.show();
            }
        }));
        Ok(Self { icon, outside, inside, role, status, toggle, resync, leave, in_pod: false })
    }

    /// Puts `lines` on the menu: the Pod menu with its entries written, or the menu for no Pod.
    pub fn put(&mut self, lines: Option<&Lines>) {
        match lines {
            None => self.icon.set_menu(Some(Box::new(self.outside.clone()))),
            Some(lines) => {
                let (toggle, works) = match lines.toggle {
                    Toggle::Play => (words::PLAY, true),
                    Toggle::Pause => (words::PAUSE, true),
                    Toggle::Off(why) => (why, false),
                };
                self.role.set_text(lines.role);
                self.status.set_text(as_written(&lines.status));
                self.toggle.set_text(toggle);
                self.toggle.set_enabled(works);
                self.resync.set_enabled(lines.resync);
                self.leave.set_text(lines.leave);
                if !self.in_pod {
                    self.icon.set_menu(Some(Box::new(self.inside.clone())));
                }
            }
        }
        self.in_pod = lines.is_some();
    }
}

#[cfg(test)]
mod tests {
    use super::{Chosen, chosen};

    #[test]
    fn every_entry_of_either_menu_means_one_thing() {
        assert_eq!(chosen("open"), Some(Chosen::Show));
        assert_eq!(chosen("pod-open"), Some(Chosen::Show));
        assert_eq!(chosen("quit"), Some(Chosen::Quit));
        assert_eq!(chosen("pod-quit"), Some(Chosen::Quit));
        assert_eq!(chosen("pod-toggle"), Some(Chosen::Toggle));
        assert_eq!(chosen("pod-resync"), Some(Chosen::Resync));
        assert_eq!(chosen("pod-leave"), Some(Chosen::Leave));
        assert_eq!(chosen("pod-role"), None);
        assert_eq!(chosen("state"), None);
    }
}

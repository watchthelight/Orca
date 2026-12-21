// <wtl> project: orca | file: crates/app/src/lib.rs | author: watchthelight </wtl>
//! What the Orca shell does, without a window.
//!
//! The commands the interface may call are methods of [`App`] here, with the names and the
//! argument and result types they have always had. A front end (the WebView shell in
//! `apps/desktop/src-tauri`, or the native one) builds an [`App`] once with a [`Host`] that
//! gives it what only a window system has: the data folder, the resource folder, a way to
//! leave. Everything the page used to hear as an event comes out of the [`Event`] stream, either
//! through [`App::on_event`] (called in place, in order, never dropped) or through
//! [`App::subscribe`] (a channel that wakes a front end that polls).
//!
//! A Pod belongs to the shell and not to a window ([`pod`]). The words and the decisions of the
//! tray menu are in [`tray`]; the menu itself is the front end's. The decisions about closing
//! the window during a Pod, about a link opened outside Orca and about quitting are here too;
//! the window calls are not.
//!
//! The JSON every result serializes to is the JSON the WebView page reads. It must not change.

pub mod accounts;
mod app;
pub mod avatar;
pub mod cover;
pub mod diag;
pub mod discord;
mod event;
pub mod friends;
pub mod library;
pub mod liminal;
pub mod lyrics;
pub mod players;
pub mod pod;
pub mod scheme;
mod short_link;
pub mod skymap;
mod spotify_queue;
pub mod startup;
pub mod tray;
pub mod update;
pub mod webcontrol;

#[cfg(test)]
mod app_tests;

use orca_protocol::invite::{Invitation, MAX_LINK_CHARS};

pub use app::{
    AFTER_UPDATE, App, AppInfo, CloseAction, Config, Host, InstallationState, StartupDriver,
    wait_for_replaced_copy,
};
pub use event::Event;

/// Fault switches, for looking at the stall and failure notices on a real window. They exist in
/// debug builds only: a release build never reads them.
///
/// - `ORCA_DEV_HOLD_INTERFACE`: the interface's report is ignored, so the last stage stays open.
/// - `ORCA_DEV_FAIL_MAIN`: the main window is not created, as if the system had refused it.
#[cfg(debug_assertions)]
pub fn dev_fault(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

#[cfg(not(debug_assertions))]
pub fn dev_fault(_name: &str) -> bool {
    false
}

/// `ORCA_DEV_MANY`: this copy runs next to others. Without it a second start hands over its
/// arguments and ends, as in every release build. The end-to-end script runs two copies on one
/// computer and sets it. Debug builds only: a release build never reads it.
#[cfg(debug_assertions)]
pub fn dev_many() -> bool {
    std::env::var_os("ORCA_DEV_MANY").is_some()
}

#[cfg(not(debug_assertions))]
pub fn dev_many() -> bool {
    false
}

/// The invitation link among the arguments Orca was started with, the program's own name left
/// out, if there is one.
///
/// When somebody opens an `orca://` address, Windows starts Orca with that address as an
/// argument. Whoever wrote the address chose every byte of it, and any program on the computer
/// can start Orca with any arguments. So an argument counts only when the invitation grammar
/// accepts the whole of it as an `orca:` link, and no other argument means anything to Orca.
/// Nothing is looked up or contacted here. The link goes into the join field, and joining
/// waits for the button.
pub fn opened_link(arguments: impl IntoIterator<Item = String>) -> Option<String> {
    arguments.into_iter().find_map(|argument| {
        let text = argument.trim();
        let is_link = text.len() <= MAX_LINK_CHARS
            && text.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("orca:"))
            && Invitation::parse(text).is_ok();
        is_link.then(|| text.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::opened_link;

    fn link_in(arguments: &[&str]) -> Option<String> {
        opened_link(arguments.iter().map(|argument| (*argument).to_owned()))
    }

    #[test]
    fn only_a_whole_invitation_link_counts_among_the_arguments() {
        assert_eq!(link_in(&["orca://join/K7VX4P"]).as_deref(), Some("orca://join/K7VX4P"));
        assert_eq!(link_in(&["ORCA://join/k7vx4p/"]).as_deref(), Some("ORCA://join/k7vx4p/"));
        assert_eq!(
            link_in(&["--flag", " orca://join/K7VX4P ", "orca://join/AAAAAA"]).as_deref(),
            Some("orca://join/K7VX4P")
        );
        let long = format!("orca://join/{}", "A".repeat(400));
        for not_a_link in [
            "",
            "K7VX4P",
            "https://example.org/join#K7VX4P",
            "orca://open/K7VX4P",
            "orca://join/K7VX4P?x=1",
            "orca://join/K7VX4P\" --flag",
            "orca://join/K7VX4P|--flag",
            "orca://join/../../Windows",
            "orca:K7VX4P",
            "orc",
            long.as_str(),
        ] {
            assert_eq!(link_in(&[not_a_link]), None, "{not_a_link}");
        }
        assert_eq!(link_in(&[]), None);
    }
}

#[cfg(all(test, debug_assertions))]
mod friends_live;

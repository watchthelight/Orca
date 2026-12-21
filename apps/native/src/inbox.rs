// <wtl> project: orca | file: apps/native/src/inbox.rs | author: watchthelight </wtl>
//! How what happens on other threads reaches the window.
//!
//! The shell library raises events on whatever thread did the work, and every call that can
//! take time runs on the tokio runtime. The window's state lives on the window's thread alone,
//! so each thread puts what it has into the inbox and wakes the window, and the window takes
//! the lot out at the start of its next frame. Nothing here waits for the window.

use std::sync::{Mutex, OnceLock, PoisonError};

use crate::discord_call::Reading;
use orca_app::Event;
use orca_app::players::{Player, PlayerStatus};
use orca_app::pod::StartFailure;
use orca_players::Outputs;
use orca_ui::window::Waker;
use serde_json::Value;

/// One thing that happened off the window's thread.
#[derive(Debug)]
pub enum Msg {
    /// A local Discord timing sample for the current monitor.
    Call(u64, Option<Reading>, Outputs),
    CueFailed(u64),
    /// The shell raised an event.
    Event(Event),
    /// A Pod was asked for and the shell answered.
    Started {
        turn: u64,
        player: Player,
        invitation: bool,
        result: Result<(), StartFailure>,
    },
    /// The Pod the window let go of is closed in the shell.
    Closed,
    /// The Pod as the shell holds it, read after a start.
    Pod(u64, Option<Box<orca_engine::PodView>>),
    /// A reading of the players, or why there is none.
    Statuses(Result<Vec<PlayerStatus>, String>),
    /// Something to say under the player's row: why opening or restarting did not work.
    PlayerNote(Option<String>),
    /// The version the shell reports.
    Version(String),
    /// A request to the Pod was refused, in words.
    Refused(String),
    /// A Pod command was refused, as the engine serialized the refusal: said in the words of the
    /// view as it stands when it is read (a lock is named only when the view confirms it).
    Declined(u64, serde_json::Value),
    /// Somebody in the Pod was asked to be friends: whether the two are friends now, or why not.
    Befriended {
        id: String,
        name: String,
        result: Result<bool, String>,
    },
    /// A crash note the last run left, if any.
    Crash(Option<Box<orca_diag::crash::Note>>),
    /// An invitation link opened outside Orca, handed out by the shell.
    Link(Option<String>),
    /// The friends page, as the shell serializes it, or why not.
    Friends(u64, Result<Value, String>),
    /// A new friend code, or why not.
    Code(Result<String, String>),
    /// A friend call changed something and the list has to be read again.
    FriendsChanged(Result<(), String>),
    /// The bytes of a cover, or none.
    Cover {
        key: String,
        bytes: Option<Vec<u8>>,
    },
    /// A friend's or a host's picture, decoded: width, height and RGBA pixels, or none.
    Picture {
        id: String,
        asked: std::time::Instant,
        pixels: Option<(i32, i32, Vec<u8>)>,
    },
    /// How each service's sign-in stands.
    Accounts(Vec<orca_app::accounts::Account>),
    /// What an update check found, or why it failed. `asked` is whether the person asked.
    Checked {
        state: Result<orca_app::update::UpdateState, String>,
        asked: bool,
    },
    /// An update was installed (this program ends) or why not.
    Installed(Result<(), String>),
    Installation(crate::installation::Reply),
    /// This month's Pod time, as the shell serializes it.
    Summary(Option<Value>),
    /// Where this computer is, for the live sky, or why not.
    Place(Result<[f64; 2], String>),
    /// A success is felt in Settings at this group (a sign-in that came back).
    Felt(&'static str, String),
    /// The desktop shortcut after a change, or why it did not change.
    Shortcut(Result<Option<bool>, String>),
    /// The desktop shortcut as it was read again when the window came back to the focus.
    ShortcutRead(Result<Option<bool>, String>),
    /// A link to put on the clipboard, once the short form is made.
    Copy(String),
    /// What the Pod says this side can look things up in, and whether the library can be read.
    Reach {
        generation: u64,
        reach: Option<orca_app::pod::Reach>,
        reachable: bool,
        why: Option<String>,
    },
    /// What a page of Settings asked for came back (more_pages.rs).
    More(crate::more_pages::Reply),
    /// The answer to a search of the add panel, for the search that was sent as `turn`.
    Found {
        generation: u64,
        turn: u64,
        query: String,
        link: bool,
        result: Result<crate::finds::Answer, String>,
    },
    /// What the library answered the add panel, or the program's own account of a change.
    Library(u64, crate::library::Answered),
    /// What came back for the stage's heart.
    Heart(crate::heart::Answered),
    /// A reaction's press was answered (its place among the four), refused or not.
    Reacted(u64, usize),
    /// Tracks were put into the queue from the add panel, or the Pod would not take them.
    Added {
        generation: u64,
        keys: Vec<String>,
        ok: bool,
        note_used: bool,
    },
    /// The report the person sent has gone, or why not.
    Sent(Result<String, String>),
    /// The shell's answer to the phone's panel: whether Web Control runs, a start, a stop.
    Phone(u64, crate::phone::Answer),
    /// The Pod answered a move of a queue row asked for as `key`: whether it agreed.
    Moved {
        key: u64,
        ok: bool,
    },
    /// A link pasted for a queue row was taken, or why not, in words.
    Attached {
        item: String,
        result: Result<(), String>,
    },
    /// The Pod answered the chat line that was sent: whether it took it.
    ChatDone {
        turn: u64,
        ok: bool,
    },
    /// The Pods hosts listed, as the service serializes them, or why not.
    Listed(u64, Result<serde_json::Value, String>),
    /// The service's answer to a friend request: whether the two are friends now.
    Asked(Result<bool, String>),
    /// Where this computer is, asked for by the intro's button, or why not.
    IntroPlace(Result<[f64; 2], String>),
    /// The friends choice of the intro went through, or why not.
    IntroFriends(Result<(), String>),
    /// Something to say on the Friends screen once the work behind it is done.
    Note(String),
}

/// Where the threads leave messages for the window.
#[derive(Debug, Default)]
pub struct Inbox {
    queue: Mutex<Vec<Msg>>,
    waker: OnceLock<Waker>,
}

impl Inbox {
    /// The window's waker, once the loop runs.
    pub fn attach(&self, waker: Waker) {
        let _ = self.waker.set(waker);
    }

    /// Leaves a message and wakes the window. Safe from any thread.
    pub fn post(&self, message: Msg) {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).push(message);
        if let Some(waker) = self.waker.get() {
            waker.wake();
        }
    }

    /// Everything left so far, in the order it was left.
    pub fn take(&self) -> Vec<Msg> {
        std::mem::take(&mut *self.queue.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The window's waker, for what needs it by itself.
    pub fn waker(&self) -> Option<&Waker> {
        self.waker.get()
    }
}

#[cfg(test)]
mod tests {
    use super::{Inbox, Msg};

    #[test]
    fn messages_come_out_in_the_order_they_went_in_and_only_once() {
        let inbox = Inbox::default();
        inbox.post(Msg::Closed);
        inbox.post(Msg::Version("2.6.0".into()));
        let taken = inbox.take();
        assert!(matches!(taken.as_slice(), [Msg::Closed, Msg::Version(v)] if v == "2.6.0"));
        assert!(inbox.take().is_empty());
    }
}

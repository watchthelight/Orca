// <wtl> project: orca | file: apps/native/src/more_pages.rs | author: watchthelight </wtl>
//! The pages Settings shows in place of a category, and what they do (screens/Settings.svelte,
//! screens/SettingsFriends.svelte, ui/FriendPage.svelte): the licenses, the policies, what the
//! next usage report holds, the friend settings with "Forget my Orca id", and a friend's page.
//!
//! The calls that can take time run on the runtime and come back as a `Reply` in the inbox.

use orca_app::friends::{FriendStats, FriendsState};
use orca_interface::longtext::LongText;
use orca_interface::screens::friends;
use orca_interface::screens::settings::Pane;
use orca_interface::screens::settings_panes::{
    self as panes, Facts, FriendChoices, FriendPage, Inner, PageState, Preview, page_keys,
    page_words,
};
use orca_ui::anim::{Key, sub};

use crate::inbox::Msg;
use crate::shell::Shell;
use crate::words::{self, Words};

#[cfg(test)]
#[path = "more_pages_tests.rs"]
mod tests;

/// What a call of these pages came back with.
#[derive(Debug)]
pub enum Reply {
    /// The license texts, or why not.
    Licenses(Result<String, String>),
    /// The friend settings as the program has them, read again.
    FriendsState(Result<FriendsState, String>),
    /// A change to the friend settings came back.
    FriendsSet(Result<FriendsState, String>),
    /// "Forget my Orca id" came back.
    Forgot(Result<(), String>),
    /// The log as it will be sent: Orca's version, the Windows build, the end of the log.
    LogsPreview((String, String, String)),
    /// The log went (its reference), or why not.
    LogsSent(Result<String, String>),
    /// A friend's numbers, for the page of `id`.
    Stats { id: String, result: Box<Result<FriendStats, String>> },
    /// The picture choices of Profile.
    Picture(Box<crate::more_picture::Pic>),
}

/// The words of "Forget your Orca id?".
pub fn forget_question() -> Words {
    Words {
        title: page_words::FORGET_TITLE.into(),
        line: page_words::FORGET_LINE.into(),
        confirm: page_words::FORGET_YES.into(),
        cancel: page_words::FORGET_NO,
    }
}

fn choices_of(state: &FriendsState) -> FriendChoices {
    FriendChoices {
        on: state.on,
        show_online: state.show_online,
        list_pod: state.list_pod,
        share_stats: state.share_stats,
        has_id: state.id.is_some(),
    }
}

/// The numbers of a friend's page: the service's while both keep them, else this computer's.
pub fn facts_of(stats: &FriendStats, day: impl Fn(u64) -> String) -> Facts {
    let shared = stats.shared.as_ref();
    let local = stats.local.as_ref();
    let listened = shared.map(|s| s.listened_ms).or(local.map(|l| l.listened_ms)).unwrap_or(0);
    let pods = shared.map(|s| s.pods).or(local.map(|l| u64::from(l.pods))).unwrap_or(0);
    let first = shared
        .and_then(|s| s.first_ms)
        .or_else(|| local.filter(|l| l.first_ms > 0).map(|l| l.first_ms));
    Facts {
        this_computer: shared.is_none() && local.is_some(),
        listened_ms: listened,
        pods: u32::try_from(pods).unwrap_or(u32::MAX),
        first: first.map(day),
        loved: shared
            .map(|s| u32::try_from(s.loved).unwrap_or(u32::MAX))
            .unwrap_or(stats.local_loved),
        streak: shared.map_or(stats.local_streak, |s| s.streak),
        longest: shared.map_or(stats.local_longest, |s| s.longest),
        shared: shared.is_some(),
        tracks: shared
            .map(|s| s.tracks.iter().map(|t| (t.title.clone(), t.artist.clone(), t.ms)).collect())
            .unwrap_or_default(),
        artists: shared
            .map(|s| s.artists.iter().map(|a| (a.artist.clone(), a.ms)).collect())
            .unwrap_or_default(),
    }
}

impl Shell {
    /// The tab chosen: a long text is closed, and a friend's page or the friend settings stand
    /// only in Friends.
    pub fn more_tab(&mut self, to: Pane) {
        let beyond = &mut self.more.beyond;
        // The page of friend settings is not a long text: the tab of its own category leaves
        // it where it is, as `show` of the page does.
        if !(beyond.inner == Some(Inner::FriendSettings) && to == Pane::Friends) {
            beyond.inner = None;
        }
        if to != Pane::Friends {
            beyond.friend = None;
        }
    }

    /// Reads what the next report holds from the usage state.
    pub fn more_usage(&mut self, state: &orca_app::diag::UsageState) {
        let counts = serde_json::to_value(&state.preview).unwrap_or(serde_json::Value::Null);
        let zero =
            |key: &str| counts.get(key).and_then(serde_json::Value::as_u64).unwrap_or(0) == 0;
        let none =
            counts.get("pods").and_then(serde_json::Value::as_array).is_none_or(Vec::is_empty);
        self.more.preview = if !state.enabled {
            Preview::Off
        } else if none
            && zero("searches")
            && zero("links_pasted")
            && zero("compact_player")
            && zero("crashes")
        {
            Preview::Nothing
        } else {
            Preview::Counted
        };
        let text = serde_json::to_string_pretty(&counts).unwrap_or_default();
        if text != self.more.preview_text {
            self.more.beyond.usage_preview = Some(LongText::new(text.clone()));
            self.more.preview_text = text;
        }
    }

    /// Reads the friend settings off the window's thread.
    pub fn read_friend_choices(&mut self) {
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            let state = core.friends_state();
            inbox.post(Msg::More(Reply::FriendsState(Ok(state))));
        });
    }

    /// A control of a page of Settings was pressed. Whether it was one of theirs.
    pub fn more_keys(&mut self, pressed: Key) -> bool {
        if self.picture_key(pressed) || self.liminal_key(pressed) {
            return true;
        }
        use panes::keys as k;
        if pressed == page_keys::BACK {
            if let Some(was) = self.more.beyond.inner.take() {
                self.focus_inner_closed(was != Inner::FriendSettings);
            }
        } else if pressed == k::PRIVACY {
            self.open_inner(Inner::Privacy, k::PRIVACY);
        } else if pressed == k::TERMS {
            self.open_inner(Inner::Terms, k::TERMS);
        } else if pressed == k::LICENSES {
            self.more.license_notice = None;
            let (core, inbox) = (self.core.clone(), self.inbox.clone());
            self.core.spawn(async move {
                inbox.post(Msg::More(Reply::Licenses(core.license_notices())));
            });
        } else if pressed == k::SEE_WHAT {
            self.more.see_open = !self.more.see_open;
        } else if pressed == k::FRIEND_SETTINGS {
            self.more.beyond.friend = None;
            self.more.beyond.friend_settings.notice = None;
            self.open_inner(Inner::FriendSettings, k::FRIEND_SETTINGS);
            self.read_friend_choices();
        } else if pressed == page_keys::FS_RETRY {
            self.more.beyond.friend_settings.unread = false;
            self.read_friend_choices();
        } else if pressed == page_keys::FS_ON
            || pressed == page_keys::FS_ONLINE
            || pressed == page_keys::FS_LIST_POD
            || pressed == page_keys::FS_STATS
        {
            self.switch_friends(pressed);
        } else if pressed == page_keys::FS_FORGET {
            if !self.more.friends_busy {
                self.more.forget_asked = true;
            }
        } else if pressed == page_keys::FRIEND_BACK {
            self.more.beyond.friend = None;
        } else if pressed == page_keys::FRIEND_REMOVE {
            if let Some(page) = self.more.beyond.friend.clone()
                && let Some(at) =
                    self.friends.friends.iter().position(|f| f.person.name == page.name)
                && let Some(id) = self.friend_ids.get(at).cloned()
                && !page.busy
            {
                self.removing = Some((id, page.name));
            }
        } else if pressed == page_keys::FRIEND_RETRY {
            if let Some(at) = self.friend_at_page() {
                self.open_friend(at);
            }
        } else {
            return self.more_friend_row(pressed);
        }
        true
    }

    /// A friend's row in the list was pressed: its page opens.
    fn more_friend_row(&mut self, pressed: Key) -> bool {
        if self.settings_pane != Pane::Friends {
            return false;
        }
        for at in 0..self.friend_ids.len() {
            if pressed == sub(friends::keys::OPEN, at as u64) {
                self.open_friend(at);
                return true;
            }
        }
        false
    }

    fn friend_at_page(&self) -> Option<usize> {
        let name = &self.more.beyond.friend.as_ref()?.name;
        self.friends.friends.iter().position(|f| &f.person.name == name)
    }

    fn open_inner(&mut self, which: Inner, opener: Key) {
        self.more.beyond.inner = Some(which);
        self.focus_inner_opened(opener, which != Inner::FriendSettings);
    }

    /// A friend's page opens and asks for the numbers.
    fn open_friend(&mut self, at: usize) {
        let (Some(friend), Some(id)) =
            (self.friends.friends.get(at), self.friend_ids.get(at).cloned())
        else {
            return;
        };
        self.more.beyond.friend = Some(FriendPage {
            name: friend.person.name.clone(),
            hue: friend.person.hue,
            state: PageState::Loading,
            busy: false,
        });
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            let result = core.friends_stats(id.clone()).await;
            inbox.post(Msg::More(Reply::Stats { id, result: Box::new(result) }));
        });
    }

    /// One of the four friend choices is switched (`switchFriends`).
    fn switch_friends(&mut self, pressed: Key) {
        let Some(now) = self.more.beyond.friend_settings.choices else { return };
        if self.more.friends_busy || (!now.on && pressed != page_keys::FS_ON) {
            return;
        }
        let mut next = now;
        if pressed == page_keys::FS_ON {
            next.on = !now.on;
        } else if pressed == page_keys::FS_ONLINE {
            next.show_online = !now.show_online;
        } else if pressed == page_keys::FS_LIST_POD {
            next.list_pod = !now.list_pod;
        } else {
            next.share_stats = !now.share_stats;
        }
        self.more.friends_busy = true;
        self.more.beyond.friend_settings.busy = true;
        self.more.beyond.friend_settings.notice = None;
        let name = self.name.clone();
        let hue = self.store.hue();
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            let result = core
                .friends_set(
                    next.on,
                    next.show_online,
                    next.list_pod,
                    Some(next.share_stats),
                    name,
                    hue,
                )
                .await;
            inbox.post(Msg::More(Reply::FriendsSet(result)));
        });
    }

    /// "Forget my Orca id" was answered.
    pub fn forget_answered(&mut self, yes: bool) {
        self.more.forget_asked = false;
        if !yes {
            return;
        }
        self.more.friends_busy = true;
        self.more.beyond.friend_settings.busy = true;
        self.more.beyond.friend_settings.notice = None;
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            inbox.post(Msg::More(Reply::Forgot(core.friends_forget().await)));
        });
    }

    /// What a call of these pages came back with.
    pub fn more_reply(&mut self, reply: Reply) {
        match reply {
            reply @ (Reply::LogsPreview(_) | Reply::LogsSent(_)) => self.logs_reply(reply),
            Reply::Picture(pic) => self.picture_reply(*pic),
            Reply::Licenses(Ok(text)) => {
                self.more.beyond.licenses = LongText::new(text);
                self.open_inner(Inner::Licenses, panes::keys::LICENSES);
            }
            Reply::Licenses(Err(reason)) => {
                self.more.license_notice = Some(if reason == "missing" {
                    panes::words::LICENSES_MISSING.to_owned()
                } else {
                    panes::words::licenses_failed(&reason)
                });
            }
            Reply::FriendsState(Ok(state)) => {
                let page = &mut self.more.beyond.friend_settings;
                page.choices = Some(choices_of(&state));
                page.unread = false;
            }
            Reply::FriendsState(Err(_)) => {
                let page = &mut self.more.beyond.friend_settings;
                page.choices = None;
                page.unread = true;
            }
            Reply::FriendsSet(Ok(state)) => {
                self.friends_busy_off();
                self.more.beyond.friend_settings.choices = Some(choices_of(&state));
                self.felt_at("friends", "Saved");
            }
            Reply::FriendsSet(Err(reason)) => {
                self.friends_busy_off();
                self.more.beyond.friend_settings.notice = Some(words::friends_failed(&reason));
                self.read_friend_choices();
            }
            Reply::Forgot(result) => {
                self.friends_busy_off();
                self.more.beyond.friend_settings.notice = Some(match result {
                    Ok(()) => page_words::FORGOTTEN.to_owned(),
                    Err(reason) => words::friends_failed(&reason),
                });
                self.read_friend_choices();
            }
            Reply::Stats { id, result } => {
                let Some(at) = self.friend_ids.iter().position(|each| *each == id) else { return };
                let Some(page) = self.more.beyond.friend.as_mut() else { return };
                if self.friends.friends.get(at).is_none_or(|f| f.person.name != page.name) {
                    return;
                }
                page.state = match *result {
                    Ok(stats) => PageState::Ready(facts_of(&stats, crate::scenes::day_text)),
                    Err(_) => PageState::Failed,
                };
            }
        }
    }

    fn friends_busy_off(&mut self) {
        self.more.friends_busy = false;
        self.more.beyond.friend_settings.busy = false;
    }
}

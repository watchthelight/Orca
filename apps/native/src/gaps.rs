// <wtl> project: orca | file: apps/native/src/gaps.rs | author: watchthelight </wtl>
//! The state of the smaller parts of the page that the window keeps beside `Shell`'s own: the
//! chat's send, the sun dial, the intro's choices, the report's fields. Kept apart so that the
//! shell's fields stay what they were.

use std::time::{Duration, Instant};

use orca_interface::field::Field;
use orca_interface::screens::friends::{Copied, clean_code, words as fw};
use orca_interface::screens::name::ListedPod;
use orca_interface::screens::pod::chat::{MAX, Said, after_sent};
use serde_json::Value;

use crate::inbox::Msg;
use crate::shell::Shell;
use crate::words;

/// The chat's send (pod/Chat.svelte, `send`): one line goes at a time, and a line the Pod
/// refused stays in the field.
#[derive(Clone, Debug, Default)]
pub struct Chat {
    pub said: Said,
    /// The field as it was when the line went.
    sent: String,
}

impl Chat {
    /// The field was submitted or Send was pressed: the line to send, if one may go now. It
    /// is the field as it stands, cut to the most a line holds, trimmed.
    pub fn begin(&mut self, field: &str, chat_on: bool) -> Option<String> {
        let said = field.trim();
        if said.is_empty() || self.said.sending || !chat_on {
            return None;
        }
        self.said = Said { sending: true, failed: false };
        self.sent = field.to_owned();
        Some(said.chars().take(MAX).collect())
    }

    /// The Pod answered. On a refusal the line stays in the field; otherwise only the line
    /// that went is taken out of what is written now. The field's new text, if it changes.
    pub fn done(&mut self, ok: bool, field: &str) -> Option<String> {
        self.said.sending = false;
        if !ok {
            self.said.failed = true;
            return None;
        }
        Some(after_sent(field, &self.sent))
    }

    /// The Pod went: nothing is on its way and nothing failed.
    pub fn reset(&mut self) {
        self.said = Said::default();
    }
}

/// What taking back a request comes to, read from the list as it is now
/// (`cancelOf` in lib/friends.ts): the service has one call for taking back a request and for
/// ending a friendship, so the list is read first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The request is still out.
    Out,
    /// They have accepted: it is a friendship now.
    Friends,
    /// There is neither a request nor a friendship.
    Gone,
}

pub fn cancel_of(page: &Value, id: &str) -> Request {
    let has =
        |key: &str| page[key].as_array().is_some_and(|list| list.iter().any(|one| one["id"] == id));
    if has("outgoing") {
        Request::Out
    } else if has("friends") {
        Request::Friends
    } else {
        Request::Gone
    }
}

/// The Pods the service listed, as the join screen shows them.
pub fn listed_pods(value: &Value) -> Vec<ListedPod> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .map(|one| ListedPod {
                    name: one["host"]["name"].as_str().unwrap_or("").to_owned(),
                    hue: one["host"]["hue"].as_f64().unwrap_or(0.0),
                    provider: one["provider"].as_str().unwrap_or("").to_owned(),
                    people: one["people"].as_u64().unwrap_or(0) as u32,
                    seats: one["seats"].as_u64().unwrap_or(0) as u32,
                    friend: one["friend"].as_bool().unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How long "Copied" stays on the button (Friends.svelte, 2400 ms).
pub const COPIED_FOR: Duration = Duration::from_millis(2400);

/// What is written in the crash report and how the last send went (ui/CrashReport.svelte).
#[derive(Debug)]
pub struct Typed {
    pub note: Field,
    pub reply: Field,
    /// Why the last send did not go, in words.
    pub failure: Option<String>,
    /// The reference the service gave: the report went.
    pub sent: Option<String>,
}

impl Default for Typed {
    fn default() -> Self {
        Self { note: Field::area(""), reply: Field::new(""), failure: None, sent: None }
    }
}

/// Everything of the smaller parts.
#[derive(Debug, Default)]
pub struct Gaps {
    pub typed: Typed,
    pub chat: Chat,
    /// The words of Home's two large buttons, which cross when they change.
    pub home: orca_interface::screens::home::Labels,
    /// The Pods hosts listed, once read (Join.svelte, `listed`), and why they could not be.
    pub listed: Option<Vec<ListedPod>>,
    pub list_notice: Option<String>,
    /// The ids of the hosts in `listed`, in the same order.
    pub listed_ids: Vec<String>,
    /// The list of friends is being read again after a change went through.
    pub reading_after: bool,
    /// When "Copied" goes from the Copy button.
    pub copied_until: Option<Instant>,
}

impl Shell {
    /// The report was sent, or why not (`send` of CrashReport.svelte).
    pub fn crash_sent(&mut self, result: Result<String, String>) {
        self.crash_sending = false;
        match result {
            Ok(reference) => self.gaps.typed.sent = Some(reference),
            Err(error) => {
                log::info!(target: "orca::shell", "report not sent: {error}");
                self.gaps.typed.failure =
                    Some(orca_interface::screens::report::words::send_failed(&error));
            }
        }
    }

    /// The report is done with, sent or thrown away: what was typed goes.
    pub fn crash_closed(&mut self) {
        self.crash = None;
        self.gaps.typed = Typed::default();
    }

    /// Join opened or Refresh was pressed: whether friends are on, and then the listed Pods
    /// (Join.svelte, `loadListed`).
    pub fn load_listed(&mut self) {
        self.gaps.list_notice = None;
        let on = self.core.friends_state().on;
        self.friends_on = Some(on);
        if !on {
            return;
        }
        self.spawn(|core, inbox| {
            Box::pin(async move {
                let list = core
                    .listed_pods()
                    .await
                    .and_then(|list| serde_json::to_value(list).map_err(|e| e.to_string()));
                inbox.post(Msg::Listed(list));
            })
        });
    }

    pub fn take_listed(&mut self, list: Result<Value, String>) {
        match list {
            Ok(value) => {
                self.gaps.listed_ids = value
                    .as_array()
                    .map(|list| {
                        list.iter().map(|one| one["host"]["id"].as_str().unwrap_or("").to_owned())
                    })
                    .map(Iterator::collect)
                    .unwrap_or_default();
                self.gaps.listed = Some(listed_pods(&value));
            }
            Err(why) => self.gaps.list_notice = Some(words::friends_failed(&why)),
        }
    }

    /// The friends are read again by a press of Refresh or on opening: what was said goes.
    pub fn friends_begin_load(&mut self) {
        self.friends.notice = None;
        self.gaps.reading_after = false;
    }

    /// A reading of the list came in (Friends.svelte, `load` and `act`).
    pub fn friends_read(&mut self, page: &Result<Value, String>) {
        self.friends.busy = false;
        match page {
            Ok(_) => self.friends.stale = false,
            Err(why) if self.gaps.reading_after => {
                // The change went through; only the read after it did not.
                log::info!(target: "orca::shell", "friends list: {why}");
                self.friends.stale = true;
            }
            Err(why) => self.friends.notice = Some(words::friends_failed(why)),
        }
        self.gaps.reading_after = false;
    }

    /// A change of the friends went through or did not; the list is read again after it.
    pub fn friends_changed(&mut self, result: Result<(), String>, done: Option<&str>) {
        match result {
            Err(why) => {
                self.friends.busy = false;
                self.friends.notice = Some(words::friends_failed(&why));
            }
            Ok(()) => {
                self.load_friends();
                self.friends.busy = self.friends.on;
                self.friends.notice = done.map(str::to_owned);
                self.gaps.reading_after = true;
            }
        }
    }

    /// Send request on the Friends screen: the field is cleared once the request went out.
    pub fn friend_ask(&mut self) {
        let code = clean_code(&self.friends_field.text);
        if code.len() != 8 || self.friends.busy {
            return;
        }
        self.friends.busy = true;
        self.friends.notice = None;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let asked = core.friends_ask(Some(code), None).await;
                // The service says whether a request went out or the two are friends.
                let friends = |asked| {
                    matches!(serde_json::to_value(asked), Ok(Value::String(word)) if word == "friends")
                };
                inbox.post(Msg::Asked(asked.map(friends)));
            })
        });
    }

    /// The service's answer to a request.
    pub fn friend_asked(&mut self, result: Result<bool, String>) {
        match result {
            Ok(friends) => {
                self.friends_field = Field::new("");
                let said = if friends { fw::NOW_FRIENDS } else { fw::REQUEST_SENT };
                self.friends_changed(Ok(()), Some(said));
            }
            Err(why) => self.friends_changed(Err(why), None),
        }
    }

    /// Cancel request: the list is read first, and the request is taken back only if it is
    /// still out (Friends.svelte, `cancelRequest`).
    pub fn cancel_request(&mut self, id: String, name: String) {
        if self.friends.busy {
            return;
        }
        self.friends.busy = true;
        self.friends.notice = None;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let page = core
                    .friends_list()
                    .await
                    .and_then(|page| serde_json::to_value(page).map_err(|e| e.to_string()));
                let Ok(now) = &page else {
                    inbox.post(Msg::Friends(page));
                    return;
                };
                let what = cancel_of(now, &id);
                inbox.post(Msg::Friends(page.clone()));
                match what {
                    Request::Out => {
                        let result = core.friends_remove(id).await;
                        inbox.post(Msg::FriendsChanged(result));
                    }
                    Request::Friends => inbox.post(Msg::Note(fw::accepted_meanwhile(&name))),
                    Request::Gone => inbox.post(Msg::Note(fw::REQUEST_GONE.to_owned())),
                }
            })
        });
    }

    /// Something to say under the add form, and nothing more going on.
    pub fn friends_note(&mut self, note: String) {
        self.friends.busy = false;
        self.friends.notice = Some(note);
    }

    /// The code was copied: the button says so for a moment.
    pub fn code_copied(&mut self) {
        self.friends.copied = Copied::Copied;
        self.gaps.copied_until = Some(Instant::now() + COPIED_FOR);
    }

    /// What goes by itself: "Copied" going from the button.
    pub fn gaps_tick(&mut self, now: Instant) {
        if self.gaps.copied_until.is_some_and(|until| now >= until) {
            self.gaps.copied_until = None;
            self.friends.copied = Copied::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Chat, Request, cancel_of, listed_pods};
    use serde_json::json;

    #[test]
    fn a_request_is_taken_back_only_while_it_is_still_out() {
        let page = json!({
            "friends": [{"id": "f"}],
            "incoming": [],
            "outgoing": [{"id": "o"}],
        });
        assert_eq!(cancel_of(&page, "o"), Request::Out);
        assert_eq!(cancel_of(&page, "f"), Request::Friends);
        assert_eq!(cancel_of(&page, "x"), Request::Gone);
    }

    #[test]
    fn listed_pods_are_read_as_the_service_serializes_them() {
        let list = json!([
            {"host": {"id": "h", "name": "Maya", "hue": 200, "has_picture": false},
             "provider": "spotify", "people": 2, "seats": 8, "friend": true},
        ]);
        let pods = listed_pods(&list);
        assert_eq!(pods.len(), 1);
        assert_eq!((pods[0].name.as_str(), pods[0].people, pods[0].seats), ("Maya", 2, 8));
        assert!(pods[0].friend);
        assert!(listed_pods(&json!(null)).is_empty());
    }

    #[test]
    fn a_line_goes_once_and_only_when_there_is_one() {
        let mut chat = Chat::default();
        assert_eq!(chat.begin("   ", true), None);
        assert_eq!(chat.begin("hi", false), None);
        assert_eq!(chat.begin(" hi ", true), Some("hi".to_owned()));
        assert_eq!(chat.begin("again", true), None, "one at a time");
    }

    #[test]
    fn a_refused_line_stays_and_says_so() {
        let mut chat = Chat::default();
        chat.begin("hi", true);
        assert_eq!(chat.done(false, "hi"), None);
        assert!(chat.said.failed && !chat.said.sending);
        // Sending again clears the failure until the Pod answers.
        assert!(chat.begin("hi", true).is_some());
        assert!(!chat.said.failed);
    }

    #[test]
    fn what_was_typed_while_a_line_was_on_its_way_stays() {
        let mut chat = Chat::default();
        chat.begin("hi", true);
        assert_eq!(chat.done(true, "hi there"), Some("there".to_owned()));
        chat.begin("a", true);
        assert_eq!(chat.done(true, "a"), Some(String::new()));
        chat.begin("a", true);
        assert_eq!(chat.done(true, "other"), Some("other".to_owned()));
    }

    #[test]
    fn a_line_is_cut_at_five_hundred_characters() {
        let mut chat = Chat::default();
        let long = "x".repeat(600);
        assert_eq!(chat.begin(&long, true).map(|line| line.chars().count()), Some(500));
    }
}

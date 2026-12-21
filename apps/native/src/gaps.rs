// <wtl> project: orca | file: apps/native/src/gaps.rs | author: watchthelight </wtl>
//! The state of the smaller parts of the page that the window keeps beside `Shell`'s own: the
//! chat's send, the sun dial, the intro's choices, the report's fields. Kept apart so that the
//! shell's fields stay what they were.

use std::rc::Rc;
use std::time::{Duration, Instant};

use orca_ui::anim::Key;

use orca_interface::field::Field;
use orca_interface::screens::friends::{Copied, clean_code, words as fw};
use orca_interface::screens::name::ListedPod;
use orca_interface::screens::pod::chat::{MAX, Said, after_sent};
use serde_json::Value;

use orca_interface::dial::{Day, phase_of};
use orca_interface::sundial::{DialView, keys as dial_keys, words as dial_words};
use orca_ui::sk::{Point, Rect};
use orca_ui::window::{Carrying, Command, Event};
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::dial::{Dial, Effects, Press, Rest, corner_from_sun};
use crate::inbox::Msg;
use crate::localtime;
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
        self.sent.clear();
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
                    id: one["host"]["id"].as_str().unwrap_or("").to_owned(),
                    has_picture: one["host"]["has_picture"].as_bool().unwrap_or(false),
                    picture: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How long the moment of "Saved" lasts: enter, hold and exit (`Confirm.svelte`).
pub const INTRO_SAVED_MS: f32 = (orca_interface::motion::duration::ENTER
    + orca_interface::motion::duration::HOLD
    + orca_interface::motion::duration::EXIT) as f32;

/// How long the invitation keeps its face after Let in if the player does not come.
pub const ADMIT_HELD: Duration = Duration::from_millis(2500);

/// How long "Copied" stays on the button (Friends.svelte, 2400 ms).
const COPIED_FOR: Duration = Duration::from_millis(2400);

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
    /// The keyboard's focus is drawn, as of the last event: a focus given back after a
    /// pointer press is given quietly.
    pub ring: bool,
    /// Where the keyboard's focus stood at the last build: the dial shuts when it moves out of
    /// the dial (`onfocusout` of Sundial.svelte).
    pub focus_was: Option<Key>,
    /// What each friend's online and hosting line read at the last reading of the list, and
    /// when the rows marked for a change stop being marked.
    pub friend_lines: std::collections::HashMap<String, String>,
    pub changed_until: Option<Instant>,
    /// Only the latest read of each list may supply presence and pictures.
    pub friends_read_id: u64,
    pub listed_read_id: u64,
    pub friends_due: Option<Instant>,
    pub listed_due: Option<Instant>,
    /// The Pod as it stood when Let in was pressed, and when: the invitation keeps that face,
    /// inert, until the player comes, the Pod refuses or 2500 ms have gone (`Invite.svelte`).
    pub admitted: Option<(orca_interface::pod::PodView, Instant)>,
    pub typed: Typed,
    /// The sun dial's hand and the panel's opening.
    pub dial: Dial,
    /// Today's path of the sun at the place that is set.
    pub today: Option<Today>,
    /// A cover is the light behind the window, as of the last frame.
    pub covered: bool,
    /// Windows asks for less motion, as of the last frame.
    pub reduced: bool,
    /// The intro asked Windows for the place and has no answer yet.
    pub locating: bool,
    /// Why the place could not be read, under the intro's button.
    pub sky_note: Option<&'static str>,
    /// The intro's friends choice is on its way.
    pub friends_busy: bool,
    pub chat: Chat,
    /// The words of Home's two large buttons, which cross when they change.
    pub home: orca_interface::screens::home::Labels,
    /// The words of Join's large button, which cross when they change.
    pub join: orca_interface::transition::Crossing<String>,
    /// The Pods hosts listed, once read (Join.svelte, `listed`), and why they could not be.
    pub listed: Option<Vec<ListedPod>>,
    pub list_notice: Option<String>,
    /// The ids of the hosts in `listed`, in the same order.
    pub listed_ids: Vec<String>,
    /// The list of friends is being read again after a change went through.
    pub reading_after: bool,
    /// The intro's own notes and moments: the document read in place, the choice saved last
    /// and when, and why a choice could not be read or saved.
    pub intro_reading: Option<orca_interface::screens::intro::Reading>,
    pub intro_saved: Option<(orca_interface::screens::intro::Saved, Instant)>,
    pub intro_friends_note: Option<String>,
    pub intro_usage_note: Option<String>,
    /// The kept picture was read for the intro's picture page.
    pub intro_picture_read: bool,
    /// The pictures of friends and listed hosts by id, and the ids asked for.
    pub pictures: std::collections::HashMap<String, Option<orca_ui::sk::Image>>,
    /// When each was asked for last: a picture is asked for again after `PICTURE_AGAIN`, since
    /// a friend who fronts through Liminal changes theirs with the front.
    pub pictures_asked: std::collections::HashMap<String, Instant>,
    /// The pixels each picture was made from, so that one that came again unchanged stays the
    /// same image and is not faded into itself.
    pub picture_pixels: std::collections::HashMap<String, (i32, i32, Vec<u8>)>,
    pub intro_discord_note: Option<String>,
    /// When "Copied" goes from the Copy button.
    pub copied_until: Option<Instant>,
}

impl Shell {
    /// What the intro's choices stand at, from what is kept (Intro.svelte).
    pub fn intro_sync(&mut self) {
        let friends = self.core.friends_state();
        self.intro.sky_on =
            self.store.flag(crate::store::SKY_LIVE, false) && self.store.sky_place().is_some();
        self.intro.locating = self.gaps.locating;
        // The picture page offers the picture choices of Settings; what is kept is read once,
        // as the page comes up.
        if !self.intro.new_only {
            let profile = self.picture_profile();
            if self.intro.at == 4 && !self.gaps.intro_picture_read {
                self.gaps.intro_picture_read = true;
                self.read_picture();
            }
            let view = self.more.beyond.picture.clone();
            self.intro.picture = Some(orca_interface::screens::intro::Pictured { profile, view });
        }
        // A choice made before (in Settings) shows as made; one never made shows as none.
        self.intro.friends = friends.chosen.then_some(friends.on);
        self.intro.usage = self.usage.unwrap_or(false);
        self.intro.discord_available = self.discord.as_ref().map(|state| state.available);
        self.intro.discord_on = self.store.flag(crate::store::DISCORD, false);
        self.intro.sky_note = self.gaps.sky_note;
        self.intro.friends_note = self.gaps.intro_friends_note.clone();
        self.intro.friends_busy = self.gaps.friends_busy;
        self.intro.usage_note = self.gaps.intro_usage_note.clone();
        self.intro.discord_note = self.gaps.intro_discord_note.clone();
        self.intro.reading = self.gaps.intro_reading;
        // The moment of "Saved" runs its enter, hold and exit and then is gone.
        self.intro.saved = self.gaps.intro_saved.and_then(|(which, since)| {
            let ms = since.elapsed().as_secs_f32() * 1000.0;
            (ms < INTRO_SAVED_MS).then_some((which, ms))
        });
        if self.intro.saved.is_none() {
            self.gaps.intro_saved = None;
        }
    }

    /// A choice on the intro was saved: its "Saved" begins again.
    pub fn intro_felt(&mut self, which: orca_interface::screens::intro::Saved) {
        self.gaps.intro_saved = Some((which, Instant::now()));
    }

    /// The usage choice, kept at once and read back: a value that did not stay is said so
    /// (Intro.svelte, `chooseUsage`).
    pub fn intro_usage(&mut self, on: bool) {
        self.gaps.intro_usage_note = None;
        self.set_usage(on);
        if self.usage == Some(on) {
            self.intro_felt(orca_interface::screens::intro::Saved::Usage);
        } else {
            self.gaps.intro_usage_note =
                Some(orca_interface::screens::intro::words::usage_not_saved("it did not stay"));
        }
    }

    /// The Discord choice, kept at once and read back.
    pub fn intro_discord(&mut self, on: bool) {
        self.gaps.intro_discord_note = None;
        self.set_discord(on);
        if self.store.flag(crate::store::DISCORD, false) == on {
            self.intro_felt(orca_interface::screens::intro::Saved::Discord);
        } else {
            self.gaps.intro_discord_note =
                Some(orca_interface::screens::intro::words::not_saved("it did not stay"));
        }
    }

    /// Use my location: Windows is asked, on this press and not before.
    pub fn intro_locate(&mut self) {
        if self.intro.sky_on {
            // Takes the yes back. The place stays kept, as in Settings.
            self.store.set_flag(crate::store::SKY_LIVE, false);
            self.gaps.sky_note = None;
            return;
        }
        if self.gaps.locating {
            return;
        }
        self.gaps.locating = true;
        self.gaps.sky_note = None;
        self.spawn(|core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::IntroPlace(core.sky_locate().await));
            })
        });
    }

    /// Windows answered: with a place the sky is turned on, without one nothing changes.
    pub fn intro_placed(&mut self, place: Result<[f64; 2], String>) {
        self.gaps.locating = false;
        match place {
            Ok([lat, lon]) => {
                self.store.set(crate::store::SKY_LAT, format!("{lat:.4}"));
                self.store.set(crate::store::SKY_LON, format!("{lon:.4}"));
                self.set_sun(true);
            }
            Err(reason) => {
                self.gaps.sky_note = Some(if reason == "off" {
                    orca_interface::screens::intro::words::SKY_FAILED_OFF
                } else {
                    orca_interface::screens::intro::words::SKY_FAILED
                });
            }
        }
    }

    /// Use friends or Not now: the same saved value as Settings' switch, set the same way.
    pub fn intro_friends(&mut self, on: bool) {
        if self.gaps.friends_busy {
            return;
        }
        self.gaps.friends_busy = true;
        self.gaps.intro_friends_note = None;
        let state = self.core.friends_state();
        let (name, hue) = (self.name.clone(), self.store.hue());
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let done = core
                    .friends_set(on, state.show_online, state.list_pod, None, name, hue)
                    .await
                    .map(|_| ());
                inbox.post(Msg::IntroFriends(done));
            })
        });
    }

    pub fn intro_friends_done(&mut self, done: Result<(), String>) {
        self.gaps.friends_busy = false;
        match done {
            Ok(()) => {
                self.set_friends_enabled(self.core.friends_state().on);
                self.intro_felt(orca_interface::screens::intro::Saved::Friends);
            }
            Err(reason) => {
                log::info!(target: "orca::shell", "friends choice: {reason}");
                self.gaps.intro_friends_note = Some(crate::words::friends_failed(&reason));
            }
        }
    }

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
        self.set_friends_enabled(on);
        if !on {
            return;
        }
        self.gaps.listed_read_id += 1;
        let read = self.gaps.listed_read_id;
        self.gaps.listed_due = Some(Instant::now() + Duration::from_secs(20));
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let list = core
                    .listed_pods()
                    .await
                    .and_then(|list| serde_json::to_value(list).map_err(|e| e.to_string()));
                inbox.post(Msg::Listed(read, list));
            })
        });
    }

    pub fn take_listed(&mut self, list: Result<Value, String>) {
        self.gaps.listed_due = Some(Instant::now() + Duration::from_secs(12));
        match list {
            Ok(value) => {
                self.gaps.list_notice = None;
                self.gaps.listed_ids = value
                    .as_array()
                    .map(|list| {
                        list.iter().map(|one| one["host"]["id"].as_str().unwrap_or("").to_owned())
                    })
                    .map(Iterator::collect)
                    .unwrap_or_default();
                self.gaps.listed = Some(listed_pods(&value));
                self.pictures_wanted();
            }
            Err(why) => {
                self.clear_listed();
                self.gaps.list_notice = Some(words::friends_failed(&why));
            }
        }
    }

    pub(crate) fn clear_listed(&mut self) {
        self.gaps.listed = None;
        self.gaps.listed_ids.clear();
        self.pictures_wanted();
    }

    pub(crate) fn clear_hosting(&mut self) {
        for friend in &mut self.friends.friends {
            friend.hosting = None;
        }
    }

    /// The friends are read again by a press of Refresh or on opening: what was said goes.
    pub fn friends_begin_load(&mut self) -> u64 {
        self.friends.notice = None;
        self.gaps.reading_after = false;
        self.gaps.friends_due = Some(Instant::now() + Duration::from_secs(20));
        self.gaps.friends_read_id += 1;
        self.gaps.friends_read_id
    }

    /// A reading of the list came in (Friends.svelte, `load` and `act`).
    pub fn friends_read(&mut self, page: &Result<Value, String>) {
        self.gaps.friends_due = Some(Instant::now() + Duration::from_secs(12));
        self.friends.busy = false;
        if page.is_err() {
            self.clear_hosting();
            self.friends.stale = true;
        }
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
        let read = self.friends_begin_load();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let page = core
                    .friends_list()
                    .await
                    .and_then(|page| serde_json::to_value(page).map_err(|e| e.to_string()));
                let Ok(now) = &page else {
                    inbox.post(Msg::Friends(read, page));
                    return;
                };
                let what = cancel_of(now, &id);
                inbox.post(Msg::Friends(read, page));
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

    /// The window could not put the text on the clipboard: the line says so, and the code
    /// stays on show to be copied by hand.
    pub fn code_not_copied(&mut self) {
        if self.friends.copied == Copied::Copied {
            self.friends.copied = Copied::Failed;
            self.gaps.copied_until = None;
        }
    }

    /// What goes by itself: "Copied" going from the button.
    pub fn gaps_tick(&mut self, now: Instant) {
        if self.gaps.changed_until.is_some_and(|until| now >= until) {
            self.gaps.changed_until = None;
            for friend in &mut self.friends.friends {
                friend.changed = false;
            }
        }
        if self.gaps.admitted.as_ref().is_some_and(|(_, since)| now >= *since + ADMIT_HELD) {
            self.gaps.admitted = None;
        }
        if self.gaps.copied_until.is_some_and(|until| now >= until) {
            self.gaps.copied_until = None;
            self.friends.copied = Copied::Idle;
        }
    }
}

/// How long a friend's picture is kept before it is asked for again, when the lists are read.
const PICTURE_AGAIN: std::time::Duration = std::time::Duration::from_secs(30);

impl Shell {
    /// Asks for every picture the lists show that has not been asked for lately. The bytes are read
    /// and decoded off the window's thread.
    pub fn pictures_wanted(&mut self) {
        let mut ids = std::collections::HashSet::new();
        let mut want = |id: &str, has: bool| {
            if has && !id.is_empty() {
                ids.insert(id.to_owned());
            }
        };
        for person in self.friends.incoming.iter().chain(self.friends.outgoing.iter()) {
            want(&person.id, person.has_picture);
        }
        for friend in &self.friends.friends {
            want(&friend.person.id, friend.person.has_picture);
        }
        for pod in self.gaps.listed.iter().flatten() {
            want(&pod.id, pod.has_picture);
        }
        // A front can change from a merged picture to no picture. Forget the
        // old pixels and allow a new request immediately if a picture returns.
        self.gaps.pictures.retain(|id, _| ids.contains(id));
        self.gaps.picture_pixels.retain(|id, _| ids.contains(id));
        self.gaps.pictures_asked.retain(|id, _| ids.contains(id));
        for id in ids {
            let now = Instant::now();
            if self
                .gaps
                .pictures_asked
                .get(&id)
                .is_some_and(|at| now.duration_since(*at) < PICTURE_AGAIN)
            {
                continue;
            }
            self.gaps.pictures_asked.insert(id.clone(), now);
            self.spawn(move |core, inbox| {
                Box::pin(async move {
                    let pixels = match core.friends_picture(id.clone()).await {
                        Ok(bytes) if !bytes.is_empty() => crate::pictures::decode(&bytes),
                        _ => None,
                    };
                    inbox.post(Msg::Picture { id, asked: now, pixels });
                })
            });
        }
        self.pictures_put();
    }

    /// A picture came (or none could be made of what came).
    pub fn picture_came(&mut self, id: String, pixels: Option<(i32, i32, Vec<u8>)>) {
        match pixels {
            // The same picture again: the image stays the one it was.
            Some(same) if self.gaps.picture_pixels.get(&id) == Some(&same) => return,
            Some(pixels) => {
                let image = crate::pictures::image(pixels.0, pixels.1, &pixels.2);
                self.gaps.picture_pixels.insert(id.clone(), pixels);
                self.gaps.pictures.insert(id, image);
            }
            // A failed or empty answer does not take away a picture that is on show.
            None if self.gaps.pictures.get(&id).is_some_and(Option::is_some) => return,
            None => {
                self.gaps.pictures.insert(id, None);
            }
        }
        self.pictures_put();
    }

    /// Puts the pictures that are here on the people the lists show.
    fn pictures_put(&mut self) {
        let pictures = &self.gaps.pictures;
        // The two lists can refresh at different times. Respect each row's flag.
        let find = |id: &str, has: bool| {
            if has { pictures.get(id).cloned().flatten() } else { None }
        };
        for person in self.friends.incoming.iter_mut().chain(self.friends.outgoing.iter_mut()) {
            person.picture = find(&person.id, person.has_picture);
        }
        for friend in &mut self.friends.friends {
            friend.person.picture = find(&friend.person.id, friend.person.has_picture);
        }
        for pod in self.gaps.listed.iter_mut().flatten() {
            pod.picture = find(&pod.id, pod.has_picture);
        }
    }
}

/// Today's path of the sun for a place, worked out once for a place and a date
/// (lib/livesky.ts, `today`).
#[derive(Debug)]
pub struct Today {
    key: (Option<(u64, u64)>, (u16, u16, u16)),
    day: Rc<Day>,
}

impl Shell {
    /// The day the dial turns through: today at the place that is set, or the even day.
    pub fn sky_day(&mut self) -> Rc<Day> {
        let place = self.store.sky_place();
        let key = (place.map(|(lat, lon)| (lat.to_bits(), lon.to_bits())), localtime::today());
        match &self.gaps.today {
            Some(today) if today.key == key => Rc::clone(&today.day),
            _ => {
                let day = Rc::new(localtime::day_for(place));
                self.gaps.today = Some(Today { key, day: Rc::clone(&day) });
                day
            }
        }
    }

    /// What the sky is at when nothing moves the sun.
    fn dial_rest(&mut self) -> Rest {
        let day = self.sky_day();
        Rest {
            held: self.store.sky_held(),
            follows: self.store.flag(crate::store::SKY_LIVE, false) && day.real(),
            now: localtime::minutes_now(),
            still: day.still,
        }
    }

    /// The time the sky is shown at: the sun under the hand, or the time kept.
    pub fn sky_minutes(&self) -> Option<f64> {
        self.gaps.dial.hand.or(self.store.sky_held())
    }

    /// The panel of the dial, as far as it is open, or none while it is shut.
    pub fn dial_view(
        &mut self,
        hovered: bool,
        covered: bool,
        artwork: bool,
        focused: Option<Key>,
    ) -> Option<DialView> {
        // Focus that moves out of the dial (Tab past its last control, or a press elsewhere)
        // shuts the panel, as the page's `focusout` does.
        let moved = focused != self.gaps.focus_was;
        self.gaps.focus_was = focused;
        if moved
            && self.gaps.dial.open
            && let Some(now) = focused
            && ![
                orca_interface::chrome::keys::SUNDIAL,
                dial_keys::TOGGLE,
                dial_keys::BACK,
                dial_keys::SUN,
                dial_keys::RING,
            ]
            .contains(&now)
        {
            let reduced = self.gaps.reduced;
            self.dial_show(false, reduced);
        }
        if covered && !self.gaps.covered {
            // A cover that comes while the sun is under way puts it down where it is: the sky
            // is no longer what shows.
            let effects = self.gaps.dial.covered();
            self.dial_apply(effects);
        }
        self.gaps.covered = covered;
        let rest = self.dial_rest();
        self.gaps.dial.sync(rest);
        let dial = &self.gaps.dial;
        if !dial.open && dial.p <= 0.0 {
            return None;
        }
        let (p, open, minutes) = (dial.p, dial.open, dial.minutes);
        let (apart, moving) = (dial.apart(rest.held.is_some()), dial.moving());
        let sunrise = rest.held.is_none() && dial.hand.is_none() && !rest.follows;
        let day = (*self.sky_day()).clone();
        let light = if covered {
            dial_words::COVERED
        } else if sunrise && !moving {
            dial_words::REST
        } else {
            dial_words::phase(phase_of(&day, minutes))
        };
        let toggle = (artwork || covered).then_some(if covered {
            dial_words::SHOW
        } else {
            dial_words::HIDE
        });
        let back = (apart && !covered).then_some(if rest.follows {
            dial_words::FOLLOW
        } else {
            dial_words::BACK_TO_SUNRISE
        });
        Some(DialView {
            p,
            open,
            day,
            minutes,
            covered,
            light: light.into(),
            hovered,
            toggle,
            back,
        })
    }

    /// Keeps what the dial asked to keep: the time the sun stopped at, or the sky given back.
    pub fn dial_apply(&mut self, effects: Effects) {
        if let Some(minutes) = effects.hold {
            // Rounding the last fraction of a minute can produce 1440.
            // Store midnight as zero so the next frame keeps the same sky.
            let kept =
                (minutes * 100.0).round().rem_euclid(orca_interface::dial::DAY_MIN * 100.0) / 100.0;
            self.store.set(crate::store::SKY_HELD, format!("{kept}"));
        } else if effects.release {
            self.store.set(crate::store::SKY_HELD, "");
        }
    }

    /// The button was pressed: the panel opens or shuts (`show`).
    pub fn dial_toggle(&mut self, reduced: bool) {
        let wanted = !self.gaps.dial.open;
        self.dial_show(wanted, reduced);
    }

    pub fn dial_show(&mut self, wanted: bool, reduced: bool) {
        if self.gaps.dial.open == wanted {
            return;
        }
        self.gaps.dial.show(wanted, reduced);
        if wanted {
            // The panel takes the keyboard once it can: the arrow keys turn the sun at once.
            self.out.push(Command::Blur);
        }
    }

    /// A press of one of the panel's own controls. Whether it was one.
    pub fn dial_keys(&mut self, pressed: Key, reduced: bool) -> bool {
        if pressed == dial_keys::TOGGLE {
            let on = self.store.flag(crate::store::COVER_LIGHT, true);
            self.store.set_flag(crate::store::COVER_LIGHT, !on);
            return true;
        }
        if pressed == dial_keys::BACK {
            let rest = self.dial_rest();
            let effects = self.gaps.dial.give_back(rest, reduced);
            self.dial_apply(effects);
            return true;
        }
        false
    }

    /// The sun or the face was pressed, moved over or let go. Whether it was the dial's.
    pub fn dial_carried(
        &mut self,
        key: Key,
        at: Point,
        rect: Rect,
        phase: Carrying,
        reduced: bool,
    ) -> bool {
        let covered = self.gaps.covered;
        let pointer = (at.x, at.y);
        if key == dial_keys::SUN {
            match phase {
                Carrying::Taken => {
                    let dial = &self.gaps.dial;
                    let corner =
                        corner_from_sun((rect.center().x, rect.center().y), dial.minutes, dial.p);
                    self.gaps.dial.take(corner, pointer, covered);
                }
                Carrying::Moved => self.gaps.dial.drag(pointer, reduced),
                Carrying::Dropped => {
                    let effects = self.gaps.dial.let_go(reduced);
                    self.dial_apply(effects);
                }
                // A carry the window cancels is one along a list, which the dial is not.
                Carrying::Cancelled => {}
            }
            true
        } else if key == dial_keys::RING {
            if phase == Carrying::Taken
                && let Some(effects) =
                    self.gaps.dial.press_ring((rect.right, rect.top), pointer, covered, reduced)
            {
                self.dial_apply(effects);
            }
            true
        } else {
            false
        }
    }

    /// A key while the panel is open (`key`, and Escape).
    pub fn dial_key(&mut self, event: &Event, reduced: bool) -> bool {
        if !self.gaps.dial.open {
            return false;
        }
        let Event::Key { key, .. } = event else { return false };
        let press = match key {
            Pressed::Named(NamedKey::Escape) => {
                self.dial_show(false, reduced);
                // The focus goes back to the button that opened the panel (`Sundial.svelte`).
                self.out.push(Command::Focus(orca_interface::chrome::keys::SUNDIAL));
                return true;
            }
            Pressed::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => Press::Forward,
            Pressed::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => Press::Back,
            Pressed::Named(NamedKey::PageUp) => Press::HourForward,
            Pressed::Named(NamedKey::PageDown) => Press::HourBack,
            Pressed::Named(NamedKey::Home) => Press::Noon,
            Pressed::Named(NamedKey::End) => Press::Midnight,
            _ => return false,
        };
        let covered = self.gaps.covered;
        let effects = self.gaps.dial.key(press, covered, reduced);
        self.dial_apply(effects);
        true
    }

    /// What the dial does by itself, once a frame: the opening, and the sun that is under way.
    pub fn dial_tick(&mut self, now: Instant) {
        let effects = if self.gaps.reduced && self.gaps.dial.running() {
            self.gaps.dial.finish_motion()
        } else {
            self.gaps.dial.frame(now)
        };
        self.dial_apply(effects);
    }
}

#[cfg(test)]
mod tests {
    use super::{Chat, Request, cancel_of, listed_pods};
    use serde_json::json;

    #[tokio::test]
    async fn reducing_motion_midway_finishes_the_dial_and_keeps_its_destination() {
        use std::time::{Duration, Instant};
        let mut shell = crate::more::tests::shell();
        shell.dial_show(true, false);
        shell.gaps.dial.send(45.0, false, false);
        let now = Instant::now() + Duration::from_millis(16);
        shell.dial_tick(now);
        assert!(shell.gaps.dial.running());
        shell.gaps.reduced = true;
        shell.dial_tick(now + Duration::from_millis(16));
        assert!(!shell.gaps.dial.running());
        assert_eq!(shell.gaps.dial.p, 1.0);
        assert_eq!(shell.sky_minutes(), Some(45.0));
        shell.gaps.dial.send(600.0, true, false);
        shell.dial_tick(now + Duration::from_millis(32));
        assert_eq!(shell.sky_minutes(), None);
    }

    #[tokio::test]
    async fn rounding_into_midnight_keeps_the_night_sky() {
        let mut shell = crate::more::tests::shell();
        shell.store.set(crate::store::SKY_HELD, "1440");
        assert_eq!(shell.sky_minutes(), Some(0.0));
        shell.dial_apply(super::Effects { hold: Some(1439.9999), release: false });
        assert_eq!(shell.store.get(crate::store::SKY_HELD), Some("0"));
        assert_eq!(shell.sky_minutes(), Some(0.0));
        shell.dial_apply(super::Effects { hold: Some(1439.994), release: false });
        assert_eq!(shell.sky_minutes(), Some(1439.99));
    }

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

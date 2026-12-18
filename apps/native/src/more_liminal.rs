// <wtl> project: orca | file: apps/native/src/more_liminal.rs | author: watchthelight </wtl>
//! Profile's Liminal section (docs/decisions/0027-liminal-profile-sync.md): the address of the
//! listener's public Liminal profile, and who is fronting there standing for them in a Pod.
//!
//! The reading itself is the program library's (`orca_app::liminal`), on its own timer. Here is
//! what the shell does with it: keeps the profile and the choice in the profile file, shows the
//! last picture of the system in Settings, and, when the listener asked for it, uses the
//! fronting member's name and picture as theirs. A failed reading is never shown: the library
//! keeps the last good picture and logs the fault once.

use orca_app::liminal::{self, Sign, Status};
use orca_interface::screens::settings::liminal::{Link, SignView, keys};
use orca_ui::anim::Key;

use crate::inbox::Msg;
use crate::more::More;
use crate::more_pages::Reply;
use crate::more_picture::{Kept, Pic};
use crate::shell::Shell;
use crate::store::{self, Store};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

/// A change of front retires earlier fetches, even when the same front comes
/// back. Only workers take the disk lock. The window never waits for a write.
#[derive(Debug, Default, Clone)]
pub struct PictureJob {
    serial: Arc<Mutex<()>>,
    latest: Arc<AtomicU64>,
    id: u64,
    /// A signed-in job must never write member bytes to the saved avatar.
    window_session: Option<u64>,
}

impl PictureJob {
    pub fn next(&mut self) -> Self {
        self.id = self.latest.fetch_add(1, Ordering::SeqCst) + 1;
        self.clone()
    }

    pub fn current(&self) -> bool {
        self.latest.load(Ordering::SeqCst) == self.id
    }

    /// Decode before touching the saved picture. A retired request can finish
    /// processing pixels but cannot replace the new front on disk.
    pub fn keep(&self, core: &orca_app::App, bytes: Vec<u8>) -> Result<Kept, String> {
        let (width, height, rgba) =
            crate::pictures::decode(&bytes).ok_or("the picture reads back wrong")?;
        // The shell applies a window picture in memory after checking the session.
        self.write(|| {
            if self.window_session.is_some() {
                // A fast opt-in may have superseded the public picture's restore.
                core.avatar_restore_own().map(|_| ())
            } else {
                core.avatar_save("liminal", &bytes)
            }
        })
        .ok_or("picture superseded")??;
        Ok(Kept { from: Some("Liminal".to_owned()), bytes, width, height, rgba })
    }

    fn write<T>(&self, save: impl FnOnce() -> T) -> Option<T> {
        let _guard = self.serial.lock().ok()?;
        self.current().then(save)
    }
}

/// What the shell keeps of the sync between frames.
#[derive(Debug, Default)]
pub struct Followed {
    pub job: PictureJob,
    /// The name of the member who is fronting, while the listener follows the front.
    pub name: Option<String>,
    /// The address of the picture that was asked for last, so that it is taken once.
    pub asked: Option<String>,
    /// The pictures of the members fronting together, fetched, by address (more_cofront.rs).
    pub sources: crate::more_cofront::Sources,
    /// How many merged pictures have been set going, for the tests: one per change of front.
    pub composed: u32,
}

impl More {
    /// Settings opened: the field holds the profile that is connected.
    pub fn reset_liminal(&mut self, store: &Store) {
        self.beyond.liminal_url =
            orca_interface::field::Field::new(store.get(store::LIMINAL_USER).unwrap_or(""));
    }
}

impl Store {
    pub fn liminal_user(&self) -> Option<String> {
        self.get(store::LIMINAL_USER)
            .map(str::trim)
            .filter(|name| liminal::valid_name(name))
            .map(str::to_owned)
    }
}

#[cfg(test)]
#[path = "more_liminal_tests.rs"]
mod tests;

impl Shell {
    /// Whether the fronting member stands for the listener now.
    pub fn liminal_follows(&self) -> bool {
        if self.more.followed.job.window_session.is_some() {
            self.more.beyond.liminal.follow
        } else {
            self.store.flag(store::LIMINAL_FOLLOW, false) && self.store.liminal_user().is_some()
        }
    }

    /// The name this side goes by in a Pod and with friends: the fronting member's when the
    /// listener asked for that and somebody is fronting, otherwise the listener's own.
    pub fn pod_name(&self) -> String {
        match (&self.more.followed.name, self.liminal_follows()) {
            (Some(name), true) => name.clone(),
            _ => self.name.clone(),
        }
    }

    /// Starts: the profile that was connected is asked for again. What was read last time shows
    /// at once. A listener who signed in through Liminal's window has it looked for, not opened:
    /// the window is theirs to open.
    pub fn start_liminal(&mut self) {
        if let Some(user) = self.store.liminal_user() {
            self.core.liminal_connect(Some(&user));
        }
        if self.store.flag(store::LIMINAL_SIGN, false) {
            // Older builds saved one flag for both sources. Never resume
            // sharing a private identity before the window is recognized.
            self.store.set_flag(store::LIMINAL_FOLLOW, false);
            self.restore_own_picture();
            self.core.liminal_sign_in();
        }
        self.liminal_changed();
    }

    /// What the view of the section says, from the sync's state and what is typed.
    pub fn sync_liminal(&mut self) {
        let typed = self.more.beyond.liminal_url.text.trim().to_owned();
        let view = &mut self.more.beyond.liminal;
        view.typed_any = !typed.is_empty();
        view.typed_ok = liminal::parse_profile_url(&typed).is_some();
    }

    /// The sync told of a change, or something it follows changed: the view is read again and,
    /// when the listener follows the front, the name and the picture are put where they go.
    pub fn liminal_changed(&mut self) {
        let state = self.core.liminal_state();
        let session = (state.sign == Sign::On).then_some(state.window_session);
        if session != self.more.followed.job.window_session {
            if self.liminal_follows() {
                self.stop_following();
            }
            self.more.followed.job.window_session = session;
        }
        let follow = self.liminal_follows();
        let view = &mut self.more.beyond.liminal;
        view.connected = state.username.clone();
        view.link = match state.status {
            Status::Off => Link::Off,
            Status::NotPublic => Link::NotPublic,
            Status::Waiting | Status::Quiet => {
                if state.snapshot.is_some() {
                    Link::Cached
                } else {
                    Link::Reading
                }
            }
            Status::Synced => Link::Held,
        };
        view.follow = follow;
        view.sign = match state.sign {
            Sign::Off => SignView::Off,
            Sign::Closed => SignView::Closed,
            Sign::Waiting => SignView::Waiting,
            Sign::On => SignView::On,
        };
        match &state.snapshot {
            Some(snapshot) => {
                view.system = if snapshot.system_name.is_empty() {
                    snapshot.display_name.clone()
                } else {
                    snapshot.system_name.clone()
                };
                view.members = snapshot.members.len();
                view.shares_front = snapshot.shares_front;
                view.fronting =
                    snapshot.fronting.iter().map(|each| each.member.name.clone()).collect();
            }
            None => {
                view.system.clear();
                view.members = 0;
                view.shares_front = false;
                view.fronting.clear();
            }
        }
        if !follow {
            return;
        }
        let front = state.snapshot.as_ref().and_then(|snapshot| snapshot.first_fronter());
        let together: Vec<liminal::Member> = state
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.fronting.iter().map(|each| each.member.clone()).collect())
            .unwrap_or_default();
        let wanted = front
            .map(|each| each.member.name.trim().chars().take(store::MAX_NAME).collect::<String>())
            .filter(|name| store::name_fits(name));
        if wanted != self.more.followed.name {
            self.more.followed.name = wanted;
            self.tell_friends();
            if self.in_live_pod() {
                self.send(serde_json::json!({"do": "rename", "name": self.pod_name()}));
            }
        }
        if together.len() > 1 {
            // Two or more are fronting: one picture of them all, in the site's order. The name
            // stays the first one's.
            self.take_cofront(together);
            return;
        }
        match front.and_then(|each| each.member.picture.clone()) {
            Some(address) => self.take_liminal_picture(address),
            None => {
                // Nobody with a picture is fronting: the listener's own comes back.
                self.more.followed.asked = None;
                self.restore_own_picture();
            }
        }
    }

    /// Takes the picture at `address`, once, off the window's thread.
    fn take_liminal_picture(&mut self, address: String) {
        if self.more.followed.asked.as_deref() == Some(address.as_str()) {
            return;
        }
        self.more.followed.sources = Default::default();
        self.more.followed.asked = Some(address.clone());
        let job = self.more.followed.job.next();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = match core.liminal_picture(&address).await {
                    Ok(original) => {
                        let write = job.clone();
                        tokio::task::spawn_blocking(move || {
                            write.keep(&core, crate::picture::shrink(&original)?)
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()))
                    }
                    Err(why) => Err(why),
                };
                inbox.post(Msg::More(Reply::Picture(Box::new(Pic::Liminal {
                    job,
                    address,
                    result,
                }))));
            })
        });
    }

    /// The listener's own picture is put back where a member's was, off the window's thread.
    pub fn restore_own_picture(&mut self) {
        self.more.followed.sources = Default::default();
        if let Some(session) = self.more.followed.job.window_session {
            self.core.liminal_window_picture(session, None);
        }
        // A private picture changes no file, but the Pod still needs a replacement.
        let displayed = self.more.beyond.picture.from.as_deref() == Some("Liminal");
        let job = self.more.followed.job.next();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let write = job.clone();
                let kept = tokio::task::spawn_blocking(move || {
                    let restored = write.write(|| core.avatar_restore_own())?;
                    let Ok(changed) = restored else {
                        log::warn!(target: "orca::liminal", "the saved picture could not be restored");
                        return displayed.then_some(None);
                    };
                    (changed || displayed).then(|| {
                        core.avatar_get().and_then(|saved| {
                            let (width, height, rgba) = crate::pictures::decode(&saved.bytes)?;
                            let from = saved.source.map(crate::more_picture::source_name);
                            Some(Kept {
                                from: from.map(str::to_owned),
                                bytes: saved.bytes,
                                width,
                                height,
                                rgba,
                            })
                        })
                    })
                })
                .await
                .ok()
                .flatten();
                if let Some(kept) = kept {
                    inbox.post(Msg::More(Reply::Picture(Box::new(Pic::Restored(job, kept)))));
                }
            })
        });
    }

    /// What a picture taken from Liminal came to. A failure is not shown.
    pub fn liminal_picture_reply(&mut self, address: &str, result: Result<Kept, String>) {
        match result {
            Ok(kept) => {
                if !self.liminal_follows() {
                    // Turned off while the picture was on its way.
                    self.more.followed.asked = None;
                    self.restore_own_picture();
                    return;
                }
                if self.more.followed.asked.as_deref() != Some(address) {
                    // The front moved on while this one was on its way.
                    return;
                }
                if let Some(session) = self.more.followed.job.window_session
                    && !self.core.liminal_window_picture(session, Some(&kept.bytes))
                {
                    return;
                }
                let view = &mut self.more.beyond.picture;
                view.image = crate::pictures::image(kept.width, kept.height, &kept.rgba);
                view.from = kept.from.clone();
                self.picture_applied(Some(&kept.bytes));
            }
            Err(_) => {
                log::info!(target: "orca::liminal", "a member's picture could not be taken");
                if self.more.followed.asked.as_deref() == Some(address) {
                    self.more.followed.asked = None;
                    self.restore_own_picture();
                }
            }
        }
    }

    /// The listener's own picture came back in place of a member's.
    pub fn liminal_restored(&mut self, kept: Option<Kept>) {
        let view = &mut self.more.beyond.picture;
        match kept {
            Some(kept) => {
                view.image = crate::pictures::image(kept.width, kept.height, &kept.rgba);
                view.from = kept.from.clone();
                self.picture_applied(Some(&kept.bytes));
            }
            None => {
                view.image = None;
                view.from = None;
                self.picture_applied(None);
            }
        }
    }

    /// A press in the Liminal section. Whether it was one.
    pub fn liminal_key(&mut self, pressed: Key) -> bool {
        if pressed == keys::CONNECT {
            self.liminal_connect();
            true
        } else if pressed == keys::DISCONNECT {
            self.liminal_disconnect();
            true
        } else if pressed == keys::FOLLOW {
            let on = !self.liminal_follows();
            self.liminal_set_follow(on);
            true
        } else if pressed == keys::SIGN_IN {
            self.liminal_sign_in();
            true
        } else if pressed == keys::SIGN_OUT {
            self.store.set_flag(store::LIMINAL_SIGN, false);
            self.core.liminal_sign_out();
            self.liminal_changed();
            true
        } else {
            false
        }
    }

    /// Opens Liminal's own window, off the window's thread, and has it read. The listener signs
    /// in there.
    fn liminal_sign_in(&mut self) {
        self.store.set_flag(store::LIMINAL_SIGN, true);
        self.core.liminal_sign_in();
        let core = self.core.clone();
        self.core.spawn(async move {
            if let Err(why) = core.liminal_open_window().await {
                log::info!(target: "orca::liminal", "the Liminal window could not be opened: {why}");
            }
        });
        self.liminal_changed();
    }

    /// Enter in the address field.
    pub fn liminal_enter(&mut self) {
        if self.more.beyond.liminal.connected.is_none() {
            self.liminal_connect();
        }
    }

    fn liminal_connect(&mut self) {
        let typed = self.more.beyond.liminal_url.text.clone();
        let Some(user) = liminal::parse_profile_url(&typed) else { return };
        if self.store.flag(store::LIMINAL_SIGN, false) {
            self.store.set_flag(store::LIMINAL_SIGN, false);
            self.core.liminal_sign_out();
        }
        self.store.set(store::LIMINAL_USER, user.clone());
        self.more.beyond.liminal_url = orca_interface::field::Field::new(user.clone());
        self.core.liminal_connect(Some(&user));
        self.liminal_changed();
        self.felt_at("liminal", "Saved");
    }

    fn liminal_disconnect(&mut self) {
        self.stop_following();
        self.store.set_flag(store::LIMINAL_SIGN, false);
        self.core.liminal_sign_out();
        self.store.remove(store::LIMINAL_USER);
        self.core.liminal_connect(None);
        self.more.beyond.liminal_url = orca_interface::field::Field::new("");
        self.liminal_changed();
    }

    /// Follow the front, or stop and put the listener's own name and picture back.
    fn liminal_set_follow(&mut self, on: bool) {
        if on {
            self.store
                .set_flag(store::LIMINAL_FOLLOW, self.more.followed.job.window_session.is_none());
            self.more.beyond.liminal.follow = true;
        } else {
            self.stop_following();
        }
        self.liminal_changed();
    }

    fn stop_following(&mut self) {
        self.store.set_flag(store::LIMINAL_FOLLOW, false);
        self.more.beyond.liminal.follow = false;
        let had = self.more.followed.name.take().is_some();
        self.more.followed.asked = None;
        self.restore_own_picture();
        if had {
            self.tell_friends();
            if self.in_live_pod() {
                self.send(serde_json::json!({"do": "rename", "name": self.name}));
            }
        }
    }
}

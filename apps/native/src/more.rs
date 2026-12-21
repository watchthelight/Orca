// <wtl> project: orca | file: apps/native/src/more.rs | author: watchthelight </wtl>
//! What Settings holds beyond its seven tabs (screens/Settings.svelte): Sky's place, the
//! install's progress line, the long texts, the friend settings and a friend's page, the logs
//! dialog and the picture choices. The state is in one struct, `More`, so that the shell's own
//! struct carries one field for all of it; the rules are `impl Shell` blocks here.
//!
//! Every call that can take time runs on the runtime and comes back through the inbox, as in
//! the rest of the shell.

use orca_app::update::Progress as Told;
use orca_interface::screens::settings_panes::{
    self as panes, Beyond, PlaceRead, Preview, Progress, read_place,
};
use orca_ui::anim::Key;

use crate::inbox::Msg;
use crate::shell::Shell;
use crate::store;

#[cfg(test)]
#[path = "more_tests.rs"]
pub(crate) mod tests;

/// The state of the parts of Settings that are not in the shell's own fields.
#[derive(Debug, Default)]
pub struct More {
    /// What the interface draws and keeps between frames: Sky's two fields, the page in place
    /// of a category, the long texts.
    pub beyond: Beyond,
    /// What the Liminal section follows (more_liminal.rs).
    pub followed: crate::more_liminal::Followed,
    /// The last success felt in Settings: its group, the words and when it began.
    pub felt: Option<(&'static str, String, std::time::Instant)>,
    /// Where the focus and the scroll go (more_focus.rs).
    pub moves: crate::more_focus::Focusing,
    /// Why the desktop shortcut could not be read or changed.
    pub shortcut_notice: Option<String>,
    /// The friend settings are read, are being changed, or were not read.
    pub friends_busy: bool,
    /// Asked: "Forget your Orca id?".
    pub forget_asked: bool,
    /// The "Send logs" dialog.
    pub logs: crate::more_logs::LogsState,
    /// What Help says about the license file.
    pub license_notice: Option<String>,
    /// What the next report holds, as the usage state gave it.
    pub preview: Preview,
    /// "What the next report holds" is open.
    pub see_open: bool,
    /// The serialized counts, for when the page is open.
    pub preview_text: String,
    /// "Use my location" waits for Windows.
    pub locating: bool,
    /// Why the typed place was not kept.
    pub problem: Option<String>,
    /// What became of the place.
    pub said: Option<String>,
    /// What the two fields held when they were last kept or read: a change is a difference.
    kept: (String, String),
    /// The field that had the focus at the last frame.
    focus: Option<Key>,
    /// The last step the install told.
    pub progress: Option<Progress>,
}

impl More {
    /// Settings opened: what a visit left is let go and the place is read from the profile.
    pub fn reset(&mut self, store: &store::Store) {
        let (lat, lon) = match store.sky_place() {
            Some((lat, lon)) => (lat.to_string(), lon.to_string()),
            None => (String::new(), String::new()),
        };
        self.reset_liminal(store);
        self.beyond.sky.lat = orca_interface::field::Field::new(lat.clone());
        self.beyond.sky.lon = orca_interface::field::Field::new(lon.clone());
        self.kept = (lat, lon);
        self.locating = false;
        self.problem = None;
        self.said = None;
        self.shortcut_notice = None;
        self.focus = None;
        self.beyond.inner = None;
        self.beyond.friend = None;
        self.beyond.friend_settings = panes::FriendSettings::default();
        self.see_open = false;
        self.forget_asked = false;
        self.license_notice = None;
    }

    /// An install told its step.
    pub fn told(&mut self, told: &Told) {
        self.progress = Some(Progress {
            step: told.step.to_owned(),
            received: told.received,
            total: told.total,
        });
    }

    /// Whether the line under the bar says something else than it did.
    pub fn progress_shows(&self, told: &Told) -> bool {
        let next =
            Progress { step: told.step.to_owned(), received: told.received, total: told.total };
        Progress::said(Some(&next)) != Progress::said(self.progress.as_ref())
            || Progress::bar(Some(&next)) != Progress::bar(self.progress.as_ref())
    }
}

impl Shell {
    /// A success is felt beside the heading of the group `at` (ui/Confirm.svelte): the moment
    /// begins again, even with the same words.
    pub fn felt_at(&mut self, at: &'static str, said: &str) {
        self.more.felt = Some((at, said.to_owned(), std::time::Instant::now()));
    }

    /// What is felt now and how far into its moment it is, or nothing once it is over.
    pub fn felt_now(&mut self) -> Option<orca_interface::confirm::Felt> {
        let (at, said, since) = self.more.felt.as_ref()?;
        let ms = since.elapsed().as_secs_f32() * 1000.0;
        if ms >= crate::gaps::INTRO_SAVED_MS {
            self.more.felt = None;
            return None;
        }
        Some(orca_interface::confirm::Felt { at, said: said.clone(), ms })
    }

    /// The sky follows the sun when this is on (`storeSkyLive`, then `releaseSky`): a time held
    /// on the dial is let go. No place is asked for here: with none kept the sky shows Sunrise,
    /// and the place is the person's to type or to ask for.
    pub fn set_sun(&mut self, on: bool) {
        self.store.set_flag(store::SKY_LIVE, on);
        self.store.remove(store::SKY_HELD);
    }

    /// "Use my location": Windows is asked, off the window's thread.
    pub fn locate(&mut self) {
        if self.more.locating {
            return;
        }
        self.more.locating = true;
        self.more.said = None;
        self.spawn(|core, inbox| {
            Box::pin(async move {
                inbox.post(Msg::Place(core.sky_locate().await));
            })
        });
    }

    /// What Windows answered (`useMyLocation`).
    pub fn located(&mut self, result: Result<[f64; 2], String>) {
        self.more.locating = false;
        match result {
            Ok([lat, lon]) => {
                self.more.beyond.sky.lat = orca_interface::field::Field::new(format!("{lat:.4}"));
                self.more.beyond.sky.lon = orca_interface::field::Field::new(format!("{lon:.4}"));
                self.store.set(store::SKY_LAT, lat.to_string());
                self.store.set(store::SKY_LON, lon.to_string());
                self.more.kept =
                    (self.more.beyond.sky.lat.text.clone(), self.more.beyond.sky.lon.text.clone());
                self.more.problem = None;
                self.more.said = Some(panes::words::SKY_FOUND.to_owned());
            }
            Err(reason) => {
                self.more.said = Some(panes::words::sky_locate_failed(&reason));
            }
        }
    }

    /// The typed place is kept, cleared, or refused with the reason (`savePlace`).
    pub fn save_place(&mut self) {
        let (lat, lon) =
            (self.more.beyond.sky.lat.text.clone(), self.more.beyond.sky.lon.text.clone());
        self.more.kept = (lat.clone(), lon.clone());
        self.more.said = None;
        match read_place(&lat, &lon) {
            PlaceRead::Both => self.more.problem = Some(panes::words::SKY_BOTH.to_owned()),
            PlaceRead::Range => self.more.problem = Some(panes::words::SKY_RANGE.to_owned()),
            PlaceRead::Clear => {
                self.more.problem = None;
                self.store.remove(store::SKY_LAT);
                self.store.remove(store::SKY_LON);
                self.more.said = Some(panes::words::SKY_CLEARED.to_owned());
            }
            PlaceRead::Place { lat, lon } => {
                self.more.problem = None;
                self.store.set(store::SKY_LAT, lat.to_string());
                self.store.set(store::SKY_LON, lon.to_string());
                self.more.said = Some(panes::words::sky_kept(&lat.to_string(), &lon.to_string()));
                self.felt_at("sky", "Saved");
            }
        }
    }

    /// A field of the place is changed once it is let go of or Enter is pressed in it, as an
    /// input's `change` comes. Called with what has the focus now, at each frame of Settings.
    pub fn place_focus(&mut self, now: Option<Key>) {
        let was = std::mem::replace(&mut self.more.focus, now);
        let (lat, lon) = (panes::keys::SKY_LAT, panes::keys::SKY_LON);
        let left = was.is_some_and(|was| (was == lat || was == lon) && now != Some(was));
        if left && self.place_changed() {
            self.save_place();
        }
    }

    fn place_changed(&self) -> bool {
        self.more.kept
            != (self.more.beyond.sky.lat.text.clone(), self.more.beyond.sky.lon.text.clone())
    }

    /// Enter in a field of the place keeps it, if it changed.
    pub fn place_enter(&mut self) {
        if self.place_changed() {
            self.save_place();
        }
    }
}

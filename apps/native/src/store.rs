// <wtl> project: orca | file: apps/native/src/store.rs | author: watchthelight </wtl>
//! What the listener chose and Orca remembers between runs (apps/desktop/src/lib/profile.ts).
//!
//! The WebView program kept these in the page's localStorage. There is no page here, so they are
//! one small JSON file in the data folder, `profile.json`, with the same keys and the same
//! values as text: `orca.player`, `orca.name`, `orca.hue`, `orca.queue-hidden`,
//! `orca.compact-on-top`, `orca.tray-told`, `orca.intro-seen`, `orca.updateChecks`, `sky.live`,
//! `sky.lat`, `sky.lon`, `sky.held`, `cover.light` and `discord.presence`. A value that cannot
//! be read takes its default, as an empty localStorage did.
//!
//! The values of an install that ran the WebView program sit in the WebView's own database under
//! the data folder. `carry.rs` reads that once at the first start and fills the keys this file
//! does not have yet.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

pub const PLAYER: &str = "orca.player";
pub const NAME: &str = "orca.name";
pub const HUE: &str = "orca.hue";
pub const QUEUE_HIDDEN: &str = "orca.queue-hidden";
pub const COMPACT_ON_TOP: &str = "orca.compact-on-top";
pub const TRAY_TOLD: &str = "orca.tray-told";
pub const INTRO_SEEN: &str = "orca.intro-seen";
pub const UPDATE_CHECKS: &str = "orca.updateChecks";
pub const SKY_LIVE: &str = "sky.live";
pub const SKY_LAT: &str = "sky.lat";
pub const SKY_LON: &str = "sky.lon";
pub const SKY_HELD: &str = "sky.held";
pub const COVER_LIGHT: &str = "cover.light";
pub const SPOTIFY_QUEUE: &str = "spotify.queue";
pub const DISCORD: &str = "discord.presence";
/// The user name of the Liminal profile that is followed (docs/decisions/0027).
pub const LIMINAL_USER: &str = "liminal.user";
/// The fronting member stands for the listener in a Pod.
pub const LIMINAL_FOLLOW: &str = "liminal.follow";
/// Liminal's own window is read (docs/decisions/0027).
pub const LIMINAL_SIGN: &str = "liminal.sign";

/// The version whose intro was last shown (`INTRO_VERSION` in profile.ts).
pub const INTRO_VERSION: &str = "2.0.0";
/// The longest name the protocol carries, in characters.
pub const MAX_NAME: usize = 40;

/// The file and what it holds.
#[derive(Debug)]
pub struct Store {
    path: Option<PathBuf>,
    values: Map<String, Value>,
}

impl Store {
    /// Reads `profile.json` in `folder`. A file that is missing or damaged is an empty one.
    pub fn open(folder: Option<&Path>) -> Self {
        let path = folder.map(|folder| folder.join("profile.json"));
        let values = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| match value {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default();
        Self { path, values }
    }

    /// A store that keeps nothing on disk, for tests.
    #[cfg(test)]
    pub fn memory() -> Self {
        Self { path: None, values: Map::new() }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).and_then(Value::as_str)
    }

    /// Keeps a value and writes the file (a temporary file renamed over it, so a crash leaves
    /// the old one whole). A failure to write is logged and the value still stands this run.
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.values.insert(key.to_owned(), Value::String(value.into()));
        self.save();
    }

    /// Takes a value away and writes the file (`removeItem`).
    pub fn remove(&mut self, key: &str) {
        if self.values.remove(key).is_some() {
            self.save();
        }
    }

    /// Puts these values in where the file has none, with one write, and says which were put
    /// in. A key the file has is left as it is: the carry-over from 2.5.6's page
    /// (`carry.rs`) never replaces what this program wrote.
    pub fn fill(&mut self, pairs: Vec<(&'static str, String)>) -> Vec<&'static str> {
        let mut put = Vec::new();
        for (key, value) in pairs {
            if !self.values.contains_key(key) {
                self.values.insert(key.to_owned(), Value::String(value));
                put.push(key);
            }
        }
        if !put.is_empty() {
            self.save();
        }
        put
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let Ok(text) = serde_json::to_string_pretty(&Value::Object(self.values.clone())) else {
            return;
        };
        let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
            let temporary = path.with_extension("json.tmp");
            std::fs::write(&temporary, text)?;
            std::fs::rename(&temporary, path)
        });
        if let Err(error) = written {
            log::warn!(target: "orca::shell", "could not keep the profile: {error}");
        }
    }

    // The values of profile.ts, one by one.

    /// The music player chosen, as the shell names it (`spotify`, `youtube_music`, ...).
    pub fn player(&self) -> Option<&str> {
        self.get(PLAYER)
            .filter(|name| orca_app::players::Player::ALL.iter().any(|p| player_id(*p) == *name))
    }

    pub fn name(&self) -> String {
        self.get(NAME).unwrap_or("").trim().to_owned()
    }

    /// The avatar's hue, 0 to 359. Drawn once and kept.
    pub fn hue(&mut self) -> u16 {
        if let Some(kept) = self.get(HUE).and_then(|text| text.trim().parse::<u16>().ok())
            && kept < 360
        {
            return kept;
        }
        let drawn = drawn_hue();
        self.set(HUE, drawn.to_string());
        drawn
    }

    pub fn flag(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some("1") => true,
            Some("0") => false,
            _ => default,
        }
    }

    pub fn set_flag(&mut self, key: &str, on: bool) {
        self.set(key, if on { "1" } else { "0" });
    }

    /// What of the intro is owed (lib/intro.ts, `introOwed`).
    pub fn intro_owed(&self) -> Owed {
        owed(self.get(INTRO_SEEN), INTRO_VERSION)
    }

    /// The place the live sky uses, if one is set and in range.
    pub fn sky_place(&self) -> Option<(f64, f64)> {
        let number = |key| self.get(key)?.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        let (lat, lon) = (number(SKY_LAT)?, number(SKY_LON)?);
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
    }

    /// The time of day the sun was set to by hand, in minutes after midnight.
    pub fn sky_held(&self) -> Option<f64> {
        let minutes = self.get(SKY_HELD)?.trim().parse::<f64>().ok()?;
        // Older native builds could round a held midnight up to 1440.
        if minutes == 1440.0 {
            return Some(0.0);
        }
        (minutes.is_finite() && (0.0..1440.0).contains(&minutes)).then_some(minutes)
    }
}

/// Whether `name` is the name of a player (`player_id`).
pub fn player_known(name: &str) -> bool {
    orca_app::players::Player::ALL.iter().any(|p| player_id(*p) == name)
}

/// Whether `text` is a version of three numbers, as `older` reads them (a version is never
/// older than 0.0.0, and what is not a version always is).
pub fn is_version(text: &str) -> bool {
    !older(text, "0.0.0")
}

/// The name the shell and the file give a player.
pub fn player_id(player: orca_app::players::Player) -> &'static str {
    use orca_app::players::Player;
    match player {
        Player::Spotify => "spotify",
        Player::Tidal => "tidal",
        Player::YoutubeMusic => "youtube_music",
        Player::Qobuz => "qobuz",
        Player::AppleMusic => "apple_music",
        Player::SoundCloud => "soundcloud",
    }
}

/// A hue for somebody who has none yet: any of the 360, from the clock.
fn drawn_hue() -> u16 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos() ^ (since.as_secs() as u32).rotate_left(13));
    (nanos % 360) as u16
}

/// What of the intro one listener still has to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owed {
    All,
    New,
    None,
}

/// Whoever last finished an intro older than this version sees the whole of it once more.
const WHOLE_AGAIN: &str = "2.0.0";

/// From what was kept when an intro was last finished and the version of this build's intro
/// (lib/intro.ts, `introOwed`).
pub fn owed(seen: Option<&str>, current: &str) -> Owed {
    match seen {
        Some(seen) if seen == current => Owed::None,
        None => Owed::All,
        Some(seen) if older(seen, WHOLE_AGAIN) => Owed::All,
        Some(_) => Owed::New,
    }
}

/// Whether version `one` comes before `other`. Something that is not a version comes before
/// every version: it can only have been kept by an older build.
pub fn older(one: &str, other: &str) -> bool {
    fn parts(version: &str) -> Option<[u64; 3]> {
        let mut parts = version.trim().split('.');
        let mut out = [0; 3];
        for slot in &mut out {
            let part = parts.next()?;
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *slot = part.parse().ok()?;
        }
        parts.next().is_none().then_some(out)
    }
    let Some(b) = parts(other) else { return false };
    let Some(a) = parts(one) else { return true };
    a < b
}

/// Whether `name` can be sent as it is (profile.ts, `nameFits`).
pub fn name_fits(name: &str) -> bool {
    let length = name.trim().chars().count();
    (1..=MAX_NAME).contains(&length)
}

#[cfg(test)]
mod tests {
    use super::{Owed, Store, name_fits, older, owed};

    #[test]
    fn the_intro_is_owed_as_lib_intro_says() {
        assert_eq!(owed(None, "2.0.0"), Owed::All);
        assert_eq!(owed(Some("2.0.0"), "2.0.0"), Owed::None);
        assert_eq!(owed(Some("1.9.0"), "2.0.0"), Owed::All);
        assert_eq!(owed(Some("garbage"), "2.0.0"), Owed::All);
        assert_eq!(owed(Some("2.0.0"), "2.1.0"), Owed::New);
        assert!(older("1.8.3", "2.0.0"));
        assert!(!older("2.0.0", "2.0.0"));
        assert!(!older("2.0.1", "2.0.0"));
    }

    #[test]
    fn a_name_fits_from_one_to_forty_characters() {
        assert!(!name_fits("   "));
        assert!(name_fits(" a "));
        assert!(name_fits(&"b".repeat(40)));
        assert!(!name_fits(&"b".repeat(41)));
        assert!(name_fits(&"\u{e9}".repeat(40)));
    }

    #[test]
    fn values_come_back_as_the_page_kept_them() {
        let folder = std::env::temp_dir().join(format!("orca-store-test-{}", std::process::id()));
        let mut store = Store::open(Some(&folder));
        assert_eq!(store.player(), None);
        store.set(super::PLAYER, "tidal");
        store.set(super::NAME, "  Bash ");
        store.set_flag(super::QUEUE_HIDDEN, true);
        let hue = store.hue();
        assert!(hue < 360);
        let mut again = Store::open(Some(&folder));
        assert_eq!(again.player(), Some("tidal"));
        assert_eq!(again.name(), "Bash");
        assert!(again.flag(super::QUEUE_HIDDEN, false));
        assert_eq!(again.hue(), hue);
        assert!(again.flag(super::UPDATE_CHECKS, true), "update checks are on until switched off");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_player_that_is_not_one_is_none() {
        let mut store = Store::memory();
        store.set(super::PLAYER, "napster");
        assert_eq!(store.player(), None);
    }

    #[test]
    fn the_sky_place_must_be_on_the_earth() {
        let mut store = Store::memory();
        store.set(super::SKY_LAT, "52.5");
        store.set(super::SKY_LON, "13.4");
        assert_eq!(store.sky_place(), Some((52.5, 13.4)));
        store.set(super::SKY_LAT, "91");
        assert_eq!(store.sky_place(), None);
    }
}

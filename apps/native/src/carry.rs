// <wtl> project: orca | file: apps/native/src/carry.rs | author: watchthelight </wtl>
//! The step that carries what Orca 2.5.6 kept in the WebView's Local Storage into
//! `profile.json`, once, before the first window (docs/plans/native-app-2.6.md, risk 3).
//!
//! The page of 2.5.6 kept fourteen values (apps/desktop/src/lib/profile.ts, the keys of
//! `store.rs`). Its WebView, Microsoft Edge WebView2, keeps Local Storage in a LevelDB folder
//! under the user data folder of the program: Tauri 2 puts that under the application's local
//! data folder, `%LOCALAPPDATA%\org.watchthelight.orca\EBWebView\Default\Local Storage\leveldb`,
//! and the page's origin is `https://tauri.localhost` (`useHttpsScheme` in tauri.conf.json;
//! Tauri 2 with that setting off serves `http://tauri.localhost`, which is read as well).
//! `WEBVIEW2_USER_DATA_FOLDER`, which the test scripts set, takes the place of the data folder.
//!
//! The rules:
//! - Nothing to carry costs one `is_dir` call on each of at most two paths, and only on a start
//!   where the step has not run. No folder leaves no mark, so no file is written for it.
//! - A key that `profile.json` already has is never replaced: whatever this program wrote is
//!   newer than anything the page left.
//! - Each value is checked the way the store reads it, and one that would not be read is left
//!   out. A folder with some of the keys carries those.
//! - A folder that is read, whole or damaged, is marked done (`orca.carried-over` in
//!   `profile.json`), so the step runs once. A folder with a file that could not be opened (the
//!   WebView of a program still running holds its files) is carried as far as it was read and
//!   not marked, so the next start tries again.
//! - It runs on the thread that starts the program, before the window exists, and only reads.

use std::path::{Path, PathBuf};

use crate::leveldb;
use crate::store::{self, Store};

/// The key in `profile.json` that says the step has run.
pub const DONE: &str = "orca.carried-over";

/// The origins the page of 2.5.6 had, best first.
const ORIGINS: [&str; 2] = ["https://tauri.localhost", "http://tauri.localhost"];

/// The values the page kept, which are the keys of the store.
const KEYS: [&str; 14] = [
    store::PLAYER,
    store::NAME,
    store::HUE,
    store::QUEUE_HIDDEN,
    store::COMPACT_ON_TOP,
    store::TRAY_TOLD,
    store::INTRO_SEEN,
    store::UPDATE_CHECKS,
    store::SKY_LIVE,
    store::SKY_LAT,
    store::SKY_LON,
    store::SKY_HELD,
    store::COVER_LIGHT,
    store::DISCORD,
];

/// How the step ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It had run before.
    AlreadyDone,
    /// There is no WebView folder with Local Storage: nothing to carry.
    NoFolder,
    /// A folder was read: how many values were put into the profile, and how it went.
    Read { carried: usize, busy: bool, damaged: bool },
}

/// The Local Storage folders the program of 2.5.6 can have left, the one an override names
/// first.
pub fn folders(data: Option<&Path>, override_root: Option<&Path>) -> Vec<PathBuf> {
    [override_root, data]
        .into_iter()
        .flatten()
        .map(|root| root.join("EBWebView").join("Default").join("Local Storage").join("leveldb"))
        .collect()
}

/// Runs the step over the folders `folders` names. `store` is changed and saved once.
pub fn run(store: &mut Store, folders: &[PathBuf]) -> Outcome {
    if store.get(DONE).is_some() {
        return Outcome::AlreadyDone;
    }
    let present: Vec<&PathBuf> = folders.iter().filter(|folder| folder.is_dir()).collect();
    if present.is_empty() {
        return Outcome::NoFolder;
    }
    let (mut busy, mut damaged) = (false, false);
    let mut found: Vec<(&'static str, String)> = Vec::new();
    for folder in present {
        let Some(scan) = leveldb::scan(folder, &|key| origin_of(key).is_some()) else {
            busy = true;
            continue;
        };
        busy |= scan.busy;
        damaged |= scan.damaged;
        let mut best: Vec<(&'static str, usize, u64, String)> = Vec::new();
        for (key, (seq, value)) in &scan.newest {
            let (Some((rank, name)), Some(value)) = (origin_of(key), value.as_deref()) else {
                continue;
            };
            let Some(name) = KEYS.iter().copied().find(|known| *known == name) else { continue };
            let Some(text) = value_text(value).and_then(|text| clean(name, &text)) else {
                continue;
            };
            // Of two origins the newest write is the one the page last showed.
            match best.iter_mut().find(|row| row.0 == name) {
                Some(row) if row.2 >= *seq => {}
                Some(row) => *row = (name, rank, *seq, text),
                None => best.push((name, rank, *seq, text)),
            }
        }
        found.extend(best.into_iter().map(|(name, _, _, text)| (name, text)));
    }
    let mut pairs = found;
    // The first folder named wins where two hold the same key.
    let mut seen: Vec<&str> = Vec::new();
    pairs.retain(|(key, _)| {
        let fresh = !seen.contains(key);
        seen.push(key);
        fresh
    });
    if !busy {
        pairs.push((DONE, "1".into()));
    }
    let carried = store.fill(pairs).iter().filter(|key| **key != DONE).count();
    log::info!(
        target: "orca::shell",
        "carried {carried} values from the WebView's Local Storage (busy {busy}, damaged {damaged})"
    );
    Outcome::Read { carried, busy, damaged }
}

/// For a LevelDB key of Local Storage, which origin it is for (its place in [`ORIGINS`]) and
/// the name of the value. Chromium writes `_`, the origin, a zero byte, then one byte for the
/// width of the name's characters (1 for 8 bits, 0 for 16) and the name. Some versions end the
/// origin with a slash.
fn origin_of(key: &[u8]) -> Option<(usize, String)> {
    let rest = key.strip_prefix(b"_")?;
    let zero = rest.iter().position(|b| *b == 0)?;
    let origin = std::str::from_utf8(&rest[..zero]).ok()?;
    let origin = origin.strip_suffix('/').unwrap_or(origin);
    let rank = ORIGINS.iter().position(|known| *known == origin)?;
    let name = value_text(&rest[zero + 1..])?;
    Some((rank, name))
}

/// A string as Local Storage keeps it: a byte for the width of the characters, then them.
fn value_text(bytes: &[u8]) -> Option<String> {
    let (&width, rest) = bytes.split_first()?;
    match width {
        1 => Some(rest.iter().map(|b| char::from(*b)).collect()),
        0 if rest.len() % 2 == 0 => {
            let (pairs, _) = rest.as_chunks::<2>();
            let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
            String::from_utf16(&units).ok()
        }
        _ => None,
    }
}

/// The value as the store would read it, or `None` for one it would take for no value.
fn clean(key: &str, value: &str) -> Option<String> {
    let number = |text: &str| text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    let flag = matches!(value, "0" | "1");
    match key {
        store::PLAYER => store::player_known(value).then(|| value.to_owned()),
        store::NAME => store::name_fits(value).then(|| value.trim().to_owned()),
        store::HUE => {
            value.trim().parse::<u16>().ok().filter(|hue| *hue < 360).map(|h| h.to_string())
        }
        store::INTRO_SEEN => store::is_version(value).then(|| value.trim().to_owned()),
        store::SKY_LAT => {
            number(value).filter(|n| (-90.0..=90.0).contains(n)).map(|_| value.trim().to_owned())
        }
        store::SKY_LON => {
            number(value).filter(|n| (-180.0..=180.0).contains(n)).map(|_| value.trim().to_owned())
        }
        store::SKY_HELD => {
            number(value).filter(|n| (0.0..1440.0).contains(n)).map(|_| value.trim().to_owned())
        }
        _ => flag.then(|| value.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{DONE, Outcome, clean, folders, origin_of, run, value_text};
    use crate::leveldb::masked_crc;
    use crate::store::{self, Store};

    /// The Local Storage folder the program of 2.5.6 leaves, made by
    /// `tests/fixtures/make_local_storage.py`: a table and a log, with made-up values.
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/local-storage").join(name)
    }

    fn temp(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("orca-carry-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a temporary folder");
        folder
    }

    /// One whole record of a log.
    fn record(kind: u8, data: &[u8]) -> Vec<u8> {
        let mut sum = vec![kind];
        sum.extend_from_slice(data);
        let mut out = masked_crc(&sum).to_le_bytes().to_vec();
        out.extend_from_slice(&(data.len() as u16).to_le_bytes());
        out.push(kind);
        out.extend_from_slice(data);
        out
    }

    /// A write batch of values: `(key, value)`, the first with this sequence number.
    fn batch(seq: u64, rows: &[(&[u8], Option<&[u8]>)]) -> Vec<u8> {
        let mut out = seq.to_le_bytes().to_vec();
        out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
        for (key, value) in rows {
            out.push(u8::from(value.is_some()));
            out.push(key.len() as u8);
            out.extend_from_slice(key);
            if let Some(value) = value {
                out.push(value.len() as u8);
                out.extend_from_slice(value);
            }
        }
        out
    }

    fn key(name: &str) -> Vec<u8> {
        let mut out = b"_https://tauri.localhost\0\x01".to_vec();
        out.extend_from_slice(name.as_bytes());
        out
    }

    fn text(value: &str) -> Vec<u8> {
        let mut out = vec![1];
        out.extend_from_slice(value.as_bytes());
        out
    }

    /// A folder holding one log with these batches.
    fn folder_with_log(name: &str, batches: &[Vec<u8>]) -> PathBuf {
        let root = temp(name);
        let leveldb = root.join("EBWebView/Default/Local Storage/leveldb");
        std::fs::create_dir_all(&leveldb).expect("the folder");
        let mut file = Vec::new();
        for one in batches {
            file.extend(record(1, one));
        }
        std::fs::write(leveldb.join("000003.log"), file).expect("the log");
        root
    }

    fn run_over(root: &Path, store: &mut Store) -> Outcome {
        run(store, &folders(Some(root), None))
    }

    #[test]
    fn keys_and_values_are_read_as_chromium_writes_them() {
        assert_eq!(origin_of(&key("orca.name")), Some((0, "orca.name".to_owned())));
        let mut wide = b"_http://tauri.localhost/\0\0".to_vec();
        wide.extend("sky.lat".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(origin_of(&wide), Some((1, "sky.lat".to_owned())));
        assert_eq!(origin_of(b"_https://example.com\0\x01orca.name"), None);
        assert_eq!(origin_of(b"META:https://tauri.localhost"), None);
        assert_eq!(value_text(&[1, 0xe9]).as_deref(), Some("\u{e9}"));
        let wide: Vec<u8> = std::iter::once(0)
            .chain("\u{2603}".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(value_text(&wide).as_deref(), Some("\u{2603}"));
        assert_eq!(value_text(&[0, 65]), None);
        assert_eq!(value_text(&[7, 65]), None);
    }

    #[test]
    fn a_value_the_store_would_not_read_is_left_out() {
        assert_eq!(clean(store::PLAYER, "tidal").as_deref(), Some("tidal"));
        assert_eq!(clean(store::PLAYER, "napster"), None);
        assert_eq!(clean(store::NAME, "  Mira  ").as_deref(), Some("Mira"));
        assert_eq!(clean(store::NAME, "   "), None);
        assert_eq!(clean(store::HUE, "359").as_deref(), Some("359"));
        assert_eq!(clean(store::HUE, "360"), None);
        assert_eq!(clean(store::QUEUE_HIDDEN, "1").as_deref(), Some("1"));
        assert_eq!(clean(store::QUEUE_HIDDEN, "yes"), None);
        assert_eq!(clean(store::SKY_LAT, "52.5").as_deref(), Some("52.5"));
        assert_eq!(clean(store::SKY_LAT, "91"), None);
        assert_eq!(clean(store::SKY_LON, "-180"), Some("-180".to_owned()));
        assert_eq!(clean(store::SKY_HELD, "1440"), None);
        assert_eq!(clean(store::SKY_HELD, "725.5").as_deref(), Some("725.5"));
        assert_eq!(clean(store::INTRO_SEEN, "2.5.6").as_deref(), Some("2.5.6"));
        assert_eq!(clean(store::INTRO_SEEN, "later"), None);
    }

    #[test]
    fn no_folder_is_nothing_to_carry_and_leaves_no_mark() {
        let root = temp("none");
        let mut store = Store::open(Some(&root));
        assert_eq!(run_over(&root, &mut store), Outcome::NoFolder);
        assert_eq!(store.get(DONE), None);
        assert!(!root.join("profile.json").exists(), "no file is written for nothing");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn values_are_carried_once_and_the_step_does_not_run_again() {
        let root = folder_with_log(
            "once",
            &[batch(
                7,
                &[
                    (&key("orca.name"), Some(&text("Mira"))),
                    (&key("orca.player"), Some(&text("tidal"))),
                    (&key("sky.live"), Some(&text("1"))),
                    (&key("orca.hue"), Some(&text("200"))),
                    (&key("unrelated"), Some(&text("x"))),
                ],
            )],
        );
        let mut store = Store::open(Some(&root));
        let first = run_over(&root, &mut store);
        assert_eq!(first, Outcome::Read { carried: 4, busy: false, damaged: false });
        let mut again = Store::open(Some(&root));
        assert_eq!(again.name(), "Mira");
        assert_eq!(again.player(), Some("tidal"));
        assert_eq!(again.hue(), 200);
        assert!(again.flag(store::SKY_LIVE, false));
        assert_eq!(again.get(DONE), Some("1"));
        assert_eq!(run_over(&root, &mut again), Outcome::AlreadyDone);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_newest_entry_wins_and_a_deletion_removes() {
        let root = folder_with_log(
            "newest",
            &[
                batch(
                    1,
                    &[
                        (&key("orca.name"), Some(&text("Old"))),
                        (&key("sky.lat"), Some(&text("10"))),
                        (&key("sky.lon"), Some(&text("20"))),
                    ],
                ),
                batch(4, &[(&key("orca.name"), Some(&text("New"))), (&key("sky.lat"), None)]),
            ],
        );
        let mut store = Store::open(Some(&root));
        let first = run_over(&root, &mut store);
        assert_eq!(first, Outcome::Read { carried: 2, busy: false, damaged: false });
        assert_eq!(store.name(), "New");
        assert_eq!(store.get(store::SKY_LAT), None, "a cleared place stays cleared");
        assert_eq!(store.get(store::SKY_LON), Some("20"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn values_the_profile_already_has_are_never_replaced() {
        let root = folder_with_log(
            "keep",
            &[batch(
                1,
                &[
                    (&key("orca.name"), Some(&text("Page"))),
                    (&key("orca.player"), Some(&text("qobuz"))),
                ],
            )],
        );
        let mut store = Store::open(Some(&root));
        store.set(store::NAME, "Native");
        let first = run_over(&root, &mut store);
        assert_eq!(first, Outcome::Read { carried: 1, busy: false, damaged: false });
        assert_eq!(store.name(), "Native");
        assert_eq!(store.player(), Some("qobuz"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_log_gives_what_came_before_the_damage_and_is_marked_done() {
        let root = temp("damaged");
        let leveldb = root.join("EBWebView/Default/Local Storage/leveldb");
        std::fs::create_dir_all(&leveldb).expect("the folder");
        let mut file = record(1, &batch(1, &[(&key("orca.name"), Some(&text("Mira")))]));
        let mut broken = record(1, &batch(2, &[(&key("orca.player"), Some(&text("tidal")))]));
        let last = broken.len() - 1;
        broken[last] ^= 0xff;
        file.extend(broken);
        file.extend(record(1, &batch(3, &[(&key("orca.hue"), Some(&text("10")))])));
        std::fs::write(leveldb.join("000003.log"), file).expect("the log");
        let mut store = Store::open(Some(&root));
        let first = run_over(&root, &mut store);
        assert_eq!(first, Outcome::Read { carried: 1, busy: false, damaged: true });
        assert_eq!(store.name(), "Mira");
        assert_eq!(store.player(), None);
        assert_eq!(store.get(DONE), Some("1"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_table_cut_short_is_damage_and_a_file_held_by_another_program_is_busy() {
        use std::os::windows::fs::OpenOptionsExt;
        let root =
            folder_with_log("short", &[batch(1, &[(&key("orca.name"), Some(&text("Mira")))])]);
        let leveldb = root.join("EBWebView/Default/Local Storage/leveldb");
        std::fs::write(leveldb.join("000006.ldb"), b"too short").expect("a short table");
        let mut store = Store::open(Some(&root));
        let first = run_over(&root, &mut store);
        assert_eq!(first, Outcome::Read { carried: 1, busy: false, damaged: true });
        let _ = std::fs::remove_dir_all(&root);

        // A file opened with no sharing, as a running WebView holds its files.
        let root =
            folder_with_log("held", &[batch(1, &[(&key("orca.name"), Some(&text("Mira")))])]);
        let log = root.join("EBWebView/Default/Local Storage/leveldb/000003.log");
        let held =
            std::fs::OpenOptions::new().read(true).share_mode(0).open(&log).expect("held open");
        let mut store = Store::open(Some(&root));
        let second = run_over(&root, &mut store);
        assert_eq!(second, Outcome::Read { carried: 0, busy: true, damaged: false });
        assert_eq!(store.get(DONE), None, "a busy folder is tried again at the next start");
        drop(held);
        let third = run_over(&root, &mut store);
        assert_eq!(third, Outcome::Read { carried: 1, busy: false, damaged: false });
        assert_eq!(store.name(), "Mira");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_fixture_folder_is_carried_whole() {
        let mut store = Store::memory();
        let ok = vec![fixture("ok")];
        let first = run(&mut store, &ok);
        assert_eq!(first, Outcome::Read { carried: 14, busy: false, damaged: false });
        assert_eq!(store.name(), "Mira \u{2603}");
        assert_eq!(store.player(), Some("youtube_music"));
        assert_eq!(store.get(store::HUE), Some("212"));
        assert_eq!(store.get(store::INTRO_SEEN), Some("2.5.6"));
        assert_eq!(store.get(store::UPDATE_CHECKS), Some("0"));
        assert_eq!(store.get(store::SKY_LAT), Some("52.52"));
        assert_eq!(store.get(store::SKY_LON), Some("13.405"));
        assert_eq!(store.get(store::SKY_HELD), Some("725.5"));
        assert_eq!(store.get(store::SKY_LIVE), Some("1"));
        assert_eq!(store.get(store::COVER_LIGHT), Some("0"));
        assert_eq!(store.get(store::DISCORD), Some("1"));
        assert_eq!(store.get(store::QUEUE_HIDDEN), Some("1"));
        assert_eq!(store.get(store::COMPACT_ON_TOP), Some("1"));
        assert_eq!(store.get(store::TRAY_TOLD), Some("1"));
    }

    #[test]
    fn the_partial_fixture_carries_what_it_has() {
        let mut store = Store::memory();
        let partial = vec![fixture("partial")];
        let first = run(&mut store, &partial);
        assert_eq!(first, Outcome::Read { carried: 2, busy: false, damaged: false });
        assert_eq!(store.name(), "Jo");
        assert_eq!(store.player(), None, "an unknown player is left out");
        assert_eq!(store.get(store::SKY_LAT), None, "a latitude off the earth is left out");
    }

    #[test]
    fn the_corrupt_fixture_is_read_as_far_as_it_goes() {
        let mut store = Store::memory();
        let corrupt = vec![fixture("corrupt")];
        let first = run(&mut store, &corrupt);
        assert!(matches!(first, Outcome::Read { damaged: true, busy: false, .. }), "{first:?}");
        assert_eq!(store.name(), "Mira \u{2603}", "the intact table still gives its values");
    }

    #[test]
    fn checking_for_nothing_to_carry_is_cheap() {
        let root = temp("cheap");
        let found = folders(Some(&root), Some(&root.join("elsewhere")));
        let mut store = Store::memory();
        let started = std::time::Instant::now();
        let runs = 1000;
        for _ in 0..runs {
            assert_eq!(run(&mut store, &found), Outcome::NoFolder);
        }
        let each = started.elapsed() / runs;
        // The step runs once per start: this bound is a thousand times what it takes.
        assert!(each < std::time::Duration::from_millis(1), "each took {each:?}");
        println!("carry, no folder: {each:?} per check, two paths");
        let _ = std::fs::remove_dir_all(&root);
    }
}

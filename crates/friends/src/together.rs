// <wtl> project: orca | file: crates/friends/src/together.rs | author: watchthelight </wtl>
//! Time together, counted on this computer and kept in a file in Orca's data folder. With
//! "Keep our time together" on (Orca 2.1), the running totals of recent Pods (`PodTally`) go to
//! the report service as well, so they follow the person to another computer; nothing else of
//! this file does (docs/plans/friends-tab-2.1.md).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{FriendsError, OrcaId};

/// What two people did together, as this computer saw it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Together {
    /// Milliseconds both were in a Pod and something played.
    pub listened_ms: u64,
    /// Pods both were in.
    pub pods: u32,
    /// Tracks that started while both were in.
    pub tracks: u32,
    /// When they first and last shared a Pod, in milliseconds since 1970.
    pub first_ms: u64,
    pub last_ms: u64,
    /// Tracks both loved in a Pod (2.1), by track key.
    #[serde(default)]
    pub loved: BTreeSet<String>,
    /// Days, YYYY-MM-DD in UTC, they were in a Pod together while something played (2.1).
    #[serde(default)]
    pub days: BTreeSet<String>,
}

/// How many days a person's count keeps, for streaks.
const KEEP_DAYS: usize = 400;

impl Together {
    /// Songs both loved, on this computer.
    pub fn loved_count(&self) -> u32 {
        u32::try_from(self.loved.len()).unwrap_or(u32::MAX)
    }

    /// The current and the longest run of days in a row, on this computer.
    pub fn streaks(&self, today: &str) -> (u32, u32) {
        streaks(self.days.iter().map(String::as_str), today)
    }
}

/// The current run of days in a row (ending today or yesterday) and the longest, from days in
/// YYYY-MM-DD form. Days that do not read are skipped.
pub fn streaks<'a>(days: impl Iterator<Item = &'a str>, today: &str) -> (u32, u32) {
    let numbers: BTreeSet<i64> = days.filter_map(day_number).collect();
    let (mut longest, mut run, mut last) = (0u32, 0u32, None::<i64>);
    for &day in &numbers {
        run = if last == Some(day - 1) { run + 1 } else { 1 };
        longest = longest.max(run);
        last = Some(day);
    }
    let Some(today) = day_number(today) else { return (0, longest) };
    let current = match last {
        Some(end) if end == today || end == today - 1 => run,
        _ => 0,
    };
    (current, longest)
}

/// Days since 1970-01-01 for YYYY-MM-DD (Howard Hinnant's days_from_civil).
fn day_number(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let mp = (month + 9) % 12;
    let day_of_year = (153 * mp + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some(era * 146_097 + day_of_era - 719_468)
}

/// How many people go in one import report: the service takes 20 Pods a report.
pub const IMPORT_AT_ONCE: usize = 20;
/// How many recent Pods keep their running totals for the service.
const KEEP_PODS: usize = 40;
/// How many tracks one pair in one Pod keeps: the service takes 500 a report.
const KEEP_TRACKS: usize = 60;

/// One track as it played while two people shared a Pod.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackTally {
    pub title: String,
    pub artist: String,
    pub ms: u64,
}

/// What this computer counted with one person in one Pod.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PairTally {
    pub ms: u64,
    /// By track key (`track_key`).
    pub tracks: BTreeMap<String, TrackTally>,
    /// Tracks both loved in this Pod, by track key.
    pub loved: BTreeSet<String>,
    /// Days of this Pod, YYYY-MM-DD in UTC, while something played.
    pub days: BTreeSet<String>,
}

/// The running totals of one Pod, as this computer counted them. Sent whole each time, so a
/// report sent twice or lost changes nothing on the service.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PodTally {
    pub first_ms: u64,
    pub last_ms: u64,
    /// This person's own time in the Pod while something played.
    pub ms: u64,
    /// YYYY-MM in UTC when the Pod began.
    pub month: String,
    /// By Orca id in hex.
    pub with: BTreeMap<String, PairTally>,
    /// Changed since the service last took it.
    pub unsent: bool,
}

/// The counts of every person this computer shared a Pod with, by Orca id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    people: BTreeMap<String, Together>,
    /// Own time in Pods while something played, by YYYY-MM in UTC.
    #[serde(default)]
    months: BTreeMap<String, u64>,
    /// Running totals of recent Pods, by Pod key (`pod_key`).
    #[serde(default)]
    pods: BTreeMap<String, PodTally>,
    /// The counts before 2.1 went to the service once.
    #[serde(default)]
    imported: bool,
}

/// The key the service knows a Pod by: the SHA-256 of its id, the same for everyone in it.
pub fn pod_key(id: &str) -> String {
    use sha2::{Digest, Sha256};
    data_encoding::HEXLOWER.encode(&Sha256::digest(id.as_bytes()))
}

/// The key a track is counted by: its ISRC when known, else its title and first artist, so both
/// sides of a Pod, which see the same queue, count it under the same key.
pub fn track_key(isrc: Option<&str>, title: &str, artist: &str) -> String {
    match isrc.map(str::trim).filter(|code| !code.is_empty()) {
        Some(code) => format!("isrc:{}", code.to_ascii_uppercase()),
        None => format!("t:{}|{}", title.trim().to_lowercase(), artist.trim().to_lowercase()),
    }
}

impl Ledger {
    pub fn get(&self, id: OrcaId) -> Option<&Together> {
        self.people.get(&id.hex())
    }

    pub fn all(&self) -> impl Iterator<Item = (OrcaId, &Together)> {
        self.people.iter().filter_map(|(id, counts)| Some((OrcaId::parse(id)?, counts)))
    }

    /// Adds one stretch with `id`: how long something played, how many tracks began, at `now_ms`.
    /// `new_pod` counts the Pod once, on its first stretch.
    pub fn add(&mut self, id: OrcaId, listened_ms: u64, tracks: u32, new_pod: bool, now_ms: u64) {
        let counts = self.people.entry(id.hex()).or_default();
        if counts.first_ms == 0 {
            counts.first_ms = now_ms;
        }
        counts.last_ms = now_ms;
        counts.listened_ms = counts.listened_ms.saturating_add(listened_ms);
        counts.tracks = counts.tracks.saturating_add(tracks);
        if new_pod {
            counts.pods = counts.pods.saturating_add(1);
        }
    }

    /// Adds one stretch of a Pod to its running totals: `ms` of own time while something
    /// played, the same with each of `others`, and on the track that played.
    pub fn tally(
        &mut self,
        pod: &str,
        month: &str,
        now_ms: u64,
        ms: u64,
        others: &[OrcaId],
        track: Option<(&str, &str, &str)>,
    ) {
        *self.months.entry(month.to_owned()).or_default() += ms;
        if !self.pods.contains_key(pod) && self.pods.len() >= KEEP_PODS {
            // The oldest Pod that the service already took makes room; a Pod not yet sent stays.
            let oldest = self
                .pods
                .iter()
                .filter(|(_, tally)| !tally.unsent)
                .min_by_key(|(_, tally)| tally.last_ms)
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                self.pods.remove(&oldest);
            }
        }
        let tally = self.pods.entry(pod.to_owned()).or_insert_with(|| PodTally {
            first_ms: now_ms,
            month: month.to_owned(),
            ..PodTally::default()
        });
        tally.last_ms = now_ms;
        tally.ms = tally.ms.saturating_add(ms);
        tally.unsent = true;
        for id in others {
            let pair = tally.with.entry(id.hex()).or_default();
            pair.ms = pair.ms.saturating_add(ms);
            if let Some((key, title, artist)) = track
                && ms > 0
                && (pair.tracks.contains_key(key) || pair.tracks.len() < KEEP_TRACKS)
            {
                let played = pair.tracks.entry(key.to_owned()).or_insert_with(|| TrackTally {
                    title: title.to_owned(),
                    artist: artist.to_owned(),
                    ms: 0,
                });
                played.ms = played.ms.saturating_add(ms);
            }
        }
    }

    /// Notes a day two people were in a Pod together while something played, in their counts
    /// and in the Pod's running totals.
    pub fn day_with(&mut self, pod: &str, id: OrcaId, day: &str) {
        let counts = self.people.entry(id.hex()).or_default();
        if counts.days.insert(day.to_owned()) && counts.days.len() > KEEP_DAYS {
            let oldest = counts.days.iter().next().cloned();
            if let Some(oldest) = oldest {
                counts.days.remove(&oldest);
            }
        }
        if let Some(tally) = self.pods.get_mut(pod)
            && let Some(pair) = tally.with.get_mut(&id.hex())
            && pair.days.insert(day.to_owned())
        {
            tally.unsent = true;
        }
    }

    /// Notes a track both loved in a Pod.
    pub fn loved_with(&mut self, pod: &str, id: OrcaId, track: &str) {
        self.people.entry(id.hex()).or_default().loved.insert(track.to_owned());
        if let Some(tally) = self.pods.get_mut(pod)
            && let Some(pair) = tally.with.get_mut(&id.hex())
            && pair.loved.insert(track.to_owned())
        {
            tally.unsent = true;
        }
    }

    /// Own time in Pods in one month (YYYY-MM), on this computer.
    pub fn month_ms(&self, month: &str) -> u64 {
        self.months.get(month).copied().unwrap_or(0)
    }

    /// The Pods whose totals changed since the service last took them, newest last.
    pub fn unsent(&self) -> Vec<(String, PodTally)> {
        let mut pods: Vec<_> = self
            .pods
            .iter()
            .filter(|(_, t)| t.unsent)
            .map(|(k, t)| (k.clone(), t.clone()))
            .collect();
        pods.sort_by_key(|(_, tally)| tally.last_ms);
        pods
    }

    /// The service took these Pods as they were: they are sent unless they changed since.
    pub fn sent(&mut self, taken: &[(String, PodTally)]) {
        for (key, was) in taken {
            if let Some(tally) = self.pods.get_mut(key)
                && tally.last_ms == was.last_ms
                && tally.ms == was.ms
            {
                tally.unsent = false;
            }
        }
    }

    /// Marks every Pod to be sent again, as when the person turns shared stats on.
    pub fn send_all_again(&mut self) {
        for tally in self.pods.values_mut() {
            tally.unsent = true;
        }
        self.imported = false;
    }

    /// What to send once as the counts from before 2.1: per person, the totals less what the
    /// recent Pods hold, since those go one by one. Sending both would count them twice.
    pub fn import_rows(&self) -> Vec<ImportRow> {
        self.all()
            .filter_map(|(id, total)| {
                let hex = id.hex();
                let (mut ms, mut pods) = (total.listened_ms, u64::from(total.pods));
                for tally in self.pods.values() {
                    if let Some(pair) = tally.with.get(&hex) {
                        ms = ms.saturating_sub(pair.ms);
                        pods = pods.saturating_sub(1);
                    }
                }
                (ms > 0 && total.first_ms > 0).then_some(ImportRow {
                    id,
                    ms,
                    pods,
                    first_ms: total.first_ms,
                    last_ms: total.last_ms.max(total.first_ms),
                })
            })
            .collect()
    }

    /// The person this computer spent most Pod time with in a month, from the recent Pods.
    pub fn most_in(&self, month: &str) -> Option<(OrcaId, u64)> {
        let mut by: BTreeMap<String, u64> = BTreeMap::new();
        for tally in self.pods.values().filter(|t| t.month == month) {
            for (id, pair) in &tally.with {
                *by.entry(id.clone()).or_default() += pair.ms;
            }
        }
        by.into_iter()
            .filter(|(_, ms)| *ms > 0)
            .max_by_key(|(_, ms)| *ms)
            .and_then(|(id, ms)| Some((OrcaId::parse(&id)?, ms)))
    }

    pub fn imported(&self) -> bool {
        self.imported
    }

    pub fn set_imported(&mut self) {
        self.imported = true;
    }

    /// Forgets one person, or everyone.
    pub fn forget(&mut self, id: Option<OrcaId>) {
        match id {
            Some(id) => {
                let hex = id.hex();
                self.people.remove(&hex);
                for tally in self.pods.values_mut() {
                    tally.with.remove(&hex);
                }
            }
            None => {
                self.people.clear();
                self.months.clear();
                self.pods.clear();
                self.imported = false;
            }
        }
    }
}

/// One person's counts from before 2.1, sent once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    pub id: OrcaId,
    pub ms: u64,
    pub pods: u64,
    pub first_ms: u64,
    pub last_ms: u64,
}

/// The file the ledger lives in.
#[derive(Clone, Debug)]
pub struct LedgerFile {
    path: PathBuf,
}

impl LedgerFile {
    pub fn in_folder(folder: &Path) -> Self {
        Self { path: folder.join("together.json") }
    }

    /// The ledger as kept, or an empty one when there is none or it cannot be read.
    pub fn read(&self) -> Ledger {
        std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes through a temporary file, so a crash leaves the old ledger whole.
    pub fn write(&self, ledger: &Ledger) -> Result<(), FriendsError> {
        let bytes =
            serde_json::to_vec_pretty(ledger).map_err(|e| FriendsError::Store(e.to_string()))?;
        let temporary = self.path.with_extension("json.new");
        std::fs::write(&temporary, bytes).map_err(|e| FriendsError::Store(e.to_string()))?;
        std::fs::rename(&temporary, &self.path).map_err(|e| FriendsError::Store(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretches_add_up_and_a_pod_counts_once() {
        let id = OrcaId([1; 32]);
        let mut ledger = Ledger::default();
        ledger.add(id, 60_000, 1, true, 1000);
        ledger.add(id, 30_000, 0, false, 2000);
        let counts = ledger.get(id).expect("counted");
        assert_eq!((counts.listened_ms, counts.tracks, counts.pods), (90_000, 1, 1));
        assert_eq!((counts.first_ms, counts.last_ms), (1000, 2000));
        ledger.forget(Some(id));
        assert!(ledger.get(id).is_none());
    }

    #[test]
    fn a_pod_keeps_running_totals_and_is_sent_again_only_when_it_changed() {
        let (kai, ren) = (OrcaId([3; 32]), OrcaId([4; 32]));
        let mut ledger = Ledger::default();
        let song = track_key(None, "Song A", "Artist One");
        ledger.tally(
            "p1",
            "2026-12",
            1000,
            15_000,
            &[kai, ren],
            Some((&song, "Song A", "Artist One")),
        );
        ledger.tally("p1", "2026-12", 2000, 15_000, &[kai], Some((&song, "Song A", "Artist One")));
        let sent = ledger.unsent();
        assert_eq!(sent.len(), 1);
        let tally = &sent[0].1;
        assert_eq!((tally.ms, tally.first_ms, tally.last_ms), (30_000, 1000, 2000));
        assert_eq!(tally.with[&kai.hex()].ms, 30_000);
        assert_eq!(tally.with[&ren.hex()].tracks[&song].ms, 15_000);
        assert_eq!(ledger.month_ms("2026-12"), 30_000);
        ledger.sent(&sent);
        assert!(ledger.unsent().is_empty());
        // A change after the report was taken but before the answer keeps the Pod unsent.
        let taken = vec![sent[0].clone()];
        ledger.tally("p1", "2026-12", 3000, 15_000, &[kai], None);
        ledger.sent(&taken);
        assert_eq!(ledger.unsent().len(), 1);
    }

    #[test]
    fn the_import_leaves_out_what_the_recent_pods_send() {
        let kai = OrcaId([5; 32]);
        let mut ledger = Ledger::default();
        ledger.add(kai, 100_000, 0, true, 1000);
        ledger.add(kai, 50_000, 0, true, 2000);
        ledger.tally("p2", "2026-12", 2000, 50_000, &[kai], None);
        let rows = ledger.import_rows();
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].ms, rows[0].pods), (100_000, 1));
        assert_eq!(ledger.most_in("2026-12"), Some((kai, 50_000)));
        assert_eq!(ledger.most_in("2026-11"), None);
    }

    #[test]
    fn a_streak_is_days_in_a_row_ending_today_or_yesterday() {
        let days = ["2026-12-01", "2026-12-02", "2026-12-03", "2026-12-10", "2026-12-11"];
        assert_eq!(streaks(days.into_iter(), "2026-12-12"), (2, 3));
        assert_eq!(streaks(days.into_iter(), "2026-12-11"), (2, 3));
        assert_eq!(streaks(days.into_iter(), "2026-12-13"), (0, 3));
        // Across a month and a year.
        let turn = ["2026-12-31", "2027-01-01", "2027-02-28", "2027-03-01"];
        assert_eq!(streaks(turn.into_iter(), "2027-03-01"), (2, 2));
        assert_eq!(streaks(std::iter::empty(), "2027-03-01"), (0, 0));
    }

    #[test]
    fn loves_and_days_go_into_the_count_and_the_pod() {
        let kai = OrcaId([6; 32]);
        let mut ledger = Ledger::default();
        ledger.tally("p3", "2026-12", 1000, 15_000, &[kai], None);
        ledger.sent(&ledger.unsent());
        ledger.loved_with("p3", kai, "isrc:X");
        ledger.day_with("p3", kai, "2026-12-15");
        let unsent = ledger.unsent();
        assert_eq!(unsent.len(), 1, "a new love or day sends the Pod again");
        let pair = &unsent[0].1.with[&kai.hex()];
        assert!(pair.loved.contains("isrc:X") && pair.days.contains("2026-12-15"));
        let counts = ledger.get(kai).expect("counted");
        assert_eq!((counts.loved_count(), counts.streaks("2026-12-15")), (1, (1, 1)));
    }

    #[test]
    fn a_track_is_keyed_by_isrc_or_by_its_words() {
        assert_eq!(track_key(Some(" usabc1234567 "), "x", "y"), "isrc:USABC1234567");
        assert_eq!(track_key(None, " Song ", "ARTIST"), "t:song|artist");
        assert_eq!(pod_key("abc").len(), 64);
    }

    #[test]
    fn the_file_round_trips_and_a_bad_file_reads_as_empty() {
        let folder = std::env::temp_dir().join(format!("orca-ledger-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let file = LedgerFile::in_folder(&folder);
        let mut ledger = Ledger::default();
        ledger.add(OrcaId([2; 32]), 5, 1, true, 9);
        file.write(&ledger).expect("write");
        assert_eq!(file.read(), ledger);
        std::fs::write(folder.join("together.json"), b"not json").expect("spoil");
        assert_eq!(file.read(), Ledger::default());
        let _ = std::fs::remove_dir_all(folder);
    }
}

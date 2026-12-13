// <wtl> project: orca | file: crates/friends/src/together.rs | author: watchthelight </wtl>
//! Time together, counted on this computer and kept in a file in Orca's data folder. Nothing of
//! it goes to the report service.

use std::collections::BTreeMap;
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
}

/// The counts of every person this computer shared a Pod with, by Orca id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    people: BTreeMap<String, Together>,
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

    /// Forgets one person, or everyone.
    pub fn forget(&mut self, id: Option<OrcaId>) {
        match id {
            Some(id) => {
                self.people.remove(&id.hex());
            }
            None => self.people.clear(),
        }
    }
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

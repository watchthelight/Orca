// <wtl> project: orca | file: crates/app/src/spotify_queue.rs | author: watchthelight </wtl>
//! The Pod owns this task. Only a committed addition can consume a Spotify entry.

use std::{collections::HashSet, sync::Arc, time::Duration};

use orca_catalog::Catalog;
use orca_engine::{Pod, PodView, QueueView, Role, Stage};
use orca_players::attach::spotify_queue::{self, Entry};
use orca_protocol::{ItemId, ParticipantId, ProviderKind, Validate};
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

trait ManualQueue {
    async fn read(&self) -> Option<Vec<Entry>>;
    async fn remove(&self, entry: &Entry) -> bool;
}

struct Spotify;

impl ManualQueue for Spotify {
    async fn read(&self) -> Option<Vec<Entry>> {
        spotify_queue::read().await.ok()
    }

    async fn remove(&self, entry: &Entry) -> bool {
        entry.remove().await.is_ok()
    }
}

pub(crate) async fn run(pod: Pod, catalog: Arc<dyn Catalog>, enabled: watch::Receiver<bool>) {
    capture(&pod, catalog.as_ref(), enabled, &Spotify).await;
}

async fn capture(
    pod: &Pod,
    catalog: &dyn Catalog,
    mut enabled: watch::Receiver<bool>,
    source: &impl ManualQueue,
) {
    let mut view = pod.view();
    let mut seen = Seen::default();
    loop {
        if enabled.wait_for(|on| *on).await.is_err() {
            return;
        }
        match view.wait_for(|v| allowed(v) || v.state.over.is_some()).await {
            Ok(current) if allowed(&current) => {}
            _ => return,
        }

        // A guest can lose permission and regain it between two Spotify reads.
        // Stop even a pending lookup, then skip the first snapshot but keep old IDs.
        seen.ready = false;
        tokio::select! {
            biased;
            result = enabled.changed() => if result.is_err() { return; },
            result = view.wait_for(|v| !allowed(v)) => if result.is_err() { return; },
            () = follow(pod, catalog, source, &mut seen) => return,
        }
    }
}

fn allowed(view: &PodView) -> bool {
    let state = &view.state;
    state.stage == Stage::Open
        && state.over.is_none()
        && (state.role == Role::Host || state.permissions.queue)
}

// Use the first snapshot after joining, reconnecting or enabling as a baseline.
// A processed uid stays seen even if a later read briefly loses the entry.
#[derive(Default)]
struct Seen {
    ready: bool,
    ids: HashSet<String>,
}

impl Seen {
    fn added(&mut self, ids: &[&str]) -> Vec<usize> {
        let mut fresh = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            if self.ids.insert((*id).to_owned()) && self.ready {
                fresh.push(index);
            }
        }
        self.ready = true;
        fresh
    }
}

async fn follow(pod: &Pod, catalog: &dyn Catalog, source: &impl ManualQueue, seen: &mut Seen) {
    let view = pod.view();
    loop {
        if let Some(entries) = source.read().await {
            let ids: Vec<_> = entries.iter().map(Entry::uid).collect();
            for index in seen.added(&ids) {
                if !allowed(&view.borrow()) {
                    break;
                }
                if !matches!(
                    timeout(
                        Duration::from_secs(20),
                        transfer(pod, catalog, source, &entries[index])
                    )
                    .await,
                    Ok(true)
                ) {
                    log::warn!("Spotify queue transfer could not be confirmed");
                }
            }
        } else {
            seen.ready = false;
        }
        sleep(Duration::from_secs(2)).await;
    }
}

async fn transfer(
    pod: &Pod,
    catalog: &dyn Catalog,
    source: &impl ManualQueue,
    entry: &Entry,
) -> bool {
    let Ok(Some(mut found)) = catalog.by_id(entry.id()).await else { return false };
    if found.id_in(ProviderKind::Spotify) != Some(entry.id()) {
        return false;
    }
    found.track.artwork = found.artwork;
    let mut view = pod.view();
    if found.track.validate().is_err()
        || !source.read().await.is_some_and(|queue| queue.contains(entry))
        || !allowed(&view.borrow())
    {
        return false;
    }
    let Ok(id) = pod.append(found.track).await else { return false };
    loop {
        {
            let current = view.borrow_and_update();
            if !allowed(&current) {
                return false;
            }
            if confirmed(&current.state.queue, current.state.you, id, entry.id()) {
                break;
            }
        }
        if view.changed().await.is_err() {
            return false;
        }
    }
    source.remove(entry).await
}

fn confirmed(queue: &QueueView, you: ParticipantId, id: ItemId, song: &str) -> bool {
    queue.unanswered == 0
        && queue.current.iter().chain(&queue.upcoming).any(|item| {
            item.id == id
                && item.added_by == you
                && item
                    .track
                    .refs
                    .iter()
                    .any(|r| r.provider == ProviderKind::Spotify && r.id == song)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_committed_copy_by_this_listener_confirms_a_transfer() {
        use orca_engine::{ItemView, Lookup, Mine};
        use orca_protocol::{Availability, PerPeer};
        let song = "A".repeat(22);
        let catalog = orca_catalog::SimCatalog::builder(ProviderKind::Spotify)
            .entry(&song, "Blue hour", &["Stillwater"], 222_000, None)
            .build();
        let track = catalog.by_id(&song).await.expect("catalog").expect("track").track;
        let you = ParticipantId::GUEST;
        let id = ItemId::random();
        let mut item = ItemView {
            id: ItemId::random(),
            added_by: you,
            track,
            availability: PerPeer::both(Availability::CERTAIN),
            mine: Mine {
                lookup: Lookup::Ready,
                by_hand: false,
                other: None,
                artwork: None,
                id: None,
            },
            note: None,
            reactions: vec![],
        };
        let mut queue = QueueView { current: Some(item.clone()), ..QueueView::default() };
        assert!(!confirmed(&queue, you, id, &song));
        item.id = id;
        queue.upcoming.push(item);
        queue.unanswered = 1;
        assert!(!confirmed(&queue, you, id, &song));
        queue.unanswered = 0;
        assert!(!confirmed(&queue, ParticipantId::HOST, id, &song));
        assert!(!confirmed(&queue, you, id, &"B".repeat(22)));
        assert!(confirmed(&queue, you, id, &song));
        queue.current = queue.upcoming.pop();
        assert!(confirmed(&queue, you, id, &song));
        queue.history.extend(queue.current.take());
        assert!(!confirmed(&queue, you, id, &song));
    }

    #[test]
    fn only_new_manual_entries_in_order_once_per_pod() {
        let mut seen = Seen::default();
        assert!(seen.added(&["old"]).is_empty());
        assert_eq!(seen.added(&["first", "old", "second"]), [0, 2]);
        assert!(seen.added(&[]).is_empty());
        assert!(seen.added(&["second", "first", "old"]).is_empty());
    }
}

#[cfg(test)]
mod capture_tests;

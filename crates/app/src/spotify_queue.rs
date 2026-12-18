// <wtl> project: orca | file: crates/app/src/spotify_queue.rs | author: watchthelight </wtl>
//! The Pod owns this task. Only a committed addition can consume a Spotify entry.

use std::{collections::HashSet, sync::Arc, time::Duration};

use orca_catalog::Catalog;
use orca_engine::{Pod, PodView, Role, Stage};
use orca_players::attach::spotify_queue::{self, Entry};
use orca_protocol::{ProviderKind, Validate};
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

pub(crate) async fn run(pod: Pod, catalog: Arc<dyn Catalog>, mut enabled: watch::Receiver<bool>) {
    loop {
        if enabled.wait_for(|on| *on).await.is_err() {
            return;
        }
        tokio::select! {
            biased;
            result = enabled.changed() => if result.is_err() { return; },
            () = follow(&pod, catalog.as_ref()) => return,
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

async fn follow(pod: &Pod, catalog: &dyn Catalog) {
    let view = pod.view();
    let mut seen = Seen::default();
    loop {
        if view.borrow().state.over.is_some() {
            return;
        }
        if !allowed(&view.borrow()) {
            seen = Seen::default();
        } else if let Ok(entries) = spotify_queue::read().await {
            let ids: Vec<_> = entries.iter().map(Entry::uid).collect();
            for index in seen.added(&ids) {
                if !allowed(&view.borrow()) {
                    break;
                }
                if !matches!(
                    timeout(Duration::from_secs(20), transfer(pod, catalog, &entries[index])).await,
                    Ok(true)
                ) {
                    log::warn!("Spotify queue transfer could not be confirmed");
                }
            }
        } else {
            seen = Seen::default();
        }
        sleep(Duration::from_secs(2)).await;
    }
}

async fn transfer(pod: &Pod, catalog: &dyn Catalog, entry: &Entry) -> bool {
    let Ok(Some(mut found)) = catalog.by_id(entry.id()).await else { return false };
    if found.id_in(ProviderKind::Spotify) != Some(entry.id()) {
        return false;
    }
    found.track.artwork = found.artwork;
    let mut view = pod.view();
    if found.track.validate().is_err()
        || !spotify_queue::read().await.is_ok_and(|queue| queue.contains(entry))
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
            let queue = &current.state.queue;
            if queue.unanswered == 0
                && queue.current.iter().chain(&queue.upcoming).any(|item| {
                    item.id == id
                        && item.added_by == current.state.you
                        && item
                            .track
                            .refs
                            .iter()
                            .any(|r| r.provider == ProviderKind::Spotify && r.id == entry.id())
                })
            {
                break;
            }
        }
        if view.changed().await.is_err() {
            return false;
        }
    }
    entry.remove().await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_manual_entries_in_order_once_per_pod() {
        let mut seen = Seen::default();
        assert!(seen.added(&["old"]).is_empty());
        assert_eq!(seen.added(&["first", "old", "second"]), [0, 2]);
        assert!(seen.added(&[]).is_empty());
        assert!(seen.added(&["second", "first", "old"]).is_empty());
    }
}

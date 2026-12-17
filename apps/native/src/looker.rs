// <wtl> project: orca | file: apps/native/src/looker.rs | author: watchthelight </wtl>
//! Looking for the players, off the window's thread.
//!
//! The page looks for the players every 2.5 seconds while the window can be seen. Here the
//! timer runs on the runtime, not on the window's loop: the window is woken only when what the
//! look found is not what it already holds, so a window with nothing changing draws nothing
//! and the loop sleeps until something happens.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use orca_app::App;
use tokio::sync::Notify;

use crate::inbox::{Inbox, Msg};

/// The timer that looks for the players while the window can be seen.
#[derive(Clone, Debug)]
pub struct Looker {
    seen: Arc<AtomicBool>,
    now: Arc<Notify>,
}

impl Default for Looker {
    fn default() -> Self {
        Self { seen: Arc::new(AtomicBool::new(true)), now: Arc::new(Notify::new()) }
    }
}

impl Looker {
    /// Starts looking every `every`, and once at once. The inbox hears of a look only when it
    /// found something other than the look before.
    pub fn start(&self, core: &App, inbox: Arc<Inbox>, every: Duration) {
        let (seen, now) = (Arc::clone(&self.seen), Arc::clone(&self.now));
        let core = core.clone();
        let looking = core.clone();
        looking.spawn(async move {
            let mut last: Option<Result<Vec<orca_app::players::PlayerStatus>, String>> = None;
            loop {
                if seen.load(Ordering::Relaxed) {
                    let found = core.player_status().await;
                    if last.as_ref() != Some(&found) {
                        last = Some(found.clone());
                        inbox.post(Msg::Statuses(found));
                    }
                }
                // Until the time is up or somebody wants a look now.
                let _ = tokio::time::timeout(every, now.notified()).await;
            }
        });
    }

    /// Whether the window can be seen: a window that cannot is not looked from.
    pub fn show(&self, seen: bool) {
        let was = self.seen.swap(seen, Ordering::Relaxed);
        if seen && !was {
            self.now.notify_one();
        }
    }
}

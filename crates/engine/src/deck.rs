// <wtl> project: orca | file: crates/engine/src/deck.rs | author: watchthelight </wtl>
//! The player as the engine drives it: one command at a time, and a report of what it shows.
//!
//! Two tasks. The runner takes one command, waits for the player, and reports how it went. When
//! the session gives a command up, the runner drops it and takes the next. The watcher forwards
//! every publication of the player.
//!
//! A load that is dropped half way leaves the player in an unknown state: the adapter lifts its
//! mute when the load is dropped, and the track may already be running. The runner therefore
//! pauses the player after a dropped load, and does the same when the engine ends while a load
//! runs.

use std::{collections::VecDeque, sync::Arc, time::Duration};

use orca_players::{CommandError, LoadRequest, Observation, ObservedTrack, Player};
use orca_session::{Answer, Observed, TrackMark};
use tokio::{sync::mpsc, task::JoinHandle, time::timeout};

use crate::{clock::Clock, event::Local, event::Sink};

/// How long the pause may take that cleans up after a load nobody waits for any more.
const CLEANUP: Duration = Duration::from_secs(2);
/// How long the engine waits for the runner when it ends.
const SHUTDOWN: Duration = Duration::from_secs(3);

/// Something to do with the player.
#[derive(Clone, Debug)]
pub(crate) enum Work {
    Load(LoadRequest),
    Play,
    Pause,
    Seek(u32),
}

#[derive(Debug)]
enum Job {
    Do { id: u64, work: Work },
    Abandon { id: u64 },
}

/// The engine's handle on the two tasks.
#[derive(Debug)]
pub(crate) struct Deck {
    jobs: mpsc::UnboundedSender<Job>,
    runner: JoinHandle<()>,
    watcher: JoinHandle<()>,
}

impl Deck {
    /// Starts the tasks. What they find goes to `sink`.
    pub(crate) fn start(player: Arc<dyn Player>, clock: Clock, sink: Sink) -> Self {
        let (jobs, rx) = mpsc::unbounded_channel();
        let runner = tokio::spawn(run(Arc::clone(&player), rx, Arc::clone(&sink)));
        let watcher = tokio::spawn(watch(player, clock, sink));
        Self { jobs, runner, watcher }
    }

    /// Gives the player a command. The answer comes as [`Local::Done`] with the same id.
    pub(crate) fn give(&self, id: u64, work: Work) {
        let _ = self.jobs.send(Job::Do { id, work });
    }

    /// Stops waiting for a command.
    pub(crate) fn abandon(&self, id: u64) {
        let _ = self.jobs.send(Job::Abandon { id });
    }

    /// Ends both tasks. A load that is under way is dropped and the player paused.
    pub(crate) async fn shutdown(self) {
        self.watcher.abort();
        drop(self.jobs);
        let _ = timeout(SHUTDOWN, self.runner).await;
    }
}

/// Which track a report shows: FNV-1a over title and artists as the player gives them, and the
/// length next to it.
pub(crate) fn mark(track: &ObservedTrack) -> TrackMark {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(PRIME);
        }
        // A separator, so that ("ab", "c") and ("a", "bc") differ.
        hash ^= 0xff;
        hash = hash.wrapping_mul(PRIME);
    };
    feed(track.title.as_bytes());
    for artist in &track.artists {
        feed(artist.as_bytes());
    }
    TrackMark { name: hash, length_ms: track.duration_ms }
}

/// What the session is told about a publication of the player.
pub(crate) fn observed(observation: &Observation, clock: &Clock) -> Observed {
    Observed {
        state: observation.state,
        track: observation.track.as_ref().map(mark),
        position: observation.position.map(|position| (position.ms, clock.at(position.at))),
    }
}

async fn watch(player: Arc<dyn Player>, clock: Clock, sink: Sink) {
    let mut publications = player.watch();
    loop {
        let observation = publications.borrow_and_update().clone();
        let seen = observed(&observation, &clock);
        let advert = player.advert();
        sink(Local::Saw { observation, seen, advert });
        if publications.changed().await.is_err() {
            return;
        }
    }
}

async fn run(player: Arc<dyn Player>, mut jobs: mpsc::UnboundedReceiver<Job>, sink: Sink) {
    let mut backlog: VecDeque<(u64, Work)> = VecDeque::new();
    let mut open = true;
    loop {
        let (id, work) = match backlog.pop_front() {
            Some(next) => next,
            None => match jobs.recv().await {
                Some(Job::Do { id, work }) => (id, work),
                Some(Job::Abandon { .. }) => continue,
                None => return,
            },
        };
        let load = matches!(work, Work::Load(_));
        let answer = {
            let command = perform(player.as_ref(), work);
            tokio::pin!(command);
            loop {
                tokio::select! {
                    answer = &mut command => break Some(answer),
                    job = jobs.recv() => match job {
                        Some(Job::Abandon { id: gone }) if gone == id => break None,
                        Some(Job::Abandon { id: gone }) => backlog.retain(|(id, _)| *id != gone),
                        Some(Job::Do { id, work }) => backlog.push_back((id, work)),
                        None => {
                            open = false;
                            break None;
                        }
                    },
                }
            }
        };
        match answer {
            Some(answer) => sink(Local::Done { id, answer }),
            // Dropped. Nobody waits for the answer.
            None if load => {
                let _ = timeout(CLEANUP, player.pause()).await;
            }
            None => {}
        }
        if !open {
            // The engine is gone. What was still waiting is not started.
            return;
        }
    }
}

async fn perform(player: &dyn Player, work: Work) -> Answer {
    let done = |result: Result<(), _>| if result.is_ok() { Answer::Ok } else { Answer::Failed };
    match work {
        Work::Load(request) => match player.load(&request).await {
            Ok(loaded) => Answer::Loaded {
                took_ms: u32::try_from(loaded.took.as_millis()).unwrap_or(u32::MAX),
                position_ms: loaded.position_ms,
                duration_ms: loaded.track.duration_ms,
                preview: loaded.preview,
                track: mark(&loaded.track),
            },
            Err(error) => Answer::LoadFailed(error.into()),
        },
        Work::Play => done(player.play().await),
        Work::Pause => done(player.pause().await),
        Work::Seek(position_ms) => match player.seek(position_ms).await {
            // The player took the seek and did not show where it went.
            Err(CommandError::Timeout) => Answer::Unsure,
            other => done(other),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artists: &[&str], duration_ms: u32) -> ObservedTrack {
        ObservedTrack {
            title: title.into(),
            artists: artists.iter().map(|a| (*a).to_owned()).collect(),
            album: None,
            duration_ms,
        }
    }

    #[test]
    fn a_track_keeps_its_mark_when_only_its_length_or_album_moves() {
        let a = mark(&track("Blue hour", &["Stillwater"], 222_000));
        let same = |title: &str, artists: &[&str], ms| a.same(mark(&track(title, artists, ms)));
        let mut with_album = track("Blue hour", &["Stillwater"], 222_000);
        with_album.album = Some("Northern Lights".into());
        assert!(a.same(mark(&with_album)));
        // Spotify gives one millisecond more once a loaded track plays.
        assert!(same("Blue hour", &["Stillwater"], 222_001));
        // TIDAL's file against what its page said before a new media session dropped that.
        assert!(same("Blue hour", &["Stillwater"], 220_400));
        assert!(same("Blue hour", &["Stillwater"], 0), "a length that is not known yet");
        assert!(!same("Blue hour", &["Stillwater"], 224_001), "another cut of the song");
        assert!(!same("Blue hours", &["Stillwater"], 222_000));
        assert!(!same("Blue hour", &["Still", "water"], 222_000));
        assert_ne!(
            mark(&track("ab", &["c"], 1)),
            mark(&track("a", &["bc"], 1)),
            "the separator keeps fields apart"
        );
    }
}

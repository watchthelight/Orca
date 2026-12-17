// <wtl> project: orca | file: apps/native/src/heart.rs | author: watchthelight </wtl>
//! The heart beside the artists on the stage (pod/Like.svelte): liking the track that plays puts
//! it in the listener's own liked songs on their own service, on their press only. Where that
//! cannot work the heart stays, and its tooltip says why. The calls run on the runtime and
//! answer through the inbox; what the window keeps is here, and what it draws is
//! `orca_interface::screens::pod::stage::Heart`.

use std::time::Instant;

use orca_app::library::LibraryFailure;
use orca_app::players::Player;
use orca_interface::pod::PodView;
use orca_interface::screens::pod::stage::Heart;
use orca_interface::screens::pod::words::like as words;

use crate::inbox::Msg;
use crate::shell::{Shell, display_name, player_named};

/// What one success is felt for in all: in, held and out (`Effect::chip`).
const FELT_MS: f32 = (220 + 900 + 150) as f32;

/// What came back for the heart.
#[derive(Debug)]
pub enum Answered {
    /// What the service says of the track: why the heart cannot be used, or whether it is liked.
    Read { turn: u64, blocked: Option<String>, liked: bool },
    /// A like or an unlike went through, or did not.
    Done { turn: u64, want: bool, result: Result<(), String> },
}

/// How the heart stands.
#[derive(Debug, Default)]
pub struct HeartState {
    /// The track the heart is of: its service and its id there.
    target: Option<(Player, String)>,
    /// Counts the tracks the heart has been of, so that an old answer is dropped.
    turn: u64,
    liked: bool,
    blocked: Option<String>,
    busy: bool,
    notice: Option<String>,
    felt: Option<(String, Instant)>,
}

/// The heart's words for a failure (strings/like.ts, `failure`).
pub fn failure(failure: &LibraryFailure, service: &str) -> String {
    match failure {
        LibraryFailure::NotSignedIn => words::not_signed_in(service),
        LibraryFailure::PlayerClosed => words::player_closed(service),
        LibraryFailure::SignInAgain => words::sign_in_again(service),
        LibraryFailure::Refused => words::refused(service),
        LibraryFailure::Missing => words::missing(service),
        LibraryFailure::Failed { detail } => words::failed(detail),
    }
}

/// The service and the id of the track that plays, where the heart is for it: Spotify or TIDAL,
/// and a track found there.
fn target_of(view: &PodView) -> Option<(Player, String)> {
    let player = player_named(&view.player.provider)
        .filter(|player| matches!(player, Player::Spotify | Player::Tidal))?;
    let id = view.queue.current.as_ref()?.mine.id.clone()?;
    Some((player, id))
}

impl Shell {
    /// Looks at the track that plays: a new one gets a heart read anew, and a track that is
    /// gone takes the heart away.
    pub fn follow_heart(&mut self, view: &PodView) {
        let target = target_of(view);
        if self.heart.target == target {
            return;
        }
        let turn = self.heart.turn + 1;
        self.heart = HeartState { turn, target: target.clone(), ..HeartState::default() };
        let Some((player, id)) = target else { return };
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let state = core.library_state(player).await;
                let service = display_name(player);
                let answer = if !state.signed_in {
                    let said = if state.through_player {
                        words::player_closed(service)
                    } else {
                        words::not_signed_in(service)
                    };
                    (Some(said), false)
                } else if state.sign_in_again {
                    (Some(words::sign_in_again(service)), false)
                } else {
                    match core.library_liked(player, vec![id]).await {
                        Ok(flags) => (None, flags.first().copied() == Some(true)),
                        Err(error) => (Some(failure(&error, service)), false),
                    }
                };
                inbox.post(Msg::Heart(Answered::Read { turn, blocked: answer.0, liked: answer.1 }));
            })
        });
    }

    /// The heart was pressed: likes the track, or takes the like back.
    pub fn toggle_heart(&mut self) {
        let heart = &mut self.heart;
        let Some((player, id)) = heart.target.clone() else { return };
        if heart.blocked.is_some() || heart.busy {
            return;
        }
        heart.busy = true;
        heart.notice = None;
        let (turn, want) = (heart.turn, !heart.liked);
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = core
                    .library_like(player, id, want)
                    .await
                    .map_err(|error| failure(&error, display_name(player)));
                inbox.post(Msg::Heart(Answered::Done { turn, want, result }));
            })
        });
    }

    /// Takes an answer in.
    pub fn take_heart(&mut self, answered: Answered) {
        let heart = &mut self.heart;
        match answered {
            Answered::Read { turn, blocked, liked } if turn == heart.turn => {
                heart.blocked = blocked;
                heart.liked = liked;
            }
            Answered::Done { turn, want, result } => {
                heart.busy = false;
                if turn != heart.turn {
                    return;
                }
                match result {
                    Ok(()) => {
                        heart.liked = want;
                        let said = if want { words::LIKED } else { words::UNLIKED };
                        heart.felt = Some((said.to_owned(), Instant::now()));
                    }
                    Err(said) => heart.notice = Some(said),
                }
            }
            Answered::Read { .. } => {}
        }
    }

    /// What the stage draws of the heart, or none where there is no heart.
    pub fn heart_view(&self, now: Instant) -> Option<Heart> {
        let heart = &self.heart;
        heart.target.as_ref()?;
        Some(Heart {
            liked: heart.liked,
            blocked: heart.blocked.clone(),
            busy: heart.busy,
            notice: heart.notice.clone(),
            felt: heart.felt.as_ref().map(|(said, since)| {
                (said.clone(), now.saturating_duration_since(*since).as_millis() as f32)
            }),
        })
    }

    /// When the window next has to be drawn for the heart's own motion: while a success is felt.
    pub fn heart_wake(&self, now: Instant) -> Option<Instant> {
        let (_, since) = self.heart.felt.as_ref()?;
        (now.saturating_duration_since(*since).as_millis() as f32 <= FELT_MS)
            .then(|| now + std::time::Duration::from_millis(8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heart_has_words_for_every_failure() {
        assert_eq!(
            failure(&LibraryFailure::PlayerClosed, "Spotify"),
            "Open Spotify from Orca to like tracks."
        );
        assert_eq!(failure(&LibraryFailure::Refused, "TIDAL"), "TIDAL refused the change.");
        assert_eq!(
            failure(&LibraryFailure::Failed { detail: "timeout".into() }, "Spotify"),
            "The change didn't go through (timeout)."
        );
    }

    #[test]
    fn the_heart_is_for_a_track_on_spotify_or_tidal_with_an_id() {
        let mut view = PodView::default();
        assert!(target_of(&view).is_none());
        view.player.provider = "spotify".into();
        assert!(target_of(&view).is_none());
        let mut item = orca_interface::pod::Item::default();
        item.mine.id = Some("t1".into());
        view.queue.current = Some(item);
        assert_eq!(target_of(&view), Some((Player::Spotify, "t1".into())));
        view.player.provider = "qobuz".into();
        assert!(target_of(&view).is_none());
    }
}

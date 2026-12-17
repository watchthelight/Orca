// <wtl> project: orca | file: apps/native/src/stagefx.rs | author: watchthelight </wtl>
//! What the stage does over time besides the music: the note of a track that starts, shown to
//! everyone for six seconds (pod/Dedication.svelte), and the names that give way to the next
//! track's as one crossing (pod/Stage.svelte, `transition:body`). What is drawn is built by
//! `orca_interface::screens::pod::stage`, so that the laboratory draws the same.

use std::time::{Duration, Instant};

use orca_interface::motion::curve;
use orca_interface::pod::PodView;
use orca_interface::screens::pod::stage::{Crossing, Dedication, Heart, Who};

use crate::shell::Shell;

/// How long a note is shown (`SHOW_MS` of Dedication.svelte).
const SHOW: Duration = Duration::from_millis(6000);
/// The softening of the card: in after the lag of a screen over `SCREEN`, out over `SCREEN_OUT`.
const LAG_MS: f32 = 50.0;
const IN_MS: f32 = 200.0;
const OUT_MS: f32 = 140.0;
/// How long the names take to cross (`DURATION.state`).
const CROSS_MS: f32 = 150.0;
/// A pause between two frames of the stage after which it is taken as mounted anew.
const GAP: Duration = Duration::from_millis(250);

#[derive(Clone, Debug)]
struct Note {
    from: String,
    note: String,
    since: Instant,
}

/// What the stage keeps of the note and of the names.
#[derive(Debug, Default)]
pub struct StageFx {
    /// When the stage was last built: a gap says it was shown anew.
    last: Option<Instant>,
    /// The id of the track the note was looked at for.
    seen: Option<Option<String>>,
    shown: Option<Note>,
    /// A note that has gone, still softening out until `OUT_MS` has passed.
    left: Option<(Note, Instant)>,
    /// The names as they were drawn last, and what they were called.
    who: Option<(String, Who)>,
    cross: Option<(Who, Instant)>,
}

impl Shell {
    /// Looks at the track that plays: a note that starts is shown, the names that change cross.
    /// `reduced` is less motion asked for: nothing crosses and nothing softens.
    pub fn follow_stage(
        &mut self,
        view: &PodView,
        heart: Option<&Heart>,
        now: Instant,
        reduced: bool,
    ) -> (Vec<Dedication>, Option<Crossing>) {
        self.stagefx.follow(view, heart, now, reduced)
    }

    /// When the window next has to be drawn for the stage's own motion.
    pub fn stage_wake(&self, now: Instant) -> Option<Instant> {
        self.stagefx.wake(now)
    }
}

impl StageFx {
    fn follow(
        &mut self,
        view: &PodView,
        heart: Option<&Heart>,
        now: Instant,
        reduced: bool,
    ) -> (Vec<Dedication>, Option<Crossing>) {
        let fx = self;
        if fx.last.is_none_or(|at| now.saturating_duration_since(at) > GAP) {
            *fx = StageFx::default();
        }
        fx.last = Some(now);

        // The note.
        let item = view.queue.current.as_ref();
        let id = item.map(|item| item.id.clone());
        if fx.seen.as_ref() != Some(&id) {
            fx.seen = Some(id.clone());
            if let Some(gone) = fx.shown.take() {
                fx.left = Some((gone, now));
            }
            let note = item.and_then(|item| item.note.clone()).filter(|note| !note.is_empty());
            if let (Some(item), Some(note)) = (item, note) {
                let name = view
                    .host
                    .iter()
                    .chain(view.guests.iter())
                    .find(|person| person.id == item.added_by)
                    .map_or("", |person| person.name.as_str());
                let from = if name.is_empty() { "Note".to_owned() } else { format!("From {name}") };
                fx.shown = Some(Note { from, note, since: now });
            }
        }
        if fx.shown.as_ref().is_some_and(|note| now.saturating_duration_since(note.since) >= SHOW)
            && let Some(gone) = fx.shown.take()
        {
            fx.left = Some((gone, now));
        }
        let ms = |since: Instant| now.saturating_duration_since(since).as_millis() as f32;
        // The note that has gone softens out for 140 ms, above the one that has come.
        let mut dedication = Vec::new();
        if let Some((note, since)) = &fx.left {
            if reduced || ms(*since) >= OUT_MS {
                fx.left = None;
            } else {
                let t = 1.0 - curve::exit(ms(*since) / OUT_MS);
                dedication.push(Dedication { from: note.from.clone(), note: note.note.clone(), t });
            }
        }
        if let Some(note) = &fx.shown {
            let t = if reduced {
                1.0
            } else {
                curve::enter(((ms(note.since) - LAG_MS) / IN_MS).clamp(0.0, 1.0))
            };
            dedication.push(Dedication { from: note.from.clone(), note: note.note.clone(), t });
        }

        // The names.
        let who = Who::of(view, heart);
        let key = who.key();
        if let Some((was_key, was)) = fx.who.take()
            && was_key != key
            && !reduced
        {
            fx.cross = Some((was, now));
        }
        fx.who = Some((key, who));
        let crossing = match &fx.cross {
            Some((old, since)) if ms(*since) < CROSS_MS => {
                Some(Crossing { old: old.clone(), progress: ms(*since) / CROSS_MS })
            }
            _ => {
                fx.cross = None;
                None
            }
        };
        (dedication, crossing)
    }

    fn wake(&self, now: Instant) -> Option<Instant> {
        let fx = self;
        let mut at: Option<Instant> = None;
        let mut soonest = |when: Instant| at = Some(at.map_or(when, |was| was.min(when)));
        let soon = now + Duration::from_millis(8);
        if let Some(note) = &fx.shown {
            soonest(note.since + SHOW);
            if now.saturating_duration_since(note.since).as_millis() as f32 <= LAG_MS + IN_MS {
                soonest(soon);
            }
        }
        if fx.left.is_some() || fx.cross.is_some() {
            soonest(soon);
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_with(title: &str, id: &str, note: Option<&str>) -> PodView {
        let mut view = PodView::default();
        let mut item = orca_interface::pod::Item {
            id: id.into(),
            note: note.map(str::to_owned),
            ..Default::default()
        };
        item.track.title = title.into();
        view.queue.current = Some(item);
        view
    }

    #[tokio::test]
    async fn a_note_is_shown_for_six_seconds_and_dropped_at_the_next_track() {
        let mut fx = StageFx::default();
        let t0 = Instant::now();
        let (card, _) = fx.follow(&view_with("A", "1", Some("Hi")), None, t0, false);
        assert_eq!(card.first().expect("shown").note, "Hi");
        let step = Duration::from_millis(100);
        let (card, _) = fx.follow(&view_with("A", "1", Some("Hi")), None, t0 + step * 30, false);
        assert!(!card.is_empty(), "still at three seconds");
        let (card, _) = fx.follow(&view_with("A", "1", Some("Hi")), None, t0 + step * 59, false);
        assert!(!card.is_empty(), "and just before six");
        let (card, _) = fx.follow(&view_with("A", "1", Some("Hi")), None, t0 + step * 61, false);
        assert!(card.iter().all(|card| card.t < 1.0), "gone or on its way out");
        let (card, _) = fx.follow(&view_with("B", "2", None), None, t0 + step * 65, false);
        assert!(card.iter().all(|card| card.t < 1.0), "a track without a note shows none");
    }

    #[tokio::test]
    async fn the_old_note_and_the_new_one_are_both_there_while_the_old_one_goes() {
        let mut fx = StageFx::default();
        let t0 = Instant::now();
        let step = Duration::from_millis(10);
        fx.follow(&view_with("A", "1", Some("One")), None, t0, false);
        let (cards, _) = fx.follow(&view_with("B", "2", Some("Two")), None, t0 + step * 20, false);
        let notes: Vec<&str> = cards.iter().map(|card| card.note.as_str()).collect();
        assert_eq!(notes, ["One", "Two"], "the old above the new");
        let (cards, _) = fx.follow(&view_with("B", "2", Some("Two")), None, t0 + step * 36, false);
        assert_eq!(cards.len(), 1, "the old one is gone after 140 ms");
    }

    #[tokio::test]
    async fn names_that_change_cross_in_a_hundred_and_fifty_milliseconds() {
        let mut fx = StageFx::default();
        let t0 = Instant::now();
        let step = Duration::from_millis(10);
        let (_, cross) = fx.follow(&view_with("A", "1", None), None, t0, false);
        assert!(cross.is_none());
        let (_, cross) = fx.follow(&view_with("B", "2", None), None, t0 + step * 3, false);
        let cross = cross.expect("a new title crosses");
        assert_eq!(cross.progress, 0.0);
        let (_, cross) = fx.follow(&view_with("B", "2", None), None, t0 + step * 10, false);
        assert!((cross.expect("half way").progress - 0.7 / 1.5 * 1.0).abs() < 0.01);
        let (_, cross) = fx.follow(&view_with("B", "2", None), None, t0 + step * 20, false);
        assert!(cross.is_none(), "and over");
    }
}

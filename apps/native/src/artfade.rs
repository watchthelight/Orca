// <wtl> project: orca | file: apps/native/src/artfade.rs | author: watchthelight </wtl>
//! How the cover gives way to the next when the track changes (pod/Artwork.svelte for the stage,
//! pod/Backdrop.svelte and lib/environment.ts for the picture behind the window).
//!
//! A new cover fades in over the one before for `--t-art` (400 ms, the ambient curve) and the
//! one before stays whole under it until then, so a change of track never passes through an
//! empty frame. When the next cover is not there after 600 ms the cover of the track before
//! fades out on the exit curve rather than stand for a track that is not it; when the next one
//! does come, the one before is under it again, whole. A track whose cover is known to be
//! missing takes the picture away at once.

use std::time::{Duration, Instant};

use orca_app::players::Player;
use orca_interface::pod::PodView;
use orca_interface::screens::pod::Cover;
use orca_interface::screens::pod::art::Prepared;
use orca_interface::transition::ways;
use orca_ui::anim::{Key, Tweens, key};

use crate::covers::key_of;
use crate::shell::Shell;

/// How long the cover of the track before may stay while the next one is fetched
/// (`Artwork.svelte`, `LINGER_MS`).
pub const LINGER: Duration = Duration::from_millis(600);

/// What a layer of pictures is told each frame about the track that plays.
#[derive(Clone, Copy, Debug)]
pub struct Want<'a, T> {
    /// The item that plays.
    pub id: &'a str,
    /// Its picture, when it has come.
    pub ready: Option<&'a T>,
    /// Its picture is known not to exist.
    pub missing: bool,
    /// When the item became the one that plays.
    pub since: Instant,
}

/// One kind of picture (the stage's cover, or the backdrop's prepared copy) and how it changes.
#[derive(Debug)]
pub struct Layer<T> {
    /// The picture in front and the item it belongs to.
    front: Option<(String, T)>,
    /// The picture before, whole under the one in front until that has come in.
    behind: Option<T>,
    /// The picture in front belongs to the track before and is fading out.
    leaving: bool,
    arrive: Key,
    leave: Key,
}

impl<T> Layer<T> {
    pub const fn new(arrive: Key, leave: Key) -> Self {
        Self { front: None, behind: None, leaving: false, arrive, leave }
    }

    /// Nothing is shown.
    pub fn clear(&mut self) {
        self.front = None;
        self.behind = None;
        self.leaving = false;
    }

    /// When the picture of a track that has none yet is next to be given up, if it is waited for.
    pub fn due(&self, want_id: &str, since: Instant, now: Instant) -> Option<Instant> {
        let waiting = self.front.as_ref().is_some_and(|(id, _)| id != want_id) && !self.leaving;
        (waiting && since + LINGER > now).then_some(since + LINGER)
    }
}

impl<T: Clone> Layer<T> {
    /// Moves the layer on to this frame. Gives what is behind, what is in front and how far the
    /// one in front has come, 0 to 1; nothing when no picture is shown.
    pub fn step(
        &mut self,
        tweens: &mut Tweens,
        want: Option<Want<'_, T>>,
        now: Instant,
    ) -> Option<(Option<T>, T, f32)> {
        let Some(want) = want else {
            self.clear();
            return None;
        };
        if want.missing {
            self.clear();
            return None;
        }
        let same = self.front.as_ref().is_some_and(|(id, _)| id == want.id);
        if let Some(ready) = want.ready
            && !same
        {
            // The picture before is kept whole under the new one, which comes in from nothing.
            self.behind = self.front.take().map(|(_, old)| old);
            self.front = Some((want.id.to_owned(), ready.clone()));
            self.leaving = false;
            tweens.set(self.arrive, 0.0);
        } else if want.ready.is_none()
            && !same
            && self.front.is_some()
            && !self.leaving
            && now.duration_since(want.since) >= LINGER
        {
            self.leaving = true;
            tweens.set(self.leave, 1.0);
        }
        let (_, front) = self.front.as_ref()?;
        let front = front.clone();
        let alpha = if self.leaving {
            tweens.presence(self.leave, false, ways::ART_IN, ways::ART_OUT)
        } else {
            tweens.presence(self.arrive, true, ways::ART_IN, ways::ART_OUT)
        };
        // The one before goes when the one in front has covered it.
        if alpha >= 1.0 && !self.leaving {
            self.behind = None;
        }
        Some((self.behind.clone(), front, alpha))
    }
}

/// The two layers the Pod's cover is shown in.
#[derive(Debug)]
pub struct ArtFade<C, E> {
    /// The cover on the stage.
    pub stage: Layer<C>,
    /// The picture behind the window.
    pub environment: Layer<E>,
    /// The item that plays and since when.
    pub item: Option<(String, Instant)>,
}

impl<C, E> Default for ArtFade<C, E> {
    fn default() -> Self {
        Self {
            stage: Layer::new(key("art.stage.in"), key("art.stage.out")),
            environment: Layer::new(key("art.env.in"), key("art.env.out")),
            item: None,
        }
    }
}

impl<C, E> ArtFade<C, E> {
    /// Notes which item plays: a new one starts the wait for its cover.
    pub fn plays(&mut self, id: Option<&str>, now: Instant) -> Option<Instant> {
        match id {
            None => {
                self.item = None;
                self.stage.clear();
                self.environment.clear();
            }
            Some(id) if self.item.as_ref().is_none_or(|(was, _)| was != id) => {
                self.item = Some((id.to_owned(), now));
            }
            Some(_) => {}
        }
        self.item.as_ref().map(|(_, since)| *since)
    }

    /// When a frame is due though nothing moved: a cover that is waited for is given up.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        let (id, since) = self.item.as_ref()?;
        let a = self.stage.due(id, *since, now);
        let b = self.environment.due(id, *since, now);
        match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

/// The dial changes how much of the whole backdrop shows. Keep its
/// clock independent of the animation between two tracks.
pub(crate) fn cover_light(tweens: &mut Tweens, available: bool, enabled: bool) -> f32 {
    const LIGHT: Key = key("art.cover-light");
    if !available {
        tweens.set(LIGHT, 0.0);
        return 0.0;
    }
    tweens.presence(LIGHT, enabled, ways::COVER_LIGHT, ways::COVER_LIGHT)
}

/// The two layers as the shell holds them.
pub type Fades = ArtFade<Cover, Prepared>;

impl Shell {
    /// The cover the stage shows: the one that plays coming in over the one before. `Some(None)`
    /// is a stage with no cover. Called once for each frame that draws the Pod.
    pub(crate) fn stage_art(
        &mut self,
        tweens: &mut Tweens,
        view: &PodView,
        player: Option<Player>,
    ) -> Option<Option<Cover>> {
        let now = Instant::now();
        let item = view.queue.current.as_ref();
        let since = self.art.plays(item.map(|item| item.id.as_str()), now);
        let (Some(item), Some(since)) = (item, since) else {
            return Some(None);
        };
        let key = key_of(item, player);
        let ready = key.as_deref().and_then(|key| self.covers.cover(key));
        let missing = key.as_deref().is_none_or(|key| self.covers.missing(key));
        let want = Some(Want { id: &item.id, ready: ready.as_ref(), missing, since });
        let shown = self.art.stage.step(tweens, want, now);
        Some(shown.map(|(behind, front, alpha)| {
            Cover::new(move |canvas, rect| {
                if let Some(behind) = &behind {
                    behind.draw(canvas, rect);
                }
                if alpha >= 1.0 {
                    front.draw(canvas, rect);
                } else if alpha > 0.0 {
                    canvas.save_layer_alpha_f(rect, alpha);
                    front.draw(canvas, rect);
                    canvas.restore();
                }
            })
        }))
    }

    /// The picture behind the window while a Pod shows it: what is behind, what is in front
    /// and how far the front has come. None when the sky is what shows.
    pub(crate) fn environment_art(
        &mut self,
        tweens: &mut Tweens,
        player: Option<Player>,
        shown: bool,
    ) -> Option<(Option<Prepared>, Prepared, f32)> {
        let now = Instant::now();
        let item =
            if shown { self.view.as_ref().and_then(|v| v.queue.current.clone()) } else { None };
        let since = self.art.plays(item.as_ref().map(|item| item.id.as_str()), now);
        let (Some(item), Some(since)) = (item, since) else {
            self.art.environment.clear();
            return None;
        };
        // The dial controls the composite opacity. Keep the prepared cover
        // here so reversing the fade never restarts the track crossfade.
        let key = key_of(&item, player);
        let ready = key.as_deref().and_then(|key| self.covers.backdrop(key));
        let missing = key.as_deref().is_none_or(|key| self.covers.missing(key));
        let want = Some(Want { id: &item.id, ready: ready.as_ref(), missing, since });
        self.art.environment.step(tweens, want, now)
    }
}

#[cfg(test)]
mod tests {
    use orca_interface::transition::presence_at;

    use super::*;

    fn tweens(at: Instant) -> Tweens {
        let mut tweens = Tweens::default();
        tweens.frame(at);
        tweens
    }

    fn want<'a>(id: &'a str, ready: Option<&'a u32>, since: Instant) -> Option<Want<'a, u32>> {
        Some(Want { id, ready, missing: false, since })
    }

    #[test]
    fn cover_light_reverses_from_the_visible_mix_and_respects_reduced_motion() {
        let start = Instant::now();
        let mut clock = tweens(start);
        assert_eq!(cover_light(&mut clock, true, true), 1.0);
        assert_eq!(cover_light(&mut clock, true, false), 1.0);
        clock.frame(start + Duration::from_millis(400));
        let halfway = cover_light(&mut clock, true, false);
        assert!((halfway - 0.5).abs() < 0.01);
        assert_eq!(cover_light(&mut clock, true, true), halfway);
        clock.frame(start + Duration::from_millis(600));
        assert!(cover_light(&mut clock, true, true) > halfway);
        clock.reduced = true;
        clock.frame(start + Duration::from_millis(650));
        assert_eq!(cover_light(&mut clock, true, false), 0.0);
        assert_eq!(cover_light(&mut clock, true, true), 1.0);
        assert!(!clock.moving());
        clock.reduced = false;
        assert_eq!(cover_light(&mut clock, false, true), 0.0);
        assert!(!clock.moving());
        assert_eq!(cover_light(&mut clock, true, true), 0.0);
        assert!(clock.moving());
    }

    #[test]
    fn cover_light_moves_foreground_and_panel_continuously_by_day_and_night() {
        use orca_interface::{screens::pod::luminous, sky::sky_at, theme::Theme};
        for elevation in [-22.0, 3.0, 45.0] {
            let sky = Theme::of(&sky_at(elevation));
            let cover = luminous(&sky);
            let mut previous = sky;
            for step in 1..=100 {
                let next = sky.toward_cover(cover, step as f32 / 100.0);
                for (a, b) in [
                    (previous.fg, next.fg),
                    (previous.panel, next.panel),
                    (previous.solid, next.solid),
                    (previous.wash, next.wash),
                ] {
                    for delta in [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a] {
                        assert!(delta.abs() < 0.06, "colour step at {step} under {elevation}");
                    }
                }
                previous = next;
            }
            assert_eq!(previous.panel, cover.panel);
            assert_eq!(previous.fg, cover.fg);
            assert_eq!(sky.toward_cover(cover, 0.0).fg, sky.fg);
        }
    }

    #[test]
    fn a_new_cover_comes_in_over_the_one_before_which_stays_whole() {
        let start = Instant::now();
        let mut tweens = tweens(start);
        let mut layer = Layer::<u32>::new(key("t.in"), key("t.out"));
        let (one, two) = (1, 2);
        let first = layer.step(&mut tweens, want("a", Some(&one), start), start).expect("shown");
        // The first cover of a Pod comes in from nothing too.
        assert_eq!((first.0, first.1), (None, 1));
        assert!(first.2 < 1.0);
        tweens.frame(start + Duration::from_millis(500));
        let settled = layer.step(&mut tweens, want("a", Some(&one), start), start).expect("shown");
        assert_eq!(settled.2, 1.0);
        let at = start + Duration::from_millis(600);
        tweens.frame(at);
        let crossing = layer.step(&mut tweens, want("b", Some(&two), at), at).expect("shown");
        assert_eq!((crossing.0, crossing.1), (Some(1), 2));
        assert!(crossing.2 < 0.5);
        // Half way along the ambient curve, 200 ms in, as the page's animation is.
        tweens.frame(at + Duration::from_millis(200));
        let half = layer.step(&mut tweens, want("b", Some(&two), at), at).expect("shown");
        let page = presence_at(0.0, true, ways::ART_IN, ways::ART_OUT, 200.0);
        assert!((half.2 - page).abs() < 0.02, "{} against {page}", half.2);
        assert_eq!(half.0, Some(1));
        // When it has come in the one behind goes.
        tweens.frame(at + Duration::from_millis(450));
        let done = layer.step(&mut tweens, want("b", Some(&two), at), at).expect("shown");
        assert_eq!((done.0, done.1, done.2), (None, 2, 1.0));
    }

    #[test]
    fn a_cover_that_is_waited_for_too_long_fades_out_and_comes_back_under_the_next() {
        let start = Instant::now();
        let mut tweens = tweens(start);
        let mut layer = Layer::<u32>::new(key("u.in"), key("u.out"));
        let one = 1;
        layer.step(&mut tweens, want("a", Some(&one), start), start);
        tweens.frame(start + Duration::from_millis(500));
        layer.step(&mut tweens, want("a", Some(&one), start), start);
        let changed = start + Duration::from_millis(1000);
        // Nothing for the new track yet: the old cover stays for the linger.
        tweens.frame(changed + Duration::from_millis(100));
        let held = layer
            .step(&mut tweens, want("b", None, changed), changed + Duration::from_millis(100))
            .expect("shown");
        assert_eq!(held.2, 1.0);
        assert_eq!(
            layer.due("b", changed, changed + Duration::from_millis(100)),
            Some(changed + LINGER)
        );
        // After 600 ms it fades out on the exit curve.
        let late = changed + LINGER;
        tweens.frame(late);
        layer.step(&mut tweens, want("b", None, changed), late);
        tweens.frame(late + Duration::from_millis(150));
        let gone = layer
            .step(&mut tweens, want("b", None, changed), late + Duration::from_millis(150))
            .expect("still kept");
        assert_eq!(gone.2, 0.0);
        assert_eq!(layer.due("b", changed, late + Duration::from_millis(150)), None);
        // The next cover comes: the old one is whole under it.
        let two = 2;
        let at = late + Duration::from_millis(300);
        tweens.frame(at);
        let back = layer.step(&mut tweens, want("b", Some(&two), changed), at).expect("shown");
        assert_eq!((back.0, back.1), (Some(1), 2));
    }

    #[test]
    fn a_track_with_no_cover_takes_the_picture_away_at_once() {
        let start = Instant::now();
        let mut tweens = tweens(start);
        let mut layer = Layer::<u32>::new(key("v.in"), key("v.out"));
        let one = 1;
        layer.step(&mut tweens, want("a", Some(&one), start), start);
        let missing = Some(Want { id: "b", ready: None, missing: true, since: start });
        assert!(layer.step(&mut tweens, missing, start).is_none());
        assert!(layer.step(&mut tweens, None, start).is_none());
    }
}

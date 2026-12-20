// <wtl> project: orca | file: apps/native/src/covers.rs | author: watchthelight </wtl>
//! The covers of the Pod: what the shell fetched for each address, decoded once, drawn filling
//! a square, and the backdrop made from the cover that plays.
//!
//! The bytes come from `App::cover` (a service's image host, fetched by the shell, never by
//! the window) and `App::player_cover` (what the player shows now). Both arrive through the
//! inbox; the images live on the window's thread.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use orca_app::App;
use orca_app::players::Player;
use orca_interface::pod::Item;
use orca_interface::screens::pod::Cover;
use orca_interface::screens::pod::art::{Prepared, prepare};
use orca_ui::sk;

use crate::inbox::{Inbox, Msg};

/// The most covers kept. A Pod's queue is far smaller; this only bounds a long run.
const MOST: usize = 256;

/// How long a picture that did not come is waited for before it is asked for again, once each
/// (ui/Cover.svelte, `AGAIN_MS`): the first ask can go out before the service or the shell's
/// cover fetch is ready.
const AGAIN: [Duration; 2] = [Duration::from_millis(1500), Duration::from_millis(4000)];

/// What a cover is asked for by: the address the service gave, or the title the player shows.
pub fn key_of(item: &Item, player: Option<Player>) -> Option<String> {
    match (&item.track.artwork, player) {
        (Some(address), _) if !address.is_empty() => Some(address.clone()),
        (_, Some(_)) => Some(format!("player:{}", item.track.title)),
        _ => None,
    }
}

/// An image drawn filling a square.
pub fn fill_cover(image: sk::Image) -> Cover {
    Cover::new(move |canvas, rect| fill(canvas, rect, &image))
}

/// Every cover the window has, and what has been asked for.
#[derive(Debug, Default)]
pub struct Covers {
    images: HashMap<String, Option<sk::Image>>,
    asked: HashSet<String>,
    visible: HashSet<String>,
    prepared: HashMap<String, Option<Prepared>>,
    /// How many times a cover that did not come has been waited for again.
    tries: HashMap<String, usize>,
    /// When a cover is asked for again, by what it is asked for by.
    retry: HashMap<String, Instant>,
    /// Covers whose bytes could not be drawn and that were asked for once more for it.
    redone: HashSet<String>,
    /// Backdrops that could not be made and were tried once more (lib/art.ts, `prepare`).
    unmade: HashSet<String>,
}

impl Covers {
    /// The queue and Add panel name their covers again on every frame.
    pub fn begin_frame(&mut self) {
        self.visible.clear();
    }

    /// Asks for a cover that is neither here nor asked for yet.
    pub fn want(&mut self, core: &App, inbox: &Arc<Inbox>, key: &str, player: Option<Player>) {
        self.visible.insert(key.to_owned());
        if self.images.contains_key(key) {
            return;
        }
        // A cover that did not come is asked for again when its time is up.
        if let Some(at) = self.retry.get(key) {
            if *at > Instant::now() {
                return;
            }
            self.retry.remove(key);
            self.asked.remove(key);
        }
        if !self.asked.insert(key.to_owned()) {
            return;
        }
        let (core, inbox, key) = (core.clone(), Arc::clone(inbox), key.to_owned());
        let handle = core.clone();
        core.spawn(async move {
            let bytes = match key.strip_prefix("player:") {
                Some(title) => match player {
                    Some(player) => handle.player_cover(player, title).ok(),
                    None => None,
                },
                None => handle.cover(&key).await.ok(),
            }
            .filter(|bytes| !bytes.is_empty());
            inbox.post(Msg::Cover { key, bytes });
        });
    }

    /// Takes what came for a cover. Nothing coming is waited out and asked again, twice
    /// (1.5 s, then 4 s after); bytes that cannot be drawn are asked for once more at once
    /// (ui/Cover.svelte). A cover that still does not come is missing for good.
    pub fn put(&mut self, key: String, bytes: Option<Vec<u8>>) {
        let came = bytes.is_some();
        // The picture carries its mipmaps, which the page's draw of a shrunken `<img>` uses.
        let image = bytes
            .and_then(|bytes| sk::Image::from_encoded(sk::Data::new_copy(&bytes)))
            .map(|image| image.with_default_mipmaps().unwrap_or(image));
        self.prepared.remove(&key);
        if image.is_some() {
            self.tries.remove(&key);
            self.images.insert(key, image);
        } else if came {
            // Undrawn: one more ask, now, and nothing more after it.
            if self.redone.insert(key.clone()) {
                self.tries.insert(key.clone(), AGAIN.len());
                self.retry.insert(key, Instant::now());
            } else {
                self.images.insert(key, None);
            }
        } else {
            let tries = self.tries.entry(key.clone()).or_insert(0);
            match AGAIN.get(*tries) {
                Some(wait) => {
                    *tries += 1;
                    self.retry.insert(key, Instant::now() + *wait);
                }
                None => {
                    self.images.insert(key, None);
                }
            }
        }
        // Late search replies must never clear the pictures on screen or
        // forget outstanding requests. The visible set fits within MOST.
        if self.images.len() > MOST
            && let Some(old) = self.images.keys().find(|key| !self.visible.contains(*key)).cloned()
        {
            self.images.remove(&old);
            self.prepared.remove(&old);
            self.asked.remove(&old);
            self.tries.remove(&old);
            self.redone.remove(&old);
            self.unmade.remove(&old);
        }
    }

    /// Only visible covers can retry. A past deadline off screen would
    /// otherwise wake the window every frame until the row came back.
    pub fn next_retry(&self) -> Option<Instant> {
        self.retry.iter().filter(|(key, _)| self.visible.contains(*key)).map(|(_, at)| *at).min()
    }

    /// The cover, drawn filling a square, when it has come.
    pub fn cover(&self, key: &str) -> Option<Cover> {
        let image = self.images.get(key)?.clone()?;
        Some(Cover::new(move |canvas, rect| fill(canvas, rect, &image)))
    }

    /// The cover came and is no picture, or could not be had: it will not come.
    pub fn missing(&self, key: &str) -> bool {
        matches!(self.images.get(key), Some(None))
    }

    /// The backdrop made from a cover, kept for as long as the cover is. One that cannot be
    /// made from a cover that is here is tried once more (lib/art.ts, `prepare`: a cover that
    /// could not be read is asked for again); one whose cover has not come is tried when it
    /// has.
    pub fn backdrop(&mut self, key: &str) -> Option<Prepared> {
        if !self.prepared.contains_key(key) {
            let cover = self.cover(key)?;
            let made = prepare(&cover);
            if made.is_none() && self.unmade.insert(key.to_owned()) {
                return None;
            }
            self.prepared.insert(key.to_owned(), made);
        }
        self.prepared.get(key)?.clone()
    }
}

/// How the page samples a picture it draws smaller than it is: Blink's default image quality
/// is medium, which cc turns into bilinear filtering over the nearest level of the picture's
/// mipmaps (`PaintFlags::FilterQualityToSkSamplingOptions`, cc/paint/paint_flags.cc, read
/// 2026-12-17). A picture drawn larger is filtered over the same level, which is the picture.
pub fn sampling() -> sk::SamplingOptions {
    sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest)
}

/// Draws `image` over `rect`, cropped to the square about its middle.
fn fill(canvas: &sk::Canvas, rect: sk::Rect, image: &sk::Image) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let side = w.min(h);
    let from = sk::Rect::from_xywh((w - side) / 2.0, (h - side) / 2.0, side, side);
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_rect_with_sampling_options(
        image,
        Some((&from, sk::canvas::SrcRectConstraint::Strict)),
        rect,
        sampling(),
        &paint,
    );
}

#[cfg(test)]
mod tests {
    use orca_interface::pod::{Item, Track};

    use super::{Covers, key_of};

    #[test]
    fn late_search_results_keep_visible_art_and_pending_requests() {
        let mut covers = Covers::default();
        let mut surface = super::sk::surfaces::raster_n32_premul((2, 2)).expect("test cover");
        covers.images.insert("shown".into(), Some(surface.image_snapshot()));
        covers.visible.insert("shown".into());
        covers.asked.insert("pending".into());
        for i in 0..super::MOST * 2 {
            let key = i.to_string();
            covers.tries.insert(key.clone(), super::AGAIN.len());
            covers.put(key, None);
            assert!(covers.cover("shown").is_some());
            assert!(covers.asked.contains("pending"));
            assert!(covers.images.len() <= super::MOST);
        }
    }

    fn item(title: &str, artwork: Option<&str>) -> Item {
        Item {
            track: Track {
                title: title.into(),
                artwork: artwork.map(str::to_owned),
                ..Track::default()
            },
            ..Item::default()
        }
    }

    #[test]
    fn a_cover_is_asked_for_by_its_address_or_else_by_the_title_the_player_shows() {
        let with = item("A", Some("https://images.example/a.jpg"));
        let without = item("B", None);
        assert_eq!(key_of(&with, None).as_deref(), Some("https://images.example/a.jpg"));
        assert_eq!(key_of(&without, None), None);
        assert_eq!(
            key_of(&without, Some(orca_app::players::Player::Spotify)).as_deref(),
            Some("player:B")
        );
    }

    #[test]
    fn a_shrunken_cover_is_sampled_as_the_page_samples_it() {
        let want = orca_ui::sk::SamplingOptions::new(
            orca_ui::sk::FilterMode::Linear,
            orca_ui::sk::MipmapMode::Nearest,
        );
        assert_eq!(super::sampling(), want);
    }

    #[test]
    fn scrolling_past_a_failed_cover_stops_its_wakeups_until_it_returns() {
        let mut covers = Covers::default();
        covers.visible.insert("old".into());
        covers.put("old".into(), Some(b"bad image".to_vec()));
        let retry = covers.next_retry().expect("visible cover due now");
        covers.begin_frame();
        covers.visible.insert("new".into());
        assert_eq!(covers.next_retry(), None);
        covers.put("new".into(), None);
        assert!(covers.next_retry().is_some_and(|at| at > retry));
        covers.visible.insert("old".into());
        assert_eq!(covers.next_retry(), Some(retry));
    }

    #[test]
    fn a_cover_that_does_not_come_is_waited_for_twice_and_then_missing() {
        let mut covers = Covers::default();
        covers.visible.insert("a".into());
        covers.put("a".into(), None);
        assert!(!covers.missing("a"));
        let first = covers.next_retry().expect("a retry");
        assert!(first > std::time::Instant::now(), "the first retry waits 1.5 s");
        // The retries come due, and nothing comes again.
        covers.retry.clear();
        covers.put("a".into(), None);
        assert!(!covers.missing("a"));
        covers.retry.clear();
        covers.put("a".into(), None);
        assert!(covers.missing("a"), "after two retries it will not come");
        assert!(covers.next_retry().is_none());
    }

    #[test]
    fn bytes_that_cannot_be_drawn_are_asked_for_once_more_at_once() {
        let mut covers = Covers::default();
        covers.visible.insert("a".into());
        covers.put("a".into(), Some(b"not a picture".to_vec()));
        assert!(!covers.missing("a"));
        let at = covers.next_retry().expect("an ask now");
        assert!(at <= std::time::Instant::now());
        covers.retry.clear();
        covers.put("a".into(), Some(b"still not".to_vec()));
        assert!(covers.missing("a"));
        // A refused ask after the undrawn one is not waited for again.
        let mut other = Covers::default();
        other.put("b".into(), Some(b"x".to_vec()));
        other.retry.clear();
        other.put("b".into(), None);
        assert!(other.missing("b"));
    }

    #[test]
    fn bytes_that_are_no_picture_leave_no_cover() {
        let mut covers = Covers::default();
        covers.put("a".into(), Some(b"not a picture".to_vec()));
        covers.put("b".into(), None);
        assert!(covers.cover("a").is_none());
        assert!(covers.cover("b").is_none());
        assert!(covers.cover("c").is_none());
    }
}

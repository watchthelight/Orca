// <wtl> project: orca | file: apps/native/src/covers.rs | author: watchthelight </wtl>
//! The covers of the Pod: what the shell fetched for each address, decoded once, drawn filling
//! a square, and the backdrop made from the cover that plays.
//!
//! The bytes come from `App::cover` (a service's image host, fetched by the shell, never by
//! the window) and `App::player_cover` (what the player shows now). Both arrive through the
//! inbox; the images live on the window's thread.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use orca_app::App;
use orca_app::players::Player;
use orca_interface::pod::Item;
use orca_interface::screens::pod::Cover;
use orca_interface::screens::pod::art::{Prepared, prepare};
use orca_ui::sk;

use crate::inbox::{Inbox, Msg};

/// The most covers kept. A Pod's queue is far smaller; this only bounds a long run.
const MOST: usize = 256;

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
    prepared: HashMap<String, Option<Prepared>>,
}

impl Covers {
    /// Asks for a cover that is neither here nor asked for yet.
    pub fn want(&mut self, core: &App, inbox: &Arc<Inbox>, key: &str, player: Option<Player>) {
        if self.images.contains_key(key) || !self.asked.insert(key.to_owned()) {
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

    /// Takes what came for a cover.
    pub fn put(&mut self, key: String, bytes: Option<Vec<u8>>) {
        if self.images.len() >= MOST {
            self.images.clear();
            self.prepared.clear();
            self.asked.clear();
        }
        // The picture carries its mipmaps, which the page's draw of a shrunken `<img>` uses.
        let image = bytes
            .and_then(|bytes| sk::Image::from_encoded(sk::Data::new_copy(&bytes)))
            .map(|image| image.with_default_mipmaps().unwrap_or(image));
        self.images.insert(key, image);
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

    /// The backdrop made from a cover, kept for as long as the cover is.
    pub fn backdrop(&mut self, key: &str) -> Option<Prepared> {
        if !self.prepared.contains_key(key) {
            let made = self.cover(key).and_then(|cover| prepare(&cover));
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
    fn bytes_that_are_no_picture_leave_no_cover() {
        let mut covers = Covers::default();
        covers.put("a".into(), Some(b"not a picture".to_vec()));
        covers.put("b".into(), None);
        assert!(covers.cover("a").is_none());
        assert!(covers.cover("b").is_none());
        assert!(covers.cover("c").is_none());
    }
}

// <wtl> project: orca | file: apps/native/src/more_cofront.rs | author: watchthelight </wtl>
//! The merged picture of the members who are fronting together
//! (docs/decisions/0027-liminal-profile-sync.md, "Co-fronting picture").
//!
//! With two or more fronting, the picture that stands for the listener is one made here from
//! their pictures, in Liminal's order, by `orca_interface::cofront`. It goes through the same
//! path as any picture of Orca: shrunk to a 96 pixel WebP under 32 KiB, kept as `avatar.webp`
//! with the source `liminal`, and told to the Pod and to friends. Nothing is sent that is not
//! a picture, and the protocol is as it was.
//!
//! It is made again only when the key of the front changes: who, in which order, and each
//! one's name, color and picture address. The fetched pictures are kept by address while that
//! member is among the fronters.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use orca_app::App;
use orca_app::liminal::Member;
use orca_interface::cofront::{self, Picture, Slice};
use orca_ui::text::Fonts;

use crate::inbox::Msg;
use crate::more_pages::Reply;
use crate::more_picture::{Kept, Pic};
use crate::picture;
use crate::shell::Shell;

/// The fetched pictures of members, by address, shared with the task that composes.
pub type Sources = Arc<Mutex<HashMap<String, Picture>>>;

/// What names one front: the members in order, with what the picture depends on. The same key
/// is the same picture.
pub fn key_of(members: &[&Member]) -> String {
    let mut key = String::from("cofront");
    for member in members {
        key.push('|');
        key.push_str(&member.id);
        key.push(',');
        key.push_str(&member.name);
        key.push(',');
        key.push_str(member.color.as_deref().unwrap_or(""));
        key.push(',');
        key.push_str(member.picture.as_deref().unwrap_or(""));
    }
    key
}

/// The OKLCH hue of a `#rrggbb` color, in degrees, when it has one: a gray has none.
fn hue_of_color(color: &str) -> Option<f64> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| {
        let value = f64::from(u8::from_str_radix(&hex[at..at + 2], 16).ok()?) / 255.0;
        Some(if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) })
    };
    let (r, g, b) = (channel(0)?, channel(2)?, channel(4)?);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    (a.hypot(b) > 0.02).then(|| b.atan2(a).to_degrees().rem_euclid(360.0))
}

/// The hue of a member's avatar: the hue of their Liminal color, else one made of their name.
pub fn hue_of(member: &Member) -> f64 {
    member.color.as_deref().and_then(hue_of_color).unwrap_or_else(|| {
        let hash = member.name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        (hash % 360) as f64
    })
}

/// A fetched picture as the pixels of its middle square, 96 pixels wide.
fn pixels_of(original: &[u8]) -> Result<Picture, String> {
    let side = picture::SIZE as i32;
    Ok(Picture { width: side, height: side, rgba: picture::pixels(original)? })
}

/// Makes the merged picture of `slices`, shrinks it to the WebP Orca keeps and keeps it as the
/// listener's picture from Liminal. CPU and disk work: off the window's thread.
fn compose_kept(
    core: &App,
    job: &crate::more_liminal::PictureJob,
    slices: &[Slice],
) -> Result<Kept, String> {
    let fonts = Fonts::new().map_err(|error| error.to_string())?;
    let size = picture::SIZE;
    let composed = cofront::compose(slices, size, cofront::seam_width(cofront::SENT_SCALE), &fonts)
        .ok_or_else(|| "the pictures could not be put together".to_owned())?;
    let bytes = picture::keep_pixels(&composed.rgba)?;
    job.keep(core, bytes)
}

/// The slices of `members`, taking the pictures from `have` (by address).
pub fn slices_of(members: &[Member], have: &HashMap<String, Picture>) -> Vec<Slice> {
    members
        .iter()
        .map(|member| Slice {
            name: member.name.clone(),
            hue: hue_of(member),
            picture: member.picture.as_ref().and_then(|address| have.get(address)).cloned(),
        })
        .collect()
}

impl Shell {
    /// Two or more are fronting: their merged picture is made, once per key, off the window's
    /// thread, and comes back as the picture from Liminal.
    pub(crate) fn take_cofront(&mut self, members: Vec<Member>) {
        let refs: Vec<&Member> = members.iter().collect();
        let key = key_of(&refs);
        if self.more.followed.asked.as_deref() == Some(key.as_str()) {
            return;
        }
        self.more.followed.asked = Some(key.clone());
        self.more.followed.composed += 1;
        let job = self.more.followed.job.next();
        let sources = Arc::clone(&self.more.followed.sources);
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                // Pictures of members who are no longer fronting are let go.
                let wanted: HashSet<&str> =
                    members.iter().filter_map(|member| member.picture.as_deref()).collect();
                if let Ok(mut held) = sources.lock() && job.current() {
                    held.retain(|address, _| wanted.contains(address.as_str()));
                }
                for address in &wanted {
                    if !job.current() { return; }
                    let known = sources.lock().is_ok_and(|held| held.contains_key(*address));
                    if known {
                        continue;
                    }
                    // A picture that cannot be had leaves that member's slice the initial.
                    let Ok(original) = core.liminal_picture(address).await else {
                        log::info!(target: "orca::liminal", "a member's picture could not be taken");
                        continue;
                    };
                    if let Ok(read) = tokio::task::spawn_blocking(move || pixels_of(&original))
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()))
                        && let Ok(mut held) = sources.lock() && job.current()
                    {
                        held.insert((*address).to_owned(), read);
                    }
                }
                let slices = match sources.lock() {
                    Ok(held) => slices_of(&members, &held),
                    Err(_) => slices_of(&members, &HashMap::new()),
                };
                let write = job.clone();
                let result = tokio::task::spawn_blocking(move || {
                    compose_kept(&core, &write, &slices)
                })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()));
                inbox.post(Msg::More(Reply::Picture(Box::new(Pic::Liminal {
                    job,
                    address: key,
                    result,
                }))));
            })
        });
    }
}

#[cfg(test)]
#[path = "more_cofront_tests.rs"]
mod tests;

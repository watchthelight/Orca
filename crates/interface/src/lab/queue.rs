// <wtl> project: orca | file: crates/interface/src/lab/queue.rs | author: watchthelight </wtl>
//! The laboratory's states of the queue (lab/pod.svelte.ts, lab/Lab.svelte `queue=N`): a long
//! list, the list scrolled, a row pointed at, the words a row may carry and a row in the hand.
//! Each is the `playing` fixture with the made-up tracks 2.5.6's laboratory puts in the queue,
//! drawn as it stands once the page has settled. scripts/ab/extra/queue.mjs makes the page
//! stand so (it forces the look of a row that is pointed at with a style rule, since the
//! picture is taken with the pointer in a corner), under the same names.

use orca_ui::sk;

use crate::pod::{Availability, Item, Mine, OtherRecording, PodView, ProviderRef, Track};
use crate::screens::pod::Cover;
use crate::screens::pod::queue::{self, ROW};

/// How far the list is scrolled in a state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scroll {
    Top,
    /// This many pixels from the top.
    By(f32),
    /// As far as it goes.
    End,
}

/// What a laboratory state of the queue asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    /// How many tracks come next, when it is not the fixture's own.
    pub list: Option<usize>,
    pub scroll: Scroll,
    /// A row that is pointed at, by its place among those to come.
    pub pointed: Option<usize>,
    /// This row (by its place among those to come) offers another recording.
    pub offered: Option<usize>,
    /// The player is a real one's, so a track it does not have can be pasted a link for.
    pub service: bool,
    /// The form for a link is open for this row.
    pub form: Option<usize>,
    /// A row in the hand: its place among those to come, and how far it is carried down.
    pub carried: Option<(usize, f32)>,
    /// A change of this row waits for the host.
    pub waiting: Option<usize>,
    /// This row carries a dedication.
    pub note: Option<usize>,
    /// The question before the queue is cleared is on.
    pub clearing: bool,
    /// The people who added the rows take turns already (Balance has nothing to do).
    pub alternate: bool,
    /// The host's Orca does not know the balance request (protocol before minor 9).
    pub old_host: bool,
}

impl Wish {
    const fn none() -> Self {
        Self {
            list: None,
            scroll: Scroll::Top,
            pointed: None,
            offered: None,
            service: false,
            form: None,
            carried: None,
            waiting: None,
            note: None,
            clearing: false,
            alternate: false,
            old_host: false,
        }
    }
}

/// The queue of a state, if the state is one of the queue's.
pub fn wish(state: &str) -> Option<Wish> {
    let long = Wish { list: Some(60), ..Wish::none() };
    Some(match state {
        "queue-long" => long,
        "queue-scrolled" => Wish { scroll: Scroll::By(700.0), ..long },
        "queue-end" => Wish { scroll: Scroll::End, ..long },
        "queue-500" => Wish { list: Some(500), ..Wish::none() },
        "queue-500-end" => Wish { list: Some(500), scroll: Scroll::End, ..Wish::none() },
        "queue-pointed" => Wish { pointed: Some(1), ..Wish::none() },
        "queue-offered" => Wish { offered: Some(1), pointed: Some(1), ..Wish::none() },
        "queue-paste" => Wish { service: true, pointed: Some(3), ..Wish::none() },
        "queue-form" => Wish { service: true, form: Some(3), ..Wish::none() },
        "queue-carried" => Wish { carried: Some((1, 90.0)), ..Wish::none() },
        "queue-waiting" => Wish { waiting: Some(1), ..Wish::none() },
        "queue-note" => Wish { note: Some(1), ..Wish::none() },
        "queue-clearing" => Wish { clearing: true, ..Wish::none() },
        // Balance (Orca 3.0): six tracks added unevenly, the same six already in turns, and the
        // same six asked of a host that does not know the request.
        "queue-balance" => Wish { list: Some(6), ..Wish::none() },
        "queue-balanced" => Wish { list: Some(6), alternate: true, ..Wish::none() },
        "queue-balance-old-host" => Wish { list: Some(6), old_host: true, ..Wish::none() },
        _ => return None,
    })
}

/// How a state stands in the list's own pixels.
fn made(id: &str, title: &str, artist: &str, seconds: u64) -> Track {
    Track {
        title: title.into(),
        artists: vec![artist.into()],
        duration_ms: seconds * 1000,
        refs: vec![ProviderRef { provider: "simulated".into(), id: id.into() }],
        ..Track::default()
    }
}

/// The catalog of 2.5.6's laboratory: the engine's six simulated tracks and six more for a long
/// queue.
fn catalog() -> Vec<Track> {
    vec![
        made("sim-1", "A distant horizon", "Northern Lights", 258),
        made("sim-2", "Blue hour", "Stillwater", 222),
        made("sim-3", "Weightless", "Halcyon", 246),
        made("sim-4", "Night drive", "Afterglow", 318),
        made("sim-5", "Low tide", "Stillwater", 185),
        made("sim-6", "Paper lanterns", "Halcyon", 168),
        made("lab-1", "First light", "Northern Lights", 204),
        made("lab-2", "Salt air", "Stillwater", 231),
        made("lab-3", "Slow orbit", "Halcyon", 276),
        made("lab-4", "Overpass", "Afterglow", 193),
        made("lab-5", "Undertow", "Stillwater", 249),
        made("lab-6", "Quiet machines", "Halcyon", 262),
    ]
}

/// The made-up queue `queue=N` gives: the catalog but for what plays, over and over, each
/// added by the host or by the first guest (`itemFor`, `LabPod`).
fn upcoming(now: &str, count: usize, alternate: bool) -> Vec<Item> {
    let rest: Vec<Track> = catalog().into_iter().filter(|track| track.title != now).collect();
    let matched = Availability { state: "matched".into(), confidence: Some(100.0) };
    (0..count)
        .map(|at| Item {
            id: format!("lab-item-{}", at + 1),
            added_by: if alternate {
                (at % 2) as u8
            } else if at % 3 == 0 {
                0
            } else {
                1
            },
            track: rest[at % rest.len()].clone(),
            availability: vec![matched.clone(); 8],
            mine: Mine { lookup: "ready".into(), ..Mine::default() },
            ..Item::default()
        })
        .collect()
}

/// The view of a state: the fixture with its queue, its service and its offered row.
pub fn shape(mut view: PodView, wish: &Wish) -> PodView {
    if let Some(count) = wish.list {
        let now = view.queue.current.as_ref().map(|item| item.track.title.clone());
        view.queue.upcoming = upcoming(now.as_deref().unwrap_or(""), count, wish.alternate);
        view.queue.upcoming_ms =
            view.queue.upcoming.iter().map(|item| item.track.duration_ms).sum();
    }
    view.can_balance = !wish.old_host;
    if wish.service {
        view.player.provider = "spotify".into();
    }
    if let Some(at) = wish.note
        && let Some(item) = view.queue.upcoming.get_mut(at)
    {
        item.note = Some("for the drive home".into());
    }
    if let Some(at) = wish.offered
        && let Some(item) = view.queue.upcoming.get_mut(at)
    {
        item.mine.lookup = "offered".into();
        item.mine.other = Some(OtherRecording {
            title: "Weightless (remastered)".into(),
            artists: item.track.artists.clone(),
            version: None,
            duration_ms: item.track.duration_ms,
        });
    }
    view
}

/// How far down the list's own pixels the end is, for a list of this many rows in a place
/// `room` tall under the head and above the foot: its rows, the room under them, less what
/// shows.
pub fn end_of(rows: usize, room: f32) -> f32 {
    let content = (rows as f32 + 1.0) * ROW + 8.0;
    (content - (room - 80.0)).max(0.0)
}

/// The made-up cover of a title in the laboratory (lab/art/index.ts, `made`): two flat shapes
/// in a hue the title picks.
pub fn cover_of(title: &str) -> Cover {
    let mut hue: u32 = 0;
    for letter in title.chars() {
        hue = (hue * 31 + letter as u32) % 360;
    }
    super::pod::rasterised(move |canvas, rect| {
        let colour = |h: u32, s: f32, l: f32| hsl(h as f32, s, l);
        let scale = rect.width() / 600.0;
        canvas.save();
        canvas.clip_rect(rect, None, true);
        canvas.translate((rect.left, rect.top));
        canvas.scale((scale, rect.height() / 600.0));
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_color4f(colour(hue, 0.30, 0.36), None);
        canvas.draw_rect(sk::Rect::from_wh(600.0, 600.0), &paint);
        paint.set_color4f(colour((hue + 40) % 360, 0.44, 0.64), None);
        canvas.draw_circle((180.0 + (hue % 240) as f32, 210.0 + (hue % 150) as f32), 150.0, &paint);
        paint.set_color4f(colour(hue, 0.34, 0.22), None);
        canvas.draw_rect(sk::Rect::from_xywh(0.0, 440.0, 600.0, 160.0), &paint);
        canvas.restore();
    })
}

/// `hsl()` of CSS: the hue in degrees, the saturation and the lightness from 0 to 1.
fn hsl(hue: f32, saturation: f32, lightness: f32) -> sk::Color4f {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma / 2.0;
    sk::Color4f::new(r + m, g + m, b + m, 1.0)
}

/// Where a carried row stands over which gap: the pointer took it by the middle of its grip and
/// moved `down` pixels (`pod/Queue.svelte`, `grab` and `carry`).
pub fn held(view: &PodView, from: usize, down: f32) -> Option<queue::Held> {
    let item = view.queue.upcoming.get(from)?;
    let at = from as f32 * ROW + ROW / 2.0 + down;
    Some(queue::Held {
        id: item.id.clone(),
        to: queue::gap_at(at, view.queue.upcoming.len()),
        dy: down,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_long_queue_cycles_the_catalog_without_the_track_that_plays() {
        let rows = upcoming("A distant horizon", 14, false);
        assert_eq!(rows.len(), 14);
        assert_eq!(rows[0].track.title, "Blue hour");
        // Eleven tracks are left, so the twelfth row is the first again.
        assert_eq!(rows[11].track.title, "Blue hour");
        assert_eq!(rows[0].id, "lab-item-1");
        assert_eq!((rows[0].added_by, rows[1].added_by, rows[3].added_by), (0, 1, 0));
    }

    fn open_pod(wish: &str, host: bool) -> PodView {
        let view = PodView {
            stage: "open".into(),
            role: if host { "host" } else { "guest" }.into(),
            permissions: crate::pod::Permissions { queue: true, playback: true },
            ..PodView::default()
        };
        shape(view, &wish_of(wish))
    }

    fn wish_of(state: &str) -> Wish {
        wish(state).expect("a state of the queue")
    }

    #[test]
    fn balance_is_on_for_an_uneven_queue_and_says_why_when_it_is_off() {
        use crate::screens::pod::standing::balance_off;
        use crate::screens::pod::words;
        // Added by the host, then twice by the guest, then the host again: not in turns yet.
        assert_eq!(balance_off(&open_pod("queue-balance", false)), None);
        assert_eq!(balance_off(&open_pod("queue-balance", true)), None);
        assert_eq!(balance_off(&open_pod("queue-balanced", true)), Some(words::BALANCE_DONE));
        assert_eq!(
            balance_off(&open_pod("queue-balance-old-host", false)),
            Some(words::BALANCE_OLD_HOST)
        );
        // Locked: the guest is told the queue is locked, as for every control of the queue.
        let mut locked = open_pod("queue-balance", false);
        locked.permissions.queue = false;
        assert_eq!(balance_off(&locked), Some(words::QUEUE_LOCKED));
        // One person, one track, no track.
        let mut alone = open_pod("queue-balance", true);
        for item in &mut alone.queue.upcoming {
            item.added_by = 0;
        }
        assert_eq!(balance_off(&alone), Some(words::BALANCE_ONE_PERSON));
        alone.queue.upcoming.truncate(1);
        assert_eq!(balance_off(&alone), Some(words::BALANCE_NOTHING));
    }

    #[test]
    fn the_order_the_button_waits_for_is_the_one_the_host_will_work_out() {
        use crate::screens::pod::standing::balanced_order;
        let view = open_pod("queue-balance", true);
        let order = balanced_order(&view);
        let mut sorted = order.clone();
        sorted.sort();
        let mut rows: Vec<String> = view.queue.upcoming.iter().map(|row| row.id.clone()).collect();
        rows.sort();
        assert_eq!(sorted, rows);
        // Rows 1, 4 of the host's and 2, 3, 5, 6 of the guest's: turns from the first row on.
        assert_eq!(
            order,
            ["lab-item-1", "lab-item-2", "lab-item-4", "lab-item-3", "lab-item-5", "lab-item-6"]
        );
    }

    #[test]
    fn the_end_of_a_list_leaves_its_last_row_and_the_room_under_it_in_view() {
        // 61 rows (the track that plays and 60) and 8 pixels under them, in a place 400 tall
        // less the head and the foot.
        assert_eq!(end_of(60, 400.0), 61.0 * ROW + 8.0 - 320.0);
        assert_eq!(end_of(1, 800.0), 0.0);
    }

    #[test]
    fn a_hue_of_css_is_worked_out_as_css_does() {
        let red = hsl(0.0, 1.0, 0.5);
        assert_eq!((red.r, red.g, red.b), (1.0, 0.0, 0.0));
        let blue = hsl(240.0, 1.0, 0.5);
        assert_eq!((blue.r, blue.g, blue.b), (0.0, 0.0, 1.0));
    }
}

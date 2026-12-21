// <wtl> project: orca | file: crates/interface/src/transition.rs | author: watchthelight </wtl>
//! Everything that comes and goes with a movement, as `lib/enter.ts` and `lib/pages.ts` have
//! it for Svelte, in Rust: which of the window's parts is shown by a transition, how long it
//! takes each way, after what wait, along what curve, and what it changes while it runs
//! (opacity, blur, a move, a scale). `tests/transition.rs` holds each number to the source it
//! comes from.
//!
//! A transition here is a value from 0 (not there) to 1 (there) under a key, run by
//! [`orca_ui::anim::Tweens::presence`] the way Svelte runs a `transition:`: a turn round on the
//! way starts from where the value stands and takes only the share of the time still to cover.
//! An [`Effect`] says what that value does to a box.

use orca_ui::anim::{Key, Tweens, Way, key, sub};
use orca_ui::tree::Node;

use crate::motion::{SOFT_PX, SPRING_SMOOTH, Spring, curve, duration, ease};

/// The ways of every transition of the interface, by name. Each says where in the Svelte
/// sources it is from.
pub mod ways {
    use super::{Way, curve, duration, linear};

    const fn way(ms: u32, delay: u32, curve: fn(f32) -> f32) -> Way {
        Way { ms: ms as f32, delay_ms: delay as f32, curve }
    }

    /// A screen arriving, a little after the other began to leave (`enter.ts`, `screenWays`):
    /// the same for the screen itself (`screen`) and for the middle of it (`soft`).
    pub const SCREEN_IN: Way = way(duration::SCREEN, duration::SCREEN_LAG, curve::enter);
    /// A screen leaving.
    pub const SCREEN_OUT: Way = way(duration::SCREEN_OUT, 0, curve::exit);
    /// A label arriving on a control whose label changed (`enter.ts`, `label`), which is also
    /// Settings' quick blur between pages.
    pub const LABEL_IN: Way = way(duration::STATE, 0, curve::enter);
    /// The label that is replaced.
    pub const LABEL_OUT: Way = way(duration::PRESS, 0, curve::exit);
    /// A body of content that takes another's place (`enter.ts`, `body`): both ways one time,
    /// not eased.
    pub const BODY: Way = way(duration::STATE, 0, linear);
    /// A dialog opening (`ui.css`, `dialog[open]`).
    pub const DIALOG_IN: Way = way(duration::ENTER, 0, curve::enter);
    /// A seat or an offer appearing in the people row (`People.svelte`, `@starting-style`): the
    /// enter time on the enter curve, from nothing.
    pub const SEAT_IN: Way = way(duration::ENTER, 0, curve::enter);
    /// A dialog closing or answered (`ui.css`, `dialog`, `dialog.leaving`; `enter.ts`,
    /// `dialogOut`).
    pub const DIALOG_OUT: Way = way(duration::MENU_OUT, 0, curve::exit);
    /// A menu or popover opening (`ui.css`, `:popover-open`).
    pub const MENU_IN: Way = way(duration::MENU_IN, 0, curve::enter);
    /// A menu or popover closing (`ui.css`, `[popover]`).
    pub const MENU_OUT: Way = way(duration::MENU_OUT, 0, curve::exit);
    /// A page of the intro going (`pages.ts`, `pageOut`): the exit time, and a square for the
    /// exit curve.
    pub const PAGE_OUT: Way = way(duration::EXIT, 0, super::square);
    /// A row of results fading in (`pages.ts`, `rowIn`): state time, not eased.
    pub const ROW_IN: Way = way(duration::STATE, 0, linear);
    /// The queue coming back when a panel beside the stage goes (`Pod.svelte`, `.pod__queue`).
    pub const QUEUE_IN: Way = SCREEN_IN;
    /// The queue giving way to a panel.
    pub const QUEUE_OUT: Way = SCREEN_OUT;
    /// Something that moves in its place: a settings tab's ground, a row of the queue
    /// (`Settings.svelte`, `.settings__glide`; `Queue.svelte`).
    pub const MOVE: Way = way(duration::MOVE, 0, curve::standard);
    /// A cover coming in on the stage and behind the window (`Artwork.svelte`,
    /// `Backdrop.svelte`): ambient curve.
    pub const ART_IN: Way = way(duration::ART, 0, curve::ambient);
    /// Both directions of the dial's switch between the cover and the sky.
    pub const COVER_LIGHT: Way = way(800, 0, curve::ambient);
    /// The cover that goes from the stage (`Artwork.svelte`, `.artwork--leaving`).
    pub const ART_OUT: Way = way(duration::EXIT, 0, curve::exit);
    /// The sky's colours easing after the sun (`--t-sky`).
    pub const SKY: Way = way(duration::SKY, 0, curve::ambient);
    /// What the Pod's controls show and hide, in and out (`Controls.svelte`).
    pub const CONTROLS_IN: Way = way(duration::STATE, 0, curve::enter);
    pub const CONTROLS_OUT: Way = way(duration::EXIT, 0, curve::exit);
}

/// A straight line.
pub fn linear(t: f32) -> f32 {
    t
}

/// `t * t`, which `pages.ts` uses for the exit curve of an intro page.
pub fn square(t: f32) -> f32 {
    t * t
}

/// A spring as the style sheet has it as a `linear()` function: 40 stretches between 41
/// points of the spring, each rounded to four places (`motion.ts`, `springEasing`).
pub fn spring_linear(spring: Spring, total_ms: f32, t: f32) -> f32 {
    const POINTS: f32 = 40.0;
    let total = f64::from(total_ms) / 1000.0;
    let at = |i: u32| -> f32 {
        if i == 40 {
            1.0
        } else {
            ((spring.at(total * f64::from(i) / f64::from(POINTS as u32)) * 10_000.0).round()
                / 10_000.0) as f32
        }
    };
    let x = t.clamp(0.0, 1.0) * POINTS;
    let i = (x.floor() as u32).min(39);
    let part = x - i as f32;
    at(i) + (at(i + 1) - at(i)) * part
}

/// How long the smooth spring runs, in milliseconds (`springDuration(SPRING_SMOOTH)`).
pub fn smooth_ms() -> f32 {
    static MS: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *MS.get_or_init(|| SPRING_SMOOTH.duration_ms() as f32)
}

/// The smooth spring as a curve of 0 to 1.
pub fn spring_smooth(t: f32) -> f32 {
    spring_linear(SPRING_SMOOTH, smooth_ms(), t)
}

/// The spring for a layout move (a stage, a dropped row) as one way.
pub fn spring_way() -> Way {
    Way { ms: smooth_ms(), delay_ms: 0.0, curve: spring_smooth }
}

/// What a transition does to a box while it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub opacity: f32,
    /// In pixels.
    pub blur: f32,
    /// A move on paper, in pixels.
    pub shift: (f32, f32),
    pub scale: f32,
    /// Where a scale is about, if not the middle.
    pub pivot: Option<(f32, f32)>,
}

impl Effect {
    pub const REST: Effect =
        Effect { opacity: 1.0, blur: 0.0, shift: (0.0, 0.0), scale: 1.0, pivot: None };

    /// A box that moved and changed size, played from where it was drawn to where it is
    /// (`Pod.svelte`, `moveStage`): `translate(dx, dy) scale(k)` about the top left corner,
    /// coming to rest along `t`, 0 to 1. `dx`, `dy` are where it was less where it is, and `k`
    /// is its old width over its new.
    pub fn flip(dx: f32, dy: f32, k: f32, t: f32) -> Self {
        Self {
            pivot: Some((0.0, 0.0)),
            shift: (dx * (1.0 - t), dy * (1.0 - t)),
            scale: k + (1.0 - k) * t,
            ..Self::REST
        }
    }

    /// The chip that says a change was made (`Confirm.svelte`): in over the enter time from
    /// `SCALE_FROM`, held, and out over the exit time, `ms` after it began.
    pub fn chip(ms: f32) -> Self {
        let (enter, hold, exit) =
            (duration::ENTER as f32, duration::HOLD as f32, duration::EXIT as f32);
        if ms <= 0.0 {
            return Self { opacity: 0.0, scale: SCALE_FROM, ..Self::REST };
        }
        if ms < enter {
            let t = curve::enter(ms / enter);
            return Self { opacity: t, scale: SCALE_FROM + (1.0 - SCALE_FROM) * t, ..Self::REST };
        }
        if ms < enter + hold {
            return Self::REST;
        }
        if ms < enter + hold + exit {
            let t = curve::exit((ms - enter - hold) / exit);
            return Self { opacity: 1.0 - t, ..Self::REST };
        }
        Self { opacity: 0.0, ..Self::REST }
    }

    /// A part of an arriving page, `ms` after the page came (`pages.ts`, `arrive`): each part
    /// lands on the smooth spring after the delay of its place in the page, and is not there
    /// before it.
    pub fn part_in(index: u32, way: f32, ms: f32) -> Self {
        let t = ((ms - stagger_ms(index) as f32) / smooth_ms()).clamp(0.0, 1.0);
        Self::page_in(spring_smooth(t), way)
    }

    /// `enter.ts`, `fade`: opacity is the progress.
    pub fn fade(t: f32) -> Self {
        Self { opacity: t, ..Self::REST }
    }

    /// `enter.ts`, `soften`: a blur of two pixels that clears as the progress comes to 1.
    pub fn soften(t: f32) -> Self {
        Self { blur: (1.0 - t) * SOFT_PX as f32, ..Self::REST }
    }

    /// `enter.ts`, `cross`: both.
    pub fn cross(t: f32) -> Self {
        Self { opacity: t, blur: (1.0 - t) * SOFT_PX as f32, ..Self::REST }
    }

    /// `ui.css`, a dialog or a menu: opacity and a scale from 0.97.
    pub fn grow(t: f32) -> Self {
        Self { opacity: t, scale: SCALE_FROM + (1.0 - SCALE_FROM) * t, ..Self::REST }
    }

    /// `pages.ts`, `pageOut`: a page going slides `TRAVEL` pixels the way it came from, shrinks
    /// to `SCALE_FROM` and fades. `way` is 1 going forward, -1 back; `t` is 1 while it stands.
    pub fn page_out(t: f32, way: f32) -> Self {
        let u = 1.0 - t;
        Self {
            opacity: t,
            shift: (-way * TRAVEL * u, 0.0),
            scale: 1.0 - (1.0 - SCALE_FROM) * u,
            ..Self::REST
        }
    }

    /// `pages.ts`, `arrive`: a part of an arriving page comes from the side the listener is
    /// going to, from `SCALE_FROM`, as the progress comes to 1.
    pub fn page_in(t: f32, way: f32) -> Self {
        let u = 1.0 - t;
        Self {
            opacity: t,
            shift: (way * TRAVEL * u, 0.0),
            scale: SCALE_FROM + (1.0 - SCALE_FROM) * t,
            ..Self::REST
        }
    }

    /// `pages.ts`, `rowIn`: a row of results fades in from 0.4.
    pub fn row_in(t: f32) -> Self {
        Self { opacity: 0.4 + 0.6 * t, ..Self::REST }
    }

    /// Puts the effect on a box. Text in a box that is blurred or fading is drawn gray, as the
    /// browser draws it, so the box gives up the layer that gave it ClearType's colour.
    pub fn apply(self, mut node: Node) -> Node {
        // What a transition has taken all the way out is gone from the page: it takes nothing.
        if self.opacity <= 0.0 {
            node.item.inert = true;
        }
        let look = &mut node.item.look;
        look.opacity *= self.opacity;
        look.blur += self.blur;
        look.shift = (look.shift.0 + self.shift.0, look.shift.1 + self.shift.1);
        look.scale *= self.scale;
        if let Some(pivot) = self.pivot {
            look.pivot = pivot;
        }
        if self != Self::REST {
            look.lcd = false;
        }
        node
    }
}

/// Where anything that grows into place starts (`pages.ts`, `SCALE_FROM`).
pub const SCALE_FROM: f32 = 0.97;

/// How far a page travels as it leaves or arrives, in pixels (`pages.ts`, `TRAVEL`).
pub const TRAVEL: f32 = 28.0;

/// The delay of the part at `index` of a page that comes in top-down, in milliseconds
/// (`pages.ts`, `staggerMs`).
pub fn stagger_ms(index: u32) -> u32 {
    (f64::from(duration::ENTER) * 0.45 * f64::from(1 + index).log2()).round() as u32
}

/// How far a thing is `ms` into its arrival (`shown`) or departure, when it begins at `from`
/// (0 for something that was not there, 1 for something that was): what a picture of a
/// moment of a transition needs.
pub fn presence_at(from: f32, shown: bool, arrive: Way, depart: Way, ms: f64) -> f32 {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let mut tweens = Tweens::default();
    let k = key("transition.at");
    tweens.set(k, from);
    tweens.frame(start);
    tweens.presence(k, shown, arrive, depart);
    tweens.frame(start + Duration::from_secs_f64(ms / 1000.0));
    tweens.presence(k, shown, arrive, depart)
}

/// The keys of the screens' transitions.
pub mod keys {
    use super::{Key, key};
    /// The screen under the title bar (`Surface.svelte`).
    pub const SCREEN: Key = key("transition.screen");
    /// The middle of a screen (`transition:soft|global`).
    pub const SOFT: Key = key("transition.soft");
    /// Settings' pages (`transition:quickBlur`).
    pub const PAGE: Key = key("transition.page");
    /// The panels beside the stage in a Pod (`transition:panelMotion`).
    pub const PANEL: Key = key("transition.panel");
    /// The queue's own fade in that column (`.pod__queue`).
    pub const QUEUE: Key = key("transition.queue");
    /// The words of a button (`Swap.svelte`).
    pub const LABEL: Key = key("transition.label");
    /// A body that replaces another (`transition:body`).
    pub const BODY: Key = key("transition.body");
    /// A dialog.
    pub const DIALOG: Key = key("transition.dialog");
    /// The dial's own spring.
    pub const DIAL: Key = key("transition.dial");
}

/// What is on its way out of one place and what is in it now: the screen leaving and the one
/// that arrived, the page of Settings that was and the one that is, the label before the
/// change. Each is known by an id, and `T` is what it takes to build it again, since a box is
/// not kept from one frame to the next.
#[derive(Debug)]
pub struct Crossing<T> {
    /// Everything still on show, oldest first. The last one is the one that is there now.
    shown: Vec<(u64, T)>,
}

impl<T> Default for Crossing<T> {
    fn default() -> Self {
        Self { shown: Vec::new() }
    }
}

impl<T: Clone> Crossing<T> {
    /// Tells it what is there now, and gives back everything that is to be drawn with how far
    /// it is there, 0 to 1, oldest first. What arrives starts from nothing unless it is the
    /// first of all, and what has gone is let go once it is gone.
    pub fn show(
        &mut self,
        tweens: &mut Tweens,
        base: Key,
        id: u64,
        now: T,
        arrive: Way,
        depart: Way,
    ) -> Vec<(T, f32)> {
        match self.shown.iter().position(|(has, _)| *has == id) {
            Some(at) => {
                // Called back while it left: it goes to the end of the line and turns round.
                self.shown.remove(at);
                self.shown.push((id, now));
            }
            None => {
                // A newly mounted group may reuse keys from a previous visit.
                tweens.set(sub(base, id), if self.shown.is_empty() { 1.0 } else { 0.0 });
                self.shown.push((id, now));
            }
        }
        let last = self.shown.len() - 1;
        let mut out = Vec::new();
        let mut keep = Vec::new();
        for (at, (has, value)) in std::mem::take(&mut self.shown).into_iter().enumerate() {
            let there = tweens.presence(sub(base, has), at == last, arrive, depart);
            if at == last || there > 0.0 {
                out.push((value.clone(), there));
                keep.push((has, value));
            }
        }
        self.shown = keep;
        out
    }
}

/// The easing curve constants, for the tests.
pub const EASES: [(&str, crate::motion::Curve); 4] = [
    ("standard", ease::STANDARD),
    ("enter", ease::ENTER),
    ("exit", ease::EXIT),
    ("ambient", ease::AMBIENT),
];

/// Rows that move to new places along the smooth spring when a list changes
/// (`lib/reflow.ts`): each row starts from where it was drawn, a row still on its way from the
/// last change bends from where it is, a new row fades in where it is over the enter time, and
/// movements under half a pixel are left alone. A row that left is reported in `gone`, with
/// where it was drawn, for the list to fade a copy of it out.
///
/// A long list builds only the rows near its view. The rest are told to it as places, so that a
/// row that comes into view is not taken for a new one, and they are not given a movement: a
/// row that was out of sight and still is travels unseen (`seenBefore`, `seenNow`).
#[derive(Debug, Default)]
pub struct Reflow {
    seen: std::collections::HashMap<u64, f32>,
    /// Where the rows that were built were drawn in the last list: their place and the move.
    drawn: std::collections::HashMap<u64, f32>,
    /// The rows of the last list that the new one does not have, and where each was drawn.
    pub gone: Vec<(u64, f32)>,
    /// What the list that owns this keeps between its frames.
    pub memo: Memo,
}

/// A place for the list that owns a [`Reflow`] to keep what it needs from one frame to the next
/// (the rows it built, and the copies of rows that left): of any one type.
#[derive(Default)]
pub struct Memo(Option<Box<dyn std::any::Any>>);

impl std::fmt::Debug for Memo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Memo")
    }
}

impl Memo {
    /// The kept value of this type, made when there is none (or one of another type) yet.
    pub fn of<T: std::any::Any + Default>(&mut self) -> &mut T {
        if !self.0.as_ref().is_some_and(|kept| kept.is::<T>()) {
            self.0 = Some(Box::new(T::default()));
        }
        match self.0.as_mut().and_then(|kept| kept.downcast_mut::<T>()) {
            Some(kept) => kept,
            None => unreachable!("the value was just made with this type"),
        }
    }
}

/// Where a row is drawn, as a move from its place in the layout and an opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub id: u64,
    pub dy: f32,
    pub opacity: f32,
}

impl Reflow {
    /// Takes the layout's place for each row (`id`, top) and gives where each is drawn now.
    pub fn play(&mut self, tweens: &mut Tweens, base: Key, rows: &[(u64, f32)]) -> Vec<Drawn> {
        self.play_beside(tweens, base, rows, &|_| true, &|_| 0.0, None)
    }

    /// Where the row was drawn in the last list, if it was built then: its place and its move.
    pub fn drawn_top(&self, id: u64) -> Option<f32> {
        self.drawn.get(&id).copied()
    }

    /// The same while a row is carried (`pod/Queue.svelte`, `lib/drag.ts`): every other row
    /// rests `aside(id)` pixels from its place, on the move curve, and the carried row
    /// `held` is drawn where the pointer has it, with no transition. When the carry ends and
    /// the list changes, each row starts from where it was drawn and travels to its place.
    /// Only the rows `live` names (by their order) are moved; the others are noted at their
    /// places and given nothing.
    pub fn play_beside(
        &mut self,
        tweens: &mut Tweens,
        base: Key,
        rows: &[(u64, f32)],
        live: &dyn Fn(usize) -> bool,
        aside: &dyn Fn(u64) -> f32,
        held: Option<(u64, f32)>,
    ) -> Vec<Drawn> {
        let mut out = Vec::with_capacity(rows.len());
        // The first list there is stands where it is: nothing arrives on it.
        let first = self.seen.is_empty();
        let before = std::mem::take(&mut self.drawn);
        for (at, &(id, top)) in rows.iter().enumerate() {
            let moved = sub(base, id);
            let fade = sub(base, id ^ 0x5a5a);
            let was = self.seen.insert(id, top);
            if !live(at) {
                out.push(Drawn { id, dy: 0.0, opacity: 1.0 });
                continue;
            }
            match was {
                None => {
                    if !first {
                        tweens.set(fade, 0.0);
                    }
                }
                Some(before) if (before - top).abs() >= 0.5 => {
                    let now = tweens.get(moved).unwrap_or(0.0);
                    tweens.set(moved, now + before - top);
                }
                Some(_) => {}
            }
            let dy = match held {
                Some((carried, at)) if carried == id => {
                    tweens.set(moved, at);
                    at
                }
                Some(_) => tweens.to(moved, aside(id), duration::MOVE as f32, curve::standard),
                None => tweens.to(moved, 0.0, smooth_ms(), spring_smooth),
            };
            let opacity = tweens.to(fade, 1.0, duration::ENTER as f32, curve::enter);
            self.drawn.insert(id, top + dy);
            out.push(Drawn { id, dy, opacity });
        }
        // Every row of the list was put in `seen`: more than that is rows that left.
        self.gone.clear();
        if self.seen.len() != rows.len() {
            let present: std::collections::HashSet<u64> = rows.iter().map(|row| row.0).collect();
            self.seen.retain(|id, _| present.contains(id));
            self.gone.extend(before.into_iter().filter(|(id, _)| !present.contains(id)));
        }
        out
    }
}

/// A label that changed where it stands (`Swap.svelte`): the old words go and the new come in
/// the same place, each crossed with a blur, in a cell as large as the larger of the two.
pub fn swap(
    tweens: &mut Tweens,
    crossing: &mut Crossing<String>,
    base: Key,
    text: &str,
    mut label: impl FnMut(&str) -> Node,
    centered: bool,
) -> Node {
    use orca_ui::tree::taffy::prelude::*;
    let id = text
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let shown = crossing.show(tweens, base, id, text.to_string(), ways::LABEL_IN, ways::LABEL_OUT);
    let parts: Vec<Node> = shown
        .into_iter()
        .map(|(words, t)| {
            let mut node = Effect::cross(t).apply(label(&words));
            node.style.grid_row = line(1);
            node.style.grid_column = line(1);
            node
        })
        .collect();
    Node::new(Style {
        display: Display::Grid,
        justify_items: if centered { AlignItems::CENTER } else { AlignItems::START },
        ..Style::default()
    })
    .name("swap")
    .children(parts)
}

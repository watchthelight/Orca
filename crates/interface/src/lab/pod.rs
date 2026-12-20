// <wtl> project: orca | file: crates/interface/src/lab/pod.rs | author: watchthelight </wtl>
//! The laboratory's open-Pod states (lab/pod.svelte.ts): `pod-empty`, `playing`, `paused`,
//! `away`, `playing-guest` and `away-guest`, each a fixture of the engine's views with the
//! measurements it was taken with, drawn in the environment 2.5.6 gives it: the artwork of the
//! track that plays behind the window, or the sky when nothing plays.

use std::cell::RefCell;

use orca_ui::anim::{key, sub};
use orca_ui::sk;
use orca_ui::text::Fonts;
use orca_ui::tree::Node;
use orca_ui::window::Frame;

use crate::chrome::{title_bar_over, window};
use crate::controls::Ui;
use crate::field::Field;
use crate::lab::queue::{Scroll, end_of};
use crate::pod::{ChatLine, Item, PodView};
use crate::screens::pod::art::{backdrop, prepare};
use crate::screens::pod::panel::room;
use crate::screens::pod::queue::{Attaching, Motion, REGION, keys};
use crate::screens::pod::standing::Telemetry;
use crate::screens::pod::{BAR, Cover, Pod, luminous, people, pod};
use crate::sky::{painted, sky_at};
use crate::theme::Theme;
use crate::transition::Reflow;
use crate::widgets::{Button, Kind, button};

/// How long the page had been up when 2.5.6's pictures were taken. The laboratory counts a
/// playing track's position from the moment the page loaded; the pictures show 1:43 for a
/// fixture at 100405 ms, and the same for each running state to within a second.
const ELAPSED_MS: u64 = 3000;

/// The fixture and the measurements of a state (lab/pod.svelte.ts, `states`).
fn files(state: &str) -> Option<(&'static str, &'static str)> {
    if let Some(found) = super::panels::files(state) {
        return Some(found);
    }
    if super::queue::wish(state).is_some() {
        return Some(("playing", "telemetry-host"));
    }
    Some(match state {
        "pod-empty" => ("open-empty", "telemetry-idle"),
        "playing" | "stage-heart" | "stage-liked" | "stage-heart-off" | "stage-version"
        | "stage-waiting" | "stage-dedication" | "stage-crossing" | "stage-long-title" => {
            ("playing", "telemetry-host")
        }
        "paused" => ("paused", "telemetry-host"),
        "away" => ("away", "telemetry-host"),
        "playing-guest" => ("playing-guest", "telemetry-guest"),
        "away-guest" => ("away-guest", "telemetry-guest"),
        _ => return None,
    })
}

pub(super) fn read(name: &str) -> String {
    let path =
        format!("{}/../../apps/desktop/fixtures/pod/{name}.json", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The laboratory's own additions to a fixture: reactions and chat on, and a few made-up lines
/// of chat, two people, the second with two in a row.
fn prepared(mut view: PodView) -> PodView {
    view.reactions = true;
    view.chat_on = true;
    // The host's Orca knows the balance request; a state says when it does not.
    view.can_balance = true;
    // The Pod can be handed to a guest (lab/pod.svelte.ts): the host may offer, a guest may take.
    if view.can_offer.is_none() {
        view.can_offer =
            Some(if view.is_host() && !view.guests.is_empty() { "yes" } else { "no" }.into());
    }
    view.can_host = view.can_host || !view.is_host();
    if view.chat.is_empty() {
        let line = |n, who, text: &str| ChatLine { n, who, text: text.into(), at: 0 };
        view.chat = vec![
            line(1, 1, "this one's for the drive home"),
            line(2, 0, "turning it up"),
            line(3, 0, "next one is yours"),
        ];
    }
    view
}

/// The tag's value of an attribute, `name="value"`.
fn attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    let needle = format!(" {name}=\"");
    let from = tag.find(&needle)? + needle.len();
    let to = from + tag[from..].find('"')?;
    Some(&tag[from..to])
}

fn number(tag: &str, name: &str) -> f32 {
    attribute(tag, name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn colour(value: &str) -> Option<sk::Color4f> {
    let hex = value.strip_prefix('#')?;
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    Some(orca_ui::tree::hex(rgb))
}

/// Draws the shapes of one of the laboratory's test covers (lab/art/*.svg): rectangles,
/// circles, ellipses and paths, flat, in groups that carry a fill or an opacity. The covers
/// are 600 by 600 and are drawn as vectors at the size they are shown.
fn draw_svg(canvas: &sk::Canvas, rect: sk::Rect, svg: &str) {
    canvas.save();
    canvas.clip_rect(rect, None, true);
    canvas.translate((rect.left, rect.top));
    canvas.scale((rect.width() / 600.0, rect.height() / 600.0));
    let mut groups: Vec<Option<sk::Color4f>> = Vec::new();
    let mut layers = Vec::new();
    let mut rest = svg;
    // Comments carry no shapes.
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if rest.starts_with("<!--") {
            let Some(end) = rest.find("-->") else { break };
            rest = &rest[end + 3..];
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        let fill_of = |tag: &str, groups: &[Option<sk::Color4f>]| match attribute(tag, "fill") {
            Some("none") => None,
            Some(value) => colour(value),
            None => groups.last().copied().flatten(),
        };
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        if tag.starts_with("</g") {
            groups.pop();
            if layers.pop() == Some(true) {
                canvas.restore();
            }
        } else if tag.starts_with("<g") {
            groups.push(colour(attribute(tag, "fill").unwrap_or("")));
            let opacity = attribute(tag, "opacity").and_then(|v| v.parse::<f32>().ok());
            if let Some(opacity) = opacity {
                canvas.save_layer_alpha_f(None, opacity);
            }
            layers.push(opacity.is_some());
        } else if tag.starts_with("<rect")
            || tag.starts_with("<circle")
            || tag.starts_with("<ellipse")
        {
            let Some(fill) = fill_of(tag, &groups) else { continue };
            paint.set_color4f(fill, None);
            if tag.starts_with("<rect") {
                let r = sk::Rect::from_xywh(
                    number(tag, "x"),
                    number(tag, "y"),
                    number(tag, "width"),
                    number(tag, "height"),
                );
                let rx = number(tag, "rx");
                if rx > 0.0 {
                    canvas.draw_rrect(sk::RRect::new_rect_xy(r, rx, rx), &paint);
                } else {
                    canvas.draw_rect(r, &paint);
                }
            } else if tag.starts_with("<circle") {
                canvas.draw_circle(
                    (number(tag, "cx"), number(tag, "cy")),
                    number(tag, "r"),
                    &paint,
                );
            } else {
                let (cx, cy) = (number(tag, "cx"), number(tag, "cy"));
                let (rx, ry) = (number(tag, "rx"), number(tag, "ry"));
                canvas.draw_oval(sk::Rect::new(cx - rx, cy - ry, cx + rx, cy + ry), &paint);
            }
        } else if tag.starts_with("<path") {
            let Some(path) = attribute(tag, "d").and_then(sk::Path::from_svg) else { continue };
            if let Some(fill) = fill_of(tag, &groups) {
                paint.set_color4f(fill, None);
                canvas.draw_path(&path, &paint);
            }
            if let Some(stroke) = attribute(tag, "stroke").and_then(colour) {
                let mut line = sk::Paint::new(stroke, None);
                line.set_anti_alias(true);
                line.set_style(sk::PaintStyle::Stroke);
                line.set_stroke_width(number(tag, "stroke-width"));
                canvas.draw_path(&path, &line);
            }
        }
    }
    canvas.restore();
}

/// The laboratory's test cover of a title: six are drawn, one for each track of the simulated
/// catalog, and one title has none. Any other title would get two flat shapes in a hue of its
/// own, which no state of this file needs.
pub(super) fn cover_of(title: &str) -> Option<Cover> {
    let svg: &'static str = match title {
        "A distant horizon" | super::podrow::LONG_TITLE => {
            include_str!("../../../../apps/desktop/src/lab/art/horizon.svg")
        }
        "Blue hour" => include_str!("../../../../apps/desktop/src/lab/art/blue-hour.svg"),
        "Weightless" => include_str!("../../../../apps/desktop/src/lab/art/weightless.svg"),
        "Night drive" => include_str!("../../../../apps/desktop/src/lab/art/night-drive.svg"),
        "Low tide" => include_str!("../../../../apps/desktop/src/lab/art/low-tide.svg"),
        "Paper lanterns" => include_str!("../../../../apps/desktop/src/lab/art/paper-lanterns.svg"),
        // The one title with no cover in the laboratory; any other gets two flat shapes.
        "Harbour lights" => return None,
        other => return Some(super::queue::cover_of(other)),
    };
    Some(rasterised(move |canvas, rect| draw_svg(canvas, rect, svg)))
}

/// A cover that is drawn once for each size it is shown at, into a surface of one sample, and
/// laid on as it is. 2.5.6 loads the test covers as `<img>` of an SVG, and the browser
/// rasterises an SVG image into a bitmap of the box's own size, smoothed by coverage with each
/// shape laid on by itself (where two shapes meet there is a seam that a sample count does not
/// give), and then draws that bitmap 1:1. Drawn straight onto the frame's four samples the
/// seam is not there (scripts/ab/compare.py on the stage cover: the reference's row at the
/// foot of the pale band is lighter than both bands, which a resolve of samples cannot make).
pub(super) fn rasterised(draw: impl Fn(&sk::Canvas, sk::Rect) + 'static) -> Cover {
    let kept: RefCell<Option<((i32, i32), sk::Image)>> = RefCell::new(None);
    Cover::new(move |canvas, rect| {
        let size = (rect.width().round() as i32, rect.height().round() as i32);
        let mut kept = kept.borrow_mut();
        if kept.as_ref().is_none_or(|(had, _)| *had != size) {
            let made = sk::surfaces::raster_n32_premul(size).map(|mut surface| {
                draw(surface.canvas(), sk::Rect::from_wh(size.0 as f32, size.1 as f32));
                surface.image_snapshot()
            });
            *kept = made.map(|image| (size, image));
        }
        match kept.as_ref() {
            Some((_, image)) => {
                canvas.draw_image(image, (rect.left.round(), rect.top.round()), None);
            }
            // A size no surface could be made for: drawn as it is.
            None => draw(canvas, rect),
        }
    })
}

/// The other stage states: the playing track has a version (2.5.6: the reference sets
/// `queue.current.track.version` through `window.__lab`, see scripts/ab/extra/stage.mjs).
fn stage_wish(state: &str, view: &mut PodView) {
    if let (true, Some(current)) = (state == "stage-version", view.queue.current.as_mut()) {
        current.track.version = Some("Live".into());
    }
    if let (true, Some(current)) = (state == "stage-long-title", view.queue.current.as_mut()) {
        current.track.title = "A distant horizon of long summer evenings".into();
        current.track.version = Some("Remastered 2011".into());
    }
}

/// The dedication and the crossing of the names (2.5.6: the reference changes the playing item
/// through `window.__lab`, see scripts/ab/extra/stage.mjs). `stage-dedication`: a note from the
/// Friend has just started and is sharp. `stage-crossing`: the track changed to another and the
/// names stand half way between the two.
fn stage_fx(
    state: &str,
    view: &mut PodView,
) -> (Vec<crate::screens::pod::stage::Dedication>, Option<crate::screens::pod::stage::Crossing>) {
    use crate::screens::pod::stage::{Crossing, Dedication, Who};
    match state {
        "stage-dedication" => {
            let current = view.queue.current.as_mut();
            let note = "Play this one loud.";
            if let Some(current) = current {
                current.note = Some(note.into());
            }
            let from = view
                .guests
                .first()
                .map_or("Note".to_owned(), |guest| format!("From {}", guest.name));
            (vec![Dedication { from, note: note.into(), t: 1.0 }], None)
        }
        "stage-crossing" => {
            let old = Who::of(view, None);
            if let Some(current) = view.queue.current.as_mut() {
                current.track.title = "Blue hour".into();
                current.track.artists = vec!["Stillwater".into()];
            }
            (Vec::new(), Some(Crossing { old, progress: 0.5 }))
        }
        _ => (Vec::new(), None),
    }
}

/// The stage's heart in its lab states (2.5.6: `lab=playing&like=<id>&likeon=spotify`, with the
/// library's calls answered from `apps/desktop/fixtures/library.json`): the playing track is a
/// track on Spotify, liked (`stage-liked`: t1 is among the liked songs) or not (t2), or the
/// heart is blocked because Spotify is not open from Orca (`stage-heart-off`).
fn stage_heart(state: &str, view: &mut PodView) -> Option<crate::screens::pod::stage::Heart> {
    let (id, blocked) = match state {
        "stage-heart" => ("t2", None),
        "stage-liked" => ("t1", None),
        "stage-heart-off" => ("t2", Some("Open Spotify from Orca to like tracks.")),
        _ => return None,
    };
    view.player.provider = "spotify".into();
    let current = view.queue.current.as_mut()?;
    current.mine.id = Some(id.into());
    Some(crate::screens::pod::stage::Heart {
        liked: state == "stage-liked",
        blocked: blocked.map(str::to_owned),
        ..Default::default()
    })
}

/// The whole window in one of the open-Pod states, or `None` for any other state.
pub fn build<'a>(
    frame: &mut Frame<'a>,
    fonts: &'a Fonts,
    state: &str,
    elevation: f64,
) -> Option<Node> {
    let (view_file, telemetry_file, mine) = match files(state) {
        Some((view, telemetry)) => (view, telemetry, None),
        None => {
            let made = super::podrow::resolve(state)?;
            (made.view, made.telemetry, Some(made))
        }
    };
    let mut view = prepared(PodView::from_json(&read(view_file)).unwrap_or_default());
    view.voices = Some(crate::pod::Voices::default());
    if state == "discord-sync" {
        view.voice_delay_ms = 125;
        view.voice_synced = Some(true);
        view.voice_complete = true;
        view.voice_error_ms = Some(-8);
        use crate::pod::{VoiceSeat, Voices};
        view.voices = Some(Voices {
            active: 1,
            seats: vec![
                VoiceSeat { who: 1, mode: "sing".into(), ping_ms: Some(30) },
                VoiceSeat { who: 0, mode: "sing".into(), ping_ms: Some(50) },
            ],
        });
    }
    super::cofront::dress(&mut view, fonts, state);
    let staged = mine.as_ref().map(|made| made.apply(&mut view));
    if state == "chat-faces" {
        view.faces = super::podrow::lab_faces();
    }
    let heart = stage_heart(state, &mut view);
    // The cover of the track that plays follows the item's id, which the states above leave as it
    // is (Artwork.svelte reads only the id): a title changed in `stage-crossing` keeps the cover.
    let cover_title = view.queue.current.as_ref().map(|item| item.track.title.clone());
    let cover_id = view.queue.current.as_ref().map(|item| item.id.clone());
    stage_wish(state, &mut view);
    let (dedication, crossing) = stage_fx(state, &mut view);
    let wish = super::queue::wish(state);
    if let Some(wish) = &wish {
        view = super::queue::shape(view, wish);
    }
    let mut telemetry = Telemetry::from_json(&read(telemetry_file)).ok();
    // A link that is down measures nothing, so what was measured before is old.
    if view.stage == "away" || view.guests.iter().any(|guest| guest.presence == "reconnecting") {
        telemetry = telemetry.map(Telemetry::gone_stale);
    }
    let sky = sky_at(elevation);
    // The artwork is the environment once a track has played; with nothing on, the sky is.
    let current = cover_title.as_deref().and_then(cover_of);
    let artwork = current.as_ref().and_then(prepare);
    let theme = if artwork.is_some() { luminous(&Theme::of(&sky)) } else { Theme::of(&sky) };
    let mut ui = Ui { fonts, theme, frame };
    if let Some(focus) = staged.as_ref().and_then(|staged| staged.focus) {
        ui.frame.focused = Some(focus);
        ui.frame.focus_visible = true;
    }

    // A row's cover follows its item's id, so the playing item keeps the cover of the title it
    // had when a state changed that title in place.
    let art = |item: &Item| match (&cover_id, &cover_title) {
        (Some(id), Some(title)) if *id == item.id => cover_of(title),
        _ => cover_of(&item.track.title),
    };
    // The queue's states: the list stands scrolled, one row is pointed at, a row is in the hand.
    let held = wish.as_ref().and_then(|wish| {
        let (from, down) = wish.carried?;
        super::queue::held(&view, from, down)
    });
    let link = RefCell::new(Field::new(""));
    let waiting: std::collections::HashSet<String> = wish
        .as_ref()
        .and_then(|wish| view.queue.upcoming.get(wish.waiting?))
        .map(|item| item.id.clone())
        .into_iter()
        .collect();
    let attaching = wish.as_ref().and_then(|wish| {
        let item = view.queue.upcoming.get(wish.form?)?;
        Some(Attaching { item: &item.id, field: &link, notice: None, room: room(&ui, BAR).0 })
    });
    if let Some(wish) = &wish {
        let rows = view.queue.upcoming.len();
        let offset = match wish.scroll {
            Scroll::Top => 0.0,
            Scroll::By(by) => by,
            Scroll::End => end_of(rows, room(&ui, BAR).1),
        };
        ui.frame.hold_scroll(key(REGION), offset);
        // A row that is pointed at: its place is the pointer's, as the page is made to draw it.
        ui.frame.hovered = wish.pointed.map(|at| sub(keys::ROW, at as u64));
    }
    let p = Pod {
        view: &view,
        telemetry: telemetry.as_ref(),
        elapsed_ms: ELAPSED_MS,
        art: &art,
        queue_shown: true,
        panel_open: super::panels::wanted(state),
        chat_seen: 0,
        scrub_ms: None,
        level: None,
        motion: &Motion {
            reflow: &RefCell::new(Reflow::default()),
            held: held.as_ref(),
            attaching,
            waiting: &waiting,
            clearing: wish.as_ref().is_some_and(|wish| wish.clearing),
            said: "",
            fresh: &Default::default(),
        },
        row: {
            let mut row = staged.map(|staged| staged.row).unwrap_or_default();
            // `chat-kept`: the Pod refused the line, and the people strip says so, as the
            // reference does (Pod.svelte `say` of the refusal's words).
            if state == "chat-kept" {
                row.notice = Some("The host didn't accept the change.");
            }
            row
        },
        // 2.5.6's laboratory gives the screen no way to open a player.
        can_open_player: false,
        // The stage keeps the cover of the item's id when a state changes the title in place.
        stage_art: (cover_title.as_deref()
            != view.queue.current.as_ref().map(|i| i.track.title.as_str()))
        .then(|| current.clone()),
        heart: heart.as_ref(),
        reacting: [state == "stage-waiting", false, false, false],
        dedication: &dedication,
        crossing: crossing.as_ref(),
        lyrics: state.starts_with("lyrics-"),
        lyrics_none: state == "lyrics-none",
    };
    let panel = p
        .panel_open
        .map(|which| super::panels::panel(&mut ui, &view, telemetry.as_ref(), which, state));
    let screen = pod(&mut ui, &p, panel, BAR);
    let mut actions = Vec::new();
    if view.is_host() {
        actions.push(button(
            &mut ui,
            Button::new(people::keys::INVITE, "invite", Kind::Quiet, "Invite"),
        ));
    }
    let bar = title_bar_over(&mut ui, elevation, actions, artwork.is_some());
    let ground = painted(&sky, None);
    let seen = ground.ground;
    let mut root = window(ground, screen, Some(bar));
    if let Some(prepared) = artwork {
        let under = orca_ui::tree::rgba(seen[0], seen[1], seen[2], 1.0);
        // The artwork lies over the sky and under the screen and the title bar.
        root.children.insert(1, backdrop(prepared, under));
        // Opaque all through, so the browser draws its text with ClearType.
        root.item.look.lcd = true;
    }
    Some(root)
}

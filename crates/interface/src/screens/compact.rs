// <wtl> project: orca | file: crates/interface/src/screens/compact.rs | author: watchthelight </wtl>
//! The compact player (pod/Compact.svelte): the cover, what plays and who made it, one line on
//! how the Pod stands beside the mark that fills when the two players are held together, the
//! three playback controls and the other person. It stands on the artwork environment
//! (pod/Backdrop.svelte): the cover blurred and darkened over the whole window.
//!
//! The side of the window holds one of four faces in the same box: the player, the question
//! when somebody asks to join (the host's), the host's offer of the Pod (a guest's) and the
//! words at the end of a Pod. `Which::of` picks one from the view, and the shell keeps the
//! crossing of one into the next.

use orca_ui::anim::{Key, key};
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, hex, rgba, solid};

use super::pod::Cover;
use super::pod::art::{Prepared, backdrop_crossing};
use super::pod::lines;
use super::standby::over_reason;
use crate::controls::{Ui, mix};
use crate::pod::{PodView, match_digits};
use crate::sky::Painted;
use crate::theme::{Theme, radius, space, text};
use crate::transition::Effect;
use crate::widgets::{Button, CLEAR, Kind, avatar, avatar_face, button};

/// The words of the compact player (strings/pod.ts).
pub mod words {
    pub const COMPACT_PLAYER: &str = "Compact player";
    pub const FULL_WINDOW: &str = "Full window";
    pub const ALWAYS_ON_TOP: &str = "Always on top";
    pub const NOTHING_PLAYING: &str = "Nothing is playing";
    pub const PREVIOUS: &str = "Previous";
    pub const PLAY: &str = "Play";
    pub const PAUSE: &str = "Pause";
    pub const NEXT: &str = "Next";
    pub const IN_SYNC: &str = "In sync";
    pub const SYNCING: &str = "Syncing\u{2026}";
    pub const CONNECTED: &str = "Connected";
    pub const WAITING_FOR_FRIEND: &str = "Waiting for someone to join";
    pub const SAME_NUMBER_AT_FRIEND: &str = "Your friend sees the same number.";
    pub const ADMIT: &str = "Let in";
    pub const DECLINE: &str = "Decline";
    pub const HOME: &str = "Home";

    /// Whoever asks to join, by name (`wantsToJoin`).
    pub fn wants_to_join(name: &str) -> String {
        format!("{name} wants to join")
    }
}

pub mod keys {
    use super::{Key, key};
    pub const PREVIOUS: Key = key("compact.previous");
    pub const PLAY: Key = key("compact.play");
    pub const NEXT: Key = key("compact.next");
    pub const PIN: Key = key("compact.pin");
    pub const FULL: Key = key("compact.full");
    pub const CLOSE: Key = key("compact.close");
    pub const ADMIT: Key = key("compact.admit");
    pub const DECLINE: Key = key("compact.decline");
    pub const OFFER_ACCEPT: Key = key("compact.offer-accept");
    pub const OFFER_DECLINE: Key = key("compact.offer-decline");
    pub const HOME: Key = key("compact.home");
}

/// The colours of `[data-env="luminous"]` in styles/tokens.css: the artwork is the light and
/// the foreground is pale.
pub fn luminous(base: &Theme) -> Theme {
    let white = |a: f32| rgba(255, 255, 255, a);
    let pale = hex(0xf7f2e9);
    Theme {
        fg: pale,
        fg_soft: rgba(247, 242, 233, 0.85),
        rule: white(0.22),
        rule_soft: white(0.12),
        solid: hex(0xf4efe5),
        solid_hover: hex(0xffffff),
        solid_press: hex(0xe4dfd4),
        on_solid: hex(0x1f262a),
        wash: white(0.08),
        wash_strong: white(0.15),
        lift: white(0.06),
        lift_hover: white(0.12),
        panel: rgba(24, 29, 32, 0.5),
        menu: rgba(24, 29, 32, 1.0),
        shadow: rgba(0, 0, 0, 0.3),
        presence: hex(0xb9c4a6),
        spotify: pale,
        tidal: pale,
        youtube_music: pale,
        qobuz: pale,
        apple_music: pale,
        ..*base
    }
}

/// The test cover of "A distant horizon" (lab/art/horizon.svg), drawn into a box.
pub fn paint_horizon(canvas: &sk::Canvas, rect: sk::Rect) {
    canvas.save();
    canvas.translate((rect.left, rect.top));
    canvas.scale((rect.width() / 600.0, rect.height() / 600.0));
    let fill = |colour: u32, alpha: f32| {
        let mut c = hex(colour);
        c.a = alpha;
        let mut paint = sk::Paint::new(c, None);
        paint.set_anti_alias(true);
        paint
    };
    canvas.draw_rect(sk::Rect::from_xywh(0.0, 0.0, 600.0, 600.0), &fill(0x234f5c, 1.0));
    canvas.draw_rect(sk::Rect::from_xywh(0.0, 0.0, 600.0, 170.0), &fill(0x1b3f4d, 1.0));
    canvas.draw_rect(sk::Rect::from_xywh(0.0, 170.0, 600.0, 110.0), &fill(0x2f6670, 1.0));
    canvas.draw_rect(sk::Rect::from_xywh(0.0, 280.0, 600.0, 80.0), &fill(0x4f8a8b, 1.0));
    canvas.draw_circle((392.0, 360.0), 74.0, &fill(0xf1d7a2, 1.0));
    let path = |data: &str, colour: u32| {
        if let Some(path) = sk::Path::from_svg(data) {
            canvas.draw_path(&path, &fill(colour, 1.0));
        }
    };
    path("M0 360h600v240H0z", 0x1d4753);
    path("M0 360c60-46 118-58 176-30 52-44 110-52 170-12 70-50 150-54 254 0v42H0z", 0x2a5f68);
    path("M0 392c90-40 170-36 250-4 80-36 190-40 350 4v60H0z", 0x173a45);
    for (x, y, w) in [(336.0, 470.0, 112.0), (352.0, 496.0, 80.0), (368.0, 522.0, 48.0)] {
        canvas.draw_round_rect(sk::Rect::from_xywh(x, y, w, 6.0), 3.0, 3.0, &fill(0xf1d7a2, 0.55));
    }
    canvas.restore();
}

/// The cover as a picture of its own, 600 pixels square: what the page decodes.
fn horizon_image() -> Option<sk::Image> {
    thread_local! {
        static COVER: std::cell::OnceCell<Option<sk::Image>> = const { std::cell::OnceCell::new() };
    }
    COVER.with(|cover| {
        cover
            .get_or_init(|| {
                let mut surface = sk::surfaces::raster_n32_premul((600, 600))?;
                paint_horizon(surface.canvas(), sk::Rect::from_wh(600.0, 600.0));
                Some(surface.image_snapshot())
            })
            .clone()
    })
}

/// How the page samples when it draws a picture much smaller: bilinear and the nearest level
/// of the picture's mipmaps.
fn small() -> sk::SamplingOptions {
    sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest)
}

/// What the backdrop needs of a cover (lib/art.ts, `measure`): how far the blurred copy is
/// darkened and how far its colours are strengthened, from a copy 24 pixels square.
fn measure(image: &sk::Image) -> (f32, f32) {
    const SIDE: i32 = 24;
    let Some(mut surface) = sk::surfaces::raster_n32_premul((SIDE, SIDE)) else {
        return (0.75, 1.0);
    };
    let image = image.with_default_mipmaps().unwrap_or_else(|| image.clone());
    surface.canvas().draw_image_rect_with_sampling_options(
        &image,
        None,
        sk::Rect::from_wh(SIDE as f32, SIDE as f32),
        small(),
        &sk::Paint::default(),
    );
    let info =
        sk::ImageInfo::new((SIDE, SIDE), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; (SIDE * SIDE * 4) as usize];
    surface.read_pixels(&info, &mut pixels, (SIDE * 4) as usize, (0, 0));
    let linear = |v: u8| {
        let part = f32::from(v) / 255.0;
        if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    };
    let mut cells = Vec::new();
    let mut chroma = 0.0;
    for p in pixels.chunks(4) {
        cells.push(0.2126 * linear(p[0]) + 0.7152 * linear(p[1]) + 0.0722 * linear(p[2]));
        let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        chroma += f32::from(hi - lo) / 255.0;
    }
    cells.sort_by(|a, b| b.total_cmp(a));
    let top = ((cells.len() as f32 * 0.04).round() as usize).max(1);
    let light = cells[..top].iter().sum::<f32>() / top as f32;
    let wanted = if light <= 0.0 { 1.0 } else { (0.08 / light).powf(1.0 / 2.2) };
    let mean = chroma / cells.len() as f32;
    (wanted.clamp(0.3, 0.75), (1.2 - 0.7 * mean).clamp(0.85, 1.15))
}

/// The cover blurred small (lib/art.ts, `softCopy`): 40 pixels square, blurred by 4 of its
/// own, drawn with a margin of 8 and the middle kept.
fn soft_copy(image: &sk::Image) -> Option<sk::Image> {
    let mut surface = sk::surfaces::raster_n32_premul((40, 40))?;
    let image = image.with_default_mipmaps().unwrap_or_else(|| image.clone());
    let mut paint = sk::Paint::default();
    paint.set_image_filter(sk::image_filters::blur((4.0, 4.0), sk::TileMode::Decal, None, None));
    surface.canvas().draw_image_rect_with_sampling_options(
        &image,
        None,
        sk::Rect::from_xywh(-8.0, -8.0, 56.0, 56.0),
        small(),
        &paint,
    );
    Some(surface.image_snapshot())
}

/// The artwork environment of pod/Backdrop.svelte, over the whole window.
fn environment(canvas: &sk::Canvas, rect: sk::Rect, ground: [u8; 3]) {
    let ground = rgba(ground[0], ground[1], ground[2], 1.0);
    canvas.draw_rect(rect, &sk::Paint::new(ground, None));
    if let Some(cover) = horizon_image()
        && let Some(soft) = soft_copy(&cover)
    {
        let (brightness, saturation) = measure(&cover);
        // The picture is drawn 24 percent larger than the window, covering its box.
        let (w, h) = (rect.width() * 1.24, rect.height() * 1.24);
        let boxed = sk::Rect::from_xywh(
            rect.left - rect.width() * 0.12,
            rect.top - rect.height() * 0.12,
            w,
            h,
        );
        let side = w.max(h);
        let drawn = sk::Rect::from_xywh(
            boxed.left + (w - side) / 2.0,
            boxed.top + (h - side) / 2.0,
            side,
            side,
        );
        // filter: blur(--art-blur) brightness() saturate(): the blur is 1.6 percent of the
        // window's longer side, 16 to 40 pixels.
        let blur = (rect.width().max(rect.height()) * 0.016).clamp(16.0, 40.0);
        let s = saturation;
        #[rustfmt::skip]
        let matrix = sk::ColorMatrix::new(
            brightness * (0.213 + 0.787 * s), brightness * (0.715 - 0.715 * s), brightness * (0.072 - 0.072 * s), 0.0, 0.0,
            brightness * (0.213 - 0.213 * s), brightness * (0.715 + 0.285 * s), brightness * (0.072 - 0.072 * s), 0.0, 0.0,
            brightness * (0.213 - 0.213 * s), brightness * (0.715 - 0.715 * s), brightness * (0.072 + 0.928 * s), 0.0, 0.0,
            0.0, 0.0, 0.0, 1.0, 0.0,
        );
        let blurred = sk::image_filters::blur((blur, blur), sk::TileMode::Decal, None, None);
        let filter = sk::image_filters::color_filter(
            sk::color_filters::matrix(&matrix, None),
            blurred,
            None,
        );
        let mut paint = sk::Paint::default();
        paint.set_image_filter(filter);
        canvas.save();
        canvas.clip_rect(rect, None, false);
        canvas.draw_image_rect_with_sampling_options(
            &soft,
            None,
            drawn,
            sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::None),
            &paint,
        );
        canvas.restore();
    }
    // A little more depth toward the lower edge, where the small text is.
    let colours = [sk::Color4f::new(0.0, 0.0, 0.0, 0.06), sk::Color4f::new(0.0, 0.0, 0.0, 0.22)];
    let gradient = sk::gradient::Gradient::new(
        sk::gradient::Colors::new(&colours, None, sk::TileMode::Clamp, None),
        sk::gradient::Interpolation::default(),
    );
    let mut paint = sk::Paint::default();
    paint.set_shader(sk::gradient::shaders::linear_gradient(
        ((rect.left, rect.top), (rect.left, rect.bottom)),
        &gradient,
        None,
    ));
    canvas.draw_rect(rect, &paint);
}

/// Whether the players of everyone in the Pod are held together (lib/standing.ts,
/// `heldTogether`), from the telemetry the engine writes.
fn held(view: &PodView, telemetry: &serde_json::Value) -> Option<bool> {
    if view.stage != "open" {
        return None;
    }
    let others: Vec<_> =
        view.host.iter().chain(view.guests.iter()).filter(|person| person.id != view.you).collect();
    if others.is_empty() || others.iter().any(|person| person.presence != "here") {
        return None;
    }
    if telemetry["clock"]["stale"].as_bool() == Some(true) {
        return None;
    }
    let lock = |v: &serde_json::Value| v.as_str().map(str::to_string);
    let is_held = |l: &str| l == "locked" || l == "cooldown";
    let is_settling = |l: &str| matches!(l, "acquiring" | "correcting" | "stabilizing" | "holding");
    let mine = lock(&telemetry["mine"]["lock"])?;
    let theirs: Vec<Option<String>> = if view.role == "guest" {
        vec![lock(&telemetry["theirs"]["lock"])]
    } else {
        others
            .iter()
            .map(|person| {
                telemetry["others"]
                    .as_array()
                    .and_then(|list| {
                        list.iter().find(|s| s["who"].as_u64() == Some(u64::from(person.id)))
                    })
                    .and_then(|s| lock(&s["status"]["lock"]))
            })
            .collect()
    };
    if is_held(&mine) && theirs.iter().all(|l| l.as_deref().is_none_or(is_held)) {
        return Some(true);
    }
    if is_settling(&mine) || theirs.iter().any(|l| l.as_deref().is_some_and(is_settling)) {
        return Some(false);
    }
    None
}

/// The line under the track: how the Pod stands, and whether the mark is filled.
pub fn standing(view: &PodView, telemetry: &serde_json::Value) -> (&'static str, bool) {
    match held(view, telemetry) {
        Some(true) => (words::IN_SYNC, true),
        Some(false) => (words::SYNCING, false),
        None => (words::CONNECTED, false),
    }
}

/// The step buttons: `.icon-button.compact__step`, 28 by 28 with a 16 pixel icon.
fn step(
    ui: &mut Ui,
    key: Key,
    name: &'static str,
    icon: Icon,
    label: &str,
    off: Option<&str>,
) -> Node {
    let tip = off.unwrap_or(label).to_owned();
    let off = off.is_some();
    let theme = ui.theme;
    let state = ui.state(key);
    Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(28.0), height: length(28.0) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(name)
    .title(tip)
    .key(key)
    .access(accesskit::Role::Button, label)
    .look(Look {
        ground: Some(solid(mix(
            mix(CLEAR, theme.wash, state.hover),
            theme.wash_strong,
            state.press,
        ))),
        corners: Corners::orca(radius::ROW),
        scale: state.scale,
        opacity: if off { 0.45 } else { 1.0 },
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .child(Node::icon(icon, 16.0, theme.fg))
}

/// A disc smoothed by coverage, as the browser draws one that has a layer of its own.
fn disc(canvas: &sk::Canvas, rect: sk::Rect, colour: sk::Color4f) {
    orca_ui::layer::coverage(canvas, rect, |canvas| {
        let mut paint = sk::Paint::new(colour, None);
        paint.set_anti_alias(true);
        canvas.draw_circle(rect.center(), rect.width() / 2.0, &paint);
    });
}

/// `.compact__play`: the one filled control, a disc.
fn play(ui: &mut Ui, going: bool, off_why: Option<&str>) -> Node {
    let theme = ui.theme;
    let off = off_why.is_some();
    let state = ui.play_state(keys::PLAY);
    let ground = if off {
        theme.solid
    } else {
        mix(mix(theme.solid, theme.solid_hover, state.hover), theme.solid_press, state.press)
    };
    let (icon, label) = if going { (Icon::Pause, words::PAUSE) } else { (Icon::Play, words::PLAY) };
    Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(32.0), height: length(32.0) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("play")
    .title(off_why.unwrap_or(label))
    .key(keys::PLAY)
    .access(accesskit::Role::Button, label)
    .look(Look {
        scale: if off { 1.0 } else { state.scale },
        opacity: if off { 0.45 } else { 1.0 },
        outline: ui.focus_ring(state),
        corners: Corners::Round(16.0),
        ..Look::default()
    })
    // A disc is drawn smoothed by coverage, not by samples.
    .with(Box::new(move |canvas, rect| disc(canvas, rect, ground)))
    .child(Node::icon(icon, 16.0, theme.on_solid))
}

/// A control of the window that the compact player brings itself: 26 by 24, a 16 pixel icon.
fn cap(ui: &mut Ui, key: Key, name: &'static str, icon: Icon, label: &str, on: bool) -> Node {
    let theme = ui.theme;
    let state = ui.state(key);
    let ink = if key == keys::PIN {
        if on || ui.frame.hovered == Some(key) { theme.fg } else { theme.fg_soft }
    } else {
        mix(theme.fg_soft, theme.fg, state.hover)
    };
    let node = Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(26.0), height: length(24.0) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(name)
    .title(label)
    .key(key)
    .access(accesskit::Role::Button, label)
    .look(Look {
        ground: Some(solid(mix(
            mix(CLEAR, theme.wash, state.hover),
            theme.wash_strong,
            state.press,
        ))),
        corners: Corners::orca(radius::ROW),
        scale: state.scale,
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .child(Node::icon(icon, 16.0, ink));
    // Always on top is a switch (`aria-pressed`); the other two are plain buttons.
    if key == keys::PIN { node.toggled(on) } else { node }
}

/// What the compact player draws its cover and its environment from.
#[derive(Clone, Debug)]
pub enum Art {
    /// The laboratory's test cover, the horizon, drawn in both places.
    Lab,
    /// The cover of the track that plays, and the picture behind the window while it gives way
    /// to the next (behind, in front, how far the front has come). Either may be missing: a
    /// track with no cover leaves the tile bare and the sky as the environment.
    Live { cover: Option<Cover>, environment: Option<(Option<Prepared>, Prepared, f32)> },
}

/// What the side of the window shows: the player, a question to let somebody in, the host's
/// offer of the Pod, or the Pod's end (`{#key}` in pod/Compact.svelte). One takes the other's
/// place in the same box, the two crossing once. What a face says is kept in it, so that one
/// that is leaving is drawn as it was.
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    Player,
    Asks { name: String, digits: String },
    Offer { host: String },
    Over(&'static str),
}

impl Which {
    /// What the view puts on show: the end first, then somebody at the door (the host's),
    /// then the offer made to this side, else the player.
    pub fn of(view: &PodView) -> Which {
        if let Some(reason) = over_reason(view) {
            return Which::Over(reason);
        }
        if view.role == "host"
            && let Some(asking) = &view.asking
        {
            return Which::Asks {
                name: asking.name.clone(),
                digits: match_digits(asking.match_number),
            };
        }
        if view.role == "guest"
            && view.offer == Some(view.you)
            && let Some(host) = &view.host
        {
            return Which::Offer { host: host.name.clone() };
        }
        Which::Player
    }

    /// Which face it is, for the faces to cross by.
    pub fn id(&self) -> u64 {
        match self {
            Which::Player => 0,
            Which::Asks { .. } => 1,
            Which::Offer { .. } => 2,
            Which::Over(_) => 3,
        }
    }
}

/// What the side needs of the shell: the faces on show with how far each is there, 0 to 1,
/// oldest first; a line that did not work, in words; and whether an accepted offer awaits its
/// answer (`accepting`).
#[derive(Clone, Debug)]
pub struct Feel<'a> {
    pub faces: &'a [(Which, f32)],
    pub notice: Option<&'a str>,
    pub accepting: bool,
}

/// `.compact__word`: a button of the compact player, 28 high with the small strong type.
fn word(ui: &mut Ui, kind: Kind, key: Key, name: &'static str, label: &str, off: bool) -> Node {
    let mut b = Button::new(key, name, kind, label).disabled(off);
    b.height = 28.0;
    b.pad = Some(space::S3);
    b.style = text::META.weight(600.0);
    button(ui, b)
}

/// `.compact__which`: what is said above and the row of buttons under it.
fn cell(names: Node, foot: Node) -> Node {
    Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![minmax(zero(), fr(1.0)), auto()],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: length(0.0), height: length(0.0) },
        ..Style::default()
    })
    .name("which")
    .children([names, foot])
}

/// `.compact__foot--words`: the buttons from the start, 8 apart, in a row 32 high.
fn words_foot(buttons: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::FLEX_START,
        gap: Size { width: length(space::S2), height: zero() },
        size: Size { width: auto(), height: length(32.0) },
        ..Style::default()
    })
    .name("foot")
    .children(buttons)
}

/// `.compact__names`: lines stacked from the top.
fn names_of(lines: Vec<Node>) -> Node {
    Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        align_content: AlignContent::START,
        min_size: Size { width: length(0.0), height: auto() },
        ..Style::default()
    })
    .name("names")
    .children(lines)
}

/// `.compact__asks`: the strong line that says who asks or what is offered, cut with an
/// ellipsis, and the same words as its tooltip.
fn asks_line(ui: &Ui, said: &str, tip: &str) -> Node {
    Node::ellipsis(said, ui.fonts, text::STRONG, ui.theme.fg).title(tip)
}

/// `.compact__under`: the small soft line under it.
fn under_line(ui: &Ui, said: &str) -> Node {
    Node::paragraph(said, text::META, ui.theme.fg_soft, orca_ui::tree::Align::Start)
}

/// Somebody asks to come in: the name, the number both sides compare, and the answer.
fn asks_face(ui: &mut Ui, name: &str, digits: &str, notice: Option<&str>) -> Node {
    let said = words::wants_to_join(name);
    // `.compact__digits`: code type, tabular figures, letters 0.24 em apart.
    let style = text::CODE_SMALL.tabular().spacing(text::CODE_SMALL.size * 0.24);
    let number = Node::text(ui.fonts.shape(digits, &style), style.line, ui.theme.fg);
    let names = names_of(vec![
        asks_line(ui, &said, &said).access(accesskit::Role::Group, &said),
        number,
        under_line(ui, notice.unwrap_or(words::SAME_NUMBER_AT_FRIEND)),
    ]);
    let foot = words_foot(vec![
        word(ui, Kind::Solid, keys::ADMIT, "admit", words::ADMIT, false),
        word(ui, Kind::Line, keys::DECLINE, "decline", words::DECLINE, false),
    ]);
    cell(names, foot)
}

/// The host offers this side the Pod (2.5.5): the question takes the player's place.
fn offer_face(ui: &mut Ui, view: &PodView, host: &str, feel: &Feel) -> Node {
    let tip = lines::offer_to_you(host);
    let said = if feel.accepting { lines::OFFER_STARTING.to_owned() } else { tip.clone() };
    let names = names_of(vec![
        asks_line(ui, &said, &tip).access(accesskit::Role::Group, &tip),
        under_line(ui, feel.notice.unwrap_or(lines::OFFER_ACCEPT_HINT)),
    ]);
    let tip_accept = if view.can_host { lines::OFFER_ACCEPT_HINT } else { lines::OFFER_CANT_HOST };
    let accept = word(
        ui,
        Kind::Solid,
        keys::OFFER_ACCEPT,
        "accept",
        lines::OFFER_ACCEPT,
        feel.accepting || !view.can_host,
    )
    .title(tip_accept);
    let decline = word(
        ui,
        Kind::Line,
        keys::OFFER_DECLINE,
        "decline-offer",
        lines::OFFER_DECLINE,
        feel.accepting,
    );
    cell(names, words_foot(vec![accept, decline]))
}

/// The Pod is over: why, and the way on.
fn over_face(ui: &mut Ui, reason: &str) -> Node {
    // `.compact__reason`: at most four lines, the last cut with an ellipsis.
    let why = Node::paragraph(reason, text::BODY, ui.theme.fg, orca_ui::tree::Align::Start)
        .clamped(4)
        .access(accesskit::Role::Status, reason);
    let foot = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        size: Size { width: auto(), height: length(32.0) },
        ..Style::default()
    })
    .name("foot")
    .child(word(ui, Kind::Line, keys::HOME, "home", words::HOME, false));
    cell(why, foot)
}

/// The faces on show in one cell: while two cross, neither pushes the other, and the one that
/// is leaving cannot be pressed (`transition:body`, linear over the state time).
fn crossing(ui: &mut Ui, view: &PodView, telemetry: &serde_json::Value, feel: &Feel) -> Node {
    let last = feel.faces.len().saturating_sub(1);
    let mut bodies = Vec::new();
    for (at, (face, t)) in feel.faces.iter().enumerate() {
        let notice = if at == last { feel.notice } else { None };
        let body = match face {
            Which::Player => player(ui, view, telemetry, notice),
            Which::Asks { name, digits } => asks_face(ui, name, digits, notice),
            Which::Offer { host } => offer_face(ui, view, host, feel),
            Which::Over(reason) => over_face(ui, reason),
        };
        let mut body = Effect::fade(*t).apply(body);
        if at != last {
            body.item.inert = true;
        }
        body.style.grid_row = line(1);
        body.style.grid_column = line(1);
        bodies.push(body);
    }
    Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![minmax(zero(), fr(1.0))],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: length(0.0), height: length(0.0) },
        ..Style::default()
    })
    .name("faces")
    .children(bodies)
}

/// The player's own body: what plays and how the Pod stands, the three controls and the other
/// person (`.compact__which` with the player in it). `notice` takes the place of the line
/// under the track, without its dot, for as long as it is worth reading.
fn player(
    ui: &mut Ui,
    view: &PodView,
    telemetry: &serde_json::Value,
    notice: Option<&str>,
) -> Node {
    let theme = ui.theme;
    let fonts = ui.fonts;
    let item = view.queue.current.as_ref();
    let phase = view.playback.timeline.state.as_str();
    let going = phase == "playing" || phase == "preparing";
    let (says, settled) = standing(view, telemetry);
    let says = notice.unwrap_or(says);
    let settled = settled && notice.is_none();
    let title = match item {
        Some(item) => Node::ellipsis(item.track.title.clone(), fonts, text::LABEL, theme.fg)
            .title(item.track.title.clone()),
        None => Node::ellipsis(words::NOTHING_PLAYING, fonts, text::LABEL, theme.fg_soft),
    };
    let mut names = vec![title];
    if let Some(item) = item {
        let by = item.track.artists.join(", ");
        names.push(Node::ellipsis(by.clone(), fonts, text::META, theme.fg_soft).title(by));
    }
    // `.compact__line`: a flex row aligned on the text's baseline; the dot's baseline is its
    // bottom edge.
    let says_shaped = fonts.shape(says, &text::META);
    let baseline = says_shaped.baseline(0.0, text::META.line);
    let presence = theme.presence;
    let soft = theme.fg_soft;
    let dot = Node::drawing(
        7.0,
        7.0,
        Box::new(move |canvas, rect| {
            orca_ui::layer::coverage(canvas, rect, |canvas| {
                let mut paint = sk::Paint::new(if settled { presence } else { soft }, None);
                paint.set_anti_alias(true);
                if settled {
                    canvas.draw_circle(rect.center(), 3.5, &paint);
                } else {
                    paint.set_style(sk::PaintStyle::Stroke);
                    paint.set_stroke_width(1.0);
                    canvas.draw_circle(rect.center(), 3.0, &paint);
                }
            });
        }),
    );
    // `.compact__says`: up to two lines, beside the dot and shrinking with the row.
    let mut says_node =
        Node::paragraph(says, text::META, theme.fg_soft, orca_ui::tree::Align::Start).clamped(2);
    says_node.style.size.width = auto();
    says_node.style.min_size.width = length(0.0);
    says_node.style.flex_shrink = 1.0;
    let mut dot = dot;
    dot.style.margin.top = length((baseline - 7.0).max(0.0));
    let line = Node::new(Style {
        display: Display::Flex,
        gap: Size { width: length(6.0), height: zero() },
        margin: Rect { top: length(6.0), ..Rect::zero() },
        ..Style::default()
    })
    .name("line")
    .title(says)
    .access(accesskit::Role::Status, says)
    .live(orca_ui::tree::Live::Polite)
    .children(if notice.is_some() { vec![says_node] } else { vec![dot, says_node] });
    names.push(line);
    let names = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        align_content: AlignContent::START,
        min_size: Size { width: length(0.0), height: auto() },
        ..Style::default()
    })
    .name("names")
    .children(names);

    let off = super::pod::standing::steer_off(view);
    let transport = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S1), height: zero() },
        margin: Rect { left: length(-6.0), ..Rect::zero() },
        ..Style::default()
    })
    .name("transport")
    .children([
        step(ui, keys::PREVIOUS, "previous", Icon::Previous, words::PREVIOUS, off),
        play(ui, going, off),
        step(ui, keys::NEXT, "next", Icon::Next, words::NEXT, off),
    ]);
    let friend = view.host.iter().chain(view.guests.iter()).find(|person| person.id != view.you);
    let mut foot = vec![transport];
    if let Some(other) = friend {
        let away = other.presence != "here";
        let face = view.faces.of(other.id);
        // Called with or without a picture, so that one that comes later fades in.
        let picture = avatar_face(
            ui,
            &format!("seat-{}", other.id),
            &other.name,
            other.avatar.hue,
            24.0,
            face,
            away,
            !away,
        );
        if face.is_some() {
            foot.push(picture.title(other.name.clone()));
        } else {
            let mut disc_node = avatar(ui, Some(&other.name), other.avatar.hue, 24.0, away)
                .title(other.name.clone());
            // The disc is smoothed by coverage like the play button's.
            disc_node.item.look.ground = None;
            let [r, g, b] = crate::sky::oklch(0.73, 0.045, other.avatar.hue);
            let colour = rgba(r, g, b, 1.0);
            disc_node = disc_node.with(Box::new(move |canvas, rect| disc(canvas, rect, colour)));
            foot.push(disc_node);
        }
    } else if view.role == "host" {
        foot.push(avatar(ui, None, 0.0, 24.0, false).title(words::WAITING_FOR_FRIEND));
    }
    let foot = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::SPACE_BETWEEN,
        size: Size { width: auto(), height: length(32.0) },
        ..Style::default()
    })
    .name("foot")
    .children(foot);

    Node::new(Style {
        display: Display::Grid,
        grid_template_rows: vec![minmax(zero(), fr(1.0)), auto()],
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: length(0.0), height: length(0.0) },
        ..Style::default()
    })
    .name("which")
    .children([names, foot])
}

/// The compact player in a window: the artwork environment behind, the cover, and the side.
pub fn compact(
    ui: &mut Ui,
    painted: &Painted,
    view: &PodView,
    telemetry: &serde_json::Value,
    on_top: bool,
    art: Art,
    feel: &Feel,
) -> Node {
    let theme = ui.theme;
    let (width, height) = ui.frame.size;

    let ground = painted.ground;
    let (backdrop, picture) = match art {
        Art::Lab => (
            Node::new(Style {
                position: Position::Absolute,
                inset: Rect::length(0.0),
                ..Style::default()
            })
            .name("environment")
            .with(Box::new(move |canvas, rect| environment(canvas, rect, ground))),
            Some(Cover::new(paint_horizon)),
        ),
        Art::Live { cover, environment } => {
            let under = rgba(ground[0], ground[1], ground[2], 1.0);
            let node = match environment {
                Some((behind, front, t)) => backdrop_crossing(front, behind, t, under),
                // Without artwork the window stands on the sky, as it does under any screen.
                None => {
                    let _ = under;
                    let sky = painted.clone();
                    Node::new(Style {
                        position: Position::Absolute,
                        inset: Rect::length(0.0),
                        ..Style::default()
                    })
                    .with(Box::new(move |canvas, rect| {
                        crate::chrome::paint_ground(canvas, rect, &sky);
                    }))
                }
            };
            (node.name("environment"), cover)
        }
    };

    // `.compact__art`: a grid that centers what it holds, which is the picture of whoever asks
    // to join while nothing plays.
    let mut art = Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(height), height: length(height) },
        ..Style::default()
    })
    .name("cover")
    .look(Look { ground: Some(solid(theme.wash_strong)), ..Look::default() });
    if let Some(picture) = picture {
        art = art.with(Box::new(move |canvas, rect| {
            orca_ui::layer::coverage(canvas, rect, |canvas| picture.draw(canvas, rect));
        }));
    }
    if view.role == "host"
        && view.queue.current.is_none()
        && let Some(asking) = &view.asking
    {
        art = art.child(avatar(ui, Some(&asking.name), asking.avatar.hue, 56.0, true));
    }

    let which = crossing(ui, view, telemetry, feel);
    let caps = Node::new(Style {
        position: Position::Absolute,
        inset: Rect {
            top: length(space::S1),
            right: length(space::S1),
            left: auto(),
            bottom: auto(),
        },
        display: Display::Flex,
        ..Style::default()
    })
    .name("window")
    .children([
        cap(
            ui,
            keys::PIN,
            "pin",
            if on_top { Icon::PinOn } else { Icon::Pin },
            words::ALWAYS_ON_TOP,
            on_top,
        ),
        cap(ui, keys::FULL, "full", Icon::Expand, words::FULL_WINDOW, false),
        cap(ui, keys::CLOSE, "close", Icon::X, crate::strings::chrome::CLOSE, false),
    ]);

    let side = Node::new(Style {
        position: Position::Relative,
        display: Display::Grid,
        grid_template_columns: vec![minmax(zero(), fr(1.0))],
        grid_template_rows: vec![minmax(zero(), fr(1.0))],
        min_size: Size { width: length(0.0), height: length(0.0) },
        padding: Rect {
            left: length(14.0),
            right: length(space::S3),
            top: length(30.0),
            bottom: length(space::S3),
        },
        ..Style::default()
    })
    .name("side")
    .children([which, caps]);

    let section = Node::new(Style {
        display: Display::Grid,
        grid_template_columns: vec![length(height), minmax(zero(), fr(1.0))],
        grid_template_rows: vec![fr(1.0)],
        size: Size { width: length(width), height: length(height) },
        ..Style::default()
    })
    .name("compact")
    .drag()
    .access(accesskit::Role::Group, words::COMPACT_PLAYER)
    .children([art, side]);

    Node::new(Style {
        display: Display::Grid,
        size: Size { width: percent(1.0), height: percent(1.0) },
        ..Style::default()
    })
    .name("app")
    .children([backdrop, section])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::fixture;

    #[test]
    fn the_side_shows_the_end_first_then_the_asking_then_the_offer() {
        assert_eq!(Which::of(&fixture("playing")), Which::Player);
        let asking = fixture("host-asking");
        assert!(matches!(Which::of(&asking), Which::Asks { .. }));
        let mut guest = fixture("playing-guest");
        guest.offer = Some(guest.you);
        assert!(matches!(Which::of(&guest), Which::Offer { .. }));
        // The Pod's end takes the box whatever else is on the view.
        let mut over = fixture("over-ended");
        over.offer = Some(over.you);
        assert!(matches!(Which::of(&over), Which::Over(_)));
        // An offer to another seat is not this side's to answer.
        let mut other = fixture("playing-guest");
        other.offer = Some(other.you.wrapping_add(1));
        assert_eq!(Which::of(&other), Which::Player);
    }

    #[test]
    fn each_face_has_its_own_id_to_cross_by() {
        let faces = [
            Which::Player,
            Which::Asks { name: String::new(), digits: String::new() },
            Which::Offer { host: String::new() },
            Which::Over(""),
        ];
        let ids: Vec<u64> = faces.iter().map(Which::id).collect();
        assert_eq!(ids, [0, 1, 2, 3]);
    }

    #[test]
    fn the_words_are_those_of_the_page() {
        assert_eq!(words::wants_to_join("Ana"), "Ana wants to join");
        assert_eq!((words::ADMIT, words::DECLINE), ("Let in", "Decline"));
    }
}

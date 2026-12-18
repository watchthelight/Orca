// <wtl> project: orca | file: crates/interface/src/widgets.rs | author: watchthelight </wtl>
//! The controls of styles/ui.css that every screen uses: the buttons in their kinds, the icon
//! button, the note, and the centered column of the small screens (`.middle`).

use orca_ui::anim::Key;
use orca_ui::icon::Icon;
use orca_ui::sk;
use orca_ui::text::Style as TextStyle;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Corners, Look, Node, solid};

use crate::controls::{Ui, mix};
use crate::theme::{BAR_HEIGHT, radius, space, text};

pub const CLEAR: sk::Color4f = sk::Color4f::new(0.0, 0.0, 0.0, 0.0);

/// The kinds of `.button`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `.button--solid`: the one thing to do.
    Solid,
    /// `.button--line`: outlined, on a faint lift.
    Line,
    /// `.button--quiet`: sits in the text, soft until pointed at.
    Quiet,
}

/// What a button holds and how it stands.
#[derive(Clone, Debug)]
pub struct Button<'w> {
    pub key: Key,
    pub name: &'static str,
    pub kind: Kind,
    pub words: &'w str,
    pub icon: Option<Icon>,
    /// `disabled`: drawn at 45 percent and deaf to the pointer.
    pub disabled: bool,
    /// The text style; `.button` is the strong one, `.middle__action` the action one.
    pub style: TextStyle,
    pub height: f32,
    /// The design radius before Orca's corners make it larger.
    pub radius: f32,
    /// Stretches across its column (`width: 100%` or a grid's stretch).
    pub wide: bool,
    /// The padding left and right where a rule gives another than the kind's.
    pub pad: Option<f32>,
    /// The quiet kind in the full ink at rest, where a rule says `color: var(--fg)`.
    pub strong: bool,
}

impl<'w> Button<'w> {
    pub fn new(key: Key, name: &'static str, kind: Kind, words: &'w str) -> Self {
        let (style, height, radius) = match kind {
            Kind::Quiet => (text::BODY, 32.0, radius::ROW),
            _ => (text::STRONG, 36.0, radius::CONTROL),
        };
        Self {
            key,
            name,
            kind,
            words,
            icon: None,
            disabled: false,
            style,
            height,
            radius,
            wide: false,
            pad: None,
            strong: false,
        }
    }

    /// The large button at the foot of a small screen (`.middle__action`).
    pub fn action(mut self) -> Self {
        self.style = text::ACTION;
        self.height = 48.0;
        self.radius = 12.0;
        self.wide = true;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
}

/// A `.button` as a box.
pub fn button(ui: &mut Ui, b: Button) -> Node {
    let theme = ui.theme;
    let state = ui.state(b.key);
    let hovered = ui.frame.hovered == Some(b.key) && !b.disabled;
    let (rest, hover, press, ink, border) = match b.kind {
        Kind::Solid => (theme.solid, theme.solid_hover, theme.solid_press, theme.on_solid, CLEAR),
        Kind::Line => (theme.lift, theme.lift_hover, theme.wash_strong, theme.fg, theme.rule),
        Kind::Quiet => (
            CLEAR,
            theme.wash,
            theme.wash_strong,
            if hovered || b.strong { theme.fg } else { theme.fg_soft },
            CLEAR,
        ),
    };
    let padding = b.pad.unwrap_or(if b.kind == Kind::Quiet { space::S2 } else { space::S4 });
    let mut children = Vec::new();
    if let Some(icon) = b.icon {
        children.push(Node::icon(icon, if b.kind == Kind::Quiet { 18.0 } else { 20.0 }, ink));
    }
    children.push(Node::text(ui.fonts.shape(b.words, &b.style), b.style.line, ink));
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        justify_content: JustifyContent::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        size: Size { width: if b.wide { percent(1.0) } else { auto() }, height: length(b.height) },
        padding: Rect {
            left: length(padding),
            right: length(padding),
            top: zero(),
            bottom: zero(),
        },
        border: Rect::length(1.0),
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(b.name)
    .key(b.key)
    .disabled(b.disabled)
    .access(accesskit::Role::Button, b.words)
    .look(Look {
        ground: Some(solid(mix(mix(rest, hover, state.hover), press, state.press))),
        border: Some((1.0, border)),
        corners: Corners::orca(b.radius),
        scale: if b.disabled { 1.0 } else { state.scale },
        opacity: if b.disabled { 0.45 } else { 1.0 },
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .children(children)
}

/// A control that is only an icon (`.icon-button`): 32 pixels, its name for a screen reader.
pub fn icon_button(ui: &mut Ui, key: Key, name: &'static str, icon: Icon, label: &str) -> Node {
    sized_icon_button(ui, key, name, icon, label, 20.0)
}

pub(crate) fn sized_icon_button(
    ui: &mut Ui,
    key: Key,
    name: &'static str,
    icon: Icon,
    label: &str,
    size: f32,
) -> Node {
    let theme = ui.theme;
    let state = ui.state(key);
    let ink = mix(theme.fg_soft, theme.fg, state.hover);
    Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(32.0), height: length(32.0) },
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
    .child(Node::icon(icon, size, ink))
}

/// The hidden line that says a Pod is connecting (`<p class="sr" role="status">`): no size, and
/// words only while it waits.
pub fn connecting_line(waiting: bool, said: &str) -> Node {
    Node::new(Style {
        position: Position::Absolute,
        size: Size { width: length(0.0), height: length(0.0) },
        ..Style::default()
    })
    .name("connecting")
    .access(accesskit::Role::Status, if waiting { said } else { "" })
    .live(orca_ui::tree::Live::Polite)
}

/// A `.note`: small soft words that break into lines.
pub fn note(ui: &Ui, words: &str) -> Node {
    Node::paragraph(words, text::META, ui.theme.fg_soft, Align::Start)
}

/// `.middle`: the screen with one column in its middle, clear of the title bar's height.
pub fn middle(column: Node) -> Node {
    Node::new(Style {
        position: Position::Relative,
        size: Size { width: percent(1.0), height: percent(1.0) },
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        padding: Rect { bottom: length(BAR_HEIGHT), ..Rect::zero() },
        ..Style::default()
    })
    .name("middle")
    .child(column)
}

/// `.middle__column`: 320 pixels, its rows 16 apart.
pub fn column(rows: Vec<Node>) -> Node {
    Node::new(Style {
        size: Size { width: length(320.0), height: auto() },
        display: Display::Grid,
        gap: Size { width: zero(), height: length(space::S4) },
        ..Style::default()
    })
    .name("column")
    .children(rows)
}

/// `.middle__head`: the way back hanging in the margin, the title beside it, and anything
/// after.
pub fn head(ui: &mut Ui, back: Key, back_label: &str, title: &str, after: Vec<Node>) -> Node {
    let mut row = vec![
        icon_button(ui, back, "back", Icon::ArrowLeft, back_label),
        Node::text(ui.fonts.shape(title, &text::HEADING), text::HEADING.line, ui.theme.fg),
    ];
    row.extend(after);
    Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        margin: Rect {
            left: length(-(32.0 + space::S2)),
            right: zero(),
            top: zero(),
            bottom: zero(),
        },
        ..Style::default()
    })
    .name("head")
    .children(row)
}

/// A person's disc (ui/Avatar.svelte): their initial on a soft colour of their hue, or, for a
/// seat nobody sits in, a dashed ring with a plus. `away` is a person whose connection is down.
pub fn avatar(ui: &Ui, name: Option<&str>, hue: f64, size: f32, away: bool) -> Node {
    avatar_with(ui, name, hue, size, away, !away)
}

/// The same with the letter's smoothing named. The browser gives the letter ClearType's colour
/// fringes in some places (the invitation's seats, the rows of the friends list that stand in
/// a corner of their own) and plain gray in others (Settings, a request's row, a seat that is
/// away); `lcd` says which. Why it differs between rows is not known.
/// A person's disc with their picture in it when they keep one (`Avatar.svelte`, `picture`):
/// the picture fills the disc, cropped about its middle (`object-fit: cover`). Without one it
/// is the letter's disc, smoothed as the friends list has it.
pub fn avatar_picture(
    ui: &mut Ui,
    id: &str,
    name: &str,
    hue: f64,
    size: f32,
    picture: Option<&sk::Image>,
) -> Node {
    avatar_face(ui, id, name, hue, size, picture, false, false)
}

/// What one avatar showed last frame, for the change to cross-fade from.
struct Shown {
    /// The picture that is on show now (or is fading in).
    now: Option<sk::Image>,
    /// The picture it replaced, kept whole under the new one until that has come in.
    before: Option<sk::Image>,
}

thread_local! {
    /// What each avatar of the window showed last, by the hash of its id. The picture of an
    /// avatar changes with a person's choice and, for somebody who keeps Liminal's front as
    /// their picture, as the front changes: the change is a cross-fade of the old into the new
    /// (`motion::duration::STATE`, linear, no movement), where it used to be a cut.
    static SHOWN: std::cell::RefCell<std::collections::HashMap<u64, Shown>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Lets go of what every avatar showed last frame, so that the next frame has nothing to fade
/// from. For a test that draws one view after another on one thread; the program never needs it.
pub fn forget_shown() {
    SHOWN.with(|all| all.borrow_mut().clear());
}

/// The circle a picture fills: cropped about its middle (`object-fit: cover`).
fn face_node(image: sk::Image, size: f32) -> Node {
    let mut face = Node::drawing(
        size,
        size,
        Box::new(move |canvas, rect| {
            let (w, h) = (image.width() as f32, image.height() as f32);
            let side = w.min(h);
            let from = sk::Rect::from_xywh((w - side) / 2.0, (h - side) / 2.0, side, side);
            canvas.save();
            canvas.clip_rrect(sk::RRect::new_oval(rect), sk::ClipOp::Intersect, true);
            let mut paint = sk::Paint::default();
            paint.set_anti_alias(true);
            canvas.draw_image_rect_with_sampling_options(
                &image,
                Some((&from, sk::canvas::SrcRectConstraint::Strict)),
                rect,
                sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Linear),
                &paint,
            );
            canvas.restore();
        }),
    )
    .name("avatar-picture");
    face.style.position = Position::Absolute;
    face.style.inset = Rect { left: zero(), top: zero(), right: auto(), bottom: auto() };
    face
}

/// The pictures an avatar has this frame once `picture` is taken in: the one it had before,
/// while that is still under the new one, the one it has now, and whether `picture` is not the
/// one of last frame. `faded_in` lets the old one go.
type Taken = (Option<sk::Image>, Option<sk::Image>, bool);

fn shown_now(at: u64, picture: Option<&sk::Image>, faded_in: bool) -> Taken {
    SHOWN.with(|all| {
        let mut all = all.borrow_mut();
        let entry = all.entry(at).or_insert_with(|| Shown { now: picture.cloned(), before: None });
        let same =
            entry.now.as_ref().map(sk::Image::unique_id) == picture.map(sk::Image::unique_id);
        if !same {
            entry.before = entry.now.take();
            entry.now = picture.cloned();
        } else if faded_in {
            entry.before = None;
        }
        (entry.before.clone(), entry.now.clone(), !same)
    })
}

/// A person's avatar with a picture that cross-fades when it changes: `away` dims it as a
/// person whose connection is down, `lcd` is the letter's smoothing of [`avatar_with`]. With
/// no picture on show, and none that was, it is the letter's disc itself.
///
/// A picture that comes after the disc fades in over it; one that is there from the start is
/// simply there; one that is replaced stays whole under the new one while that fades in; one
/// that is taken away fades out over the disc. `id` names the avatar from one frame to the next,
/// and the pictures must be the same images from one frame to the next while they are the same
/// pictures.
#[allow(clippy::too_many_arguments)]
pub fn avatar_face(
    ui: &mut Ui,
    id: &str,
    name: &str,
    hue: f64,
    size: f32,
    picture: Option<&sk::Image>,
    away: bool,
    lcd: bool,
) -> Node {
    let at = id
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let fade = orca_ui::anim::sub(orca_ui::anim::key("avatar.picture"), at);
    let (.., changed) = shown_now(at, picture, false);
    if changed {
        ui.frame.tweens.set(fade, 0.0);
    }
    let t = ui.frame.tweens.to(fade, 1.0, crate::motion::duration::STATE as f32, |t| t);
    let (before, now, _) = shown_now(at, picture, t >= 1.0);
    let bare = before.is_none() && now.is_none();
    let disc = avatar_with(ui, Some(name), hue, size, away && bare, lcd);
    if bare {
        return disc;
    }
    // The old picture is whole while the new one comes in over it, and fades out over the disc
    // when there is no new one.
    let mut layers = vec![disc];
    if let Some(old) = before {
        let mut face = face_node(old, size);
        face.item.look.opacity = if now.is_some() { 1.0 } else { 1.0 - t };
        layers.push(face);
    }
    if let Some(new) = now {
        let mut face = face_node(new, size);
        face.item.look.opacity = t;
        layers.push(face);
    }
    let mut node = Node::new(Style {
        position: Position::Relative,
        size: Size { width: length(size), height: length(size) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name("avatar")
    .children(layers);
    if away {
        node.item.look.opacity = 0.45;
    }
    node
}

pub fn avatar_with(
    ui: &Ui,
    name: Option<&str>,
    hue: f64,
    size: f32,
    away: bool,
    lcd: bool,
) -> Node {
    avatar_filtered(ui, name, hue, size, away, lcd, 0.0)
}

/// `filter: grayscale(1)` of a colour: every channel becomes the luma of the three, as the
/// filter's matrix says (0.2126, 0.7152, 0.0722).
fn grayscale(c: [u8; 3]) -> [u8; 3] {
    let luma = 0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2]);
    let v = luma.round().clamp(0.0, 255.0) as u8;
    [v, v, v]
}

/// The same with the disc and its letter drawn in gray (`grey`), as a person whose service
/// lacks a track is shown beside the row of a search result.
pub fn avatar_filtered(
    ui: &Ui,
    name: Option<&str>,
    hue: f64,
    size: f32,
    away: bool,
    lcd: bool,
    grey: f32,
) -> Node {
    let theme = ui.theme;
    let base = Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(size), height: length(size) },
        flex_shrink: 0.0,
        ..Style::default()
    };
    let Some(name) = name else {
        let plus = (size * 0.3).round().max(14.0);
        let rule = theme.rule;
        let ring = Node::drawing(
            size,
            size,
            Box::new(move |canvas, rect| {
                // `border: 1.5px dashed` on a circle.
                // Chromium draws a border no wider than the whole device pixels it covers.
                let scale = canvas.local_to_device_as_3x3().scale_x();
                let width = ((1.5 * scale).floor() / scale).max(1.0 / scale);
                let mut paint = sk::Paint::new(rule, None);
                paint.set_anti_alias(true);
                paint.set_style(sk::PaintStyle::Stroke);
                paint.set_stroke_width(width);
                let radius = rect.width() / 2.0 - width / 2.0;
                let round = 2.0 * std::f32::consts::PI * radius;
                // Chromium's dashes on a border thinner than 3 pixels: three widths long, two
                // widths apart, the gaps stretched so a whole number of them goes round.
                let (dash, gap) = (width * 3.0, width * 2.0);
                let count = (round / (dash + gap)).round().max(1.0);
                let gap = round / count - dash;
                if let Some(effect) = sk::PathEffect::dash(&[dash, gap], 0.0) {
                    paint.set_path_effect(effect);
                }
                canvas.draw_circle(rect.center(), radius, &paint);
            }),
        );
        let mut ring = ring;
        ring.style.position = Position::Absolute;
        ring.style.inset = Rect { left: zero(), top: zero(), right: auto(), bottom: auto() };
        return Node::new(base)
            .name("avatar")
            .children([ring, Node::icon(Icon::Plus, plus, theme.fg_soft)]);
    };
    let ground = crate::sky::oklch(0.73, 0.045, hue);
    let ink = crate::sky::oklch(0.3, 0.03, hue);
    let rgb = |c: [u8; 3]| {
        let c = if grey > 0.0 {
            let [v, ..] = grayscale(c);
            c.map(|channel| (f32::from(channel) * (1.0 - grey) + f32::from(v) * grey).round() as u8)
        } else {
            c
        };
        orca_ui::tree::rgba(c[0], c[1], c[2], 1.0)
    };
    let style = TextStyle::new(orca_ui::text::Face::Sans, 600.0, size * 0.4, size * 0.4);
    let shaped = ui.fonts.shape(&crate::pod::initial(name), &style);
    let (disc, ink) = (rgb(ground), rgb(ink));
    // The browser draws the disc and its letter in a layer that is opaque under the letter,
    // and there the letter has ClearType's colour fringes: the whole of it is drawn so.
    let mut node = Node::drawing(
        size,
        size,
        Box::new(move |canvas, rect| {
            let rect = sk::Rect::new(
                rect.left.round(),
                rect.top.round(),
                rect.right.round(),
                rect.bottom.round(),
            );
            let draw = |canvas: &sk::Canvas| {
                let mut paint = sk::Paint::new(disc, None);
                paint.set_anti_alias(true);
                canvas.draw_circle(rect.center(), rect.width() / 2.0, &paint);
                // The letter is centered in the disc as a grid centers it.
                let wide = (shaped.width * 64.0).ceil() / 64.0;
                let centre = |room: f32| ((room * 32.0 - 0.5).ceil()) / 64.0;
                let (x, top) = (centre(rect.width() - wide), centre(rect.height() - style.line));
                // The browser puts the baseline of a line on a whole pixel of the page before it scales
                // the page: at 150 percent a baseline at 562.8 is drawn from 563, not from 562.2.
                let baseline = shaped.baseline(rect.top + top, style.line).round();
                shaped.draw(canvas, rect.left + x, baseline, ink);
            };
            if lcd {
                orca_ui::layer::coverage_lcd(canvas, rect, draw);
            } else {
                orca_ui::layer::coverage(canvas, rect, draw);
            }
        }),
    )
    .name("avatar");
    node.item.look.opacity = if away { 0.45 } else { 1.0 };
    node
}

/// The browser's own check box: 13 pixels, with the margins `input` has by default. Off, it
/// is a white square in a gray line; on, the accent blue with a white tick; disabled it is
/// faint (`disabled`, the colours read off 2.5.6's pictures).
pub fn checkbox(on: bool, disabled: bool) -> Node {
    let mut node = Node::drawing(
        13.0,
        13.0,
        Box::new(move |canvas, rect| {
            // The browser puts the box on whole pixels.
            let s = canvas.local_to_device_as_3x3().scale_x();
            let snap = |v: f32| (v * s).round() / s;
            let rect =
                sk::Rect::new(snap(rect.left), snap(rect.top), snap(rect.right), snap(rect.bottom));
            let mut paint = sk::Paint::new(orca_ui::tree::hex(0x0075ff), None);
            paint.set_anti_alias(true);
            if on {
                canvas.draw_round_rect(rect, 2.0, 2.0, &paint);
                let mut tick = sk::Paint::new(sk::Color4f::new(1.0, 1.0, 1.0, 1.0), None);
                tick.set_anti_alias(true);
                tick.set_style(sk::PaintStyle::Stroke);
                tick.set_stroke_width(2.1);
                tick.set_stroke_cap(sk::PaintCap::Butt);
                tick.set_stroke_join(sk::PaintJoin::Miter);
                let mut path = sk::PathBuilder::new();
                path.move_to((rect.left + 2.66, rect.top + 6.43));
                path.line_to((rect.left + 5.23, rect.top + 9.23));
                path.line_to((rect.left + 10.39, rect.top + 2.55));
                canvas.draw_path(&path.detach(), &tick);
            } else {
                let (fill, line) = if disabled {
                    (
                        orca_ui::tree::rgba(243, 246, 247, 0.7),
                        orca_ui::tree::rgba(185, 187, 188, 0.7),
                    )
                } else {
                    (orca_ui::tree::hex(0xffffff), orca_ui::tree::hex(0x767676))
                };
                // The white inside the line, then the line: the two never overlap, so a
                // faint pair of colours is not drawn twice over itself.
                let inside = rect.with_inset((1.0, 1.0));
                paint.set_color4f(fill, None);
                canvas.draw_round_rect(inside, 1.0, 1.0, &paint);
                paint.set_color4f(line, None);
                canvas.draw_drrect(
                    sk::RRect::new_rect_xy(rect, 2.0, 2.0),
                    sk::RRect::new_rect_xy(inside, 1.0, 1.0),
                    &paint,
                );
            }
        }),
    );
    node.style.margin =
        Rect { left: length(4.0), right: length(3.0), top: length(3.0), bottom: length(3.0) };
    node
}

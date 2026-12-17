// <wtl> project: orca | file: crates/interface/src/screens/pod/parts.rs | author: watchthelight </wtl>
//! The small controls the Pod screen is made of that styles/ui.css does not give whole: an
//! icon control of another size or colour, held down or off, and the slider (ui/Slider.svelte).

use orca_ui::anim::Key;
use orca_ui::icon::Icon;
use orca_ui::layer;
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Corners, Look, Node, solid};

use super::art::snapped;
use crate::controls::{Ui, mix};
use crate::theme::radius;
use crate::widgets::CLEAR;

/// An icon control (`.icon-button`), in the sizes the Pod screen uses it.
#[derive(Clone, Debug)]
pub struct Tool<'w> {
    pub key: Key,
    pub name: &'static str,
    pub icon: Icon,
    /// What a screen reader is told.
    pub label: &'w str,
    /// The control's side, 32 unless a rule says more.
    pub side: f32,
    /// The icon's side, 20 unless a rule says less or more.
    pub icon_size: f32,
    /// `aria-pressed`: a switch that is on, drawn in the full ink.
    pub pressed: bool,
    /// What a screen reader is told of the switch (`aria-pressed`), where it is not what is drawn.
    pub toggle: Option<bool>,
    /// `aria-disabled`: at 45 percent, deaf to the pointer's ground.
    pub off: bool,
    /// The ink at rest where it is not the soft one (`color: var(--fg)`).
    pub strong: bool,
    /// The tooltip, where it is not the control's name (`title=`).
    pub title: Option<String>,
}

impl<'w> Tool<'w> {
    pub fn new(key: Key, name: &'static str, icon: Icon, label: &'w str) -> Self {
        Self {
            key,
            name,
            icon,
            label,
            side: 32.0,
            icon_size: 20.0,
            pressed: false,
            toggle: None,
            off: false,
            strong: false,
            title: None,
        }
    }

    pub fn size(mut self, side: f32, icon: f32) -> Self {
        self.side = side;
        self.icon_size = icon;
        self
    }

    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self.toggle = Some(pressed);
        self
    }

    /// Says to a screen reader whether the switch is on, where that is not what is drawn.
    pub fn toggled(mut self, on: bool) -> Self {
        self.toggle = Some(on);
        self
    }

    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }

    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// The tooltip, where it is not the name.
    pub fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

/// An `.icon-button` as a box.
pub fn tool(ui: &mut Ui, t: Tool) -> Node {
    let theme = ui.theme;
    let state = ui.state(t.key);
    let pointed = ui.frame.hovered == Some(t.key) && !t.off;
    let ink = if pointed || t.pressed || t.strong { theme.fg } else { theme.fg_soft };
    let (hover, press) = if t.off { (0.0, 0.0) } else { (state.hover, state.press) };
    let node = Node::new(Style {
        display: Display::Grid,
        align_items: AlignItems::CENTER,
        justify_items: AlignItems::CENTER,
        size: Size { width: length(t.side), height: length(t.side) },
        flex_shrink: 0.0,
        ..Style::default()
    })
    .name(t.name)
    .title(t.title.clone().unwrap_or_else(|| t.label.to_owned()))
    .key(t.key)
    .access(accesskit::Role::Button, t.label)
    .look(Look {
        ground: Some(solid(mix(mix(CLEAR, theme.wash, hover), theme.wash_strong, press))),
        corners: Corners::orca(radius::ROW),
        scale: if t.off { 1.0 } else { state.scale },
        opacity: if t.off { 0.45 } else { 1.0 },
        outline: ui.focus_ring(state),
        ..Look::default()
    })
    .child(Node::icon(t.icon, t.icon_size, ink));
    // An icon button that cannot work now is disabled for a screen reader too, and says why
    // in its description when it has a reason (the tooltip is for a pointer only).
    let node = if t.off {
        let node = node.disabled(true);
        match &t.title {
            Some(reason) => node.description(reason.clone()),
            None => node,
        }
    } else {
        node
    };
    match t.toggle {
        Some(on) => node.toggled(on),
        None => node,
    }
}

/// What a slider shows (ui/Slider.svelte).
#[derive(Clone, Copy, Debug)]
pub struct Slider {
    pub key: Key,
    pub name: &'static str,
    /// Where the knob stands, 0 to 1.
    pub at: f32,
    /// The value moves on its own: the part played and the knob are drawn over the line, each
    /// in a layer of its own.
    pub glide: bool,
    /// The knob shows only while the line is pointed at.
    pub quiet: bool,
    /// The value cannot be changed now.
    pub off: bool,
}

/// A slider as a box: a line 2 pixels thick in a control 20 pixels high.
pub fn slider(ui: &mut Ui, label: &str, s: Slider) -> Node {
    let theme = ui.theme;
    let pointed = ui.frame.hovered == Some(s.key);
    let (fg, rule) = (theme.fg, theme.rule);
    Node::new(Style {
        flex_grow: 1.0,
        flex_shrink: 1.0,
        flex_basis: percent(0.0),
        display: Display::Flex,
        min_size: Size { width: zero(), height: auto() },
        size: Size { width: auto(), height: length(20.0) },
        ..Style::default()
    })
    .name(s.name)
    .key(s.key)
    .disabled(s.off)
    .slider()
    .access(accesskit::Role::Slider, label)
    .with(Box::new(move |canvas, rect| paint_slider(canvas, rect, s, pointed, fg, rule)))
}

fn paint_slider(
    canvas: &sk::Canvas,
    rect: sk::Rect,
    s: Slider,
    pointed: bool,
    fg: sk::Color4f,
    rule: sk::Color4f,
) {
    let rect = snapped(rect);
    let at = s.at.clamp(0.0, 1.0);
    let line = sk::RRect::new_rect_xy(
        sk::Rect::from_xywh(rect.left, rect.top + 9.0, rect.width(), 2.0),
        1.0,
        1.0,
    );
    let faded = |colour: sk::Color4f, by: f32| sk::Color4f { a: colour.a * by, ..colour };
    let by = if s.off { 0.45 } else { 1.0 };
    let mut paint = sk::Paint::new(faded(rule, by), None);
    paint.set_anti_alias(true);
    if s.glide {
        canvas.draw_rrect(line, &paint);
        // The part played and the knob are layers of their own, smoothed by coverage.
        layer::coverage(canvas, rect, |canvas| {
            let mut played = sk::Paint::new(faded(fg, by), None);
            played.set_anti_alias(true);
            canvas.save();
            canvas.translate((rect.left, 0.0));
            canvas.scale((at, 1.0));
            canvas.translate((-rect.left, 0.0));
            canvas.draw_rrect(line, &played);
            canvas.restore();
        });
        if !s.off && (!s.quiet || pointed) {
            layer::coverage(canvas, rect, |canvas| knob(canvas, rect, at, fg));
        }
        return;
    }
    // The browser's own control: the line takes two colours at the knob's share of it.
    // One fill with a hard stop where the knob stands, smoothed once at the line's edge.
    // The line is one shape with two colours that meet where the knob stands: each colour
    // fills its side, so the edge is smoothed once.
    let to = (rect.left + rect.width() * at).round();
    let mut played = sk::Paint::new(faded(fg, by), None);
    played.set_anti_alias(true);
    canvas.save();
    canvas.clip_rect(sk::Rect::new(rect.left, rect.top, to, rect.bottom), None, false);
    canvas.draw_rrect(line, &played);
    canvas.restore();
    canvas.save();
    canvas.clip_rect(sk::Rect::new(to, rect.top, rect.right, rect.bottom), None, false);
    canvas.draw_rrect(line, &paint);
    canvas.restore();
    if !s.off && (!s.quiet || pointed) {
        knob(canvas, rect, at, fg);
    }
}

/// The knob: 12 pixels, its middle where the control's own knob is, which travels the width
/// less the knob's own.
fn knob(canvas: &sk::Canvas, rect: sk::Rect, at: f32, colour: sk::Color4f) {
    let middle = (rect.left + (rect.width() - 12.0) * at).round() + 6.0;
    let mut paint = sk::Paint::new(colour, None);
    paint.set_anti_alias(true);
    canvas.draw_circle((middle, rect.top + 10.0), 6.0, &paint);
}

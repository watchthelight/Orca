// <wtl> project: orca | file: crates/interface/src/theme.rs | author: watchthelight </wtl>
//! The colours of styles/tokens.css for the foreground the sky asks for, and the type scale.
//! `tests/theme.rs` holds both to the style sheet.

use orca_ui::sk;
use orca_ui::text::{Face, Style};
use orca_ui::tree::{hex, rgba};

use crate::sky::{Ink, Painted, Sky, firm_of, hold_of};

/// The colours a screen is drawn in under one sky.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub ink: Ink,
    pub fg: sk::Color4f,
    /// The soft foreground as it is worn: moved toward the strong one as far as the sky asks.
    pub fg_soft: sk::Color4f,
    pub rule: sk::Color4f,
    pub rule_soft: sk::Color4f,
    pub solid: sk::Color4f,
    pub solid_hover: sk::Color4f,
    pub solid_press: sk::Color4f,
    pub on_solid: sk::Color4f,
    pub wash: sk::Color4f,
    pub wash_strong: sk::Color4f,
    pub lift: sk::Color4f,
    pub lift_hover: sk::Color4f,
    pub panel: sk::Color4f,
    pub menu: sk::Color4f,
    pub shadow: sk::Color4f,
    pub spotify: sk::Color4f,
    pub tidal: sk::Color4f,
    pub youtube_music: sk::Color4f,
    pub qobuz: sk::Color4f,
    pub apple_music: sk::Color4f,
    pub soundcloud: sk::Color4f,
    pub close: sk::Color4f,
    pub close_press: sk::Color4f,
    /// The dot of a state that waits on somebody (`--presence`).
    pub presence: sk::Color4f,
}

/// `color-mix(in srgb, a part, b)`.
pub fn mix(a: sk::Color4f, b: sk::Color4f, part: f32) -> sk::Color4f {
    let m = |x: f32, y: f32| x * part + y * (1.0 - part);
    sk::Color4f::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}

/// The dark of the pale ink's solid controls (`--on-solid`): the one dark token the colours have.
/// The merged picture of fronting members draws its seams and its badge in it (cofront.rs).
pub const DARK: u32 = 0x001a_1826;
/// The pale ink's text (`--fg`), which the merged picture's "+N" is written in.
pub const PALE: u32 = 0x00ec_e7df;

impl Theme {
    /// Blend the sky palette into the light from a cover.
    pub fn toward_cover(self, target: Self, amount: f32) -> Self {
        if amount <= 0.0 {
            return self;
        }
        if amount >= 1.0 {
            return target;
        }
        let colour = |from, to| mix(to, from, amount);
        // On a bright sky, a straight blend leaves mid-grey type over a
        // mid-grey background. Deepen dark ink until halfway, then ease the
        // foreground and solid controls together over the next 150 ms.
        let smooth = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let daylight = self.ink != Ink::Pale && self.fg != target.fg;
        let part = if daylight { smooth((amount - 0.5) / 0.28) } else { amount };
        let control = |from, to| mix(to, from, part);
        let ink = |from, to| {
            let from = if daylight { mix(hex(0x0c1017), from, smooth(amount * 2.0)) } else { from };
            control(from, to)
        };
        Self {
            ink: if part < 0.5 { self.ink } else { target.ink },
            fg: ink(self.fg, target.fg),
            fg_soft: ink(self.fg_soft, target.fg_soft),
            rule: colour(self.rule, target.rule),
            rule_soft: colour(self.rule_soft, target.rule_soft),
            solid: ink(self.solid, target.solid),
            solid_hover: ink(self.solid_hover, target.solid_hover),
            solid_press: ink(self.solid_press, target.solid_press),
            on_solid: control(self.on_solid, target.on_solid),
            wash: colour(self.wash, target.wash),
            wash_strong: colour(self.wash_strong, target.wash_strong),
            lift: colour(self.lift, target.lift),
            lift_hover: colour(self.lift_hover, target.lift_hover),
            panel: colour(self.panel, target.panel),
            menu: colour(self.menu, target.menu),
            shadow: colour(self.shadow, target.shadow),
            spotify: ink(self.spotify, target.spotify),
            tidal: ink(self.tidal, target.tidal),
            youtube_music: ink(self.youtube_music, target.youtube_music),
            qobuz: ink(self.qobuz, target.qobuz),
            apple_music: ink(self.apple_music, target.apple_music),
            soundcloud: colour(self.soundcloud, target.soundcloud),
            close: colour(self.close, target.close),
            close_press: colour(self.close_press, target.close_press),
            presence: colour(self.presence, target.presence),
        }
    }

    /// The soft ink, or the full one while pointed at.
    /// Plate colour before blending between two skies.
    pub fn panel_for(ink: Ink) -> sk::Color4f {
        match ink {
            Ink::Warm => hex(0xfff8e4),
            Ink::Blue => hex(0xf5faff),
            Ink::Pale => rgba(20, 20, 40, 0.5),
        }
    }

    /// The blur of what lies behind a panel (`--panel-blur`): a panel that is see-through is
    /// glass, blurred by 16 pixels; one that is solid blurs nothing.
    pub fn panel_blur(&self) -> f32 {
        if self.panel.a < 1.0 { 16.0 } else { 0.0 }
    }

    pub fn fg_soft_or(&self, pointed: bool) -> sk::Color4f {
        if pointed { self.fg } else { self.fg_soft }
    }

    /// The colours under a sky, as the root element wears them (tokens.css, the rule for the
    /// sky's foreground, with `--soft-firm` and `--tint-hold` from the sky).
    pub fn of(sky: &Sky) -> Self {
        Self::with(sky.ink, firm_of(sky) as f32 / 100.0, hold_of(sky) as f32)
    }

    /// The same from a painted sky.
    pub fn painted(ink: Ink, painted: &Painted) -> Self {
        Self::with(ink, painted.soft_firm as f32 / 100.0, painted.tint_hold as f32)
    }

    fn with(ink: Ink, firm: f32, hold: f32) -> Self {
        let close = hex(0xc42b1c);
        let close_press = hex(0xb3271a);
        match ink {
            Ink::Warm => {
                let fg = hex(0x49372d);
                Self {
                    ink,
                    fg,
                    fg_soft: mix(fg, hex(0x6b5749), firm),
                    rule: rgba(169, 139, 114, 0.45),
                    rule_soft: rgba(169, 139, 114, 0.26),
                    solid: hex(0x4a3a30),
                    solid_hover: hex(0x3f3129),
                    solid_press: hex(0x352922),
                    on_solid: hex(0xfff6df),
                    wash: rgba(73, 55, 45, 0.06 * hold),
                    wash_strong: rgba(73, 55, 45, 0.11 * hold),
                    lift: rgba(255, 255, 255, 0.24),
                    lift_hover: rgba(255, 255, 255, 0.42),
                    panel: Self::panel_for(ink),
                    menu: hex(0xfff8e4),
                    shadow: rgba(73, 55, 45, 0.18),
                    spotify: hex(0x2f4a3a),
                    tidal: hex(0x2e2723),
                    youtube_music: hex(0x4a2624),
                    qobuz: hex(0x2c2f4a),
                    apple_music: hex(0x4a2440),
                    soundcloud: hex(0x4a2f1b),
                    close,
                    close_press,
                    presence: hex(0x8b9679),
                }
            }
            Ink::Blue => {
                let fg = hex(0x102037);
                Self {
                    ink,
                    fg,
                    fg_soft: mix(fg, hex(0x34495f), firm),
                    rule: rgba(38, 68, 104, 0.4),
                    rule_soft: rgba(38, 68, 104, 0.22),
                    solid: hex(0x1e3350),
                    solid_hover: hex(0x182b45),
                    solid_press: hex(0x13233a),
                    on_solid: hex(0xf3f9ff),
                    wash: rgba(22, 46, 78, 0.07 * hold),
                    wash_strong: rgba(22, 46, 78, 0.13 * hold),
                    lift: rgba(255, 255, 255, 0.3),
                    lift_hover: rgba(255, 255, 255, 0.48),
                    panel: Self::panel_for(ink),
                    menu: hex(0xf5faff),
                    shadow: rgba(22, 46, 78, 0.2),
                    spotify: hex(0x1e4034),
                    tidal: hex(0x1c2f47),
                    youtube_music: hex(0x4a1f22),
                    qobuz: hex(0x2f2547),
                    apple_music: hex(0x47203a),
                    soundcloud: hex(0x472a1d),
                    close,
                    close_press,
                    presence: hex(0x8b9679),
                }
            }
            Ink::Pale => {
                let fg = hex(PALE);
                let pale = hex(PALE);
                Self {
                    ink,
                    fg,
                    fg_soft: mix(fg, rgba(236, 231, 223, 0.78), firm),
                    rule: rgba(255, 255, 255, 0.2),
                    rule_soft: rgba(255, 255, 255, 0.11),
                    solid: hex(0xece7dd),
                    solid_hover: hex(0xfffaf0),
                    solid_press: hex(0xd9d4ca),
                    on_solid: hex(DARK),
                    wash: rgba(255, 255, 255, 0.07 * hold),
                    wash_strong: rgba(255, 255, 255, 0.14 * hold),
                    lift: rgba(255, 255, 255, 0.06),
                    lift_hover: rgba(255, 255, 255, 0.12),
                    panel: Self::panel_for(ink),
                    menu: rgba(20, 20, 40, 1.0),
                    shadow: rgba(0, 0, 0, 0.32),
                    spotify: pale,
                    tidal: pale,
                    youtube_music: pale,
                    qobuz: pale,
                    apple_music: pale,
                    soundcloud: pale,
                    close,
                    close_press,
                    presence: hex(0xb9c4a6),
                }
            }
        }
    }
}

/// The type scale of tokens.css (`--text-*`): weight, size and line height.
pub mod text {
    use super::*;

    pub const META: Style = Style::new(Face::Sans, 400.0, 12.0, 16.0);
    pub const BODY: Style = Style::new(Face::Sans, 400.0, 14.0, 20.0);
    pub const STRONG: Style = Style::new(Face::Sans, 600.0, 14.0, 20.0);
    pub const ACTION: Style = Style::new(Face::Sans, 500.0, 16.0, 22.0);
    pub const LABEL: Style = Style::new(Face::Sans, 600.0, 16.0, 22.0);
    pub const HEADING: Style = Style::new(Face::Sans, 600.0, 18.0, 24.0);
    pub const DISPLAY: Style = Style::new(Face::Display, 600.0, 34.0, 40.0);
    pub const CODE: Style = Style::new(Face::Mono, 500.0, 32.0, 44.0);
    pub const CODE_SMALL: Style = Style::new(Face::Mono, 500.0, 22.0, 28.0);
    pub const INSTRUMENT: Style = Style::new(Face::Mono, 400.0, 12.0, 16.0);
}

/// The spacing steps of tokens.css (`--s1` to `--s12`).
pub mod space {
    pub const S1: f32 = 4.0;
    pub const S2: f32 = 8.0;
    pub const S3: f32 = 12.0;
    pub const S4: f32 = 16.0;
    pub const S5: f32 = 20.0;
    pub const S6: f32 = 24.0;
    pub const S8: f32 = 32.0;
    pub const S10: f32 = 40.0;
    pub const S12: f32 = 48.0;
}

/// The design radii of tokens.css (`--r-*`).
pub mod radius {
    pub const THUMB: f32 = 5.0;
    pub const ROW: f32 = 8.0;
    pub const CONTROL: f32 = 10.0;
    pub const PANEL: f32 = 12.0;
    pub const ART: f32 = 18.0;
}

/// The title bar's height (`--bar-height`).
pub const BAR_HEIGHT: f32 = 40.0;

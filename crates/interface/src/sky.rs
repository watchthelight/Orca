// <wtl> project: orca | file: crates/interface/src/sky.rs | author: watchthelight </wtl>
//! The live sky (docs/design/live-sky.md): the sun's elevation becomes the colours behind
//! the window. Blue through the day, Orca's own Sunrise where the sun stands low, hard orange
//! and red at the horizon, deep violet and then near black through the night, where the stars
//! come out.
//!
//! This is `apps/desktop/src/lib/sky.ts` in Rust, colour for colour: `tests/sky.rs` holds
//! every elevation to what the TypeScript gives. The reasons for each number are told there
//! and in the design note; they are not told twice. What the stylesheet did with the result
//! (`paintSky`) has no part here: [`painted`] gives the values, and whoever draws uses them.

/// A colour as three bytes of sRGB.
pub type Rgb = [u8; 3];

/// A colour with its strength: red, green and blue as 0 to 255, alpha as 0 to 1.
pub type Rgba = [f64; 4];

/// Which of the foregrounds reads on a sky: the cool dark one on the blue of the day, the
/// warm dark one of Sunrise on a low sun, the pale one in the dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Blue,
    Warm,
    Pale,
}

/// One sky: six gradient stops from the sun's side of the window to the far side, the flat
/// colour behind a compact window, the ground under the artwork, the foreground that reads on
/// it, and how far the stars are out, 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Sky {
    pub stops: [Rgb; 6],
    pub backing: Rgb,
    pub ground: Rgb,
    pub ink: Ink,
    pub stars: f64,
}

impl Sky {
    /// The sky is dark enough that text and controls read in the pale foreground.
    pub fn pale(&self) -> bool {
        self.ink == Ink::Pale
    }
}

struct Anchor {
    /// Sun elevation, degrees.
    at: f64,
    stops: [Rgb; 6],
    backing: Rgb,
    ground: Rgb,
    ink: Ink,
}

const fn rgb(hex: u32) -> Rgb {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
}

const fn stops(a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> [Rgb; 6] {
    [rgb(a), rgb(b), rgb(c), rgb(d), rgb(e), rgb(f)]
}

/// The elevation at which the sky is the static Sunrise, colour for colour.
pub const SUNRISE_ELEVATION: f64 = 7.0;

/// The elevation the sky turns at, from the last of the light to the first of the dark: the
/// horizon. At it and above, the sky is the light one.
pub const TURN: f64 = 0.0;

/// The stars begin to come out once the sun is this far under the horizon and are all out at
/// the second.
const STARS_FROM: f64 = -15.5;
const STARS_FULL: f64 = -21.0;

// Brightest at the top of the list (high sun) to darkest (deep night). Each is a full sky.
const ANCHORS: [Anchor; 11] = [
    Anchor {
        at: 50.0,
        stops: stops(0xcdeaff, 0xa6d8fd, 0x84c7fa, 0x69b8f5, 0x55aaef, 0x479de8),
        backing: rgb(0x69b8f5),
        ground: rgb(0x1b1f22),
        ink: Ink::Blue,
    },
    Anchor {
        at: 24.0,
        stops: stops(0xe4f3fd, 0xc4e3fb, 0xa7d4f8, 0x8fc6f3, 0x7cbaed, 0x6fafe6),
        backing: rgb(0x8fc6f3),
        ground: rgb(0x1b1f22),
        ink: Ink::Blue,
    },
    Anchor {
        at: 12.0,
        stops: stops(0xfff7e2, 0xfbf0dc, 0xf1eae0, 0xe2e3e6, 0xcfdcee, 0xbfd3ef),
        backing: rgb(0xf1eae0),
        ground: rgb(0x1a1e21),
        ink: Ink::Warm,
    },
    Anchor {
        at: SUNRISE_ELEVATION,
        stops: stops(0xfffbe9, 0xfff7d9, 0xfff1d2, 0xffe8bf, 0xf8d4ac, 0xf2c8ae),
        backing: rgb(0xfff7d9),
        ground: rgb(0x171b1e),
        ink: Ink::Warm,
    },
    Anchor {
        at: 3.0,
        stops: stops(0xffeccf, 0xffdcab, 0xffc98b, 0xffb774, 0xfda667, 0xfc9b5f),
        backing: rgb(0xffd59a),
        ground: rgb(0x17191c),
        ink: Ink::Warm,
    },
    Anchor {
        at: TURN,
        stops: stops(0xffd9a8, 0xffc083, 0xffab6b, 0xfea365, 0xfd9e61, 0xfc9b5f),
        backing: rgb(0xffab6b),
        ground: rgb(0x141015),
        ink: Ink::Warm,
    },
    Anchor {
        at: TURN,
        stops: stops(0xb43a4e, 0xa93a5c, 0x963763, 0x7c3063, 0x5e2b5f, 0x452554),
        backing: rgb(0x963763),
        ground: rgb(0x110d15),
        ink: Ink::Pale,
    },
    Anchor {
        at: -4.0,
        stops: stops(0x9c3a5e, 0x853664, 0x6c3166, 0x562b60, 0x402556, 0x331f4b),
        backing: rgb(0x6c3166),
        ground: rgb(0x0f0c16),
        ink: Ink::Pale,
    },
    Anchor {
        at: -9.0,
        stops: stops(0x7a3a66, 0x5a3064, 0x43285e, 0x312453, 0x241f45, 0x1b1a38),
        backing: rgb(0x3a285c),
        ground: rgb(0x0b0a14),
        ink: Ink::Pale,
    },
    Anchor {
        at: -15.0,
        stops: stops(0x221d3b, 0x1a1830, 0x141427, 0x0f111f, 0x0b0d18, 0x080a13),
        backing: rgb(0x141427),
        ground: rgb(0x07080f),
        ink: Ink::Pale,
    },
    Anchor {
        at: -18.0,
        stops: stops(0x10101e, 0x0b0c17, 0x080911, 0x06070d, 0x04050a, 0x030407),
        backing: rgb(0x080911),
        ground: rgb(0x040508),
        ink: Ink::Pale,
    },
];

// sRGB to Oklab and back (Bjorn Ottosson's transform), so the mix follows how the eye sees
// lightness.
fn to_lin(c: f64) -> f64 {
    let s = c / 255.0;
    if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(c: f64) -> u8 {
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn to_oklab(colour: Rgb) -> [f64; 3] {
    let (lr, lg, lb) =
        (to_lin(colour[0] as f64), to_lin(colour[1] as f64), to_lin(colour[2] as f64));
    let l = (0.412_221_470_8 * lr + 0.536_332_536_3 * lg + 0.051_445_992_9 * lb).cbrt();
    let m = (0.211_903_498_2 * lr + 0.680_699_545_1 * lg + 0.107_396_956_6 * lb).cbrt();
    let s = (0.088_302_461_9 * lr + 0.281_718_837_6 * lg + 0.629_978_700_5 * lb).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

fn from_oklab(lab: [f64; 3]) -> Rgb {
    let [l, a, b] = lab;
    let cone_l = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powf(3.0);
    let cone_m = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powf(3.0);
    let cone_s = (l - 0.089_484_177_5 * a - 1.291_485_548 * b).powf(3.0);
    [
        to_srgb(4.076_741_662_1 * cone_l - 3.307_711_591_3 * cone_m + 0.230_969_929_2 * cone_s),
        to_srgb(-1.268_438_004_6 * cone_l + 2.609_757_401_1 * cone_m - 0.341_319_396_5 * cone_s),
        to_srgb(-0.004_196_086_3 * cone_l - 0.703_418_614_7 * cone_m + 1.707_614_701 * cone_s),
    ]
}

/// A colour given as CSS `oklch(l c h)`, in sRGB (in gamut for the soft colours it is used for).
pub fn oklch(l: f64, c: f64, h: f64) -> Rgb {
    let h = h.to_radians();
    from_oklab([l, c * h.cos(), c * h.sin()])
}

/// Two colours mixed in Oklab, as the sky itself is mixed: `part` of the way from the first.
pub fn mix_colour(from: Rgb, to: Rgb, part: f64) -> Rgb {
    let (x, y) = (to_oklab(from), to_oklab(to));
    from_oklab([
        x[0] + (y[0] - x[0]) * part,
        x[1] + (y[1] - x[1]) * part,
        x[2] + (y[2] - x[2]) * part,
    ])
}

/// The sky for one sun elevation, mixed between the two anchors it falls between.
pub fn sky_at(elevation: f64) -> Sky {
    let first = &ANCHORS[0];
    let last = &ANCHORS[ANCHORS.len() - 1];
    let (mut hi, mut lo) = (first, last);
    if elevation >= first.at {
        lo = first;
    } else if elevation <= last.at {
        hi = last;
    } else {
        for pair in ANCHORS.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            // The two skies at the turn are not mixed: the one above it ends there and the one
            // under it begins.
            if a.at == b.at {
                continue;
            }
            if elevation <= a.at && elevation >= b.at && (elevation >= TURN || a.at <= TURN) {
                hi = a;
                lo = b;
                break;
            }
        }
    }
    let t = if hi.at == lo.at { 0.0 } else { (hi.at - elevation) / (hi.at - lo.at) };
    let mut mixed = [[0u8; 3]; 6];
    for (index, stop) in mixed.iter_mut().enumerate() {
        *stop = mix_colour(hi.stops[index], lo.stops[index], t);
    }
    // The foreground turns at the mid point of a step.
    let ink = if t < 0.5 { hi.ink } else { lo.ink };
    let out = ((STARS_FROM - elevation) / (STARS_FROM - STARS_FULL)).clamp(0.0, 1.0);
    Sky {
        stops: mixed,
        backing: mix_colour(hi.backing, lo.backing, t),
        ground: mix_colour(hi.ground, lo.ground, t),
        ink,
        stars: out * out * (3.0 - 2.0 * out),
    }
}

/// A sky part of the way from one to another, 0 to 1, colour for colour in Oklab. The
/// foreground and the stars are the second sky's: whoever draws the way across says when the
/// foreground changes.
pub fn mix_sky(from: &Sky, to: &Sky, t: f64) -> Sky {
    let part = t.clamp(0.0, 1.0);
    let mut mixed = [[0u8; 3]; 6];
    for (index, stop) in mixed.iter_mut().enumerate() {
        *stop = mix_colour(from.stops[index], to.stops[index], part);
    }
    Sky {
        stops: mixed,
        backing: mix_colour(from.backing, to.backing, part),
        ground: mix_colour(from.ground, to.ground, part),
        ink: to.ink,
        stars: to.stars,
    }
}

/// One foreground: the strong one, the soft one as it was drawn, and the two tints a row can
/// lie under, on hover and as the row that plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foreground {
    pub fg: Rgba,
    pub soft: Rgba,
    pub wash: Rgba,
    pub wash_strong: Rgba,
}

/// The foregrounds, as `apps/desktop/src/styles/tokens.css` has them for each sky
/// (`tests/sky.rs` holds the two together while both interfaces exist).
pub const fn foreground(ink: Ink) -> Foreground {
    match ink {
        Ink::Warm => Foreground {
            fg: [73.0, 55.0, 45.0, 1.0],
            soft: [107.0, 87.0, 73.0, 1.0],
            wash: [73.0, 55.0, 45.0, 0.06],
            wash_strong: [73.0, 55.0, 45.0, 0.11],
        },
        Ink::Blue => Foreground {
            fg: [16.0, 32.0, 55.0, 1.0],
            soft: [52.0, 73.0, 95.0, 1.0],
            wash: [22.0, 46.0, 78.0, 0.07],
            wash_strong: [22.0, 46.0, 78.0, 0.13],
        },
        Ink::Pale => Foreground {
            fg: [236.0, 231.0, 223.0, 1.0],
            soft: [236.0, 231.0, 223.0, 0.78],
            wash: [255.0, 255.0, 255.0, 0.07],
            wash_strong: [255.0, 255.0, 255.0, 0.14],
        },
    }
}

/// What WCAG asks of ordinary text against its ground. The soft foreground carries 12 px
/// text, so it is held to this too.
pub const TEXT_CONTRAST: f64 = 4.5;

/// Relative luminance of a colour given as three numbers of 0 to 255.
fn luminance_of(r: f64, g: f64, b: f64) -> f64 {
    0.2126 * to_lin(r) + 0.7152 * to_lin(g) + 0.0722 * to_lin(b)
}

/// The contrast of a foreground on a solid ground, by the WCAG formula. A foreground that is
/// not solid is laid over the ground first.
pub fn contrast_on(fg: Rgba, ground: [f64; 3]) -> f64 {
    let a = fg[3];
    let one = luminance_of(
        fg[0] * a + ground[0] * (1.0 - a),
        fg[1] * a + ground[1] * (1.0 - a),
        fg[2] * a + ground[2] * (1.0 - a),
    );
    let other = luminance_of(ground[0], ground[1], ground[2]);
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// Two colours mixed as CSS `color-mix(in srgb, a part, b)` mixes them: channel by channel,
/// each weighed by its own strength.
pub fn mix_ink(a: Rgba, b: Rgba, part: f64) -> Rgba {
    let alpha = a[3] * part + b[3] * (1.0 - part);
    if alpha == 0.0 {
        return [0.0; 4];
    }
    let at = |i: usize| (a[i] * a[3] * part + b[i] * b[3] * (1.0 - part)) / alpha;
    [at(0), at(1), at(2), alpha]
}

/// A little over the mark, so that rounding in the drawing's own mix does not fall under it.
const HELD: f64 = TEXT_CONTRAST + 0.05;

/// The grounds of a sky: its six colours and its backing.
fn grounds(sky: &Sky) -> [[f64; 3]; 7] {
    let mut all = [[0.0; 3]; 7];
    for (at, colour) in sky.stops.iter().chain(std::iter::once(&sky.backing)).enumerate() {
        all[at] = [colour[0] as f64, colour[1] as f64, colour[2] as f64];
    }
    all
}

/// Whether a foreground reads on every ground, each under a tint of this strength, and bare
/// too if that is asked.
fn reads(fg: Rgba, tint: Rgba, strength: f64, bare: bool, grounds: &[[f64; 3]; 7]) -> bool {
    let veil = tint[3] * strength;
    grounds.iter().all(|ground| {
        if bare && contrast_on(fg, *ground) < HELD {
            return false;
        }
        let under = [
            tint[0] * veil + ground[0] * (1.0 - veil),
            tint[1] * veil + ground[1] * (1.0 - veil),
            tint[2] * veil + ground[2] * (1.0 - veil),
        ];
        contrast_on(fg, under) >= HELD
    })
}

fn hold_on(ink: Ink, grounds: &[[f64; 3]; 7]) -> f64 {
    let colours = foreground(ink);
    for tenths in (1..=10).rev() {
        let strength = tenths as f64 / 10.0;
        if reads(colours.fg, colours.wash_strong, strength, false, grounds) {
            return strength;
        }
    }
    0.0
}

/// How much of their strength the row tints keep on this sky, 0 to 1 in tenths.
pub fn hold_of(sky: &Sky) -> f64 {
    hold_on(sky.ink, &grounds(sky))
}

/// The firmness goes in steps of this many percent, upward, toward the strong foreground.
const FIRM_STEP: u32 = 8;

fn firm_at(step: u32) -> u32 {
    (step * FIRM_STEP).min(100)
}

/// Whether the soft foreground reads once it has gone this many percent toward the strong one.
fn soft_reads(ink: Ink, percent: u32, hold: f64, grounds: &[[f64; 3]; 7]) -> bool {
    let colours = foreground(ink);
    let mixed = mix_ink(colours.fg, colours.soft, percent as f64 / 100.0);
    mixed[3] != 0.0 && reads(mixed, colours.wash, hold, true, grounds)
}

fn firm_on(ink: Ink, hold: f64, grounds: &[[f64; 3]; 7]) -> u32 {
    if soft_reads(ink, 0, hold, grounds) {
        return 0;
    }
    // The nearer the strong foreground, the better it reads: the least step that passes is
    // found by halving.
    let mut fails = 0;
    let mut holds = 100u32.div_ceil(FIRM_STEP);
    while holds - fails > 1 {
        let middle = (fails + holds) / 2;
        if soft_reads(ink, firm_at(middle), hold, grounds) {
            holds = middle;
        } else {
            fails = middle;
        }
    }
    firm_at(holds)
}

/// How far the soft foreground has to go toward the strong one on this sky, in whole percent,
/// so that small text in it reads. 0 leaves the soft foreground as it was drawn.
pub fn firm_of(sky: &Sky) -> u32 {
    let grounds = grounds(sky);
    firm_on(sky.ink, hold_on(sky.ink, &grounds), &grounds)
}

/// The angle the sky's gradient runs at for a sun at this bearing, in degrees as CSS counts
/// them, to two places as the stylesheet was given it: away from the sun, so the bearing
/// turned half round.
pub fn gradient_angle(bearing: f64) -> f64 {
    let turned = (((bearing + 180.0) % 360.0) + 360.0) % 360.0;
    (turned * 100.0).round() / 100.0
}

/// What a sky asks of whoever draws the window: `skyVars` of the TypeScript.
#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
    /// From the sun's side of the window to the far side.
    pub stops: [Rgb; 6],
    pub backing: Rgb,
    pub ground: Rgb,
    /// How far the stars are out, to three places.
    pub stars: f64,
    /// How far the soft foreground goes toward the strong one, in percent.
    pub soft_firm: u32,
    /// How much of their strength the row tints keep.
    pub tint_hold: f64,
    /// The gradient's angle, when the sun has a place on the clock of the day. Without one the
    /// light keeps the side the static Sunrise has.
    pub angle: Option<f64>,
}

/// The values a sky is drawn with, from the sky and the side the sun is on.
pub fn painted(sky: &Sky, bearing: Option<f64>) -> Painted {
    let grounds = grounds(sky);
    let hold = hold_on(sky.ink, &grounds);
    Painted {
        stops: sky.stops,
        backing: sky.backing,
        ground: sky.ground,
        stars: (sky.stars * 1000.0).round() / 1000.0,
        soft_firm: firm_on(sky.ink, hold, &grounds),
        tint_hold: hold,
        angle: bearing.map(gradient_angle),
    }
}

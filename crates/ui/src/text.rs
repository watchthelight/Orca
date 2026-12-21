// <wtl> project: orca | file: crates/ui/src/text.rs | author: watchthelight </wtl>
//! Text as WebView2 draws it (docs/decisions/0025-native-interface-on-skia.md).
//!
//! Three things make the picture the browser's, and each was found by laying Skia's picture
//! over the browser's (`scripts/probes/text-match`):
//!
//! - The glyphs come from DirectWrite through Skia, with ClearType asked for
//!   (`Edging::SubpixelAntiAlias`) on a surface whose pixel order is unknown, so Skia turns the
//!   ClearType mask to gray as the browser does on a layer of its own. Contrast 1.0 and gamma
//!   0.0 (sRGB) are the browser's on a computer that sets neither ([`surface_props`]).
//! - The sans has an optical size axis, and the browser sets it to the font size in CSS
//!   pixels, whatever the display's scale.
//! - Positions are the browser's: advances shaped by HarfBuzz, a pen kept to a 64th of a
//!   pixel, and the baseline where the line box puts it ([`baseline`]).

use std::cell::RefCell;
use std::collections::HashMap;

use skia_safe as sk;
use skia_safe::shaper::run_handler::{Buffer, RunInfo};
use skia_safe::shaper::{RunHandler, Shaper};

const DM_SANS: &[u8] = include_bytes!("../../../assets/fonts/dm-sans/dm-sans-latin.ttf");
const CORMORANT: &[u8] =
    include_bytes!("../../../assets/fonts/cormorant-garamond/cormorant-garamond-latin.ttf");
const DM_MONO_400: &[u8] = include_bytes!("../../../assets/fonts/dm-mono/dm-mono-400-latin.ttf");
const DM_MONO_500: &[u8] = include_bytes!("../../../assets/fonts/dm-mono/dm-mono-500-latin.ttf");

/// The three faces Orca ships, each with one job (docs/design/typography.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// DM Sans: everything read at text size. Weight and optical size axes.
    Sans,
    /// Cormorant Garamond: large titles only. A weight axis, and lining numerals asked for.
    Display,
    /// DM Mono: codes and measured numbers. Two weights, 400 and 500.
    Mono,
    /// The face Windows gives its own controls (Segoe UI), which the browser's tooltips use.
    System,
}

/// The text of a tooltip: the system face at 12 pixels, 16 high (`ui/views/corewm`).
pub const TOOLTIP: Style = Style::new(Face::System, 400.0, 12.0, 16.0);

/// What a run of text is set in: the parts of a CSS `font` that change the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub face: Face,
    /// The font size in CSS pixels.
    pub size: f32,
    pub weight: f32,
    /// The line box's height in CSS pixels.
    pub line: f32,
    /// `font-variant-numeric: tabular-nums`.
    pub tabular: bool,
    /// `letter-spacing` in CSS pixels: added after every character, the last one too.
    pub spacing: f32,
    /// `font-style: italic`. The face has no italic of its own, so the browser slants it.
    pub italic: bool,
}

impl Style {
    pub const fn new(face: Face, weight: f32, size: f32, line: f32) -> Self {
        Self { face, size, weight, line, tabular: false, spacing: 0.0, italic: false }
    }

    /// The same slanted, as the browser slants a face that has no italic.
    pub const fn italic(self) -> Self {
        Self { italic: true, ..self }
    }

    /// The same with figures of one width.
    pub const fn tabular(self) -> Self {
        Self { tabular: true, ..self }
    }

    /// The same at another weight.
    /// The same with this much letter spacing, in CSS pixels.
    pub const fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    pub const fn weight(self, weight: f32) -> Self {
        Self { weight, ..self }
    }
}

/// The surface the browser's text is drawn on: ClearType asked for, the pixel order unknown,
/// so the fringes become gray, at the browser's contrast and gamma.
pub fn surface_props() -> sk::SurfaceProps {
    sk::SurfaceProps::new_with_text_properties(
        sk::SurfacePropsFlags::empty(),
        sk::PixelGeometry::Unknown,
        1.0,
        0.0,
    )
}

/// The same for a surface the browser could draw ClearType on: its pixel order is known
/// (red, green, blue), which is the case where the layer is opaque all through, as a page over
/// the artwork of a cover is.
pub fn surface_props_lcd() -> sk::SurfaceProps {
    sk::SurfaceProps::new_with_text_properties(
        sk::SurfacePropsFlags::empty(),
        sk::PixelGeometry::RGBH,
        1.0,
        0.0,
    )
}

/// A line of text shaped and ready to draw.
#[derive(Clone, Debug)]
pub struct Shaped {
    blob: Option<sk::TextBlob>,
    /// The advance of the whole line, in CSS pixels: the width the browser gives the text.
    pub width: f32,
    /// The ascent and descent of the first face, rounded as the browser rounds them: the
    /// text's content area is the two together.
    pub ascent: f32,
    pub descent: f32,
}

impl Shaped {
    /// Draws the line with its pen at `x` and its baseline at `baseline`, both in the canvas'
    /// own units.
    pub fn draw(&self, canvas: &sk::Canvas, x: f32, baseline: f32, colour: sk::Color4f) {
        if let Some(blob) = &self.blob {
            let mut paint = sk::Paint::new(colour, None);
            paint.set_anti_alias(true);
            canvas.draw_text_blob(blob, (snap(x), baseline), &paint);
        }
    }

    /// Where the glyphs reach into a band below or above the baseline, as pairs of x from
    /// the pen: what an underline is cut around (`text-decoration-skip-ink`). `band` is the
    /// top and bottom of the stripe, measured from the baseline, down positive.
    pub fn intercepts(&self, band: [f32; 2]) -> Vec<f32> {
        self.blob.as_ref().map(|blob| blob.get_intercepts(band, None)).unwrap_or_default()
    }

    /// The baseline of this text in a line box whose top is at `top`.
    pub fn baseline(&self, top: f32, line: f32) -> f32 {
        baseline(top, line, self.ascent, self.descent)
    }
}

/// Where the browser puts the baseline in a line box: the space the line has over the text's
/// content area is split in two, the upper half rounded down to a whole pixel (LayoutNG does
/// that, for its older layout's sake), and the baseline is one ascent below it.
pub fn baseline(top: f32, line: f32, ascent: f32, descent: f32) -> f32 {
    top + ((line - (ascent + descent)) / 2.0).floor() + ascent
}

/// A length as the browser keeps one for layout: in 64ths of a pixel, what does not fit cut
/// off downward (a label centered in a button lands there).
pub fn snap(value: f32) -> f32 {
    (value * 64.0).floor() / 64.0
}

struct Paragraph {
    text: String,
    style: Style,
    width: f32,
    lines: Vec<Shaped>,
    used: bool,
}

/// The fonts, made once: each face at each weight and size is a font of its own, since the
/// variation axes are set on the face.
pub struct Fonts {
    manager: sk::FontMgr,
    shaper: Shaper,
    sans: sk::Typeface,
    display: sk::Typeface,
    mono: [sk::Typeface; 2],
    system: Option<sk::Typeface>,
    made: RefCell<HashMap<(Face, u32, u32, bool), sk::Font>>,
    paragraphs: RefCell<Vec<Paragraph>>,
}

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fonts").field("made", &self.made.borrow().len()).finish_non_exhaustive()
    }
}

/// What can go wrong when the fonts are read.
#[derive(Debug)]
pub struct NoFont(pub &'static str);

impl std::fmt::Display for NoFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the font {} could not be read", self.0)
    }
}

impl std::error::Error for NoFont {}

impl Fonts {
    /// Reads the faces from the program itself, through DirectWrite.
    pub fn new() -> Result<Self, NoFont> {
        let manager = sk::FontMgr::new();
        let read = |data: &'static [u8], name: &'static str| {
            manager.new_from_data(sk::Data::new_copy(data), None).ok_or(NoFont(name))
        };
        Ok(Self {
            shaper: Shaper::new(manager.clone()),
            sans: read(DM_SANS, "DM Sans")?,
            display: read(CORMORANT, "Cormorant Garamond")?,
            mono: [read(DM_MONO_400, "DM Mono 400")?, read(DM_MONO_500, "DM Mono 500")?],
            system: manager.match_family_style("Segoe UI", sk::FontStyle::normal()),
            manager,
            made: RefCell::new(HashMap::new()),
            paragraphs: RefCell::new(Vec::new()),
        })
    }

    /// The font for a style: the face with its axes set, at the style's size, drawn the way
    /// the browser draws.
    pub fn font(&self, style: &Style) -> sk::Font {
        let key = (style.face, style.weight.to_bits(), style.size.to_bits(), style.italic);
        if let Some(font) = self.made.borrow().get(&key) {
            return font.clone();
        }
        let face = match style.face {
            Face::Sans => varied(
                &self.sans,
                &[(*b"wght", style.weight), (*b"opsz", style.size.clamp(9.0, 40.0))],
            ),
            Face::Display => varied(&self.display, &[(*b"wght", style.weight.clamp(300.0, 700.0))]),
            Face::Mono => self.mono[usize::from(style.weight >= 500.0)].clone(),
            Face::System => self.system.clone().unwrap_or_else(|| self.sans.clone()),
        };
        let mut font = sk::Font::from_typeface(face, style.size);
        font.set_edging(sk::font::Edging::SubpixelAntiAlias);
        font.set_subpixel(true);
        font.set_hinting(sk::FontHinting::Normal);
        font.set_linear_metrics(true);
        font.set_baseline_snap(true);
        if style.italic {
            // Skia's synthetic italic, which is the browser's: a quarter of the height.
            font.set_skew_x(-0.25);
        }
        self.made.borrow_mut().insert(key, font.clone());
        font
    }

    /// Shapes one line of text. A letter the face does not have comes from the face Windows
    /// has for it, as in the browser.
    pub fn shape(&self, text: &str, style: &Style) -> Shaped {
        let font = self.font(style);
        let (_, metrics) = font.metrics();
        let ascent = (-metrics.ascent).round();
        let descent = metrics.descent.round();
        if text.is_empty() {
            return Shaped { blob: None, width: 0.0, ascent, descent };
        }
        let mut features = Vec::new();
        if style.face == Face::Display {
            features.push(feature(*b"lnum"));
        }
        if style.tabular {
            features.push(feature(*b"tnum"));
        }
        let mut fonts = Shaper::new_font_mgr_run_iterator(text, &font, self.manager.clone());
        let mut bidi = Shaper::new_bidi_run_iterator(text, 0);
        let mut scripts = Shaper::new_hb_icu_script_run_iterator(text);
        let mut language = Shaper::new_trivial_language_run_iterator("en", text.len());
        let mut runs = Runs { spacing: style.spacing, ..Runs::default() };
        match bidi.as_mut() {
            Some(bidi) => self.shaper.shape_with_iterators_and_features(
                text,
                &mut fonts,
                bidi,
                &mut scripts,
                &mut language,
                &features,
                f32::MAX,
                &mut runs,
            ),
            None => self.shaper.shape(text, &font, true, f32::MAX, &mut runs),
        }
        Shaped { blob: runs.blob(), width: runs.pen, ascent, descent }
    }
}

impl Fonts {
    /// One line of text that is cut with an ellipsis where it passes `width`
    /// (`overflow: hidden; text-overflow: ellipsis; white-space: nowrap`): the most of the text
    /// that fits with the mark after it.
    pub fn elide(&self, text: &str, style: &Style, width: f32) -> Shaped {
        let whole = self.shape(text, style);
        if whole.width <= width + 1.0 / 128.0 {
            return whole;
        }
        // Where each count of characters ends, up to all of them (the text's own end).
        let ends: Vec<usize> =
            text.char_indices().map(|(at, _)| at).chain(Some(text.len())).collect();
        let (mut low, mut high) = (0, ends.len() - 1);
        // The most letters that fit with the mark after them.
        while low < high {
            let middle = (low + high).div_ceil(2);
            let cut = format!("{}\u{2026}", text[..ends[middle]].trim_end());
            if self.shape(&cut, style).width <= width + 1.0 / 128.0 {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        self.shape(&format!("{}\u{2026}", text[..ends[low]].trim_end()), style)
    }

    /// Breaks text into lines no wider than `width`, as a block of text in the browser:
    /// at spaces, a word wider than the line left whole on a line of its own, and at every
    /// line break in the text. Each line is shaped by itself, its spaces at the end left out.
    pub fn wrap(&self, text: &str, style: &Style, width: f32) -> Vec<Shaped> {
        // Taffy measures the same paragraphs repeatedly during a screen crossing.
        // Reuse complete lines so shaping still accounts for kerning and ligatures.
        if let Some(entry) = self
            .paragraphs
            .borrow_mut()
            .iter_mut()
            .find(|entry| entry.width == width && entry.style == *style && entry.text == text)
        {
            entry.used = true;
            return entry.lines.clone();
        }
        let lines = self.wrap_inner(text, style, width);
        let mut paragraphs = self.paragraphs.borrow_mut();
        if paragraphs.len() < 128 && text.len() <= 2048 && lines.len() <= 32 {
            paragraphs.push(Paragraph {
                text: text.to_owned(),
                style: *style,
                width,
                lines: lines.clone(),
                used: true,
            });
        }
        lines
    }

    /// Drop text that left the screen. Only the current layout can benefit the next.
    pub(crate) fn finish_layout(&self) {
        self.paragraphs.borrow_mut().retain_mut(|entry| std::mem::take(&mut entry.used));
    }

    /// One line cut to fit `width` as `text-overflow: ellipsis` cuts it: the most characters
    /// whose text and the ellipsis (U+2026, in the same font) fit together. Chromium sets the
    /// kept text and the ellipsis as two runs, the ellipsis after the advance of the text.
    /// None when the whole line fits.
    pub fn fit(&self, text: &str, style: &Style, width: f32) -> Option<(Shaped, Shaped)> {
        let whole = self.shape(text, style);
        if whole.width <= width {
            return None;
        }
        let tail = self.shape("\u{2026}", style);
        // Where each count of characters ends, up to all of them (the text's own end): a text
        // that all but one character of fits with the ellipsis asks for the last of these.
        let ends: Vec<usize> =
            text.char_indices().map(|(at, _)| at).chain(Some(text.len())).collect();
        // The largest count of characters kept for which the text and the ellipsis fit.
        let (mut low, mut high) = (0, ends.len() - 1);
        let mut best = (self.shape("", style), 0);
        while low < high {
            let middle = (low + high).div_ceil(2);
            let head = self.shape(&text[..ends[middle]], style);
            if head.width + tail.width <= width {
                best = (head, middle);
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        Some((best.0, tail))
    }

    /// The lines of a block of text clamped to `max` of them (`-webkit-line-clamp`): the lines
    /// as `wrap` breaks them, and when there are more than `max`, the last one shown cut so
    /// that the ellipsis fits after it, as Chromium draws the last line of a clamped block. The
    /// ellipsis is the second part, to be drawn after the advance of the last line.
    pub fn clamp(
        &self,
        text: &str,
        style: &Style,
        width: f32,
        max: usize,
    ) -> (Vec<Shaped>, Option<Shaped>) {
        let broken = self.break_lines(text, style, width);
        let max = max.max(1);
        if broken.len() <= max {
            return (broken.iter().map(|line| self.shape(line, style)).collect(), None);
        }
        let mut shown: Vec<Shaped> =
            broken[..max - 1].iter().map(|line| self.shape(line, style)).collect();
        let last = &broken[max - 1];
        let tail = self.shape("\u{2026}", style);
        // The most characters of the line that leave room for the ellipsis after them.
        let ends: Vec<usize> =
            last.char_indices().map(|(at, _)| at).chain(Some(last.len())).collect();
        let (mut low, mut high) = (0, ends.len() - 1);
        while low < high {
            let middle = (low + high).div_ceil(2);
            if self.shape(&last[..ends[middle]], style).width + tail.width <= width + 1.0 / 128.0 {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        shown.push(self.shape(&last[..ends[low]], style));
        (shown, Some(tail))
    }

    fn wrap_inner(&self, text: &str, style: &Style, width: f32) -> Vec<Shaped> {
        self.break_lines(text, style, width).iter().map(|line| self.shape(line, style)).collect()
    }

    /// The lines of `wrap`, as text.
    fn break_lines(&self, text: &str, style: &Style, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_inclusive(' ') {
                let candidate = format!("{line}{word}");
                if !line.is_empty()
                    && self.shape(candidate.trim_end(), style).width > width + 1.0 / 128.0
                {
                    lines.push(line.trim_end().to_owned());
                    line = word.to_string();
                } else {
                    line = candidate;
                }
            }
            lines.push(line.trim_end().to_owned());
        }
        lines
    }
}

fn feature(tag: [u8; 4]) -> sk::shaper::Feature {
    sk::shaper::Feature {
        tag: *sk::FourByteTag::from_chars(
            tag[0] as char,
            tag[1] as char,
            tag[2] as char,
            tag[3] as char,
        ),
        value: 1,
        start: 0,
        end: usize::MAX,
    }
}

#[test]
fn wrapping_reuses_only_matching_lines_in_adjacent_layouts() {
    let fonts = Fonts::new().expect("fonts");
    let text = "one two three";
    let first = fonts.wrap(text, &TOOLTIP, 300.0);
    fonts.finish_layout();
    let again = fonts.wrap(text, &TOOLTIP, 300.0);
    assert_eq!(first[0].width, again[0].width);
    assert_eq!(fonts.paragraphs.borrow().len(), 1);
    assert!(fonts.wrap(text, &TOOLTIP, 1.0).len() > 1);
    let spaced = fonts.wrap(text, &TOOLTIP.spacing(2.0), 300.0);
    assert!(spaced[0].width > again[0].width);
    fonts.wrap("new text", &TOOLTIP, 300.0);
    assert_eq!(fonts.paragraphs.borrow().len(), 4);
    fonts.finish_layout();
    fonts.wrap("new text", &TOOLTIP, 300.0);
    fonts.finish_layout();
    assert_eq!(fonts.paragraphs.borrow().len(), 1);
    fonts.finish_layout();
    assert!(fonts.paragraphs.borrow().is_empty());
}

/// A face with its variation axes set.
fn varied(face: &sk::Typeface, axes: &[([u8; 4], f32)]) -> sk::Typeface {
    use sk::font_arguments::variation_position::Coordinate;
    let coordinates: Vec<Coordinate> = axes
        .iter()
        .map(|(tag, value)| Coordinate {
            axis: sk::FourByteTag::from_chars(
                tag[0] as char,
                tag[1] as char,
                tag[2] as char,
                tag[3] as char,
            ),
            value: *value,
        })
        .collect();
    let arguments = sk::FontArguments::new().set_variation_design_position(
        sk::font_arguments::VariationPosition { coordinates: &coordinates },
    );
    face.clone_with_arguments(&arguments).unwrap_or_else(|| face.clone())
}

/// What the shaper hands over, run by run: the glyphs and where they go, and the pen.
#[derive(Default)]
struct Runs {
    runs: Vec<(sk::Font, Vec<sk::GlyphId>, Vec<sk::Point>)>,
    pen: f32,
    spacing: f32,
}

impl Runs {
    fn blob(&self) -> Option<sk::TextBlob> {
        let mut builder = sk::TextBlobBuilder::new();
        for (font, glyphs, places) in &self.runs {
            let (to_glyphs, to_places) = builder.alloc_run_pos(font, glyphs.len(), None);
            to_glyphs.copy_from_slice(glyphs);
            to_places.copy_from_slice(places);
        }
        builder.make()
    }
}

impl RunHandler for Runs {
    fn begin_line(&mut self) {}

    fn run_info(&mut self, _: &RunInfo) {}

    fn commit_run_info(&mut self) {}

    fn run_buffer(&mut self, info: &RunInfo) -> Buffer<'_> {
        let count = info.glyph_count;
        self.runs.push((info.font.clone(), vec![0; count], vec![sk::Point::default(); count]));
        let pen = self.pen;
        let (_, glyphs, places) = self.runs.last_mut().expect("the run was just pushed");
        Buffer::new(glyphs, places, sk::Point::new(pen, 0.0))
    }

    fn commit_run_buffer(&mut self, info: &RunInfo) {
        let spacing = self.spacing;
        if spacing != 0.0
            && let Some((_, _, places)) = self.runs.last_mut()
        {
            for (index, place) in places.iter_mut().enumerate() {
                place.x += spacing * index as f32;
            }
        }
        self.pen += info.advance.x + spacing * info.glyph_count as f32;
    }

    fn commit_line(&mut self) {}
}

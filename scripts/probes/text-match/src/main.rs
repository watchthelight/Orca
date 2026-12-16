// <wtl> project: orca | file: scripts/probes/text-match/src/main.rs | author: watchthelight </wtl>
//! Draws Orca's own words with two Rust text renderers and lays the result over the picture the
//! WebView2 window made of the same words (docs/decisions/0025).
//!
//!   text-match <runs.json> <browser.png> <fonts folder> <out folder>
//!
//! `runs.json` and `browser.png` come from a page of the program: known lines on a flat ground,
//! with the place the browser gave each line. The fonts folder holds the three shipped faces
//! unpacked to TrueType (`dm-sans.ttf`, `cormorant.ttf`, `dm-mono-400.ttf`).
//!
//! Three renderers are tried, each over a sweep of the settings a program can choose, and for
//! each the settings that come closest over all lines are reported:
//!
//! - Skia through its DirectWrite font manager, which is what the browser itself draws with,
//!   asking for plain gray text and asking for ClearType text on a surface that names no pixel
//!   layout (Skia then turns the ClearType mask into gray);
//! - swash, the rasterizer under several Rust toolkits, with its own shaper, gray;
//! - Skia's own path filler on the outlines the font file gives, without hinting.
//!
//! A fifth word after the out folder: `raw` writes every renderer's picture for one setting
//! (TEXT_MATCH_GAMMA, TEXT_MATCH_CONTRAST), `opsz` tells which optical size comes closest.

use std::{env, fs, path::Path};

use skia_safe as sk;

#[derive(Clone, Debug)]
struct Run {
    family: String,
    size: f32,
    weight: f32,
    text: String,
    color: [u8; 3],
    bg: [u8; 3],
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    baseline: f32,
}

struct Reference {
    dpr: f32,
    runs: Vec<Run>,
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

/// The few fields of the runs file, read without a JSON crate: the file is ours and flat.
fn read_runs(text: &str) -> (f32, Vec<Run>) {
    let number = |block: &str, key: &str| -> f32 {
        let at = block.find(&format!("\"{key}\":")).unwrap() + key.len() + 3;
        let rest = block[at..].trim_start();
        let end = rest.find([',', '\n', '}']).unwrap();
        rest[..end].trim().parse().unwrap()
    };
    let string = |block: &str, key: &str| -> String {
        let at = block.find(&format!("\"{key}\":")).unwrap() + key.len() + 3;
        let rest = &block[at..];
        let open = rest.find('"').unwrap() + 1;
        let close = rest[open..].find('"').unwrap();
        rest[open..open + close].to_string()
    };
    let triple = |block: &str, key: &str| -> [u8; 3] {
        let at = block.find(&format!("\"{key}\":")).unwrap();
        let open = block[at..].find('[').unwrap() + at + 1;
        let close = block[open..].find(']').unwrap() + open;
        let mut values = block[open..close].split(',').map(|v| v.trim().parse::<u8>().unwrap());
        [values.next().unwrap(), values.next().unwrap(), values.next().unwrap()]
    };
    let dpr = number(text, "dpr");
    let list = &text[text.find("\"runs\":").unwrap()..];
    let mut runs = Vec::new();
    for block in list.split("\"family\":").skip(1) {
        let block = format!("\"family\":{block}");
        runs.push(Run {
            family: string(&block, "family"),
            size: number(&block, "size"),
            weight: number(&block, "weight"),
            text: string(&block, "text"),
            color: triple(&block, "color"),
            bg: triple(&block, "bg"),
            x: number(&block, "x"),
            top: number(&block, "top"),
            w: number(&block, "w"),
            h: number(&block, "h"),
            baseline: number(&block, "baseline"),
        });
    }
    (dpr, runs)
}

fn face_file(family: &str) -> &'static str {
    if family.starts_with("DM Sans") {
        "dm-sans.ttf"
    } else if family.starts_with("Cormorant") {
        "cormorant.ttf"
    } else {
        "dm-mono-400.ttf"
    }
}

/// The variation settings the browser uses for a line: the weight asked for, and for the face
/// with an optical size axis the size, in CSS pixels or in device pixels.
fn axes(run: &Run, dpr: f32, optical_in_device_pixels: bool) -> Vec<(&'static str, f32)> {
    match face_file(&run.family) {
        "dm-sans.ttf" => {
            let asked = env::var("TEXT_MATCH_OPSZ").ok().and_then(|text| text.parse::<f32>().ok());
            let optical =
                asked.unwrap_or(if optical_in_device_pixels { run.size * dpr } else { run.size });
            vec![("wght", run.weight), ("opsz", optical.clamp(9.0, 40.0))]
        }
        "cormorant.ttf" => vec![("wght", run.weight)],
        _ => vec![],
    }
}

#[derive(Clone, Copy, Debug)]
struct SkiaSettings {
    hinting: sk::FontHinting,
    linear_metrics: bool,
    contrast: f32,
    gamma: f32,
    optical_in_device_pixels: bool,
    /// Ask for ClearType text. On a surface that names no pixel layout Skia then makes the
    /// ClearType mask and turns it into gray, which is another picture than plain gray text.
    clear_type_asked: bool,
}

fn skia_picture(
    reference: &Reference,
    fonts: &Path,
    settings: SkiaSettings,
) -> (Vec<u8>, Vec<f32>) {
    let (width, height) = (reference.width as i32, reference.height as i32);
    let props = sk::SurfaceProps::new_with_text_properties(
        sk::SurfacePropsFlags::empty(),
        sk::PixelGeometry::Unknown,
        settings.contrast,
        settings.gamma,
    );
    let info =
        sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let mut surface = sk::surfaces::raster(&info, None, Some(&props)).unwrap();
    let manager = sk::FontMgr::new();
    let shaper = sk::Shaper::new(manager.clone());
    let canvas = surface.canvas();
    canvas.clear(sk::Color::WHITE);
    let mut widths = Vec::new();
    // The grounds first: each line's own ground behind its box.
    for run in &reference.runs {
        let mut paint = sk::Paint::default();
        paint.set_color(sk::Color::from_rgb(run.bg[0], run.bg[1], run.bg[2]));
        let d = reference.dpr;
        canvas.draw_rect(
            sk::Rect::from_xywh(
                ((run.x - 6.0) * d).floor(),
                ((run.top - 6.0) * d).floor(),
                ((run.w + 12.0) * d).ceil(),
                ((run.h + 12.0) * d).ceil(),
            ),
            &paint,
        );
    }
    for run in &reference.runs {
        let data = fs::read(fonts.join(face_file(&run.family))).unwrap();
        let base = manager.new_from_data(sk::Data::new_copy(&data), None).unwrap();
        let coordinates: Vec<sk::font_arguments::variation_position::Coordinate> =
            axes(run, reference.dpr, settings.optical_in_device_pixels)
                .iter()
                .map(|(tag, value)| {
                    let t = tag.as_bytes();
                    sk::font_arguments::variation_position::Coordinate {
                        axis: sk::FourByteTag::from_chars(
                            t[0] as char,
                            t[1] as char,
                            t[2] as char,
                            t[3] as char,
                        ),
                        value: *value,
                    }
                })
                .collect();
        let arguments = sk::FontArguments::new().set_variation_design_position(
            sk::font_arguments::VariationPosition { coordinates: &coordinates },
        );
        let face = base.clone_with_arguments(&arguments).unwrap();
        let mut font = sk::Font::from_typeface(face, run.size * reference.dpr);
        font.set_subpixel(true);
        font.set_edging(if settings.clear_type_asked {
            sk::font::Edging::SubpixelAntiAlias
        } else {
            sk::font::Edging::AntiAlias
        });
        font.set_hinting(settings.hinting);
        font.set_linear_metrics(settings.linear_metrics);
        font.set_baseline_snap(true);
        let (_, metrics) = font.metrics();
        let (blob, end) =
            shaper.shape_text_blob(&run.text, &font, true, 100_000.0, (0.0, 0.0)).unwrap();
        // The shaper gives no advance for the line: the width is not compared for this renderer.
        let _ = end;
        widths.push(f32::NAN);
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(sk::Color::from_rgb(run.color[0], run.color[1], run.color[2]));
        // The shaper puts the top of the line at its offset: the baseline is one ascent lower.
        canvas.draw_text_blob(
            &blob,
            (run.x * reference.dpr, run.baseline * reference.dpr + metrics.ascent),
            &paint,
        );
    }
    let mut bytes = vec![0u8; (width * height * 4) as usize];
    let out =
        sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    assert!(surface.read_pixels(&out, &mut bytes, (width * 4) as usize, (0, 0)));
    let rgb = bytes.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    (rgb, widths)
}

#[derive(Clone, Copy, Debug)]
struct SwashSettings {
    hint: bool,
    /// The exponent the coverage is blended in: 1.0 blends the stored values, 2.2 blends light.
    blend_gamma: f32,
    optical_in_device_pixels: bool,
}

fn swash_picture(
    reference: &Reference,
    fonts: &Path,
    settings: SwashSettings,
) -> (Vec<u8>, Vec<f32>) {
    use swash::scale::{Render, ScaleContext, Source};
    use swash::shape::ShapeContext;
    use swash::zeno::{Format, Vector};
    let (width, height) = (reference.width as usize, reference.height as usize);
    let mut rgb = vec![255u8; width * height * 3];
    let d = reference.dpr;
    for run in &reference.runs {
        let (x0, y0) = (((run.x - 6.0) * d).floor() as i64, ((run.top - 6.0) * d).floor() as i64);
        let (w, h) = (((run.w + 12.0) * d).ceil() as i64, ((run.h + 12.0) * d).ceil() as i64);
        for y in y0.max(0)..(y0 + h).min(height as i64) {
            for x in x0.max(0)..(x0 + w).min(width as i64) {
                let at = (y as usize * width + x as usize) * 3;
                rgb[at..at + 3].copy_from_slice(&run.bg);
            }
        }
    }
    let mut shaping = ShapeContext::new();
    let mut scaling = ScaleContext::new();
    let mut widths = Vec::new();
    for run in &reference.runs {
        let data = fs::read(fonts.join(face_file(&run.family))).unwrap();
        let font = swash::FontRef::from_index(&data, 0).unwrap();
        let variations = axes(run, d, settings.optical_in_device_pixels);
        let px = run.size * d;
        let mut shaper =
            shaping.builder(font).size(px).variations(variations.iter().copied()).build();
        shaper.add_str(&run.text);
        let mut placed = Vec::new();
        let mut pen = 0.0f32;
        shaper.shape_with(|cluster| {
            for glyph in cluster.glyphs {
                placed.push((glyph.id, pen + glyph.x, glyph.y));
                pen += glyph.advance;
            }
        });
        widths.push(pen);
        let mut scaler = scaling
            .builder(font)
            .size(px)
            .hint(settings.hint)
            .variations(variations.iter().copied())
            .build();
        for (id, gx, gy) in placed {
            let x = run.x * d + gx;
            let y = run.baseline * d - gy;
            let (whole_x, whole_y) = (x.floor(), y.floor());
            let Some(image) = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(Vector::new(x - whole_x, whole_y - y))
                .render(&mut scaler, id)
            else {
                continue;
            };
            let left = whole_x as i64 + image.placement.left as i64;
            let top = whole_y as i64 - image.placement.top as i64;
            for row in 0..image.placement.height as i64 {
                for column in 0..image.placement.width as i64 {
                    let (px_x, px_y) = (left + column, top + row);
                    if px_x < 0 || px_y < 0 || px_x >= width as i64 || px_y >= height as i64 {
                        continue;
                    }
                    let coverage =
                        image.data[(row * image.placement.width as i64 + column) as usize] as f32
                            / 255.0;
                    let at = (px_y as usize * width + px_x as usize) * 3;
                    for channel in 0..3 {
                        let g = settings.blend_gamma;
                        let under = (rgb[at + channel] as f32 / 255.0).powf(g);
                        let over = (run.color[channel] as f32 / 255.0).powf(g);
                        let mixed = (under + (over - under) * coverage).powf(1.0 / g);
                        rgb[at + channel] = (mixed * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    (rgb, widths)
}

#[derive(Clone, Copy, Debug)]
struct OutlineSettings {
    contrast: f32,
    gamma: f32,
    optical_in_device_pixels: bool,
}

/// Collects one glyph's outline as a Skia path, one unit to the em, the y axis downward.
struct PathPen {
    path: sk::PathBuilder,
    scale: f32,
}

impl skrifa::outline::OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to((x * self.scale, -y * self.scale));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to((x * self.scale, -y * self.scale));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to((cx0 * self.scale, -cy0 * self.scale), (x * self.scale, -y * self.scale));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.path.cubic_to(
            (cx0 * self.scale, -cy0 * self.scale),
            (cx1 * self.scale, -cy1 * self.scale),
            (x * self.scale, -y * self.scale),
        );
    }
    fn close(&mut self) {
        self.path.close();
    }
}

/// The third way: the face's outlines as the font file gives them, without hinting, handed to
/// Skia as a typeface of our own, so that Skia's own filler and its text gamma draw them.
fn outline_picture(
    reference: &Reference,
    fonts: &Path,
    settings: OutlineSettings,
) -> (Vec<u8>, Vec<f32>) {
    use skrifa::MetadataProvider;
    use swash::shape::ShapeContext;
    let (width, height) = (reference.width as i32, reference.height as i32);
    let props = sk::SurfaceProps::new_with_text_properties(
        sk::SurfacePropsFlags::empty(),
        sk::PixelGeometry::Unknown,
        settings.contrast,
        settings.gamma,
    );
    let info =
        sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Premul, None);
    let mut surface = sk::surfaces::raster(&info, None, Some(&props)).unwrap();
    let canvas = surface.canvas();
    canvas.clear(sk::Color::WHITE);
    let d = reference.dpr;
    for run in &reference.runs {
        let mut paint = sk::Paint::default();
        paint.set_color(sk::Color::from_rgb(run.bg[0], run.bg[1], run.bg[2]));
        canvas.draw_rect(
            sk::Rect::from_xywh(
                ((run.x - 6.0) * d).floor(),
                ((run.top - 6.0) * d).floor(),
                ((run.w + 12.0) * d).ceil(),
                ((run.h + 12.0) * d).ceil(),
            ),
            &paint,
        );
    }
    let mut shaping = ShapeContext::new();
    let mut widths = Vec::new();
    for run in &reference.runs {
        let data = fs::read(fonts.join(face_file(&run.family))).unwrap();
        let variations = axes(run, d, settings.optical_in_device_pixels);
        let px = run.size * d;
        let mut shaper = shaping
            .builder(swash::FontRef::from_index(&data, 0).unwrap())
            .size(px)
            .variations(variations.iter().copied())
            .build();
        shaper.add_str(&run.text);
        let (mut ids, mut places, mut pen) = (Vec::new(), Vec::new(), 0.0f32);
        shaper.shape_with(|cluster| {
            for glyph in cluster.glyphs {
                ids.push(glyph.id);
                places.push(sk::Point::new(pen + glyph.x, -glyph.y));
                pen += glyph.advance;
            }
        });
        widths.push(pen);
        let font = skrifa::FontRef::new(&data).unwrap();
        let location = font.axes().location(variations.iter().copied());
        let outlines = font.outline_glyphs();
        let scale =
            1.0 / font.metrics(skrifa::instance::Size::unscaled(), &location).units_per_em as f32;
        let mut builder = sk::utils::CustomTypefaceBuilder::new();
        let mut seen = std::collections::BTreeSet::new();
        for id in &ids {
            if !seen.insert(*id) {
                continue;
            }
            let mut pen = PathPen { path: sk::PathBuilder::new(), scale };
            if let Some(glyph) = outlines.get(skrifa::GlyphId::new(*id as u32)) {
                glyph
                    .draw(
                        skrifa::outline::DrawSettings::unhinted(
                            skrifa::instance::Size::unscaled(),
                            &location,
                        ),
                        &mut pen,
                    )
                    .unwrap();
            }
            builder.set_glyph(*id, 0.0, &pen.path.detach());
        }
        let mut face = sk::Font::from_typeface(builder.detach().unwrap(), px);
        face.set_subpixel(true);
        face.set_edging(sk::font::Edging::AntiAlias);
        face.set_hinting(sk::FontHinting::None);
        face.set_linear_metrics(true);
        face.set_baseline_snap(true);
        let mut paint = sk::Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(sk::Color::from_rgb(run.color[0], run.color[1], run.color[2]));
        canvas.draw_glyphs_at(
            &ids,
            places.as_slice(),
            (run.x * d, run.baseline * d),
            &face,
            &paint,
        );
    }
    let mut bytes = vec![0u8; (width * height * 4) as usize];
    let out =
        sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    assert!(surface.read_pixels(&out, &mut bytes, (width * 4) as usize, (0, 0)));
    (bytes.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect(), widths)
}

#[derive(Clone, Copy, Default, Debug)]
struct Difference {
    /// Pixels of the line's box.
    pixels: u32,
    /// Pixels the browser drew text on: more than 3 levels from the ground.
    inked: u32,
    /// Pixels more than 3 levels apart in some channel, and more than 16.
    over_3: u32,
    over_16: u32,
    worst: u32,
    /// The sum of the largest channel difference of every pixel.
    sum: u64,
}

fn difference(reference: &Reference, run: &Run, candidate: &[u8]) -> Difference {
    let d = reference.dpr;
    let (x0, y0) = (
        ((run.x - 3.0) * d).floor().max(0.0) as usize,
        ((run.top - 3.0) * d).floor().max(0.0) as usize,
    );
    let (x1, y1) = (
        (((run.x + run.w + 3.0) * d).ceil() as usize).min(reference.width as usize),
        (((run.top + run.h + 3.0) * d).ceil() as usize).min(reference.height as usize),
    );
    let mut out = Difference::default();
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y * reference.width as usize + x) * 3;
            let mut apart = 0u32;
            let mut from_ground = 0u32;
            for channel in 0..3 {
                apart =
                    apart.max(reference.rgb[at + channel].abs_diff(candidate[at + channel]) as u32);
                from_ground =
                    from_ground.max(reference.rgb[at + channel].abs_diff(run.bg[channel]) as u32);
            }
            out.pixels += 1;
            out.inked += (from_ground > 3) as u32;
            out.over_3 += (apart > 3) as u32;
            out.over_16 += (apart > 16) as u32;
            out.worst = out.worst.max(apart);
            out.sum += apart as u64;
        }
    }
    out
}

fn total(reference: &Reference, candidate: &[u8]) -> (u64, u32, u32, u32) {
    let mut sum = (0u64, 0u32, 0u32, 0u32);
    for run in &reference.runs {
        let one = difference(reference, run, candidate);
        sum = (sum.0 + one.sum, sum.1 + one.over_3, sum.2 + one.over_16, sum.3 + one.inked);
    }
    sum
}

fn report(name: &str, reference: &Reference, candidate: &[u8], widths: &[f32]) {
    println!("{name}");
    println!(
        "  {:<34} {:>4} {:>4} {:>6} {:>7} {:>7} {:>5} {:>9} {:>9}",
        "line", "px", "wght", "inked", "over 3", "over 16", "worst", "width", "browser"
    );
    for (run, width) in reference.runs.iter().zip(widths) {
        let one = difference(reference, run, candidate);
        println!(
            "  {:<34} {:>4} {:>4} {:>6} {:>7} {:>7} {:>5} {:>9.3} {:>9.3}",
            format!("{} ({})", run.text, if run.bg[0] > 128 { "light" } else { "dark" }),
            run.size,
            run.weight,
            one.inked,
            one.over_3,
            one.over_16,
            one.worst,
            width / reference.dpr,
            run.w
        );
    }
    let (sum, over_3, over_16, inked) = total(reference, candidate);
    println!(
        "  all lines: inked {inked}, more than 3 levels apart {over_3}, more than 16 apart {over_16}, summed difference {sum}"
    );
}

/// The browser's picture, the candidate and where they differ, side by side and enlarged.
fn sheet(reference: &Reference, candidate: &[u8], run: &Run, file: &Path) {
    let d = reference.dpr;
    let (x0, y0) = (
        ((run.x - 3.0) * d).floor().max(0.0) as u32,
        ((run.top - 3.0) * d).floor().max(0.0) as u32,
    );
    let (w, h) = (
        (((run.w + 6.0) * d).ceil() as u32).min(reference.width - x0),
        (((run.h + 6.0) * d).ceil() as u32).min(reference.height - y0),
    );
    let zoom = 5u32;
    let mut out =
        image::RgbImage::from_pixel(w * zoom, (h * 3 + 2) * zoom, image::Rgb([255, 0, 255]));
    for y in 0..h {
        for x in 0..w {
            let at = (((y0 + y) * reference.width + x0 + x) * 3) as usize;
            let browser = [reference.rgb[at], reference.rgb[at + 1], reference.rgb[at + 2]];
            let ours = [candidate[at], candidate[at + 1], candidate[at + 2]];
            let apart = (0..3).map(|c| browser[c].abs_diff(ours[c])).max().unwrap();
            let shown = 255u8.saturating_sub(apart.saturating_mul(8));
            for (row, pixel) in [(0, browser), (h + 1, ours), (2 * h + 2, [shown, shown, shown])] {
                for zy in 0..zoom {
                    for zx in 0..zoom {
                        out.put_pixel(x * zoom + zx, (row + y) * zoom + zy, image::Rgb(pixel));
                    }
                }
            }
        }
    }
    out.save(file).unwrap();
}

fn main() {
    let arguments: Vec<String> = env::args().collect();
    let (runs_file, picture_file, fonts, out) =
        (&arguments[1], &arguments[2], Path::new(&arguments[3]), Path::new(&arguments[4]));
    let (dpr, runs) = read_runs(&fs::read_to_string(runs_file).unwrap());
    let picture = image::open(picture_file).unwrap().to_rgb8();
    let reference = Reference {
        dpr,
        runs,
        width: picture.width(),
        height: picture.height(),
        rgb: picture.into_raw(),
    };
    fs::create_dir_all(out).unwrap();
    println!(
        "browser picture {} by {} at scale {}, {} lines",
        reference.width,
        reference.height,
        reference.dpr,
        reference.runs.len()
    );

    // With a third word after the out folder ("raw"), the pictures are also written as they
    // come with no text contrast and a gamma of 1, for a look at the coverage itself.
    if arguments.get(5).is_some_and(|word| word == "raw") {
        let number = |name: &str, otherwise: f32| {
            env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(otherwise)
        };
        let (contrast, gamma) =
            (number("TEXT_MATCH_CONTRAST", 0.0), number("TEXT_MATCH_GAMMA", 1.0));
        let save = |name: &str, rgb: &[u8]| {
            image::RgbImage::from_raw(reference.width, reference.height, rgb.to_vec())
                .unwrap()
                .save(out.join(name))
                .unwrap()
        };
        for (name, hinting) in [
            ("none", sk::FontHinting::None),
            ("slight", sk::FontHinting::Slight),
            ("normal", sk::FontHinting::Normal),
            ("full", sk::FontHinting::Full),
        ] {
            for linear_metrics in [false, true] {
                let (picture, widths) = skia_picture(
                    &reference,
                    fonts,
                    SkiaSettings {
                        hinting,
                        linear_metrics,
                        contrast,
                        gamma,
                        optical_in_device_pixels: false,
                        clear_type_asked: true,
                    },
                );
                save(
                    &format!(
                        "raw-dw-{name}-{}.png",
                        if linear_metrics { "linear" } else { "fitted" }
                    ),
                    &picture,
                );
                println!(
                    "raw-dw-{name}-{linear_metrics}: widths {:?}",
                    widths
                        .iter()
                        .step_by(2)
                        .map(|w| (w / reference.dpr * 100.0).round() / 100.0)
                        .collect::<Vec<_>>()
                );
            }
        }
        save(
            "raw-outline.png",
            &outline_picture(
                &reference,
                fonts,
                OutlineSettings { contrast, gamma, optical_in_device_pixels: false },
            )
            .0,
        );
        save(
            "raw-swash.png",
            &swash_picture(
                &reference,
                fonts,
                SwashSettings { hint: false, blend_gamma: 1.0, optical_in_device_pixels: false },
            )
            .0,
        );
        save(
            "raw-swash-hinted.png",
            &swash_picture(
                &reference,
                fonts,
                SwashSettings { hint: true, blend_gamma: 1.0, optical_in_device_pixels: false },
            )
            .0,
        );
        return;
    }

    // With "opsz" after the out folder: which optical size comes closest for each line, the
    // outlines filled by Skia with the settings given in TEXT_MATCH_GAMMA and TEXT_MATCH_CONTRAST.
    if arguments.get(5).is_some_and(|word| word == "opsz") {
        let number = |name: &str, otherwise: f32| {
            env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(otherwise)
        };
        let settings = OutlineSettings {
            contrast: number("TEXT_MATCH_CONTRAST", 1.0),
            gamma: number("TEXT_MATCH_GAMMA", 2.2),
            optical_in_device_pixels: false,
        };
        let mut table: Vec<Vec<u64>> = Vec::new();
        let sizes: Vec<f32> = (18..=80).map(|half| half as f32 / 2.0).collect();
        for size in &sizes {
            // SAFETY: one thread, and nothing else reads the environment meanwhile.
            unsafe { env::set_var("TEXT_MATCH_OPSZ", size.to_string()) };
            let (picture, _) = outline_picture(&reference, fonts, settings);
            table.push(
                reference
                    .runs
                    .iter()
                    .map(|run| difference(&reference, run, &picture).sum)
                    .collect(),
            );
        }
        for (index, run) in reference.runs.iter().enumerate() {
            let (best, least) = table
                .iter()
                .enumerate()
                .map(|(row, sums)| (row, sums[index]))
                .min_by_key(|(_, sum)| *sum)
                .unwrap();
            let own = sizes
                .iter()
                .position(|size| (*size - run.size).abs() < 0.01)
                .map(|row| table[row][index]);
            println!(
                "  {:<34} {:<5} {:>4}px: closest at opsz {:>5} (summed difference {least}), at its own size {:?}",
                run.text,
                if run.bg[0] > 128 { "light" } else { "dark" },
                run.size,
                sizes[best],
                own
            );
        }
        return;
    }

    let mut best: Option<(u64, SkiaSettings)> = None;
    let mut tried = 0;
    for clear_type_asked in [false, true] {
        for hinting in [
            sk::FontHinting::None,
            sk::FontHinting::Slight,
            sk::FontHinting::Normal,
            sk::FontHinting::Full,
        ] {
            for linear_metrics in [false, true] {
                for contrast in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    for gamma in [0.0, 1.0, 1.2, 1.4, 1.8, 2.2] {
                        let settings = SkiaSettings {
                            hinting,
                            linear_metrics,
                            contrast,
                            gamma,
                            optical_in_device_pixels: false,
                            clear_type_asked,
                        };
                        let (picture, _) = skia_picture(&reference, fonts, settings);
                        let (sum, ..) = total(&reference, &picture);
                        tried += 1;
                        if best.is_none_or(|(least, _)| sum < least) {
                            best = Some((sum, settings));
                        }
                    }
                }
            }
        }
    }
    let (_, settings) = best.unwrap();
    let (skia, widths) = skia_picture(&reference, fonts, settings);
    report(
        &format!("Skia with DirectWrite, the closest of {tried} settings: {settings:?}"),
        &reference,
        &skia,
        &widths,
    );

    let mut best: Option<(u64, SwashSettings)> = None;
    for hint in [false, true] {
        for blend_gamma in [1.0, 1.4, 1.8, 2.2] {
            for optical_in_device_pixels in [false, true] {
                let settings = SwashSettings { hint, blend_gamma, optical_in_device_pixels };
                let (picture, _) = swash_picture(&reference, fonts, settings);
                let (sum, ..) = total(&reference, &picture);
                if best.is_none_or(|(least, _)| sum < least) {
                    best = Some((sum, settings));
                }
            }
        }
    }
    let (_, settings) = best.unwrap();
    let (swash, widths) = swash_picture(&reference, fonts, settings);
    report(
        &format!("swash, the closest of 16 settings: {settings:?}"),
        &reference,
        &swash,
        &widths,
    );

    let mut best: Option<(u64, OutlineSettings)> = None;
    let mut tried = 0;
    for step in 0..=8 {
        for gamma in [1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2] {
            for optical_in_device_pixels in [false, true] {
                let settings = OutlineSettings {
                    contrast: step as f32 / 8.0,
                    gamma,
                    optical_in_device_pixels,
                };
                let (picture, _) = outline_picture(&reference, fonts, settings);
                let (sum, ..) = total(&reference, &picture);
                tried += 1;
                if best.is_none_or(|(least, _)| sum < least) {
                    best = Some((sum, settings));
                }
            }
        }
    }
    let (_, settings) = best.unwrap();
    let (outline, widths) = outline_picture(&reference, fonts, settings);
    report(
        &format!(
            "Skia filling the face's own outlines, the closest of {tried} settings: {settings:?}"
        ),
        &reference,
        &outline,
        &widths,
    );

    for (index, run) in reference.runs.iter().enumerate() {
        sheet(&reference, &outline, run, &out.join(format!("outline-{index:02}.png")));
        sheet(&reference, &skia, run, &out.join(format!("skia-{index:02}.png")));
        sheet(&reference, &swash, run, &out.join(format!("swash-{index:02}.png")));
    }
}

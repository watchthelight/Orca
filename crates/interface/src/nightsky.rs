// <wtl> project: orca | file: crates/interface/src/nightsky.rs | author: watchthelight </wtl>
//! The night sky behind the window (chrome/Stars.svelte, lib/nightsky.ts,
//! docs/design/milky-way.md): the Milky Way from NASA's map and the stars of the Hipparcos
//! catalogue, both turned by one matrix from J2000 to the listener's horizon, so the two stand
//! together.
//!
//! 2.5.6 draws them with two WebGL 2 programs. Here the same two are Skia runtime effects,
//! with the GLSL kept nearly line for line:
//!
//! - The Milky Way is one effect over the whole window. The map that ships (4096 by 2048, kept
//!   as four levels of a pyramid, since a runtime effect cannot pick a level per pixel by
//!   itself), its colour map, and where the window needs more pixels the finer level from the
//!   data folder, are its children. The page's tile paging is not needed: a finer level is
//!   put together once and held whole.
//! - A star is a point whose light is a Gaussian integrated over each pixel, sized in device
//!   pixels. Each is a small square, added to what is there (`BlendMode::Plus`, GL's
//!   `ONE, ONE`). On the card all of them are one mesh and one draw, as 2.5.6 draws them in one
//!   WebGL call; without the card (the processor draws no meshes) each is a rectangle with the
//!   second effect.
//!
//! Both are drawn into a layer of one sample at the window's device pixels and laid over the
//! ground, as the browser lays the canvas. Where the maps cannot be read the seeded stars of
//! lib/stars.ts stand in, as they do where WebGL 2 is missing.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use orca_ui::sk;

use crate::heavens::{self, Matrix};

/// The Milky Way that ships with Orca, its colour and the stars, as the program carries them.
static GLOW_4K: &[u8] = include_bytes!("../../../apps/desktop/src/assets/sky/glow-4k.bin");
static COLOUR: &[u8] = include_bytes!("../../../apps/desktop/src/assets/sky/colour.bin");
static STARS: &[u8] = include_bytes!("../../../apps/desktop/src/assets/sky/stars.bin");

/// How bright the Milky Way's brightest part is drawn, 0 to 1. It lies behind text.
pub const GLOW_GAIN: f64 = 0.32;
/// How bright the brightest star is drawn at its centre, 0 to 1.
pub const STAR_GAIN: f64 = 0.9;
/// How much of the map's colour the Milky Way keeps: the eye sees it nearly grey.
pub const GLOW_COLOUR: f64 = 0.35;

/// The finer maps that do not ship: level, file, size in bytes (crates/app/src/skymap.rs).
const FINER: [(u32, &str, u64); 2] =
    [(8192, "glow-8k.bin", 17_537_837), (16384, "glow-16k.bin", 60_782_200)];

/// The day the reference pictures fix (scripts/ab/reference.mjs `--night`): 2026-12-16 at
/// midnight UTC, in seconds since 1970. The held time of the dial is minutes after it, and the
/// place is 40 degrees north and 0 east, which is what 2.5.6 uses with no place set in a window
/// whose time zone is UTC.
pub const REFERENCE_DAY: f64 = 1_797_379_200.0;
/// The latitude and longitude the sky is seen from when no place is set, in that window.
pub const REFERENCE_PLACE: (f64, f64) = (40.0, 0.0);

/// The folder 2.5.6 keeps the finer maps in (`skymap.rs`, `folder`): `ORCA_DEV_SKY_DIR` if
/// set, else `sky` under the app's data folder.
pub fn default_sky_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ORCA_DEV_SKY_DIR") {
        return Some(PathBuf::from(dir));
    }
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("org.watchthelight.orca").join("sky"))
}

// ---- the tile files (lib/skytiles.ts) ------------------------------------------------------

struct TileFile<'a> {
    width: usize,
    height: usize,
    tile: usize,
    channels: usize,
    columns: usize,
    rows: usize,
    index: Vec<(usize, usize)>,
    bytes: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

/// Reads the head of a tile file: "ORCASKY1", then little-endian u32 width, height, tile,
/// channels and count, then count pairs of (offset, length), then the tiles, each deflated on
/// its own.
fn read_tile_file(bytes: &[u8]) -> Result<TileFile<'_>, String> {
    if bytes.len() < 28 || &bytes[..8] != b"ORCASKY1" {
        return Err("not a sky tile file".into());
    }
    let (width, height, tile, channels, count) =
        (word(bytes, 8), word(bytes, 12), word(bytes, 16), word(bytes, 20), word(bytes, 24));
    if tile == 0
        || width % tile != 0
        || height % tile != 0
        || (width / tile) * (height / tile) != count
    {
        return Err("sky tile file does not add up".into());
    }
    if 28 + count * 8 > bytes.len() {
        return Err("sky tile file is cut short".into());
    }
    let mut index = Vec::with_capacity(count);
    for i in 0..count {
        let (offset, length) = (word(bytes, 28 + i * 8), word(bytes, 32 + i * 8));
        if offset + length > bytes.len() {
            return Err("sky tile file is cut short".into());
        }
        index.push((offset, length));
    }
    Ok(TileFile {
        width,
        height,
        tile,
        channels,
        columns: width / tile,
        rows: height / tile,
        index,
        bytes,
    })
}

/// The whole picture of a tile file, width by height by channels: each tile is inflated and its
/// own pixels (inside the border of one pixel it carries from its neighbours) put in place.
fn assemble(file: &TileFile<'_>) -> Result<Vec<u8>, String> {
    let side = file.tile + 2;
    let mut out = vec![0u8; file.width * file.height * file.channels];
    for row in 0..file.rows {
        for column in 0..file.columns {
            let (offset, length) = file.index[row * file.columns + column];
            let pixels =
                miniz_oxide::inflate::decompress_to_vec_zlib(&file.bytes[offset..offset + length])
                    .map_err(|e| format!("sky tile: {e:?}"))?;
            if pixels.len() != side * side * file.channels {
                return Err("sky tile has the wrong size".into());
            }
            for y in 0..file.tile {
                let from = ((y + 1) * side + 1) * file.channels;
                let to = ((row * file.tile + y) * file.width + column * file.tile) * file.channels;
                let run = file.tile * file.channels;
                out[to..to + run].copy_from_slice(&pixels[from..from + run]);
            }
        }
    }
    Ok(out)
}

/// One level down, as `generateMipmap` makes it: each pixel the mean of four.
fn halve(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    let (w, h) = (width / 2, height / 2);
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let at = |dx: usize, dy: usize| u32::from(pixels[(y * 2 + dy) * width + x * 2 + dx]);
            out[y * w + x] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
        }
    }
    out
}

fn gray(pixels: &[u8], width: usize, height: usize) -> Result<sk::Image, String> {
    let info = sk::ImageInfo::new(
        (width as i32, height as i32),
        sk::ColorType::Gray8,
        sk::AlphaType::Opaque,
        None,
    );
    sk::images::raster_from_data(&info, sk::Data::new_copy(pixels), width)
        .ok_or_else(|| "no image for a sky map".to_string())
}

fn shader_of(image: &sk::Image) -> Result<sk::Shader, String> {
    image
        .to_shader(
            Some((sk::TileMode::Repeat, sk::TileMode::Clamp)),
            sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::None),
            None,
        )
        .ok_or_else(|| "no shader for a sky map".to_string())
}

// ---- the maps ------------------------------------------------------------------------------

/// One star: its J2000 direction, its V magnitude and its colour.
#[derive(Clone, Copy, Debug)]
struct Star {
    dir: [f32; 3],
    magnitude: f32,
    colour: [f32; 3],
}

/// A finer level of the Milky Way, held whole.
struct Finer {
    size: (f32, f32),
    shader: sk::Shader,
}

/// The maps and the stars, on the processor's side and as Skia images. Built once and shared.
pub struct Maps {
    /// The map that ships and three levels under it (4096, 2048, 1024 and 512 wide).
    base: Vec<sk::Shader>,
    base_size: (f32, f32),
    tint: sk::Shader,
    tint_size: (f32, f32),
    stars: Vec<Star>,
    dir: Option<PathBuf>,
    /// The finer level tried last: its width, and the level if it could be had.
    finer: RefCell<Option<(u32, Option<Finer>)>>,
}

impl std::fmt::Debug for Maps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Maps").field("stars", &self.stars.len()).finish_non_exhaustive()
    }
}

impl Maps {
    /// The maps that ship, and the folder the finer ones are looked for in.
    pub fn shipped(dir: Option<PathBuf>) -> Result<Self, String> {
        let file = read_tile_file(GLOW_4K)?;
        let mut level = assemble(&file)?;
        let (mut w, mut h) = (file.width, file.height);
        let base_size = (w as f32, h as f32);
        let mut base = Vec::new();
        for i in 0..4 {
            base.push(shader_of(&gray(&level, w, h)?)?);
            if i < 3 {
                level = halve(&level, w, h);
                (w, h) = (w / 2, h / 2);
            }
        }
        let tint_file = read_tile_file(COLOUR)?;
        if tint_file.channels != 3 {
            return Err("the colour map is not in three channels".into());
        }
        let rgb = assemble(&tint_file)?;
        let mut rgba = Vec::with_capacity(tint_file.width * tint_file.height * 4);
        for pixel in rgb.as_chunks::<3>().0 {
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
        let info = sk::ImageInfo::new(
            (tint_file.width as i32, tint_file.height as i32),
            sk::ColorType::RGBA8888,
            sk::AlphaType::Opaque,
            None,
        );
        let tint =
            sk::images::raster_from_data(&info, sk::Data::new_copy(&rgba), tint_file.width * 4)
                .ok_or("no image for the colour map")?;
        // Five floats each: x, y, z of J2000, V, B-V.
        let stars = STARS
            .as_chunks::<20>()
            .0
            .iter()
            .map(|c| {
                let f = |i: usize| {
                    f32::from_le_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]])
                };
                Star {
                    dir: [f(0), f(1), f(2)],
                    magnitude: f(3),
                    colour: heavens::star_colour(f64::from(f(4))),
                }
            })
            .collect();
        Ok(Self {
            base,
            base_size,
            tint: shader_of(&tint)?,
            tint_size: (tint_file.width as f32, tint_file.height as f32),
            stars,
            dir,
            finer: RefCell::new(None),
        })
    }

    /// How many stars the catalogue holds.
    pub fn star_count(&self) -> usize {
        self.stars.len()
    }

    /// The finer level a window of this many device pixels needs, if it needs one and the data
    /// folder has it: read once, whole. A level that cannot be had leaves the sky at the map
    /// that ships, as a failed fetch does in 2.5.6.
    fn finer_for(&self, width: f64, height: f64) -> Option<(f32, f32, sk::Shader)> {
        let level = heavens::level_for(width, height, &[4096, 8192, 16384]);
        if level <= 4096 {
            return None;
        }
        let mut held = self.finer.borrow_mut();
        if held.as_ref().is_none_or(|(have, _)| *have != level) {
            *held = Some((level, self.read_finer(level).ok()));
        }
        held.as_ref()?.1.as_ref().map(|f| (f.size.0, f.size.1, f.shader.clone()))
    }

    fn read_finer(&self, level: u32) -> Result<Finer, String> {
        let (_, name, size) =
            *FINER.iter().find(|f| f.0 == level).ok_or("no finer level of that size")?;
        let dir = self.dir.as_deref().ok_or("no folder for the sky maps")?;
        let bytes = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        if bytes.len() as u64 != size {
            return Err(format!("{name}: not the file it should be"));
        }
        let file = read_tile_file(&bytes)?;
        if file.width != level as usize || file.channels != 1 {
            return Err(format!("{name}: not the map of {level}"));
        }
        let pixels = assemble(&file)?;
        let image = gray(&pixels, file.width, file.height)?;
        Ok(Finer { size: (file.width as f32, file.height as f32), shader: shader_of(&image)? })
    }
}

enum MapState {
    Loading(std::thread::JoinHandle<Result<Maps, String>>),
    Ready(Rc<Maps>),
}

thread_local! {
    static SHARED: RefCell<Option<(Option<PathBuf>, MapState)>> = const { RefCell::new(None) };
}

/// Inflate the maps while the card rehearses the opening. Only raster images
/// cross threads. Upload and all drawing stay on the window thread.
pub fn preload(width: f64, height: f64) {
    let dir = default_sky_dir();
    SHARED.with_borrow_mut(|slot| {
        if slot.as_ref().is_some_and(|(have, _)| *have == dir) {
            return;
        }
        let folder = dir.clone();
        let task = std::thread::Builder::new().name("orca-sky".into()).spawn(move || {
            let maps = Maps::shipped(folder)?;
            let _ = maps.finer_for(width, height);
            Ok(maps)
        });
        if let Ok(task) = task {
            *slot = Some((dir, MapState::Loading(task)));
        }
    });
}

/// Share the same maps across the first visible frame and all rehearsals.
pub fn shared_maps(dir: Option<PathBuf>) -> Result<Rc<Maps>, String> {
    SHARED.with_borrow_mut(|slot| {
        if let Some((have, MapState::Ready(maps))) = slot.as_ref()
            && *have == dir
        {
            return Ok(maps.clone());
        }
        let maps = match slot.take() {
            Some((have, MapState::Loading(task))) if have == dir => {
                task.join().map_err(|_| "sky preparation stopped")??
            }
            _ => Maps::shipped(dir.clone())?,
        };
        let maps = Rc::new(maps);
        *slot = Some((dir, MapState::Ready(maps.clone())));
        Ok(maps)
    })
}

// ---- the two effects (the GLSL of lib/nightsky.ts, as SkSL) --------------------------------

/// The Milky Way: `GLOW` of nightsky.ts. `uR0`..`uR2` are the rows of J2000 to the horizon,
/// which the shader turns back (a vector in the horizon's frame goes to J2000 as the sum of the
/// rows weighted by its parts). The texture's level is picked from the size a pixel has on the
/// sky, which the GLSL had from `dFdx`: the stereographic projection is conformal, so a pixel
/// spans 4 / (4 + rho^2) / scale radians whichever way, and a texel of the map spans 1 / (2 pi
/// cos dec) of a turn along a parallel.
const GLOW_SKSL: &str = r#"
uniform float3 uR0;
uniform float3 uR1;
uniform float3 uR2;
uniform float2 uCenter;
uniform float uScale;
uniform float uGlow;
uniform float uColour;
uniform float uHeight;
uniform float2 uBaseSize;
uniform float2 uTintSize;
uniform float2 uFineSize;
uniform float uFine;
uniform shader uBase0;
uniform shader uBase1;
uniform shader uBase2;
uniform shader uBase3;
uniform shader uTint;
uniform shader uFineMap;
const float PI = 3.14159265358979;

float dither(float2 p) { return fract(52.9829189 * fract(dot(p, float2(0.06711056, 0.00583715)))) - 0.5; }

float baseLevel(int i, float2 uv) {
  if (i <= 0) return uBase0.eval(uv * uBaseSize).r;
  if (i == 1) return uBase1.eval(uv * (uBaseSize * 0.5)).r;
  if (i == 2) return uBase2.eval(uv * (uBaseSize * 0.25)).r;
  return uBase3.eval(uv * (uBaseSize * 0.125)).r;
}

half4 main(float2 fc) {
  // y runs up in the GLSL's fragment coordinates, and down here.
  float2 p = float2(fc.x - uCenter.x, uCenter.y - fc.y) / uScale;
  float rho2 = dot(p, p);
  float up = (4.0 - rho2) / (4.0 + rho2);
  float half_ = (1.0 + up) * 0.5;
  float3 h = float3(-p.x * half_, p.y * half_, up);
  float3 q = uR0 * h.x + uR1 * h.y + uR2 * h.z;
  float ra = atan(q.y, q.x);
  float dec = asin(clamp(q.z, -1.0, 1.0));
  float2 uv = float2(fract(0.5 - ra / (2.0 * PI)), 0.5 - dec / PI);
  // Texels one pixel spans on the sky along the longer way, in the map that ships.
  float across = 4.0 / (4.0 + rho2) / uScale / max(cos(dec), 0.001);
  float lod = clamp(log2(max(across * uBaseSize.y / PI, 1.0)), 0.0, 3.0);
  float whole = floor(lod);
  float light = mix(baseLevel(int(whole), uv), baseLevel(int(min(whole + 1.0, 3.0)), uv), lod - whole);
  if (uFineSize.x > 0.0) {
    // The finer level where a pixel spans no more than one of its texels.
    float texels = across * uFineSize.y / PI;
    float weight = clamp(2.0 - texels, 0.0, 1.0) * uFine;
    if (weight > 0.0) {
      light = mix(light, uFineMap.eval(uv * uFineSize).r, weight);
    }
  }
  float3 tint = uTint.eval(uv * uTintSize).rgb;
  tint = mix(float3(1.0), tint / max(max(tint.r, tint.g), max(tint.b, 0.001)), uColour);
  tint /= max(max(tint.r, tint.g), tint.b);
  // Less light through more air: 0.25 magnitudes for each air mass past the first.
  float height = max(up, 0.0);
  float airmass = 1.0 / (height + 0.025 * exp(-11.0 * height));
  light *= pow(10.0, -0.1 * (airmass - 1.0)) * uGlow;
  float3 rgb = max(tint * light + step(0.0005, light) * dither(float2(fc.x, uHeight - fc.y)) / 255.0, 0.0);
  return half4(half3(rgb), half(max(rgb.r, max(rgb.g, rgb.b))));
}
"#;

/// One star: `STAR_FRAGMENT` of nightsky.ts. The vertex half is done in Rust, where the
/// uniforms are made; the square it is drawn on is the point sprite.
const STAR_SKSL: &str = r#"
uniform float2 uAt;
uniform float uSigma;
uniform float uFlux;
uniform float3 uColour;

float erf1(float x) {
  float s = sign(x); x = abs(x);
  float t = 1.0 / (1.0 + 0.3275911 * x);
  float y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-x * x);
  return s * y;
}
float2 erf2(float2 x) { return float2(erf1(x.x), erf1(x.y)); }

half4 main(float2 fc) {
  // This pixel's offset from the star, in device pixels.
  float2 d = fc - uAt;
  float s = uSigma * 1.41421356;
  float2 cover = 0.5 * (erf2((d + 0.5) / s) - erf2((d - 0.5) / s));
  float light = uFlux * cover.x * cover.y;
  if (light < 0.0008) return half4(0.0);
  float3 rgb = uColour * light;
  return half4(half3(rgb), half(max(rgb.r, max(rgb.g, rgb.b))));
}
"#;

struct Effects {
    glow: sk::RuntimeEffect,
    star: sk::RuntimeEffect,
    /// The stars of one picture in one draw (see [`paint_star_mesh`]); `None` where the mesh
    /// could not be made, and the stars are drawn one at a time.
    mesh: Option<sk::MeshSpecification>,
}

/// One corner of a star's square in the mesh: where the corner stands in the square (-1 or 1
/// each way), the star's place, its width and light, and its colour. Nine floats.
const MESH_STRIDE: usize = 36;

/// The mesh's vertex program: the square of a star, as `paint_stars` sizes it, and what each
/// pixel of it needs of the star.
const STAR_MESH_VS: &str = r#"
Varyings main(const Attributes a) {
  float half_ = (ceil(a.sf.x * 6.0) + 2.0) * 0.5;
  Varyings v;
  v.d = a.corner * half_;
  v.position = a.at + v.d;
  v.sf = a.sf;
  v.colour = a.colour;
  return v;
}
"#;

/// The mesh's fragment program: `STAR_SKSL` with the offset from the star given by the corner
/// the pixel lies between, which is the pixel's centre less the star's place.
const STAR_MESH_FS: &str = r#"
float erf1(float x) {
  float s = sign(x); x = abs(x);
  float t = 1.0 / (1.0 + 0.3275911 * x);
  float y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-x * x);
  return s * y;
}
float2 erf2(float2 x) { return float2(erf1(x.x), erf1(x.y)); }

float2 main(const Varyings v, out half4 color) {
  float s = v.sf.x * 1.41421356;
  float2 cover = 0.5 * (erf2((v.d + 0.5) / s) - erf2((v.d - 0.5) / s));
  float light = v.sf.y * cover.x * cover.y;
  if (light < 0.0008) {
    color = half4(0.0);
  } else {
    float3 rgb = v.colour * light;
    color = half4(half3(rgb), half(max(rgb.r, max(rgb.g, rgb.b))));
  }
  return v.position;
}
"#;

fn star_mesh_spec() -> Option<sk::MeshSpecification> {
    use sk::mesh::{Attribute, Varying, attribute, varying};
    let attributes = [
        Attribute::new(attribute::Type::Float2, 0, "corner"),
        Attribute::new(attribute::Type::Float2, 8, "at"),
        Attribute::new(attribute::Type::Float2, 16, "sf"),
        Attribute::new(attribute::Type::Float3, 24, "colour"),
    ];
    let varyings = [
        Varying::new(varying::Type::Float2, "d"),
        Varying::new(varying::Type::Float2, "sf"),
        Varying::new(varying::Type::Float3, "colour"),
    ];
    sk::MeshSpecification::make(&attributes, MESH_STRIDE, &varyings, STAR_MESH_VS, STAR_MESH_FS)
        .ok()
}

thread_local! {
    static EFFECTS: RefCell<Option<Result<Rc<Effects>, String>>> = const { RefCell::new(None) };
}

/// Prepare the maps and effects on the drawing thread during window warmup.
pub fn prepare(width: f64, height: f64) {
    if let Ok(maps) = shared_maps(default_sky_dir()) {
        let _ = maps.finer_for(width, height);
        let _ = effects();
    }
}

fn effects() -> Result<Rc<Effects>, String> {
    EFFECTS.with(|cell| {
        let mut cell = cell.borrow_mut();
        cell.get_or_insert_with(|| {
            let glow = sk::RuntimeEffect::make_for_shader(GLOW_SKSL, None)
                .map_err(|e| format!("night sky glow: {e}"))?;
            let star = sk::RuntimeEffect::make_for_shader(STAR_SKSL, None)
                .map_err(|e| format!("night sky star: {e}"))?;
            Ok(Rc::new(Effects { glow, star, mesh: star_mesh_spec() }))
        })
        .clone()
    })
}

// ---- the seeded stars of before (lib/stars.ts) ----------------------------------------------

/// One seeded star: its place in hundredths of the window, radius in pixels, peak and the
/// `--stars` at which it begins to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seeded {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub peak: f64,
    pub from: f64,
}

/// How much of the way out one seeded star takes to come up.
pub const STAR_RISE: f64 = 0.3;

/// `starsOf(count, seed)` of lib/stars.ts: mulberry32 and the same roundings.
pub fn seeded_stars(count: usize, seed: u32) -> Vec<Seeded> {
    let mut state = seed;
    let mut next = move || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut t = state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    };
    let round = |v: f64, k: f64| (v * k).round() / k;
    (0..count)
        .map(|_| {
            let x = next() * 100.0;
            let y = next() * 100.0;
            let bright = next().powi(3);
            Seeded {
                x: round(x, 100.0),
                y: round(y, 100.0),
                r: round(0.45 + 0.85 * bright, 100.0),
                peak: round(0.35 + 0.65 * bright, 100.0),
                from: round((1.0 - STAR_RISE) * (1.0 - bright) * next(), 1000.0),
            }
        })
        .collect()
}

// ---- the sky itself ------------------------------------------------------------------------

/// What the window shows of the night: the stars and the Milky Way at an instant and a place.
#[derive(Clone, Debug)]
pub struct Night {
    pub kind: Kind,
    /// How far the stars are out, 0 to 1 (`sky_at(..).stars`).
    pub stars: f64,
    /// The gradient's angle the sky was painted at, when it stands on the clock of the day
    /// (the held time of the dial): given to the ground by [`crate::chrome::window`].
    pub angle: Option<f64>,
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// The Hipparcos stars and NASA's map.
    Maps {
        maps: Rc<Maps>,
        /// J2000 to the horizon.
        horizon: Matrix,
        /// How far the Milky Way is out, 0 to 1.
        glow: f64,
    },
    /// The seeded stars, in the colour of the foreground.
    Seeded(sk::Color4f),
}

impl Night {
    /// The sky at an instant (seconds since 1970) over a place (degrees north, east) for a sun
    /// at `elevation` degrees.
    pub fn at(
        maps: Rc<Maps>,
        unix_seconds: f64,
        place: (f64, f64),
        stars: f64,
        elevation: f64,
    ) -> Self {
        Self {
            kind: Kind::Maps {
                maps,
                horizon: heavens::horizon_of(unix_seconds, place.0, place.1),
                glow: heavens::glow_of(elevation),
            },
            stars,
            angle: None,
        }
    }

    /// The seeded stars of before, for where the maps cannot be had.
    pub fn seeded(stars: f64, foreground: sk::Color4f) -> Self {
        Self { kind: Kind::Seeded(foreground), stars, angle: None }
    }

    /// Whether anything of it shows.
    pub fn is_lit(&self) -> bool {
        match &self.kind {
            Kind::Maps { glow, .. } => self.stars > 0.0 || *glow > 0.0,
            Kind::Seeded(_) => self.stars > 0.0,
        }
    }

    /// Draws the sky over `rect`, which is the whole window (the canvas of 2.5.6 is
    /// `inset: 0` in it).
    pub fn paint(&self, canvas: &sk::Canvas, rect: sk::Rect) {
        if !self.is_lit() {
            return;
        }
        match &self.kind {
            Kind::Seeded(colour) => paint_seeded(canvas, rect, self.stars, *colour),
            Kind::Maps { maps, horizon, glow } => {
                let dpr = f64::from(canvas.local_to_device_as_3x3().scale_x());
                let Ok(effects) = effects() else {
                    return;
                };
                orca_ui::layer::coverage(canvas, rect, |layer| {
                    // The layer's own pixels, which are the device's.
                    layer.reset_matrix();
                    let size = layer.base_layer_size();
                    let (w, h) = (f64::from(size.width), f64::from(size.height));
                    let scale = heavens::scale_of(w, h);
                    if *glow > 0.0 {
                        paint_glow(layer, &effects, maps, horizon, *glow, (w, h), scale);
                    }
                    if self.stars > 0.0 {
                        paint_stars(layer, &effects, maps, horizon, self.stars, (w, h), scale, dpr);
                    }
                });
            }
        }
    }
}

fn paint_seeded(canvas: &sk::Canvas, rect: sk::Rect, stars: f64, colour: sk::Color4f) {
    thread_local! {
        static SEEDED: Vec<Seeded> = seeded_stars(150, 1212);
    }
    SEEDED.with(|all| {
        for star in all {
            // `opacity: calc(clamp(0, (--stars - --from) / --rise, 1) * --peak)`.
            let opacity = ((stars - star.from) / STAR_RISE).clamp(0.0, 1.0) * star.peak;
            if opacity <= 0.0 {
                continue;
            }
            let mut paint = sk::Paint::new(
                sk::Color4f::new(colour.r, colour.g, colour.b, colour.a * opacity as f32),
                None,
            );
            paint.set_anti_alias(true);
            canvas.draw_circle(
                (
                    rect.left + (star.x / 100.0) as f32 * rect.width(),
                    rect.top + (star.y / 100.0) as f32 * rect.height(),
                ),
                star.r as f32,
                &paint,
            );
        }
    });
}

fn paint_glow(
    layer: &sk::Canvas,
    effects: &Effects,
    maps: &Maps,
    horizon: &Matrix,
    glow: f64,
    (w, h): (f64, f64),
    scale: f64,
) {
    let mut builder = sk::runtime_effect::RuntimeShaderBuilder::new(effects.glow.clone());
    let row =
        |r: usize| [horizon[r * 3] as f32, horizon[r * 3 + 1] as f32, horizon[r * 3 + 2] as f32];
    let floats: [(&str, &[f32]); 12] = [
        ("uR0", &row(0)),
        ("uR1", &row(1)),
        ("uR2", &row(2)),
        ("uCenter", &[(w / 2.0) as f32, (h / 2.0) as f32]),
        ("uScale", &[scale as f32]),
        ("uGlow", &[(glow * GLOW_GAIN) as f32]),
        ("uColour", &[GLOW_COLOUR as f32]),
        ("uHeight", &[h as f32]),
        ("uBaseSize", &[maps.base_size.0, maps.base_size.1]),
        ("uTintSize", &[maps.tint_size.0, maps.tint_size.1]),
        ("uFineSize", &[0.0, 0.0]),
        ("uFine", &[1.0]),
    ];
    let finer = maps.finer_for(w, h);
    for (name, value) in floats {
        let value: &[f32] = match (name, &finer) {
            ("uFineSize", Some((fw, fh, _))) => &[*fw, *fh],
            _ => value,
        };
        let _ = builder.set_uniform_float(name, value);
    }
    for (i, shader) in maps.base.iter().enumerate() {
        let _ = builder
            .set_child(format!("uBase{i}"), sk::runtime_effect::ChildPtr::Shader(shader.clone()));
    }
    let _ = builder.set_child("uTint", sk::runtime_effect::ChildPtr::Shader(maps.tint.clone()));
    // Without a finer level the child is the shipped map again, which the shader never reads.
    let fine = finer.map_or_else(|| maps.base[0].clone(), |(_, _, shader)| shader);
    let _ = builder.set_child("uFineMap", sk::runtime_effect::ChildPtr::Shader(fine));
    let mut paint = sk::Paint::default();
    paint.set_shader(builder.make_shader(&sk::Matrix::new_identity()));
    paint.set_blend_mode(sk::BlendMode::Src);
    layer.draw_rect(sk::Rect::from_wh(w as f32, h as f32), &paint);
}

/// erf by Abramowitz and Stegun 7.1.26, as the shader has it.
fn erf(x: f64) -> f64 {
    let s = x.signum();
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
            * (-x * x).exp();
    s * y
}

/// One star as it is drawn: its place in device pixels, the width of its light, how much light
/// it gives and its colour.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    at: (f32, f32),
    sigma: f32,
    flux: f32,
    colour: [f32; 3],
    /// Half the side of the square it is drawn on.
    half: f32,
}

/// The stars that show: what the vertex shader of 2.5.6 does with each (a star under the
/// horizon is not drawn), and the fragment shader's reach.
fn visible_stars(
    maps: &Maps,
    horizon: &Matrix,
    stars: f64,
    (w, h): (f64, f64),
    scale: f64,
    dpr: f64,
) -> Vec<Drawn> {
    let m = horizon;
    let mut out = Vec::with_capacity(2_400);
    for star in &maps.stars {
        let (x, y, z) = (f64::from(star.dir[0]), f64::from(star.dir[1]), f64::from(star.dir[2]));
        let hx = m[0] * x + m[1] * y + m[2] * z;
        let hy = m[3] * x + m[4] * y + m[5] * z;
        let hz = m[6] * x + m[7] * y + m[8] * z;
        // The vertex shader: a star under the horizon is not drawn.
        if hz <= 0.02 {
            continue;
        }
        let k = 2.0 / (1.0 + hz) * scale;
        let (px, py) = (w / 2.0 - hx * k, h / 2.0 - hy * k);
        let airmass = 1.0 / (hz + 0.025 * (-11.0 * hz).exp());
        let magnitude = f64::from(star.magnitude) + 0.25 * (airmass - 1.0);
        let b = ((6.5 - magnitude) / 8.0).clamp(0.0, 1.0);
        let rise = ((stars - 0.7 * (1.0 - b)) / 0.3).clamp(0.0, 1.0);
        let sigma = dpr * (0.42 + 0.75 * b * b);
        let peak = (0.2 + 0.8 * b.powf(0.6)) * rise * STAR_GAIN;
        if peak < 0.0008 {
            continue;
        }
        // The light at the centre of a star that sits on a pixel's centre; the light of the
        // whole star follows from it, and stays the same wherever the star falls between
        // pixels.
        let centre = erf(0.5 / (sigma * std::f64::consts::SQRT_2));
        let flux = peak / (centre * centre);
        let side = (sigma * 6.0).ceil() + 2.0;
        let half = side / 2.0;
        if px + half < 0.0 || px - half > w || py + half < 0.0 || py - half > h {
            continue;
        }
        out.push(Drawn {
            at: (px as f32, py as f32),
            sigma: sigma as f32,
            flux: flux as f32,
            colour: star.colour,
            half: half as f32,
        });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn paint_stars(
    layer: &sk::Canvas,
    effects: &Effects,
    maps: &Maps,
    horizon: &Matrix,
    stars: f64,
    size: (f64, f64),
    scale: f64,
    dpr: f64,
) {
    let drawn = visible_stars(maps, horizon, stars, size, scale, dpr);
    if drawn.is_empty() {
        return;
    }
    // On the card all the stars go in one draw, as the one WebGL call of 2.5.6; the processor
    // ignores meshes, and a mesh that cannot be made leaves the stars to be drawn one by one.
    if layer.direct_context().is_some()
        && let Some(spec) = &effects.mesh
        && paint_star_mesh(layer, spec, &drawn)
    {
        return;
    }
    paint_star_squares(layer, effects, &drawn);
}

/// The most stars one mesh holds: its indices are 16 bits, four corners a star.
const MESH_STARS: usize = 16_000;

/// Every star in one draw: a square of four corners each, indexed, with the star's place, width,
/// light and colour in each corner and `STAR_MESH_FS` as `STAR_SKSL` is, added to what is
/// there. False where the mesh could not be made or drawn.
fn paint_star_mesh(layer: &sk::Canvas, spec: &sk::MeshSpecification, drawn: &[Drawn]) -> bool {
    use sk::mesh::{Mesh, Mode, meshes};
    const CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    const INDICES: [u16; 6] = [0, 1, 2, 1, 3, 2];
    let mut paint = sk::Paint::new(sk::Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    paint.set_blend_mode(sk::BlendMode::Plus);
    paint.set_anti_alias(false);
    // The mesh's colour is kept as it is: the blend of it with the paint's colour is "dst".
    let keep = sk::Blender::mode(sk::BlendMode::Dst);
    for chunk in drawn.chunks(MESH_STARS) {
        let mut vertices: Vec<u8> = Vec::with_capacity(chunk.len() * 4 * MESH_STRIDE);
        let mut indices: Vec<u8> = Vec::with_capacity(chunk.len() * 12);
        let mut bounds = sk::Rect::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (n, star) in chunk.iter().enumerate() {
            for (cx, cy) in CORNERS {
                for value in [
                    cx,
                    cy,
                    star.at.0,
                    star.at.1,
                    star.sigma,
                    star.flux,
                    star.colour[0],
                    star.colour[1],
                    star.colour[2],
                ] {
                    vertices.extend_from_slice(&value.to_ne_bytes());
                }
            }
            for i in INDICES {
                indices.extend_from_slice(&(n as u16 * 4 + i).to_ne_bytes());
            }
            bounds.left = bounds.left.min(star.at.0 - star.half);
            bounds.top = bounds.top.min(star.at.1 - star.half);
            bounds.right = bounds.right.max(star.at.0 + star.half);
            bounds.bottom = bounds.bottom.max(star.at.1 + star.half);
        }
        let (Some(vertex_buffer), Some(index_buffer)) =
            (meshes::make_vertex_buffer(&vertices), meshes::make_index_buffer(&indices))
        else {
            return false;
        };
        let Ok(mesh) = Mesh::make_indexed(
            spec,
            Mode::Triangles,
            &vertex_buffer,
            chunk.len() * 4,
            0,
            &index_buffer,
            chunk.len() * 6,
            0,
            None,
            &[],
            bounds,
        ) else {
            return false;
        };
        layer.draw_mesh(&mesh, keep.clone(), &paint);
    }
    true
}

/// A rectangle and a shader a star: what is done where meshes are not drawn.
fn paint_star_squares(layer: &sk::Canvas, effects: &Effects, drawn: &[Drawn]) {
    let mut builder = sk::runtime_effect::RuntimeShaderBuilder::new(effects.star.clone());
    let mut paint = sk::Paint::default();
    paint.set_blend_mode(sk::BlendMode::Plus);
    paint.set_anti_alias(false);
    for star in drawn {
        let _ = builder.set_uniform_float("uAt", &[star.at.0, star.at.1]);
        let _ = builder.set_uniform_float("uSigma", &[star.sigma]);
        let _ = builder.set_uniform_float("uFlux", &[star.flux]);
        let _ = builder.set_uniform_float("uColour", &star.colour);
        paint.set_shader(builder.make_shader(&sk::Matrix::new_identity()));
        layer.draw_rect(
            sk::Rect::new(
                star.at.0 - star.half,
                star.at.1 - star.half,
                star.at.0 + star.half,
                star.at.1 + star.half,
            ),
            &paint,
        );
    }
}

// ---- what a window draws while a night is set ----------------------------------------------

thread_local! {
    static CURRENT: RefCell<Option<Night>> = const { RefCell::new(None) };
}

/// Sets the night the next windows are built with ([`crate::chrome::window`] draws it behind
/// the screen), or none. Whoever draws sets it before the tree is built and clears it after.
pub fn set_current(night: Option<Night>) {
    CURRENT.with(|current| *current.borrow_mut() = night);
}

/// The night set for this thread, if any.
pub fn current() -> Option<Night> {
    CURRENT.with(|current| current.borrow().clone())
}

/// Where the finer maps are looked for, for a message.
pub fn describe_dir(dir: Option<&Path>) -> String {
    dir.map_or_else(|| "no folder".into(), |d| d.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rehearsal_and_visible_sky_share_the_preloaded_maps() {
        preload(1100.0, 740.0);
        let first = shared_maps(default_sky_dir()).expect("shipped sky");
        preload(1100.0, 740.0);
        let second = shared_maps(default_sky_dir()).expect("same sky");
        assert!(Rc::ptr_eq(&first, &second));
    }

    #[test]
    fn star_mesh_shaders_compile() {
        assert!(super::star_mesh_spec().is_some());
    }

    #[test]
    fn the_shipped_files_read() {
        let glow = read_tile_file(GLOW_4K).expect("glow");
        assert_eq!((glow.width, glow.height, glow.channels), (4096, 2048, 1));
        let colour = read_tile_file(COLOUR).expect("colour");
        assert_eq!(colour.channels, 3);
        assert_eq!(STARS.len() % 20, 0);
    }

    #[test]
    fn the_glow_map_puts_together_whole() {
        let file = read_tile_file(GLOW_4K).expect("glow");
        let pixels = assemble(&file).expect("assembles");
        assert_eq!(pixels.len(), 4096 * 2048);
        assert!(pixels.iter().any(|p| *p > 0));
    }

    #[test]
    fn a_cut_file_is_refused() {
        assert!(read_tile_file(&GLOW_4K[..100]).is_err());
        assert!(read_tile_file(b"not a sky file at all, no").is_err());
    }

    #[test]
    fn the_seeded_sky_is_the_same_at_every_start() {
        let a = seeded_stars(150, 1212);
        assert_eq!(a, seeded_stars(150, 1212));
        assert_eq!(a.len(), 150);
        assert!(a.iter().all(|s| (0.0..=100.0).contains(&s.x) && s.peak >= 0.35 && s.peak <= 1.0));
    }

    #[test]
    fn erf_is_odd_and_reaches_one() {
        assert!((erf(0.0)).abs() < 1e-7);
        assert!((erf(3.0) - 1.0).abs() < 1e-4);
        assert!((erf(-0.5) + erf(0.5)).abs() < 1e-12);
    }
}

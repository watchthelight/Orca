// <wtl> project: orca | file: apps/desktop/src/lib/nightsky.ts | author: watchthelight </wtl>
// Draws the night sky into a WebGL 2 canvas (docs/design/milky-way.md): the Milky Way from NASA's
// map and the stars of the Hipparcos catalogue, both turned by one matrix from J2000 to the
// listener's horizon (lib/heavens.ts), so the two always stand together.
//
// It draws only when asked: chrome/Stars.svelte asks when the sky has turned by a third of a
// pixel, when the window changes size and when the dark changes. Between draws the canvas is a
// still picture and costs nothing. The turning is a new matrix and one draw on the GPU; nothing
// is resampled on the CPU.
//
// The Milky Way is a texture of the whole sky at 4096 by 2048, with mipmaps, that ships with
// Orca, and over it, for windows that need more pixels than that gives, a finer level in tiles
// of which only the ones in view are inflated and held (`detail`). The stars are points, each a
// Gaussian integrated over the pixel, sized in device pixels: they are as sharp at 300 percent as
// at 100, and a star crossing from one pixel to the next does not flicker.

import { starColour, transpose, type Matrix } from "./heavens";
import { readTileFile, tilePixels, type TileFile } from "./skytiles";

/** What one draw needs. */
export interface SkyFrame {
  /** J2000 to the horizon (lib/heavens.ts, horizonOf). */
  horizon: Matrix;
  /** How far the stars are out, 0 to 1 (lib/sky.ts). */
  stars: number;
  /** How far the Milky Way is out, 0 to 1 (lib/heavens.ts, glowOf). */
  glow: number;
}

/** How bright the Milky Way's brightest part is drawn, 0 to 1. It lies behind text. */
export const GLOW_GAIN = 0.32;
/** How bright the brightest star is drawn at its centre, 0 to 1. */
export const STAR_GAIN = 0.9;
/** How much of the map's colour the Milky Way keeps: the eye sees it nearly grey. */
export const GLOW_COLOUR = 0.35;

const FULLSCREEN = `#version 300 es
void main() {
  vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}`;

const GLOW = `#version 300 es
precision highp float;
precision highp usampler2D;
precision highp sampler2DArray;
uniform mat3 uSky;
uniform vec2 uCenter;
uniform float uScale;
uniform float uGlow;
uniform float uColour;
uniform sampler2D uBase;
uniform sampler2D uTint;
uniform sampler2DArray uTiles;
uniform usampler2D uPages;
uniform vec3 uDetail; // columns, rows, tile; columns 0 when there is no finer level
uniform float uFine; // how far the finer level has faded in, 0 to 1
out vec4 colour;
const float PI = 3.14159265358979;

// Interleaved gradient noise (Jimenez 2014): a fixed dither, half a step either way, so the faint
// edge of the glow has no bands on an 8-bit screen. It does not change from draw to draw.
float dither(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5; }

void main() {
  vec2 p = (gl_FragCoord.xy - uCenter) / uScale;
  float rho2 = dot(p, p);
  float up = (4.0 - rho2) / (4.0 + rho2);
  float half_ = (1.0 + up) * 0.5;
  vec3 q = uSky * vec3(-p.x * half_, p.y * half_, up);
  float ra = atan(q.y, q.x);
  float dec = asin(clamp(q.z, -1.0, 1.0));
  vec2 uv = vec2(fract(0.5 - ra / (2.0 * PI)), 0.5 - dec / PI);
  vec2 dx = dFdx(uv);
  vec2 dy = dFdy(uv);
  dx.x -= floor(dx.x + 0.5);
  dy.x -= floor(dy.x + 0.5);
  float light = textureGrad(uBase, uv, dx, dy).r;
  if (uDetail.x > 0.0) {
    vec2 grid = vec2(uDetail.x, uDetail.y);
    vec2 at = uv * grid;
    ivec2 cell = ivec2(min(floor(at), grid - 1.0));
    uint page = texelFetch(uPages, cell, 0).r;
    // The finer level where it is in hand and where a pixel spans no more than one of its texels.
    float texels = max(length(dx * grid), length(dy * grid)) * uDetail.z;
    float weight = page > 0u ? clamp(2.0 - texels, 0.0, 1.0) * uFine : 0.0;
    if (weight > 0.0) {
      vec2 inTile = (fract(at) * uDetail.z + 1.0) / (uDetail.z + 2.0);
      float fine = textureLod(uTiles, vec3(inTile, float(page - 1u)), 0.0).r;
      light = mix(light, fine, weight);
    }
  }
  vec3 tint = textureGrad(uTint, uv, dx, dy).rgb;
  tint = mix(vec3(1.0), tint / max(max(tint.r, tint.g), max(tint.b, 0.001)), uColour);
  tint /= max(max(tint.r, tint.g), tint.b);
  // Less light through more air: 0.25 magnitudes for each air mass past the first.
  float height = max(up, 0.0);
  float airmass = 1.0 / (height + 0.025 * exp(-11.0 * height));
  light *= pow(10.0, -0.1 * (airmass - 1.0)) * uGlow;
  vec3 rgb = max(tint * light + step(0.0005, light) * dither(gl_FragCoord.xy) / 255.0, 0.0);
  colour = vec4(rgb, max(rgb.r, max(rgb.g, rgb.b)));
}`;

const STAR_VERTEX = `#version 300 es
precision highp float;
in vec3 aDir;
in float aMag;
in vec3 aColour;
uniform mat3 uHorizon;
uniform vec2 uCenter;
uniform vec2 uSize;
uniform float uScale;
uniform float uStars;
uniform float uDpr;
uniform float uGain;
out vec3 vColour;
out float vSigma;
out float vFlux;
out float vSide;
void main() {
  vec3 h = uHorizon * aDir;
  if (h.z <= 0.02) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    gl_PointSize = 1.0;
    vFlux = 0.0;
    return;
  }
  vec2 px = uCenter + vec2(-h.x, h.y) * (2.0 / (1.0 + h.z)) * uScale;
  float airmass = 1.0 / (h.z + 0.025 * exp(-11.0 * h.z));
  float m = aMag + 0.25 * (airmass - 1.0);
  float b = clamp((6.5 - m) / 8.0, 0.0, 1.0);
  float rise = clamp((uStars - 0.7 * (1.0 - b)) / 0.3, 0.0, 1.0);
  vSigma = uDpr * (0.42 + 0.75 * b * b);
  // The light at the centre of a star that sits on a pixel's centre; the light of the whole star
  // follows from it, and stays the same wherever the star falls between pixels.
  float peak = (0.2 + 0.8 * pow(b, 0.6)) * rise * uGain;
  float centre = erf1(0.5 / (vSigma * 1.41421356));
  vFlux = peak / (centre * centre);
  vSide = ceil(vSigma * 6.0) + 2.0;
  gl_PointSize = vSide;
  gl_Position = vec4(px / uSize * 2.0 - 1.0, 0.0, 1.0);
  vColour = aColour;
}`;

const STAR_FRAGMENT = `#version 300 es
precision highp float;
in vec3 vColour;
in float vSigma;
in float vFlux;
in float vSide;
out vec4 colour;
void main() {
  if (vFlux <= 0.0) discard;
  // This pixel's offset from the star, in device pixels; y runs down in gl_PointCoord.
  vec2 d = (gl_PointCoord - 0.5) * vSide;
  float s = vSigma * 1.41421356;
  vec2 cover = 0.5 * (erf2((d + 0.5) / s) - erf2((d - 0.5) / s));
  float light = vFlux * cover.x * cover.y;
  if (light < 0.0008) discard;
  vec3 rgb = vColour * light;
  colour = vec4(rgb, max(rgb.r, max(rgb.g, rgb.b)));
}`;

// erf by Abramowitz and Stegun 7.1.26, good to 1.5e-7: for one number and for two.
const ERF = `
float erf1(float x) {
  float s = sign(x); x = abs(x);
  float t = 1.0 / (1.0 + 0.3275911 * x);
  float y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-x * x);
  return s * y;
}
vec2 erf2(vec2 x) { return vec2(erf1(x.x), erf1(x.y)); }
`;

const withErf = (source: string): string => source.replace(/\n(in |uniform )/, `\n${ERF}\n$1`);

/** The most tiles of the finer level held on the GPU at once: 400 of 258 by 258, 27 MB. */
const MOST_TILES = 400;
/** How many tiles of the finer level are unpacked at the same time. Unpacking one holds the
 * page's thread for a few milliseconds. All the tiles of a view asked for at once, about a
 * hundred, held it for 40 to 50 ms a frame (docs/design/sun-dial-frames.md, "The night sky
 * under a hand"). The next is asked for when one is in (`onReady`). */
const TILES_AT_ONCE = 2;

interface Detail {
  file: TileFile;
  array: WebGLTexture;
  pages: WebGLTexture;
  /** Layer + 1 of each tile on the GPU, 0 where it is not. */
  table: Uint16Array;
  /** Tile number of each layer, -1 where the layer is free. */
  layers: Int32Array;
  /** When each layer was last in view, for letting the oldest go. */
  seen: Float64Array;
  wanted: Set<number>;
  loading: Set<number>;
  tick: number;
}

function compile(gl: WebGL2RenderingContext, vertex: string, fragment: string): WebGLProgram {
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  return program;
}

function check(gl: WebGL2RenderingContext, program: WebGLProgram): void {
  if (gl.getProgramParameter(program, gl.LINK_STATUS) === true) return;
  const log = gl.getProgramInfoLog(program) ?? "";
  for (const shader of gl.getAttachedShaders(program) ?? []) {
    const shaderLog = gl.getShaderInfoLog(shader);
    if (shaderLog) throw new Error(`night sky shader: ${shaderLog}`);
  }
  throw new Error(`night sky program: ${log}`);
}

/** A J2000 to horizon matrix as GLSL wants it: column by column. */
const columns = (m: Matrix): Float32Array => new Float32Array(transpose(m));

export class NightSky {
  private readonly gl: WebGL2RenderingContext;
  private readonly glowProgram: WebGLProgram;
  private readonly starProgram: WebGLProgram;
  private readonly parallel: { COMPLETION_STATUS_KHR: number } | null;
  private base: WebGLTexture | null = null;
  private tint: WebGLTexture | null = null;
  private empty: { array: WebGLTexture; pages: WebGLTexture };
  private starBuffer: WebGLBuffer | null = null;
  private starVao: WebGLVertexArrayObject | null = null;
  private starCount = 0;
  private detailLevel: Detail | null = null;
  private lastFrame: SkyFrame | null = null;
  private lost = false;
  /** Called when something that came in late (a tile) should be drawn. */
  onReady: (() => void) | null = null;
  /** How far the finer level shows, 0 to 1. It starts at 0 with each `detail`, and the one who
   * draws fades it in once the tiles in view are in hand (`detailInHand`), so nothing pops in. */
  fine = 0;
  /** Whether the tiles of the finer level that a frame misses are fetched. Whoever draws turns
   * it off while a hand turns the sun: the sky then goes round in seconds, every frame wants
   * new tiles, and each is out of view again before it is unpacked. The map that ships shows
   * in their place, as it does wherever a tile is not in yet. */
  fetching = true;

  /** A night sky on this canvas, or null where WebGL 2 is not there. */
  static on(canvas: HTMLCanvasElement): NightSky | null {
    const gl = canvas.getContext("webgl2", {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      // The last picture stays on the screen without it; with it the canvas would hold a second.
      preserveDrawingBuffer: false,
      powerPreference: "low-power",
    });
    return gl === null ? null : new NightSky(gl);
  }

  private constructor(gl: WebGL2RenderingContext) {
    this.gl = gl;
    this.parallel = gl.getExtension("KHR_parallel_shader_compile") as { COMPLETION_STATUS_KHR: number } | null;
    this.glowProgram = compile(gl, FULLSCREEN, GLOW);
    this.starProgram = compile(gl, withErf(STAR_VERTEX), withErf(STAR_FRAGMENT));
    gl.canvas.addEventListener("webglcontextlost", (event) => {
      event.preventDefault();
      this.lost = true;
    });
    // Something to bind where there is no finer level, so the program's samplers are whole.
    const array = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, array);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.R8, 1, 1, 1);
    const pages = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, pages);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R16UI, 1, 1);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1, 1, gl.RED_INTEGER, gl.UNSIGNED_SHORT, new Uint16Array([0]));
    this.empty = { array, pages };
  }

  /** Whether the shaders are built. With KHR_parallel_shader_compile they are built on another
   * thread, and asking before they are done would make this one wait (docs/design/sun-dial.md). */
  ready(): boolean {
    if (this.parallel === null) return true;
    const done = (program: WebGLProgram) =>
      this.gl.getProgramParameter(program, this.parallel!.COMPLETION_STATUS_KHR) === true;
    return done(this.glowProgram) && done(this.starProgram);
  }

  /** Puts the Milky Way that ships with Orca, its colour and the stars on the GPU. */
  async load(glow: ArrayBuffer, tint: ArrayBuffer, stars: ArrayBuffer): Promise<void> {
    const gl = this.gl;
    check(gl, this.glowProgram);
    check(gl, this.starProgram);
    this.base = await this.whole(readTileFile(glow), gl.R8, gl.RED);
    this.tint = await this.whole(readTileFile(tint), gl.RGB8, gl.RGB);
    this.starsFrom(new Float32Array(stars));
  }

  /** A tiled file put together into one texture with mipmaps. */
  private async whole(file: TileFile, internal: number, format: number): Promise<WebGLTexture> {
    const gl = this.gl;
    const texture = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    const levels = Math.floor(Math.log2(Math.max(file.width, file.height))) + 1;
    gl.texStorage2D(gl.TEXTURE_2D, levels, internal, file.width, file.height);
    const side = file.tile + 2;
    for (let row = 0; row < file.rows; row += 1) {
      for (let column = 0; column < file.columns; column += 1) {
        const pixels = await tilePixels(file, column, row);
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
        gl.pixelStorei(gl.UNPACK_ROW_LENGTH, side);
        gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, 1);
        gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 1);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, column * file.tile, row * file.tile, file.tile, file.tile, format, gl.UNSIGNED_BYTE, pixels);
      }
    }
    this.unpackDefaults();
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return texture;
  }

  private unpackDefaults(): void {
    const gl = this.gl;
    gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
    gl.pixelStorei(gl.UNPACK_SKIP_PIXELS, 0);
    gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 0);
  }

  /** The stars: five floats each (x, y, z of J2000, V, B-V), brightest first. */
  private starsFrom(data: Float32Array): void {
    const gl = this.gl;
    const count = Math.floor(data.length / 5);
    const packed = new Float32Array(count * 7);
    for (let i = 0; i < count; i += 1) {
      const [r, g, b] = starColour(data[i * 5 + 4]!);
      packed.set([data[i * 5]!, data[i * 5 + 1]!, data[i * 5 + 2]!, data[i * 5 + 3]!, r, g, b], i * 7);
    }
    const shown = count;
    this.starCount = shown;
    this.starBuffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.starBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, packed.subarray(0, shown * 7), gl.STATIC_DRAW);
    this.starVao = gl.createVertexArray();
    gl.bindVertexArray(this.starVao);
    const at = (name: string) => gl.getAttribLocation(this.starProgram, name);
    gl.enableVertexAttribArray(at("aDir"));
    gl.vertexAttribPointer(at("aDir"), 3, gl.FLOAT, false, 28, 0);
    gl.enableVertexAttribArray(at("aMag"));
    gl.vertexAttribPointer(at("aMag"), 1, gl.FLOAT, false, 28, 12);
    gl.enableVertexAttribArray(at("aColour"));
    gl.vertexAttribPointer(at("aColour"), 3, gl.FLOAT, false, 28, 16);
    gl.bindVertexArray(null);
  }

  /** A finer level of the Milky Way, in tiles, of which only the ones in view are opened. */
  detail(buffer: ArrayBuffer): void {
    const gl = this.gl;
    const file = readTileFile(buffer);
    this.dropDetail();
    this.fine = 0;
    const side = file.tile + 2;
    const layers = Math.min(MOST_TILES, file.columns * file.rows);
    const array = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, array);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.R8, side, side, layers);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const pages = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, pages);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R16UI, file.columns, file.rows);
    const table = new Uint16Array(file.columns * file.rows);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, file.columns, file.rows, gl.RED_INTEGER, gl.UNSIGNED_SHORT, table);
    this.detailLevel = {
      file,
      array,
      pages,
      table,
      layers: new Int32Array(layers).fill(-1),
      seen: new Float64Array(layers),
      wanted: new Set(),
      loading: new Set(),
      tick: 0,
    };
  }

  /** Whether a finer level is held, its tiles for the last frame drawn all on the GPU. */
  detailInHand(): boolean {
    const detail = this.detailLevel;
    if (detail === null || detail.wanted.size === 0) return false;
    let present = 0;
    for (const tile of detail.wanted) if (detail.table[tile] !== 0) present += 1;
    // More tiles in view than layers: all the layers hold some, and the rest show the map that
    // ships, as they would at any time.
    return present === detail.wanted.size || present >= detail.layers.length;
  }

  /** Whether a finer level is held at all. */
  hasDetail(): boolean {
    return this.detailLevel !== null;
  }

  /** Lets the finer level go, and the memory it held. */
  dropDetail(): void {
    if (this.detailLevel === null) return;
    this.gl.deleteTexture(this.detailLevel.array);
    this.gl.deleteTexture(this.detailLevel.pages);
    this.detailLevel = null;
  }

  /** Bytes the sky holds on the GPU, as counted from what was put there. */
  gpuBytes(): number {
    const base = this.base === null ? 0 : (4096 * 2048 * 4) / 3;
    const tint = this.tint === null ? 0 : (1024 * 512 * 4 * 4) / 3;
    const stars = this.starCount * 28;
    const detail =
      this.detailLevel === null
        ? 0
        : this.detailLevel.layers.length * (this.detailLevel.file.tile + 2) ** 2 + this.detailLevel.table.length * 2;
    return Math.round(base + tint + stars + detail);
  }

  /** The tiles of the finer level that one frame shows where it shows at all, from a grid of
   * points across the window and one tile round each, so a turning sky finds its next tiles
   * already there. A point where one pixel spans two texels or more is left out: the shader
   * gives the finer level no weight there, and a tile it would not draw must not take a layer. */
  private tilesInView(frame: SkyFrame, width: number, height: number, scale: number): Set<number> {
    const detail = this.detailLevel!;
    const { columns: across, rows: down } = detail.file;
    const sky = frame.horizon;
    const found = new Set<number>();
    const steps = 40;
    for (let j = 0; j <= steps; j += 1) {
      for (let i = 0; i <= steps; i += 1) {
        const x = ((i / steps - 0.5) * width) / scale;
        const y = ((j / steps - 0.5) * height) / scale;
        const rho2 = x * x + y * y;
        // Radians of sky per pixel here (stereographic), times texels per radian along a
        // meridian, the least a pixel can span: the shader's measure is never below it.
        if ((4 / (4 + rho2) / scale) * ((down * detail.file.tile) / Math.PI) >= 2) continue;
        const up = (4 - rho2) / (4 + rho2);
        const half = (1 + up) / 2;
        const h = [-x * half, y * half, up];
        // Horizon to J2000 is the transpose.
        const qx = sky[0] * h[0]! + sky[3] * h[1]! + sky[6] * h[2]!;
        const qy = sky[1] * h[0]! + sky[4] * h[1]! + sky[7] * h[2]!;
        const qz = sky[2] * h[0]! + sky[5] * h[1]! + sky[8] * h[2]!;
        const u = (((0.5 - Math.atan2(qy, qx) / (2 * Math.PI)) % 1) + 1) % 1;
        const v = 0.5 - Math.asin(Math.max(-1, Math.min(1, qz))) / Math.PI;
        const column = Math.min(across - 1, Math.floor(u * across));
        const row = Math.min(down - 1, Math.floor(v * down));
        for (let dr = -1; dr <= 1; dr += 1) {
          const r = row + dr;
          if (r < 0 || r >= down) continue;
          for (let dc = -1; dc <= 1; dc += 1) found.add(r * across + ((column + dc + across) % across));
        }
      }
    }
    return found;
  }

  private async fetchTile(tile: number): Promise<void> {
    const detail = this.detailLevel;
    if (detail === null || detail.loading.has(tile)) return;
    detail.loading.add(tile);
    try {
      const { columns: across } = detail.file;
      const pixels = await tilePixels(detail.file, tile % across, Math.floor(tile / across));
      if (this.detailLevel !== detail || this.lost) return;
      // A free layer, or the one seen longest ago that is not in view now.
      let layer = detail.layers.indexOf(-1);
      if (layer < 0) {
        let oldest = Infinity;
        for (let i = 0; i < detail.layers.length; i += 1) {
          if (detail.wanted.has(detail.layers[i]!)) continue;
          if (detail.seen[i]! < oldest) {
            oldest = detail.seen[i]!;
            layer = i;
          }
        }
      }
      if (layer < 0) return;
      const gone = detail.layers[layer]!;
      if (gone >= 0) detail.table[gone] = 0;
      detail.layers[layer] = tile;
      detail.seen[layer] = detail.tick;
      detail.table[tile] = layer + 1;
      const gl = this.gl;
      const side = detail.file.tile + 2;
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, detail.array);
      gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, layer, side, side, 1, gl.RED, gl.UNSIGNED_BYTE, pixels);
      gl.bindTexture(gl.TEXTURE_2D, detail.pages);
      gl.texSubImage2D(
        gl.TEXTURE_2D,
        0,
        0,
        0,
        detail.file.columns,
        detail.file.rows,
        gl.RED_INTEGER,
        gl.UNSIGNED_SHORT,
        detail.table,
      );
      this.onReady?.();
    } finally {
      detail.loading.delete(tile);
    }
  }

  /** Draws one frame into the whole canvas. */
  draw(frame: SkyFrame, dpr: number): void {
    const gl = this.gl;
    if (this.lost || this.base === null || this.tint === null || gl.isContextLost()) return;
    this.lastFrame = frame;
    const width = gl.drawingBufferWidth;
    const height = gl.drawingBufferHeight;
    const scale = Math.hypot(width, height) / 2 / (2 * Math.tan((70 * Math.PI) / 360));
    gl.viewport(0, 0, width, height);
    gl.disable(gl.BLEND);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    if (frame.stars <= 0 && frame.glow <= 0) return;

    const detail = this.detailLevel;
    if (detail !== null && frame.glow > 0) {
      detail.tick += 1;
      detail.wanted = this.tilesInView(frame, width, height, scale);
      for (let i = 0; i < detail.layers.length; i += 1) {
        if (detail.wanted.has(detail.layers[i]!)) detail.seen[i] = detail.tick;
      }
      if (this.fetching) {
        // Only as many as there is room for: a tile with no layer to go to would be unpacked
        // for nothing, and asked for again by the draw its arrival sets off.
        let room = -detail.loading.size;
        for (let i = 0; i < detail.layers.length; i += 1) {
          if (detail.layers[i]! < 0 || !detail.wanted.has(detail.layers[i]!)) room += 1;
        }
        for (const tile of detail.wanted) {
          if (room <= 0 || detail.loading.size >= TILES_AT_ONCE) break;
          if (detail.table[tile] !== 0 || detail.loading.has(tile)) continue;
          room -= 1;
          void this.fetchTile(tile);
        }
      }
    }

    if (frame.glow > 0) {
      const p = this.glowProgram;
      gl.useProgram(p);
      const at = (name: string) => gl.getUniformLocation(p, name);
      // Horizon to J2000 is the transpose of J2000 to horizon; GLSL reads it column by column.
      gl.uniformMatrix3fv(at("uSky"), false, new Float32Array(frame.horizon));
      gl.uniform2f(at("uCenter"), width / 2, height / 2);
      gl.uniform1f(at("uScale"), scale);
      gl.uniform1f(at("uGlow"), frame.glow * GLOW_GAIN);
      gl.uniform1f(at("uColour"), GLOW_COLOUR);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.base);
      gl.uniform1i(at("uBase"), 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.tint);
      gl.uniform1i(at("uTint"), 1);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, detail?.array ?? this.empty.array);
      gl.uniform1i(at("uTiles"), 2);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, detail?.pages ?? this.empty.pages);
      gl.uniform1i(at("uPages"), 3);
      gl.uniform3f(
        at("uDetail"),
        detail?.file.columns ?? 0,
        detail?.file.rows ?? 0,
        detail?.file.tile ?? 0,
      );
      gl.uniform1f(at("uFine"), this.fine);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    if (frame.stars > 0 && this.starVao !== null) {
      const p = this.starProgram;
      gl.useProgram(p);
      const at = (name: string) => gl.getUniformLocation(p, name);
      gl.uniformMatrix3fv(at("uHorizon"), false, columns(frame.horizon));
      gl.uniform2f(at("uCenter"), width / 2, height / 2);
      gl.uniform2f(at("uSize"), width, height);
      gl.uniform1f(at("uScale"), scale);
      gl.uniform1f(at("uStars"), frame.stars);
      gl.uniform1f(at("uDpr"), dpr);
      gl.uniform1f(at("uGain"), STAR_GAIN);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE);
      gl.bindVertexArray(this.starVao);
      gl.drawArrays(gl.POINTS, 0, this.starCount);
      gl.bindVertexArray(null);
      gl.disable(gl.BLEND);
    }
  }

  /** The last frame drawn, to draw again after a tile has come in. */
  last(): SkyFrame | null {
    return this.lastFrame;
  }

  /** Lets everything on the GPU go. The context stays with the canvas, for the next dark. */
  dispose(): void {
    const gl = this.gl;
    this.dropDetail();
    for (const texture of [this.base, this.tint, this.empty.array, this.empty.pages]) gl.deleteTexture(texture);
    gl.deleteBuffer(this.starBuffer);
    gl.deleteVertexArray(this.starVao);
    gl.deleteProgram(this.glowProgram);
    gl.deleteProgram(this.starProgram);
  }
}

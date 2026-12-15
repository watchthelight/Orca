// <wtl> project: orca | file: apps/desktop/src/lib/art.ts | author: watchthelight </wtl>
// Covers. The page never asks a music service for a picture itself: the shell fetches a cover
// from the service's image host, or reads the one the player hands to Windows, and the page
// gets the bytes. They are kept as blobs for as long as they are likely to be shown again.
import type { Player } from "./players";
import type { Item, Track } from "./pod";
import * as shell from "./shell";

/** How many covers are kept. The oldest is let go first. A library's playlists and albums are
 *  all drawn at once, so this is well above one such list: 96 was two short for the first
 *  hundred playlists of one listener (98 pictures), and the list lost its first two. */
const KEPT = 300;
/** A cover asked for this recently may not have reached its image yet, so it is not let go. */
const FRESH_MS = 10_000;
/** What the lightest parts of the blurred artwork are darkened to, as relative luminance. */
const BACKDROP_LUMINANCE = 0.08;
/** The share of the picture that counts as its lightest parts. */
const LIGHTEST = 0.04;
/** Luminous's own darkening, which is the least that is applied. */
const BASE_BRIGHTNESS = 0.75;

/** Where the pictures of a screen come from. The design laboratory has its own. */
export interface ArtSource {
  /** A small cover for a row, or null when there is none. */
  thumb(track: Track, address: string | null): Promise<string | null>;
  /** The cover of the item that plays, or null when there is none. */
  current(item: Item): Promise<string | null>;
  /** Lets go of every picture. What is already on screen stays there. */
  release(): void;
}

function kindOf(bytes: Uint8Array): string | null {
  if (bytes[0] === 0xff && bytes[1] === 0xd8) return "image/jpeg";
  if (bytes[0] === 0x89 && bytes[1] === 0x50) return "image/png";
  if (bytes[0] === 0x52 && bytes[1] === 0x49 && bytes[8] === 0x57) return "image/webp";
  return null;
}

function blobOf(buffer: ArrayBuffer): string | null {
  const bytes = new Uint8Array(buffer);
  const type = kindOf(bytes);
  if (bytes.length === 0 || type === null) return null;
  return URL.createObjectURL(new Blob([bytes], { type }));
}

/** One kept cover: its address in the page, whether it has arrived, and when it was last
 *  asked for. */
interface Entry {
  url: Promise<string | null>;
  done: boolean;
  asked: number;
}

/**
 * Covers the shell fetched, by what was asked for.
 *
 * Letting a cover go revokes its address, and an image that has not read the address yet then
 * shows the browser's broken picture. That happened to the first rows of a long list: every
 * row asks in one go when the list is drawn again, the last asks pushed the first out while
 * they were still on their way, and their addresses were revoked the moment they arrived
 * (seen on 2026-12-15 with 98 pictures and room for 96). So a cover that is still on its way,
 * or was asked for a moment ago, is never the one let go, and the kept ones may be more than
 * `most` for that long.
 */
export class Covers {
  #kept = new Map<string, Entry>();
  #most: number;
  #now: () => number;
  #make: (buffer: ArrayBuffer) => string | null;
  #revoke: (url: string) => void;

  constructor(
    most: number = KEPT,
    now: () => number = () => performance.now(),
    make: (buffer: ArrayBuffer) => string | null = blobOf,
    revoke: (url: string) => void = (url) => URL.revokeObjectURL(url),
  ) {
    this.#most = most;
    this.#now = now;
    this.#make = make;
    this.#revoke = revoke;
  }

  /** How many covers are kept now. */
  get size(): number {
    return this.#kept.size;
  }

  get(key: string, load: () => Promise<ArrayBuffer>): Promise<string | null> {
    const have = this.#kept.get(key);
    if (have !== undefined) {
      // Asked for again: it is the newest now.
      have.asked = this.#now();
      this.#kept.delete(key);
      this.#kept.set(key, have);
      return have.url;
    }
    const entry: Entry = {
      url: load().then(this.#make, () => null),
      done: false,
      asked: this.#now(),
    };
    this.#kept.set(key, entry);
    // A miss is not kept, so the next look can find what was not there yet.
    void entry.url.then((url) => {
      entry.done = true;
      if (url === null && this.#kept.get(key) === entry) this.#kept.delete(key);
    });
    this.#trim();
    return entry.url;
  }

  /** Lets the oldest covers go while there are too many, leaving out the ones that may not
   *  be on show yet. */
  #trim(): void {
    const now = this.#now();
    for (const [oldest, entry] of this.#kept) {
      if (this.#kept.size <= this.#most) break;
      if (!entry.done || now - entry.asked < FRESH_MS) continue;
      this.#kept.delete(oldest);
      void entry.url.then((gone) => {
        if (gone !== null) this.#revoke(gone);
      });
    }
  }

  clear(): void {
    for (const entry of this.#kept.values()) {
      void entry.url.then((gone) => {
        if (gone !== null) this.#revoke(gone);
      });
    }
    this.#kept.clear();
  }
}

const pause = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

/** The covers of a Pod whose player is `player`. */
export function shellArt(player: Player): ArtSource {
  const shelf = new Covers();
  const fromHost = (address: string): Promise<string | null> =>
    shelf.get(address, () => shell.cover(address));
  return {
    thumb: (_track, address) => (address === null ? Promise.resolve(null) : fromHost(address)),
    async current(item) {
      // The catalog's cover is the sharper one. Without a catalog the player's own is used, and
      // the player may hand it to Windows a moment after the title, so it is asked for a few
      // times before giving up.
      if (item.mine.artwork !== null) {
        const cover = await fromHost(item.mine.artwork);
        if (cover !== null) return cover;
      }
      const title = item.track.title;
      for (const wait of [0, 400, 800, 1200, 1600]) {
        if (wait > 0) await pause(wait);
        const cover = await shelf.get(`player:${player}:${item.id}`, () =>
          shell.playerCover(player, title),
        );
        if (cover !== null) return cover;
      }
      return null;
    },
    release: () => shelf.clear(),
  };
}

/** No pictures at all. */
export const noArt: ArtSource = {
  thumb: () => Promise.resolve(null),
  current: () => Promise.resolve(null),
  release: () => {},
};

/** What the backdrop needs of a cover, measured once when it is decoded. */
export interface Prepared {
  /** How far the blurred copy is darkened so pale text stays readable on it. */
  brightness: number;
  /** How far its colors are strengthened: less for a cover that is already vivid. */
  saturation: number;
  /**
   * The cover already blurred, small: a picture that is drawn larger with the window and so
   * stays as soft at every size. Null where the page could not draw it.
   */
  soft: string | null;
}

/** The sides of the small blurred copy, and the blur in its own pixels: a tenth of the side. */
const SOFT_SIDE = 40;
const SOFT_BLUR = 4;

const linear = (value: number): number => {
  const part = value / 255;
  return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
};

/**
 * Brightness and saturation from the RGBA pixels of a small copy. Brightness follows the
 * relative luminance of the picture's lightest parts and not its mean: a dark cover with a sun
 * in it is light where the sun is, and a line of the queue can stand right there. Saturation
 * follows the mean chroma, so a vivid cover is not made louder still.
 */
export function measure(pixels: Uint8ClampedArray): { brightness: number; saturation: number } {
  // One value for each cell. A cell is wider than the blur, so a light cell stays about as
  // light on the screen as it is here.
  const cells: number[] = [];
  let chroma = 0;
  for (let at = 0; at < pixels.length; at += 4) {
    const r = pixels[at] ?? 0;
    const g = pixels[at + 1] ?? 0;
    const b = pixels[at + 2] ?? 0;
    cells.push(0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b));
    chroma += (Math.max(r, g, b) - Math.min(r, g, b)) / 255;
  }
  if (cells.length === 0) return { brightness: BASE_BRIGHTNESS, saturation: 1 };
  cells.sort((a, b) => b - a);
  const top = cells.slice(0, Math.max(1, Math.round(cells.length * LIGHTEST)));
  const light = top.reduce((sum, value) => sum + value, 0) / top.length;
  // Brightness scales the encoded values, so the factor that reaches the target luminance is
  // its ratio to the measure, brought back through the display curve.
  const wanted = light <= 0 ? 1 : (BACKDROP_LUMINANCE / light) ** (1 / 2.2);
  const meanChroma = chroma / cells.length;
  return {
    brightness: Math.min(BASE_BRIGHTNESS, Math.max(0.3, wanted)),
    saturation: Math.min(1.15, Math.max(0.85, 1.2 - 0.7 * meanChroma)),
  };
}

/** The covers measured last, by address. The stage and the surroundings each ask for the cover
 * that plays, at the same moment: the second one gets the first one's answer and the picture is
 * decoded, drawn and softened once. A cover that could not be read is asked for again. */
const prepared = new Map<string, Promise<Prepared | null>>();
const PREPARED_KEPT = 4;

/** Loads and decodes a picture and measures it for the backdrop (see `measure`). */
export function prepare(url: string): Promise<Prepared | null> {
  const known = prepared.get(url);
  if (known !== undefined) return known;
  const made = readCover(url);
  prepared.set(url, made);
  void made.then((ready) => {
    if (ready === null && prepared.get(url) === made) prepared.delete(url);
  });
  while (prepared.size > PREPARED_KEPT) {
    const oldest = prepared.keys().next().value;
    if (oldest === undefined) break;
    prepared.delete(oldest);
  }
  return made;
}

async function readCover(url: string): Promise<Prepared | null> {
  const image = new Image();
  image.decoding = "async";
  image.src = url;
  try {
    await image.decode();
  } catch {
    return null;
  }
  const side = 24;
  const canvas = document.createElement("canvas");
  canvas.width = side;
  canvas.height = side;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  const plain: Prepared = { brightness: BASE_BRIGHTNESS, saturation: 1, soft: null };
  if (context === null) return plain;
  let pixels: Uint8ClampedArray;
  try {
    context.drawImage(image, 0, 0, side, side);
    pixels = context.getImageData(0, 0, side, side).data;
  } catch {
    return plain;
  }
  return { ...measure(pixels), soft: softCopy(image) };
}

/**
 * The cover blurred on a small canvas. It is drawn with a margin and the middle kept, so the
 * blur does not pull the edges toward transparent.
 */
function softCopy(image: HTMLImageElement): string | null {
  const margin = SOFT_BLUR * 2;
  const canvas = document.createElement("canvas");
  canvas.width = SOFT_SIDE;
  canvas.height = SOFT_SIDE;
  const context = canvas.getContext("2d");
  if (context === null) return null;
  try {
    context.filter = `blur(${SOFT_BLUR}px)`;
    context.drawImage(image, -margin, -margin, SOFT_SIDE + 2 * margin, SOFT_SIDE + 2 * margin);
    return canvas.toDataURL("image/png");
  } catch {
    return null;
  }
}

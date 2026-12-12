// <wtl> project: orca | file: apps/desktop/src/lib/art.ts | author: watchthelight </wtl>
// Covers. The page never asks a music service for a picture itself: the shell fetches a cover
// from the service's image host, or reads the one the player hands to Windows, and the page
// gets the bytes. They are kept as blobs for as long as they are likely to be shown again.
import type { Player } from "./players";
import type { Item, Track } from "./pod";
import * as shell from "./shell";

/** How many covers are kept. The oldest is let go first. */
const KEPT = 96;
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

/** Covers the shell fetched, by what was asked for. */
class Shelf {
  #kept = new Map<string, Promise<string | null>>();

  get(key: string, load: () => Promise<ArrayBuffer>): Promise<string | null> {
    const have = this.#kept.get(key);
    if (have !== undefined) {
      // Asked for again: it is the newest now.
      this.#kept.delete(key);
      this.#kept.set(key, have);
      return have;
    }
    const wanted = load().then(blobOf, () => null);
    this.#kept.set(key, wanted);
    // A miss is not kept, so the next look can find what was not there yet.
    void wanted.then((url) => {
      if (url === null && this.#kept.get(key) === wanted) this.#kept.delete(key);
    });
    for (const [oldest, url] of this.#kept) {
      if (this.#kept.size <= KEPT) break;
      this.#kept.delete(oldest);
      void url.then((gone) => {
        if (gone !== null) URL.revokeObjectURL(gone);
      });
    }
    return wanted;
  }

  clear(): void {
    for (const url of this.#kept.values()) {
      void url.then((gone) => {
        if (gone !== null) URL.revokeObjectURL(gone);
      });
    }
    this.#kept.clear();
  }
}

const pause = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

/** The covers of a Pod whose player is `player`. */
export function shellArt(player: Player): ArtSource {
  const shelf = new Shelf();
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

/**
 * Loads and decodes a picture, and says how far its blurred copy has to be darkened for pale
 * text to stay readable on it. The measure is the relative luminance of the picture's lightest
 * parts and not its mean: a dark cover with a sun in it is light where the sun is, and a line
 * of the queue can stand right there.
 */
export async function prepare(url: string): Promise<{ brightness: number } | null> {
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
  if (context === null) return { brightness: BASE_BRIGHTNESS };
  let pixels: Uint8ClampedArray;
  try {
    context.drawImage(image, 0, 0, side, side);
    pixels = context.getImageData(0, 0, side, side).data;
  } catch {
    return { brightness: BASE_BRIGHTNESS };
  }
  const linear = (value: number): number => {
    const part = value / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  };
  // One value for each of 576 cells. A cell is wider than the blur, so a light cell stays
  // about as light on the screen as it is here.
  const cells: number[] = [];
  for (let at = 0; at < pixels.length; at += 4) {
    cells.push(
      0.2126 * linear(pixels[at] ?? 0) +
        0.7152 * linear(pixels[at + 1] ?? 0) +
        0.0722 * linear(pixels[at + 2] ?? 0),
    );
  }
  cells.sort((a, b) => b - a);
  const top = cells.slice(0, Math.max(1, Math.round(cells.length * LIGHTEST)));
  const light = top.reduce((sum, value) => sum + value, 0) / top.length;
  // Brightness scales the encoded values, so the factor that reaches the target luminance is
  // its ratio to the measure, brought back through the display curve.
  const wanted = light <= 0 ? 1 : (BACKDROP_LUMINANCE / light) ** (1 / 2.2);
  return { brightness: Math.min(BASE_BRIGHTNESS, Math.max(0.3, wanted)) };
}

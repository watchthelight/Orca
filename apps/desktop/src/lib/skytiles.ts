// <wtl> project: orca | file: apps/desktop/src/lib/skytiles.ts | author: watchthelight </wtl>
// Reads the tile files of the Milky Way (scripts/sky/milkyway.py, docs/design/milky-way.md).
// A file is "ORCASKY1", then little-endian u32 width, height, tile, channels, count, then count
// pairs of u32 (offset, length), then the tiles, each deflated on its own. A tile holds
// (tile + 2) squared pixels: its own and a border of one pixel from its neighbours.

export interface TileFile {
  width: number;
  height: number;
  tile: number;
  channels: number;
  /** Tiles across and down. */
  columns: number;
  rows: number;
  /** Offset and length of each tile's deflated bytes, row by row from the north. */
  index: Uint32Array;
  bytes: Uint8Array;
}

const MAGIC = "ORCASKY1";

/** Reads the head of a tile file. Throws on anything that is not one. */
export function readTileFile(buffer: ArrayBuffer): TileFile {
  const bytes = new Uint8Array(buffer);
  if (bytes.length < 28 || String.fromCharCode(...bytes.subarray(0, 8)) !== MAGIC) {
    throw new Error("not a sky tile file");
  }
  const view = new DataView(buffer);
  const [width, height, tile, channels, count] = [8, 12, 16, 20, 24].map((at) => view.getUint32(at, true)) as [
    number,
    number,
    number,
    number,
    number,
  ];
  const columns = width / tile;
  const rows = height / tile;
  if (!Number.isInteger(columns) || !Number.isInteger(rows) || columns * rows !== count) {
    throw new Error("sky tile file does not add up");
  }
  if (28 + count * 8 > bytes.length) throw new Error("sky tile file is cut short");
  const index = new Uint32Array(count * 2);
  for (let i = 0; i < count * 2; i += 1) index[i] = view.getUint32(28 + i * 4, true);
  for (let i = 0; i < count; i += 1) {
    if (index[i * 2]! + index[i * 2 + 1]! > bytes.length) throw new Error("sky tile file is cut short");
  }
  return { width, height, tile, channels, columns, rows, index, bytes };
}

/** The pixels of one tile, (tile + 2) squared times its channels, inflated. */
export async function tilePixels(file: TileFile, column: number, row: number): Promise<Uint8Array> {
  const at = row * file.columns + column;
  const offset = file.index[at * 2]!;
  const length = file.index[at * 2 + 1]!;
  const stream = new Blob([file.bytes.slice(offset, offset + length)])
    .stream()
    .pipeThrough(new DecompressionStream("deflate"));
  const pixels = new Uint8Array(await new Response(stream).arrayBuffer());
  const side = file.tile + 2;
  if (pixels.length !== side * side * file.channels) throw new Error("sky tile has the wrong size");
  return pixels;
}

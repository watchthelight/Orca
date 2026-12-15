// <wtl> project: orca | file: apps/desktop/src/lib/skytiles.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { readTileFile, tilePixels } from "./skytiles";

async function deflate(bytes: Uint8Array): Promise<Uint8Array> {
  const stream = new Blob([bytes.slice()]).stream().pipeThrough(new CompressionStream("deflate"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

/** A file as scripts/sky/milkyway.py writes one, for a plane of `width` by `height`. */
async function fileOf(
  width: number,
  height: number,
  tile: number,
  fill: (column: number, row: number) => number,
): Promise<ArrayBuffer> {
  const side = tile + 2;
  const blobs: Uint8Array[] = [];
  for (let row = 0; row < height / tile; row += 1)
    for (let column = 0; column < width / tile; column += 1)
      blobs.push(await deflate(new Uint8Array(side * side).fill(fill(column, row))));
  const headLength = 28 + blobs.length * 8;
  const total = headLength + blobs.reduce((sum, blob) => sum + blob.length, 0);
  const out = new Uint8Array(total);
  const view = new DataView(out.buffer);
  out.set([..."ORCASKY1"].map((c) => c.charCodeAt(0)), 0);
  [width, height, tile, 1, blobs.length].forEach((n, i) => view.setUint32(8 + i * 4, n, true));
  let offset = headLength;
  blobs.forEach((blob, i) => {
    view.setUint32(28 + i * 8, offset, true);
    view.setUint32(32 + i * 8, blob.length, true);
    out.set(blob, offset);
    offset += blob.length;
  });
  return out.buffer;
}

describe("sky tile files", () => {
  it("reads the head and each tile", async () => {
    const file = readTileFile(await fileOf(8, 4, 2, (column, row) => row * 10 + column));
    expect([file.columns, file.rows, file.channels]).toEqual([4, 2, 1]);
    const pixels = await tilePixels(file, 3, 1);
    expect(pixels.length).toBe(16);
    expect(pixels[0]).toBe(13);
  });

  it("refuses what is not one", async () => {
    expect(() => readTileFile(new ArrayBuffer(40))).toThrow("not a sky tile file");
    const cut = (await fileOf(8, 4, 2, () => 1)).slice(0, 60);
    expect(() => readTileFile(cut)).toThrow("cut short");
  });
});

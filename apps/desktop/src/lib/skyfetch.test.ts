// <wtl> project: orca | file: apps/desktop/src/lib/skyfetch.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { SKY_FILES, heldSkyMap, sha256Hex } from "./skyfetch";

/** A tile file of that width with two empty tiles (lib/skytiles.ts). */
function head(width: number): ArrayBuffer {
  const bytes = new Uint8Array(44);
  bytes.set(new TextEncoder().encode("ORCASKY1"));
  const view = new DataView(bytes.buffer);
  for (const [at, value] of [[8, width], [12, width / 2], [16, width / 2], [20, 1], [24, 2], [28, 44], [36, 44]]) {
    view.setUint32(at!, value!, true);
  }
  return bytes.buffer;
}

describe("the finer sky map", () => {
  it("hashes as sha256sum does", async () => {
    expect(await sha256Hex(new ArrayBuffer(0))).toBe("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
  });

  it("is nothing where no display needs one", async () => {
    expect(await heldSkyMap(async () => new ArrayBuffer(0))).toBeNull();
  });

  it("refuses bytes that are not the file", async () => {
    await expect(heldSkyMap(async () => new Uint8Array([1, 2, 3]).buffer)).rejects.toThrow();
    await expect(heldSkyMap(async () => head(8192))).rejects.toThrow("not the file it should be");
  });

  it("knows only the two levels that do not ship", () => {
    expect(Object.keys(SKY_FILES).map(Number)).toEqual([8192, 16384]);
  });
});

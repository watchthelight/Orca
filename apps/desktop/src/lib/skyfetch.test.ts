// <wtl> project: orca | file: apps/desktop/src/lib/skyfetch.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { SKY_FILES, sha256Hex, skyLevel } from "./skyfetch";

describe("the finer sky maps", () => {
  it("hashes as sha256sum does", async () => {
    expect(await sha256Hex(new ArrayBuffer(0))).toBe("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
  });

  it("refuses bytes that are not the file", async () => {
    await expect(skyLevel(8192, async () => new Uint8Array([1, 2, 3]).buffer)).rejects.toThrow("not the file it should be");
  });

  it("knows only the two levels that do not ship", async () => {
    expect(Object.keys(SKY_FILES).map(Number)).toEqual([8192, 16384]);
    await expect(skyLevel(4096, async () => new ArrayBuffer(0))).rejects.toThrow("no sky map");
  });
});

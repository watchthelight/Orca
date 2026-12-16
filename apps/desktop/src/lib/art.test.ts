// <wtl> project: orca | file: apps/desktop/src/lib/art.test.ts | author: watchthelight </wtl>
import { describe, expect, it } from "vitest";
import { Covers, measure } from "./art";

/** A picture of `count` pixels, all of one color. */
function flat(count: number, r: number, g: number, b: number): Uint8ClampedArray {
  const pixels = new Uint8ClampedArray(count * 4);
  for (let at = 0; at < pixels.length; at += 4) pixels.set([r, g, b, 255], at);
  return pixels;
}

describe("measuring a cover for the backdrop", () => {
  it("darkens a light cover more than a dark one", () => {
    const light = measure(flat(576, 240, 230, 210));
    const dark = measure(flat(576, 30, 30, 40));
    expect(light.brightness).toBeLessThan(dark.brightness);
    expect(light.brightness).toBeGreaterThanOrEqual(0.3);
    expect(dark.brightness).toBeLessThanOrEqual(0.75);
  });

  it("follows the lightest parts, so one sun in a dark cover counts", () => {
    const night = flat(576, 20, 20, 30);
    const withSun = flat(576, 20, 20, 30);
    for (let cell = 0; cell < 30; cell += 1) withSun.set([255, 210, 120, 255], cell * 4);
    expect(measure(withSun).brightness).toBeLessThan(measure(night).brightness);
  });

  it("strengthens the colors of a muted cover and not of a vivid one", () => {
    const grey = measure(flat(576, 120, 120, 120));
    const vivid = measure(flat(576, 230, 40, 20));
    expect(grey.saturation).toBeGreaterThan(1);
    expect(vivid.saturation).toBeLessThan(1);
    expect(vivid.saturation).toBeGreaterThanOrEqual(0.85);
  });
});

describe("the covers that are kept", () => {
  /** A cache with room for `most`, a clock that is set by hand, and a record of what was let go. */
  function kept(most: number) {
    const clock = { ms: 0 };
    const gone: string[] = [];
    let made = 0;
    const covers = new Covers(
      most,
      () => clock.ms,
      () => `picture:${(made += 1)}`,
      (url) => void gone.push(url),
    );
    const fetched: string[] = [];
    const ask = (key: string): Promise<string | null> =>
      covers.get(key, () => {
        fetched.push(key);
        return Promise.resolve(new ArrayBuffer(4));
      });
    return { covers, clock, gone, fetched, ask };
  }
  const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

  it("lets nothing go that was asked for in the same go, however many there are", async () => {
    // A list of 98 rows drawn at once with room for 96: the first two were pushed out while
    // they were on their way, and their images showed the broken picture.
    const { covers, gone, ask } = kept(96);
    const keys = Array.from({ length: 98 }, (_, at) => `cover ${at}`);
    const urls = await Promise.all(keys.map(ask));
    await settle();
    expect(urls.every((url) => url !== null)).toBe(true);
    expect(gone).toEqual([]);
    expect(covers.size).toBe(98);
  });

  it("gives the same pictures when the list is drawn again, without fetching them again", async () => {
    const { clock, gone, fetched, ask } = kept(96);
    const keys = Array.from({ length: 98 }, (_, at) => `cover ${at}`);
    const first = await Promise.all(keys.map(ask));
    await settle();
    clock.ms += 60_000;
    const again = await Promise.all(keys.map(ask));
    await settle();
    expect(again).toEqual(first);
    expect(fetched.length).toBe(98);
    expect(gone).toEqual([]);
  });

  it("lets the oldest go once they are no longer fresh and there are too many", async () => {
    const { covers, clock, gone, ask } = kept(3);
    const first = await Promise.all(["a", "b", "c", "d"].map(ask));
    await settle();
    expect(gone).toEqual([]);
    clock.ms += 60_000;
    await ask("e");
    await settle();
    // Five with room for three: the two oldest go, and the newest stays although it is one
    // too many by no count.
    expect(gone).toEqual([first[0], first[1]]);
    expect(covers.size).toBe(3);
  });

  it("does not keep a cover that did not come, so it can be asked for again", async () => {
    const covers = new Covers(3, () => 0, () => null, () => undefined);
    let asked = 0;
    const load = (): Promise<ArrayBuffer> => {
      asked += 1;
      return Promise.resolve(new ArrayBuffer(0));
    };
    expect(await covers.get("none", load)).toBeNull();
    await settle();
    expect(await covers.get("none", load)).toBeNull();
    expect(asked).toBe(2);
  });
});

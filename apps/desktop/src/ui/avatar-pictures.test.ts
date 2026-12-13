// <wtl> project: orca | file: apps/desktop/src/ui/avatar-pictures.test.ts | author: watchthelight </wtl>
// Every avatar of someone in the Pod shows their chosen picture. 1.2.0 missed the one on the
// invite screen, so this reads each screen and finds every named avatar that has no picture.
// Somebody who only asks to join has sent no picture yet, and an empty seat has nobody.
import { describe, expect, it } from "vitest";

const sources = import.meta.glob<string>(["../**/*.svelte", "!../lab/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});

describe("avatars", () => {
  it("give every member of the Pod their picture", () => {
    const missing: string[] = [];
    for (const [file, source] of Object.entries(sources)) {
      for (const match of source.matchAll(/<Avatar\b[^>]*?\/>/gs)) {
        const tag = match[0];
        if (!/\bname=/.test(tag) || /\bpicture=/.test(tag)) continue;
        if (/name=\{asking\./.test(tag)) continue;
        missing.push(`${file}: ${tag.replace(/\s+/g, " ")}`);
      }
    }
    expect(missing).toEqual([]);
  });
});

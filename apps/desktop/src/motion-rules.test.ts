// <wtl> project: orca | file: apps/desktop/src/motion-rules.test.ts | author: watchthelight </wtl>
// The rules of docs/design/motion.md, read from every stylesheet and component, so a later
// change cannot quietly break them.
import { describe, expect, it } from "vitest";

const files = import.meta.glob<string>(["./**/*.svelte", "./**/*.css", "!./lab/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The CSS of a file: a component's style block, or the whole stylesheet. */
function cssOf(name: string, source: string): string {
  if (name.endsWith(".css")) return source;
  return /<style>([\s\S]*?)<\/style>/.exec(source)?.[1] ?? "";
}

const sheets = Object.entries(files)
  .map(([name, source]) => [name, cssOf(name, source)] as const)
  .filter(([, css]) => css !== "");

/** Every declaration of `property` in a stylesheet, with what it is set to. */
function declarations(css: string, property: string): string[] {
  return Array.from(css.matchAll(new RegExp(`(?:^|[\\s;{])${property}\\s*:([^;}]*)`, "g")), (m) =>
    (m[1] ?? "").trim(),
  );
}

describe("motion rules", () => {
  it("take durations from the shared tokens, not from numbers in place", () => {
    const loose: string[] = [];
    for (const [name, css] of sheets) {
      if (name.endsWith("tokens.css") || name.endsWith("splash.css")) continue;
      for (const value of [...declarations(css, "transition"), ...declarations(css, "animation")]) {
        if (/\b\d+m?s\b/.test(value.replace(/\b0s\b/g, ""))) loose.push(`${name}: ${value}`);
      }
    }
    expect(loose).toEqual([]);
  });

  it("never lift, grow or tilt what is only pointed at", () => {
    const lifted: string[] = [];
    for (const [name, css] of sheets) {
      for (const block of css.matchAll(/([^{}]*:hover[^{}]*)\{([^{}]*)\}/g)) {
        if (/\b(transform|scale|translate|rotate)\s*:(?!\s*none\b)/.test(block[2] ?? "")) {
          lifted.push(`${name}: ${(block[1] ?? "").trim()}`);
        }
      }
    }
    expect(lifted).toEqual([]);
  });

  it("have no endless or pulsing animation", () => {
    const endless: string[] = [];
    for (const [name, css] of sheets) {
      for (const value of [...declarations(css, "animation"), ...declarations(css, "animation-iteration-count")]) {
        if (/\binfinite\b|\balternate\b/.test(value)) endless.push(`${name}: ${value}`);
      }
    }
    expect(endless).toEqual([]);
  });

  it("are left out for whoever asked Windows for less motion", () => {
    const missing: string[] = [];
    for (const [name, css] of sheets) {
      const moves =
        declarations(css, "transition").some((value) => value !== "none") ||
        declarations(css, "animation").some((value) => value !== "none");
      if (moves && !css.includes("prefers-reduced-motion")) missing.push(name);
    }
    expect(missing).toEqual([]);
  });
});

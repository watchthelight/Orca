// <wtl> project: orca | file: apps/desktop/src/styles/classes.test.js | author: watchthelight </wtl>
// A class that styles/ui.css or styles/base.css defines belongs to them. A component that
// names one of its own elements the same gets everything the shared rule sets, on top of its
// own. That happened once: a wrapper called `surface` took the raised panel's border, ground
// and backdrop blur, which put a blur as large as the window behind every screen, and the Pod
// screen drew at half its frame rate with a cover behind it (docs/design/motion.md,
// Measurements). This test fails a component that defines a shared class in its own styles.
// Plain JavaScript, because the type check has no Node types.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const here = dirname(fileURLToPath(import.meta.url));
const src = resolve(here, "..");

/** The classes a stylesheet starts a rule with. */
function classesOf(css) {
  const found = new Set();
  for (const [, selectors] of css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/(?:^|\})\s*([^{}@]+)\{/g)) {
    for (const selector of selectors.split(",")) {
      const name = /^\s*\.([A-Za-z][\w-]*)/.exec(selector)?.[1];
      if (name !== undefined) found.add(name);
    }
  }
  return found;
}

function components(folder = src) {
  const found = [];
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) found.push(...components(path));
    else if (name.endsWith(".svelte")) found.push(path);
  }
  return found;
}

const shared = new Set(["ui.css", "base.css"].flatMap((file) => [...classesOf(readFileSync(resolve(here, file), "utf8"))]));

// A component that means to add to a shared class says so here, with the reason.
const meant = new Map([
  // Only the color of a transport button that is switched on, which no other place needs.
  ["pod/Controls.svelte", ["icon-button"]],
]);

describe("the classes the shared stylesheets define", () => {
  it("are found", () => {
    expect(shared.has("surface")).toBe(true);
    expect(shared.has("button")).toBe(true);
    expect(components().length).toBeGreaterThan(30);
  });

  it("are not defined again by a component", () => {
    const again = [];
    for (const path of components()) {
      const file = relative(src, path).replaceAll("\\", "/");
      const css = /<style[^>]*>([\s\S]*?)<\/style>/.exec(readFileSync(path, "utf8"))?.[1];
      if (css === undefined) continue;
      for (const name of classesOf(css)) {
        if (shared.has(name) && !(meant.get(file) ?? []).includes(name)) again.push(`${file}: .${name}`);
      }
    }
    expect(again).toEqual([]);
  });

  it("put no blur behind anything as large as a screen", () => {
    // The wrapper every screen stands in sets its place and nothing that paints.
    const wrapper = readFileSync(resolve(src, "ui", "Surface.svelte"), "utf8");
    const css = /<style[^>]*>([\s\S]*?)<\/style>/.exec(wrapper)?.[1] ?? "";
    expect(css).not.toMatch(/filter|background|border|box-shadow/);
    expect(wrapper).not.toMatch(/class="[^"]*\bsurface\b/);
  });
});

describe("a menu that opens over the screen", () => {
  const tokens = readFileSync(resolve(here, "tokens.css"), "utf8");

  it("has a solid ground in every tone", () => {
    // At night and over a cover the panels are half see-through with a blur behind them. A menu
    // had that ground without the blur, and "Create a Pod" showed through its choices.
    const menus = [...tokens.matchAll(/--menu: ([^;]+);/g)].map((found) => found[1].trim());
    const panels = tokens.match(/--panel: [^;]+;/g) ?? [];
    expect(menus.length).toBe(panels.length);
    for (const ground of menus) expect(ground, ground).not.toMatch(/\/|rgba|hsla|transparent/);
  });

  it("is the player menu's ground", () => {
    const select = readFileSync(resolve(src, "ui", "PlayerSelect.svelte"), "utf8");
    const menu = /\.player__menu \{[^}]*\}/.exec(select)?.[0] ?? "";
    expect(menu).toMatch(/background: var\(--menu\);/);
  });
});

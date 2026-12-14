// <wtl> project: orca | file: apps/desktop/src/styles/type.test.js | author: watchthelight </wtl>
// Orca's type has one source, styles/tokens.css, and three faces that ship inside the program
// (styles/fonts.css). These tests hold the rules of docs/design/typography.md:
//   - every face names a file that is there, and nothing is fetched;
//   - the display face is used only for large titles, at a weight that stays crisp;
//   - nothing at text size is smaller than 12 px, lighter than 400 or in the display face;
//   - no stylesheet chooses a face, a size or a shorthand of its own.
// Plain JavaScript, because the type check has no Node types.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const here = dirname(fileURLToPath(import.meta.url));
const src = resolve(here, "..");
const fonts = readFileSync(resolve(here, "fonts.css"), "utf8");
const tokens = readFileSync(resolve(here, "tokens.css"), "utf8");
const faces = fonts.match(/@font-face \{[^}]*\}/g) ?? [];
const familyOf = (face) => /font-family: "([^"]+)"/.exec(face)?.[1];

/** The smallest size a --text token can come out at, in px. A clamp's floor is its first part. */
const text = [...tokens.matchAll(/(--text-[a-z-]+): (\d+) (clamp\((\d+(?:\.\d+)?)px[^)]*\)|(\d+(?:\.\d+)?)px)\s*\/\s*([\d.]+)(px)? var\(--font-([a-z]+)\);/g)].map((found) => ({
  name: found[1],
  weight: Number(found[2]),
  size: Number(found[4] ?? found[5]),
  line: found[7] === "px" ? Number(found[6]) / Number(found[4] ?? found[5]) : Number(found[6]),
  face: found[8],
}));

/** Every stylesheet under src: .css files and the style blocks of components. */
function sheets(folder = src) {
  const found = [];
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) found.push(...sheets(path));
    else if (name.endsWith(".css")) found.push({ file: relative(src, path).replaceAll("\\", "/"), css: readFileSync(path, "utf8") });
    else if (name.endsWith(".svelte")) {
      const css = /<style[^>]*>([\s\S]*?)<\/style>/.exec(readFileSync(path, "utf8"))?.[1];
      if (css !== undefined) found.push({ file: relative(src, path).replaceAll("\\", "/"), css });
    }
  }
  return found;
}

const declarations = sheets()
  .filter((sheet) => !["styles/tokens.css", "styles/fonts.css"].includes(sheet.file))
  .flatMap((sheet) => [...sheet.css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/(?:^|[;{\s])(font(?:-[a-z]+)?)\s*:\s*([^;}]+)/g)].map((found) => ({ file: sheet.file, property: found[1], value: found[2].trim() })));

describe("the faces Orca ships", () => {
  it("come from files that are there, in the one format WebView2 needs", () => {
    expect(faces.length).toBe(11);
    for (const face of faces) {
      const file = /url\("([^"]+)"\)/.exec(face)?.[1] ?? "";
      expect(file).toMatch(/^\.\.\/\.\.\/node_modules\/@fontsource(-variable)?\/.+\.woff2$/);
      expect(existsSync(resolve(here, file)), file).toBe(true);
      expect(face).toMatch(/unicode-range:/);
    }
  });

  it("are three, each named first by its token", () => {
    expect([...new Set(faces.map(familyOf))].sort()).toEqual(["Cormorant Garamond Variable", "DM Mono", "DM Sans Variable"]);
    expect(tokens).toMatch(/--font-ui: "DM Sans Variable",/);
    expect(tokens).toMatch(/--font-display: "Cormorant Garamond Variable",/);
    expect(tokens).toMatch(/--font-mono: "DM Mono",/);
  });

  it("are fetched from nowhere", () => {
    expect(fonts).not.toMatch(/https?:|\/\/fonts\.|@import/);
    for (const page of ["index.html", "splash.html"]) {
      const html = readFileSync(resolve(src, "..", page), "utf8");
      expect(html).toMatch(/href="\/src\/styles\/fonts\.css"/);
      expect(html).not.toMatch(/fonts\.googleapis|fonts\.gstatic/);
    }
    const shell = readFileSync(resolve(src, "..", "src-tauri", "tauri.conf.json"), "utf8");
    const policies = shell.match(/"font-src":\s*"[^"]*"/g) ?? [];
    expect(policies.length).toBeGreaterThan(0);
    for (const policy of policies) expect(policy.replace(/\s/g, "")).toBe(`"font-src":"'self'"`);
  });

  it("give the sans its optical sizes and the serif numerals that stand on the line", () => {
    for (const face of faces.filter((one) => familyOf(one) === "DM Sans Variable")) expect(face).toMatch(/-opsz-normal\.woff2/);
    for (const face of faces.filter((one) => familyOf(one) === "Cormorant Garamond Variable")) expect(face).toMatch(/font-feature-settings: "lnum";/);
  });

  it("have a file for every weight the mono is asked for", () => {
    const weights = faces.filter((face) => familyOf(face) === "DM Mono").map((face) => /font-weight: (\d+);/.exec(face)?.[1]);
    expect([...new Set(weights)].sort()).toEqual(["400", "500"]);
    for (const token of text.filter((one) => one.face === "mono")) expect(["400", "500"]).toContain(String(token.weight));
  });
});

describe("the scale", () => {
  it("is read whole by this test", () => {
    // A token this test cannot read would escape every rule below.
    expect(text.length).toBe((tokens.match(/^\s*--text-[a-z-]+:/gm) ?? []).length);
    expect(text.length).toBeGreaterThanOrEqual(10);
  });

  it("keeps the display face for large titles, semibold", () => {
    const display = text.filter((token) => token.face === "display");
    expect(display.map((token) => token.name).sort()).toEqual(["--text-display", "--text-title"]);
    for (const token of display) {
      expect(token.size, token.name).toBeGreaterThanOrEqual(28);
      expect(token.weight, token.name).toBeGreaterThanOrEqual(600);
      expect(token.line, token.name).toBeGreaterThanOrEqual(1.1);
      expect(token.line, token.name).toBeLessThanOrEqual(1.3);
    }
  });

  it("sets nothing at text size under 12 px, lighter than regular or tighter than it reads", () => {
    for (const token of text.filter((one) => one.face !== "display")) {
      expect(token.size, token.name).toBeGreaterThanOrEqual(12);
      expect([400, 500, 600], token.name).toContain(token.weight);
      expect(token.line, token.name).toBeGreaterThanOrEqual(1.2);
      expect(token.line, token.name).toBeLessThanOrEqual(1.5);
    }
  });

  it("uses few sizes", () => {
    const sizes = [...new Set(text.filter((token) => token.face === "ui" && !token.name.includes("subtitle")).map((token) => token.size))].sort((a, b) => a - b);
    expect(sizes).toEqual([12, 14, 16, 18]);
  });
});

describe("the stylesheets", () => {
  it("are found", () => {
    expect(declarations.length).toBeGreaterThan(60);
  });

  it("take their type from the tokens", () => {
    const own = declarations.filter(({ property, value }) => {
      if (property === "font") {
        // A token, what the parent has, the window's glyph font, or a size worked out from the
        // element's own (an initial in a picture).
        return !(/^var\(--text-[a-z-]+\)$/.test(value) || value === "inherit" || value.includes("var(--font-caption)") || /calc\(var\(--size\)/.test(value));
      }
      if (property === "font-family") return !(value === "var(--font-mono)" || value === "inherit");
      if (property === "font-size") return /\d(px|pt|rem)/.test(value);
      if (property === "font-weight") return !["400", "500", "600", "inherit"].includes(value);
      return false;
    });
    expect(own.map((one) => `${one.file}: ${one.property}: ${one.value}`)).toEqual([]);
  });

  it("never name the display face themselves", () => {
    const named = sheets().filter((sheet) => sheet.file !== "styles/tokens.css" && sheet.file !== "lab/Type.svelte" && /--font-display|Cormorant/.test(sheet.css.replace(/\/\*[\s\S]*?\*\//g, "")) && sheet.file !== "styles/fonts.css");
    expect(named.map((sheet) => sheet.file)).toEqual([]);
  });
});

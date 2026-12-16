// <wtl> project: orca | file: apps/desktop/src/webcontrol-pages.test.ts | author: watchthelight </wtl>
// The phone page of Web Control exists twice: Orca serves one on the home network and the relay
// serves the other. Their look and their logic are one text between marks, copied by
// scripts/webcontrol-sync.mjs. This holds the two together and keeps a few rules of the text.
// What the pages do is held by webcontrol-page.test.js, which runs them.
import { describe, expect, it } from "vitest";
import home from "../../../crates/app/src/webcontrol.html?raw";
import relay from "../../../services/reports/src/control.js?raw";

const MARKS: readonly (readonly [string, string])[] = [
  ["/* control:style */", "/* /control:style */"],
  ["<!-- control:body -->", "<!-- /control:body -->"],
  ["// control:core", "// /control:core"],
];

function between(text: string, [open, close]: readonly [string, string]): string {
  const from = text.indexOf(open);
  const to = text.indexOf(close);
  if (from < 0 || to < from) throw new Error(`no ${open} ... ${close}`);
  return text.slice(from + open.length, to);
}

describe("the two Web Control pages", () => {
  it("hold the same look and the same logic", () => {
    for (const marks of MARKS) {
      expect(between(relay, marks), marks[0]).toBe(between(home, marks));
    }
  });

  it("keep to what a template literal can hold, since the relay keeps the text in one", () => {
    for (const marks of MARKS) {
      const part = between(home, marks);
      expect(part.includes("`"), marks[0]).toBe(false);
      expect(part.includes("${"), marks[0]).toBe(false);
      // The literal reads an escape before the page's script does. An escape for a quotation
      // mark, a backslash or a line end would break the script on the relay's page and on no
      // other, so only characters from U+00A0 on may be written as one.
      for (const found of part.matchAll(/\\(u[0-9a-fA-F]{4})?/g)) {
        const escape = found[1];
        expect(escape, `${marks[0]}: a bare backslash`).toBeDefined();
        if (escape !== undefined) {
          expect(Number.parseInt(escape.slice(1), 16), `${marks[0]}: \\${escape}`).toBeGreaterThanOrEqual(0xa0);
        }
      }
    }
  });

  it("write the name as Orca, with no capitals forced on it", () => {
    for (const page of [home, relay]) {
      expect(page).toContain("<h1>Orca</h1>");
      expect(page).not.toMatch(/text-transform:\s*uppercase/);
      expect(page).not.toContain("ORCA");
    }
  });

  it("run one script each, by a nonce, and write no handler into their markup", () => {
    for (const page of [home, relay]) {
      expect(page.match(/<script/g), "one script").toHaveLength(1);
      expect(page).toContain('<script nonce="__orca_nonce__">');
      // An attribute such as onload="..." is a script of its own, which the nonce does not
      // cover. What the page does on a click or a load is set from its script.
      expect(page).not.toMatch(/\son[a-z]+\s*=\s*["'\\]/);
    }
    expect(relay).toContain("script-src 'nonce-${nonce}'");
    expect(relay).not.toContain("script-src 'unsafe-inline'");
  });

  it("build what they show from outside text through the DOM, not as markup", () => {
    const core = between(home, MARKS[2]!);
    // The page's own drawings are the one thing parsed from a string, in one place.
    expect(core.match(/\.innerHTML\s*=/g)).toHaveLength(1);
    expect(core).toContain("t.innerHTML = IC[name]");
    expect(core).not.toContain("outerHTML");
    expect(core).not.toContain("insertAdjacentHTML");
    expect(core).not.toContain("document.write");
  });

  it("show less motion when the phone asks for it", () => {
    expect(between(home, MARKS[0]!)).toContain("prefers-reduced-motion: reduce");
  });
});

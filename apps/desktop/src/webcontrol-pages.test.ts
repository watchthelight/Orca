// <wtl> project: orca | file: apps/desktop/src/webcontrol-pages.test.ts | author: watchthelight </wtl>
// The phone page of Web Control exists twice: Orca serves one on the home network and the relay
// serves the other. Their look and their logic are one text between marks, copied by
// scripts/webcontrol-sync.mjs. This holds the two together and keeps a few rules of the page.
import { describe, expect, it } from "vitest";
import home from "../src-tauri/src/webcontrol.html?raw";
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
      expect(/\\(?!u[0-9a-fA-F]{4})/.test(part), marks[0]).toBe(false);
    }
  });

  it("write the name as Orca, with no capitals forced on it", () => {
    for (const page of [home, relay]) {
      expect(page).toContain("<h1>Orca</h1>");
      expect(page).not.toMatch(/text-transform:\s*uppercase/);
      expect(page).not.toContain("ORCA");
    }
  });

  it("call a track added only on the Pod's yes, or when the queue shows it after a lost answer", () => {
    const core = between(home, MARKS[2]!);
    const button = core.slice(core.indexOf("function addButton"), core.indexOf("function hitRow"));
    // The word is set in one place, and that place is reached from the checked answer alone.
    expect(core.match(/textContent = "Added"/g)).toHaveLength(1);
    expect(button.match(/added\(\)/g)).toHaveLength(2); // its definition and one call
    expect(button).toContain("if (r && r.ok === true) { added(); return; }");
    // The other way in is the queue itself: a lost answer is settled by what the Pod holds.
    expect(button).toContain("took: added");
    expect(core).toContain("if (countOf(w.key) <= w.before) return true;");
  });

  it("tell a refused add from a lost answer, beside the button", () => {
    const core = between(home, MARKS[2]!);
    const button = core.slice(core.indexOf("function addButton"), core.indexOf("function hitRow"));
    expect(button).toContain('"Not added. "');
    expect(button).toContain("Look at the queue before you add it again.");
    // Neither goes to the line at the foot of the page, which disappears.
    expect(button).not.toContain("toast(");
  });

  it("keep playing a row now and removing it as two targets, neither inside the other", () => {
    const core = between(home, MARKS[2]!);
    const row = core.slice(core.indexOf("function fillRow"), core.indexOf("function renderQueue"));
    expect(row.indexOf("</button>")).toBeLessThan(row.indexOf('class="rm"'));
  });

  it("show less motion when the phone asks for it", () => {
    expect(between(home, MARKS[0]!)).toContain("prefers-reduced-motion: reduce");
  });
});

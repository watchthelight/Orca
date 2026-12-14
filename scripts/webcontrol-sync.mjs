// <wtl> project: orca | file: scripts/webcontrol-sync.mjs | author: watchthelight </wtl>
// The phone page of Web Control exists twice: Orca serves one on the home network
// (apps/desktop/src-tauri/src/webcontrol.html) and the relay serves the other
// (services/reports/src/control.js). Their look and their logic are the same text, kept between
// marks; only the transport differs. This copies the marked parts from the first into the
// second. `node scripts/webcontrol-sync.mjs` writes, `--check` only compares and fails when
// they differ. apps/desktop/src/webcontrol-pages.test.ts makes the same comparison in the tests.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const home = `${root}apps/desktop/src-tauri/src/webcontrol.html`;
const relay = `${root}services/reports/src/control.js`;

const MARKS = [
  ["/* control:style */", "/* /control:style */"],
  ["<!-- control:body -->", "<!-- /control:body -->"],
  ["// control:core", "// /control:core"],
];

function between(text, [open, close], file) {
  const from = text.indexOf(open);
  const to = text.indexOf(close);
  if (from < 0 || to < from) throw new Error(`${file} has no ${open} ... ${close}`);
  return { from: from + open.length, to };
}

const source = readFileSync(home, "utf8");
let target = readFileSync(relay, "utf8");
let differs = false;
for (const marks of MARKS) {
  const at = between(source, marks, home);
  const part = source.slice(at.from, at.to);
  // The relay keeps the text in a template literal, which reads an escape before the page's
  // script does. So \\u2026 is the character itself by the time the phone has it, and an
  // escape for a quotation mark, a backslash or a line end would break the script there and
  // nowhere else. Only escapes of characters from U+00A0 on are let through.
  const escapes = [...part.matchAll(/\\(u[0-9a-fA-F]{4})?/g)];
  const unsafe = escapes.some((found) => found[1] === undefined || Number.parseInt(found[1].slice(1), 16) < 0xa0);
  if (part.includes("`") || part.includes("${") || unsafe) {
    throw new Error(`${marks[0]}: a backtick, a dollar sign before a brace, or a backslash that is not a \\u escape of a character from U+00A0 on`);
  }
  const there = between(target, marks, relay);
  if (target.slice(there.from, there.to) !== part) differs = true;
  target = target.slice(0, there.from) + part + target.slice(there.to);
}

if (process.argv.includes("--check")) {
  if (differs) {
    console.error("the two Web Control pages differ: run node scripts/webcontrol-sync.mjs");
    process.exit(1);
  }
  console.log("the two Web Control pages hold the same text");
} else {
  writeFileSync(relay, target);
  console.log(differs ? "copied into services/reports/src/control.js" : "nothing to copy");
}

// <wtl> project: orca | file: scripts/design/wording-diff.mjs | author: watchthelight </wtl>
// Lists every sentence of the interface that differs between two versions of Orca, as a table
// of before and after. It takes the string files (apps/desktop/src/strings) as they are at a
// git revision and as they are in the working tree, loads both, and compares what each entry
// says. An entry that is a function is called with sample values, and with every kind of
// failure its text names, so the sentences inside it are compared too. A value that was passed
// in is shown as the name of its parameter, in braces.
//
//   node scripts/design/wording-diff.mjs v1.8.0 > table.md
//
// Node reads the TypeScript files itself (22.18 or later). Nothing is measured here: the output
// is the wording, complete, so that a list of changes does not depend on what somebody
// remembered to write down.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const revision = process.argv[2];
if (!revision) {
  console.error("usage: node scripts/design/wording-diff.mjs <git revision>");
  process.exit(2);
}
const STRINGS = "apps/desktop/src/strings";
const LIB = "apps/desktop/src/lib";

/** Copies the string files and the one helper they call into a folder Node can load from. */
function stage(read, names) {
  const dir = mkdtempSync(path.join(tmpdir(), "orca-wording-"));
  mkdirSync(path.join(dir, "strings"));
  mkdirSync(path.join(dir, "lib"));
  // Node wants the file's ending in the address of an import.
  const ended = (text) => text.replace(/from "(\.\.?\/[^"]+)"/g, 'from "$1.ts"');
  for (const name of names) {
    const text = read(`${STRINGS}/${name}`);
    if (text !== null) writeFileSync(path.join(dir, "strings", name), ended(text));
  }
  const friends = read(`${LIB}/friends.ts`) ?? "export function hoursOf() { return ''; }";
  writeFileSync(path.join(dir, "lib", "friends.ts"), ended(friends));
  for (const type of ["pod", "library", "players"]) writeFileSync(path.join(dir, "lib", `${type}.ts`), "export {};\n");
  return dir;
}

const names = readdirSync(path.join(root, STRINGS)).filter((name) => name.endsWith(".ts") && !name.endsWith(".test.ts"));
const then = stage((file) => {
  try {
    return execFileSync("git", ["show", `${revision}:${file}`], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  } catch {
    return null;
  }
}, names);
const now = stage((file) => readFileSync(path.join(root, file), "utf8"), names);

/** The kinds a file's text tells apart: every word after `case`. */
function kindsOf(text) {
  return [...new Set([...text.matchAll(/case "([a-z_]+)"/g)].map((found) => found[1]))];
}

const MARKS = ["<a>", "<b>", "<c>"];
const REASONS = ["not_allowed", "gone", "anchor_gone", "full", "stale", "invalid", "too_fast"];

/** Values to try a function with. Each list is tried by itself. */
function samples(kinds) {
  const objects = kinds.flatMap((kind) =>
    kind === "rejected"
      ? REASONS.map((reason) => ({ kind, reason }))
      : [{ kind, detail: "<detail>", what: "<what>" }],
  );
  return [
    ["spotify"], ["tidal"], ["spotify", 2, 3], ["<a>"], ["<a>", "<b>"], [["<a>", "<b>"]], ["<a>", 7], [7, 9], [1, 9],
    [7, 9, "<c>"], [7, 9, null], ["<a>", false], ["host"], ["guest"], [null], [1048576, 4194304], [""],
    ...["no_picture", "sign_in_again", "not_signed_in", "player_closed"].map((why) => ["<a>", why]),
    ...kinds.map((kind) => [kind]),
    ...objects.flatMap((value) => [[value, "spotify"], [value, "tidal"], [value, "TIDAL"], [value]]),
  ];
}

/** The names a function gives its parameters, read from its text. */
function parametersOf(value) {
  const head = /^(?:async\s*)?(?:function\s*\w*\s*)?\(([^)]*)\)/.exec(String(value));
  return head === null ? [] : head[1].split(",").map((name) => name.split("=")[0].trim());
}

/** The sentence with every value that was passed in replaced by its parameter's name. */
function shown(text, args, parameters) {
  let out = text;
  args.forEach((arg, index) => {
    const name = `{${parameters[index] ?? index + 1}}`;
    if (typeof arg === "string" && arg.startsWith("<")) out = out.replaceAll(arg, name);
    if (typeof arg === "number") out = out.replace(new RegExp(`\\b${arg}\\b`, "g"), name);
    if (Array.isArray(arg)) for (const one of arg) out = out.replaceAll(one, name);
  });
  return out.replaceAll("<detail>", "{detail}").replaceAll("<what>", "{what}");
}

/**
 * The sentence without anything that was passed in. Two samples that give the same sentence
 * around different values have the same form, and the sentence is listed once.
 */
function formOf(text, args) {
  let out = text;
  for (const arg of args) {
    if (arg === "" || (typeof arg === "object" && arg !== null && !Array.isArray(arg))) continue;
    out = out.replaceAll(String(arg), "{}");
    if (Array.isArray(arg)) for (const one of arg) out = out.replaceAll(one, "{}");
  }
  return out.replaceAll("<detail>", "{}").replaceAll("<what>", "{}").replace(/Spotify|TIDAL/g, "{}");
}

/** How many of the sample values still stand in the sentence as they were passed. */
function leaks(text, args) {
  return args.filter((arg) => !(typeof arg === "string" && arg.startsWith("<")) && typeof arg !== "object" && arg !== "" && text.includes(String(arg))).length
    + args.filter((arg) => arg === null && text.includes("null")).length;
}

/** Everything a module says, by where it says it: the sentence, its form, and how clean. */
function said(value, at, kinds, out) {
  if (typeof value === "string") out.set(at, { text: value, form: value, leaks: 0 });
  else if (typeof value === "function") {
    const parameters = parametersOf(value);
    const call = (args) => {
      try {
        const text = value(...args);
        return typeof text === "string" && !/undefined|\[object Object\]|NaN/.test(text) ? text : null;
      } catch {
        return null; // Not a value this function takes.
      }
    };
    samples(kinds).forEach((given, index) => {
      let args = given;
      let text = call(args);
      if (text === null) return;
      // A word that only passes through (a name, a reason) is the same sentence whatever the
      // word. Put a mark in its place: if the sentence is the same around the mark, show that.
      const marked = given.map((arg, at) => (typeof arg === "string" && !arg.startsWith("<") ? MARKS[at] ?? arg : arg));
      const around = call(marked);
      if (around !== null) {
        let back = around;
        marked.forEach((mark, at) => {
          if (mark !== given[at]) back = back.replaceAll(mark, given[at]);
        });
        if (back === text) [args, text] = [marked, around];
      }
      out.set(`${at}(${index})`, { text: shown(text, args, parameters), form: formOf(text, args), leaks: leaks(text, args) });
    });
  } else if (value !== null && typeof value === "object") {
    for (const [key, inner] of Object.entries(value)) said(inner, `${at}.${key}`, kinds, out);
  }
}

async function load(dir, name) {
  const out = new Map();
  let module;
  try {
    module = await import(pathToFileURL(path.join(dir, "strings", name)).href);
  } catch {
    return out;
  }
  const kinds = kindsOf(readFileSync(path.join(dir, "strings", name), "utf8"));
  for (const [key, value] of Object.entries(module)) said(value, key, kinds, out);
  return out;
}

const cell = (text) => text.replaceAll("|", "\\|").replaceAll("\n", " ");
const entry = (at) => at.replace(/\(\d+\)$/, "");
let changed = 0;
for (const name of names) {
  const [before, after] = [await load(then, name), await load(now, name)];
  const pairs = new Map();
  for (const [at, is] of after) {
    const was = before.get(at);
    if (was === undefined || was.text === is.text) continue;
    const key = `${was.form}\u0000${is.form}`;
    const kept = pairs.get(key);
    if (kept === undefined || was.leaks + is.leaks < kept[2]) pairs.set(key, [was.text, is.text, was.leaks + is.leaks]);
  }
  // An entry is gone or new as a whole: one that both versions have is compared above.
  const had = new Set([...before.keys()].map(entry));
  const has = new Set([...after.keys()].map(entry));
  const gone = [...before].filter(([at]) => !has.has(entry(at))).map(([, one]) => one);
  const fresh = [...after].filter(([at]) => !had.has(entry(at))).map(([, one]) => one);
  if (pairs.size === 0 && gone.length === 0 && fresh.length === 0) continue;
  console.log(`\n### ${name}\n`);
  if (pairs.size > 0) {
    console.log("| Before | After |\n| --- | --- |");
    for (const [was, is] of pairs.values()) console.log(`| ${cell(was)} | ${cell(is)} |`);
    changed += pairs.size;
  }
  const only = (title, list) => {
    const unique = new Map();
    for (const one of list) {
      const kept = unique.get(one.form);
      if (kept === undefined || one.leaks < kept.leaks) unique.set(one.form, one);
    }
    if (unique.size === 0) return;
    console.log(`\n${title}\n`);
    for (const one of unique.values()) console.log(`- ${cell(one.text)}`);
  };
  only("Gone:", gone);
  only("New:", fresh);
}
console.error(`${changed} sentences differ`);

// <wtl> project: orca | file: scripts/notices/build.mjs | author: watchthelight </wtl>
// Writes target/notices/THIRD-PARTY-NOTICES.txt: Orca's own license, then the license text of
// every package that is built into a release. A release build builds the file into the program
// and puts it next to the downloads (docs/RELEASING.md).
//
//   node scripts/notices/build.mjs
//
// Needs cargo-about on the path and the crates in
// cargo's registry folder (`cargo fetch --locked`, or any build). Nothing is fetched here: the
// texts are read from the packages as they sit on the disk. A crate whose license cannot be told
// stops the script.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const outDir = join(root, "target", "notices");
const outFile = join(outDir, "THIRD-PARTY-NOTICES.txt");
const rule = "=".repeat(80);
const thin = "-".repeat(80);

const unix = (text) => text.replaceAll("\r\n", "\n").replaceAll("\r", "\n");

function fontsPart() {
  // The three typefaces drawn into the program (crates/ui/src/text.rs), each with its own license
  // file from assets/fonts, and Skia, the drawing library inside skia-safe, which the crate's own
  // license does not cover.
  const blocks = [];
  for (const [name, folder] of [
    ["DM Sans", "dm-sans"],
    ["DM Mono", "dm-mono"],
    ["Cormorant Garamond", "cormorant-garamond"],
  ]) {
    const text = unix(readFileSync(join(root, "assets", "fonts", folder, "LICENSE"), "utf8")).trim();
    blocks.push([thin, `${name} (assets/fonts/${folder})`, "", text].join("\n"));
  }
  const skia = unix(readFileSync(join(root, "scripts", "notices", "skia.txt"), "utf8"))
    .replace(/^#.*<wtl>.*\n/, "")
    .trim();
  blocks.push([thin, "Skia (BSD-3-Clause)  https://skia.org", "", skia].join("\n"));
  return blocks.join("\n\n");
}

function cratesPart() {
  const part = join(outDir, "crates.txt");
  execFileSync(
    "cargo",
    [
      "about",
      "generate",
      "--manifest-path",
      "apps/native/Cargo.toml",
      "--config",
      "scripts/notices/about.toml",
      "--offline",
      "--locked",
      "--fail",
      "--output-file",
      part,
      "scripts/notices/rust.hbs",
    ],
    { cwd: root, stdio: "inherit" },
  );
  return unix(readFileSync(part, "utf8")).trim();
}

mkdirSync(outDir, { recursive: true });
const version = JSON.parse(readFileSync(join(root, "apps", "desktop", "package.json"), "utf8")).version;
const crates = cratesPart();
const pages = fontsPart();

const text = [
  `Orca ${version}: licenses`,
  "",
  "Orca is under the PolyForm Noncommercial License 1.0.0, and its text comes first. After it",
  "come the license texts of what is built into Orca: its typefaces and the drawing library Skia,",
  "and then the Rust crates. Versions 1.0.0 to 1.2.1 of Orca were under the MIT license.",
  "",
  "Packages under the Mozilla Public License 2.0 are used as their authors published them. The",
  "source of each one is at the address listed with it.",
  "",
  rule,
  "Orca  https://github.com/watchthelight/Orca",
  "",
  unix(readFileSync(join(root, "LICENSE"), "utf8")).trim(),
  "",
  rule,
  "The night sky",
  "",
  "The Milky Way is drawn from milkyway_2020_16k.exr of Deep Star Maps 2020, by the NASA/Goddard",
  "Space Flight Center Scientific Visualization Studio (https://svs.gsfc.nasa.gov/4851). Gaia DR2:",
  "ESA/Gaia/DPAC. NASA's visualization is in the public domain. The Gaia data in it are",
  "distributed by ESA under the CC BY-NC 3.0 IGO license",
  "(https://creativecommons.org/licenses/by-nc/3.0/igo/), which allows noncommercial use with",
  "credit; Orca changes the map's brightness curve, blurs it lightly and cuts it into tiles",
  "(scripts/sky/milkyway.py).",
  "",
  "The stars are from the Hipparcos Main Catalogue (ESA 1997, ESA SP-1200), as served by NASA",
  "HEASARC. Credit: ESA. The data of the ESA Space Science Archives are distributed under the",
  "CC BY-NC 3.0 IGO license. Orca keeps the stars to magnitude 6.5, moved by their proper motion",
  "to 2026.0 (scripts/sky/stars.py).",
  "",
  rule,
  "Typefaces and the drawing library",
  "",
  pages,
  "",
  rule,
  "Rust crates",
  "",
  crates,
  "",
].join("\n");

writeFileSync(outFile, text);
const packages = pages.split(thin).length - 1;
const groups = crates.split(thin).length - 1;
console.log(`${outFile}: ${text.length} characters, ${packages} font and library texts, ${groups} crate license texts`);

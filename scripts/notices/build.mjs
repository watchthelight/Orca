// <wtl> project: orca | file: scripts/notices/build.mjs | author: watchthelight </wtl>
// Writes target/notices/THIRD-PARTY-NOTICES.txt: Orca's own license, then the license text of
// every package that is built into a release. A release build puts the file into the installer
// and next to the downloads (docs/RELEASING.md).
//
//   node scripts/notices/build.mjs
//
// Needs cargo-about on the path, the npm packages installed (`pnpm install`) and the crates in
// cargo's registry folder (`cargo fetch --locked`, or any build). Nothing is fetched here: the
// texts are read from the packages as they sit on the disk. A crate whose license cannot be told
// stops the script. So does an npm package that ships no license text, unless its package.json
// names the MIT license: then the standard text is printed with a line that says so.
import { execFileSync, execSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const outDir = join(root, "target", "notices");
const outFile = join(outDir, "THIRD-PARTY-NOTICES.txt");
const rule = "=".repeat(80);
const thin = "-".repeat(80);

const unix = (text) => text.replaceAll("\r\n", "\n").replaceAll("\r", "\n");

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

function interfacePackages() {
  // The packages the pages are built from, with everything those depend on. More than what the
  // bundler keeps, which is the safe side for a list of notices.
  const listed = JSON.parse(
    execSync("pnpm -C apps/desktop licenses list --prod --json", {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const packages = [];
  for (const [license, entries] of Object.entries(listed)) {
    for (const entry of entries) {
      entry.paths.forEach((path, at) => {
        packages.push({
          name: entry.name,
          version: entry.versions[at] ?? entry.versions[0],
          license,
          homepage: entry.homepage ?? `https://www.npmjs.com/package/${entry.name}`,
          path,
        });
      });
    }
  }
  packages.sort((a, b) => a.name.localeCompare(b.name, "en"));
  return packages;
}

function licenseTexts(one) {
  const texts = readdirSync(one.path)
    .filter((name) => /^(licen[sc]e|copying|notice)/i.test(name))
    .sort()
    .map((name) => unix(readFileSync(join(one.path, name), "utf8")).trim());
  if (texts.length > 0) {
    return texts;
  }
  const manifest = JSON.parse(readFileSync(join(one.path, "package.json"), "utf8"));
  if (manifest.license !== "MIT") {
    throw new Error(`${one.name} ${one.version} has no license text in ${one.path}`);
  }
  const author = typeof manifest.author === "string" ? manifest.author : manifest.author?.name;
  const said = author ? ` and ${author} as its author` : "";
  return [
    `The package ships no license file. Its package.json names the MIT license${said}.`,
    MIT,
  ];
}

function interfacePart() {
  const blocks = [];
  for (const one of interfacePackages()) {
    const head = `${one.name} ${one.version} (${one.license})  ${one.homepage}`;
    blocks.push([thin, head, "", licenseTexts(one).join("\n\n")].join("\n"));
  }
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
      "apps/desktop/src-tauri/Cargo.toml",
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
const pages = interfacePart();

const text = [
  `Orca ${version}: licenses`,
  "",
  "Orca is under the PolyForm Noncommercial License 1.0.0, and its text comes first. After it",
  "come the license texts of the packages that are built into Orca: the packages of the interface,",
  "from npm, and then the Rust crates. Versions 1.0.0 to 1.2.1 of Orca were under the MIT license.",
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
  "Packages of the interface",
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
console.log(`${outFile}: ${text.length} characters, ${packages} npm packages, ${groups} crate license texts`);

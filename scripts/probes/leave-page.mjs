// <wtl> project: orca | file: scripts/probes/leave-page.mjs | author: watchthelight </wtl>
//
// Shows that a window of Orca stays on Orca's own pages.
//
// The pages hold no link that leads away, so the probe makes the attempts itself. Through the
// debugging port of a debug build it has the main window's page try to leave in the four ways
// a page can: set its own address, open a new window, follow a link, and follow a link that
// asks for a new window. After each try it lists the pages the browser holds and has the page
// ask the shell a question, which only Orca's own page is allowed to do. At the end the
// browser's net log shows whether a request for the other address was begun, and how many
// bytes its network stack sent beyond this computer.
//
//   node scripts/probes/leave-page.mjs --net-log <file outside the repository>
//        [--profile <empty folder>] [--out <text file>] [--exe target/debug/orca.exe]
//        [--port 9362] [--to https://example.org/orca-probe]
//        [--note "<what is special about this build>"]
//
// --profile gives the browser a profile folder of its own for the run. Without it the browser
// uses Orca's, and a page that an earlier run fetched is answered from its cache, with no
// request on the network to see. The probe leaves the folder where it is.
//
// It needs a debug build, like scripts/probes/ipc-at-close.mjs, and the page server on port
// 1420 unless the build has its pages inside. Without the shell's guard the window does leave,
// and without the browser argument that stops name lookups a request for --to goes out: keep
// --to on a name or an address set aside for examples.
//
// The net log names every address that browser profile asked for. It is not for the
// repository. What this probe prints has only its own --to address in it.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { inPage, mainPage, pages, settled } from "./debug-port.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

const WAYS = [
  ["address", "by setting its own address"],
  ["window", "by opening a new window"],
  ["link", "by following a link"],
  ["link-window", "by following a link that asks for a new window"],
];

function options(argv) {
  const chosen = {
    exe: path.join(root, "target", "debug", "orca.exe"),
    port: 9362,
    to: "https://example.org/orca-probe",
    netLog: null,
    profile: null,
    out: null,
    note: null,
  };
  for (let at = 0; at < argv.length; at += 1) {
    const name = argv[at];
    const value = () => {
      at += 1;
      if (argv[at] === undefined) throw new Error(`${name} needs a value`);
      return argv[at];
    };
    if (name === "--exe") chosen.exe = path.resolve(value());
    else if (name === "--port") chosen.port = Number(value());
    else if (name === "--to") chosen.to = new URL(value()).href;
    else if (name === "--net-log") chosen.netLog = path.resolve(value());
    else if (name === "--profile") chosen.profile = path.resolve(value());
    else if (name === "--out") chosen.out = path.resolve(value());
    else if (name === "--note") chosen.note = value();
    else throw new Error(`unknown option ${name}`);
  }
  if (chosen.netLog === null) throw new Error("--net-log <file> is needed");
  if (/[\s"]/.test(chosen.netLog)) throw new Error("the net log path may hold no blank and no quote");
  return chosen;
}

/** Inside the page: try to leave for `to`, and say what the browser gave back. */
function leave(way, to) {
  if (way === "address") {
    window.location.assign(to);
    return "asked";
  }
  if (way === "window") {
    return window.open(to) === null ? "window.open gave nothing" : "window.open gave a window";
  }
  const link = document.createElement("a");
  link.href = to;
  if (way === "link-window") link.target = "_blank";
  document.body.append(link);
  link.click();
  link.remove();
  return "clicked";
}

/** Inside the page: where it is, and whether the shell still answers it. */
async function state() {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  let shell = "has no way to the shell";
  if (typeof invoke === "function") {
    shell = await invoke("app_info").then(
      () => "the shell answers it",
      () => "the shell refuses it",
    );
  }
  return { at: window.location.origin, shell };
}

async function main() {
  const chosen = options(process.argv.slice(2));
  if (!existsSync(chosen.exe)) throw new Error(`no program at ${chosen.exe}`);
  rmSync(chosen.netLog, { force: true });
  mkdirSync(path.dirname(chosen.netLog), { recursive: true });

  const env = {
    ...process.env,
    ORCA_DEV_DEBUG_PORT: String(chosen.port),
    ORCA_DEV_NET_LOG: chosen.netLog,
    ORCA_DEV_PLAYER: "sim",
    // Its own copy, also while another Orca runs. Without the switch a second start hands its
    // arguments to the first copy and ends.
    ORCA_DEV_MANY: "1",
  };
  delete env.ORCA_DEV_LAB;
  if (chosen.profile !== null) {
    mkdirSync(chosen.profile, { recursive: true });
    if (readdirSync(chosen.profile).length !== 0) throw new Error("--profile needs an empty folder");
    env.WEBVIEW2_USER_DATA_FOLDER = chosen.profile;
  }
  const taken = new Date().toISOString().replace(/\.\d+Z$/, "Z");
  const child = spawn(chosen.exe, [], { env, stdio: "ignore" });
  const ended = new Promise((resolve) => child.once("exit", (code) => resolve(code)));

  const tries = [];
  let home;
  try {
    let page = await mainPage(chosen.port);
    await settled(page.socket);
    home = new URL(page.address).origin;
    for (const [way, words] of WAYS) {
      const said = await inPage(page.socket, leave, way, chosen.to);
      await sleep(1500);
      const held = (await pages(chosen.port)).map((target) => new URL(target.url).origin);
      // A page that did leave is a new document: ask it again from the start.
      let now = await inPage(page.socket, state);
      if (now === null) {
        page = await mainPage(chosen.port, 5000);
        now = await inPage(page.socket, state);
      }
      tries.push({ words, said, held, now });
    }
  } finally {
    child.kill();
  }
  await Promise.race([ended, sleep(5000)]);
  // The browser writes the end of its log as it goes down.
  await sleep(1500);

  const read = spawnSync(
    "python",
    [path.join(root, "scripts", "probes", "net-log-read.py"), chosen.netLog, "--skip", "localhost:1420"],
    { encoding: "utf8" },
  );
  if (read.status !== 0) throw new Error(`the net log could not be read: ${read.stderr}`);
  const beyond = /^sent to far ends other than this computer: (\d+) bytes$/m.exec(read.stdout);
  if (beyond === null) throw new Error("the reader did not say what was sent");

  const lines = [];
  if (chosen.out !== null) {
    const name = path.relative(root, chosen.out).replaceAll("\\", "/");
    lines.push(`<wtl> project: orca | file: ${name} | author: watchthelight </wtl>`);
  }
  lines.push(`taken: ${taken}`);
  lines.push(`program: ${path.relative(root, chosen.exe).replaceAll("\\", "/")}`);
  if (chosen.note !== null) lines.push(`build: ${chosen.note}`);
  lines.push(`page address: ${home}`);
  lines.push(`browser profile: ${chosen.profile === null ? "Orca's own" : "a new one for this run"}`);
  lines.push(`the main window's page was asked to leave for ${chosen.to}`);
  for (const { words, said, held, now } of tries) {
    lines.push(
      `  ${words}: ${said}; the browser then held ${held.length} page(s), at ${[...new Set(held)].join(" and ")}; ` +
        `the main page was at ${now?.at ?? "an unknown place"} and ${now?.shell ?? "did not answer"}`,
    );
  }
  lines.push(`bytes the browser's network stack sent beyond this computer: ${beyond[1]}`);
  lines.push("what the browser's net log holds (scripts/probes/net-log-read.py):");
  lines.push(read.stdout.trimEnd());
  const text = `${lines.join("\n")}\n`;
  if (chosen.out !== null) {
    mkdirSync(path.dirname(chosen.out), { recursive: true });
    // The reader's lines arrive with the line ends of the system.
    writeFileSync(chosen.out, text.replaceAll("\r\n", "\n"));
  }
  process.stdout.write(text);
  const stayed = tries.every(({ held, now }) => held.every((at) => at === home) && now?.at === home);
  if (!stayed) process.exitCode = 1;
}

main().then(
  () => process.exit(process.exitCode ?? 0),
  (error) => {
    console.error(String(error?.message ?? error));
    process.exit(1);
  },
);

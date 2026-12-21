// <wtl> project: orca | file: scripts/e2e/two-instances.mjs | author: watchthelight </wtl>
// Two Orca windows on one machine, taken through a whole Pod the way two people would do it:
// one creates the Pod, the other joins with the code and is let in, tracks are added, playback
// is steered from both sides, the queue is edited from both sides, the guest leaves and comes
// back with the link, and the host ends the Pod. Part of it is done on the tray icons: what
// their menus say is read, and playback, resync and End Pod are chosen there. Part of it is
// done in the compact player: the host's window becomes one, steers both players from there
// and goes back to its full size, with the window's size, edge and place above other windows
// read from Windows each time (scripts/probes/window-state.ps1).
//
// The windows are the debug build (target/debug/orca.exe), each with its own engine, joined by
// the real link. Each window gets its own WebView2 profile and, through the debug build's
// ORCA_DEV_DEBUG_PORT switch, a debugging port on the loopback address. This script clicks
// and types through that port. This script drives Orca's own windows only, never a music
// player. The tray menus are read and
// used through scripts/probes/tray-menu.ps1, which says how. Each reading puts the menu on
// screen at the pointer for a moment.
//
// Before a run, from the repository root:
//   cargo build -p orca-desktop
//   pnpm -C apps/desktop exec vite --port 1420 --strictPort     (leave it running)
//
// Then:
//   node scripts/e2e/two-instances.mjs
//       simulated players and a made-up catalog, no sound
//   node scripts/e2e/two-instances.mjs --players live --host spotify --guest tidal
//       the real players. Both must be running, and the catalog credentials must be in the
//       environment (ORCA_TIDAL_CLIENT_ID and ORCA_TIDAL_CLIENT_SECRET). The script turns both
//       players down to 1 percent first and puts their volumes back afterwards. It does not
//       put back what the players were playing: note that before and restore it by hand.
//
// A live run names its four tracks: --tracks "Title|Title|Title|Title" as the catalog writes
// them, --queries with what to type into the search for each (the title when left out), and
// --links with a link for each on the service that has no catalog. --seek is where the host
// seeks to, as a share of the track (0.5 when left out). An account that plays excerpts only
// needs a small share, or its player is parked past the end of the excerpt.
//
// To run the built pages under the release program's content security policy, serve them with
// scripts/e2e/serve-bundle.mjs in place of the development server and name its report file:
//   pnpm -C apps/desktop build
//   node scripts/e2e/serve-bundle.mjs                            (leave it running)
//   node scripts/e2e/two-instances.mjs --policy-reports target/e2e/csp-reports.jsonl
// The run then has one more step, which fails when the policy blocked anything during the Pod.
//
// --linger <seconds> keeps both windows open that long after the last step. It is for
// scripts/probes/net-surface.ps1, which can then see what each program still holds once the
// Pod is over.
//
// A window gets 30 s to answer a request. After that the run fails, says which window it was
// and what each of its processes is doing (scripts/probes/process-threads.ps1), and ends
// everything the windows started.
//
// Pictures of both windows and result.json go to --out (default target/e2e/<players>).
// The exit code is 0 when every step held.

import { spawn, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { home } from "../../apps/desktop/src/strings/home.ts";
import { players as playerWords } from "../../apps/desktop/src/strings/players.ts";
import { pod as words } from "../../apps/desktop/src/strings/pod.ts";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const PAGE = "http://localhost:1420";
/** The names the two players run under. */
const PROCESSES = ["Spotify", "TIDAL"];
/**
 * The processes whose sound a player's is. TIDAL 2.48 plays through a helper of its own and
 * has no entry in the mixer under its own name.
 */
const SOUNDS_AS = { TIDAL: ["TIDALPlayer", "TIDAL"] };
/** How long a window may take over one request before the run gives up on it. */
const ANSWER_MS = 30_000;

function options(argv) {
  const set = {
    players: "sim",
    host: "spotify",
    guest: "tidal",
    out: null,
    ports: 9341,
    hostName: "Bash",
    guestName: "Friend",
    tracks: null,
    queries: null,
    links: null,
    listen: 12,
    seek: 0.5,
    hold: false,
    linger: 0,
    policy: null,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    const value = () => {
      i += 1;
      if (argv[i] === undefined) throw new Error(`${flag} needs a value`);
      return argv[i];
    };
    if (flag === "--players") set.players = value();
    else if (flag === "--host") set.host = value();
    else if (flag === "--guest") set.guest = value();
    else if (flag === "--out") set.out = value();
    else if (flag === "--ports") set.ports = Number.parseInt(value(), 10);
    else if (flag === "--host-name") set.hostName = value();
    else if (flag === "--guest-name") set.guestName = value();
    else if (flag === "--tracks") set.tracks = value();
    else if (flag === "--queries") set.queries = value();
    else if (flag === "--links") set.links = value();
    else if (flag === "--listen") set.listen = Number.parseInt(value(), 10);
    else if (flag === "--seek") set.seek = Number.parseFloat(value());
    else if (flag === "--hold") set.hold = true;
    else if (flag === "--linger") set.linger = Number.parseInt(value(), 10);
    else if (flag === "--policy-reports") set.policy = path.resolve(root, value());
    else throw new Error(`unknown option ${flag}`);
  }
  if (set.players !== "sim" && set.players !== "live") throw new Error("--players is sim or live");
  if (!(set.seek > 0.02 && set.seek < 0.9)) throw new Error("--seek is a share of the track");
  if (!(set.linger >= 0 && set.linger <= 60)) throw new Error("--linger is 0 to 60 seconds");
  for (const side of [set.host, set.guest]) {
    if (side !== "spotify" && side !== "tidal") throw new Error("a player is spotify or tidal");
  }
  set.out = path.resolve(root, set.out ?? path.join("target", "e2e", set.players));
  return set;
}

// ---------------------------------------------------------------------------------------
// The debugging port of one window.

class Window {
  #socket;
  #next = 1;
  #waiting = new Map();

  constructor(side, socket) {
    this.side = side;
    this.#socket = socket;
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      const waiting = this.#waiting.get(message.id);
      if (waiting === undefined) return;
      this.#waiting.delete(message.id);
      if (message.error) waiting.reject(new Error(`${message.error.message}`));
      else waiting.resolve(message.result);
    });
  }

  /** Waits for the main window's page behind `port` and connects to it. */
  static async open(side, port, patience = 40_000) {
    const until = Date.now() + patience;
    let seen = "nothing answered";
    while (Date.now() < until) {
      try {
        const answer = await fetch(`http://127.0.0.1:${port}/json/list`, {
          signal: AbortSignal.timeout(3000),
        });
        const targets = await answer.json();
        const main = targets.find(
          (target) =>
            target.type === "page" && target.url.startsWith(PAGE) && !target.url.includes("splash"),
        );
        seen = targets.map((target) => target.url).join(", ") || "no pages";
        if (main !== undefined) {
          const socket = new WebSocket(main.webSocketDebuggerUrl);
          await new Promise((resolve, reject) => {
            socket.addEventListener("open", resolve, { once: true });
            socket.addEventListener("error", () => reject(new Error("the port refused")), {
              once: true,
            });
          });
          const window = new Window(side, socket);
          await window.send("Page.enable");
          await window.send("Runtime.enable");
          return window;
        }
      } catch (error) {
        seen = String(error?.message ?? error);
      }
      await sleep(250);
    }
    throw new Error(`${side}: no main window on port ${port} (${seen})`);
  }

  /**
   * Sends one request to the window's page. A window that does not answer in time fails the
   * run. The one browser that stopped answering took almost twelve minutes to go on, and by
   * then the Pod's code had run out (docs/evidence/e2e/README.md).
   */
  send(method, params = {}) {
    const id = this.#next;
    this.#next += 1;
    return new Promise((resolve, reject) => {
      const late = setTimeout(() => {
        this.#waiting.delete(id);
        const error = new Error(
          `${this.side}: the window did not answer ${method} within ${ANSWER_MS / 1000} s`,
        );
        error.silent = this.side;
        reject(error);
      }, ANSWER_MS);
      this.#waiting.set(id, {
        resolve: (value) => {
          clearTimeout(late);
          resolve(value);
        },
        reject: (error) => {
          clearTimeout(late);
          reject(error);
        },
      });
      this.#socket.send(JSON.stringify({ id, method, params }));
    });
  }

  close() {
    this.#socket.close();
  }

  /** Runs a function inside the page and gives back what it returns. */
  async run(inPage, ...args) {
    const expression = `(${inPage.toString()})(...${JSON.stringify(args)})`;
    const answer = await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (answer.exceptionDetails !== undefined) {
      const thrown = answer.exceptionDetails.exception;
      const detail =
        thrown?.description ?? JSON.stringify(thrown?.value) ?? answer.exceptionDetails.text;
      throw new Error(`${this.side}: the page threw: ${detail}`);
    }
    return answer.result.value;
  }

  /** Asks the shell the way the page does. */
  ask(command) {
    return this.run((name) => window.__TAURI_INTERNALS__.invoke(name), command);
  }

  view() {
    return this.ask("pod_view");
  }

  telemetry() {
    return this.ask("pod_telemetry");
  }

  /** Where something is on the page, or null. */
  find(spec) {
    return this.run(findInPage, spec);
  }

  async #mouse(type, x, y, more = {}) {
    await this.send("Input.dispatchMouseEvent", { type, x, y, ...more });
  }

  async hover(x, y) {
    await this.#mouse("mouseMoved", x, y);
  }

  /** Waits until the thing is on the page, enabled and not covered, and says where it is. */
  async reach(spec, patience = 12_000) {
    const until = Date.now() + patience;
    let last = null;
    while (Date.now() < until) {
      if (spec.within !== undefined) {
        const around = await this.find(spec.within);
        if (around !== null) await this.hover(around.x, around.y);
      }
      last = await this.find(spec);
      if (last !== null && !last.off && !last.covered) return last;
      await sleep(120);
    }
    const state =
      last === null ? "is not on the page" : last.off ? "is disabled" : "is covered by something";
    throw new Error(`${this.side}: ${describe(spec)} ${state}`);
  }

  async click(spec, patience) {
    const at = await this.reach(spec, patience);
    await this.hover(at.x, at.y);
    await this.#mouse("mousePressed", at.x, at.y, { button: "left", buttons: 1, clickCount: 1 });
    await this.#mouse("mouseReleased", at.x, at.y, { button: "left", buttons: 0, clickCount: 1 });
  }

  /** Clicks at a share of the thing's width, for a slider's track. */
  async clickAlong(spec, share) {
    const at = await this.reach(spec);
    const x = at.x - at.width / 2 + at.width * share;
    await this.hover(x, at.y);
    await this.#mouse("mousePressed", x, at.y, { button: "left", buttons: 1, clickCount: 1 });
    await this.#mouse("mouseReleased", x, at.y, { button: "left", buttons: 0, clickCount: 1 });
  }

  /** Presses on one thing, moves to the upper edge of another in small steps and lets go. */
  async drag(from, to) {
    const start = await this.reach(from);
    const goal = await this.reach(to);
    const endY = goal.y - goal.height / 2 + 4;
    await this.hover(start.x, start.y);
    await this.#mouse("mousePressed", start.x, start.y, {
      button: "left",
      buttons: 1,
      clickCount: 1,
    });
    const steps = 12;
    for (let step = 1; step <= steps; step += 1) {
      const y = start.y + ((endY - start.y) * step) / steps;
      await this.#mouse("mouseMoved", start.x, y, { button: "left", buttons: 1 });
      await sleep(30);
    }
    await this.#mouse("mouseReleased", start.x, endY, { button: "left", buttons: 0, clickCount: 1 });
  }

  /** Replaces what a field holds. */
  async fill(spec, text) {
    await this.click(spec);
    const key = { key: "a", code: "KeyA", windowsVirtualKeyCode: 65, modifiers: 2 };
    await this.send("Input.dispatchKeyEvent", { type: "keyDown", commands: ["selectAll"], ...key });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", ...key });
    await this.send("Input.insertText", { text });
  }

  async enter() {
    const key = { key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 };
    await this.send("Input.dispatchKeyEvent", {
      type: "keyDown",
      text: String.fromCharCode(13),
      ...key,
    });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", ...key });
  }

  /** Waits for words to be readable somewhere on the page. */
  async reads(text, patience = 12_000) {
    const until = Date.now() + patience;
    while (Date.now() < until) {
      if (await this.run(readsInPage, text)) return;
      await sleep(120);
    }
    throw new Error(`${this.side}: the page never said "${text}"`);
  }

  async picture(file) {
    const shot = await this.send("Page.captureScreenshot", { format: "png" });
    await writeFile(file, Buffer.from(shot.data, "base64"));
  }
}

function describe(spec) {
  const inside = spec.within === undefined ? "" : ` in the ${spec.within.kind} "${spec.within.name}"`;
  return `the ${spec.kind} "${spec.name}"${inside}`;
}

/** Runs in the page. Finds one thing by what it is and what it is called. */
function findInPage(spec) {
  const clean = (text) => (text ?? "").split(/[ \t\r\n]+/).join(" ").trim();
  const shown = (element) => {
    const box = element.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) return false;
    const style = getComputedStyle(element);
    return style.visibility !== "hidden" && style.display !== "none";
  };
  const nameOf = (element) => {
    const aria = clean(element.getAttribute("aria-label"));
    if (aria !== "") return aria;
    const by = clean(element.getAttribute("aria-labelledby"));
    if (by !== "") {
      const parts = by.split(" ").map((id) => document.getElementById(id)?.textContent ?? "");
      const text = clean(parts.join(" "));
      if (text !== "") return text;
    }
    if (element instanceof HTMLInputElement && clean(element.placeholder) !== "") {
      return clean(element.placeholder);
    }
    return clean(element.textContent);
  };
  const pools = {
    button: "button, [role=button]",
    field: "input, textarea",
    row: "li",
    slider: "input[type=range], [role=slider]",
  };
  const pick = (from, one) => {
    const all = Array.from(from.querySelectorAll(pools[one.kind])).filter(shown);
    // A control is known by its name, or by the tip it shows when pointed at.
    const fits = all.filter((element) =>
      one.kind === "row"
        ? nameOf(element).includes(one.name)
        : nameOf(element) === one.name || clean(element.getAttribute("title")) === one.name,
    );
    return fits[one.nth ?? 0] ?? null;
  };
  let from = document;
  if (spec.within !== undefined) {
    from = pick(document, spec.within);
    if (from === null) return null;
  }
  const element = pick(from, spec);
  if (element === null) return null;
  element.scrollIntoView({ block: "nearest" });
  const box = element.getBoundingClientRect();
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  const top = document.elementFromPoint(x, y);
  return {
    x,
    y,
    width: box.width,
    height: box.height,
    off: element.disabled === true || element.getAttribute("aria-disabled") === "true",
    covered: spec.kind !== "row" && (top === null || !element.contains(top)),
  };
}

/** Runs in the page. Whether the words stand somewhere a person can read them. */
function readsInPage(text) {
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    if (!node.textContent.includes(text)) continue;
    const parent = node.parentElement;
    if (parent === null) continue;
    const box = parent.getBoundingClientRect();
    const style = getComputedStyle(parent);
    if (box.width > 0 && box.height > 0 && style.visibility !== "hidden") return true;
  }
  return false;
}

// ---------------------------------------------------------------------------------------
// The run.

const set = options(process.argv.slice(2));
const exe = path.join(root, "target", "debug", "orca.exe");
const live = set.players === "live";
const started = new Date();
const record = {
  status: "running",
  players: set.players,
  host: live ? set.host : "simulated",
  guest: live ? set.guest : "simulated",
  started: started.toISOString(),
  steps: [],
  measured: {},
};
const children = [];
const windows = {};
/** Each player's volume and mute in the Windows mixer before a live run turned it down. */
const before = {};
let pictures = 0;

function service(side) {
  if (!live) return words.services.simulated;
  return playerWords.names[side === "host" ? set.host : set.guest];
}

function launch(side, port, at) {
  const env = {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: path.join(root, "target", "e2e", "profiles", side),
    ORCA_DEV_DEBUG_PORT: String(port),
    ORCA_DEV_AT: at,
    // Orca keeps to one running copy. This switch of the debug build lets the two run side by
    // side on one computer.
    ORCA_DEV_MANY: "1",
  };
  if (live) delete env.ORCA_DEV_PLAYER;
  else env.ORCA_DEV_PLAYER = "sim";
  delete env.ORCA_DEV_LAB;
  const child = spawn(exe, [], { env, stdio: ["ignore", "ignore", "pipe"] });
  let said = "";
  child.stderr.on("data", (chunk) => {
    said += chunk.toString();
  });
  children.push({ side, child, said: () => said });
}

/**
 * Reads a player's volume and mute in the Windows mixer. With `level` it sets the volume first,
 * with `muted` the mute.
 */
function mixer(processName, { level = null, muted = null } = {}) {
  const script = path.join(root, "scripts", "probes", "app-audio.ps1");
  for (const sounding of SOUNDS_AS[processName] ?? [processName]) {
    const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
    args.push("-ProcessName", sounding);
    if (level !== null) args.push("-Volume", String(level));
    if (muted !== null) args.push("-Mute", muted ? "on" : "off");
    const done = spawnSync("powershell.exe", args, { encoding: "utf8" });
    const found = /volume=([0-9]+[.,][0-9]+) muted=(True|False)/.exec(done.stdout ?? "");
    if (found !== null) {
      return { level: Number.parseFloat(found[1].replace(",", ".")), muted: found[2] === "True" };
    }
  }
  throw new Error(`${processName} has no volume in the mixer, so it cannot be turned down`);
}

/** Pauses a player through the Windows media controls, as the pause key of a keyboard would. */
function pause(processName) {
  const script = path.join(root, "scripts", "probes", "gsmtc-cmd.ps1");
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
  spawnSync("powershell.exe", [...args, "-App", processName, "-Do", "pause"], { encoding: "utf8" });
}

/**
 * What the threads of a window's processes are doing, one line for each process, for a window
 * that has stopped answering.
 */
function threadsOf(side) {
  const child = children.find((one) => one.side === side)?.child;
  if (child?.pid === undefined) return [];
  const script = path.join(root, "scripts", "probes", "process-threads.ps1");
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
  const done = spawnSync("powershell.exe", [...args, "-Root", String(child.pid)], {
    encoding: "utf8",
  });
  return (done.stdout ?? "")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

/** The words of the tray icon that no page has. The shell's tray module holds them. */
const trayWords = { open: "Open Orca", quit: "Quit", guest: "Guest", noPod: "Not in a Pod" };
/** The tray menu of a window that is in no Pod. */
const trayOutside = {
  entries: [trayWords.open, null, trayWords.noPod, null, trayWords.quit],
  usable: [trayWords.open, trayWords.quit],
};

/**
 * The menu of a window's tray icon as Windows holds it (scripts/probes/tray-menu.ps1): the
 * entries from top to bottom, with null for a dividing line, and the ones that can be chosen.
 * With `choose`, that entry is chosen afterwards, the way a click on it does.
 */
function tray(side, choose = null) {
  const child = children.find((one) => one.side === side)?.child;
  if (child?.pid === undefined) throw new Error(`${side} has no process`);
  const script = path.join(root, "scripts", "probes", "tray-menu.ps1");
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
  args.push("-ProcessId", String(child.pid));
  if (choose !== null) args.push("-Choose", choose);
  const done = spawnSync("powershell.exe", args, { encoding: "utf8" });
  let read;
  try {
    read = JSON.parse(done.stdout);
  } catch {
    const said = `${done.stdout ?? ""} ${done.stderr ?? ""}`.trim();
    throw new Error(`${side}: the tray menu could not be read (${said})`);
  }
  if (!read.window) throw new Error(`${side}: the program has no tray icon`);
  if (!read.opened) throw new Error(`${side}: the tray menu did not open`);
  // In a menu "&&" stands for one "&" on screen.
  const shown = (entry) => entry.text.replaceAll("&&", "&");
  const menu = {
    entries: read.entries.map((entry) => (entry.separator === true ? null : shown(entry))),
    usable: read.entries.filter((entry) => entry.enabled === true).map(shown),
  };
  if (choose !== null && read.chosen !== choose) {
    throw new Error(`${side}: "${choose}" cannot be chosen on the tray menu ${JSON.stringify(menu)}`);
  }
  return menu;
}

/**
 * Reads a side's tray menu until it is what `wanted` says, which may be worked out anew for
 * every reading. The menu follows the Pod within the second its numbers take to arrive.
 */
async function trayShows(side, wanted, patience = 20_000) {
  const stop = Date.now() + patience;
  const same = (one, other) => JSON.stringify(one) === JSON.stringify(other);
  let menu;
  let want;
  do {
    want = typeof wanted === "function" ? await wanted() : wanted;
    menu = tray(side);
    if (same(menu.entries, want.entries) && same(menu.usable, want.usable)) return menu;
    await sleep(250);
  } while (Date.now() < stop);
  throw new Error(
    `${side}: the tray menu reads ${JSON.stringify(menu)}, expected ${JSON.stringify(want)}`,
  );
}

/**
 * How a window stands as Windows holds it (scripts/probes/window-state.ps1): its rectangle and
 * the part the page draws in, in pixels of its display, the display's scale, and whether it is
 * kept above other windows and has an edge that can be pulled.
 */
function frame(side) {
  const child = children.find((one) => one.side === side)?.child;
  if (child?.pid === undefined) throw new Error(`${side} has no process`);
  const script = path.join(root, "scripts", "probes", "window-state.ps1");
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script];
  args.push("-ProcessId", String(child.pid));
  const done = spawnSync("powershell.exe", args, { encoding: "utf8" });
  let read;
  try {
    read = JSON.parse(done.stdout);
  } catch {
    const said = `${done.stdout ?? ""} ${done.stderr ?? ""}`.trim();
    throw new Error(`${side}: the window could not be read (${said})`);
  }
  if (!read.found) throw new Error(`${side}: the program has no window`);
  return read;
}

/**
 * Ends both windows and puts the players' volumes back. Calling it twice does no harm. The
 * browser under a window ends by itself when its window does. One that has stopped answering
 * may not, and would then hold the profile folder against the next run, so after such a
 * failure everything the windows started is ended with them.
 */
function release() {
  for (const window of Object.values(windows)) window.close();
  for (const { child } of children) {
    if (record.silent !== undefined && child.pid !== undefined && child.exitCode === null) {
      spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    }
    child.kill();
  }
  for (const [name, was] of Object.entries(before)) {
    delete before[name];
    try {
      // A window that was ended in the middle of a track leaves its player playing, and one
      // that was ended while it loaded a track leaves it muted, because Orca mutes a player
      // for the length of a load. Nothing may still play when the volume comes back up.
      pause(name);
      mixer(name, { level: was.level, muted: was.muted });
    } catch (error) {
      process.stdout.write(`${name}: ${String(error?.message ?? error)}\n`);
    }
  }
}

async function step(name, work) {
  const from = Date.now();
  process.stdout.write(`${name} ... `);
  const extra = (await work()) ?? {};
  const ms = Date.now() - from;
  record.steps.push({ step: name, ms, ...extra });
  process.stdout.write(`ok (${ms} ms)\n`);
}

/** Polls until `probe` gives something other than null or false. */
async function until(what, probe, patience = 15_000) {
  const stop = Date.now() + patience;
  let last;
  while (Date.now() < stop) {
    last = await probe();
    if (last !== null && last !== false && last !== undefined) return last;
    await sleep(150);
  }
  throw new Error(`never happened: ${what}`);
}

/**
 * Waits until both sides show a Pod for which `holds` is true, and gives both views back.
 * `agree`, when given, is asked about the two views together.
 */
async function both(what, holds, patience, agree = () => true) {
  return until(
    what,
    async () => {
      const [host, guest] = await Promise.all([windows.host.view(), windows.guest.view()]);
      if (host === null || guest === null) return null;
      return holds(host) && holds(guest) && agree(host, guest) ? { host, guest } : null;
    },
    patience,
  );
}

/** The policy reports the page server has written down so far, one parsed report each. */
async function reports() {
  let text = "";
  try {
    text = await readFile(set.policy, "utf8");
  } catch {
    // No file yet is the same as no report yet.
  }
  return text
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => {
      try {
        return JSON.parse(line)["csp-report"] ?? {};
      } catch {
        return {};
      }
    });
}

/**
 * The step a run gets with --policy-reports. The pages came with the release program's content
 * security policy, and the page server wrote down every block the WebView reported. `before` is
 * how many reports the file held when the run began.
 *
 * An empty file only means something when a block is known to reach it. So the host's window is
 * made to break the policy twice on purpose afterwards, with a style attribute and with a
 * picture from another site, and both have to show up. The picture's address cannot be
 * resolved, so nothing is asked of any server even where no policy is in force.
 */
async function policy(before) {
  // A report is sent a moment after its block.
  await sleep(500);
  const during = (await reports()).slice(before);
  if (during.length > 0) {
    const what = during.map((report) => report["effective-directive"] ?? "unreadable").join(", ");
    throw new Error(`the policy blocked ${during.length} during the Pod (${what}): ${set.policy}`);
  }
  await windows.host.run(() => {
    document.body.insertAdjacentHTML("beforeend", '<i hidden style="color: red"></i>');
    new Image().src = "https://policy-control.invalid/cover.png";
  });
  const control = await until(
    "the two blocks made on purpose are in the report file",
    async () => {
      const now = (await reports()).slice(before);
      return now.length >= 2 ? now : null;
    },
    10_000,
  );
  return {
    blocked_during_pod: 0,
    blocked_on_purpose: control.map((report) => report["effective-directive"] ?? "unreadable"),
  };
}

async function shots(name) {
  pictures += 1;
  const number = String(pictures).padStart(2, "0");
  for (const side of ["host", "guest"]) {
    // A window that has stopped answering has no picture to give either.
    if (windows[side] === undefined || record.silent?.side === side) continue;
    await windows[side].picture(path.join(set.out, `${number}-${name}-${side}.png`));
  }
}

const titles = (items) => items.map((item) => item.track.title);
const playing = (view) =>
  view.playback.timeline.state === "playing" && view.player.state === "playing";
const paused = (view) => view.playback.timeline.state === "paused" && view.player.state === "paused";
/** Held at the end of an excerpt while the Pod plays on: all such a player can do there. */
const parked = (view) =>
  view.playback.timeline.state === "playing" && view.player.preview && view.player.parked;

function median(values) {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/** Reads both sides' instruments once a half second for a while. */
async function listen(seconds) {
  const errors = { host: [], guest: [] };
  let last = null;
  const stop = Date.now() + seconds * 1000;
  while (Date.now() < stop) {
    const [host, guest] = await Promise.all([
      windows.host.telemetry(),
      windows.guest.telemetry(),
    ]);
    if (host?.mine.error_ms != null) errors.host.push(host.mine.error_ms);
    if (guest?.mine.error_ms != null) errors.guest.push(guest.mine.error_ms);
    last = { host, guest };
    await sleep(500);
  }
  const summary = (values) => ({
    samples: values.length,
    min_ms: values.length === 0 ? null : Math.min(...values),
    median_ms: median(values),
    max_ms: values.length === 0 ? null : Math.max(...values),
  });
  return {
    seconds,
    host_player_minus_timeline: summary(errors.host),
    guest_player_minus_timeline: summary(errors.guest),
    path: last?.guest?.path ?? null,
    guest_clock:
      last?.guest?.clock == null
        ? null
        : {
            offset_us: last.guest.clock.offset_us,
            uncertainty_us: last.guest.clock.uncertainty_us,
            rtt_us: last.guest.clock.rtt_us,
            stale: last.guest.clock.stale,
          },
    host_lock: last?.host?.mine.lock ?? null,
    guest_lock: last?.guest?.mine.lock ?? null,
    host_corrections: last?.host?.mine.corrections ?? null,
    guest_corrections: last?.guest?.mine.corrections ?? null,
    threshold_ms: last?.guest?.tuning.threshold_ms ?? null,
  };
}

/**
 * Waits until both sides say again that their player is held on the Pod's position, and says
 * how long that took. A seek puts both controllers back to settling first, which the first
 * second is left for.
 */
async function settle(patience = 20_000) {
  const from = Date.now();
  await sleep(1000);
  let locks = { host: null, guest: null };
  while (Date.now() - from < patience) {
    const [host, guest] = await Promise.all([
      windows.host.telemetry(),
      windows.guest.telemetry(),
    ]);
    locks = { host: host?.mine.lock ?? null, guest: guest?.mine.lock ?? null };
    if (locks.host === "locked" && locks.guest === "locked") {
      return { locked: true, after_ms: Date.now() - from };
    }
    await sleep(250);
  }
  return { locked: false, after_ms: Date.now() - from, locks };
}

/**
 * One side clicks on the timeline, both timelines go there, and both players are measured once
 * they are held again.
 */
async function seek(side, share) {
  await windows[side].clickAlong({ kind: "slider", name: words.position }, share);
  const { host, guest } = await both(
    `both timelines are near where the ${side} clicked`,
    (view) => {
      const at = view.position_ms / view.playback.duration_ms;
      return playing(view) && at > share - 0.05 && at < share + 0.1;
    },
    20_000,
    // After a short seek back, the place from before the click lies inside that range too, and
    // the side that has not heard of the seek yet still shows it. Both have to show one place.
    (host, guest) => Math.abs(host.position_ms - guest.position_ms) < 1000,
  );
  const settled = await settle();
  const heard = { settled, ...(await listen(4)) };
  const worst = Math.max(
    Math.abs(heard.host_player_minus_timeline.median_ms ?? Infinity),
    Math.abs(heard.guest_player_minus_timeline.median_ms ?? Infinity),
  );
  if (!settled.locked) {
    throw new Error(`the players were not held again: ${JSON.stringify(settled.locks)}`);
  }
  if (!(worst <= heard.threshold_ms)) {
    throw new Error(`a player is ${worst} ms from the Pod after the seek`);
  }
  return {
    heard,
    result: {
      host_position_ms: host.position_ms,
      guest_position_ms: guest.position_ms,
      held_again_after_ms: settled.after_ms,
      host_median_ms: heard.host_player_minus_timeline.median_ms,
      guest_median_ms: heard.guest_player_minus_timeline.median_ms,
    },
  };
}

/** Opens the search, adds each track by its title, and closes the search again. */
async function add(window, wanted, how = words.add) {
  await window.click({ kind: "button", name: words.addTracks });
  for (const title of wanted) {
    await window.fill({ kind: "field", name: words.searchField }, queries.get(title) ?? title);
    await window.click({ kind: "button", name: how, within: { kind: "row", name: title } });
    await window.reads(words.added);
  }
  await window.click({ kind: "button", name: words.close });
}

/** A side whose service does not have the track gets it by a pasted link. */
async function attach(window, title, link) {
  const row = { kind: "row", name: title };
  await window.click({ kind: "button", name: words.pasteLink, within: row });
  const field = { kind: "field", name: words.linkField(service(window.side)) };
  await window.fill(field, link);
  await window.enter();
}

/** What to type into the search for a title, where the title alone would find too much. */
const queries = new Map();

async function scenario() {
  const wanted = (set.tracks ?? "A distant horizon|Blue hour|Weightless|Night drive").split("|");
  if (wanted.length !== 4) throw new Error("--tracks names four titles");
  const [first, second, third, fourth] = wanted;
  (set.queries ?? "").split("|").forEach((query, index) => {
    if (query !== "" && wanted[index] !== undefined) queries.set(wanted[index], query);
  });
  const links = set.links === null ? [] : set.links.split("|");
  // In a live run one side has no catalog of its own and is given its tracks by link.
  const linked = live && links.length > 0 ? (set.host === "tidal" ? "guest" : "host") : null;

  const entry = (view, title) =>
    [view.queue.current, ...view.queue.upcoming].find(
      (item) => item !== null && item.track.title === title,
    );

  /** After tracks are added, the side without a catalog pastes its links for them. */
  const supply = async (added) => {
    if (linked === null) return;
    const window = windows[linked];
    for (const title of added) {
      const link = links[wanted.indexOf(title)];
      if (link === undefined || link === "") continue;
      const known = await until(`${linked} has looked for ${title}`, async () => {
        const item = entry(await window.view(), title);
        return item !== undefined && item.mine.lookup !== "looking" ? item : null;
      });
      if (known.mine.lookup !== "unavailable") continue;
      await attach(window, title, link);
      await until(`${linked} has a link for ${title}`, async () => {
        const item = entry(await window.view(), title);
        return item !== undefined && item.mine.lookup === "ready";
      });
    }
  };

  await step("both windows open on the start screen", async () => {
    for (const side of ["host", "guest"]) {
      const window = windows[side];
      // A profile left by an earlier run must not answer the name step for this one.
      const player = live ? (side === "host" ? set.host : set.guest) : null;
      await window.run((chosen) => {
        localStorage.clear();
        // The intro is not what this run is about: it counts as seen (lib/profile.ts,
        // INTRO_SEEN and INTRO_VERSION).
        localStorage.setItem("orca.intro-seen", "2.0.0");
        if (chosen !== null) localStorage.setItem("orca.player", chosen);
      }, player);
      await window.send("Page.reload");
      await window.reach({ kind: "button", name: home.create }, 20_000);
    }
    await shots("start");
  });

  let code = "";
  await step("host creates a Pod", async () => {
    const host = windows.host;
    await host.click({ kind: "button", name: home.create });
    await host.fill({ kind: "field", name: words.nameTitle }, set.hostName);
    await host.click({ kind: "button", name: words.nameContinue });
    const view = await until(
      "the host has an invitation",
      async () => {
        const now = await host.view();
        return now !== null && now.stage === "open" && now.invitation?.code ? now : null;
      },
      30_000,
    );
    code = view.invitation.code;
    if (!/^[A-Z0-9]{6}$/.test(code)) throw new Error("the Pod code is not six symbols");
    await host.reads(words.waitingForFriend);
    await shots("hosting");
    return { role: view.role, player: view.player.provider, has_link: view.invitation.link !== null };
  });

  await step("copy code answers on the page", async () => {
    const host = windows.host;
    await host.send("Page.bringToFront");
    await host.click({ kind: "button", name: words.copyCode });
    const said = await until("the page answers the copy", async () => {
      if (await host.run(readsInPage, words.copied)) return "copied";
      if (await host.run(readsInPage, "Not copied")) return "not copied";
      return null;
    });
    return { said };
  });

  await step("guest asks to join with the code", async () => {
    const guest = windows.guest;
    await guest.click({ kind: "button", name: home.join });
    await guest.fill({ kind: "field", name: words.nameTitle }, set.guestName);
    await guest.click({ kind: "button", name: words.nameContinue });
    await guest.fill({ kind: "field", name: words.joinField }, code.toLowerCase());
    await guest.click({ kind: "button", name: words.join });
    const asked = await until(
      "the host is asked",
      async () => {
        const [host, mine] = await Promise.all([windows.host.view(), guest.view()]);
        if (host?.asking == null || mine === null || mine.match_number === null) return null;
        return { host, mine };
      },
      45_000,
    );
    if (asked.host.asking.match_number !== asked.mine.match_number) {
      throw new Error("the two sides show different numbers");
    }
    if (asked.host.asking.name !== set.guestName) throw new Error("the host sees another name");
    await windows.host.reads(words.wantsToJoin(set.guestName));
    await guest.reads(words.waitingForHost);
    await shots("asking");
    return { same_number: true };
  });

  await step("host lets the guest in", async () => {
    await windows.host.click({ kind: "button", name: words.admit });
    const { host, guest } = await both(
      "both sides have two people",
      (view) => view.stage === "open" && view.host !== null && view.guest !== null,
      30_000,
    );
    if (guest.role !== "guest" || host.role !== "host") throw new Error("the roles are wrong");
    await windows.guest.reads(words.queueEmpty);
    await shots("together");
    return { host_player: host.player.provider, guest_player: guest.player.provider };
  });

  await step("host adds two tracks and the first one plays on both sides", async () => {
    await add(windows.host, [first, second]);
    await supply([first, second]);
    const { host, guest } = await both(
      "both players play the first track",
      (view) => playing(view) && view.queue.current?.track.title === first,
      live ? 60_000 : 20_000,
    );
    if (titles(guest.queue.upcoming).join("|") !== second) {
      throw new Error("the guest's queue differs");
    }
    await windows.guest.reads(first);
    await shots("playing");
    return {
      title: host.queue.current.track.title,
      host_showing: host.player.showing?.title ?? null,
      guest_showing: guest.player.showing?.title ?? null,
    };
  });

  await step(`both players stay on the Pod's position for ${set.listen} s`, async () => {
    // The first seconds belong to the start itself: the players are still being lined up.
    await sleep(live ? 6000 : 2000);
    const heard = await listen(set.listen);
    record.measured.following = heard;
    const worst = Math.max(
      Math.abs(heard.host_player_minus_timeline.median_ms ?? Infinity),
      Math.abs(heard.guest_player_minus_timeline.median_ms ?? Infinity),
    );
    if (!(worst <= heard.threshold_ms)) {
      throw new Error(`a player is ${worst} ms from the Pod, more than the threshold`);
    }
    // Both windows run on this machine, so the two wall clocks are one clock: the guest's
    // estimate of their difference has to come out at zero, within its own uncertainty and
    // the millisecond the two start readings are rounded to.
    const clock = heard.guest_clock;
    if (clock === null) throw new Error("the guest has no estimate of the host's clock");
    const apart = Math.abs(clock.offset_us) / 1000;
    if (apart > clock.uncertainty_us / 1000 + 2) {
      throw new Error(`the guest reads the host's clock ${apart} ms from its own on one machine`);
    }
    await shots("following");
    return {
      worst_median_ms: worst,
      path: heard.path?.kind ?? null,
      clock_offset_ms: clock.offset_us / 1000,
    };
  });

  await step("guest pauses and both players stop", async () => {
    await windows.guest.click({ kind: "button", name: words.pause });
    const { host, guest } = await both("both players are paused", paused, 20_000);
    await shots("paused");
    return {
      host_position_ms: host.playback.timeline.position_ms,
      guest_position_ms: guest.playback.timeline.position_ms,
    };
  });

  await step("guest plays and both players go on", async () => {
    await windows.guest.click({ kind: "button", name: words.play });
    await both("both players play again", playing, 20_000);
  });

  /** A side's tray menu in a Pod with both people in it, for the three lines that change. */
  const trayInside = (side, status, toggle) => {
    const hosting = side === "host";
    const leave = hosting ? words.endPod : words.leavePod;
    return {
      entries: [
        trayWords.open,
        null,
        hosting ? words.host : trayWords.guest,
        status,
        null,
        toggle,
        words.resync,
        leave,
        null,
        trayWords.quit,
      ],
      usable: [trayWords.open, toggle, words.resync, leave, trayWords.quit],
    };
  };

  await step("both tray icons say what their window measured", async () => {
    await settle();
    const read = {};
    for (const side of ["host", "guest"]) {
      // "In sync" is the tray's word for a follower that holds the Pod's position, as it is
      // the page's. The expectation is taken from the window's own numbers at each reading.
      const menu = await trayShows(side, async () => {
        const lock = (await windows[side].telemetry())?.mine.lock ?? null;
        const held = lock === "locked" || lock === "cooldown";
        return trayInside(side, held ? words.inSync : words.syncing, words.pause);
      });
      read[side] = menu.entries[3];
    }
    return read;
  });

  await step("host's window goes to the tray, and Pause on its icon stops both players", async () => {
    const host = windows.host;
    const seen = () => host.run(() => document.visibilityState);
    // What the title bar's close button asks for. In a Pod the window goes to the tray, and
    // the first time the page says so and waits for an answer.
    await host.run(() => window.__TAURI_INTERNALS__.invoke("plugin:window|close", { label: "main" }));
    await host.click({ kind: "button", name: words.closeConfirm });
    await until("the host's page is out of sight", async () => (await seen()) === "hidden");
    tray("host", words.pause);
    await both("both players are paused", paused, 20_000);
    // Nothing plays, so there is nothing to hold: the line says that the two are connected.
    await trayShows("host", trayInside("host", playerWords.presence.connected, words.play));
    await trayShows("guest", trayInside("guest", playerWords.presence.connected, words.play));
    tray("host", trayWords.open);
    await until("the host's window is back", async () => (await seen()) === "visible");
  });

  await step("guest plays on the tray icon and both players go on", async () => {
    tray("guest", words.play);
    await both("both players play again", playing, 20_000);
  });

  await step("guest resyncs on the tray icon and both players are held again", async () => {
    tray("guest", words.resync);
    const settled = await settle();
    if (!settled.locked) {
      throw new Error(`the players were not held again: ${JSON.stringify(settled.locks)}`);
    }
    return { held_again_after_ms: settled.after_ms };
  });

  await step("host chooses End Pod on the tray icon, is asked first and says no", async () => {
    const host = windows.host;
    const question = words.trayHost(set.guestName);
    tray("host", words.endPod);
    await host.reads(question);
    await shots("asked");
    await host.click({ kind: "button", name: words.cancel });
    await until("the question is gone", async () => !(await host.run(readsInPage, question)));
    await both("the Pod goes on", (view) => view.stage === "open" && playing(view), 10_000);
  });

  await step("host's window becomes the compact player, steers both players and comes back", async () => {
    const host = windows.host;
    const full = frame("host");
    // What the page draws in, in the units the design is in (96 to the inch).
    const drawn = (now) => ({
      width: Math.round((now.client_width * 96) / now.dpi),
      height: Math.round((now.client_height * 96) / now.dpi),
    });
    await host.click({ kind: "button", name: words.compactPlayer });
    const small = await until("the host's window is the compact player", () => {
      const now = frame("host");
      const size = drawn(now);
      return size.width === 360 && size.height === 160 ? now : null;
    });
    if (small.sizable || small.topmost || small.maximized) {
      throw new Error(`the compact player stands wrong: ${JSON.stringify(small)}`);
    }
    await host.reach({ kind: "button", name: words.fullWindow });
    await shots("compact");
    await host.click({ kind: "button", name: words.pause });
    await both("both players are paused", paused, 20_000);
    await host.click({ kind: "button", name: words.play });
    await both("both players play again", playing, 20_000);
    await host.click({ kind: "button", name: words.alwaysOnTop });
    await until("the compact player is kept above other windows", () => frame("host").topmost);
    await host.click({ kind: "button", name: words.alwaysOnTop });
    await until("the compact player is no longer kept above", () => !frame("host").topmost);
    await host.click({ kind: "button", name: words.fullWindow });
    const same = (now) => ["x", "y", "width", "height"].every((key) => now[key] === full[key]);
    const back = await until("the host's window is back where it was, at its size", () => {
      const now = frame("host");
      return same(now) && now.sizable && !now.topmost ? now : null;
    });
    await host.reach({ kind: "button", name: words.compactPlayer });
    await both("the Pod goes on", (view) => view.stage === "open" && playing(view), 10_000);
    return { compact: drawn(small), scale: small.dpi / 96, full: drawn(back) };
  });

  await step("guest adds a track to play next and the host sees who added it", async () => {
    await add(windows.guest, [third], words.playNext);
    await supply([third]);
    const { host } = await both(
      "the new track is next on both sides",
      (view) => view.queue.upcoming[0]?.track.title === third,
      20_000,
    );
    if (host.queue.upcoming[0].added_by !== 1) throw new Error("the track is not the guest's");
    await windows.host.reads(third);
    return { upcoming: titles(host.queue.upcoming) };
  });

  await step("host skips and both players change to the next track", async () => {
    await windows.host.click({ kind: "button", name: words.next });
    const { host, guest } = await both(
      "both players play the next track",
      (view) => playing(view) && view.queue.current?.track.title === third,
      live ? 60_000 : 20_000,
    );
    await shots("skipped");
    return {
      host_showing: host.player.showing?.title ?? null,
      guest_showing: guest.player.showing?.title ?? null,
    };
  });

  await step("host seeks and both players follow", async () => {
    const { heard, result } = await seek("host", set.seek);
    record.measured.after_seek = heard;
    return result;
  });

  await step("guest seeks and both players follow", async () => {
    // Back toward the start, so that an account that plays excerpts stays inside its excerpt.
    const { heard, result } = await seek("guest", Math.max(0.03, set.seek / 2));
    record.measured.after_guest_seek = heard;
    return result;
  });

  await step("host adds a third track and the guest drags it to the top", async () => {
    await add(windows.host, [fourth]);
    await supply([fourth]);
    await both(
      "both queues hold two upcoming tracks",
      (view) => titles(view.queue.upcoming).join("|") === [second, fourth].join("|"),
      20_000,
    );
    const grip = {
      kind: "button",
      name: words.reorderHint,
      within: { kind: "row", name: fourth },
    };
    await windows.guest.drag(grip, { kind: "row", name: second });
    const { host } = await both(
      "both queues have the new order",
      (view) => titles(view.queue.upcoming).join("|") === [fourth, second].join("|"),
      20_000,
    );
    await shots("reordered");
    return { upcoming: titles(host.queue.upcoming) };
  });

  await step("host moves a track to the top with its button", async () => {
    await windows.host.click({
      kind: "button",
      name: words.moveToTop,
      within: { kind: "row", name: second },
    });
    const { guest } = await both(
      "both queues have the order back",
      (view) => titles(view.queue.upcoming).join("|") === [second, fourth].join("|"),
      20_000,
    );
    return { upcoming: titles(guest.queue.upcoming) };
  });

  await step("guest removes a track and it leaves both queues", async () => {
    await windows.guest.click({
      kind: "button",
      name: words.remove,
      within: { kind: "row", name: fourth },
    });
    const { host } = await both(
      "both queues are one track long",
      (view) => titles(view.queue.upcoming).join("|") === second,
      20_000,
    );
    return { upcoming: titles(host.queue.upcoming) };
  });

  await step("host locks the queue and the guest's add control says why", async () => {
    const host = windows.host;
    await host.click({ kind: "button", name: words.guestMenu(set.guestName) });
    await host.click({ kind: "button", name: words.mayQueue });
    await both("both sides know the queue is locked", (view) => !view.permissions.queue, 20_000);
    const control = await until("the guest's add control is off", async () => {
      const at = await windows.guest.find({ kind: "button", name: words.addTracks });
      return at !== null && at.off ? at : null;
    });
    await shots("locked");
    await host.click({ kind: "button", name: words.mayQueue });
    await both("both sides know the queue is open", (view) => view.permissions.queue, 20_000);
    return { disabled: control.off };
  });

  await step("guest leaves and the host keeps the Pod", async () => {
    await windows.guest.click({ kind: "button", name: words.leavePod });
    // Tracks played: the one who leaves is shown the Pod's card first, and Home after it.
    await windows.guest.reads(words.over.left);
    await windows.guest.reads(words.recap.title);
    await shots("left-card");
    await windows.guest.click({ kind: "button", name: words.home });
    await windows.guest.reach({ kind: "button", name: home.create }, 20_000);
    const view = await until(
      "the host is alone again",
      async () => {
        const now = await windows.host.view();
        return now !== null && now.guest === null && now.stage === "open" ? now : null;
      },
      20_000,
    );
    await shots("left");
    return { host_timeline: view.playback.timeline.state };
  });

  await step("guest comes back with the link and is let in without a question", async () => {
    const host = windows.host;
    await host.run(() => window.__TAURI_INTERNALS__.invoke("pod_command", {
      command: { do: "confirm_everyone", on: false },
    }));
    await until("host turned off approval", async () => (await host.view())?.confirm_everyone === false);
    let address = (await host.view()).invitation?.link ?? "";
    if (address === "") {
      await host.click({ kind: "button", name: words.invite });
      await host.click({ kind: "button", name: words.newLink });
      address = await until("the host has a link", async () => {
        const now = await host.view();
        return now?.invitation?.link || null;
      });
    }
    const guest = windows.guest;
    await guest.click({ kind: "button", name: home.join });
    await guest.fill({ kind: "field", name: words.joinField }, address);
    await guest.click({ kind: "button", name: words.join });
    const views = await both(
      "the guest is back and its player follows",
      (view) =>
        view.stage === "open" &&
        view.guest !== null &&
        view.queue.current?.track.title === third &&
        (playing(view) || parked(view)),
      live ? 60_000 : 30_000,
    );
    if (views.host.asking !== null) throw new Error("the host was asked although the link was used");
    await shots("back");
    return { scheme: address.split(":")[0], guest_parked: parked(views.guest) };
  });

  await step("host ends the Pod and the guest is told", async () => {
    const host = windows.host;
    await host.click({ kind: "button", name: words.endPod });
    // With a guest in the Pod the host is asked once more.
    await host.reads(words.endQuestion(set.guestName));
    await host.click({ kind: "button", name: words.endPod });
    const view = await until(
      "the guest's Pod is over",
      async () => {
        const now = await windows.guest.view();
        return now !== null && now.stage === "over" ? now : null;
      },
      20_000,
    );
    // The host who ended it sees the card as the guest does, each on its own screen.
    await host.reads(words.over.endedByYou);
    await host.reads(words.recap.title);
    await windows.guest.reads(words.recap.title);
    await shots("over");
    await host.click({ kind: "button", name: words.home });
    await host.reach({ kind: "button", name: home.create }, 20_000);
    await windows.guest.click({ kind: "button", name: words.home });
    await windows.guest.reach({ kind: "button", name: home.create }, 20_000);
    return { over: view.over };
  });

  await step("a host who is alone ends a Pod on the tray icon and is not asked", async () => {
    const host = windows.host;
    await trayShows("host", trayOutside);
    await trayShows("guest", trayOutside);
    await host.click({ kind: "button", name: home.create });
    await until(
      "the host has a new Pod",
      async () => {
        const now = await host.view();
        return now !== null && now.stage === "open" && now.guest === null;
      },
      30_000,
    );
    await trayShows("host", {
      entries: [
        trayWords.open,
        null,
        words.host,
        words.waitingForFriend,
        null,
        words.nothingPlaying,
        words.resync,
        words.endPod,
        null,
        trayWords.quit,
      ],
      usable: [trayWords.open, words.resync, words.endPod, trayWords.quit],
    });
    tray("host", words.endPod);
    await host.reach({ kind: "button", name: home.create }, 20_000);
    await trayShows("host", trayOutside);
  });
}

async function main() {
  if (!existsSync(exe)) throw new Error(`${exe} is missing: cargo build -p orca-desktop`);
  try {
    await fetch(PAGE);
  } catch {
    throw new Error(`nothing answers at ${PAGE}: start the page server first`);
  }
  await mkdir(set.out, { recursive: true });
  const reported = set.policy === null ? 0 : (await reports()).length;
  // A run that is broken off must not leave windows behind or the players turned down.
  process.once("SIGINT", () => {
    release();
    process.exit(record.status === "passed" ? 0 : 1);
  });
  // The repository's rule for a test that makes a player play: both muted first, and at 1 percent.
  if (live) {
    for (const name of PROCESSES) before[name] = mixer(name);
    // The mute is what keeps the run quiet: TIDAL 2.48 writes its own level into the mixer
    // whenever it loads a track, so 1 percent does not hold there. A mute does, and Orca's own
    // mute during a load puts back the mute it found.
    for (const name of PROCESSES) mixer(name, { level: 0.01, muted: true });
  }
  try {
    launch("host", set.ports, "10,10");
    launch("guest", set.ports + 1, "810,330");
    windows.host = await Window.open("host", set.ports);
    windows.guest = await Window.open("guest", set.ports + 1);
    await scenario();
    if (set.policy !== null) {
      await step("the pages' policy blocked nothing, and a block made on purpose is reported", () =>
        policy(reported),
      );
    }
    record.status = "passed";
    // A player that is still loading its last track gets the time to finish, so that the end
    // of the windows does not catch it muted or on another track.
    if (live) await sleep(5000);
    if (set.linger > 0) await sleep(set.linger * 1000);
  } catch (error) {
    record.status = "failed";
    record.error = String(error?.message ?? error);
    process.stdout.write(`FAILED\n${record.error}\n`);
    if (error?.silent !== undefined) {
      record.silent = { side: error.silent, processes: threadsOf(error.silent) };
      process.stdout.write(`${record.silent.processes.join("\n")}\n`);
    }
    try {
      await shots("failed");
    } catch {
      // A window that is gone has no picture to give.
    }
  } finally {
    record.finished = new Date().toISOString();
    record.seconds = Math.round((Date.now() - started.getTime()) / 1000);
    for (const { side, said } of children) {
      const text = said().trim();
      if (text !== "") await writeFile(path.join(set.out, `${side}-stderr.txt`), `${text}\n`);
    }
    await writeFile(path.join(set.out, "result.json"), `${JSON.stringify(record, null, 2)}\n`);
    process.stdout.write(`${record.status}: ${path.join(set.out, "result.json")}\n`);
    if (set.hold) {
      process.stdout.write("holding both windows open; press Ctrl+C to end\n");
      // Only the interrupt ends the wait, and its handler releases everything.
      await new Promise(() => {});
    }
    release();
  }
  process.exitCode = record.status === "passed" ? 0 : 1;
}

await main();

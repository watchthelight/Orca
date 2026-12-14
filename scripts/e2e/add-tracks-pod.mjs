// <wtl> project: orca | file: scripts/e2e/add-tracks-pod.mjs | author: watchthelight </wtl>
// The Add tracks panel in a real Pod between two copies of Orca on one computer: the host on
// Spotify, the guest on TIDAL, each reaching their own library. The host searches and adds a
// track and opens a playlist of their own. The guest opens a playlist of their own and adds all
// of it, then opens an artist from search and adds one track. Each add has to show in both
// queues and be found for the other side's player. The host then pauses and ends the Pod.
//
// The windows are the debug build (target/debug/orca.exe), joined by the real link. Each gets
// its own WebView2 profile and a debugging port on the loopback address. The script presses
// buttons and fills fields in the pages through that port; it never talks to a music player.
//
// Adding tracks makes both players play. Before a run, as the repository's rules say: each
// player's own volume to 0 (`live volume <provider> 0`), both muted with
// scripts/probes/app-audio.ps1 -Mute on -AllDevices, and their track, position and volume noted.
// Put them back afterwards.
//
// The guest's copy uses the TIDAL sign-in kept in the Windows Credential Manager, so no other
// copy of Orca may run during the test. The host's runs with sign-ins off: Spotify goes through
// its app (docs/decisions/0015-spotify-through-its-own-app.md).
//
// Before a run, from the repository root:
//   cargo build -p orca-desktop
//   pnpm -C apps/desktop exec vite --port 1420 --strictPort     (leave it running)
// Then, with ORCA_TIDAL_CLIENT_ID and ORCA_TIDAL_CLIENT_SECRET in the environment:
//   node scripts/e2e/add-tracks-pod.mjs --host-playlist <name> --guest-playlist <name>
// Pictures and result.json go to target/e2e/add-tracks. The exit code is 0 when every step held.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { home } from "../../apps/desktop/src/strings/home.ts";
import { library as lib } from "../../apps/desktop/src/strings/library.ts";
import { pod as words } from "../../apps/desktop/src/strings/pod.ts";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const exe = path.join(root, "target", "debug", "orca.exe");
const out = path.join(root, "target", "e2e", "add-tracks");
/** A fresh profile opens on the intro. It is marked as seen, the way Orca marks it. */
const introVersion = /INTRO_VERSION = "([^"]+)"/.exec(
  await readFile(path.join(root, "apps", "desktop", "src", "lib", "profile.ts"), "utf8"),
)[1];

function options(argv) {
  const set = { hostPlaylist: null, guestPlaylist: null, port: 9361, pauseEarly: false };
  for (let at = 0; at < argv.length; at += 1) {
    const value = () => argv[++at];
    if (argv[at] === "--host-playlist") set.hostPlaylist = value();
    else if (argv[at] === "--guest-playlist") set.guestPlaylist = value();
    else if (argv[at] === "--port") set.port = Number(value());
    // Pause as soon as the Pod starts, while the players may still be loading the track.
    else if (argv[at] === "--pause-early") set.pauseEarly = true;
    else throw new Error(`unknown option ${argv[at]}`);
  }
  if (set.hostPlaylist === null || set.guestPlaylist === null) {
    throw new Error("name a playlist for each side: --host-playlist and --guest-playlist");
  }
  return set;
}

/** One window's page, through its debugging port. */
class Page {
  #socket;
  #next = 1;
  #waiting = new Map();

  constructor(side, socket) {
    this.side = side;
    this.#socket = socket;
    socket.onmessage = (message) => {
      const answer = JSON.parse(message.data);
      const waiting = this.#waiting.get(answer.id);
      if (waiting === undefined) return;
      this.#waiting.delete(answer.id);
      waiting(answer);
    };
  }

  static async open(side, port) {
    const stop = Date.now() + 40_000;
    while (Date.now() < stop) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
        // The splash window answers on the same port; the main window is the one wanted.
        const target = targets.find(
          (t) =>
            t.type === "page" && t.url.startsWith("http://localhost:1420") && !t.url.includes("splash"),
        );
        if (target !== undefined) {
          const socket = new WebSocket(target.webSocketDebuggerUrl);
          await new Promise((resolve, reject) => {
            socket.onopen = resolve;
            socket.onerror = reject;
          });
          const page = new Page(side, socket);
          await page.send("Page.enable");
          await page.send("Runtime.enable");
          return page;
        }
      } catch {
        // Not up yet.
      }
      await sleep(250);
    }
    throw new Error(`${side}: no page on port ${port}`);
  }

  send(method, params = {}) {
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      const late = setTimeout(() => reject(new Error(`${this.side}: ${method} unanswered`)), 30_000);
      this.#waiting.set(id, (answer) => {
        clearTimeout(late);
        if (answer.error) reject(new Error(`${this.side}: ${method}: ${answer.error.message}`));
        else resolve(answer.result);
      });
      this.#socket.send(JSON.stringify({ id, method, params }));
    });
  }

  /** Runs a function in the page and gives back its value. */
  async run(inPage, ...args) {
    const answer = await this.send("Runtime.evaluate", {
      expression: `(${inPage.toString()})(...${JSON.stringify(args)})`,
      awaitPromise: true,
      returnByValue: true,
    });
    if (answer.exceptionDetails !== undefined) {
      const thrown = answer.exceptionDetails.exception;
      throw new Error(`${this.side}: the page threw: ${thrown?.description ?? thrown?.value}`);
    }
    return answer.result.value;
  }

  view() {
    return this.run(() => window.__TAURI_INTERNALS__.invoke("pod_view"));
  }

  /** Presses the first shown button with this name (its words, label or tip), within a part. */
  async press(name, within = "body", patience = 15_000) {
    await until(`${this.side} can press "${name}"`, () => this.run(pressInPage, name, within), patience);
  }

  /** Puts text into the field with this label or placeholder. */
  async fill(name, text) {
    // A field that is drawn again just after it was filled loses the text, so the text is
    // looked at once more a moment later and put in again where it went.
    await until(`${this.side} has "${text}" in the field "${name}"`, async () => {
      if (!(await this.run(fillInPage, name, text))) return false;
      await sleep(300);
      return this.run(
        (label, wanted) =>
          Array.from(document.querySelectorAll("input")).some(
            (input) => input.value === wanted && input.getBoundingClientRect().width > 0,
          ),
        name,
        text,
      );
    });
  }

  async picture(name) {
    const shot = await this.send("Page.captureScreenshot", { format: "png" });
    await writeFile(path.join(out, `${this.side}-${name}.png`), Buffer.from(shot.data, "base64"));
  }

  close() {
    this.#socket.close();
  }
}

/** Runs in the page. */
function pressInPage(name, within) {
  const clean = (text) => (text ?? "").split(/\s+/).join(" ").trim();
  const scope = document.querySelector(within);
  if (scope === null) return false;
  const shown = (element) => element.getBoundingClientRect().width > 0;
  const found = Array.from(scope.querySelectorAll("button")).find(
    (button) =>
      shown(button) &&
      !button.disabled &&
      button.getAttribute("aria-disabled") !== "true" &&
      [clean(button.textContent), button.getAttribute("aria-label"), button.title].includes(name),
  );
  if (found === undefined) return false;
  found.click();
  return true;
}

/** Runs in the page. Sets a field's value the way typing does. */
function fillInPage(name, text) {
  const clean = (text) => (text ?? "").split(/\s+/).join(" ").trim();
  // A field is known by its label, its placeholder, or the heading that names it.
  const labelOf = (input) =>
    (input.getAttribute("aria-labelledby") ?? "")
      .split(" ")
      .map((id) => clean(document.getElementById(id)?.textContent))
      .join(" ")
      .trim();
  const field = Array.from(document.querySelectorAll("input")).find(
    (input) =>
      input.getBoundingClientRect().width > 0 &&
      (input.getAttribute("aria-label") === name ||
        input.placeholder === name ||
        labelOf(input) === name),
  );
  if (field === undefined) return false;
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
  setter.call(field, text);
  field.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
}

/** Runs in the page. What the Add tracks panel shows now. */
function panelInPage() {
  const text = (element) => element?.textContent.split(/\s+/).join(" ").trim() ?? null;
  return {
    title: text(document.querySelector(".add__title")),
    tabs: Array.from(document.querySelectorAll(".add__tab")).map((tab) => ({
      name: text(tab),
      on: tab.getAttribute("aria-selected") === "true",
      off: tab.disabled,
    })),
    groups: Array.from(document.querySelectorAll(".add__group")).map(text),
    shelves: Array.from(document.querySelectorAll(".shelf__name")).map(text),
    rows: Array.from(document.querySelectorAll(".hit")).map((row) => ({
      title: text(row.querySelector(".hit__title")),
      by: text(row.querySelector(".hit__by")),
      liked: row.querySelector(".hit__heart")?.getAttribute("aria-pressed") ?? null,
      done: row.querySelector(".hit__done") !== null,
    })),
    lines: Array.from(document.querySelectorAll(".add__line, .add__state")).map(text).filter(Boolean),
    loading: document.querySelector("[aria-busy=true]") !== null,
  };
}

/** Runs in the page. Presses a button in the row whose title and artists match. */
function pressInRowInPage(title, by, name) {
  const clean = (text) => (text ?? "").split(/\s+/).join(" ").trim();
  const row = Array.from(document.querySelectorAll(".hit")).find(
    (hit) =>
      clean(hit.querySelector(".hit__title")?.textContent) === title &&
      (by === null || clean(hit.querySelector(".hit__by")?.textContent) === by),
  );
  const button = Array.from(row?.querySelectorAll("button") ?? []).find(
    (b) => clean(b.textContent) === name || b.getAttribute("aria-label") === name,
  );
  if (button === undefined) return false;
  button.click();
  return true;
}

/** Runs in the page. Opens the shelf (album, playlist, artist) with this name. */
function openShelfInPage(name, kind) {
  const clean = (text) => (text ?? "").split(/\s+/).join(" ").trim();
  const shelf = Array.from(document.querySelectorAll(".shelf")).find(
    (button) =>
      clean(button.querySelector(".shelf__name")?.textContent) === name &&
      (kind === null || clean(button.querySelector(".shelf__by")?.textContent) === kind),
  );
  if (shelf === undefined) return false;
  shelf.click();
  return true;
}

async function until(what, probe, patience = 15_000) {
  const stop = Date.now() + patience;
  while (Date.now() < stop) {
    const value = await probe();
    if (value !== null && value !== false && value !== undefined) return value;
    await sleep(200);
  }
  throw new Error(`never happened: ${what}`);
}

const set = options(process.argv.slice(2));
const record = { status: "running", started: new Date().toISOString(), steps: [] };
const children = [];
const pages = {};

async function step(name, work) {
  const from = Date.now();
  process.stdout.write(`${name} ... `);
  const extra = (await work()) ?? {};
  record.steps.push({ step: name, ms: Date.now() - from, ...extra });
  process.stdout.write(`ok (${Date.now() - from} ms)\n`);
}

function launch(side, port, at, accounts) {
  const env = {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: path.join(root, "target", "e2e", "profiles", `add-${side}`),
    ORCA_DEV_DEBUG_PORT: String(port),
    ORCA_DEV_AT: at,
    ORCA_DEV_SIZE: "1100x740",
    ORCA_DEV_MANY: "1",
  };
  for (const name of ["ORCA_DEV_PLAYER", "ORCA_DEV_LAB", "ORCA_DEV_ACCOUNTS"]) delete env[name];
  if (!accounts) env.ORCA_DEV_ACCOUNTS = "off";
  children.push(spawn(exe, [], { env, stdio: "ignore" }));
}

const entries = (view) =>
  view === null ? [] : [view.queue.current, ...view.queue.upcoming].filter((item) => item !== null);

/**
 * Waits until both queues hold every title and every lookup is over, and gives back what each
 * side found for each: "ready" (its player can play it), or "unavailable" (its service has no
 * such track, which is for the caller to judge).
 */
let lastSeen = null;
async function inBothQueues(titles, patience = 60_000) {
  return until(
    `both queues hold ${titles.join(", ")}, each looked up`,
    async () => {
      const [host, guest] = await Promise.all([pages.host.view(), pages.guest.view()]);
      const found = {};
      for (const [side, view] of [
        ["host", host],
        ["guest", guest],
      ]) {
        found[side] = {};
        for (const title of titles) {
          const item = entries(view).find((entry) => entry.track.title === title);
          found[side][title] = item?.mine.lookup ?? "missing";
        }
      }
      lastSeen = found;
      const states = [...Object.values(found.host), ...Object.values(found.guest)];
      return states.every((state) => state === "ready" || state === "unavailable") ? found : null;
    },
    patience,
  );
}

/** The titles a side could not find, from inBothQueues. */
const notFound = (found, side) =>
  Object.entries(found[side])
    .filter(([, state]) => state !== "ready")
    .map(([title]) => title);

const panel = (side) => pages[side].run(panelInPage);

async function scenario() {
  await step("both windows open on the start screen", async () => {
    for (const [side, player] of [
      ["host", "spotify"],
      ["guest", "tidal"],
    ]) {
      await pages[side].run(
        (chosen, intro) => {
          localStorage.clear();
          localStorage.setItem("orca.player", chosen);
          localStorage.setItem("orca.intro-seen", intro);
        },
        player,
        introVersion,
      );
      await pages[side].send("Page.reload");
      await sleep(2000);
      await until(`${side} start screen`, () =>
        pages[side].run((name) => document.body.textContent.includes(name), home.create),
      );
    }
  });

  let code = "";
  await step("host creates a Pod on Spotify", async () => {
    await pages.host.press(home.create);
    await pages.host.fill(words.nameTitle, "Host");
    await pages.host.press(words.nameContinue);
    const view = await until(
      "the host has a code",
      async () => {
        const now = await pages.host.view();
        return now?.invitation?.code ? now : null;
      },
      30_000,
    );
    code = view.invitation.code;
    return { player: view.player.provider };
  });

  await step("guest joins on TIDAL and is let in", async () => {
    await pages.guest.press(home.join);
    await pages.guest.fill(words.nameTitle, "Guest");
    await pages.guest.press(words.nameContinue);
    await pages.guest.fill(words.joinField, code);
    await pages.guest.press(words.join);
    await until("the host is asked", async () => (await pages.host.view())?.asking != null, 45_000);
    await pages.host.press(words.admit);
    const view = await until(
      "the guest is in",
      async () => {
        const now = await pages.guest.view();
        return now?.role === "guest" && now.host !== null ? now : null;
      },
      30_000,
    );
    return { guest_player: view.player.provider };
  });

  await step("host's Add tracks reaches the Spotify library", async () => {
    await pages.host.press(words.addTracks);
    const shown = await until("the host's library tab is on offer", async () => {
      const now = await panel("host");
      const tab = now.tabs.find((t) => t.name === lib.yours);
      return tab !== undefined && !tab.off ? now : null;
    });
    return { tabs: shown.tabs.map((t) => t.name) };
  });

  await step("host searches the Spotify catalog and adds Blind Spots", async () => {
    await pages.host.fill(words.searchField, "C418 Blind Spots");
    const found = await until(
      "the host's search shows tracks, artists and albums",
      async () => {
        const now = await panel("host");
        const has = ["Tracks", "Artists", "Albums"].every((g) => now.groups.includes(g));
        const row = now.rows.find((r) => r.title === "Blind Spots" && r.by === "C418");
        return has && row !== undefined && row.liked !== null && !now.loading ? now : null;
      },
      20_000,
    );
    await until("the host presses Add", () =>
      pages.host.run(pressInRowInPage, "Blind Spots", "C418", words.add),
    );
    const queues = await inBothQueues(["Blind Spots"]);
    if (notFound(queues, "guest").length > 0) throw new Error("TIDAL did not find Blind Spots");
    await pages.host.picture("search");
    const row = found.rows.find((r) => r.title === "Blind Spots");
    return { heart_pressed: row.liked, queues };
  });

  await step("host pauses, so the players stop", async () => {
    // The first track starts the Pod. It is paused at once: the players only had to load it.
    // Both players have to be playing before the pause, as a person would hear it.
    await until(
      "both players play",
      async () => {
        const [host, guest] = await Promise.all([pages.host.view(), pages.guest.view()]);
        return [host, guest].every(
          (view) =>
            view?.playback.timeline.state === "playing" &&
            (set.pauseEarly || view.player.state === "playing"),
        );
      },
      60_000,
    );
    await pages.host.press(words.pause, "body", 20_000);
    await until(
      "both sides paused",
      async () => {
        const [host, guest] = await Promise.all([pages.host.view(), pages.guest.view()]);
        return [host, guest].every((view) => view?.playback.timeline.state === "paused");
      },
      20_000,
    );
  });

  await step(`host opens their own playlist "${set.hostPlaylist}"`, async () => {
    await pages.host.press(lib.yours);
    await until(
      `the host's library lists ${set.hostPlaylist}`,
      async () => (await panel("host")).shelves.includes(set.hostPlaylist),
      30_000,
    );
    await until("the host opens it", () =>
      pages.host.run(openShelfInPage, set.hostPlaylist, null),
    );
    const shown = await until(
      "its tracks show",
      async () => {
        const now = await panel("host");
        return now.title === set.hostPlaylist && now.rows.length > 0 && !now.loading ? now : null;
      },
      30_000,
    );
    await pages.host.picture("playlist");
    await pages.host.press(lib.back);
    await pages.host.press(words.close);
    return { tracks_on_first_page: shown.rows.length };
  });

  let guestTitles = [];
  await step(`guest adds all of their TIDAL playlist "${set.guestPlaylist}"`, async () => {
    await pages.guest.press(words.addTracks);
    await pages.guest.press(lib.yours);
    await until(
      `the guest's library lists ${set.guestPlaylist}`,
      async () => (await panel("guest")).shelves.includes(set.guestPlaylist),
      30_000,
    );
    await until("the guest opens it", () =>
      pages.guest.run(openShelfInPage, set.guestPlaylist, null),
    );
    const shown = await until(
      "its tracks show",
      async () => {
        const now = await panel("guest");
        return now.title === set.guestPlaylist && now.rows.length > 0 && !now.loading ? now : null;
      },
      30_000,
    );
    guestTitles = shown.rows.map((r) => r.title);
    await pages.guest.press(lib.addAll);
    const said = await until("the guest is told how many went in", async () => {
      const now = await panel("guest");
      return now.lines.find((line) => line === lib.addedAll(guestTitles.length)) ?? null;
    });
    const queues = await inBothQueues(guestTitles, 120_000);
    // The tracks come from the guest's own service, so the guest has every one of them.
    if (notFound(queues, "guest").length > 0) throw new Error("the guest lacks its own tracks");
    await pages.guest.picture("playlist");
    return { tracks: guestTitles.length, said, host_not_found: notFound(queues, "host") };
  });

  await step("guest opens C418 from search and adds Wet Hands", async () => {
    await pages.guest.press(lib.back);
    await pages.guest.press(lib.search);
    await pages.guest.fill(words.searchField, "C418");
    await until(
      "C418 shows among the artists",
      () => pages.guest.run(openShelfInPage, "C418", lib.artist),
      20_000,
    );
    await until(
      "the artist page shows",
      async () => {
        const now = await panel("guest");
        return now.title === "C418" && now.groups.includes(lib.popular) ? now : null;
      },
      20_000,
    );
    await until("the guest presses Add on Wet Hands", () =>
      pages.guest.run(pressInRowInPage, "Wet Hands", "C418", words.add),
    );
    const queues = await inBothQueues(["Wet Hands"]);
    if (notFound(queues, "host").length > 0) throw new Error("Spotify did not find Wet Hands");
    await pages.guest.picture("artist");
    await pages.guest.press(lib.back);
    await pages.guest.press(words.close);
    return { queues };
  });

  await step("both queues agree, in the same order", async () => {
    const [host, guest] = await Promise.all([pages.host.view(), pages.guest.view()]);
    const order = (view) => entries(view).map((item) => item.track.title);
    if (order(host).join("|") !== order(guest).join("|")) throw new Error("the queues differ");
    const expected = ["Blind Spots", ...guestTitles, "Wet Hands"];
    if (order(host).join("|") !== expected.join("|")) {
      throw new Error(`the queue is ${order(host).join(", ")}`);
    }
    await pages.host.picture("queue");
    await pages.guest.picture("queue");
    return { queue: order(host) };
  });

  await step("neither side shows a player fault", async () => {
    // The player faults of strings/pod.ts, in part.
    const faults = ["did not answer in time", "did not load the track", "loaded a different track"];
    for (const side of ["host", "guest"]) {
      const shown = await pages[side].run(
        (texts) => texts.filter((text) => document.body.textContent.includes(text)),
        faults,
      );
      if (shown.length > 0) throw new Error(`${side} shows: ${shown.join("; ")}`);
    }
  });

  await step("host ends the Pod", async () => {
    await pages.host.press(words.endPod);
    // Ending with someone in the Pod asks first.
    await sleep(500);
    await pages.host.press(words.endPod, "[role=dialog], [role=alertdialog], body");
    await until("the guest is told", async () => (await pages.guest.view())?.stage !== "open", 20_000);
  });
}

async function main() {
  if (!existsSync(exe)) throw new Error(`${exe} is missing: cargo build -p orca-desktop`);
  await mkdir(out, { recursive: true });
  try {
    launch("host", set.port, "10,10", false);
    launch("guest", set.port + 1, "810,330", true);
    pages.host = await Page.open("host", set.port);
    pages.guest = await Page.open("guest", set.port + 1);
    await scenario();
    record.status = "passed";
  } catch (error) {
    record.status = "failed";
    record.error = String(error?.message ?? error);
    record.last_lookups = lastSeen;
    process.stdout.write(`FAILED\n${record.error}\n`);
    for (const side of ["host", "guest"]) {
      await pages[side]?.picture("failed").catch(() => {});
      record[`${side}_panel`] = await pages[side]?.run(panelInPage).catch(() => null);
    }
  } finally {
    for (const page of Object.values(pages)) page.close();
    for (const child of children) child.kill();
    record.ended = new Date().toISOString();
    await writeFile(path.join(out, "result.json"), `${JSON.stringify(record, null, 2)}\n`);
  }
  process.exit(record.status === "passed" ? 0 : 1);
}

await main();

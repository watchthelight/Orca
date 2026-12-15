// <wtl> project: orca | file: scripts/e2e/recap-at-leave.mjs | author: watchthelight </wtl>
// Whoever ends or leaves a Pod in which a track played sees the Pod's card before Home
// (apps/desktop/src/App.svelte, `leave`). Two copies of the debug build on this computer, with
// simulated players, go through it as a person would:
//
//   1. a host with a guest ends the Pod on the Pod screen and confirms: both see the card;
//   2. a guest leaves on the Pod screen: the guest sees the card, the host keeps the Pod;
//   3. the host, alone again, ends that Pod on the tray icon: the card, then Home;
//   4. a host ends a Pod in which nothing played: Home at once, no card.
//
//   node scripts/e2e/recap-at-leave.mjs [--out <folder>] [--ports 9391]
//
// It needs target/debug/orca.exe and a page server on port 1420 (the development server, or
// scripts/e2e/serve-bundle.mjs for the built pages). The players are simulated: no real player
// is started, loaded or heard. The tray menu is opened through scripts/probes/tray-menu.ps1,
// which shows it at the pointer for a moment. Pictures and result.json go to --out (default
// target/e2e/recap). Exit code 0 when every step held.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { home } from "../../apps/desktop/src/strings/home.ts";
import { pod as words } from "../../apps/desktop/src/strings/pod.ts";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const argv = process.argv.slice(2);
const flag = (name, fallback) => {
  const at = argv.indexOf(name);
  return at >= 0 && argv[at + 1] !== undefined ? argv[at + 1] : fallback;
};
const out = path.resolve(flag("--out", path.join(root, "target", "e2e", "recap")));
const firstPort = Number.parseInt(flag("--ports", "9391"), 10);
const exe = path.join(root, "target", "debug", "orca.exe");
mkdirSync(out, { recursive: true });

const children = [];
const record = { status: "running", started: new Date().toISOString(), steps: [] };

function launch(side, port, at) {
  const home_ = path.join(root, "target", "e2e", "recap-run", side);
  rmSync(home_, { recursive: true, force: true });
  mkdirSync(home_, { recursive: true });
  const env = {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: path.join(home_, "browser"),
    ORCA_DEV_DATA_DIR: path.join(home_, "data"),
    ORCA_DEV_DEBUG_PORT: String(port),
    ORCA_DEV_AT: at,
    ORCA_DEV_SIZE: "1100x740",
    ORCA_DEV_MANY: "1",
    ORCA_DEV_ACCOUNTS: "off",
    ORCA_DEV_PLAYER: "sim",
  };
  delete env.ORCA_DEV_LAB;
  const child = spawn(exe, [], { env, stdio: "ignore" });
  children.push({ side, child });
  return child;
}

class Page {
  #socket;
  #session;
  #last = 0;
  #waiting = new Map();

  constructor(side) {
    this.side = side;
  }

  async open(port) {
    let version = null;
    for (let tries = 0; tries < 80 && version === null; tries += 1) {
      try {
        version = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
      } catch {
        await sleep(250);
      }
    }
    if (version === null) throw new Error(`${this.side}: no answer on port ${port}`);
    this.#socket = new WebSocket(version.webSocketDebuggerUrl);
    this.#socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.id !== undefined) this.#waiting.get(message.id)?.(message);
    });
    await new Promise((opened) => this.#socket.addEventListener("open", opened));
    await this.#attach();
  }

  /** Finds the window's page and joins it. The first page of a start can be replaced by another. */
  async #attach() {
    let target;
    for (let tries = 0; tries < 80 && target === undefined; tries += 1) {
      const { targetInfos } = await this.#call("Target.getTargets");
      target = targetInfos.find((one) => one.type === "page" && one.url.startsWith("http://localhost:1420"));
      if (target === undefined) await sleep(250);
    }
    if (target === undefined) throw new Error(`${this.side}: no page of Orca`);
    this.#session = (await this.#call("Target.attachToTarget", { targetId: target.targetId, flatten: true })).sessionId;
    await this.#call("Page.enable", {}, this.#session);
  }

  #call(method, params = {}, sessionId) {
    return new Promise((resolve, reject) => {
      this.#last += 1;
      this.#waiting.set(this.#last, (message) =>
        message.error ? reject(new Error(`${this.side}: ${method}: ${message.error.message}`)) : resolve(message.result),
      );
      this.#socket.send(JSON.stringify({ id: this.#last, method, params, sessionId }));
    });
  }

  async send(method, params = {}) {
    try {
      return await this.#call(method, params, this.#session);
    } catch (error) {
      if (!String(error.message).includes("Session with given id not found")) throw error;
      await this.#attach();
      return this.#call(method, params, this.#session);
    }
  }

  async run(inPage, ...args) {
    const answer = await this.send("Runtime.evaluate", {
      expression: `(${inPage.toString()})(...${JSON.stringify(args)})`,
      awaitPromise: true,
      returnByValue: true,
    });
    if (answer.exceptionDetails !== undefined) {
      const thrown = answer.exceptionDetails.exception;
      throw new Error(`${this.side}: the page threw: ${thrown?.description ?? answer.exceptionDetails.text}`);
    }
    return answer.result.value;
  }

  /** Asks the shell the way the page does. */
  ask(command, args = {}) {
    return this.run((name, more) => window.__TAURI_INTERNALS__.invoke(name, more), command, args);
  }

  view() {
    return this.ask("pod_view");
  }

  /** Whether the words stand where a person can read them. */
  reads(text) {
    return this.run((wanted) => {
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
        if (!node.textContent.includes(wanted)) continue;
        const parent = node.parentElement;
        if (parent === null) continue;
        const box = parent.getBoundingClientRect();
        if (box.width > 0 && box.height > 0 && getComputedStyle(parent).visibility !== "hidden") return true;
      }
      return false;
    }, text);
  }

  /** The middle of a button with this name that is shown, enabled and not covered, or null. */
  button(name, nth = 0) {
    return this.run(
      (wanted, which) => {
        const clean = (text) => (text ?? "").split(/[ \t\r\n]+/).join(" ").trim();
        const all = Array.from(document.querySelectorAll("button, [role=button]")).filter((element) => {
          const box = element.getBoundingClientRect();
          if (box.width < 1 || box.height < 1) return false;
          const label = clean(element.getAttribute("aria-label")) || clean(element.textContent);
          return label === wanted && element.disabled !== true;
        });
        const element = all[which];
        if (element === undefined) return null;
        const box = element.getBoundingClientRect();
        const x = box.left + box.width / 2;
        const y = box.top + box.height / 2;
        const top = document.elementFromPoint(x, y);
        return top !== null && element.contains(top) ? { x, y } : null;
      },
      name,
      nth,
    );
  }

  async click(name, nth = 0, patience = 15_000) {
    const at = await until(`${this.side}: the button "${name}" can be pressed`, () => this.button(name, nth), patience);
    const mouse = (type, more = {}) => this.send("Input.dispatchMouseEvent", { type, x: at.x, y: at.y, ...more });
    await mouse("mouseMoved");
    await mouse("mousePressed", { button: "left", buttons: 1, clickCount: 1 });
    await mouse("mouseReleased", { button: "left", buttons: 0, clickCount: 1 });
  }

  /** Types into the field with this placeholder or label, the way the page hears typing. */
  async fill(name, text) {
    await until(`${this.side}: the field "${name}" is there`, () =>
      this.run(
        (wanted, value) => {
          const clean = (words_) => (words_ ?? "").split(/[ \t\r\n]+/).join(" ").trim();
          const field = Array.from(document.querySelectorAll("input, textarea")).find((element) => {
            const by = clean(element.getAttribute("aria-labelledby"));
            const labelled = by === "" ? "" : clean(by.split(" ").map((id) => document.getElementById(id)?.textContent ?? "").join(" "));
            return [clean(element.getAttribute("aria-label")), clean(element.placeholder), labelled].includes(wanted);
          });
          if (field === undefined) return false;
          field.focus();
          const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set;
          setter.call(field, value);
          field.dispatchEvent(new Event("input", { bubbles: true }));
          return true;
        },
        name,
        text,
      ),
    );
  }

  async picture(name) {
    const shot = await this.send("Page.captureScreenshot", { format: "png" });
    writeFileSync(path.join(out, `${name}-${this.side}.png`), Buffer.from(shot.data, "base64"));
  }
}

async function until(what, probe, patience = 20_000) {
  const end = Date.now() + patience;
  while (Date.now() < end) {
    const found = await probe();
    if (found) return found;
    await sleep(150);
  }
  throw new Error(`not within ${patience / 1000} s: ${what}`);
}

async function step(name, work) {
  const began = Date.now();
  process.stdout.write(`${name} ... `);
  try {
    const result = (await work()) ?? {};
    record.steps.push({ name, ok: true, ms: Date.now() - began, ...result });
    console.log(`ok (${Date.now() - began} ms)`);
  } catch (error) {
    record.steps.push({ name, ok: false, ms: Date.now() - began, error: String(error.message ?? error) });
    console.log("FAILED");
    throw error;
  }
}

function tray(side, choose) {
  const child = children.find((one) => one.side === side).child;
  const script = path.join(root, "scripts", "probes", "tray-menu.ps1");
  const done = spawnSync(
    "powershell.exe",
    ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, "-ProcessId", String(child.pid), "-Choose", choose],
    { encoding: "utf8" },
  );
  const read = JSON.parse(done.stdout);
  if (read.chosen !== choose) throw new Error(`${side}: "${choose}" could not be chosen on the tray menu`);
}

const host = new Page("host");
const guest = new Page("guest");

/** Home, with a name already given and the intro counted as seen (lib/profile.ts). */
async function fresh(page, name) {
  await page.run((called) => {
    localStorage.clear();
    localStorage.setItem("orca.intro-seen", "2.0.0");
    localStorage.setItem("orca.name", called);
  }, name);
  await page.send("Page.reload");
  await until(`${page.side} is on Home`, () => page.button(home.create), 30_000);
}

async function named(page, name) {
  // The name is asked for where none is kept.
  await sleep(400);
  if (await page.reads(words.nameTitle)) {
    await page.fill(words.nameTitle, name);
    await page.click(words.nameContinue);
  }
}

async function create() {
  await host.click(home.create);
  await named(host, "Host");
  const view = await until(
    "the host has a Pod with a code",
    async () => {
      const now = await host.view();
      return now !== null && now.stage === "open" && now.invitation?.code ? now : null;
    },
    30_000,
  );
  return view.invitation.code;
}

async function join(code) {
  await guest.click(home.join);
  await named(guest, "Guest");
  await guest.fill(words.joinField, code);
  await guest.click(words.join);
  await until(
    "the host is asked",
    async () => {
      const now = await host.view();
      return now !== null && now.asking != null;
    },
    45_000,
  );
  await host.ask("pod_command", { command: { do: "answer", admit: true } });
  await until(
    "the guest is in",
    async () => {
      const [mine, theirs] = await Promise.all([host.view(), guest.view()]);
      return mine?.guests.length === 1 && theirs?.stage === "open";
    },
    30_000,
  );
}

async function playOne(title) {
  const hits = await host.ask("track_search", { query: title });
  if (!Array.isArray(hits) || hits.length === 0) throw new Error(`the simulated catalog has no "${title}"`);
  await host.ask("pod_command", { command: { do: "add", tracks: [hits[0].track], place: { at: "end" } } });
  await until(
    "the track is the current one for the host",
    async () => {
      const now = await host.view();
      return now?.queue.current?.track.title === hits[0].track.title;
    },
    30_000,
  );
}

async function card(page, line, picture) {
  await until(`${page.side} reads "${line}"`, () => page.reads(line));
  await until(`${page.side} reads the card`, () => page.reads(words.recap.title));
  await until(`${page.side} reads how many played`, () => page.reads(words.recap.played(1)));
  // One screen gives way to the other in a moment (ui/Surface.svelte): the Pod's own screen
  // has to be gone, and Home must not be up under the card.
  await until(`${page.side}: the Pod's screen is gone`, async () => !(await page.reads(words.queue)), 5_000);
  if (await page.button(home.create)) throw new Error(`${page.side}: Home is up under the card`);
  await page.picture(picture);
  await page.click(words.home);
  await until(`${page.side} is on Home`, () => page.button(home.create));
  await until(`${page.side}: the card is gone`, async () => !(await page.reads(words.recap.title)), 5_000);
}

async function main() {
  launch("host", firstPort, "40,40");
  launch("guest", firstPort + 1, "1180,40");
  await host.open(firstPort);
  await guest.open(firstPort + 1);

  await step("both copies are on Home", async () => {
    await fresh(host, "Host");
    await fresh(guest, "Guest");
  });

  await step("a host with a guest ends the Pod on the Pod screen and both see the card", async () => {
    await join(await create());
    await playOne("Blue hour");
    await host.click(words.endPod);
    // With a guest in the Pod the host is asked once more, in the same place.
    await until("the host is asked", () => host.reads(words.endQuestion("Guest")));
    await sleep(300);
    await host.click(words.endPod);
    await card(host, words.over.endedByYou, "1-host-ended");
    await card(guest, words.over.ended.host_ended, "1-told");
  });

  await step("a guest leaves on the Pod screen and sees the card, and the host keeps the Pod", async () => {
    await join(await create());
    await playOne("Weightless");
    await guest.click(words.leavePod);
    await card(guest, words.over.left, "2-guest-left");
    const view = await until("the host is alone in an open Pod", async () => {
      const now = await host.view();
      return now !== null && now.stage === "open" && now.guests.length === 0 ? now : null;
    });
    return { host_stage: view.stage };
  });

  await step("the host, alone, ends that Pod on the tray icon and sees the card", async () => {
    tray("host", words.endPod);
    await card(host, words.over.endedByYou, "3-host-tray");
  });

  await step("a Pod in which nothing played goes straight to Home", async () => {
    await create();
    await host.click(words.endPod);
    await until("the host is on Home", () => host.button(home.create));
    if (await host.reads(words.recap.title)) throw new Error("a card for a Pod without a track");
  });
}

let failed = null;
try {
  await main();
  record.status = "passed";
} catch (error) {
  failed = error;
  record.status = "failed";
  record.error = String(error.message ?? error);
  for (const page of [host, guest]) await page.picture("failed").catch(() => {});
}
record.ended = new Date().toISOString();
writeFileSync(path.join(out, "result.json"), `${JSON.stringify(record, null, 2)}\n`);
for (const { child } of children) child.kill();
if (failed !== null) {
  console.error(String(failed.message ?? failed));
  process.exit(1);
}
console.log(`passed: ${path.join(out, "result.json")}`);
process.exit(0);

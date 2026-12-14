// <wtl> project: orca | file: scripts/e2e/many-in-vm.mjs | author: watchthelight </wtl>
// A Pod of up to eight copies of the real program in the test machine
// (docs/decisions/0019-eight-person-pods.md): the first copy creates a Pod, every other copy
// joins with a fresh link, the host adds tracks, and for --listen seconds every copy's follower
// is read twice a second: how far its player is from the Pod's position (`error_ms`, the
// same reading the sync panel shows). Simulated players, a made-up catalog, no sound.
//
//   powershell.exe -File scripts\vm\vm-pod.ps1 -Exe C:\path\orca.exe -Count 8   (prints the list)
//   node scripts/e2e/many-in-vm.mjs <address:port,address:port,...> [--listen 60] [--out dir]
//   powershell.exe -File scripts\vm\vm-pod.ps1 -Stop
//
// It drives the copies through their debugging ports and the shell's own commands (pod_create,
// pod_join, pod_command, track_search, pod_view, pod_telemetry), the way the page calls them.
// result.json goes to --out (default target/e2e/many). Exit code 0 when every copy joined, all
// play the same item, and every copy's median distance from the Pod is within its threshold.

import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at === -1 ? fallback : args[at + 1];
};
const addresses = (args[0] ?? "").split(",").filter(Boolean);
const listenSeconds = Number(option("listen", "60"));
const out = option("out", path.join("target", "e2e", "many"));
if (addresses.length < 2) {
  console.error("usage: node scripts/e2e/many-in-vm.mjs <address:port,...> [--listen 60]");
  process.exit(2);
}
const names = ["Host", "Sam", "Ren", "Ash", "Kit", "Lee", "Max", "Ivy"];
/** The main window's page in a build with its pages inside: `/` or `/index.html`. */
const MAIN_PAGE = /^https?:\/\/tauri\.localhost\/(index\.html)?([?#].*)?$/;

class Copy {
  constructor(name, address) {
    this.name = name;
    this.address = address;
    this.id = 0;
    this.waiting = new Map();
  }

  async open() {
    this.asked = Date.now();
    let target;
    for (let tries = 0; tries < 120 && target === undefined; tries += 1) {
      try {
        const list = await (await fetch(`http://${this.address}/json`)).json();
        // The main window, not the splash: a copy that has just started offers only the splash
        // for its first second or two, first as about:blank and then as splash.html. A call
        // sent there is refused ("not allowed on window splash"), or lost when the splash
        // closes. Only the main page's own address counts.
        target = list.find((entry) => entry.type === "page" && MAIN_PAGE.test(entry.url));
      } catch {
        // Not up yet.
      }
      if (target === undefined) await sleep(1000);
    }
    if (target === undefined) throw new Error(`${this.name}: no page at ${this.address}`);
    this.socket = new WebSocket(target.webSocketDebuggerUrl);
    this.socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.id !== undefined) this.waiting.get(message.id)?.(message);
    });
    await new Promise((done) => this.socket.addEventListener("open", done));
    for (let tries = 0; tries < 180; tries += 1) {
      const ready = "typeof window.__TAURI_INTERNALS__?.invoke === 'function' && !location.pathname.includes('splash')";
      if (await this.value(ready)) {
        this.ready_ms = Date.now() - this.asked;
        return;
      }
      await sleep(500);
    }
    throw new Error(`${this.name}: the page never got the shell`);
  }

  send(method, params = {}) {
    this.id += 1;
    const id = this.id;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`${this.name}: ${method} took 60 s`)), 60_000);
      this.waiting.set(id, (message) => {
        clearTimeout(timer);
        this.waiting.delete(id);
        if (message.error) reject(new Error(`${this.name}: ${message.error.message}`));
        else resolve(message.result);
      });
      this.socket.send(JSON.stringify({ id, method, params }));
    });
  }

  async value(expression) {
    const answer = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (answer.exceptionDetails !== undefined) {
      const thrown = answer.exceptionDetails.exception;
      throw new Error(`${this.name}: ${thrown?.description ?? JSON.stringify(thrown?.value)}`);
    }
    return answer.result.value;
  }

  invoke(command, payload = {}) {
    return this.value(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(payload)})`);
  }

  view() {
    return this.invoke("pod_view");
  }

  telemetry() {
    return this.invoke("pod_telemetry");
  }

  close() {
    this.socket?.close();
  }
}

/** Waits until `test` holds for the copy's view. */
async function until(copy, what, test, ms = 60_000) {
  const stop = Date.now() + ms;
  let last = null;
  while (Date.now() < stop) {
    last = await copy.view();
    if (last !== null && test(last)) return last;
    await sleep(400);
  }
  throw new Error(`${copy.name}: never saw ${what} (stage ${last?.stage}, guests ${last?.guests?.length})`);
}

const median = (values) => {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
};

const copies = addresses.map((address, at) => new Copy(names[at], address));
const result = { copies: copies.length, listen_s: listenSeconds, steps: [], measured: null, held: false };
const started = Date.now();
const step = async (what, work) => {
  const at = Date.now();
  const value = await work();
  result.steps.push({ what, ms: Date.now() - at, value: value ?? null });
  console.log(`ok   ${what} (${Date.now() - at} ms)`);
  return value;
};

try {
  await step("every copy's page is up", async () => {
    await Promise.all(copies.map((copy) => copy.open()));
    // How long each copy's main page took to answer, counted from when this script asked.
    return copies.map((copy) => copy.ready_ms);
  });
  // --settle <seconds>: time for every copy to finish starting before the Pod begins.
  const settle = Number(option("settle", "0"));
  if (settle > 0) await step(`every copy settles for ${settle} s`, () => sleep(settle * 1000));
  const [host, ...guests] = copies;
  await step("the host creates a Pod", async () => {
    await host.invoke("pod_create", { player: "spotify", name: host.name, hue: 20 });
    await until(host, "an open Pod with a link", (view) => view.stage === "open" && view.invitation?.link != null);
  });
  for (const [at, guest] of guests.entries()) {
    await step(`${guest.name} joins as guest ${at + 1}`, async () => {
      const link = (await until(host, "a link", (view) => view.invitation?.link != null)).invitation.link;
      const asked = Date.now();
      await guest.invoke("pod_join", {
        player: at % 2 === 0 ? "tidal" : "spotify",
        name: guest.name,
        hue: (40 + 47 * at) % 360,
        invitation: link,
      });
      const answered_ms = Date.now() - asked;
      const stop = Date.now() + 60_000;
      while (Date.now() < stop) {
        const view = await host.view();
        if (view?.asking != null) await host.invoke("pod_command", { command: { do: "answer", admit: true } });
        if (view?.guests.length === at + 1) break;
        await sleep(400);
      }
      const joined = await until(guest, "itself in the Pod", (view) => view.stage === "open");
      return { seat: joined.you, join_answered_ms: answered_ms };
    });
  }
  await step(`every copy sees ${copies.length} people`, () =>
    Promise.all(copies.map((copy) => until(copy, "everyone", (view) => view.guests.length === copies.length - 1))),
  );
  if (copies.length === 8) {
    await step("the full Pod offers no link", () =>
      until(host, "no link while full", (view) => view.invitation?.link == null),
    );
  }
  const title = await step("the host adds tracks and they play everywhere", async () => {
    const hits = await host.invoke("track_search", { query: "a" });
    if (!Array.isArray(hits) || hits.length === 0) throw new Error("the made-up catalog found nothing");
    const tracks = hits.slice(0, 3).map((hit) => hit.track);
    await host.invoke("pod_command", { command: { do: "add", tracks, place: { at: "end" } } });
    const playing = (view) => view.playback.timeline.state === "playing" && view.queue.current !== null;
    const views = await Promise.all(copies.map((copy) => until(copy, "playing", playing, 90_000)));
    const titles = new Set(views.map((view) => view.queue.current.track.title));
    if (titles.size !== 1) throw new Error(`the copies play different items: ${[...titles].join(", ")}`);
    return [...titles][0];
  });

  // The first seconds belong to the start itself: the players are still being lined up.
  await sleep(3000);
  const readings = copies.map(() => []);
  let threshold = null;
  let last = [];
  await step(`every copy is read for ${listenSeconds} s`, async () => {
    const stop = Date.now() + listenSeconds * 1000;
    while (Date.now() < stop) {
      last = await Promise.all(copies.map((copy) => copy.telemetry()));
      for (const [at, reading] of last.entries()) {
        if (reading?.mine?.error_ms != null) readings[at].push(reading.mine.error_ms);
        threshold ??= reading?.tuning?.threshold_ms ?? null;
      }
      await sleep(500);
    }
  });
  const per = copies.map((copy, at) => {
    const values = readings[at];
    return {
      name: copy.name,
      samples: values.length,
      median_ms: median(values),
      min_ms: values.length ? Math.min(...values) : null,
      max_ms: values.length ? Math.max(...values) : null,
      lock: last[at]?.mine?.lock ?? null,
      corrections: last[at]?.mine?.corrections ?? null,
      clock_offset_ms: last[at]?.clock ? last[at].clock.offset_us / 1000 : null,
      clock_uncertainty_ms: last[at]?.clock ? last[at].clock.uncertainty_us / 1000 : null,
    };
  });
  const worst = Math.max(...per.map((copy) => Math.abs(copy.median_ms ?? Infinity)));
  result.measured = { title, threshold_ms: threshold, worst_median_ms: worst, copies: per };
  for (const copy of per) {
    console.log(
      `     ${copy.name.padEnd(5)} median ${copy.median_ms} ms, ${copy.min_ms} to ${copy.max_ms}, ` +
        `${copy.samples} readings, ${copy.corrections} corrections, lock ${copy.lock}`,
    );
  }
  result.held = threshold !== null && worst <= threshold;
  console.log(result.held ? `held: worst median ${worst} ms, threshold ${threshold} ms` : `NOT held: worst median ${worst} ms, threshold ${threshold} ms`);
  await step("the host ends the Pod", () => host.invoke("pod_close"));
} catch (error) {
  result.error = String(error?.message ?? error);
  console.error(`FAIL ${result.error}`);
} finally {
  result.total_ms = Date.now() - started;
  await mkdir(out, { recursive: true });
  await writeFile(path.join(out, "result.json"), `${JSON.stringify(result, null, 2)}\n`);
  for (const copy of copies) copy.close();
}
process.exit(result.held && result.error === undefined ? 0 : 1);

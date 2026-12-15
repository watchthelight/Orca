// <wtl> project: orca | file: scripts/e2e/youtube-music-in-vm.mjs | author: watchthelight </wtl>
// A Pod hosted on YouTube Music in the test machine, with a guest on simulated players
// (docs/decisions/0020-youtube-music-through-its-page.md). The host's copy drives the real
// YouTube Music window in the machine, whose sound goes to the machine's virtual cable.
//
//   powershell.exe -File scripts\vm\vm-pod.ps1 -Exe C:\path\orca.exe -Count 2 -RealHost
//   node scripts/e2e/youtube-music-in-vm.mjs <host address:port>,<guest address:port> [--out dir]
//      [--query "C418 Sweden"] [--listen 30]
//   powershell.exe -File scripts\vm\vm-pod.ps1 -Stop
//
// Steps: the host's copy sees YouTube Music open with its port; it creates a Pod on it and the
// guest joins; the host searches YouTube Music's own catalog and adds three tracks; every copy
// waits until the first plays, while the script notes every advertisement either side was told
// of; then the host's follower is read for --listen seconds; then a skip, a pause and a play.
// Pictures of both pages go to --out (default target/e2e/youtube-music) with result.json.
// It needs a program built with the real attach scripts (CLAUDE.md, build notes).

import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at === -1 ? fallback : args[at + 1];
};
const addresses = (args[0] ?? "").split(",").filter(Boolean);
if (addresses.length !== 2) {
  console.error("usage: node scripts/e2e/youtube-music-in-vm.mjs <host:port>,<guest:port>");
  process.exit(2);
}
const out = option("out", path.join("target", "e2e", "youtube-music"));
const query = option("query", "C418 Sweden");
const listenSeconds = Number(option("listen", "30"));
const MAIN_PAGE = /^https?:\/\/tauri\.localhost\/(index\.html)?([?#].*)?$/;

class Copy {
  constructor(name, address) {
    this.name = name;
    this.address = address;
    this.id = 0;
    this.waiting = new Map();
  }

  async open() {
    let target;
    for (let tries = 0; tries < 120 && target === undefined; tries += 1) {
      try {
        const list = await (await fetch(`http://${this.address}/json`)).json();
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
      if (await this.value(ready)) return;
      await sleep(500);
    }
    throw new Error(`${this.name}: the page never got the shell`);
  }

  send(method, params = {}) {
    this.id += 1;
    const id = this.id;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`${this.name}: ${method} took 90 s`)), 90_000);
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

  async picture(file) {
    const shot = await this.send("Page.captureScreenshot", { format: "png" });
    await writeFile(path.join(out, file), Buffer.from(shot.data, "base64"));
  }
}

const host = new Copy("Host", addresses[0]);
const guest = new Copy("Sam", addresses[1]);
const result = { steps: [], adverts: { host: [], guest: [] }, follower: null, failed: null };
const step = async (what, work) => {
  const at = Date.now();
  const value = await work();
  result.steps.push({ what, ms: Date.now() - at, value: value ?? null });
  console.log(`ok   ${what} (${Date.now() - at} ms)`);
  return value;
};

/** Notes every change of whose advertisement each side was told of, with the time. */
const began = Date.now();
const lastAds = { host: "", guest: "" };
async function noteAdverts() {
  for (const [side, copy] of [["host", host], ["guest", guest]]) {
    const view = await copy.view();
    const now = JSON.stringify(view?.adverts ?? []);
    if (now !== lastAds[side]) {
      lastAds[side] = now;
      result.adverts[side].push({ at_ms: Date.now() - began, adverts: view?.adverts ?? [] });
      if ((view?.adverts ?? []).length > 0) await copy.picture(`${side}-advert-${result.adverts[side].length}.png`);
    }
  }
}

async function until(copy, what, test, ms = 60_000) {
  const stop = Date.now() + ms;
  let last = null;
  while (Date.now() < stop) {
    await noteAdverts();
    last = await copy.view();
    if (last !== null && test(last)) return last;
    await sleep(400);
  }
  throw new Error(`${copy.name}: never saw ${what} (stage ${last?.stage}, state ${last?.playback?.timeline?.state})`);
}

await mkdir(out, { recursive: true });
try {
  await step("both pages are up", () => Promise.all([host.open(), guest.open()]));
  await step("the host's copy opens YouTube Music when it is not open", async () => {
    const open = (statuses) => statuses.find((status) => status.player === "youtube_music")?.direct === true;
    if (open(await host.invoke("player_status"))) return "open already";
    await host.invoke("open_player", { player: "youtube_music" });
    const stop = Date.now() + 60_000;
    while (Date.now() < stop) {
      if (open(await host.invoke("player_status"))) return "opened by Orca";
      await sleep(1000);
    }
    throw new Error("the window did not come up with its port");
  });
  await step("the host's copy sees YouTube Music with its port", async () => {
    const statuses = await host.invoke("player_status");
    const youtube = statuses.find((status) => status.player === "youtube_music");
    if (youtube?.presence !== "connected" || youtube?.direct !== true) {
      throw new Error(`YouTube Music stands at ${JSON.stringify(youtube)}`);
    }
    return statuses;
  });
  await step("the host creates a Pod on YouTube Music", async () => {
    await host.invoke("pod_create", { player: "youtube_music", name: "Host", hue: 20 });
    const view = await until(host, "an open Pod", (v) => v.stage === "open" && v.invitation?.link != null);
    return view.player;
  });
  await step("the guest joins", async () => {
    const link = (await host.view()).invitation.link;
    await guest.invoke("pod_join", { player: "spotify", name: "Sam", hue: 87, invitation: link });
    const stop = Date.now() + 60_000;
    while (Date.now() < stop) {
      const view = await host.view();
      if (view?.asking != null) await host.invoke("pod_command", { command: { do: "answer", admit: true } });
      if (view?.guests.length === 1) break;
      await sleep(400);
    }
    await until(guest, "itself in the Pod", (view) => view.stage === "open");
  });
  const tracks = await step(`the host searches YouTube Music for "${query}"`, async () => {
    const hits = await host.invoke("track_search", { query });
    if (!Array.isArray(hits) || hits.length < 3) throw new Error(`${hits?.length ?? 0} hits`);
    return hits.slice(0, 3).map((hit) => hit.track);
  });
  const first = await step("the host adds three tracks and the first plays on both", async () => {
    await host.invoke("pod_command", { command: { do: "add", tracks, place: { at: "end" } } });
    const playing = (view) => view.playback.timeline.state === "playing" && view.queue.current !== null;
    const views = await Promise.all([until(host, "playing", playing, 150_000), until(guest, "playing", playing, 150_000)]);
    await host.picture("host-playing.png");
    await guest.picture("guest-playing.png");
    return views.map((view) => view.queue.current.track.title);
  });
  await sleep(3000);
  await step(`the host's follower is read for ${listenSeconds} s`, async () => {
    const errors = [];
    const stop = Date.now() + listenSeconds * 1000;
    let last = null;
    while (Date.now() < stop) {
      last = await host.invoke("pod_telemetry");
      if (last?.mine?.error_ms != null) errors.push(last.mine.error_ms);
      await noteAdverts();
      await sleep(500);
    }
    const sorted = [...errors].sort((a, b) => a - b);
    result.follower = {
      samples: errors.length,
      median_ms: sorted.length ? sorted[Math.floor(sorted.length / 2)] : null,
      min_ms: sorted[0] ?? null,
      max_ms: sorted.at(-1) ?? null,
      lock: last?.mine?.lock ?? null,
      corrections: last?.mine?.corrections ?? null,
    };
    return result.follower;
  });
  await step("a skip plays the second track on both", async () => {
    await host.invoke("pod_command", { command: { do: "next" } });
    const second = (view) => view.playback.timeline.state === "playing" && view.queue.current?.track.title !== first[0];
    const views = await Promise.all([until(host, "the next track", second, 150_000), until(guest, "the next track", second, 150_000)]);
    return views.map((view) => view.queue.current.track.title);
  });
  await step("a pause holds both", async () => {
    await host.invoke("pod_command", { command: { do: "pause" } });
    await Promise.all([host, guest].map((copy) => until(copy, "paused", (view) => view.playback.timeline.state === "paused")));
    await sleep(2000);
    return (await host.invoke("pod_telemetry"))?.mine?.player ?? null;
  });
  await step("a play goes on", async () => {
    await host.invoke("pod_command", { command: { do: "play" } });
    await Promise.all([host, guest].map((copy) => until(copy, "playing", (view) => view.playback.timeline.state === "playing")));
    await sleep(3000);
    await host.invoke("pod_command", { command: { do: "pause" } });
  });
} catch (error) {
  result.failed = String(error?.message ?? error);
  console.error(`FAIL ${result.failed}`);
  await host.picture("host-failed.png").catch(() => {});
  await guest.picture("guest-failed.png").catch(() => {});
}
await writeFile(path.join(out, "result.json"), JSON.stringify(result, null, 2));
console.log(JSON.stringify({ adverts: result.adverts, follower: result.follower, failed: result.failed }, null, 2));
host.socket?.close();
guest.socket?.close();
process.exit(result.failed === null ? 0 : 1);

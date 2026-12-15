// <wtl> project: orca | file: scripts/e2e/three-services.mjs | author: watchthelight </wtl>
// A Pod of three copies of the real program, each on its own real player: the host on YouTube
// Music, one guest on Spotify, one on TIDAL (docs/decisions/0020-youtube-music-through-its-page.md).
// The tracks are YouTube Music's; Spotify's and TIDAL's copies find them in their own catalogs
// by text, so this is the test of matching across the three services.
//
//   node scripts/e2e/three-services.mjs <host:port>,<spotify guest:port>,<tidal guest:port>
//      [--query "C418 Sweden"] [--listen 30] [--out dir] [--youtube 127.0.0.1:43123]
//
// The copies are debug builds with the pages inside and the real attach scripts, started with
// ORCA_DEV_MANY=1 and their own ORCA_DEV_DEBUG_PORT. Sound: the YouTube Music page is muted and
// set to 0 through its own player before anything loads, and put back at the end. Set Spotify's
// and TIDAL's own volume to 0 and mute them first (CLAUDE.md, the volume rule); this script does
// not touch them other than through the Pod.
//
// Steps: the host opens YouTube Music; a Pod on it, the two guests join; the host searches
// YouTube Music and adds three tracks; every copy is read until all three play the same item,
// with each guest's match for it; every follower is read for --listen seconds; a skip; a pause.
// result.json and pictures of the three pages go to --out (default target/e2e/three-services).

import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at === -1 ? fallback : args[at + 1];
};
const addresses = (args[0] ?? "").split(",").filter(Boolean);
if (addresses.length !== 3) {
  console.error("usage: node scripts/e2e/three-services.mjs <host:port>,<spotify:port>,<tidal:port>");
  process.exit(2);
}
const out = option("out", path.join("target", "e2e", "three-services"));
const query = option("query", "C418 Sweden");
const listenSeconds = Number(option("listen", "30"));
const youtube = option("youtube", "127.0.0.1:43123");
const MAIN_PAGE = /^https?:\/\/tauri\.localhost\/(index\.html)?([?#].*)?$/;

/** One page behind a debugging port, by its address. */
class Page {
  constructor(name, address, pattern) {
    this.name = name;
    this.address = address;
    this.pattern = pattern;
    this.id = 0;
    this.waiting = new Map();
  }

  async open(tries = 120) {
    let target;
    for (let at = 0; at < tries && target === undefined; at += 1) {
      try {
        const list = await (await fetch(`http://${this.address}/json/list`)).json();
        target = list.find((entry) => entry.type === "page" && this.pattern.test(entry.url));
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

  close() {
    this.socket?.close();
  }
}

class Copy extends Page {
  constructor(name, address, player) {
    super(name, address, MAIN_PAGE);
    this.player = player;
  }

  async open() {
    await super.open();
    for (let tries = 0; tries < 180; tries += 1) {
      const ready = "typeof window.__TAURI_INTERNALS__?.invoke === 'function' && !location.pathname.includes('splash')";
      if (await this.value(ready)) return;
      await sleep(500);
    }
    throw new Error(`${this.name}: the page never got the shell`);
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

const copies = [
  new Copy("Host", addresses[0], "youtube_music"),
  new Copy("Spotify guest", addresses[1], "spotify"),
  new Copy("TIDAL guest", addresses[2], "tidal"),
];
const [host, ...guests] = copies;
const result = { steps: [], matches: [], adverts: [], followers: null, failed: null };
const began = Date.now();
const step = async (what, work) => {
  const at = Date.now();
  const value = await work();
  result.steps.push({ what, ms: Date.now() - at, value: value ?? null });
  console.log(`ok   ${what} (${Date.now() - at} ms)`);
  return value;
};

let lastAds = "";
async function until(copy, what, test, ms = 60_000) {
  const stop = Date.now() + ms;
  let last = null;
  while (Date.now() < stop) {
    last = await copy.view();
    const ads = JSON.stringify(last?.adverts ?? []);
    if (copy === host && ads !== lastAds) {
      lastAds = ads;
      result.adverts.push({ at_ms: Date.now() - began, adverts: last?.adverts ?? [] });
    }
    if (last !== null && test(last)) return last;
    await sleep(400);
  }
  throw new Error(`${copy.name}: never saw ${what} (state ${last?.playback?.timeline?.state}, failure ${last?.playback?.failure})`);
}

/** The YouTube Music page's own player, muted and at 0, or put back as it was. */
const page = new Page("YouTube Music", youtube, /^https:\/\/music\.youtube\.com\//);
let before = null;
async function quiet() {
  await page.open(60);
  // The player is made a moment after the page; nothing plays before a load.
  for (let tries = 0; tries < 60; tries += 1) {
    if (await page.value(`typeof document.getElementById("movie_player")?.mute === "function"`)) break;
    await sleep(500);
  }
  before = await page.value(`(() => { const p = document.getElementById("movie_player");
    const was = { muted: p.isMuted(), volume: p.getVolume() }; p.mute(); p.setVolume(0); return was; })()`);
}
async function putBack() {
  if (before === null) return;
  await page.value(`(() => { const p = document.getElementById("movie_player"); p.pauseVideo();
    p.setVolume(${Number(before.volume)}); if (!${before.muted}) p.unMute(); return true; })()`);
}

await mkdir(out, { recursive: true });
try {
  await step("the three pages are up", () => Promise.all(copies.map((copy) => copy.open())));
  await step("the host opens YouTube Music, and it is muted at once", async () => {
    const open = (statuses) => statuses.find((status) => status.player === "youtube_music")?.direct === true;
    if (!open(await host.invoke("player_status"))) await host.invoke("open_player", { player: "youtube_music" });
    const stop = Date.now() + 60_000;
    while (!open(await host.invoke("player_status"))) {
      if (Date.now() > stop) throw new Error("the window did not come up with its port");
      await sleep(500);
    }
    await quiet();
    return before;
  });
  await step("each guest's copy sees its player with its port", async () => {
    const seen = {};
    for (const guest of guests) {
      const statuses = await guest.invoke("player_status");
      const status = statuses.find((entry) => entry.player === guest.player);
      if (status?.direct !== true) throw new Error(`${guest.name}: ${JSON.stringify(status)}`);
      seen[guest.player] = status;
    }
    return seen;
  });
  await step("the host creates a Pod on YouTube Music", async () => {
    await host.invoke("pod_create", { player: "youtube_music", name: "Host", hue: 20 });
    await until(host, "an open Pod", (view) => view.stage === "open" && view.invitation?.link != null);
  });
  for (const [at, guest] of guests.entries()) {
    await step(`${guest.name} joins`, async () => {
      const link = (await until(host, "a link", (view) => view.invitation?.link != null)).invitation.link;
      await guest.invoke("pod_join", { player: guest.player, name: guest.name, hue: 90 + 120 * at, invitation: link });
      const stop = Date.now() + 60_000;
      while (Date.now() < stop) {
        const view = await host.view();
        if (view?.asking != null) await host.invoke("pod_command", { command: { do: "answer", admit: true } });
        if (view?.guests.length === at + 1) break;
        await sleep(400);
      }
      await until(guest, "itself in the Pod", (view) => view.stage === "open");
    });
  }
  const tracks = await step(`the host searches YouTube Music for "${query}"`, async () => {
    const hits = await host.invoke("track_search", { query });
    if (!Array.isArray(hits) || hits.length < 3) throw new Error(`${hits?.length ?? 0} hits`);
    return hits.slice(0, 3).map((hit) => hit.track);
  });
  const first = await step("three tracks are added and the first plays on all three", async () => {
    await host.invoke("pod_command", { command: { do: "add", tracks, place: { at: "end" } } });
    const playing = (view) => view.playback.timeline.state === "playing" && view.queue.current !== null;
    const views = await Promise.all(copies.map((copy) => until(copy, "playing", playing, 180_000)));
    for (const copy of copies) await copy.picture(`${copy.player}-playing.png`);
    return views.map((view) => view.queue.current.track.title);
  });
  await step("each side's match for the tracks", async () => {
    const view = await host.view();
    const items = [view.queue.current, ...view.queue.upcoming].filter(Boolean);
    result.matches = items.map((item) => ({
      title: item.track.title,
      refs: item.track.refs,
      availability: item.availability.slice(0, 3),
    }));
    return result.matches;
  });
  await sleep(3000);
  await step(`every follower is read for ${listenSeconds} s`, async () => {
    const readings = copies.map(() => []);
    const last = [];
    const stop = Date.now() + listenSeconds * 1000;
    while (Date.now() < stop) {
      const now = await Promise.all(copies.map((copy) => copy.invoke("pod_telemetry")));
      now.forEach((reading, at) => {
        if (reading?.mine?.error_ms != null) readings[at].push(reading.mine.error_ms);
        last[at] = reading;
      });
      await sleep(500);
    }
    result.followers = copies.map((copy, at) => {
      const sorted = [...readings[at]].sort((a, b) => a - b);
      return {
        name: copy.name,
        samples: sorted.length,
        median_ms: sorted.length ? sorted[Math.floor(sorted.length / 2)] : null,
        min_ms: sorted[0] ?? null,
        max_ms: sorted.at(-1) ?? null,
        lock: last[at]?.mine?.lock ?? null,
        corrections: last[at]?.mine?.corrections ?? null,
      };
    });
    return result.followers;
  });
  await step("a skip plays the next track on all three", async () => {
    await host.invoke("pod_command", { command: { do: "next" } });
    const next = (view) => view.playback.timeline.state === "playing" && view.queue.current?.track.title !== first[0];
    const views = await Promise.all(copies.map((copy) => until(copy, "the next track", next, 180_000)));
    return views.map((view) => view.queue.current.track.title);
  });
  await step("a pause holds all three", async () => {
    await host.invoke("pod_command", { command: { do: "pause" } });
    await Promise.all(copies.map((copy) => until(copy, "paused", (view) => view.playback.timeline.state === "paused")));
  });
} catch (error) {
  result.failed = String(error?.message ?? error);
  console.error(`FAIL ${result.failed}`);
  for (const copy of copies) await copy.picture(`${copy.player}-failed.png`).catch(() => {});
  await host.invoke("pod_command", { command: { do: "pause" } }).catch(() => {});
}
await putBack().catch((error) => console.error(`could not put YouTube Music back: ${error.message}`));
await writeFile(path.join(out, "result.json"), JSON.stringify(result, null, 2));
console.log(JSON.stringify({ matches: result.matches, adverts: result.adverts, followers: result.followers, failed: result.failed }, null, 2));
for (const copy of copies) copy.close();
page.close();
process.exit(result.failed === null ? 0 : 1);

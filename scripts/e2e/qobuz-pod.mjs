// <wtl> project: orca | file: scripts/e2e/qobuz-pod.mjs | author: watchthelight </wtl>
// A Pod of two copies of the real program on one computer: the host on Qobuz, the guest on
// Spotify (docs/decisions/0021-qobuz-through-its-page.md). The host's tracks are Qobuz's and the
// guest's copy finds them in Spotify's catalog; then the guest adds a track of Spotify's and the
// host's copy finds it in Qobuz's. So this is the test of matching in both directions.
//
//   node scripts/e2e/qobuz-pod.mjs <host:port>,<guest:port>
//      [--artist "C418"] [--guest-query "C418 Wet Hands"] [--listen 20] [--out dir]
//      [--host-player qobuz] [--guest-player spotify] [--muted]
//
// With --host-player and --guest-player the same steps run for any two players, as
// `--host-player apple_music --guest-player qobuz` for Apple Music's web player
// (docs/decisions/0023-apple-music-through-its-page.md). With --muted each copy mutes its own
// player for the Pod as its first command, through Orca's own mute.
//
// The copies are debug builds with the pages inside and the real attach scripts, started with
// ORCA_DEV_MANY=1, ORCA_DEV_ACCOUNTS=off and their own ORCA_DEV_DEBUG_PORT and data folders.
// Both players have to run with their ports already. This script makes both play. It does not
// touch their sound: set each player's own volume to 0 and mute both first (CLAUDE.md, the
// volume rule), and put the volume, the track and the position back afterwards. A load
// replaces Qobuz's play queue.
//
// Steps: a Pod on Qobuz, the guest joins on Spotify; the host searches Qobuz, asks the Pod who
// has the first three tracks before any is queued (docs/decisions/0022), and adds them; both copies are read until both play the same item, with the guest's match for each;
// both followers are read for --listen seconds; a seek; a skip; the guest searches Spotify and
// adds one track, and the host's match for it is read; a pause. result.json and pictures of the
// two pages go to --out (default target/e2e/qobuz-pod).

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
  console.error("usage: node scripts/e2e/qobuz-pod.mjs <host:port>,<guest:port> [--host-player qobuz] [--guest-player spotify]");
  process.exit(2);
}
const out = option("out", path.join("target", "e2e", "qobuz-pod"));
const artist = option("artist", "C418");
const guestQuery = option("guest-query", "C418 Wet Hands");
const listenSeconds = Number(option("listen", "20"));
const hostPlayer = option("host-player", "qobuz");
const guestPlayer = option("guest-player", "spotify");
const muted = args.includes("--muted");
const NAMES = { spotify: "Spotify", tidal: "TIDAL", youtube_music: "YouTube Music", qobuz: "Qobuz", apple_music: "Apple Music", soundcloud: "SoundCloud" };
const hostName = NAMES[hostPlayer] ?? hostPlayer;
const guestName = NAMES[guestPlayer] ?? guestPlayer;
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

const copies = [new Copy("Host", addresses[0], hostPlayer), new Copy(`${guestName} guest`, addresses[1], guestPlayer)];
const [host, guest] = copies;
const result = { steps: [], matches: [], followers: null, failed: null };
const step = async (what, work) => {
  const at = Date.now();
  const value = await work();
  result.steps.push({ what, ms: Date.now() - at, value: value ?? null });
  console.log(`ok   ${what} (${Date.now() - at} ms)`);
  return value;
};

async function until(copy, what, test, ms = 60_000) {
  const stop = Date.now() + ms;
  let last = null;
  while (Date.now() < stop) {
    last = await copy.view();
    if (last !== null && test(last)) return last;
    await sleep(400);
  }
  throw new Error(`${copy.name}: never saw ${what} (state ${last?.playback?.timeline?.state}, failure ${last?.playback?.failure})`);
}

/** Every item of the queue with where each side found it. */
const matchesOf = (view) =>
  [view.queue.current, ...view.queue.upcoming].filter(Boolean).map((item) => ({
    title: item.track.title,
    isrc: item.track.isrc ?? null,
    refs: item.track.refs,
    availability: item.availability.slice(0, 2),
  }));

await mkdir(out, { recursive: true });
try {
  await step("the two pages are up", () => Promise.all(copies.map((copy) => copy.open())));
  await step("each copy sees its player with its port", async () => {
    const seen = {};
    for (const copy of copies) {
      const statuses = await copy.invoke("player_status");
      const status = statuses.find((entry) => entry.player === copy.player);
      if (status?.direct !== true) throw new Error(`${copy.name}: ${JSON.stringify(status)}`);
      seen[copy.player] = status;
    }
    return seen;
  });
  await step(`the host creates a Pod on ${hostName}`, async () => {
    await host.invoke("pod_create", { player: hostPlayer, name: "Host", hue: 250 });
    await until(host, "an open Pod", (view) => view.stage === "open" && view.invitation?.link != null);
  });
  await step(`the guest joins on ${guestName}`, async () => {
    const link = (await until(host, "a link", (view) => view.invitation?.link != null)).invitation.link;
    await guest.invoke("pod_join", { player: guestPlayer, name: "Guest", hue: 130, invitation: link });
    const stop = Date.now() + 60_000;
    while (Date.now() < stop) {
      const view = await host.view();
      if (view?.asking != null) await host.invoke("pod_command", { command: { do: "answer", admit: true } });
      if (view?.guests.length === 1) break;
      await sleep(400);
    }
    await until(guest, "itself in the Pod", (view) => view.stage === "open");
  });
  if (muted) {
    await step("each copy mutes its own player", async () => {
      for (const copy of copies) await copy.invoke("pod_command", { command: { do: "mute", muted: true } });
      const views = await Promise.all(copies.map((copy) => until(copy, "its mute", (view) => view.player?.muted === true, 15_000)));
      return views.length;
    });
  }
  const tracks = await step(`the host searches ${hostName} for "${artist}"`, async () => {
    const hits = await host.invoke("track_search", { query: artist });
    const own = (Array.isArray(hits) ? hits : []).filter((hit) => hit.track.artists.includes(artist));
    if (own.length < 3) throw new Error(`${own.length} tracks by ${artist} among ${hits?.length ?? 0} hits`);
    return own.slice(0, 3).map((hit) => hit.track);
  });
  await step("before any is queued, both sides say whether they have the three tracks", async () => {
    await host.invoke("pod_command", { command: { do: "ask", tracks } });
    const answered = (view) => (view.who_has?.answers ?? []).length === 2;
    const view = await until(host, "both answers to the question", answered, 60_000);
    await host.invoke("pod_command", { command: { do: "ask", tracks: [] } });
    result.asked = view.who_has.answers;
    return result.asked;
  });
  const first = await step("three tracks are added and the first plays on both", async () => {
    await host.invoke("pod_command", { command: { do: "add", tracks, place: { at: "end" } } });
    const playing = (view) => view.playback.timeline.state === "playing" && view.queue.current !== null;
    const views = await Promise.all(copies.map((copy) => until(copy, "playing", playing, 120_000)));
    for (const copy of copies) await copy.picture(`${copy.player}-playing.png`);
    return views.map((view) => view.queue.current.track.title);
  });
  await step(`the guest's match for ${hostName}'s tracks`, async () => {
    result.matches = matchesOf(await host.view());
    return result.matches;
  });
  await sleep(3000);
  await step(`both followers are read for ${listenSeconds} s`, async () => {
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
  await step("a seek to 1:30 is followed by both", async () => {
    await host.invoke("pod_command", { command: { do: "seek", position_ms: 90_000 } });
    const stop = Date.now() + 60_000;
    let at = [];
    while (Date.now() < stop) {
      const now = await Promise.all(copies.map((copy) => copy.invoke("pod_telemetry")));
      at = now.map((reading) => reading?.mine?.position_ms ?? null);
      if (at.every((ms) => typeof ms === "number" && ms >= 89_000 && ms < 110_000)) return at;
      await sleep(400);
    }
    throw new Error(`the seek was not followed: positions ${JSON.stringify(at)}`);
  });
  await step("a skip plays the next track on both", async () => {
    await host.invoke("pod_command", { command: { do: "next" } });
    const next = (view) => view.playback.timeline.state === "playing" && view.queue.current?.track.title !== first[0];
    const views = await Promise.all(copies.map((copy) => until(copy, "the next track", next, 120_000)));
    return views.map((view) => view.queue.current.track.title);
  });
  await step(`the guest searches ${guestName} for "${guestQuery}" and adds the first track`, async () => {
    const hits = await guest.invoke("track_search", { query: guestQuery });
    if (!Array.isArray(hits) || hits.length === 0) throw new Error("no hits");
    const track = hits[0].track;
    await guest.invoke("pod_command", { command: { do: "add", tracks: [track], place: { at: "end" } } });
    const settled = (view) => {
      const item = view.queue.upcoming.find((one) => one.track.title === track.title);
      // The list has a place for every seat of the Pod; the first two are the host and the guest.
      return item !== undefined && item.availability.slice(0, 2).every((one) => one.state !== "pending");
    };
    const view = await until(host, "the guest's track with every side's answer", settled, 60_000);
    const item = view.queue.upcoming.find((one) => one.track.title === track.title);
    const found = { title: item.track.title, isrc: item.track.isrc ?? null, refs: item.track.refs, availability: item.availability.slice(0, 2) };
    result.matches.push(found);
    return found;
  });
  await step("a pause holds both", async () => {
    await host.invoke("pod_command", { command: { do: "pause" } });
    await Promise.all(copies.map((copy) => until(copy, "paused", (view) => view.playback.timeline.state === "paused")));
    for (const copy of copies) await copy.picture(`${copy.player}-paused.png`);
  });
} catch (error) {
  result.failed = String(error?.message ?? error);
  console.error(`FAIL ${result.failed}`);
  for (const copy of copies) await copy.picture(`${copy.player}-failed.png`).catch(() => {});
  await host.invoke("pod_command", { command: { do: "pause" } }).catch(() => {});
}
await writeFile(path.join(out, "result.json"), JSON.stringify(result, null, 2));
console.log(JSON.stringify({ asked: result.asked ?? null, matches: result.matches, followers: result.followers, failed: result.failed }, null, 2));
for (const copy of copies) copy.close();
process.exit(result.failed === null ? 0 : 1);

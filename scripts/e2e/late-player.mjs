// <wtl> project: orca | file: scripts/e2e/late-player.mjs | author: watchthelight </wtl>
// A Pod of two copies of the real program on one computer, where the guest's player is closed
// when a track is added and is started afterwards. It is the owner's report of 2026-12-15 played
// through on real players: a track stood as "Track unavailable" for a guest whose player was
// still starting (docs/evidence/e2e/lookup-while-starting.md).
//
//   node scripts/e2e/late-player.mjs <host:port>,<guest:port>
//      [--host-player youtube_music] [--guest-player spotify]
//      [--query "Twinklestar Snail's House"] [--title Twinklestar] [--out dir]
//
// The copies are debug builds with the pages inside and the real attach scripts, started with
// ORCA_DEV_MANY=1, ORCA_DEV_ACCOUNTS=off and their own ORCA_DEV_DEBUG_PORT and data folders.
// The guest's player has to be closed before the run. This script makes both players play.
// A player that is closed cannot be made silent from outside: it has no entry in the mixer to
// mute, and a volume of 0 set before it was closed by force was not kept (the first run of
// this script on 2026-12-15 was heard for about four seconds). So the guest's copy holds
// Orca's own mute before it starts its player, which mutes the player's sound as soon as
// Windows lists it, and the script reads the mixer while the track plays. A YouTube Music host
// is muted and set to 0 through its own page here and put back at the end; any other host
// player has to be made silent first (CLAUDE.md, the volume rule).
//
// Steps: the host's player is opened if it is not; a Pod, the guest joins with its player
// closed; the host searches and adds the track; the guest's answer for it is read for ten
// seconds (it must never be "unavailable"); the guest's copy starts its player; the answer is
// read until it is a match; both play the track; a pause. result.json and pictures of the two
// pages go to --out (default target/e2e/late-player).

import { execFile } from "node:child_process";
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
  console.error("usage: node scripts/e2e/late-player.mjs <host:port>,<guest:port>");
  process.exit(2);
}
const out = option("out", path.join("target", "e2e", "late-player"));
const hostPlayer = option("host-player", "youtube_music");
const guestPlayer = option("guest-player", "spotify");
const query = option("query", "Twinklestar Snail's House");
const title = option("title", "Twinklestar");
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

const copies = [new Copy("Host", addresses[0], hostPlayer), new Copy("Guest", addresses[1], guestPlayer)];
const [host, guest] = copies;
const result = { steps: [], answers: [], failed: null };
const began = Date.now();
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

/** The mixer entries of a program, as scripts/probes/app-audio.ps1 prints them. */
const mixer = (program) =>
  new Promise((resolve) => {
    const probe = path.join("scripts", "probes", "app-audio.ps1");
    execFile("powershell.exe", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", probe, "-ProcessName", program, "-AllDevices"],
      (error, stdout) => resolve(String(stdout ?? "").trim().split(/\r?\n/).filter((line) => line.includes("muted="))));
  });
const programs = { spotify: "Spotify", tidal: "TIDALPlayer", qobuz: "Qobuz" };

const statusOf = async (copy) => (await copy.invoke("player_status")).find((entry) => entry.player === copy.player);

/** The guest's answer for the track, as the host's copy and the guest's own copy show it. */
async function answer() {
  const read = async (copy) => {
    const view = await copy.view();
    const item = [view.queue.current, ...view.queue.upcoming].filter(Boolean).find((one) => one.track.title === title);
    return item?.availability?.[1]?.state ?? null;
  };
  const [atHost, atGuest] = await Promise.all([read(host), read(guest)]);
  const last = result.answers.at(-1);
  if (last === undefined || last.host !== atHost || last.guest !== atGuest) {
    result.answers.push({ at_ms: Date.now() - began, host: atHost, guest: atGuest });
  }
  return { host: atHost, guest: atGuest };
}

/** The YouTube Music page's own player, muted and at 0, or put back as it was. */
const page = new Page("YouTube Music", "127.0.0.1:43123", /^https:\/\/music\.youtube\.com\//);
let before = null;
async function quiet() {
  await page.open(60);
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
  await step("the two pages are up", () => Promise.all(copies.map((copy) => copy.open())));
  await step("the host's player is open with its port", async () => {
    if ((await statusOf(host))?.direct !== true) await host.invoke("open_player", { player: hostPlayer });
    const stop = Date.now() + 60_000;
    while ((await statusOf(host))?.direct !== true) {
      if (Date.now() > stop) throw new Error("the host's player did not come up with its port");
      await sleep(500);
    }
    if (hostPlayer === "youtube_music") await quiet();
    return before;
  });
  await step("the guest's player is closed", async () => {
    const status = await statusOf(guest);
    if (status?.presence !== "not_running") throw new Error(`close it first: ${JSON.stringify(status)}`);
    return status;
  });
  await step("a Pod, and the guest joins with its player closed", async () => {
    await host.invoke("pod_create", { player: hostPlayer, name: "Host", hue: 20 });
    const link = (await until(host, "a link", (view) => view.stage === "open" && view.invitation?.link != null)).invitation.link;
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
  const track = await step(`the host searches for "${query}" and adds "${title}"`, async () => {
    const hits = await host.invoke("track_search", { query });
    const hit = (Array.isArray(hits) ? hits : []).find((one) => one.track.title === title);
    if (hit === undefined) throw new Error(`"${title}" is not among ${hits?.length ?? 0} hits`);
    await host.invoke("pod_command", { command: { do: "add", tracks: [hit.track], place: { at: "end" } } });
    return { title: hit.track.title, artists: hit.track.artists, refs: hit.track.refs, duration_ms: hit.track.duration_ms };
  });
  await step("for ten seconds the guest's answer is never that the track is unavailable", async () => {
    const stop = Date.now() + 10_000;
    const seen = new Set();
    while (Date.now() < stop) {
      const now = await answer();
      seen.add(`${now.host}/${now.guest}`);
      if (now.host === "unavailable" || now.guest === "unavailable") throw new Error("the track was called unavailable");
      await sleep(400);
    }
    return [...seen];
  });
  await step("the guest holds Orca's own mute for its player", async () => {
    await guest.invoke("pod_command", { command: { do: "mute", muted: true } });
  });
  await step("the guest's copy starts its player, and the track is found", async () => {
    await guest.invoke("open_player", { player: guestPlayer });
    const stop = Date.now() + 120_000;
    while (Date.now() < stop) {
      const now = await answer();
      if (now.host === "unavailable" || now.guest === "unavailable") throw new Error("the track was called unavailable");
      if (now.host === "matched" && now.guest === "matched") return now;
      await sleep(400);
    }
    throw new Error(`the track was not found in two minutes: ${JSON.stringify(result.answers.at(-1))}`);
  });
  await step("both play it", async () => {
    const playing = (view) => view.playback.timeline.state === "playing" && view.queue.current?.track.title === title;
    const views = await Promise.all(copies.map((copy) => until(copy, "playing", playing, 240_000)));
    await sleep(4000);
    const heard = programs[guestPlayer] === undefined ? [] : await mixer(programs[guestPlayer]);
    if (heard.some((line) => !line.includes("muted=True"))) {
      await host.invoke("pod_command", { command: { do: "pause" } });
      throw new Error(`the guest's player is not muted: ${heard.join("; ")}`);
    }
    const readings = await Promise.all(copies.map((copy) => copy.invoke("pod_telemetry")));
    for (const copy of copies) await copy.picture(`${copy.player}-playing.png`);
    return {
      refs: views[0].queue.current.track.refs,
      guest_mixer: heard,
      followers: readings.map((reading) => ({ player: reading?.mine?.player ?? null, error_ms: reading?.mine?.error_ms ?? null, lock: reading?.mine?.lock ?? null })),
    };
  });
  await step("a pause holds both", async () => {
    await host.invoke("pod_command", { command: { do: "pause" } });
    await Promise.all(copies.map((copy) => until(copy, "paused", (view) => view.playback.timeline.state === "paused")));
  });
  await step("the guest takes its mute off again, with everything paused", async () => {
    await guest.invoke("pod_command", { command: { do: "mute", muted: false } });
  });
  result.track = track;
} catch (error) {
  result.failed = String(error?.message ?? error);
  console.error(`FAIL ${result.failed}`);
  for (const copy of copies) await copy.picture(`${copy.player}-failed.png`).catch(() => {});
  await host.invoke("pod_command", { command: { do: "pause" } }).catch(() => {});
}
await putBack().catch((error) => console.error(`could not put YouTube Music back: ${error.message}`));
await writeFile(path.join(out, "result.json"), JSON.stringify(result, null, 2));
console.log(JSON.stringify({ answers: result.answers, failed: result.failed }, null, 2));
for (const copy of copies) copy.close();
if (before !== null) page.close();
process.exit(result.failed === null ? 0 : 1);

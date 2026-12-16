// <wtl> project: orca | file: scripts/e2e/who-has-timing.mjs | author: watchthelight </wtl>
// Times "who has this track" between copies of the real program on one computer: how long
// after the question each seat's answer for each track is at the asker
// (docs/decisions/0022-who-has-a-track-before-it-is-queued.md).
//
//   node scripts/e2e/who-has-timing.mjs <host:port>,<guest:port>[,<guest:port>...]
//      --players apple_music,spotify,tidal --query "C418" [--query "Snail's House" ...]
//      [--wait 30] [--out file.json]
//
// The copies are debug builds with the pages inside and the real attach scripts, started with
// ORCA_DEV_MANY=1, ORCA_DEV_ACCOUNTS=off and their own ORCA_DEV_DEBUG_PORT and data folders.
// The first copy makes a Pod on the first player and the others join on theirs. Nothing is
// queued, loaded or played: the host searches its own catalog for each --query, asks the Pod
// about the first ten rows the way Add tracks does, and the host's view of the Pod is read
// every 20 ms until every seat has said yes or no for every track, or --wait seconds are
// over. A track that was asked about is answered from memory the next time, so every --query
// should give other tracks.
//
// It prints, for each query and seat, the milliseconds from the question to the first answer
// that says something, to the answer for the middle track and to the last one, what was
// answered, and how many answers came for the seat.

import { writeFile } from "node:fs/promises";
import { setTimeout as sleep } from "node:timers/promises";

const args = process.argv.slice(2);
const options = (name) => args.flatMap((arg, at) => (arg === `--${name}` ? [args[at + 1]] : []));
const option = (name, fallback) => options(name)[0] ?? fallback;
const addresses = (args[0] ?? "").split(",").filter(Boolean);
const players = option("players", "").split(",").filter(Boolean);
const queries = options("query");
if (addresses.length < 2 || players.length !== addresses.length || queries.length === 0) {
  console.error('usage: node scripts/e2e/who-has-timing.mjs <host:port>,<guest:port>[,...] --players a,b[,...] --query "text" [--query ...]');
  process.exit(2);
}
const waitMs = Number(option("wait", "30")) * 1000;
const out = option("out", "");
const MAIN_PAGE = /^https?:\/\/tauri\.localhost\/(index\.html)?([?#].*)?$/;

/** One copy's page behind its debugging port. */
class Copy {
  constructor(name, address, player) {
    this.name = name;
    this.address = address;
    this.player = player;
    this.id = 0;
    this.waiting = new Map();
  }

  async open() {
    let target;
    for (let at = 0; at < 120 && target === undefined; at += 1) {
      try {
        const list = await (await fetch(`http://${this.address}/json/list`)).json();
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
      if (await this.value("typeof window.__TAURI_INTERNALS__?.invoke === 'function' && !location.pathname.includes('splash')")) return;
      await sleep(500);
    }
    throw new Error(`${this.name}: the page never got the shell`);
  }

  value(expression) {
    this.id += 1;
    const id = this.id;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`${this.name}: no answer in 90 s`)), 90_000);
      this.waiting.set(id, (message) => {
        clearTimeout(timer);
        this.waiting.delete(id);
        const thrown = message.result?.exceptionDetails?.exception;
        if (message.error) reject(new Error(`${this.name}: ${message.error.message}`));
        else if (thrown !== undefined) reject(new Error(`${this.name}: ${thrown.description ?? JSON.stringify(thrown.value)}`));
        else resolve(message.result.result.value);
      });
      this.socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
    });
  }

  invoke(command, payload = {}) {
    return this.value(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(payload)})`);
  }

  view() {
    return this.invoke("pod_view");
  }
}

const copies = addresses.map((address, at) => new Copy(at === 0 ? "Host" : `Guest ${at}`, address, players[at]));
const [host, ...guests] = copies;
const result = { players, runs: [], failed: null };

async function until(copy, what, test, ms = 60_000) {
  const stop = Date.now() + ms;
  while (Date.now() < stop) {
    const view = await copy.view();
    if (view !== null && test(view)) return view;
    await sleep(300);
  }
  throw new Error(`${copy.name}: never saw ${what}`);
}

try {
  await Promise.all(copies.map((copy) => copy.open()));
  await host.invoke("pod_create", { player: host.player, name: "Host", hue: 250 });
  for (const [at, guest] of guests.entries()) {
    // An invitation is for one seat: the next guest gets the next one.
    const link = (await until(host, "a link", (view) => view.invitation?.link != null)).invitation.link;
    await guest.invoke("pod_join", { player: guest.player, name: `Guest ${at + 1}`, hue: 130 + at * 40, invitation: link });
    const stop = Date.now() + 60_000;
    while (Date.now() < stop) {
      const view = await host.view();
      if (view?.asking != null) await host.invoke("pod_command", { command: { do: "answer", admit: true } });
      if (view?.guests.length === at + 1) break;
      await sleep(300);
    }
    await until(guest, "itself in the Pod", (view) => view.stage === "open");
  }
  const seats = (await host.view()).guests.length + 1;
  if (seats !== copies.length) throw new Error(`${seats} seats for ${copies.length} copies`);
  console.log(`a Pod of ${seats}: ${players.join(", ")}`);

  for (const query of queries) {
    const hits = await host.invoke("track_search", { query });
    const tracks = (Array.isArray(hits) ? hits : []).slice(0, 10).map((hit) => hit.track);
    if (tracks.length === 0) throw new Error(`no rows for "${query}"`);
    const coded = tracks.filter((track) => track.isrc != null).length;
    /** Per seat: when each track's answer came, how many different answers were seen. */
    const seen = new Map();
    const asked = performance.now();
    await host.invoke("pod_command", { command: { do: "ask", tracks } });
    const sent = Math.round(performance.now() - asked);
    let done = false;
    while (!done && performance.now() - asked < waitMs) {
      const view = await host.view();
      const at = Math.round(performance.now() - asked);
      for (const answer of view?.who_has?.answers ?? []) {
        const seat = seen.get(answer.who) ?? { when: tracks.map(() => null), found: tracks.map(() => "pending"), answers: 0, last: "" };
        const text = answer.found.join(",");
        if (text !== seat.last) {
          seat.answers += 1;
          seat.last = text;
        }
        answer.found.forEach((state, track) => {
          if (state !== "pending" && seat.when[track] === null) {
            seat.when[track] = at;
            seat.found[track] = state;
          }
        });
        seen.set(answer.who, seat);
      }
      done = seen.size === seats && [...seen.values()].every((seat) => seat.when.every((when) => when !== null));
      if (!done) await sleep(20);
    }
    await host.invoke("pod_command", { command: { do: "ask", tracks: [] } });
    const run = { query, tracks: tracks.length, with_isrc: coded, command_ms: sent, complete: done, seats: [] };
    for (let who = 0; who < seats; who += 1) {
      const seat = seen.get(who);
      const known = (seat?.when ?? []).filter((when) => when !== null).sort((a, b) => a - b);
      const count = (state) => (seat?.found ?? []).filter((one) => one === state).length;
      run.seats.push({
        who,
        player: players[who],
        answers: seat?.answers ?? 0,
        first_ms: known[0] ?? null,
        middle_ms: known[Math.floor(known.length / 2)] ?? null,
        last_ms: known.at(-1) ?? null,
        matched: count("matched"),
        alternative: count("alternative"),
        unavailable: count("unavailable"),
        not_known: tracks.length - known.length,
      });
    }
    run.all_ms = done ? Math.max(...run.seats.map((seat) => seat.last_ms)) : null;
    result.runs.push(run);
    console.log(`"${query}": ${run.tracks} tracks, ${coded} with a code; every mark after ${run.all_ms ?? `more than ${waitMs}`} ms`);
    for (const seat of run.seats) {
      console.log(
        `  ${seat.player.padEnd(13)} first ${String(seat.first_ms).padStart(6)} ms, middle ${String(seat.middle_ms).padStart(6)} ms, last ${String(seat.last_ms).padStart(6)} ms; ` +
          `${seat.matched} yes, ${seat.alternative} other, ${seat.unavailable} no, ${seat.not_known} not known; ${seat.answers} answers`,
      );
    }
    await sleep(1500);
  }
} catch (error) {
  result.failed = String(error?.message ?? error);
  console.error(`FAIL ${result.failed}`);
}
if (out !== "") await writeFile(out, JSON.stringify(result, null, 2));
for (const copy of copies) copy.socket?.close();
process.exit(result.failed === null ? 0 : 1);

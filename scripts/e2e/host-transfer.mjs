// <wtl> project: orca | file: scripts/e2e/host-transfer.mjs | author: watchthelight </wtl>
// Hands a Pod from its host to a guest and back, between copies of the real program on one
// computer, over the real transport (docs/decisions/0024-handing-the-pod-to-a-guest.md).
//
//   node scripts/e2e/host-transfer.mjs <host:port>,<guest:port>,<guest:port>
//      [--players spotify,spotify,spotify] [--queries "A distant horizon,Blue hour,Weightless"]
//      [--out file.json]
//
// The copies are debug builds started with ORCA_DEV_MANY=1, ORCA_DEV_ACCOUNTS=off, their own
// ORCA_DEV_DEBUG_PORT and data folders, and for a run without sound ORCA_DEV_PLAYER=sim, which
// puts the simulated player in the place of whichever one is named. With real players the
// copies play: the volume rule of CLAUDE.md applies then. The queries are searched in the
// host's catalog; the defaults are titles of the simulated one.
//
// What it does, and checks at every copy: a Pod of three with two tracks, the first playing.
// The host offers the Pod to the first guest, who says no: the host stays. The host offers
// again and the guest says yes: that copy is the host, the old host sits in its seat, the
// third keeps theirs, the same track plays on, the chat line and the tracks are still the old
// host's. The new host pauses and plays, the old host adds a track. Then the Pod is handed
// back. It prints how long each change of hands took, from the yes to every copy being in the
// Pod with the new host, and how far each copy's track position was from where that copy's
// own clock put it across the change.

import { writeFile } from "node:fs/promises";
import { setTimeout as sleep } from "node:timers/promises";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at === -1 ? fallback : args[at + 1];
};
const addresses = (args[0] ?? "").split(",").filter(Boolean);
const players = option("players", "spotify,spotify,spotify").split(",");
const queries = option("queries", "A distant horizon,Blue hour,Weightless").split(",");
if (addresses.length !== 3 || players.length !== 3) {
  console.error("usage: node scripts/e2e/host-transfer.mjs <host:port>,<guest:port>,<guest:port> [--players a,b,c]");
  process.exit(2);
}
const out = option("out", "");
const MAIN_PAGE = /^https?:\/\/(tauri\.localhost|localhost:1420)\/(index\.html)?([?#].*)?$/;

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

  command(command) {
    return this.invoke("pod_command", { command });
  }
}

const copies = addresses.map((address, at) => new Copy(["Bash", "Sam", "Ren"][at], address, players[at]));
const [bash, sam, ren] = copies;
const result = { players, steps: [], hands: [], failed: null };

async function until(copy, what, test, ms = 60_000) {
  const stop = Date.now() + ms;
  let last = null;
  while (Date.now() < stop) {
    last = await copy.view();
    if (last !== null && test(last)) return last;
    await sleep(100);
  }
  throw new Error(`${copy.name}: never saw ${what}; role ${last?.role}, stage ${last?.stage}, host ${last?.host?.name}, offer ${last?.offer}`);
}

async function step(name, work) {
  const started = performance.now();
  const value = await work();
  const ms = Math.round(performance.now() - started);
  result.steps.push({ name, ms });
  console.log(`ok   ${name} (${ms} ms)`);
  return value;
}

const here = (view) => view.guests.filter((guest) => guest.presence === "here").length;
const names = (view) => view.guests.map((guest) => `${guest.id}:${guest.name}`).sort().join(" ");
const playing = (view) => view.playback.timeline.state === "playing" && view.queue.current !== null;
/** How far a copy's track is from where its own clock puts it, between two of its views:
 *  the position went on by the time that passed on that copy's engine clock, or it did not. */
const off = (before, after) => Math.round(after.position_ms - before.position_ms - (after.now_ms - before.now_ms));

/** The Pod changes hands: from the yes to every copy in the Pod with the new host. */
async function hand(from, to, others, seat) {
  const before = await Promise.all(copies.map((copy) => copy.view()));
  const follow = async (copy) => {
    const mine = (await copy.invoke("pod_telemetry"))?.mine;
    return mine == null ? "none" : `${mine.lock}/${mine.player}/${mine.error_ms ?? "-"}`;
  };
  const locksBefore = await Promise.all(copies.map(follow));
  const title = before[0].queue.current?.track.title;
  const started = performance.now();
  await to.command({ do: "answer_offer", accept: true });
  const seen = await Promise.all([
    until(to, "itself as the host", (view) => view.role === "host" && view.you === 0 && here(view) === 2),
    until(from, "itself as a guest", (view) => view.role === "guest" && view.stage === "open" && view.host?.name === to.name && view.you === seat),
    ...others.map((copy) => until(copy, "the new host", (view) => view.stage === "open" && view.host?.name === to.name && here(view) === 2)),
  ]);
  const ms = Math.round(performance.now() - started);
  for (const view of seen) {
    if (!playing(view) || view.queue.current.track.title !== title) throw new Error(`the track did not play on: ${view.playback.timeline.state}, ${view.queue.current?.track.title}`);
    if (view.offer_past?.outcome !== "moved") throw new Error(`no word that the Pod moved: ${JSON.stringify(view.offer_past)}`);
  }
  // The track went on by the time that passed, on each copy's own clock.
  const jumps = seen.map((view, i) => off(before[copies.indexOf([to, from, ...others][i])], view));
  // And once the clocks have been measured against the new host's.
  await sleep(6000);
  const order = [to, from, ...others];
  const later = await Promise.all(order.map((copy) => copy.view()));
  const settled = later.map((view, i) => off(before[copies.indexOf(order[i])], view));
  const locks = await Promise.all(order.map(follow));
  result.hands.push({
    from: from.name,
    to: to.name,
    ms,
    order: order.map((copy) => copy.name),
    position_off_ms: jumps,
    position_off_after_6s_ms: settled,
    follow_before: Object.fromEntries(copies.map((copy, i) => [copy.name, locksBefore[i]])),
    follow_after_6s: locks,
  });
  console.log(`     ${from.name} to ${to.name}: everyone with the new host ${ms} ms after the yes`);
  console.log(`     positions off (${order.map((copy) => copy.name).join(", ")}): ${jumps.join(", ")} ms at once, ${settled.join(", ")} ms after 6 s`);
  console.log(`     lock/player/error ms before (${copies.map((copy) => copy.name).join(", ")}): ${locksBefore.join(", ")}; after 6 s (${order.map((copy) => copy.name).join(", ")}): ${locks.join(", ")}`);
  return seen;
}

try {
  await Promise.all(copies.map((copy) => copy.open()));
  await step("a Pod of three", async () => {
    await bash.invoke("pod_create", { player: bash.player, name: "Bash", hue: 24 });
    for (const [at, guest] of [sam, ren].entries()) {
      const link = (await until(bash, "a link", (view) => view.invitation?.link != null)).invitation.link;
      await guest.invoke("pod_join", { player: guest.player, name: guest.name, hue: 200 + at * 60, invitation: link });
      const stop = Date.now() + 60_000;
      while (Date.now() < stop) {
        const view = await bash.view();
        if (view?.asking != null) await bash.command({ do: "answer", admit: true });
        if (view?.guests.length === at + 1) break;
        await sleep(300);
      }
      await until(guest, "itself in the Pod", (view) => view.stage === "open");
    }
  });
  await step("two tracks, the first playing on all three, and a line of chat", async () => {
    const tracks = [];
    for (const query of queries.slice(0, 2)) {
      const hits = await bash.invoke("track_search", { query });
      if (!Array.isArray(hits) || hits.length === 0) throw new Error(`nothing found for "${query}"`);
      tracks.push(hits[0].track);
    }
    await bash.command({ do: "add", tracks, place: { at: "end" } });
    await Promise.all(copies.map((copy) => until(copy, "playing", playing, 120_000)));
    await bash.command({ do: "chat", text: "good night" });
    await sleep(4000);
  });
  await step("the host offers, the guest says no, the host stays", async () => {
    const view = await until(bash, "able to offer", (view) => view.can_offer === "yes");
    if (view.role !== "host") throw new Error("not the host");
    await bash.command({ do: "offer_host", to: 1 });
    await until(sam, "the offer", (view) => view.offer === 1 && view.can_host === true);
    await until(ren, "the offer", (view) => view.offer === 1);
    await sam.command({ do: "answer_offer", accept: false });
    const after = await until(bash, "the no", (view) => view.offer == null && view.offer_past?.outcome === "declined");
    if (after.role !== "host" || after.offer_past.name !== "Sam") throw new Error(JSON.stringify(after.offer_past));
  });
  const first = await step("the host offers again, the guest says yes, the Pod is the guest's", async () => {
    await bash.command({ do: "offer_host", to: 1 });
    await until(sam, "the offer", (view) => view.offer === 1);
    return hand(bash, sam, [ren], 1);
  });
  await step("the seats, the queue and the chat went with it", async () => {
    for (const view of first) {
      if (names(view) !== "1:Bash 2:Ren") throw new Error(`seats: ${names(view)}`);
      if (view.queue.current.added_by !== 1) throw new Error(`the track is seat ${view.queue.current.added_by}'s`);
      const said = (view.chat ?? []).map((line) => `${line.who}:${line.text}`).join("|");
      if (said !== "1:good night") throw new Error(`chat: ${said}`);
      if (view.queue.upcoming.length !== 1) throw new Error(`${view.queue.upcoming.length} upcoming`);
    }
  });
  await step("the new host pauses and plays, the old host adds a track, a new link is open", async () => {
    await sam.command({ do: "pause" });
    await Promise.all(copies.map((copy) => until(copy, "paused", (view) => view.playback.timeline.state === "paused")));
    await sam.command({ do: "play" });
    await Promise.all(copies.map((copy) => until(copy, "playing", playing)));
    const hits = await bash.invoke("track_search", { query: queries[2] ?? queries[0] });
    await bash.command({ do: "add", tracks: [hits[0].track], place: { at: "end" } });
    await Promise.all(copies.map((copy) => until(copy, "two upcoming", (view) => view.queue.upcoming.length === 2)));
    await until(sam, "a link", (view) => view.invitation?.link != null);
  });
  await step("and back: the new host offers, the old host says yes", async () => {
    await until(sam, "able to offer", (view) => view.can_offer === "yes");
    await sam.command({ do: "offer_host", to: 1 });
    await until(bash, "the offer", (view) => view.offer === 1 && view.can_host === true);
    const seen = await hand(sam, bash, [ren], 1);
    for (const view of seen) {
      if (names(view) !== "1:Sam 2:Ren") throw new Error(`seats: ${names(view)}`);
    }
  });
  await step("the Pod ends when its host ends it", async () => {
    await bash.command({ do: "leave" });
    await Promise.all([sam, ren].map((copy) => until(copy, "the end", (view) => view.stage === "over")));
  });
} catch (error) {
  result.failed = String(error?.message ?? error);
  console.error(`FAIL ${result.failed}`);
}
if (out !== "") await writeFile(out, JSON.stringify(result, null, 2));
for (const copy of copies) copy.socket?.close();
process.exit(result.failed === null ? 0 : 1);

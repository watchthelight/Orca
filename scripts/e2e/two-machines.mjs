// <wtl> project: orca | file: scripts/e2e/two-machines.mjs | author: watchthelight </wtl>
// A Pod between two computers, timed: when each side's player loads, starts, stops, seeks and
// changes track after one side asks for it, and how far each player then is from the Pod.
//
// This script starts nothing. Both copies of Orca run already, each a debug build with its
// pages inside (pnpm -C apps/desktop tauri build --debug --no-bundle) and with a debugging port
// on its own loopback address (ORCA_DEV_DEBUG_PORT). The far copy's port is brought here by
// the person who runs this, for example with ssh -L. The script asks both pages what the
// windows themselves ask the shell (pod_view, pod_telemetry), and sends the commands a click
// would send (pod_create, pod_join, pod_command, track_search). It touches no music player.
//
//   node scripts/e2e/two-machines.mjs --host-port 9431 --guest-port 9433 \
//       --host tidal --guest spotify \
//       --tracks "C418 Sweden=716HpbfSkMkU7TwQsJlhHT|C418 Dog=7yJFsHn1OOpV9Q7b0Uofd0"
//
// --tracks names two tracks: what the host types into its search, and after "=" the id of the
// same track on the guest's service. The guest's copy runs without a sign-in here, so it has no
// catalog to find a track in, and a listener at it would paste a link for each track. The script
// does that for it: for the first track while the host already plays it, which shows how a
// player joins a track that runs, and for the others while they wait in the queue, so that the
// changes of track are timed with both sides knowing their track. A guest that is signed in
// looks each track up in its catalog instead. That time is not in these numbers.
//
// Both players play for about a minute and a half. Turn both down first, and note what they
// held.
//
// Times are on this computer's clock, in milliseconds from the moment the request was sent. A
// reading of the far window arrives later than one of the near window, by about half of the
// round trip that is printed with the results. Each mark is the first reading that showed it,
// and readings are about 60 ms apart, so a mark can be late by one reading and by that half
// round trip. "Held on the Pod's position" is the follower's own word (locked): it has waited
// for the player to settle, read it several times and found it within the threshold. The
// errors are positions that the players report against the Pod's timeline. Nothing here
// listens to the sound. result.json goes to --out (default target/e2e/two-machines).

import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

function options(argv) {
  const set = {
    hostPort: 9431,
    guestPort: 9433,
    host: "tidal",
    guest: "spotify",
    tracks: [],
    out: path.join("target", "e2e", "two-machines"),
    listen: 12,
  };
  for (let index = 0; index < argv.length; index += 2) {
    const [name, value] = [argv[index], argv[index + 1]];
    if (value === undefined) throw new Error(`${name} needs a value`);
    if (name === "--host-port") set.hostPort = Number(value);
    else if (name === "--guest-port") set.guestPort = Number(value);
    else if (name === "--host") set.host = value;
    else if (name === "--guest") set.guest = value;
    else if (name === "--out") set.out = value;
    else if (name === "--listen") set.listen = Number(value);
    else if (name === "--tracks") {
      set.tracks = value.split("|").map((pair) => {
        const [query, id] = pair.split("=");
        return { query: query.trim(), id: (id ?? "").trim() };
      });
    } else throw new Error(`unknown option ${name}`);
  }
  if (set.tracks.length !== 2 || set.tracks.some((track) => track.id === "")) {
    throw new Error('--tracks wants two entries, each "search words=id on the guest\'s service"');
  }
  return set;
}

const set = options(process.argv.slice(2));

/** One window of Orca, reached through its debugging port. */
class Window {
  #socket;
  #next = 1;
  #waiting = new Map();

  constructor(side) {
    this.side = side;
  }

  async open(port) {
    const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = list.find((entry) => entry.type === "page");
    if (page === undefined) throw new Error(`${this.side}: no page behind port ${port}`);
    this.#socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      this.#socket.onopen = resolve;
      this.#socket.onerror = () => reject(new Error(`${this.side}: port ${port} refused`));
    });
    this.#socket.onmessage = (event) => {
      const message = JSON.parse(event.data);
      const waiting = this.#waiting.get(message.id);
      if (waiting === undefined) return;
      this.#waiting.delete(message.id);
      waiting(message);
    };
  }

  close() {
    this.#socket?.close();
  }

  async #evaluate(expression) {
    const id = this.#next;
    this.#next += 1;
    const answer = await new Promise((resolve, reject) => {
      const late = setTimeout(
        () => reject(new Error(`${this.side}: no answer in 30 s`)),
        30_000,
      );
      this.#waiting.set(id, (message) => {
        clearTimeout(late);
        resolve(message);
      });
      this.#socket.send(
        JSON.stringify({
          id,
          method: "Runtime.evaluate",
          params: { expression, awaitPromise: true, returnByValue: true },
        }),
      );
    });
    if (answer.result?.exceptionDetails !== undefined) {
      throw new Error(`${this.side}: the page threw`);
    }
    return answer.result.result.value;
  }

  /** Asks the shell the way the page does. Throws what the shell refused with. */
  async ask(name, args = {}) {
    const call = `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`;
    const answer = await this.#evaluate(
      `${call}.then((value) => ({ value }), (refused) => ({ refused }))`,
    );
    if ("refused" in answer) {
      throw new Error(`${this.side}: ${name} was refused: ${JSON.stringify(answer.refused)}`);
    }
    return answer.value;
  }

  command(command) {
    return this.ask("pod_command", { command });
  }

  /** The Pod and the instruments in one question, with when the answer was in hand. */
  async read() {
    const sent = Date.now();
    const invoke = "window.__TAURI_INTERNALS__.invoke";
    const both = await this.#evaluate(
      `Promise.all([${invoke}("pod_view"), ${invoke}("pod_telemetry")])` +
        ".then(([view, telemetry]) => ({ view, telemetry }))",
    );
    const got = Date.now();
    return { ...both, at: got, took: got - sent };
  }
}

const windows = { host: new Window("host"), guest: new Window("guest") };

function median(values) {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

// What a reading can show. Each takes one side's reading.
const timeline = (state) => (reading) => reading.view?.playback.timeline.state === state;
const player = (state) => (reading) => reading.view?.player.state === state;
const showing = (title) => (reading) => reading.view?.player.showing?.title === title;
const current = (title) => (reading) => reading.view?.queue.current?.track.title === title;
const lock = (reading) => reading.telemetry?.mine.lock ?? null;
// The lock of before a request can still stand in the first readings after it. It counts
// once the follower has been seen to let go of it.
const heldAgain = (reading, _which, seen) => seen.unlocked && lock(reading) === "locked";
const all =
  (...marks) =>
  (reading, which, seen) =>
    marks.every((mark) => mark(reading, which, seen));

/**
 * Sends one request and reads both windows until every mark has shown on both sides, or the
 * patience is over. Says, per side and mark, how long after the request the first reading
 * showed it, how far the player was from the Pod's position while the follower was still
 * judging it, and how many times the follower moved the player.
 */
async function timed(name, act, marks, patience = 45_000) {
  const names = Object.keys(marks);
  const first = { host: {}, guest: {} };
  const took = { host: [], guest: [] };
  const last = { host: null, guest: null };
  const seen = { host: { unlocked: false }, guest: { unlocked: false } };
  const judged = { host: null, guest: null };
  const before = {};
  for (const which of ["host", "guest"]) {
    before[which] = (await windows[which].read()).telemetry?.mine.corrections ?? 0;
  }
  const from = Date.now();
  await act();
  const answered = Date.now() - from;
  const side = async (which) => {
    while (Date.now() - from < patience) {
      const reading = await windows[which].read();
      last[which] = reading;
      took[which].push(reading.took);
      const state = lock(reading);
      if (state !== "locked") seen[which].unlocked = true;
      const error = reading.telemetry?.mine.error_ms ?? null;
      if (error !== null && (state === "stabilizing" || state === "acquiring")) {
        if (judged[which] === null) judged[which] = error;
      }
      for (const mark of names) {
        if (first[which][mark] === undefined && marks[mark](reading, which, seen[which])) {
          first[which][mark] = reading.at - from;
        }
      }
      if (names.every((mark) => first[which][mark] !== undefined)) return;
      await sleep(60);
    }
  };
  await Promise.all([side("host"), side("guest")]);
  const missing = [];
  for (const which of ["host", "guest"]) {
    for (const mark of names) {
      if (first[which][mark] === undefined) missing.push(`${which}: ${mark}`);
    }
  }
  const mine = (which) => last[which]?.telemetry?.mine ?? null;
  const result = {
    step: name,
    request_answered_ms: answered,
    host_ms: first.host,
    guest_ms: first.guest,
    first_error_ms: judged,
    moved_by_the_follower: {
      host: (mine("host")?.corrections ?? before.host) - before.host,
      guest: (mine("guest")?.corrections ?? before.guest) - before.guest,
    },
    start_delay_in_use_ms: {
      host: mine("host")?.play_latency_ms ?? null,
      guest: mine("guest")?.play_latency_ms ?? null,
    },
    load_ms: { host: mine("host")?.load_ms ?? null, guest: mine("guest")?.load_ms ?? null },
    reading_round_trip_ms: { host: median(took.host), guest: median(took.guest) },
    missing,
  };
  console.log(JSON.stringify(result));
  return result;
}

/** Reads both sides' instruments for a while: how far each player is from the Pod's position. */
async function listen(seconds) {
  const errors = { host: [], guest: [] };
  let last = { host: null, guest: null };
  const stop = Date.now() + seconds * 1000;
  while (Date.now() < stop) {
    const [host, guest] = await Promise.all([windows.host.read(), windows.guest.read()]);
    if (host.telemetry?.mine.error_ms != null) errors.host.push(host.telemetry.mine.error_ms);
    if (guest.telemetry?.mine.error_ms != null) errors.guest.push(guest.telemetry.mine.error_ms);
    last = { host, guest };
    await sleep(400);
  }
  const summary = (values) => ({
    samples: values.length,
    min_ms: values.length === 0 ? null : Math.min(...values),
    median_ms: median(values),
    max_ms: values.length === 0 ? null : Math.max(...values),
  });
  const clock = last.guest?.telemetry?.clock ?? null;
  const result = {
    step: `players against the Pod's position for ${seconds} s`,
    host_player_minus_timeline: summary(errors.host),
    guest_player_minus_timeline: summary(errors.guest),
    host: {
      lock: last.host?.telemetry?.mine.lock ?? null,
      corrections: last.host?.telemetry?.mine.corrections ?? null,
      play_latency_ms: last.host?.telemetry?.mine.play_latency_ms ?? null,
      seek_lead_ms: last.host?.telemetry?.mine.seek_lead_ms ?? null,
    },
    guest: {
      lock: last.guest?.telemetry?.mine.lock ?? null,
      corrections: last.guest?.telemetry?.mine.corrections ?? null,
      play_latency_ms: last.guest?.telemetry?.mine.play_latency_ms ?? null,
      seek_lead_ms: last.guest?.telemetry?.mine.seek_lead_ms ?? null,
    },
    path: last.guest?.telemetry?.path ?? null,
    guest_clock:
      clock === null
        ? null
        : {
            offset_us: clock.offset_us,
            uncertainty_us: clock.uncertainty_us,
            rtt_us: clock.rtt_us,
          },
    pings: last.guest?.telemetry?.pings ?? null,
    tuning: last.guest?.telemetry?.tuning ?? null,
  };
  console.log(JSON.stringify(result));
  return result;
}

/** How long a question to each window takes to come back, over twenty questions. */
async function roundTrips() {
  const result = {};
  for (const which of ["host", "guest"]) {
    const times = [];
    for (let count = 0; count < 20; count += 1) {
      const from = Date.now();
      await windows[which].ask("pod_view");
      times.push(Date.now() - from);
    }
    result[which] = { median_ms: median(times), max_ms: Math.max(...times) };
  }
  return result;
}

/** The host finds a track in its catalog by what a person would type. */
async function find(query) {
  const hits = await windows.host.ask("track_search", { query });
  if (hits.length === 0) throw new Error(`the host's search found nothing for "${query}"`);
  return hits[0].track;
}

/** The items with this title that play or wait, as one side sees them. */
function itemsOf(view, title) {
  const places = [view.queue.current, ...view.queue.upcoming];
  return places.filter((item) => item != null && item.track.title === title);
}

/**
 * The guest's copy is told which track of its own service the items with this title are, as a
 * pasted link does, for each one it could not find itself.
 */
async function name(title, id, count = 1) {
  let items = [];
  for (let tries = 0; tries < 150; tries += 1) {
    items = itemsOf(await windows.guest.ask("pod_view"), title);
    if (items.length >= count && items.every((item) => item.mine.lookup !== "looking")) break;
    await sleep(100);
  }
  if (items.length < count) throw new Error(`the guest never saw "${title}"`);
  for (const item of items) {
    if (item.mine.lookup === "ready") continue;
    await windows.guest.command({
      do: "attach",
      item: item.id,
      link: { provider: set.guest, id },
    });
  }
}

async function scenario() {
  const steps = [];
  await windows.host.open(set.hostPort);
  await windows.guest.open(set.guestPort);
  for (const which of ["host", "guest"]) {
    const info = await windows[which].ask("app_info");
    if (!info.debug_build) throw new Error(`${which}: not a debug build`);
    if ((await windows[which].ask("pod_view")) !== null) {
      throw new Error(`${which}: this window is in a Pod already. Leave it first.`);
    }
  }
  const questions = await roundTrips();
  console.log(JSON.stringify({ step: "a question to each window and back", ...questions }));
  const [firstId, secondId] = set.tracks.map((track) => track.id);

  steps.push(
    await timed(
      "host creates a Pod",
      () => windows.host.ask("pod_create", { player: set.host, name: "Host", hue: 30 }),
      {
        "has a Pod code": (reading, which) =>
          which === "guest" || reading.view?.invitation?.code != null,
      },
    ),
  );
  const code = (await windows.host.ask("pod_view")).invitation.code;
  // The search belongs to a Pod: it asks the catalog of the service the Pod's player is of.
  const [first, second] = [await find(set.tracks[0].query), await find(set.tracks[1].query)];
  steps.push(
    await timed(
      "guest asks to join with the code",
      () =>
        windows.guest.ask("pod_join", {
          player: set.guest,
          name: "Guest",
          hue: 200,
          invitation: code,
        }),
      {
        "the request shows": (reading, which) =>
          which === "guest" ? reading.view?.stage === "waiting" : reading.view?.asking != null,
      },
    ),
  );
  steps.push(
    await timed("host lets the guest in", () => windows.host.command({ do: "answer", admit: true }), {
      "both are in the Pod": (reading) =>
        reading.view?.stage === "open" && reading.view?.guest?.presence === "here",
      "the clock estimate stands": (reading, which) =>
        which === "host" || reading.telemetry?.clock != null,
    }),
  );

  // The guest's copy has not found the track, so the host's player starts alone.
  const alone = (mark) => (reading, which, seen) => which === "guest" || mark(reading, which, seen);
  steps.push(
    await timed(
      "host adds a track to an idle Pod, and its own player starts",
      () => windows.host.command({ do: "add", tracks: [first], place: { at: "end" } }),
      {
        "the track is the current one": current(first.title),
        "the Pod's timeline plays": all(current(first.title), timeline("playing")),
        "the player holds the track": alone(all(current(first.title), showing(first.title))),
        "the player plays": alone(all(showing(first.title), player("playing"))),
        "the player is held on the Pod's position": alone(heldAgain),
      },
      60_000,
    ),
  );
  const joining = (mark) => (reading, which, seen) => which === "host" || mark(reading, which, seen);
  steps.push(
    await timed(
      "guest names its track for the one that plays, and its player joins",
      () => name(first.title, firstId),
      {
        "the player holds the track": joining(showing(first.title)),
        "the player plays": joining(all(showing(first.title), player("playing"))),
        "the player is held on the Pod's position": joining(heldAgain),
      },
      60_000,
    ),
  );
  steps.push(await listen(set.listen));

  steps.push(
    await timed("guest pauses", () => windows.guest.command({ do: "pause" }), {
      "the Pod's timeline is paused": timeline("paused"),
      "the player is paused": player("paused"),
    }),
  );
  await sleep(2000);
  steps.push(
    await timed("host plays", () => windows.host.command({ do: "play" }), {
      "the Pod's timeline plays": timeline("playing"),
      "the player plays": player("playing"),
      "the player is held on the Pod's position": heldAgain,
    }),
  );
  steps.push(await listen(6));

  const near = (target) => (reading) =>
    reading.view != null && Math.abs(reading.view.position_ms - target) < 5000;
  // Where the player last said it was, carried on to now if it runs.
  const playerNear = (target) => (reading) => {
    const mine = reading.telemetry?.mine;
    if (mine == null || mine.position_ms == null) return false;
    const now = mine.position_ms + (mine.player === "playing" ? (mine.position_age_ms ?? 0) : 0);
    return now > target - 1500 && now < target + 9000;
  };
  steps.push(
    await timed(
      "host seeks to 1:00",
      () => windows.host.command({ do: "seek", position_ms: 60_000 }),
      {
        "the Pod's timeline is there": near(60_000),
        "the player is there": playerNear(60_000),
        "the player is held there": all(near(60_000), heldAgain),
      },
    ),
  );
  steps.push(
    await timed(
      "guest seeks to 2:00",
      () => windows.guest.command({ do: "seek", position_ms: 120_000 }),
      {
        "the Pod's timeline is there": near(120_000),
        "the player is there": playerNear(120_000),
        "the player is held there": all(near(120_000), heldAgain),
      },
    ),
  );
  steps.push(await listen(6));

  // Two more tracks wait in the queue, and the guest's copy knows both before their turn.
  await windows.host.command({ do: "add", tracks: [second, first], place: { at: "end" } });
  await name(second.title, secondId);
  await name(first.title, firstId, 2);
  await sleep(3000);
  const change = (title) => ({
    "the track is the current one": current(title),
    "the player holds the track": all(current(title), showing(title)),
    "the Pod's timeline plays": all(current(title), timeline("playing")),
    "the player plays": all(current(title), showing(title), player("playing")),
    "the player is held on the Pod's position": all(current(title), heldAgain),
  });
  steps.push(
    await timed(
      "host skips to the next track",
      () => windows.host.command({ do: "next" }),
      change(second.title),
      60_000,
    ),
  );
  steps.push(await listen(8));
  steps.push(
    await timed(
      "guest skips to the next track",
      () => windows.guest.command({ do: "next" }),
      change(first.title),
      60_000,
    ),
  );
  steps.push(await listen(6));

  steps.push(
    await timed("host pauses", () => windows.host.command({ do: "pause" }), {
      "the player is paused": player("paused"),
    }),
  );
  steps.push(
    await timed("guest leaves", () => windows.guest.ask("pod_close"), {
      "the guest is gone": (reading, which) =>
        which === "guest" ? reading.view === null : reading.view?.guest?.presence !== "here",
    }),
  );
  await windows.host.ask("pod_close");
  return { questions, steps };
}

async function main() {
  let failure = null;
  let result = null;
  try {
    result = await scenario();
  } catch (error) {
    failure = error instanceof Error ? error.message : String(error);
    console.error(failure);
    // Nothing is left playing or joined when a step fails.
    for (const which of ["guest", "host"]) {
      await windows[which].command({ do: "pause" }).catch(() => {});
      await windows[which].ask("pod_close").catch(() => {});
    }
  }
  await mkdir(set.out, { recursive: true });
  const record = {
    taken: new Date().toISOString(),
    host: set.host,
    guest: set.guest,
    tracks: set.tracks.map((track) => track.query),
    failure,
    ...result,
  };
  await writeFile(path.join(set.out, "result.json"), `${JSON.stringify(record, null, 2)}\n`);
  for (const which of ["host", "guest"]) windows[which].close();
  const missing = (result?.steps ?? []).flatMap((step) => step.missing ?? []);
  process.exit(failure === null && missing.length === 0 ? 0 : 1);
}

await main();

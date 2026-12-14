// <wtl> project: orca | file: scripts/probes/webcontrol-mock.mjs | author: watchthelight </wtl>
// Serves the phone page of Web Control against a made-up Pod, so the page can be looked at
// and driven without Orca, a player or a second device. It answers the same addresses as
// Orca's own server (apps/desktop/src-tauri/src/webcontrol.rs) on the loopback address only.
// Nothing it shows is a real Pod: what is seen here is Passed simulation at best.
//
//   node scripts/probes/webcontrol-mock.mjs [port] [page.html]
//
// Open http://127.0.0.1:<port>/#t=test for the page Orca serves on the home network, or
// http://127.0.0.1:<port>/c/room#t=test for the page of the relay (services/reports/src/control.js),
// which this then answers the way the relay does. POST /mock with JSON changes how the Pod behaves:
//   { "lag": 600 }            every answer comes that many milliseconds late
//   { "refuse": ["add"] }     the Pod refuses those commands
//   { "down": true }          nothing is answered at all, as when the computer is out of reach
//   { "lose": ["add"] }       the Pod carries those commands out, but the answer never arrives
//   { "other": "add" }        another listener adds a track at the top ("remove", "move" too)
//   { "pod": false }          no Pod is running
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const port = Number(process.argv[2] ?? 8765);
const page =
  process.argv[3] ??
  fileURLToPath(new URL("../../apps/desktop/src-tauri/src/webcontrol.html", import.meta.url));
const TOKEN = "test";

const catalog = [
  ["A distant horizon", "Northern Lights", 258],
  ["Blue hour", "Stillwater", 222],
  ["Weightless", "Halcyon", 246],
  ["Night drive", "Afterglow", 318],
  ["Low tide", "Stillwater", 185],
  ["Paper lanterns", "Halcyon", 168],
  ["First light", "Northern Lights", 204],
  ["Salt air", "Stillwater", 231],
  ["A very long title that does not fit on one line of a phone held upright", "An artist with a long name, Another artist", 276],
].map(([title, artist, seconds], at) => ({
  title,
  artists: [artist],
  duration_ms: seconds * 1000,
  artwork: null,
  refs: [{ provider: "simulated", id: `sim-${at}` }],
}));

let items = 0;
const item = (track) => ({ id: `item-${++items}`, track });
const pod = {
  on: true,
  rev: 1,
  state: "Playing",
  repeat: "off",
  position_ms: 61_000,
  current: item(catalog[0]),
  upcoming: [item(catalog[1]), item(catalog[2]), item(catalog[3]), item(catalog[4])],
};
const knobs = { lag: 0, refuse: [], lose: [], down: false };

/** The page of the relay, as the Worker holds it: the text of one template literal. */
function relayPage() {
  const source = readFileSync(
    fileURLToPath(new URL("../../services/reports/src/control.js", import.meta.url)),
    "utf8",
  );
  const from = source.indexOf("const PAGE = `") + "const PAGE = `".length;
  const to = source.indexOf("</script></body></html>`;") + "</script></body></html>".length;
  return new Function(`return \`${source.slice(from, to)}\`;`)();
}

function view() {
  if (!pod.on) return null;
  return {
    position_ms: pod.position_ms,
    queue: { rev: pod.rev, repeat: pod.repeat, current: pod.current, upcoming: pod.upcoming },
    playback: { timeline: { state: pod.state } },
  };
}

function command(body) {
  if (!pod.on) return { ok: false, why: "no_pod" };
  if (knobs.refuse.includes(body.do)) return { ok: false, why: "refused" };
  const at = pod.upcoming.findIndex((row) => row.id === body.item);
  switch (body.do) {
    case "play":
      pod.state = "Playing";
      break;
    case "pause":
      pod.state = "Paused";
      break;
    case "next":
      pod.current = pod.upcoming.shift() ?? null;
      pod.position_ms = 0;
      break;
    case "previous":
      pod.position_ms = 0;
      break;
    case "add":
      pod.upcoming.push(item(body.track));
      break;
    case "remove":
      if (at < 0) return { ok: false, why: "item" };
      pod.upcoming.splice(at, 1);
      break;
    case "jump":
      if (at < 0) return { ok: false, why: "item" };
      pod.current = pod.upcoming[at];
      pod.upcoming.splice(0, at + 1);
      pod.position_ms = 0;
      break;
    case "shuffle":
      pod.upcoming.reverse();
      break;
    case "clear":
      pod.upcoming = [];
      break;
    case "repeat":
      pod.repeat = body.mode;
      break;
    default:
      return { ok: false, why: "unknown" };
  }
  pod.rev += 1;
  return { ok: true };
}

function mock(body) {
  if (typeof body.lag === "number") knobs.lag = body.lag;
  if (Array.isArray(body.refuse)) knobs.refuse = body.refuse;
  if (Array.isArray(body.lose)) knobs.lose = body.lose;
  if (typeof body.down === "boolean") knobs.down = body.down;
  if (typeof body.pod === "boolean") pod.on = body.pod;
  if (body.other === "add") pod.upcoming.unshift(item(catalog[(items + 3) % catalog.length]));
  if (body.other === "remove") pod.upcoming.shift();
  if (body.other === "move" && pod.upcoming.length > 1) pod.upcoming.push(pod.upcoming.shift());
  if (body.other !== undefined) pod.rev += 1;
  return { knobs, rows: pod.upcoming.map((row) => row.id) };
}

const hit = (track) => ({ title: track.title, artists: track.artists, track });

function search(asked) {
  const q = asked.trim().toLowerCase();
  if (q === "fail") return { hits: [], error: true };
  return { hits: catalog.filter((track) => `${track.title} ${track.artists}`.toLowerCase().includes(q)).map(hit) };
}

function library() {
  return {
    signed_in: true,
    shelves: [
      { kind: "liked", id: "", name: "Liked Songs", count: 3, artwork: null },
      { kind: "playlist", id: "p1", name: "Evening", by: "Sam", artwork: null },
    ],
  };
}

function answer(response, status, type, body) {
  response.writeHead(status, { "content-type": type, "cache-control": "no-store" });
  response.end(body);
}

createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://127.0.0.1");
  let raw = "";
  request.on("data", (part) => (raw += part));
  request.on("end", () => {
    let body = {};
    try {
      body = raw === "" ? {} : JSON.parse(raw);
    } catch {
      body = {};
    }
    if (url.pathname === "/mock") return answer(response, 200, "application/json", JSON.stringify(mock(body)));
    if (url.pathname === "/") return answer(response, 200, "text/html; charset=utf-8", readFileSync(page));
    if (url.pathname.startsWith("/c/")) return answer(response, 200, "text/html; charset=utf-8", relayPage());
    // The computer is out of reach: the request is left without an answer.
    if (knobs.down) return request.socket.destroy();
    const json = (value, status = 200) =>
      setTimeout(() => answer(response, status, "application/json", JSON.stringify(value)), knobs.lag);
    if (request.headers["x-orca-token"] !== TOKEN) return json({ ok: false, why: "token" }, 401);
    // The relay: one address, the kind of call in the body, the host's answer under "result".
    if (/^\/v1\/control\/[^/]+\/call$/.test(url.pathname)) {
      const payload = body.payload ?? {};
      const lost = () => json({ error: "the computer did not answer" }, 504);
      if (body.kind === "state") return json({ result: view() });
      if (body.kind === "command") {
        const result = command(payload);
        return knobs.lose.includes(payload.do) ? lost() : json({ result });
      }
      if (body.kind === "search") return json({ result: search(String(payload.q ?? "")) });
      if (body.kind === "library") return json({ result: library() });
      if (body.kind === "shelf") return json({ result: { hits: catalog.slice(0, 3).map(hit) } });
      return json({ error: "bad call" }, 400);
    }
    if (url.pathname === "/state") return json(view());
    if (url.pathname === "/command") {
      const result = command(body);
      // The Pod did it, and the answer is lost on the way back.
      // The answer breaks off after its first byte, so that the browser does not send the
      // request a second time, as it does for a connection that closed before any answer.
      if (knobs.lose.includes(body.do)) {
        response.writeHead(200, { "content-type": "application/json", "content-length": "64" });
        response.write("{");
        return setTimeout(() => request.socket.destroy(), 50);
      }
      return json(result);
    }
    if (url.pathname === "/search") return json(search(url.searchParams.get("q") ?? ""));
    if (url.pathname === "/library") return json(library());
    if (url.pathname === "/shelf") return json({ hits: catalog.slice(0, 3).map(hit) });
    return json({ ok: false, why: "unknown" }, 404);
  });
}).listen(port, "127.0.0.1", () => console.log(`the made-up Pod answers on http://127.0.0.1:${port}/#t=${TOKEN}`));

// <wtl> project: orca | file: scripts/probes/cross-match.mjs | author: watchthelight </wtl>
// Whether a track found on one service is matched on another, with the real players and the
// real matcher (docs/evidence/e2e/lookup-while-starting.md).
//
//   node scripts/probes/cross-match.mjs <attach folder> <from> <to> <search text> [more ...]
//
// <from> and <to> are spotify, tidal or youtube-music. Both players have to run with their
// debugging ports, as Orca starts them (43122, 43121, 43123). <attach folder> holds the catalog
// scripts (the private Orca-attach checkout): the public repository has placeholders.
//
// For each search text it asks the first player's own search for its first track, as adding it
// to a Pod would; makes the text Orca's lookup searches the other service with (the title and
// the first artist); asks the second player's own search for ten tracks; and hands both to the
// matcher (`cargo run -p orca-catalog --example score`). It prints what a guest on the second
// service would be told.
//
// It asks the players' search and nothing else: nothing is played, loaded, paused or moved, and
// neither player's page or search field changes.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const [folder, from, to, ...texts] = process.argv.slice(2);
const PLAYERS = {
  spotify: { port: 43122, page: "xpui", script: "spotify-catalog.js", extra: [{}] },
  tidal: { port: 43121, page: "tidal", script: "tidal-catalog.js", extra: [] },
  "youtube-music": { port: 43123, page: "music.youtube.com", script: "youtube-music-catalog.js", extra: [] },
};
if (folder === undefined || !(from in PLAYERS) || !(to in PLAYERS) || texts.length === 0) {
  console.error("usage: node scripts/probes/cross-match.mjs <attach folder> <from> <to> <search text> [more ...]");
  process.exit(2);
}

async function ask(name, question, text, limit) {
  const player = PLAYERS[name];
  const list = await (await fetch(`http://127.0.0.1:${player.port}/json/list`)).json();
  const page = list.find((one) => one.type === "page" && one.url.includes(player.page));
  if (page === undefined) throw new Error(`${name} has no page on port ${player.port}`);
  const source = readFileSync(path.join(folder, player.script), "utf8").replace(/\r\n/g, "\n");
  // The script as Orca calls it: from the function on, with its arguments.
  const body = source.slice(source.indexOf("\nasync (") + 1);
  const expression = `(${body})(...${JSON.stringify([question, text, limit, ...player.extra])})`;
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((open, fail) => {
    socket.addEventListener("open", open);
    socket.addEventListener("error", () => fail(new Error(`${name} did not take the connection`)));
  });
  const answer = await new Promise((done) => {
    socket.addEventListener("message", (event) => done(JSON.parse(event.data)));
    socket.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
  });
  socket.close();
  const value = answer.result?.result?.value;
  if (value === undefined || value.ok !== true) throw new Error(`${name}: ${value?.why ?? "no answer"}`);
  return value.tracks;
}

const track = (row) => ({
  title: row.title,
  artists: row.artists,
  album: row.album ?? null,
  version: row.version ?? null,
  duration_ms: row.durationMs,
  explicit: row.explicit ?? null,
  isrc: row.isrc ?? null,
  refs: [],
});
const clock = (ms) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`;

const asked = [];
for (const text of texts) {
  const [first] = await ask(from, "search", text, 5);
  if (first === undefined) {
    asked.push({ text, wanted: null, candidates: [] });
    continue;
  }
  const search = first.artists.length > 0 ? `${first.title} ${first.artists[0]}` : first.title;
  asked.push({ text, wanted: first, search, candidates: await ask(to, "search", search, 10) });
}

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const env = { ...process.env };
// The development machine points CC at a compiler cc-rs cannot use (CLAUDE.md).
delete env.CC;
const scored = spawnSync("cargo", ["run", "-q", "-p", "orca-catalog", "--example", "score"], {
  cwd: root,
  env,
  encoding: "utf8",
  input: asked
    .filter((one) => one.wanted !== null)
    .map((one) => JSON.stringify({ wanted: track(one.wanted), candidates: one.candidates.map(track) }))
    .join("\n"),
});
if (scored.status !== 0) {
  console.error(scored.stderr);
  process.exit(1);
}
const lines = scored.stdout.trim().split("\n").map((line) => JSON.parse(line));
const result = [];
for (const one of asked) {
  if (one.wanted === null) {
    result.push({ asked: one.text, found: null });
    continue;
  }
  const verdict = lines.shift();
  const taken = verdict.taken === null ? null : one.candidates[verdict.taken];
  result.push({
    asked: one.text,
    [from]: `${one.wanted.title} / ${one.wanted.artists.join(", ")} / ${clock(one.wanted.durationMs)}`,
    searched: one.search,
    [to]: taken === null ? null : `${taken.title} / ${taken.artists.join(", ")} / ${clock(taken.durationMs)} (${taken.id})`,
    place: verdict.taken === null ? null : verdict.taken + 1,
    of: one.candidates.length,
    state: verdict.taken === null ? "unavailable" : verdict.verdicts[verdict.taken].state,
    confidence: verdict.taken === null ? 0 : verdict.verdicts[verdict.taken].confidence,
  });
}
console.log(JSON.stringify(result, null, 1));

// <wtl> project: orca | file: services/reports/src/control.js | author: watchthelight </wtl>
// Web Control relay (docs/decisions/0017-web-control-over-the-relay.md). One Durable Object,
// ControlRoom, is one pairing channel between a host and a phone that are not on the same network.
//
// The host opens a room and holds a long-poll (`pull`); the Worker hands it each request the phone
// makes (`call`) and takes the answer back (`reply`). No inbound listener is opened on the host.
// Everything is over HTTPS. The host key proves the host; the token lets the phone use the room.

const PULL_HOLD_MS = 25_000; // how long a host long-poll waits for work before 204
const CALL_HOLD_MS = 10_000; // how long a phone call waits for the host's answer before 504
const ROOM_LIFETIME_MS = 60 * 60 * 1000; // a quiet room is forgotten after this
const MAX_BODY = 64 * 1024;
// The host's answer to a call may be larger: the state of a Pod with a long queue, a playlist.
// A host of Orca 1.8.2 or later keeps a state under the old limit by itself, so this is room
// to spare and not something it relies on.
const MAX_REPLY = 512 * 1024;
// Where the page's script carries the nonce of the response it is sent in.
const NONCE_MARK = "__orca_nonce__";

function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });
}

/** A constant-time string compare, so a wrong key does not leak its length by timing. */
function sameSecret(a, b) {
  if (typeof a !== "string" || typeof b !== "string" || a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

/** 32 random bytes as URL-safe text. */
function secret() {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** The Worker's control routes. `rest` is the path after `/v1/control/`. */
export async function control(request, env, rest) {
  if (request.method === "POST" && rest === "open") {
    const room = secret().slice(0, 22);
    const hostKey = secret();
    const token = secret();
    const stub = env.CONTROL.get(env.CONTROL.idFromName(room));
    const res = await stub.fetch("https://room/open", {
      method: "POST",
      body: JSON.stringify({ hostKey, token }),
    });
    if (!res.ok) return json({ error: "could not open" }, 502);
    return json({ room, hostKey, token });
  }
  // /v1/control/<room>/<action>
  const slash = rest.indexOf("/");
  if (slash < 0) return json({ error: "not found" }, 404);
  const room = rest.slice(0, slash);
  const action = rest.slice(slash + 1);
  if (!/^[A-Za-z0-9_-]{1,40}$/.test(room)) return json({ error: "not found" }, 404);
  if (!["pull", "reply", "call"].includes(action)) return json({ error: "not found" }, 404);
  const stub = env.CONTROL.get(env.CONTROL.idFromName(room));
  return stub.fetch(`https://room/${action}`, {
    method: "POST",
    headers: {
      "x-orca-host-key": request.headers.get("x-orca-host-key") ?? "",
      "x-orca-token": request.headers.get("x-orca-token") ?? "",
    },
    body: request.body,
  });
}

/** The page a phone opens for the "any network" mode. It reads the room from its path and the
 * token from the URL fragment, and talks to the room with `call`. Same look as the home-network
 * page; only the transport differs. */
export function controlPage() {
  const nonce = secret().slice(0, 22);
  return new Response(PAGE.replace(NONCE_MARK, nonce), {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "content-security-policy": pagePolicy(nonce),
      "referrer-policy": "no-referrer",
      "x-content-type-options": "nosniff",
    },
  });
}

/** The policy of the page. Its one script runs by the nonce of this response, so a script or a
 * handler that reached the page by any other way does not run. Covers come from the music
 * services over HTTPS. Nothing is framed and no form goes anywhere. */
export function pagePolicy(nonce) {
  return (
    `default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}'; ` +
    "connect-src 'self'; img-src https: data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
  );
}

const PAGE = `<!doctype html>
<html lang="en"><head><meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
<meta name="color-scheme" content="light" /><meta name="theme-color" content="#fff7d9" /><title>Orca</title>
<style>
/* control:style */
:root {
  color-scheme: light;
  /* The window's look; the defaults are the static Sunrise, and the app sends its live one
     with every state (applyTheme). */
  --s1: #fffbe9; --s2: #fff7d9; --s3: #fff1d2; --s4: #ffe8bf; --s5: #f8d4ac; --s6: #f2c8ae;
  --fg: #49372d; --fg-soft: #6b5749;
  --rule: rgb(169 139 114 / 0.45); --rule-soft: rgb(169 139 114 / 0.26);
  --solid: rgb(74 58 48 / 0.72); --on-solid: #fff6df;
  --glass: rgb(255 255 255 / 0.28); --glass-strong: rgb(255 255 255 / 0.42);
}
/* The colours ease when they change, as the window's sky does. */
@property --s1 { syntax: "<color>"; inherits: true; initial-value: #fffbe9; }
@property --s2 { syntax: "<color>"; inherits: true; initial-value: #fff7d9; }
@property --s3 { syntax: "<color>"; inherits: true; initial-value: #fff1d2; }
@property --s4 { syntax: "<color>"; inherits: true; initial-value: #ffe8bf; }
@property --s5 { syntax: "<color>"; inherits: true; initial-value: #f8d4ac; }
@property --s6 { syntax: "<color>"; inherits: true; initial-value: #f2c8ae; }
@property --fg { syntax: "<color>"; inherits: true; initial-value: #49372d; }
@property --fg-soft { syntax: "<color>"; inherits: true; initial-value: #6b5749; }
html { transition: --s1 1s linear, --s2 1s linear, --s3 1s linear, --s4 1s linear, --s5 1s linear, --s6 1s linear, --fg .15s linear, --fg-soft .15s linear; }
html.dark { color-scheme: dark; }
* { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
body {
  margin: 0; min-height: 100dvh; color: var(--fg);
  font: 400 16px/22px "Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  background: var(--s3);
  background: linear-gradient(in oklab 128deg, var(--s1) 0%, var(--s2) 20%, var(--s3) 40%, var(--s4) 60%, var(--s5) 82%, var(--s6) 100%) fixed;
  display: flex; flex-direction: column; gap: 18px;
  padding: calc(22px + env(safe-area-inset-top)) calc(18px + env(safe-area-inset-right)) calc(22px + env(safe-area-inset-bottom)) calc(18px + env(safe-area-inset-left));
}
h1 { font: 600 15px/20px "Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: var(--fg); margin: 0; }
.now { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; min-height: 52px; justify-content: center; }
.title, .artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.title { font: 600 22px/26px "Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: var(--fg); }
.artist { color: var(--fg-soft); }
.np { display: flex; gap: 14px; align-items: center; }
.art, .thumb { flex: 0 0 auto; overflow: hidden; background: color-mix(in srgb, var(--fg) 6%, transparent); border: 1px solid var(--rule-soft); display: flex; align-items: center; justify-content: center; }
.art { width: 76px; height: 76px; border-radius: 12px; }
.thumb { width: 44px; height: 44px; border-radius: 8px; }
.art img, .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; opacity: 0; transition: opacity 400ms cubic-bezier(.33, 0, .67, 1); }
.art img.on, .thumb img.on { opacity: 1; }
.art svg { width: 30px; height: 30px; color: var(--fg-soft); }
.thumb svg { width: 20px; height: 20px; color: var(--fg-soft); }
.bar { height: 6px; border-radius: 999px; background: var(--rule-soft); overflow: hidden; }
.bar > i { display: block; height: 100%; width: 0; background: var(--fg); transition: width .5s linear; }
.row { display: flex; gap: 10px; }
button {
  flex: 1; display: flex; align-items: center; justify-content: center;
  border: 1px solid var(--rule); border-radius: 10px; background: var(--glass);
  -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); color: var(--fg);
  font: 500 17px/1 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif; padding: 16px 0; cursor: pointer;
  transition: background 150ms cubic-bezier(.2, 0, 0, 1), transform 100ms cubic-bezier(.2, 0, 0, 1), opacity 150ms cubic-bezier(.2, 0, 0, 1);
}
button:active { transform: scale(0.97); background: color-mix(in srgb, var(--fg) 14%, transparent); }
button:focus-visible, .search:focus-visible { outline: 2px solid var(--fg); outline-offset: 2px; }
button.wide { flex: 2; }
button.play { background: var(--solid); border-color: transparent; color: var(--on-solid); }
button.play:active { background: color-mix(in srgb, var(--solid) 85%, black); }
button svg { display: block; width: 24px; height: 24px; }
button[aria-busy="true"] { opacity: .72; }
.mini { font-size: 14px; color: var(--fg-soft); padding: 12px 0; }
.search {
  width: 100%; border: 1px solid var(--rule); border-radius: 10px; background: var(--glass-strong);
  -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); color: var(--fg);
  font-size: 16px; padding: 14px 16px;
}
.search::placeholder { color: var(--fg-soft); }
.said { margin: -8px 2px 0; color: var(--fg-soft); font-size: 14px; }
.said:empty { display: none; }
@keyframes rowin { from { opacity: 0; transform: translateY(7px); } to { opacity: 1; transform: none; } }
.results, .queue, .lib { display: flex; flex-direction: column; gap: 0; }
.queue { margin-top: 4px; }
.queue h2 { font: 600 12px/16px "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: var(--fg-soft); margin: 10px 0 2px; }
.result, .shelf, .item { display: flex; align-items: center; gap: 10px; border-top: 1px solid var(--rule-soft); }
.result, .shelf { padding: 10px 2px; }
.result, .shelf, .item.new { animation: rowin 220ms cubic-bezier(0, 0, 0, 1) both; }
.meta { flex: 1; min-width: 0; text-align: left; }
.t { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.a { color: var(--fg-soft); font-size: 14px; line-height: 20px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.result button { flex: 0 0 auto; min-width: 84px; padding: 13px 16px; border-radius: 8px; background: var(--solid); border-color: transparent; color: var(--on-solid); font-size: 15px; }
.result button.done { background: color-mix(in srgb, var(--fg) 10%, transparent); border-color: transparent; color: var(--fg); }
/* What became of an add, under the row it belongs to. It stays until the next press. */
.result { flex-wrap: wrap; }
.outcome { flex: 0 0 100%; padding: 0 2px 2px 56px; color: #8a2f1f; font-size: 14px; line-height: 20px; }
.outcome:empty { display: none; }
/* A row of the queue: playing it now and removing it are two targets side by side, each at
   least 44 pixels, and neither inside the other. */
.item .jump { flex: 1; min-width: 0; min-height: 64px; gap: 10px; justify-content: flex-start; padding: 10px 2px; border: 0; border-radius: 8px; background: none; -webkit-backdrop-filter: none; backdrop-filter: none; font: inherit; color: inherit; }
.item .jump:active { transform: none; background: color-mix(in srgb, var(--fg) 6%, transparent); }
.item .rm { flex: 0 0 auto; width: 44px; height: 44px; padding: 0; margin-left: 6px; border-radius: 8px; background: var(--glass); color: var(--fg-soft); }
.item .rm svg { width: 18px; height: 18px; }
.shelf { cursor: pointer; }
.shelf:active { background: color-mix(in srgb, var(--fg) 6%, transparent); }
.lost { color: var(--fg); text-align: center; padding: 20px; }
.foot { color: var(--fg-soft); font-size: 12px; text-align: center; margin-top: auto; }
@keyframes shake { 10%, 90% { transform: translateX(-1px); } 20%, 80% { transform: translateX(2px); } 30%, 50%, 70% { transform: translateX(-4px); } 40%, 60% { transform: translateX(4px); } }
.shake { animation: shake 300ms cubic-bezier(.36, .07, .19, .97); }
body.noplay #prev, body.noplay #play, body.noplay #next, body.noplay .jump,
body.noqueue #repeat, body.noqueue #shuffle, body.noqueue #balance, body.noqueue #clear, #balance[aria-disabled="true"], body.noqueue .rm, body.noqueue .result button { opacity: .45; }
body.off > :not(.toast) { opacity: .5; transition: opacity 150ms cubic-bezier(.2, 0, 0, 1); }
.toast { position: fixed; left: 50%; bottom: calc(20px + env(safe-area-inset-bottom)); transform: translate(-50%, 16px); opacity: 0; max-width: 86%; padding: 12px 18px; border-radius: 12px; background: var(--solid); -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); color: var(--on-solid); font-size: 14px; box-shadow: 0 8px 24px color-mix(in srgb, var(--fg) 30%, transparent); pointer-events: none; z-index: 50; transition: opacity 150ms cubic-bezier(.2, 0, 0, 1), transform 220ms cubic-bezier(0, 0, 0, 1); }
.toast.show { opacity: 1; transform: translate(-50%, 0); }
.toast.bad { background: rgb(176 39 26 / 0.94); color: #fff; }
.libbtn { width: 100%; }
.dim { color: var(--fg-soft); padding: 14px 2px; font-size: 14px; }
.libhead { display: flex; align-items: center; gap: 10px; padding: 2px 0 6px; }
.libback { flex: 0 0 auto; width: 44px; height: 44px; padding: 0; }
.libname { font: 600 15px/20px "Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: var(--fg); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
/* What the page hides stays hidden, whatever a rule above says about how it is laid out. */
[hidden] { display: none !important; }
/* For a screen reader only. */
.sr { position: absolute; width: 1px; height: 1px; margin: -1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
button[aria-disabled="true"] { cursor: default; }
/* Results of another text than the one in the field: after a moment they step back, and they
   take no press. */
.results.stale .result { opacity: .5; pointer-events: none; transition: opacity 150ms cubic-bezier(.2, 0, 0, 1) 180ms; }
.retry, .more { flex: 0 0 auto; align-self: flex-start; min-height: 44px; padding: 12px 18px; }
.retry { margin-top: -8px; }
.more { margin: 10px 2px; }
/* A long queue: a row far from the screen is not laid out until it comes near. */
.item { content-visibility: auto; contain-intrinsic-size: auto 65px; }
/* A row the Pod is asked to take out or to play: it steps back and takes no press. */
.item.leaving { opacity: .5; transition: opacity 150ms cubic-bezier(.2, 0, 0, 1); }
.queue .dim { border-top: 1px solid var(--rule-soft); }
/* Less motion when the phone asks for it: what happened is still shown, nothing travels. */
@media (prefers-reduced-motion: reduce) {
  html { transition: none; }
  .result, .shelf, .item.new, .shake { animation: none; }
  button, .toast, .bar > i, .art img, .thumb img, .results.stale .result, .item.leaving { transition: none; }
  button:active { transform: none; }
  .toast { transform: translate(-50%, 0); }
}
/* Reactions to the playing track, and its note (Orca 2.1). */
.reacts { display: flex; gap: 8px; }
.reacts .react { flex: 1; gap: 6px; padding: 10px 0; font-size: 15px; color: var(--fg-soft); }
.reacts .react svg { width: 20px; height: 20px; }
.reacts .react.mine { color: var(--fg); background: color-mix(in srgb, var(--fg) 14%, transparent); }
.reacts .react.mine svg path { fill: currentColor; }
.reacts .react[aria-disabled="true"] { opacity: .6; }
.dedication { margin: 0; padding: 10px 14px; border-radius: 10px; background: var(--glass-strong); border: 1px solid var(--rule-soft); display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
.dedication .from { color: var(--fg-soft); font-size: 13px; }
/* /control:style */
</style></head><body>
<!-- control:body -->
<h1>Orca</h1>
<div class="np"><div class="art" id="art"></div><div class="now"><div class="title" id="title"></div><div class="artist" id="artist"></div></div></div>
<p class="dedication" id="dedication" hidden></p>
<div class="reacts" id="reacts" role="group" aria-label="Reactions" hidden></div>
<div class="bar"><i id="fill"></i></div>
<div class="row">
  <button id="prev" aria-label="Previous"></button>
  <button id="play" class="play wide" aria-label="Play"></button>
  <button id="next" aria-label="Next"></button>
</div>
<div class="row">
  <button class="mini" id="repeat">Repeat: off</button>
  <button class="mini" id="shuffle">Shuffle</button>
  <button class="mini" id="balance" title="Give everyone equal turns">Balance</button>
  <button class="mini" id="clear">Clear queue</button>
</div>
<p class="said" id="locks" role="status"></p>
<input id="search" class="search" type="search" inputmode="search" autocomplete="off" placeholder="Search for a track to add" aria-label="Search for a track to add" />
<p class="said" id="searchsaid" role="status"></p>
<button class="mini retry" id="searchretry" type="button" hidden>Try again</button>
<div class="results" id="results"></div>
<button class="mini libbtn" id="libbtn">Your library</button>
<div class="lib" id="lib" hidden><div class="libhead"><button class="libback" id="libback" aria-label="Back"></button><span class="libname" id="libname">Your library</span></div><div id="libbody"></div></div>
<div class="queue" id="queue"></div>
<p class="sr" id="live" role="status"></p>
<!-- /control:body -->
<div class="foot">Controlling Orca over the internet.</div>
<script nonce="__orca_nonce__">
// The transport of the relay: every request is a call to the room, which the host answers. The
// script runs by the nonce of the response it came in, which the Worker writes in the place above.
var room = location.pathname.split("/")[2] || "";
var token = new URLSearchParams(location.hash.slice(1)).get("t") || "";
function call(kind, payload) {
  // The relay gives up on the host after ten seconds. A request that gets no answer from the
  // relay either is given up a little later, so no button waits for ever.
  var stop = new AbortController();
  var timer = setTimeout(function () { stop.abort(); }, 15000);
  return fetch("/v1/control/" + room + "/call", {
    method: "POST",
    headers: { "content-type": "application/json", "x-orca-token": token },
    body: JSON.stringify({ kind: kind, payload: payload || null }),
    signal: stop.signal
  }).then(function (r) { if (r.status === 401) throw new Error("token"); return r.json(); })
    .then(function (d) { if (!d || d.error) throw new Error("host"); return d.result; })
    .finally(function () { clearTimeout(timer); });
}
var api = {
  ready: room !== "" && token !== "",
  state: function () { return call("state"); },
  command: function (body) { return call("command", body).then(function (r) { return r || { ok: false }; }); },
  search: function (q) { return call("search", { q: q }).then(function (r) { return r || { hits: [], error: true }; }); },
  library: function () { return call("library"); },
  shelf: function (kind, id, from) { return call("shelf", { kind: kind, id: id, from: from || null }).then(function (r) { return r || { hits: [], error: true }; }); },
  unopened: "Open this page from the QR code in Orca.",
  expired: "This link has expired. Turn Web Control on in Orca again.",
  unreachable: "Check that Orca is still running and that Web Control is on."
};
// control:core
function byId(id) { return document.getElementById(id); }
function get(o, path) { return path.split(".").reduce(function (v, k) { return v == null ? v : v[k]; }, o); }
// Everything that comes from outside this page (titles, names, addresses, ids) goes into it as
// text or as the value of an attribute, through the DOM, and never as part of a string of
// markup. A title is free text that somebody else in the Pod chose: written into markup, a
// quotation mark in it ended the attribute it stood in, and what followed was read as markup.
function el(tag, cls, text) {
  var e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = String(text);
  if (tag === "button") e.type = "button";
  return e;
}
function clear(node) { while (node.firstChild) node.removeChild(node.firstChild); }
function only(node, child) { clear(node); if (child) node.appendChild(child); }
function setText(id, t) { var e = byId(id); if (e.textContent !== t) e.textContent = t; }
function svgIcon(inner) { return '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + inner + '</svg>'; }
var FILL = 'fill="currentColor" stroke="none"';
// The page's own drawings. They are the only markup that is ever parsed from a string.
var IC = {
  love: svgIcon('<path d="M10 16s-6-3.6-6-8a3.2 3.2 0 0 1 6-1.6A3.2 3.2 0 0 1 16 8c0 4.4-6 8-6 8z"/>'),
  fire: svgIcon('<path d="M10 16.5c-3 0-5-2-5-4.8 0-2.6 2-4 2.6-6.7 1.6 1 2.4 2.5 2.4 4 .9-.6 1.4-1.6 1.5-2.8 2 1.4 3.5 3.4 3.5 5.6 0 2.7-2 4.7-5 4.7z"/>'),
  laugh: svgIcon('<path d="M10 16.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM7 8.5h.01M13 8.5h.01M6.8 11.2c.7 1.6 1.9 2.4 3.2 2.4s2.5-.8 3.2-2.4z"/>'),
  wow: svgIcon('<path d="M10 3.5l1.9 4 4.3.5-3.2 2.9.9 4.3L10 13l-3.9 2.2.9-4.3-3.2-2.9 4.3-.5z"/>'),
  prev: svgIcon('<path ' + FILL + ' d="M15.5 5.2v9.6a.5.5 0 0 1-.78.42l-7.2-4.8a.5.5 0 0 1 0-.84l7.2-4.8a.5.5 0 0 1 .78.42z"/><path d="M5 5v10"/>'),
  next: svgIcon('<path ' + FILL + ' d="M4.5 5.2v9.6a.5.5 0 0 0 .78.42l7.2-4.8a.5.5 0 0 0 0-.84l-7.2-4.8a.5.5 0 0 0-.78.42z"/><path d="M15 5v10"/>'),
  play: svgIcon('<path ' + FILL + ' d="M7 4.2v11.6a.6.6 0 0 0 .92.5l9.1-5.8a.6.6 0 0 0 0-1L7.92 3.7A.6.6 0 0 0 7 4.2z"/>'),
  pause: svgIcon('<path ' + FILL + ' d="M5.8 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6H5.8a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6zM11.6 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6h-2.6a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6z"/>'),
  x: svgIcon('<path d="M5 5l10 10M15 5L5 15"/>'),
  note: svgIcon('<circle cx="6.5" cy="14.5" r="2" ' + FILL + '/><circle cx="14" cy="12.5" r="2" ' + FILL + '/><path d="M8.5 14.5V6l7.5-1.6v8.1"/>'),
  back: svgIcon('<path d="M12 5l-5 5 5 5"/>')
};
function icon(name) { var t = document.createElement("template"); t.innerHTML = IC[name]; return t.content.firstChild; }
// A cover, or the note: when there is no cover, when its address does not load, and when this
// page asks for none (api.covers).
function cover(url) {
  if (!url || api.covers === false) return icon("note");
  var img = document.createElement("img");
  img.alt = "";
  img.referrerPolicy = "no-referrer";
  img.decoding = "async";
  img.loading = "lazy";
  img.addEventListener("load", function () { img.classList.add("on"); });
  img.addEventListener("error", function () { if (img.parentNode) img.parentNode.replaceChild(icon("note"), img); });
  img.src = String(url);
  return img;
}

// How long a request may wait before the page shows that it is waiting, in milliseconds. An
// answer that comes sooner shows nothing.
var WAIT_MS = 180;
// How long "Added" stands on a button. The button takes no press in that time.
var HOLD_MS = 1600;
// How long a row the Pod agreed to take out may stay on the page before it takes a press again.
var LEAVE_MS = 5000;
// What is said when no answer came. No answer says nothing about what the Pod did, so these
// claim nothing: the first is for a change to the queue, which may have been made.
var LOST_QUEUE = "No response. Check the queue before retrying.";
var LOST = "No response from Orca.";

var toastEl;
function toast(msg, bad) {
  if (!toastEl) { toastEl = el("div", "toast"); toastEl.setAttribute("role", "status"); document.body.appendChild(toastEl); }
  toastEl.textContent = msg; toastEl.classList.toggle("bad", !!bad); toastEl.classList.add("show");
  clearTimeout(toast.t); toast.t = setTimeout(function () { toastEl.classList.remove("show"); }, 3200);
}
// Says something for a screen reader that the page already shows to the eye.
function announce(msg) { var live = byId("live"); if (live) { live.textContent = ""; live.textContent = msg; } }
function shake(node) { if (!node) return; node.classList.remove("shake"); void node.offsetWidth; node.classList.add("shake"); }
// Whether Orca answers is read from the state that is asked for every second, and from
// nothing else. One command without an answer does not make the page say that Orca is gone
// while the next state arrives as ever.
var wasOff = false;
function offline(on) {
  if (on === wasOff) return;
  wasOff = on; document.body.classList.toggle("off", on);
  if (on) toast("Orca isn't answering. " + api.unreachable, true);
  else toast("Connected again");
}
// Why the Pod did not do what was asked, in words.
function whyNot(r) {
  var why = r && r.why;
  if (why === "refused") return "The Pod didn't accept that.";
  if (why === "not_allowed") return "The host didn't allow that.";
  if (why === "item") return "That track is no longer in the queue.";
  if (why === "full") return "The queue is full.";
  if (why === "no_pod" || why === "host") return "No Pod is open in Orca.";
  return "That didn't work. Try again.";
}
var stopped = false;
function wholePage(text) { clear(document.body); toastEl = null; document.body.appendChild(el("div", "lost", text)); }
function expired() { stopped = true; wholePage(api.expired); }

// Every command that goes out and every answer to one is counted. A state that was asked for
// before the count changed may show the Pod from before the change, so it is not drawn (poll).
var changes = 0;
function send(body) {
  changes += 1;
  return api.command(body).then(function (r) { changes += 1; return r; }, function (e) { changes += 1; throw e; });
}
// What this side may do in the Pod, as the Pod's state says. The phone of a guest whose host
// has locked the queue or playback shows which, and a press on a locked control sends
// nothing and says why. A state without the field is from a host: everything is allowed.
var may = { queue: true, playback: true };
var STEERS = { play: 1, pause: 1, next: 1, previous: 1, seek: 1, jump: 1 };
function lockOf(what) {
  if (STEERS[what]) return may.playback ? "" : "The host has locked playback.";
  return may.queue ? "" : "The host has locked the queue.";
}
function showLocks(now) {
  var queue = !now || now.queue !== false, playback = !now || now.playback !== false;
  if (queue === may.queue && playback === may.playback) return;
  may = { queue: queue, playback: playback };
  document.body.classList.toggle("noqueue", !queue);
  document.body.classList.toggle("noplay", !playback);
  ["prev", "play", "next"].forEach(function (id) { locked(byId(id), !playback); });
  syncBalance();
  ["repeat", "shuffle", "clear"].forEach(function (id) { locked(byId(id), !queue); });
  setText("locks", !queue && !playback ? "The host has locked the queue and playback." : lockOf(!queue ? "add" : "play"));
}
function locked(control, on) {
  if (on) control.setAttribute("aria-disabled", "true"); else control.removeAttribute("aria-disabled");
}

// Sends a command for a control. The control shows that it waits and takes no second press
// until the answer is there. Resolves to "ok" only when the Pod carried the command out, to
// "no" when it refused, and to "lost" when no answer came.
function fire(control, body, lostWords) {
  var lock = lockOf(body.do);
  if (lock) { toast(lock, true); shake(control); return Promise.resolve("no"); }
  if (control) {
    if (control.getAttribute("aria-busy") === "true") return Promise.resolve("busy");
    control.setAttribute("aria-busy", "true");
  }
  return send(body).then(function (r) {
    if (control) control.removeAttribute("aria-busy");
    if (r && r.ok === true) { pollSoon(); return "ok"; }
    toast(whyNot(r), true); shake(control);
    return "no";
  }, function (e) {
    if (control) control.removeAttribute("aria-busy");
    if (e && e.message === "token") { expired(); return "lost"; }
    toast(lostWords || LOST, true); shake(control);
    return "lost";
  });
}

byId("prev").appendChild(icon("prev"));
byId("next").appendChild(icon("next"));
byId("libback").appendChild(icon("back"));
byId("prev").onclick = function () { fire(this, { do: "previous" }); };
byId("next").onclick = function () { fire(this, { do: "next" }); };
byId("shuffle").onclick = function () { fire(this, { do: "shuffle" }, LOST_QUEUE); };
// Balance gives everyone equal turns. The Pod's state says when it has nothing to do and why
// (the same words as the Pod screen); a state without the word is a host's of an older Orca.
var balanceWhy = { old_host: "The host's Orca is too old to balance the queue.", nothing: "Nothing to balance yet.", one_person: "Only one person has added tracks.", balanced: "Everyone already has equal turns." };
var balanceNow = "yes";
function syncBalance() {
  var button = byId("balance");
  button.title = balanceNow === "yes" ? "Give everyone equal turns" : (balanceWhy[balanceNow] || "");
  locked(button, !may.queue || balanceNow !== "yes");
}
function showBalance(what) {
  var now = what === undefined ? "yes" : what;
  if (now === balanceNow) return;
  balanceNow = now;
  syncBalance();
}
byId("balance").onclick = function () {
  if (may.queue && balanceNow !== "yes") { toast(balanceWhy[balanceNow] || "That didn't work. Try again.", true); shake(this); return; }
  fire(this, { do: "balance" }, LOST_QUEUE);
};
byId("clear").onclick = function () { if (confirm("Clear queue?")) fire(this, { do: "clear" }, LOST_QUEUE); };

var lastView = null;
// What the Pod last said it does, and what the button shows. They differ only while a press
// on the button has no answer.
var podPlays = false;
var playing = false;
var playWaits = false;
var lastArt, lastPlay, lastRep;
function showPlay(on) {
  var b = byId("play");
  only(b, icon(on ? "pause" : "play"));
  b.setAttribute("aria-label", on ? "Pause" : "Play");
  lastPlay = on;
}
showPlay(false);
// The button changes under the finger and is marked as waiting. Until the answer is there no
// state touches it, so it does not flip back and forth. When the Pod says no, or says nothing,
// it goes back to what the Pod last said.
byId("play").onclick = function () {
  if (playWaits) return;
  if (lockOf("play")) { fire(this, { do: "play" }); return; }
  var want = !playing;
  playWaits = true;
  playing = want; showPlay(want);
  fire(this, { do: want ? "play" : "pause" }).then(function (how) {
    playWaits = false;
    if (how !== "ok") { playing = podPlays; showPlay(podPlays); }
  });
};
var repeatMode = "off", repeatOrder = ["off", "track", "queue"];
byId("repeat").onclick = function () { var i = repeatOrder.indexOf(repeatMode); fire(this, { do: "repeat", mode: repeatOrder[(i + 1) % 3] }); };

// What became of each add, by its track. A row that is built again (the same search once
// more, the same track in a playlist) shows the same button and the same line, and a second
// press while the first has no answer is not a second add.
//
// The button claims nothing before the Pod answered: it waits, says so when the wait is long,
// and says "Added" only on the Pod's yes to this request. A refusal and a lost answer are said
// beside the button and stay there, and they are told apart: after a refusal nothing was
// added, after a lost answer the track may be in the queue. Nothing else settles a lost
// answer. That the track turns up in the queue does not: somebody else may have added it.
var adds = {};
function addKey(track) {
  var ref = get(track, "refs.0");
  return ref ? ref.provider + ":" + ref.id : (get(track, "title") || "") + "|" + (get(track, "artists") || []).join(",");
}
function addState(key) {
  if (!adds[key]) adds[key] = { how: "idle", slow: false, line: "", views: [] };
  return adds[key];
}
function paintAdd(key) {
  var s = adds[key];
  if (!s) return;
  // A button that has left the page is forgotten. One that is not on it yet is being built.
  s.views = s.views.filter(function (v) {
    if (v.button.isConnected) v.placed = true;
    return v.button.isConnected || !v.placed;
  });
  var word = s.how === "added" ? "Added" : (s.how === "sending" && s.slow ? "Adding\u2026" : "Add");
  s.views.forEach(function (v) {
    var b = v.button;
    if (b.textContent !== word) b.textContent = word;
    b.setAttribute("aria-label", word + " " + v.title);
    b.classList.toggle("done", s.how === "added");
    if (s.how === "sending") b.setAttribute("aria-busy", "true"); else b.removeAttribute("aria-busy");
    // While it waits and while it says "Added" the button takes no press. It keeps the focus.
    if (s.how === "idle") b.removeAttribute("aria-disabled"); else b.setAttribute("aria-disabled", "true");
    if (v.said.textContent !== s.line) v.said.textContent = s.line;
  });
  if (s.how === "idle" && !s.line && !s.views.length) delete adds[key];
}
function addTrack(track, title, usable) {
  var key = addKey(track);
  var s = addState(key);
  if (s.how !== "idle" || (usable && !usable())) return;
  var lock = lockOf("add");
  if (lock) { s.line = lock; paintAdd(key); return; }
  s.how = "sending"; s.slow = false; s.line = "";
  var slow = setTimeout(function () { s.slow = true; paintAdd(key); }, WAIT_MS);
  paintAdd(key);
  // A row that left the page while its add was on its way still has an outcome to tell.
  var shown = function () { return s.views.some(function (v) { return v.button.isConnected; }); };
  send({ do: "add", track: track }).then(function (r) {
    clearTimeout(slow);
    if (r && r.ok === true) {
      s.how = "added"; s.line = "";
      if (shown()) announce("Added " + title); else toast("Added " + title);
      setTimeout(function () { s.how = "idle"; paintAdd(key); }, HOLD_MS);
      paintAdd(key);
      pollSoon();
      return;
    }
    s.how = "idle"; s.line = "Not added. " + whyNot(r);
    if (!shown()) toast(title + " wasn't added. " + whyNot(r), true);
    paintAdd(key);
    s.views.forEach(function (v) { shake(v.button); });
  }, function (e) {
    clearTimeout(slow);
    if (e && e.message === "token") { expired(); return; }
    s.how = "idle"; s.line = LOST_QUEUE;
    if (!shown()) toast("No response for " + title + ". Check the queue before retrying.", true);
    paintAdd(key);
    s.views.forEach(function (v) { shake(v.button); });
  });
}
function addButton(track, row, title, usable) {
  var key = addKey(track);
  var b = el("button", null, "Add");
  var said = el("div", "outcome");
  said.setAttribute("role", "status");
  addState(key).views.push({ button: b, said: said, title: title, placed: false });
  b.onclick = function (e) { e.stopPropagation(); addTrack(track, title, usable); };
  row.appendChild(b);
  row.appendChild(said);
  paintAdd(key);
}
function hitRow(hit, i, usable) {
  var row = el("div", "result");
  var title = String(hit.title || get(hit, "track.title") || "Unknown");
  var thumb = el("div", "thumb");
  var meta = el("div", "meta");
  row.style.animationDelay = Math.min(i * 28, 260) + "ms";
  thumb.appendChild(cover(get(hit, "track.artwork")));
  meta.appendChild(el("div", "t", title));
  meta.appendChild(el("div", "a", (hit.artists || []).join(", ")));
  row.appendChild(thumb);
  row.appendChild(meta);
  addButton(hit.track, row, title, usable);
  return row;
}

// The queue, all of it. Each row is kept by the id of its item, so a change touches only the
// rows it is about: a finger that is on its way to a row still finds that row, the keyboard
// focus stays, and only a new row arrives.
var rowsById = {};
// Rows with a remove or a play-now that has no answer yet, or that the Pod agreed to and
// whose row is still on the page. They take no second press: a second remove would be
// refused, and once the rows have moved up a second tap would land on the neighbour.
var leaving = {};
var queueDrawn = false;
function setLeaving(id, on) {
  var row = rowsById[id];
  if (on) leaving[id] = true; else delete leaving[id];
  if (!row) return;
  row.classList.toggle("leaving", on);
  [row.jump, row.rm].forEach(function (b) { if (on) b.setAttribute("aria-disabled", "true"); else b.removeAttribute("aria-disabled"); });
}
function fillRow(row, it) {
  var title = String(get(it, "track.title") || "Unknown");
  var artists = (get(it, "track.artists") || []).join(", ");
  var art = String(get(it, "track.artwork") || "");
  if (row.t.textContent !== title) {
    row.t.textContent = title;
    row.jump.setAttribute("aria-label", "Play " + title + " now");
    row.rm.setAttribute("aria-label", "Remove " + title);
  }
  if (row.a.textContent !== artists) row.a.textContent = artists;
  if (row.art !== art) { only(row.thumb, cover(art)); row.art = art; }
}
function makeRow(it, id, arrives) {
  var row = el("div", arrives ? "item new" : "item");
  var meta = el("div", "meta");
  row.jump = el("button", "jump");
  row.jump.setAttribute("data-jump", id);
  row.thumb = el("div", "thumb");
  row.t = el("div", "t");
  row.a = el("div", "a");
  meta.appendChild(row.t);
  meta.appendChild(row.a);
  row.jump.appendChild(row.thumb);
  row.jump.appendChild(meta);
  row.rm = el("button", "rm");
  row.rm.setAttribute("data-remove", id);
  row.rm.appendChild(icon("x"));
  row.appendChild(row.jump);
  row.appendChild(row.rm);
  row.art = null;
  if (arrives) row.addEventListener("animationend", function () { row.classList.remove("new"); });
  fillRow(row, it);
  return row;
}
function renderQueue(up, total) {
  var box = byId("queue");
  if (!up.length) { clear(box); rowsById = {}; leaving = {}; queueDrawn = true; return; }
  var head = box.firstElementChild;
  if (!head || head.tagName !== "H2") { head = el("h2"); box.insertBefore(head, box.firstChild); }
  var count = Math.max(total || 0, up.length);
  var heading = "Up next (" + count + ")";
  if (head.textContent !== heading) head.textContent = heading;
  var held = document.activeElement;
  var heldId = held && box.contains(held) ? (held.getAttribute("data-jump") || held.getAttribute("data-remove")) : null;
  var heldJump = heldId !== null && held.hasAttribute("data-jump");
  var arriving = 0;
  up.forEach(function (it) { if (!rowsById[String(it.id || "")]) arriving += 1; });
  // A row or a few that arrive come in with a movement. The first list and a long one do not:
  // hundreds of rows that move at once tell nothing.
  var arrives = queueDrawn && arriving <= 5;
  var seen = {};
  var prev = head;
  up.forEach(function (it) {
    var id = String(it.id || "");
    seen[id] = true;
    var row = rowsById[id];
    if (!row) { row = makeRow(it, id, arrives); rowsById[id] = row; if (leaving[id]) setLeaving(id, true); }
    else fillRow(row, it);
    if (prev.nextSibling !== row) box.insertBefore(row, prev.nextSibling);
    prev = row;
  });
  Object.keys(rowsById).forEach(function (id) { if (!seen[id]) { rowsById[id].remove(); delete rowsById[id]; delete leaving[id]; } });
  // The Pod may send a part of a very long queue. Then the page says so, with both numbers.
  var more = box.more;
  if (count > up.length) {
    if (!more) { more = el("div", "dim"); box.more = more; }
    var words = "Showing the first " + up.length + " of " + count + " tracks.";
    if (more.textContent !== words) more.textContent = words;
    if (box.lastChild !== more) box.appendChild(more);
  } else if (more && more.parentNode) {
    more.remove();
  }
  queueDrawn = true;
  // A row that was moved in the page lost the focus by that alone.
  if (heldId !== null && document.activeElement === document.body && rowsById[heldId]) {
    (heldJump ? rowsById[heldId].jump : rowsById[heldId].rm).focus({ preventScroll: true });
  }
}
byId("queue").addEventListener("click", function (e) {
  var rm = e.target.closest("[data-remove]");
  var b = rm || e.target.closest("[data-jump]");
  if (!b) return;
  var id = b.getAttribute(rm ? "data-remove" : "data-jump");
  if (leaving[id]) return;
  setLeaving(id, true);
  fire(b, rm ? { do: "remove", item: id } : { do: "jump", item: id }, LOST_QUEUE).then(function (how) {
    // Agreed: the row stays as it is until a state comes without it. If none does, it takes
    // presses again after a while.
    if (how === "ok") setTimeout(function () { if (leaving[id]) setLeaving(id, false); }, LEAVE_MS);
    else setLeaving(id, false);
  });
});

// The window's look, as the app sent it with this state: the phone wears the same sky, the same
// ink at the horizon's turn, and a cover's ground when the cover is the light. Values are colours
// only (the app checks them), set as properties that ease on their own.
var worn = "";
function applyTheme(t) {
  if (!t || typeof t !== "object" || !t.stops || t.stops.length !== 6) return;
  var key = JSON.stringify(t);
  if (key === worn) return;
  worn = key;
  var root = document.documentElement.style;
  var stops = t.mode === "cover" ? [t.ground, t.ground, t.ground, t.ground, t.ground, t.ground] : t.stops;
  for (var i = 0; i < 6; i++) root.setProperty("--s" + (i + 1), stops[i]);
  root.setProperty("--fg", t.fg);
  root.setProperty("--fg-soft", t.fgSoft);
  root.setProperty("--rule", t.rule);
  root.setProperty("--rule-soft", t.ruleSoft);
  root.setProperty("--solid", t.solid);
  root.setProperty("--on-solid", t.onSolid);
  root.setProperty("--glass", t.dark ? "rgb(255 255 255 / 0.10)" : "rgb(255 255 255 / 0.28)");
  root.setProperty("--glass-strong", t.dark ? "rgb(255 255 255 / 0.16)" : "rgb(255 255 255 / 0.42)");
  document.documentElement.classList.toggle("dark", !!t.dark);
}
// Reactions to the playing track and its note (Orca 2.1). The four buttons show how many gave
// each and whether this side did; a second press takes it back. A note shows for six seconds
// when its track starts. Both need a Pod that has them (v.react).
var REACTS = [["love", "Love"], ["fire", "Fire"], ["laugh", "Funny"], ["wow", "Wow"]];
var reactBusy = false;
var shownNoteOf = null;
function renderReacts(v, cur) {
  var box = byId("reacts");
  var on = !!(v && v.react && cur);
  box.hidden = !on;
  if (!on) return;
  var all = (cur && cur.reactions) || [];
  while (box.firstChild) box.removeChild(box.firstChild);
  REACTS.forEach(function (pair) {
    var kind = pair[0], name = pair[1];
    var n = 0, mine = false;
    all.forEach(function (r) { if (r.reaction === kind) { n += 1; if (r.who === v.you) mine = true; } });
    var b = el("button", "react" + (mine ? " mine" : ""));
    b.type = "button";
    b.setAttribute("aria-pressed", mine ? "true" : "false");
    b.setAttribute("aria-label", name + (n > 0 ? ", " + n : "") + (mine ? ", yours" : ""));
    b.appendChild(icon(kind));
    if (n > 0) b.appendChild(el("span", "", String(n)));
    if (reactBusy) b.setAttribute("aria-disabled", "true");
    b.addEventListener("click", function () {
      if (reactBusy) return;
      reactBusy = true;
      send({ do: "react", item: cur.id, reaction: kind, on: !mine }).then(function (r) {
        reactBusy = false;
        if (r && r.ok === true) pollSoon(); else toast("Couldn't react. Try again.", true);
      }, function () { reactBusy = false; toast("No response. Try again.", true); });
    });
    box.appendChild(b);
  });
}
function renderNote(v, cur) {
  var id = cur ? cur.id : null;
  if (id === shownNoteOf) return;
  shownNoteOf = id;
  var p = byId("dedication");
  clearTimeout(renderNote.t);
  var note = cur && typeof cur.note === "string" ? cur.note : "";
  if (!note) { p.hidden = true; return; }
  var from = "";
  ((v && v.names) || []).forEach(function (who) { if (who.id === cur.added_by) from = String(who.name || ""); });
  while (p.firstChild) p.removeChild(p.firstChild);
  p.appendChild(el("span", "from", from ? "From " + from : "Note"));
  p.appendChild(el("span", "", note));
  p.hidden = false;
  renderNote.t = setTimeout(function () { p.hidden = true; }, 6000);
}
function render(v) {
  if (v && v.theme) applyTheme(v.theme);
  lastView = v;
  if (!v) {
    if (lastArt !== "__none") {
      setText("title", "No Pod");
      setText("artist", "Start or join a Pod in Orca.");
      only(byId("art"), icon("note"));
      renderQueue([], 0);
      lastArt = "__none"; lastRep = null;
    }
    podPlays = false;
    if (!playWaits) { playing = false; if (lastPlay !== false) showPlay(false); }
    byId("fill").style.width = "0";
    showLocks(null);
    showBalance(undefined);
    renderReacts(null, null);
    renderNote(null, null);
    return;
  }
  showLocks(v.may);
  showBalance(v.balance);
  var cur = get(v, "queue.current");
  renderReacts(v, cur);
  renderNote(v, cur);
  setText("title", String(get(cur, "track.title") || "Nothing is playing"));
  setText("artist", (get(cur, "track.artists") || []).join(", "));
  var art = String(get(cur, "track.artwork") || "");
  if (art !== lastArt) { only(byId("art"), cover(art)); lastArt = art; }
  podPlays = String(get(v, "playback.timeline.state") || "").toLowerCase() === "playing";
  if (!playWaits) { playing = podPlays; if (playing !== lastPlay) showPlay(playing); }
  var mode = String(get(v, "queue.repeat") || "off");
  repeatMode = repeatOrder.indexOf(mode) < 0 ? "off" : mode;
  if (repeatMode !== lastRep) { setText("repeat", "Repeat: " + repeatMode); lastRep = repeatMode; }
  var dur = Number(get(cur, "track.duration_ms")) || 0;
  var pos = Number(v.position_ms) || 0;
  byId("fill").style.width = dur > 0 ? Math.min(100, (pos / dur) * 100) + "%" : "0";
  renderQueue(get(v, "queue.upcoming") || [], Number(get(v, "queue.upcoming_total")) || 0);
}

// Search. The rows on show belong to the text in shownFor. From the first key of another text
// they are the results of an older search: they step back and take no press, until the field
// says that text again or new results come. A search that failed empties the list, keeps the
// text, says which of its two ways it failed, and offers to try again. It is never shown as a
// search that found nothing, and it never leaves the results of another text on show.
var searchTimer = 0;
var searchSeq = 0;
var shownFor = null;
function resultsUsable() { return shownFor !== null && byId("search").value.trim() === shownFor; }
function markResults() { byId("results").classList.toggle("stale", !resultsUsable()); }
function searchFailed(words) {
  clear(byId("results"));
  shownFor = null;
  setText("searchsaid", words);
  byId("searchretry").hidden = false;
}
function runSearch(q) {
  var seq = ++searchSeq;
  var box = byId("results");
  byId("searchretry").hidden = true;
  if (!q.trim()) { clear(box); shownFor = null; setText("searchsaid", ""); return; }
  var slow = setTimeout(function () { if (seq === searchSeq) setText("searchsaid", "Searching\u2026"); }, WAIT_MS);
  api.search(q).then(function (d) {
    clearTimeout(slow);
    if (seq !== searchSeq) return;
    if (d && d.error) { searchFailed("Search failed. Check that your music app is open on the computer."); return; }
    var hits = (d && d.hits) || [];
    clear(box);
    shownFor = q.trim();
    setText("searchsaid", hits.length ? "" : "No tracks found.");
    hits.slice(0, 25).forEach(function (hit, i) { box.appendChild(hitRow(hit, i, resultsUsable)); });
    markResults();
  }, function (e) {
    clearTimeout(slow);
    if (seq !== searchSeq) return;
    if (e && e.message === "token") { expired(); return; }
    searchFailed("Couldn't reach Orca. " + api.unreachable);
  });
}
byId("search").addEventListener("input", function (e) {
  var q = e.target.value;
  markResults();
  clearTimeout(searchTimer);
  searchTimer = setTimeout(function () { runSearch(q); }, 140);
});
byId("searchretry").onclick = function () { var field = byId("search"); runSearch(field.value); field.focus(); };

// The listener's own library, by shelf.
var libMode = null;
var libSeq = 0;
function note(text) { return el("div", "dim", text); }
function closeLibrary() { byId("lib").hidden = true; libMode = null; libSeq += 1; }
function libFailed(body, e) {
  if (e && e.message === "token") { expired(); return; }
  only(body, note("Couldn't load the library. " + api.unreachable));
}
function openLibrary() {
  var seq = ++libSeq;
  libMode = "shelves";
  byId("lib").hidden = false;
  byId("libname").textContent = "Your library";
  var body = byId("libbody");
  only(body, note("Loading\u2026"));
  api.library().then(function (r) {
    if (seq !== libSeq) return;
    if (!r || !r.signed_in) { only(body, note("Orca can't reach your library. On the computer, open Spotify from Orca, or sign in to TIDAL in Settings.")); return; }
    var shelves = r.shelves || [];
    if (!shelves.length) { only(body, note("Your library is empty.")); return; }
    clear(body);
    shelves.forEach(function (sh, i) {
      var row = el("div", "shelf");
      var thumb = el("div", "thumb");
      var meta = el("div", "meta");
      var open = function () { openShelf(sh.kind, sh.id, sh.name); };
      row.setAttribute("role", "button");
      row.tabIndex = 0;
      row.style.animationDelay = Math.min(i * 24, 260) + "ms";
      thumb.appendChild(cover(sh.artwork));
      meta.appendChild(el("div", "t", sh.name));
      meta.appendChild(el("div", "a", sh.by || (sh.count != null ? sh.count + " tracks" : "")));
      row.appendChild(thumb);
      row.appendChild(meta);
      row.onclick = open;
      row.onkeydown = function (e) { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); } };
      body.appendChild(row);
    });
    // A part of the library is not shown as all of it.
    if (r.failed) body.appendChild(note("Some of your library didn't load."));
    else if (r.more) body.appendChild(note("Your library has more playlists and albums than are shown here."));
  }, function (e) { if (seq === libSeq) libFailed(body, e); });
}
// The tracks of one shelf, a page at a time. While the Pod's computer names a next page the
// list ends in a button for it, so a long playlist is not shown as a short one.
function openShelf(kind, id, name) {
  var seq = ++libSeq;
  libMode = "tracks";
  byId("lib").hidden = false;
  byId("libname").textContent = name || "Tracks";
  var body = byId("libbody");
  only(body, note("Loading\u2026"));
  function page(from, button) {
    var failed = function (e) {
      if (seq !== libSeq) return;
      if (!button) { if (e) libFailed(body, e); else only(body, note("Couldn't load these tracks. Go back and open the list again.")); return; }
      if (e && e.message === "token") { expired(); return; }
      button.removeAttribute("aria-busy");
      toast("Couldn't load more tracks.", true);
    };
    api.shelf(kind, id, from).then(function (d) {
      if (seq !== libSeq) return;
      if (d && d.error) { failed(null); return; }
      var hits = (d && d.hits) || [];
      if (!button) {
        if (!hits.length) { only(body, note("No tracks here.")); return; }
        clear(body);
      } else {
        button.remove();
      }
      hits.forEach(function (hit, i) { body.appendChild(hitRow(hit, Math.min(i, 10))); });
      if (d && d.next && hits.length) {
        var more = el("button", "mini more", "Show more");
        more.onclick = function () {
          if (more.getAttribute("aria-busy") === "true") return;
          more.setAttribute("aria-busy", "true");
          page(String(d.next), more);
        };
        body.appendChild(more);
      }
    }, failed);
  }
  page(null, null);
}
byId("libbtn").onclick = function () { if (byId("lib").hidden) openLibrary(); else closeLibrary(); };
byId("libback").onclick = function () { if (libMode === "tracks") openLibrary(); else closeLibrary(); };

// The state, asked for again a second after each answer, so answers cannot pile up or arrive
// out of order when the way to Orca is slow. A state that cannot be drawn does not end the
// watch: the next one is asked for all the same, and when none can be drawn the page says so.
var polling = false;
var again = false;
var pollTimer = 0;
var undrawn = 0;
function poll() {
  if (stopped) return;
  if (polling) { again = true; return; }
  polling = true;
  clearTimeout(pollTimer);
  var at = changes;
  api.state().then(function (v) {
    offline(false);
    // A command went out or was answered while this state was on its way. It may be the Pod
    // from before the change, so it is not drawn and a new one is asked for at once.
    if (at !== changes) { again = true; return; }
    try {
      render(v);
      undrawn = 0;
    } catch (e) {
      undrawn += 1;
      if (undrawn === 3) toast("This page stopped updating. Reload it.", true);
    }
  }, function (e) {
    if (e && e.message === "token") expired(); else offline(true);
  }).then(function () {
    polling = false;
    if (stopped) return;
    var soon = again;
    again = false;
    pollTimer = setTimeout(poll, soon ? 0 : 1000);
  });
}
// Asks for the state now: after the Pod agreed to a change, so the page shows it at once.
function pollSoon() {
  if (stopped) return;
  if (polling) { again = true; return; }
  poll();
}
if (!api.ready) wholePage(api.unopened);
else poll();
// /control:core
</script></body></html>`;

export class ControlRoom {
  constructor(state) {
    this.state = state;
    this.meta = null; // { hostKey, token }
    this.queue = []; // calls waiting for the host to pull
    this.wakeHost = null; // resolve of a waiting pull
    this.pending = new Map(); // id -> resolve of a waiting call
    this.nextId = 1;
  }

  async load() {
    if (this.meta === null) this.meta = (await this.state.storage.get("meta")) ?? null;
    return this.meta;
  }

  async body(request, limit = MAX_BODY) {
    const length = Number(request.headers.get("content-length") ?? "0");
    if (length > limit) return null;
    try {
      return await request.json();
    } catch {
      return null;
    }
  }

  async touch() {
    await this.state.storage.setAlarm(Date.now() + ROOM_LIFETIME_MS);
  }

  async alarm() {
    // A quiet room is forgotten; waiting calls end.
    for (const resolve of this.pending.values()) resolve(json({ error: "room closed" }, 410));
    this.pending.clear();
    this.queue = [];
    await this.state.storage.deleteAll();
    this.meta = null;
  }

  async fetch(request) {
    const url = new URL(request.url);
    const action = url.pathname.slice(1);

    if (action === "open") {
      const data = await this.body(request);
      if (!data || typeof data.hostKey !== "string" || typeof data.token !== "string") {
        return json({ error: "bad open" }, 400);
      }
      this.meta = { hostKey: data.hostKey, token: data.token };
      await this.state.storage.put("meta", this.meta);
      await this.touch();
      return json({ ok: true });
    }

    const meta = await this.load();
    if (meta === null) return json({ error: "no room" }, 404);

    if (action === "pull") {
      if (!sameSecret(request.headers.get("x-orca-host-key") ?? "", meta.hostKey)) {
        return json({ error: "host key" }, 401);
      }
      await this.touch();
      const take = () => {
        const next = this.queue.shift();
        return next ? json({ call: next }) : null;
      };
      const now = take();
      if (now) return now;
      // Hold until a call arrives or the hold time passes.
      return await new Promise((resolve) => {
        const timer = setTimeout(() => {
          this.wakeHost = null;
          resolve(new Response(null, { status: 204 }));
        }, PULL_HOLD_MS);
        this.wakeHost = () => {
          clearTimeout(timer);
          this.wakeHost = null;
          resolve(take() ?? new Response(null, { status: 204 }));
        };
      });
    }

    if (action === "reply") {
      if (!sameSecret(request.headers.get("x-orca-host-key") ?? "", meta.hostKey)) {
        return json({ error: "host key" }, 401);
      }
      const data = await this.body(request, MAX_REPLY);
      if (!data || typeof data.id !== "number") return json({ error: "bad reply" }, 400);
      const resolve = this.pending.get(data.id);
      if (resolve) {
        this.pending.delete(data.id);
        resolve(json({ result: data.result ?? null }));
      }
      return json({ ok: true });
    }

    if (action === "call") {
      if (!sameSecret(request.headers.get("x-orca-token") ?? "", meta.token)) {
        return json({ error: "token" }, 401);
      }
      const data = await this.body(request);
      if (!data || typeof data.kind !== "string") return json({ error: "bad call" }, 400);
      await this.touch();
      const id = this.nextId++;
      this.queue.push({ id, kind: data.kind, payload: data.payload ?? null });
      if (this.wakeHost) this.wakeHost();
      return await new Promise((resolve) => {
        const timer = setTimeout(() => {
          this.pending.delete(id);
          // The phone is told that there was no answer. A call that the host has not taken yet
          // is taken back, so that it is not carried out after that.
          this.queue = this.queue.filter((waiting) => waiting.id !== id);
          resolve(json({ error: "the computer did not answer" }, 504));
        }, CALL_HOLD_MS);
        this.pending.set(id, (response) => {
          clearTimeout(timer);
          resolve(response);
        });
      });
    }

    return json({ error: "not found" }, 404);
  }
}

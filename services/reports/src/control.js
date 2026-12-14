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
  return new Response(PAGE, {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "content-security-policy":
        "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; img-src https: data:",
      "referrer-policy": "no-referrer",
      "x-content-type-options": "nosniff",
    },
  });
}

const PAGE = `<!doctype html>
<html lang="en"><head><meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
<meta name="color-scheme" content="light" /><meta name="theme-color" content="#fff7d9" /><title>Orca</title>
<style>
/* control:style */
:root { color-scheme: light; }
* { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
body {
  margin: 0; min-height: 100dvh; color: #49372d;
  font: 400 16px/22px "Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  background: #fff1d2;
  background: linear-gradient(in oklab 128deg, #fffbe9 0%, #fff7d9 20%, #fff1d2 40%, #ffe8bf 60%, #f8d4ac 82%, #f2c8ae 100%) fixed;
  display: flex; flex-direction: column; gap: 18px;
  padding: calc(22px + env(safe-area-inset-top)) calc(18px + env(safe-area-inset-right)) calc(22px + env(safe-area-inset-bottom)) calc(18px + env(safe-area-inset-left));
}
h1 { font: 600 15px/20px "Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: #49372d; margin: 0; }
.now { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; min-height: 52px; justify-content: center; }
.title, .artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.title { font: 600 22px/26px "Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: #49372d; }
.artist { color: #6b5749; }
.np { display: flex; gap: 14px; align-items: center; }
.art, .thumb { flex: 0 0 auto; overflow: hidden; background: rgb(73 55 45 / 0.06); border: 1px solid rgb(169 139 114 / 0.26); display: flex; align-items: center; justify-content: center; }
.art { width: 76px; height: 76px; border-radius: 12px; }
.thumb { width: 44px; height: 44px; border-radius: 8px; }
.art img, .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; opacity: 0; transition: opacity 400ms cubic-bezier(.33, 0, .67, 1); }
.art img.on, .thumb img.on { opacity: 1; }
.art svg { width: 30px; height: 30px; color: #6b5749; }
.thumb svg { width: 20px; height: 20px; color: #6b5749; }
.bar { height: 6px; border-radius: 999px; background: rgb(169 139 114 / 0.26); overflow: hidden; }
.bar > i { display: block; height: 100%; width: 0; background: #4a3a30; transition: width .5s linear; }
.row { display: flex; gap: 10px; }
button {
  flex: 1; display: flex; align-items: center; justify-content: center;
  border: 1px solid rgb(169 139 114 / 0.45); border-radius: 10px; background: rgb(255 255 255 / 0.28);
  -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); color: #49372d;
  font: 500 17px/1 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif; padding: 16px 0; cursor: pointer;
  transition: background 150ms cubic-bezier(.2, 0, 0, 1), transform 100ms cubic-bezier(.2, 0, 0, 1), opacity 150ms cubic-bezier(.2, 0, 0, 1);
}
button:active { transform: scale(0.97); background: rgb(73 55 45 / 0.14); }
button:focus-visible, .search:focus-visible { outline: 2px solid #4a3a30; outline-offset: 2px; }
button.wide { flex: 2; }
button.play { background: rgb(74 58 48 / 0.72); border-color: rgb(74 58 48 / 0.4); color: #fff6df; }
button.play:active { background: rgb(53 41 34 / 0.82); }
button svg { display: block; width: 24px; height: 24px; }
button[aria-busy="true"] { opacity: .72; }
.mini { font-size: 14px; color: #6b5749; padding: 12px 0; }
.search {
  width: 100%; border: 1px solid rgb(169 139 114 / 0.45); border-radius: 10px; background: rgb(255 255 255 / 0.42);
  -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); color: #49372d;
  font-size: 16px; padding: 14px 16px;
}
.search::placeholder { color: #6b5749; }
.said { margin: -8px 2px 0; color: #6b5749; font-size: 14px; }
.said:empty { display: none; }
@keyframes rowin { from { opacity: 0; transform: translateY(7px); } to { opacity: 1; transform: none; } }
.results, .queue, .lib { display: flex; flex-direction: column; gap: 0; }
.queue { margin-top: 4px; }
.queue h2 { font: 600 12px/16px "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: #6b5749; margin: 10px 0 2px; }
.result, .shelf, .item { display: flex; align-items: center; gap: 10px; border-top: 1px solid rgb(169 139 114 / 0.26); }
.result, .shelf { padding: 10px 2px; }
.result, .shelf, .item.new { animation: rowin 220ms cubic-bezier(0, 0, 0, 1) both; }
.meta { flex: 1; min-width: 0; text-align: left; }
.t { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.a { color: #6b5749; font-size: 14px; line-height: 20px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.result button { flex: 0 0 auto; min-width: 84px; padding: 13px 16px; border-radius: 8px; background: rgb(74 58 48 / 0.72); border-color: rgb(74 58 48 / 0.4); color: #fff6df; font-size: 15px; }
.result button.done { background: rgb(73 55 45 / 0.1); border-color: transparent; color: #49372d; }
/* What became of an add, under the row it belongs to. It stays until the next press. */
.result { flex-wrap: wrap; }
.outcome { flex: 0 0 100%; padding: 0 2px 2px 56px; color: #8a2f1f; font-size: 14px; line-height: 20px; }
.outcome:empty { display: none; }
/* A row of the queue: playing it now and removing it are two targets side by side, each at
   least 44 pixels, and neither inside the other. */
.item .jump { flex: 1; min-width: 0; min-height: 64px; gap: 10px; justify-content: flex-start; padding: 10px 2px; border: 0; border-radius: 8px; background: none; -webkit-backdrop-filter: none; backdrop-filter: none; font: inherit; color: inherit; }
.item .jump:active { transform: none; background: rgb(73 55 45 / 0.06); }
.item .rm { flex: 0 0 auto; width: 44px; height: 44px; padding: 0; margin-left: 6px; border-radius: 8px; background: rgb(255 255 255 / 0.30); color: #6b5749; }
.item .rm svg { width: 18px; height: 18px; }
.shelf { cursor: pointer; }
.shelf:active { background: rgb(73 55 45 / 0.06); }
.lost { color: #49372d; text-align: center; padding: 20px; }
.foot { color: #6b5749; font-size: 12px; text-align: center; margin-top: auto; }
@keyframes shake { 10%, 90% { transform: translateX(-1px); } 20%, 80% { transform: translateX(2px); } 30%, 50%, 70% { transform: translateX(-4px); } 40%, 60% { transform: translateX(4px); } }
.shake { animation: shake 300ms cubic-bezier(.36, .07, .19, .97); }
body.off > :not(.toast) { opacity: .5; transition: opacity 150ms cubic-bezier(.2, 0, 0, 1); }
.toast { position: fixed; left: 50%; bottom: calc(20px + env(safe-area-inset-bottom)); transform: translate(-50%, 16px); opacity: 0; max-width: 86%; padding: 12px 18px; border-radius: 12px; background: rgb(74 58 48 / 0.92); -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); color: #fff6df; font-size: 14px; box-shadow: 0 8px 24px rgb(73 55 45 / 0.3); pointer-events: none; z-index: 50; transition: opacity 150ms cubic-bezier(.2, 0, 0, 1), transform 220ms cubic-bezier(0, 0, 0, 1); }
.toast.show { opacity: 1; transform: translate(-50%, 0); }
.toast.bad { background: rgb(176 39 26 / 0.94); color: #fff; }
.libbtn { width: 100%; }
.dim { color: #6b5749; padding: 14px 2px; font-size: 14px; }
.libhead { display: flex; align-items: center; gap: 10px; padding: 2px 0 6px; }
.libback { flex: 0 0 auto; width: 44px; height: 44px; padding: 0; }
.libname { font: 600 15px/20px "Segoe UI Variable Display", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif; color: #49372d; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
/* Less motion when the phone asks for it: what happened is still shown, nothing travels. */
@media (prefers-reduced-motion: reduce) {
  .result, .shelf, .item.new, .shake { animation: none; }
  button, .toast, .bar > i, .art img, .thumb img { transition: none; }
  button:active { transform: none; }
  .toast { transform: translate(-50%, 0); }
}
/* /control:style */
</style></head><body>
<!-- control:body -->
<h1>Orca</h1>
<div class="np"><div class="art" id="art"></div><div class="now"><div class="title" id="title"></div><div class="artist" id="artist"></div></div></div>
<div class="bar"><i id="fill"></i></div>
<div class="row">
  <button id="prev" aria-label="Previous"></button>
  <button id="play" class="play wide" aria-label="Play"></button>
  <button id="next" aria-label="Next"></button>
</div>
<div class="row">
  <button class="mini" id="repeat">Repeat: off</button>
  <button class="mini" id="shuffle">Shuffle</button>
  <button class="mini" id="clear">Clear queue</button>
</div>
<input id="search" class="search" type="search" inputmode="search" autocomplete="off" placeholder="Search for a track to add" aria-label="Search for a track to add" />
<p class="said" id="searchsaid" role="status"></p>
<div class="results" id="results"></div>
<button class="mini libbtn" id="libbtn">My library</button>
<div class="lib" id="lib" hidden><div class="libhead"><button class="libback" id="libback" aria-label="Back"></button><span class="libname" id="libname">My library</span></div><div id="libbody"></div></div>
<div class="queue" id="queue"></div>
<!-- /control:body -->
<div class="foot">Controlling Orca over the internet.</div>
<script>
// The transport of the relay: every request is a call to the room, which the host answers.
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
  shelf: function (kind, id) { return call("shelf", { kind: kind, id: id }).then(function (r) { return r || { hits: [], error: true }; }); },
  unopened: "Open this page from the QR code in Orca.",
  expired: "This link has expired. Turn Web Control on in Orca again.",
  unreachable: "Check that Orca is still running and that Web Control is on."
};
// control:core
function byId(id) { return document.getElementById(id); }
function get(o, path) { return path.split(".").reduce(function (v, k) { return v == null ? v : v[k]; }, o); }
function esc(s) { var d = document.createElement("div"); d.textContent = s == null ? "" : String(s); return d.innerHTML; }
function svgIcon(inner) { return '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + inner + '</svg>'; }
var FILL = 'fill="currentColor" stroke="none"';
var IC = {
  prev: svgIcon('<path ' + FILL + ' d="M15.5 5.2v9.6a.5.5 0 0 1-.78.42l-7.2-4.8a.5.5 0 0 1 0-.84l7.2-4.8a.5.5 0 0 1 .78.42z"/><path d="M5 5v10"/>'),
  next: svgIcon('<path ' + FILL + ' d="M4.5 5.2v9.6a.5.5 0 0 0 .78.42l7.2-4.8a.5.5 0 0 0 0-.84l-7.2-4.8a.5.5 0 0 0-.78.42z"/><path d="M15 5v10"/>'),
  play: svgIcon('<path ' + FILL + ' d="M7 4.2v11.6a.6.6 0 0 0 .92.5l9.1-5.8a.6.6 0 0 0 0-1L7.92 3.7A.6.6 0 0 0 7 4.2z"/>'),
  pause: svgIcon('<path ' + FILL + ' d="M5.8 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6H5.8a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6zM11.6 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6h-2.6a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6z"/>'),
  x: svgIcon('<path d="M5 5l10 10M15 5L5 15"/>'),
  note: svgIcon('<circle cx="6.5" cy="14.5" r="2" ' + FILL + '/><circle cx="14" cy="12.5" r="2" ' + FILL + '/><path d="M8.5 14.5V6l7.5-1.6v8.1"/>'),
  back: svgIcon('<path d="M12 5l-5 5 5 5"/>')
};
function imgOn(e) { e.classList.add("on"); }
function imgErr(e) { e.outerHTML = IC.note; }
function cover(url) { return url ? '<img src="' + esc(url) + '" alt="" referrerpolicy="no-referrer" onload="imgOn(this)" onerror="imgErr(this)">' : IC.note; }

// How long a request may wait before the page shows that it is waiting, in milliseconds. An
// answer that comes sooner shows nothing.
var WAIT_MS = 180;
// How long "Added" stands on a button before the track can be added again.
var HOLD_MS = 1600;

var toastEl;
function toast(msg, bad) {
  if (!toastEl) { toastEl = document.createElement("div"); toastEl.className = "toast"; toastEl.setAttribute("role", "status"); document.body.appendChild(toastEl); }
  toastEl.textContent = msg; toastEl.classList.toggle("bad", !!bad); toastEl.classList.add("show");
  clearTimeout(toast.t); toast.t = setTimeout(function () { toastEl.classList.remove("show"); }, 3200);
}
function shake(el) { if (!el) return; el.classList.remove("shake"); void el.offsetWidth; el.classList.add("shake"); }
var wasOff = false;
function offline(on) {
  if (on === wasOff) return;
  wasOff = on; document.body.classList.toggle("off", on);
  if (on) toast("Orca is not answering. " + api.unreachable, true);
  else toast("Connected again");
}
// Why the Pod did not do what was asked, in words.
function whyNot(r) {
  var why = r && r.why;
  if (why === "refused") return "The Pod did not accept that.";
  if (why === "item") return "That track is no longer in the queue.";
  if (why === "no_pod" || why === "host") return "No Pod is running in Orca.";
  return "That did not work. Try again.";
}
// Sends a command. The button shows that it waits, and says so when the Pod refused. Resolves
// to true only when the Pod carried the command out.
function fire(el, body) {
  if (el) el.setAttribute("aria-busy", "true");
  return api.command(body).then(function (r) {
    if (el) el.removeAttribute("aria-busy");
    if (r && r.ok === true) return true;
    toast(whyNot(r), true); shake(el);
    return false;
  }, function (e) {
    if (el) el.removeAttribute("aria-busy");
    if (e && e.message === "token") expired(); else offline(true);
    shake(el);
    return false;
  });
}
function expired() { document.body.innerHTML = '<div class="lost">' + esc(api.expired) + '</div>'; }

byId("prev").innerHTML = IC.prev;
byId("next").innerHTML = IC.next;
byId("libback").innerHTML = IC.back;
byId("prev").onclick = function () { fire(this, { do: "previous" }); };
byId("next").onclick = function () { fire(this, { do: "next" }); };
byId("shuffle").onclick = function () { fire(this, { do: "shuffle" }); };
byId("clear").onclick = function () { if (confirm("Clear the upcoming queue?")) fire(this, { do: "clear" }); };

var lastView = null;
var playing = false;
var lastArt, lastPlay, lastRep;
function showPlay(on) {
  var b = byId("play");
  b.innerHTML = on ? IC.pause : IC.play;
  b.setAttribute("aria-label", on ? "Pause" : "Play");
  lastPlay = on;
}
showPlay(false);
// The button changes under the finger. When the Pod says no, it goes back to what the Pod does.
byId("play").onclick = function () {
  var want = !playing;
  playing = want; showPlay(want);
  fire(this, { do: want ? "play" : "pause" }).then(function (ok) {
    if (!ok) { lastPlay = null; render(lastView); }
  });
};
var repeatMode = "off", repeatOrder = ["off", "track", "queue"];
byId("repeat").onclick = function () { var i = repeatOrder.indexOf(repeatMode); fire(this, { do: "repeat", mode: repeatOrder[(i + 1) % 3] }); };

// How many times a track stands in the Pod's queue, the playing one counted. An add whose
// answer was lost is settled by this: one more than before means the Pod took it.
var lastQueue = [];
var unsettled = [];
function trackKey(track) {
  var ref = get(track, "refs.0");
  return ref ? ref.provider + ":" + ref.id : (get(track, "title") || "") + "|" + (get(track, "artists") || []).join(",");
}
function countOf(key) {
  var n = 0;
  lastQueue.forEach(function (it) { if (trackKey(it.track) === key) n += 1; });
  return n;
}
function settleLost() {
  unsettled = unsettled.filter(function (w) {
    if (countOf(w.key) <= w.before) return true;
    w.took();
    return false;
  });
}
// Adds a track. The button claims nothing before the Pod answered: it waits, says so when the
// wait is long, and says "Added" only on the Pod's yes. A refusal and a lost answer are said
// beside the button and stay there, and they are told apart: after a refusal nothing was added,
// after a lost answer the track may be in the queue, so the line sends the listener there first.
function addButton(track, row) {
  var b = document.createElement("button");
  var said = document.createElement("div");
  var busy = false;
  var key = trackKey(track);
  said.className = "outcome";
  said.setAttribute("role", "status");
  b.textContent = "Add";
  function added() {
    said.textContent = "";
    b.textContent = "Added"; b.classList.add("done");
    setTimeout(function () { b.textContent = "Add"; b.classList.remove("done"); }, HOLD_MS);
  }
  b.onclick = function (e) {
    e.stopPropagation();
    if (busy) return;
    busy = true;
    said.textContent = "";
    unsettled = unsettled.filter(function (w) { return w.button !== b; });
    b.setAttribute("aria-busy", "true");
    var before = countOf(key);
    var slow = setTimeout(function () { b.textContent = "Adding\u2026"; }, WAIT_MS);
    var rest = function () { clearTimeout(slow); busy = false; b.removeAttribute("aria-busy"); b.textContent = "Add"; };
    api.command({ do: "add", track: track }).then(function (r) {
      rest();
      if (r && r.ok === true) { added(); return; }
      said.textContent = "Not added. " + whyNot(r);
      shake(b);
    }, function (e) {
      rest();
      if (e && e.message === "token") { expired(); return; }
      said.textContent = "No answer from Orca. Look at the queue before you add it again.";
      unsettled.push({ button: b, key: key, before: before, took: added });
      shake(b);
    });
  };
  row.appendChild(b);
  row.appendChild(said);
}
function hitRow(hit, i) {
  var row = document.createElement("div");
  row.className = "result";
  row.style.animationDelay = Math.min(i * 28, 260) + "ms";
  row.innerHTML = '<div class="thumb">' + cover(get(hit, "track.artwork")) + '</div><div class="meta"><div class="t">' + esc(hit.title) + '</div><div class="a">' + esc((hit.artists || []).join(", ")) + '</div></div>';
  addButton(hit.track, row);
  return row;
}

// The queue. Each row is kept by the id of its item, so a change touches only the rows it is
// about: a finger that is on its way to a row still finds that row, the keyboard focus stays,
// and only a new row arrives.
var rowsById = {};
function rowSig(it) { return (get(it, "track.title") || "") + "|" + (get(it, "track.artists") || []).join(",") + "|" + (get(it, "track.artwork") || ""); }
function fillRow(row, it) {
  var title = get(it, "track.title") || "Unknown";
  var artists = (get(it, "track.artists") || []).join(", ");
  row.sig = rowSig(it);
  row.innerHTML =
    '<button class="jump" data-jump="' + esc(it.id) + '" aria-label="Play ' + esc(title) + ' now"><div class="thumb">' + cover(get(it, "track.artwork")) + '</div><div class="meta"><div class="t">' + esc(title) + '</div><div class="a">' + esc(artists) + '</div></div></button>' +
    '<button class="rm" data-remove="' + esc(it.id) + '" aria-label="Remove ' + esc(title) + '">' + IC.x + '</button>';
}
function renderQueue(up) {
  var box = byId("queue");
  var head = box.firstElementChild;
  if (!up.length) { box.innerHTML = ""; rowsById = {}; return; }
  if (!head || head.tagName !== "H2") { head = document.createElement("h2"); head.textContent = "Up next"; box.insertBefore(head, box.firstChild); }
  var held = document.activeElement;
  var heldKey = held && box.contains(held) ? (held.getAttribute("data-jump") ? "j" + held.getAttribute("data-jump") : "r" + held.getAttribute("data-remove")) : null;
  var seen = {};
  var prev = head;
  up.slice(0, 50).forEach(function (it) {
    var id = String(it.id || "");
    seen[id] = true;
    var row = rowsById[id];
    if (!row) {
      row = document.createElement("div");
      row.className = "item new";
      row.addEventListener("animationend", function () { row.classList.remove("new"); });
      fillRow(row, it);
      rowsById[id] = row;
    } else if (row.sig !== rowSig(it)) {
      fillRow(row, it);
    }
    if (prev.nextSibling !== row) box.insertBefore(row, prev.nextSibling);
    prev = row;
  });
  Object.keys(rowsById).forEach(function (id) { if (!seen[id]) { rowsById[id].remove(); delete rowsById[id]; } });
  // A row that was moved in the page lost the focus by that alone.
  if (heldKey && document.activeElement === document.body) {
    var again = box.querySelector(heldKey.charAt(0) === "j" ? '[data-jump="' + heldKey.slice(1) + '"]' : '[data-remove="' + heldKey.slice(1) + '"]');
    if (again) again.focus({ preventScroll: true });
  }
}
byId("queue").addEventListener("click", function (e) {
  var rm = e.target.closest("[data-remove]");
  if (rm) { fire(rm, { do: "remove", item: rm.getAttribute("data-remove") }); return; }
  var jp = e.target.closest("[data-jump]");
  if (jp) fire(jp, { do: "jump", item: jp.getAttribute("data-jump") });
});

function setText(id, t) { var el = byId(id); if (el.textContent !== t) el.textContent = t; }
function render(v) {
  lastView = v;
  if (!v) {
    if (lastArt !== "__none") {
      setText("title", "No Pod");
      setText("artist", "Start or join a Pod in Orca.");
      byId("art").innerHTML = IC.note;
      renderQueue([]);
      lastArt = "__none"; lastRep = null;
    }
    if (lastPlay !== false) showPlay(false);
    byId("fill").style.width = "0";
    return;
  }
  var cur = get(v, "queue.current");
  setText("title", get(cur, "track.title") || "Nothing is playing");
  setText("artist", (get(cur, "track.artists") || []).join(", "));
  var art = get(cur, "track.artwork") || "";
  if (art !== lastArt) { byId("art").innerHTML = cover(art); lastArt = art; }
  playing = String(get(v, "playback.timeline.state") || "").toLowerCase() === "playing";
  if (playing !== lastPlay) showPlay(playing);
  repeatMode = get(v, "queue.repeat") || "off";
  if (repeatMode !== lastRep) { setText("repeat", "Repeat: " + repeatMode); lastRep = repeatMode; }
  lastQueue = (cur ? [cur] : []).concat(get(v, "queue.upcoming") || []);
  settleLost();
  var dur = get(cur, "track.duration_ms") || 0;
  var pos = v.position_ms || 0;
  byId("fill").style.width = dur > 0 ? Math.min(100, (pos / dur) * 100) + "%" : "0";
  renderQueue(get(v, "queue.upcoming") || []);
}

// Search. An answer for an older text is dropped, and a search that failed says so and is
// not shown as a search that found nothing.
var searchTimer = 0;
var searchSeq = 0;
function runSearch(q) {
  var seq = ++searchSeq;
  var box = byId("results");
  if (!q.trim()) { box.innerHTML = ""; setText("searchsaid", ""); return; }
  var slow = setTimeout(function () { if (seq === searchSeq) setText("searchsaid", "Searching\u2026"); }, WAIT_MS);
  api.search(q).then(function (d) {
    clearTimeout(slow);
    if (seq !== searchSeq) return;
    var hits = (d && d.hits) || [];
    box.innerHTML = "";
    if (d && d.error) { setText("searchsaid", "The search did not work. Check that your music app is open on the computer."); return; }
    setText("searchsaid", hits.length ? "" : "No tracks found.");
    hits.slice(0, 25).forEach(function (hit, i) { box.appendChild(hitRow(hit, i)); });
  }, function (e) {
    clearTimeout(slow);
    if (seq !== searchSeq) return;
    if (e && e.message === "token") { expired(); return; }
    setText("searchsaid", "The search did not reach Orca. " + api.unreachable);
  });
}
byId("search").addEventListener("input", function (e) {
  var q = e.target.value;
  clearTimeout(searchTimer);
  searchTimer = setTimeout(function () { runSearch(q); }, 140);
});

// The listener's own library, by shelf.
var libMode = null;
var libSeq = 0;
function closeLibrary() { byId("lib").hidden = true; libMode = null; libSeq += 1; }
function libFailed(body, e) {
  if (e && e.message === "token") { expired(); return; }
  body.innerHTML = '<div class="dim">' + esc("The library did not load. " + api.unreachable) + '</div>';
}
function openLibrary() {
  var seq = ++libSeq;
  libMode = "shelves";
  byId("lib").hidden = false;
  byId("libname").textContent = "My library";
  var body = byId("libbody");
  body.innerHTML = '<div class="dim">Loading\u2026</div>';
  api.library().then(function (r) {
    if (seq !== libSeq) return;
    if (!r || !r.signed_in) { body.innerHTML = '<div class="dim">Orca cannot reach your library. On the computer, open Spotify from Orca, or sign in to TIDAL in Settings.</div>'; return; }
    var shelves = r.shelves || [];
    if (!shelves.length) { body.innerHTML = '<div class="dim">Your library is empty.</div>'; return; }
    body.innerHTML = "";
    shelves.forEach(function (sh, i) {
      var row = document.createElement("div");
      row.className = "shelf";
      row.setAttribute("role", "button");
      row.tabIndex = 0;
      row.style.animationDelay = Math.min(i * 24, 260) + "ms";
      var sub = sh.by || (sh.count != null ? sh.count + " tracks" : "");
      row.innerHTML = '<div class="thumb">' + cover(sh.artwork) + '</div><div class="meta"><div class="t">' + esc(sh.name) + '</div><div class="a">' + esc(sub) + '</div></div>';
      row.onclick = function () { openShelf(sh.kind, sh.id, sh.name); };
      row.onkeydown = function (e) { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); openShelf(sh.kind, sh.id, sh.name); } };
      body.appendChild(row);
    });
  }, function (e) { if (seq === libSeq) libFailed(body, e); });
}
function openShelf(kind, id, name) {
  var seq = ++libSeq;
  libMode = "tracks";
  byId("lib").hidden = false;
  byId("libname").textContent = name || "Tracks";
  var body = byId("libbody");
  body.innerHTML = '<div class="dim">Loading\u2026</div>';
  api.shelf(kind, id).then(function (d) {
    if (seq !== libSeq) return;
    var hits = (d && d.hits) || [];
    if (d && d.error) { body.innerHTML = '<div class="dim">These tracks did not load. Go back and open the list again.</div>'; return; }
    if (!hits.length) { body.innerHTML = '<div class="dim">No tracks here.</div>'; return; }
    body.innerHTML = "";
    hits.forEach(function (hit, i) { body.appendChild(hitRow(hit, Math.min(i, 10))); });
  }, function (e) { if (seq === libSeq) libFailed(body, e); });
}
byId("libbtn").onclick = function () { if (byId("lib").hidden) openLibrary(); else closeLibrary(); };
byId("libback").onclick = function () { if (libMode === "tracks") openLibrary(); else closeLibrary(); };

// The state, asked for again a second after each answer, so answers cannot pile up or arrive
// out of order when the way to Orca is slow.
var stopped = false;
function poll() {
  api.state().then(function (v) { offline(false); render(v); }, function (e) {
    if (e && e.message === "token") { stopped = true; expired(); } else offline(true);
  }).then(function () { if (!stopped) setTimeout(poll, 1000); });
}
if (!api.ready) document.body.innerHTML = '<div class="lost">' + esc(api.unopened) + '</div>';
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

  async body(request) {
    const length = Number(request.headers.get("content-length") ?? "0");
    if (length > MAX_BODY) return null;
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
      const data = await this.body(request);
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

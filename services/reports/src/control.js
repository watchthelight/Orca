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
<meta name="color-scheme" content="dark" /><title>Orca control</title>
<style>
:root{color-scheme:light}*{box-sizing:border-box;-webkit-tap-highlight-color:transparent}
body{margin:0;min-height:100dvh;color:#49372d;font:400 16px/22px "Segoe UI Variable Text","Segoe UI Variable","Segoe UI",system-ui,sans-serif;background:#fff1d2;background:linear-gradient(in oklab 128deg,#fffbe9 0%,#fff7d9 20%,#fff1d2 40%,#ffe8bf 60%,#f8d4ac 82%,#f2c8ae 100%) fixed;display:flex;flex-direction:column;gap:18px;padding:22px 18px calc(22px + env(safe-area-inset-bottom))}
h1{font:600 12px/16px "Segoe UI Variable","Segoe UI",system-ui,sans-serif;letter-spacing:.04em;text-transform:uppercase;color:#6b5749;margin:0}
.np{display:flex;gap:14px;align-items:center}
.now{flex:1;min-width:0;display:flex;flex-direction:column;gap:4px;min-height:52px;justify-content:center}.title{font:600 22px/26px "Segoe UI Variable Display","Segoe UI Variable","Segoe UI",system-ui,sans-serif;color:#49372d;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.artist{color:#6b5749;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.art,.thumb{flex:0 0 auto;overflow:hidden;background:rgb(73 55 45 / 0.06);border:1px solid rgb(169 139 114 / 0.26);display:flex;align-items:center;justify-content:center}
.art{width:76px;height:76px;border-radius:12px}.thumb{width:44px;height:44px;border-radius:8px}
.art img,.thumb img{width:100%;height:100%;object-fit:cover;display:block}
.art svg{width:30px;height:30px;color:#6b5749}.thumb svg{width:20px;height:20px;color:#6b5749}
.bar{height:6px;border-radius:999px;background:rgb(169 139 114 / 0.26);overflow:hidden}.bar>i{display:block;height:100%;width:0;background:#4a3a30;transition:width .5s linear}
.row{display:flex;gap:10px}button{flex:1;display:flex;align-items:center;justify-content:center;border:1px solid rgb(169 139 114 / 0.45);border-radius:10px;background:rgb(255 255 255 / 0.28);-webkit-backdrop-filter:blur(16px);backdrop-filter:blur(16px);color:#49372d;font:500 17px/1 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;padding:16px 0;cursor:pointer;transition:background 150ms cubic-bezier(.2,0,0,1),transform 100ms cubic-bezier(.2,0,0,1)}
button:active{transform:scale(.98);background:rgb(73 55 45 / 0.14)}button.wide{flex:2}button.play{background:rgb(74 58 48 / 0.72);border-color:rgb(74 58 48 / 0.4);color:#fff6df}button.play:active{background:rgb(53 41 34 / 0.82)}.mini{font-size:14px;color:#6b5749;padding:12px 0}
button svg{display:block;width:24px;height:24px}.mini svg{width:20px;height:20px}.rm svg{width:18px;height:18px}
.search{width:100%;border:1px solid rgb(169 139 114 / 0.45);border-radius:10px;background:rgb(255 255 255 / 0.42);-webkit-backdrop-filter:blur(16px);backdrop-filter:blur(16px);color:#49372d;font-size:16px;padding:14px 16px}.search::placeholder{color:#6b5749}
@keyframes rowin{from{opacity:0;transform:translateY(7px)}to{opacity:1;transform:none}}
.results{display:flex;flex-direction:column;gap:0}.result{animation:rowin 220ms cubic-bezier(0,0,0,1) both}.result{display:flex;align-items:center;gap:10px;padding:10px 2px;border-top:1px solid rgb(169 139 114 / 0.26)}
.result .meta{flex:1;min-width:0}.result .t{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.result .a{color:#6b5749;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.result button{flex:0 0 auto;padding:10px 16px;border-radius:8px;background:rgb(74 58 48 / 0.72);border-color:rgb(74 58 48 / 0.4);color:#fff6df;font-size:15px}.result button:disabled{background:rgb(73 55 45 / 0.1);border-color:transparent;color:#6b5749}
.queue{display:flex;flex-direction:column;gap:0;margin-top:4px}.queue h2{font:600 12px/16px "Segoe UI Variable","Segoe UI",system-ui,sans-serif;color:#6b5749;margin:10px 0 2px}
.item{display:flex;align-items:center;gap:10px;padding:10px 2px;border-top:1px solid rgb(169 139 114 / 0.26);cursor:pointer}.item .meta{flex:1;min-width:0}.item .t{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.item .a{color:#6b5749;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.item .rm{flex:0 0 auto;border:1px solid rgb(169 139 114 / 0.45);border-radius:8px;background:rgb(255 255 255 / 0.30);color:#c42b1c;font-size:20px;line-height:1;padding:6px 13px;cursor:pointer}.item:active{background:rgb(73 55 45 / 0.06)}
.lost{color:#c42b1c;text-align:center;padding:20px}.foot{color:#6b5749;font-size:12px;text-align:center;margin-top:auto}
.libbtn{width:100%}.dim{color:#6b5749;padding:14px 2px;font-size:14px}
.lib{display:flex;flex-direction:column;gap:0}
.libhead{display:flex;align-items:center;gap:10px;padding:2px 0 6px}
.libback{flex:0 0 auto;width:auto;padding:8px 12px}.libname{font:600 15px/20px "Segoe UI Variable Display","Segoe UI Variable","Segoe UI",system-ui,sans-serif;color:#49372d;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.shelf{display:flex;align-items:center;gap:10px;padding:10px 2px;border-top:1px solid rgb(169 139 114 / 0.26);cursor:pointer;animation:rowin 220ms cubic-bezier(0,0,0,1) both}.shelf .meta{flex:1;min-width:0}.shelf .t{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.shelf .a{color:#6b5749;font-size:14px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.shelf:active{background:rgb(73 55 45 / 0.06)}
.queue .item{animation:rowin 220ms cubic-bezier(0,0,0,1) both}
.art img,.thumb img{opacity:0;transition:opacity 400ms cubic-bezier(.33,0,.67,1)}.art img.on,.thumb img.on{opacity:1}
button[aria-busy="true"]{opacity:.72}
@keyframes shake{10%,90%{transform:translateX(-1px)}20%,80%{transform:translateX(2px)}30%,50%,70%{transform:translateX(-4px)}40%,60%{transform:translateX(4px)}}
.shake{animation:shake 300ms cubic-bezier(.36,.07,.19,.97)}
body.off{opacity:.5;filter:saturate(.72);transition:opacity 150ms cubic-bezier(.2,0,0,1),filter 150ms cubic-bezier(.2,0,0,1)}
.toast{position:fixed;left:50%;bottom:calc(20px + env(safe-area-inset-bottom));transform:translate(-50%,16px);opacity:0;max-width:86%;padding:12px 18px;border-radius:12px;background:rgb(74 58 48 / 0.92);-webkit-backdrop-filter:blur(16px);backdrop-filter:blur(16px);color:#fff6df;font-size:14px;box-shadow:0 8px 24px rgb(73 55 45 / 0.3);pointer-events:none;z-index:50;transition:opacity 150ms cubic-bezier(.2,0,0,1),transform 220ms cubic-bezier(0,0,0,1)}
.toast.show{opacity:1;transform:translate(-50%,0)}.toast.bad{background:rgb(176 39 26 / 0.94);color:#fff}
</style></head><body>
<h1>ORCA &middot; control</h1>
<div class="np"><div class="art" id="art"></div><div class="now"><div class="title" id="title">&mdash;</div><div class="artist" id="artist"></div></div></div>
<div class="bar"><i id="fill"></i></div>
<div class="row"><button id="prev" aria-label="Previous"></button><button id="play" class="play wide" aria-label="Play or pause"></button><button id="next" aria-label="Next"></button></div>
<div class="row"><button class="mini" id="repeat">Repeat: off</button><button class="mini" id="shuffle">Shuffle</button><button class="mini" id="clear">Clear queue</button></div>
<input id="search" class="search" type="search" inputmode="search" autocomplete="off" placeholder="Search for a track to add" />
<div class="results" id="results"></div>
<button class="mini libbtn" id="libbtn">My library</button>
<div class="lib" id="lib" hidden><div class="libhead"><button class="libback" id="libback" aria-label="Back"></button><span class="libname" id="libname">My library</span></div><div id="libbody"></div></div>
<div class="queue" id="queue"></div>
<div class="foot">Controlling Orca over the internet.</div>
<script>
var parts=location.pathname.split("/");var room=parts[2]||"";
var token=new URLSearchParams(location.hash.slice(1)).get("t")||"";
function get(o,p){return p.split(".").reduce(function(v,k){return v==null?v:v[k]},o)}
function esc(s){var d=document.createElement("div");d.textContent=s==null?"":String(s);return d.innerHTML}
function call(kind,payload){return fetch("/v1/control/"+room+"/call",{method:"POST",headers:{"content-type":"application/json","x-orca-token":token},body:JSON.stringify({kind:kind,payload:payload||null})}).then(function(r){if(r.status===401)throw new Error("token");return r.json()})}
function cmd(b){return call("command",b).then(function(d){return d.result||{}})}
function svgIcon(inner){return '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'+inner+'</svg>'}
var FILL='fill="currentColor" stroke="none"';
var IC={
prev:svgIcon('<path '+FILL+' d="M15.5 5.2v9.6a.5.5 0 0 1-.78.42l-7.2-4.8a.5.5 0 0 1 0-.84l7.2-4.8a.5.5 0 0 1 .78.42z"/><path d="M5 5v10"/>'),
next:svgIcon('<path '+FILL+' d="M4.5 5.2v9.6a.5.5 0 0 0 .78.42l7.2-4.8a.5.5 0 0 0 0-.84l-7.2-4.8a.5.5 0 0 0-.78.42z"/><path d="M15 5v10"/>'),
play:svgIcon('<path '+FILL+' d="M7 4.2v11.6a.6.6 0 0 0 .92.5l9.1-5.8a.6.6 0 0 0 0-1L7.92 3.7A.6.6 0 0 0 7 4.2z"/>'),
pause:svgIcon('<path '+FILL+' d="M5.8 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6H5.8a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6zM11.6 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6h-2.6a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6z"/>'),
x:svgIcon('<path d="M5 5l10 10M15 5L5 15"/>'),
note:svgIcon('<circle cx="6.5" cy="14.5" r="2" '+FILL+'/><circle cx="14" cy="12.5" r="2" '+FILL+'/><path d="M8.5 14.5V6l7.5-1.6v8.1"/>'),
back:svgIcon('<path d="M12 5l-5 5 5 5"/>')};
function imgOn(e){e.classList.add("on")}
function imgErr(e){e.outerHTML=IC.note}
function cover(url){return url?'<img src="'+esc(url)+'" alt="" referrerpolicy="no-referrer" onload="imgOn(this)" onerror="imgErr(this)">':IC.note}
var toastEl;function toast(msg,bad){if(!toastEl){toastEl=document.createElement("div");toastEl.className="toast";document.body.appendChild(toastEl)}toastEl.textContent=msg;toastEl.classList.toggle("bad",!!bad);toastEl.classList.add("show");clearTimeout(toast.t);toast.t=setTimeout(function(){toastEl.classList.remove("show")},2200)}
function shake(el){if(!el)return;el.classList.remove("shake");void el.offsetWidth;el.classList.add("shake")}
var wasOff=false;function offline(on){if(on===wasOff)return;wasOff=on;document.body.classList.toggle("off",on);if(on)toast("Reconnecting to Orca\u2026",true)}
function fire(el,body){if(el)el.setAttribute("aria-busy","true");return cmd(body).then(function(r){if(el)el.removeAttribute("aria-busy");if(!r||r.ok===false){toast(r&&r.why==="refused"?"Orca would not do that":"That did not work",true);shake(el)}return r||{}}).catch(function(){if(el)el.removeAttribute("aria-busy");offline(true);shake(el);return{}})}
document.getElementById("prev").innerHTML=IC.prev;document.getElementById("next").innerHTML=IC.next;document.getElementById("play").innerHTML=IC.play;
document.getElementById("prev").onclick=function(){fire(this,{do:"previous"})};
document.getElementById("next").onclick=function(){fire(this,{do:"next"})};
document.getElementById("shuffle").onclick=function(){fire(this,{do:"shuffle"})};
document.getElementById("clear").onclick=function(){if(confirm("Clear the upcoming queue?"))fire(this,{do:"clear"})};
var playing=false;document.getElementById("play").onclick=function(){playing=!playing;lastPlay=playing;document.getElementById("play").innerHTML=playing?IC.pause:IC.play;fire(this,{do:playing?"play":"pause"})};
var repeatMode="off",repeatOrder=["off","track","queue"];
document.getElementById("repeat").onclick=function(){var i=repeatOrder.indexOf(repeatMode);fire(this,{do:"repeat",mode:repeatOrder[(i+1)%3]})};
document.getElementById("queue").addEventListener("click",function(e){var rm=e.target.closest("[data-remove]");if(rm){e.stopPropagation();fire(rm,{do:"remove",item:rm.getAttribute("data-remove")});return}var jp=e.target.closest("[data-jump]");if(jp)fire(jp,{do:"jump",item:jp.getAttribute("data-jump")})});
function trackLine(it){var t=get(it,"track.title")||"Unknown";var a=(get(it,"track.artists")||[]).join(", ");var id=it.id||"";return '<div class="item" data-jump="'+esc(id)+'"><div class="thumb">'+cover(get(it,"track.artwork"))+'</div><div class="meta"><div class="t">'+esc(t)+'</div><div class="a">'+esc(a)+'</div></div><button class="rm" data-remove="'+esc(id)+'" aria-label="Remove">'+IC.x+'</button></div>'}
var lastArt,lastPlay,lastRep,lastQ;function setText(id,t){var el=document.getElementById(id);if(el.textContent!==t)el.textContent=t}
function render(v){if(!v){if(lastArt!=="__none"){setText("title","No Pod");setText("artist","Start or join a Pod in Orca.");document.getElementById("art").innerHTML=IC.note;document.getElementById("queue").innerHTML="";lastArt="__none";lastPlay=null;lastRep=null;lastQ=null}document.getElementById("fill").style.width="0";return}
var cur=get(v,"queue.current");setText("title",get(cur,"track.title")||"Nothing playing");setText("artist",(get(cur,"track.artists")||[]).join(", "));
var art=get(cur,"track.artwork")||"";if(art!==lastArt){document.getElementById("art").innerHTML=cover(art);lastArt=art}
var st=get(v,"playback.timeline.state");playing=st==="Playing";if(playing!==lastPlay){document.getElementById("play").innerHTML=playing?IC.pause:IC.play;lastPlay=playing}
repeatMode=get(v,"queue.repeat")||"off";if(repeatMode!==lastRep){setText("repeat","Repeat: "+repeatMode);lastRep=repeatMode}
var dur=get(cur,"track.duration_ms")||0;var pos=v.position_ms||0;document.getElementById("fill").style.width=dur>0?Math.min(100,(pos/dur)*100)+"%":"0";
var up=get(v,"queue.upcoming")||[];var sig=(get(v,"queue.rev")||0)+"|"+(get(cur,"id")||"")+"|"+up.length;if(sig!==lastQ){document.getElementById("queue").innerHTML=(up.length?'<h2>Up next</h2>'+up.slice(0,50).map(trackLine).join(""):"");lastQ=sig}}
var searchTimer=0,searchSeq=0;
function renderResults(hits,seq){if(seq!==searchSeq)return;var box=document.getElementById("results");if(!hits||!hits.length){box.innerHTML="";return}box.innerHTML="";hits.slice(0,25).forEach(function(hit,i){var row=document.createElement("div");row.className="result";row.style.animationDelay=Math.min(i*28,260)+"ms";row.innerHTML='<div class="thumb">'+cover(get(hit,"track.artwork"))+'</div><div class="meta"><div class="t">'+esc(hit.title)+'</div><div class="a">'+esc((hit.artists||[]).join(", "))+"</div></div>";var b=document.createElement("button");b.textContent="Add";b.onclick=function(){b.disabled=true;b.textContent="Added";cmd({do:"add",track:hit.track}).then(function(r){if(!r||!r.ok){b.disabled=false;b.textContent="Add"}})};row.appendChild(b);box.appendChild(row)})}
function runSearch(q){var seq=++searchSeq;if(!q.trim()){renderResults([],seq);return}call("search",{q:q}).then(function(d){renderResults(get(d,"result.hits"),seq)}).catch(function(){})}
document.getElementById("search").addEventListener("input",function(e){var q=e.target.value;clearTimeout(searchTimer);searchTimer=setTimeout(function(){runSearch(q)},140)});
document.getElementById("libback").innerHTML=IC.back;
var libMode=null;
function closeLibrary(){document.getElementById("lib").hidden=true;libMode=null}
function openLibrary(){
  libMode="shelves";var lib=document.getElementById("lib");lib.hidden=false;
  document.getElementById("libname").textContent="My library";
  var body=document.getElementById("libbody");body.innerHTML='<div class="dim">Loading\u2026</div>';
  call("library").then(function(d){var r=d.result||{};
    if(!r.signed_in){body.innerHTML='<div class="dim">Sign in to your music app on the computer to see your library.</div>';return}
    var shelves=r.shelves||[];if(!shelves.length){body.innerHTML='<div class="dim">Your library is empty.</div>';return}
    body.innerHTML="";shelves.forEach(function(s,i){var row=document.createElement("div");row.className="shelf";row.style.animationDelay=Math.min(i*24,260)+"ms";
      var sub=s.by||(s.count!=null?s.count+" tracks":"");
      row.innerHTML='<div class="thumb">'+cover(s.artwork)+'</div><div class="meta"><div class="t">'+esc(s.name)+'</div><div class="a">'+esc(sub)+'</div></div>';
      row.onclick=function(){openShelf(s.kind,s.id,s.name)};body.appendChild(row)});
  }).catch(function(){body.innerHTML='<div class="dim">Could not load the library.</div>'})}
function openShelf(kind,id,name){libMode="tracks";document.getElementById("lib").hidden=false;
  document.getElementById("libname").textContent=name||"Tracks";
  var body=document.getElementById("libbody");body.innerHTML='<div class="dim">Loading\u2026</div>';
  call("shelf",{kind:kind,id:id}).then(function(d){var hits=get(d,"result.hits")||[];
    if(!hits.length){body.innerHTML='<div class="dim">No tracks here.</div>';return}
    body.innerHTML="";hits.forEach(function(hit,i){var row=document.createElement("div");row.className="result";row.style.animationDelay=Math.min(i*24,260)+"ms";
      row.innerHTML='<div class="thumb">'+cover(get(hit,"track.artwork"))+'</div><div class="meta"><div class="t">'+esc(hit.title)+'</div><div class="a">'+esc((hit.artists||[]).join(", "))+'</div></div>';
      var b=document.createElement("button");b.textContent="Add";b.onclick=function(e){e.stopPropagation();b.disabled=true;b.textContent="Added";cmd({do:"add",track:hit.track}).then(function(r){if(!r||!r.ok){b.disabled=false;b.textContent="Add"}})};
      row.appendChild(b);body.appendChild(row)});
  }).catch(function(){body.innerHTML='<div class="dim">Could not load.</div>'})}
document.getElementById("libbtn").onclick=function(){if(document.getElementById("lib").hidden)openLibrary();else closeLibrary()};
document.getElementById("libback").onclick=function(){if(libMode==="tracks")openLibrary();else closeLibrary()};
function poll(){call("state").then(function(d){if(d&&d.error){offline(true);return}offline(false);render(d.result)}).catch(function(e){if(e.message==="token")document.body.innerHTML='<div class="lost">This link has expired. Open Web Control in Orca again.</div>';else offline(true)})}
if(!room||!token){document.body.innerHTML='<div class="lost">Open this from the QR code in Orca.</div>'}else{poll();setInterval(poll,1000)}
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

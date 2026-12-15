// <wtl> project: orca | file: services/reports/src/index.js | author: watchthelight </wtl>
// Orca's report service at https://api.orca.watchthelight.org.
//
// It takes three kinds of report, each only when a listener chose to send it from Orca:
//   POST /v1/logs   "Send logs": the end of Orca's log and what the listener typed.
//   POST /v1/crash  a crash note from the crash window, with what the listener typed.
//   POST /v1/usage  the usage counts, for a listener who switched them on (once a day at most).
//   PUT  /v1/links/<id>       a short link's sealed invitation, kept for a day at most.
//   POST /v1/links/<id>/take  hands it over once and deletes it.
//   /v1/me, /v1/friends, /v1/people, /v1/listed, /v1/together: friends, online status, listed
//     Pods and time together, each
//     request signed with the person's Orca id (src/friends.js).
//
// Logs and crash notes are kept in the R2 bucket for 90 days (a lifecycle rule on the bucket)
// and announced by email to the owner. Usage counts go into D1 as plain numbers.
// No IP address, cookie or header is stored. The address is used for the rate limit only, as
// a key that is never written anywhere. Anything not described here gets a 404.

import { social, tidy } from "./friends.js";
import { control, controlPage, ControlRoom } from "./control.js";

export { ControlRoom };

const MAX_BYTES = 512 * 1024;
const MAX_NOTE = 4000;
const MAX_TEXT = 300 * 1024;
const KEEP_USAGE_DAYS = 400;
const MAX_LINK_BYTES = 512;
const LINK_LIFE_MS = 24 * 3600 * 1000;
const LINK_PATH = /^\/v1\/links\/([0-9a-f]{64})(\/take)?$/;

function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });
}

function text(value, limit) {
  return typeof value === "string" ? value.slice(0, limit) : "";
}

function count(value, limit = 1_000_000) {
  return Number.isInteger(value) && value >= 0 ? Math.min(value, limit) : 0;
}

function word(value, limit = 40) {
  return typeof value === "string" && /^[A-Za-z0-9._-]*$/.test(value) ? value.slice(0, limit) : "";
}

/** A short reference the listener can quote in an email. */
function reference() {
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(10));
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

/** An address the listener typed for a reply, when it looks like one. */
function replyTo(value) {
  const typed = text(value, 254).trim();
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(typed) ? typed : null;
}

async function readBody(request) {
  const length = Number(request.headers.get("content-length") ?? "0");
  if (length > MAX_BYTES) return { error: 413 };
  const raw = await request.arrayBuffer();
  if (raw.byteLength > MAX_BYTES) return { error: 413 };
  try {
    const body = JSON.parse(new TextDecoder().decode(raw));
    return typeof body === "object" && body !== null ? { body } : { error: 400 };
  } catch {
    return { error: 400 };
  }
}

async function announce(env, subject, lines) {
  if (!env.NOTIFY_TO || !env.NOTIFY_FROM) return;
  try {
    await env.EMAIL.send({
      from: { email: env.NOTIFY_FROM, name: "Orca reports" },
      to: env.NOTIFY_TO,
      subject,
      text: lines.join("\n"),
    });
  } catch (error) {
    console.log(`email not sent: ${error?.message ?? error}`);
  }
}

async function takeReport(kind, body, env) {
  const ref = reference();
  const day = new Date().toISOString().slice(0, 10);
  const kept = {
    kind,
    reference: ref,
    received: new Date().toISOString(),
    version: word(body.version),
    windows_build: word(body.windows_build),
    note: text(body.note, MAX_NOTE),
    reply_to: replyTo(body.reply_to),
    log: text(body.log, MAX_TEXT),
  };
  if (kind === "crash") {
    kept.crash = text(body.crash, 64 * 1024);
    kept.crash_kind = word(body.kind);
    kept.when = word(body.when);
  }
  await env.REPORTS.put(`${kind}/${day}/${ref}.json`, JSON.stringify(kept), {
    httpMetadata: { contentType: "application/json" },
  });
  const head = kind === "crash" ? kept.crash.split("\n").slice(0, 6) : [];
  await announce(env, `Orca ${kind === "crash" ? "crash report" : "logs"} ${ref} (${kept.version})`, [
    `Reference: ${ref}`,
    `Version: ${kept.version}, Windows build ${kept.windows_build}`,
    `Reply to: ${kept.reply_to ?? "(none given)"}`,
    "",
    "What they wrote:",
    kept.note || "(nothing)",
    "",
    ...head,
    "",
    `Stored as ${kind}/${day}/${ref}.json in the orca-reports bucket for 90 days.`,
  ]);
  return json({ reference: ref });
}

async function takeUsage(body, env) {
  const pods = Array.isArray(body.pods) ? body.pods.slice(0, 200) : [];
  const id = reference();
  const day = new Date().toISOString().slice(0, 10);
  const statements = [
    env.USAGE.prepare(
      "INSERT INTO reports (id, day, version, windows_build, searches, links_pasted, compact_player, crashes) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    ).bind(
      id,
      day,
      word(body.version),
      word(body.windows_build),
      count(body.searches),
      count(body.links_pasted),
      count(body.compact_player),
      count(body.crashes, 1000),
    ),
    ...pods.map((pod) =>
      env.USAGE.prepare(
        "INSERT INTO pods (report_id, role, services, minutes, corrections, median_drift_ms) VALUES (?, ?, ?, ?, ?, ?)",
      ).bind(
        id,
        word(pod?.role, 8),
        word(pod?.services, 40),
        count(pod?.minutes, 100_000),
        count(pod?.corrections),
        count(pod?.median_drift_ms, 60_000),
      ),
    ),
  ];
  await env.USAGE.batch(statements);
  return json({ reference: "" });
}

/**
 * Short links. The id is a hash of the link's token and the body is sealed with a key made
 * from the token, so this service can neither read an invitation nor find one without its link.
 */
async function links(request, env, id, take) {
  const now = Date.now();
  if (request.method === "PUT" && !take) {
    const raw = await request.arrayBuffer();
    if (raw.byteLength === 0 || raw.byteLength > MAX_LINK_BYTES) return json({ error: "not an invitation" }, 400);
    const result = await env.USAGE.prepare(
      "INSERT INTO links (id, sealed, expires_ms) VALUES (?, ?, ?) ON CONFLICT (id) DO NOTHING",
    )
      .bind(id, raw, now + LINK_LIFE_MS)
      .run();
    return result.meta.changes === 1 ? new Response(null, { status: 201 }) : json({ error: "taken" }, 409);
  }
  if (request.method === "POST" && take) {
    // Read and delete in one statement, so two people cannot both take it.
    const row = await env.USAGE.prepare("DELETE FROM links WHERE id = ? AND expires_ms > ? RETURNING sealed")
      .bind(id, now)
      .first();
    if (row === null) return json({ error: "gone" }, 404);
    return new Response(new Uint8Array(row.sealed), {
      headers: { "content-type": "application/octet-stream", "cache-control": "no-store" },
    });
  }
  return json({ error: "not found" }, 404);
}

/** The finer maps of the night sky (docs/design/milky-way.md). Whole files only: a request for
 * part of the sky would tell where and when the listener is. The number in the path is the
 * version of the files; a changed file gets a new number, so a file never changes under a path. */
const SKY_PATH = /^\/v1\/sky\/1\/(glow-(?:8|16)k\.bin)$/;

async function sky(request, env, name) {
  if (request.method !== "GET" && request.method !== "HEAD") return json({ error: "not found" }, 404);
  const object = await env.SKY.get(name);
  if (object === null) return json({ error: "not found" }, 404);
  const headers = {
    "content-type": "application/octet-stream",
    "content-length": String(object.size),
    "cache-control": "public, max-age=31536000, immutable",
    etag: object.httpEtag,
  };
  return new Response(request.method === "HEAD" ? null : object.body, { headers });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === "GET" && url.pathname === "/") {
      return new Response("Orca's report service. Reports arrive only when a listener sends one.\n", {
        headers: { "content-type": "text/plain; charset=utf-8" },
      });
    }
    const who = request.headers.get("cf-connecting-ip") ?? "unknown";
    // Web Control relay (docs/decisions/0017). The page a phone opens, and the room routes.
    if (request.method === "GET" && /^\/control\/[A-Za-z0-9_-]{1,40}\/?$/.test(url.pathname)) {
      return controlPage();
    }
    if (url.pathname.startsWith("/v1/control/")) {
      const rest = url.pathname.slice("/v1/control/".length);
      // Only opening a room is rate limited (the abuse vector). The room's own routes
      // (pull, reply, call) are token-gated and polled about once a second, so a shared
      // limiter would throttle normal use; the token and the Durable Object guard them.
      if (rest === "open") {
        const { success } = await env.SOCIAL.limit({ key: `control-open:${who}` });
        if (!success) return json({ error: "too many requests, try again in a minute" }, 429);
      }
      return control(request, env, rest);
    }
    const map = SKY_PATH.exec(url.pathname);
    if (map !== null) {
      const { success } = await env.SOCIAL.limit({ key: `sky:${who}` });
      if (!success) return json({ error: "too many requests, try again in a minute" }, 429);
      return sky(request, env, map[1]);
    }
    const link = LINK_PATH.exec(url.pathname);
    if (link !== null) {
      const { success } = await env.LIMIT.limit({ key: `links:${who}` });
      if (!success) return json({ error: "too many requests, try again in a minute" }, 429);
      return links(request, env, link[1], link[2] !== undefined);
    }
    if (/^\/v1\/(me|friends|people|listed|together)(\/|$)/.test(url.pathname)) {
      const { success } = await env.SOCIAL.limit({ key: `social:${who}` });
      if (!success) return json({ error: "too many requests, try again in a minute" }, 429);
      return social(request, env, url);
    }
    const kind = { "/v1/logs": "logs", "/v1/crash": "crash", "/v1/usage": "usage" }[url.pathname];
    if (request.method !== "POST" || kind === undefined) return json({ error: "not found" }, 404);
    const { success } = await env.LIMIT.limit({ key: `${kind}:${who}` });
    if (!success) return json({ error: "too many reports, try again in a minute" }, 429);
    const { body, error } = await readBody(request);
    if (error) return json({ error: error === 413 ? "too large" : "not a report" }, error);
    return kind === "usage" ? takeUsage(body, env) : takeReport(kind, body, env);
  },

  /** Daily: usage rows older than KEEP_USAGE_DAYS go, and short links past their day. Reports
   * in R2 expire by the bucket rule. */
  async scheduled(_event, env) {
    const cutoff = new Date(Date.now() - KEEP_USAGE_DAYS * 86_400_000).toISOString().slice(0, 10);
    await env.USAGE.batch([
      env.USAGE.prepare("DELETE FROM pods WHERE report_id IN (SELECT id FROM reports WHERE day < ?)").bind(cutoff),
      env.USAGE.prepare("DELETE FROM reports WHERE day < ?").bind(cutoff),
      env.USAGE.prepare("DELETE FROM links WHERE expires_ms <= ?").bind(Date.now()),
    ]);
    await tidy(env);
  },
};

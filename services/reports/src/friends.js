// <wtl> project: orca | file: services/reports/src/friends.js | author: watchthelight </wtl>
// Friends, online status and listed Pods (docs/decisions/0014-friends-presence-and-listed-pods.md).
//
// Every request names its Orca id and is signed with it:
//   Authorization: Orca <id>.<unix seconds>.<signature>
// the signature (Ed25519, 128 hex) over the lines "orca/1 api", the method, the path, the time
// and the SHA-256 of the body in hex. A time more than five minutes off is turned down.
//
//   PUT    /v1/me                    name, hue, picture (base64 WebP) and show_online
//   DELETE /v1/me                    forgets the id and everything about it
//   POST   /v1/me/here               online for 150 s more; with `listed`, the Pod is listed too
//   POST   /v1/friends/code          a friend code, good for a day
//   POST   /v1/friends/ask           { code } or { id }: asks to be friends
//   POST   /v1/friends/answer        { id, accept }
//   DELETE /v1/friends/<id>          ends a friendship, or takes back a request
//   GET    /v1/friends               friends, requests in and out
//   GET    /v1/people/<id>/picture   the picture of a friend, or of a host whose Pod is listed
//   GET    /v1/listed                the listed Pods
//   POST   /v1/listed/<id>/ask       the invitation of a listed Pod, to ask its host to join

/** The most people a listed Pod can say it holds: eight from Orca 2.0
 *  (docs/decisions/0019-eight-person-pods.md). Older versions send three. */
const MAX_SEATS = 8;
const MAX_BODY = 160 * 1024;
const MAX_PICTURE = 64 * 1024;
const MAX_INVITATION = 600;
const SKEW_MS = 5 * 60 * 1000;
const HERE_MS = 150 * 1000;
const CODE_MS = 24 * 3600 * 1000;
const KEEP_PEOPLE_MS = 365 * 24 * 3600 * 1000;
const ID = /^[0-9a-f]{64}$/;
const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const PROVIDERS = new Set(["spotify", "tidal", "simulated", "other"]);

function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store" },
  });
}

const refuse = (status, error) => json({ error }, status);

function hex(bytes) {
  return Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
}

function unhex(text) {
  const out = new Uint8Array(text.length / 2);
  for (let i = 0; i < out.length; i += 1) out[i] = parseInt(text.slice(i * 2, i * 2 + 2), 16);
  return out;
}

/** The text that is signed, as the client builds it (crates/diag/src/friends.rs). */
export function signedText(method, path, seconds, bodyHash) {
  return ["orca/1 api", method, path, String(seconds), bodyHash].join("\n");
}

/** The id behind a signed request, or null. */
export async function signer(request, path, body, now = Date.now()) {
  const header = request.headers.get("authorization") ?? "";
  const match = /^Orca ([0-9a-f]{64})\.(\d{1,12})\.([0-9a-f]{128})$/.exec(header);
  if (match === null) return null;
  const [, id, secondsText, signature] = match;
  const seconds = Number(secondsText);
  if (Math.abs(seconds * 1000 - now) > SKEW_MS) return null;
  const bodyHash = hex(await crypto.subtle.digest("SHA-256", body));
  const text = new TextEncoder().encode(signedText(request.method, path, seconds, bodyHash));
  try {
    const key = await crypto.subtle.importKey("raw", unhex(id), { name: "Ed25519" }, false, ["verify"]);
    return (await crypto.subtle.verify({ name: "Ed25519" }, key, unhex(signature), text)) ? id : null;
  } catch {
    return null;
  }
}

function readJson(raw) {
  if (raw.byteLength === 0) return {};
  try {
    const body = JSON.parse(new TextDecoder().decode(raw));
    return typeof body === "object" && body !== null && !Array.isArray(body) ? body : null;
  } catch {
    return null;
  }
}

/** A name as a person typed it: printable, trimmed, 1 to 40 characters. */
function nameOf(value) {
  if (typeof value !== "string") return null;
  const name = value.replace(/[\u0000-\u001f\u007f]/g, "").trim().slice(0, 40);
  return name.length > 0 ? name : null;
}

/** A WebP picture in base64, or undefined when none was sent, or null when it is not one. */
function pictureOf(value) {
  if (value === undefined || value === null) return undefined;
  if (typeof value !== "string" || value.length > (MAX_PICTURE * 4) / 3 + 4) return null;
  let bytes;
  try {
    bytes = Uint8Array.from(atob(value), (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
  const riff = String.fromCharCode(...bytes.slice(0, 4));
  const webp = String.fromCharCode(...bytes.slice(8, 12));
  return riff === "RIFF" && webp === "WEBP" && bytes.byteLength <= MAX_PICTURE ? bytes : null;
}

function pair(one, other) {
  return one < other ? [one, other] : [other, one];
}

async function known(db, id) {
  return (await db.prepare("SELECT 1 FROM people WHERE id = ?").bind(id).first()) !== null;
}

async function areFriends(db, one, other) {
  const [a, b] = pair(one, other);
  return (await db.prepare("SELECT 1 FROM friends WHERE a = ? AND b = ?").bind(a, b).first()) !== null;
}

function code() {
  const bytes = crypto.getRandomValues(new Uint8Array(8));
  return Array.from(bytes, (b) => CODE_ALPHABET[b % CODE_ALPHABET.length]).join("");
}

async function putMe(db, me, body, now) {
  const name = nameOf(body.name);
  const hue = Number.isInteger(body.hue) && body.hue >= 0 && body.hue < 360 ? body.hue : null;
  const picture = pictureOf(body.picture);
  if (name === null || hue === null || picture === null) return refuse(400, "not a profile");
  const show = body.show_online === true ? 1 : 0;
  await db
    .prepare(
      `INSERT INTO people (id, name, hue, picture, show_online, online_until_ms, seen_ms)
       VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)
       ON CONFLICT (id) DO UPDATE SET name = ?2, hue = ?3, picture = ?4, show_online = ?5,
         online_until_ms = CASE WHEN ?5 = 1 THEN online_until_ms ELSE 0 END, seen_ms = ?6`,
    )
    .bind(me, name, hue, picture ?? null, show, now)
    .run();
  return json({ ok: true });
}

async function forgetMe(db, me) {
  await db.batch([
    db.prepare("DELETE FROM friends WHERE a = ?1 OR b = ?1").bind(me),
    db.prepare("DELETE FROM friend_requests WHERE from_id = ?1 OR to_id = ?1").bind(me),
    db.prepare("DELETE FROM friend_codes WHERE id = ?").bind(me),
    db.prepare("DELETE FROM listed WHERE id = ?").bind(me),
    db.prepare("DELETE FROM people WHERE id = ?").bind(me),
  ]);
  return json({ ok: true });
}

async function here(db, me, body, now) {
  if (!(await known(db, me))) return refuse(409, "no profile");
  const statements = [
    db
      .prepare("UPDATE people SET online_until_ms = CASE WHEN show_online = 1 THEN ?2 ELSE 0 END, seen_ms = ?3 WHERE id = ?1")
      .bind(me, now + HERE_MS, now),
  ];
  const listed = body.listed;
  if (listed && typeof listed === "object") {
    const invitation = typeof listed.invitation === "string" ? listed.invitation : "";
    const provider = PROVIDERS.has(listed.provider) ? listed.provider : "other";
    const people = Number.isInteger(listed.people) ? Math.min(Math.max(listed.people, 1), MAX_SEATS) : 1;
    const seats = Number.isInteger(listed.seats) ? Math.min(Math.max(listed.seats, 1), MAX_SEATS) : 3;
    if (invitation.length === 0 || invitation.length > MAX_INVITATION || !/^[\x21-\x7e]+$/.test(invitation)) {
      return refuse(400, "not an invitation");
    }
    statements.push(
      db
        .prepare(
          `INSERT INTO listed (id, invitation, provider, people, seats, until_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
           ON CONFLICT (id) DO UPDATE SET invitation = ?2, provider = ?3, people = ?4, seats = ?5, until_ms = ?6`,
        )
        .bind(me, invitation, provider, people, seats, now + HERE_MS),
    );
  } else {
    statements.push(db.prepare("DELETE FROM listed WHERE id = ?").bind(me));
  }
  await db.batch(statements);
  return json({ ok: true });
}

async function newCode(db, me, now) {
  if (!(await known(db, me))) return refuse(409, "no profile");
  const made = code();
  await db.batch([
    db.prepare("DELETE FROM friend_codes WHERE id = ? OR expires_ms <= ?").bind(me, now),
    db.prepare("INSERT INTO friend_codes (code, id, expires_ms) VALUES (?, ?, ?)").bind(made, me, now + CODE_MS),
  ]);
  return json({ code: made, expires_ms: now + CODE_MS });
}

async function ask(db, me, body, now) {
  if (!(await known(db, me))) return refuse(409, "no profile");
  let other = null;
  if (typeof body.code === "string") {
    const typed = body.code.toUpperCase().replace(/[^A-Z]/g, "");
    const row = await db.prepare("SELECT id FROM friend_codes WHERE code = ? AND expires_ms > ?").bind(typed, now).first();
    other = row?.id ?? null;
  } else if (typeof body.id === "string" && ID.test(body.id)) {
    other = body.id;
  }
  if (other === null || !(await known(db, other))) return refuse(404, "nobody with that code");
  if (other === me) return refuse(400, "that is your own code");
  if (await areFriends(db, me, other)) return json({ friends: true });
  // Two people who asked each other are friends at once.
  const back = await db.prepare("SELECT 1 FROM friend_requests WHERE from_id = ? AND to_id = ?").bind(other, me).first();
  if (back !== null) return answer(db, me, { id: other, accept: true }, now);
  await db
    .prepare("INSERT INTO friend_requests (from_id, to_id, created_ms) VALUES (?, ?, ?) ON CONFLICT DO NOTHING")
    .bind(me, other, now)
    .run();
  return json({ asked: other });
}

async function answer(db, me, body, now) {
  if (typeof body.id !== "string" || !ID.test(body.id)) return refuse(400, "not an id");
  const asked = await db.prepare("DELETE FROM friend_requests WHERE from_id = ? AND to_id = ? RETURNING 1").bind(body.id, me).first();
  if (asked === null) return refuse(404, "no such request");
  if (body.accept === true) {
    const [a, b] = pair(me, body.id);
    await db.prepare("INSERT INTO friends (a, b, since_ms) VALUES (?, ?, ?) ON CONFLICT DO NOTHING").bind(a, b, now).run();
    return json({ friends: true });
  }
  return json({ friends: false });
}

async function unfriend(db, me, other) {
  const [a, b] = pair(me, other);
  await db.batch([
    db.prepare("DELETE FROM friends WHERE a = ? AND b = ?").bind(a, b),
    db.prepare("DELETE FROM friend_requests WHERE (from_id = ?1 AND to_id = ?2) OR (from_id = ?2 AND to_id = ?1)").bind(me, other),
  ]);
  return json({ ok: true });
}

function person(row, now) {
  return {
    id: row.id,
    name: row.name,
    hue: row.hue,
    has_picture: row.has_picture === 1,
  };
}

async function list(db, me, now) {
  const friends = await db
    .prepare(
      `SELECT p.id, p.name, p.hue, p.picture IS NOT NULL AS has_picture, p.show_online, p.online_until_ms,
              f.since_ms, l.provider AS listed_provider, l.people AS listed_people, l.seats AS listed_seats,
              l.until_ms AS listed_until
       FROM friends f JOIN people p ON p.id = CASE WHEN f.a = ?1 THEN f.b ELSE f.a END
       LEFT JOIN listed l ON l.id = p.id AND l.until_ms > ?2
       WHERE f.a = ?1 OR f.b = ?1 ORDER BY p.name`,
    )
    .bind(me, now)
    .all();
  const incoming = await db
    .prepare(
      `SELECT p.id, p.name, p.hue, p.picture IS NOT NULL AS has_picture FROM friend_requests r
       JOIN people p ON p.id = r.from_id WHERE r.to_id = ? ORDER BY r.created_ms`,
    )
    .bind(me)
    .all();
  const outgoing = await db
    .prepare(
      `SELECT p.id, p.name, p.hue, p.picture IS NOT NULL AS has_picture FROM friend_requests r
       JOIN people p ON p.id = r.to_id WHERE r.from_id = ? ORDER BY r.created_ms`,
    )
    .bind(me)
    .all();
  return json({
    friends: friends.results.map((row) => ({
      ...person(row, now),
      since_ms: row.since_ms,
      online: row.show_online === 1 && row.online_until_ms > now,
      hosting:
        row.listed_until === null
          ? null
          : { provider: row.listed_provider, people: row.listed_people, seats: row.listed_seats },
    })),
    incoming: incoming.results.map((row) => person(row, now)),
    outgoing: outgoing.results.map((row) => person(row, now)),
  });
}

async function picture(db, me, other, now) {
  const allowed =
    other === me ||
    (await areFriends(db, me, other)) ||
    (await db.prepare("SELECT 1 FROM listed WHERE id = ? AND until_ms > ?").bind(other, now).first()) !== null ||
    (await db
      .prepare("SELECT 1 FROM friend_requests WHERE (from_id = ?1 AND to_id = ?2) OR (from_id = ?2 AND to_id = ?1)")
      .bind(me, other)
      .first()) !== null;
  if (!allowed) return refuse(404, "not found");
  const row = await db.prepare("SELECT picture FROM people WHERE id = ?").bind(other).first();
  if (row === null || row.picture === null) return refuse(404, "no picture");
  return new Response(new Uint8Array(row.picture), {
    headers: { "content-type": "image/webp", "cache-control": "private, max-age=300" },
  });
}

async function listedPods(db, me, now) {
  const rows = await db
    .prepare(
      `SELECT p.id, p.name, p.hue, p.picture IS NOT NULL AS has_picture, l.provider, l.people, l.seats,
              EXISTS (SELECT 1 FROM friends f WHERE (f.a = ?2 AND f.b = p.id) OR (f.b = ?2 AND f.a = p.id)) AS friend
       FROM listed l JOIN people p ON p.id = l.id WHERE l.until_ms > ?1 AND l.id != ?2
       ORDER BY friend DESC, l.people < l.seats DESC, p.name LIMIT 100`,
    )
    .bind(now, me)
    .all();
  return json({
    pods: rows.results.map((row) => ({
      host: person(row, now),
      provider: row.provider,
      people: row.people,
      seats: row.seats,
      friend: row.friend === 1,
    })),
  });
}

async function askToJoin(db, me, host, now) {
  if (!(await known(db, me))) return refuse(409, "no profile");
  const row = await db.prepare("SELECT invitation, people, seats FROM listed WHERE id = ? AND until_ms > ?").bind(host, now).first();
  if (row === null) return refuse(404, "that Pod is no longer listed");
  if (row.people >= row.seats) return refuse(409, "that Pod is full");
  return json({ invitation: row.invitation });
}

/** Handles a request under /v1/me, /v1/friends, /v1/people and /v1/listed, or returns null. */
export async function social(request, env, url, now = Date.now()) {
  const path = url.pathname;
  if (!/^\/v1\/(me|friends|people|listed)(\/|$)/.test(path)) return null;
  const length = Number(request.headers.get("content-length") ?? "0");
  if (length > MAX_BODY) return refuse(413, "too large");
  const raw = await request.arrayBuffer();
  if (raw.byteLength > MAX_BODY) return refuse(413, "too large");
  const me = await signer(request, path, raw, now);
  if (me === null) return refuse(401, "not signed");
  const body = readJson(raw);
  if (body === null) return refuse(400, "not JSON");
  const db = env.USAGE;
  const method = request.method;
  let match;
  if (path === "/v1/me" && method === "PUT") return putMe(db, me, body, now);
  if (path === "/v1/me" && method === "DELETE") return forgetMe(db, me);
  if (path === "/v1/me/here" && method === "POST") return here(db, me, body, now);
  if (path === "/v1/friends/code" && method === "POST") return newCode(db, me, now);
  if (path === "/v1/friends/ask" && method === "POST") return ask(db, me, body, now);
  if (path === "/v1/friends/answer" && method === "POST") return answer(db, me, body, now);
  if (path === "/v1/friends" && method === "GET") return list(db, me, now);
  if ((match = /^\/v1\/friends\/([0-9a-f]{64})$/.exec(path)) && method === "DELETE") return unfriend(db, me, match[1]);
  if ((match = /^\/v1\/people\/([0-9a-f]{64})\/picture$/.exec(path)) && method === "GET") return picture(db, me, match[1], now);
  if (path === "/v1/listed" && method === "GET") return listedPods(db, me, now);
  if ((match = /^\/v1\/listed\/([0-9a-f]{64})\/ask$/.exec(path)) && method === "POST") return askToJoin(db, me, match[1], now);
  return refuse(404, "not found");
}

/** Hourly: lapsed codes and listings, and people not seen for a year with everything of theirs. */
export async function tidy(env, now = Date.now()) {
  const db = env.USAGE;
  const old = now - KEEP_PEOPLE_MS;
  await db.batch([
    db.prepare("DELETE FROM friend_codes WHERE expires_ms <= ?").bind(now),
    db.prepare("DELETE FROM listed WHERE until_ms <= ?").bind(now),
    db.prepare("DELETE FROM friends WHERE a IN (SELECT id FROM people WHERE seen_ms < ?1) OR b IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM friend_requests WHERE from_id IN (SELECT id FROM people WHERE seen_ms < ?1) OR to_id IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM people WHERE seen_ms < ?").bind(old),
  ]);
}

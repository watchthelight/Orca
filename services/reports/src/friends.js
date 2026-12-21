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
//   POST   /v1/together              this side's running totals per Pod, for friends who share stats
//   GET    /v1/friends/<id>/stats    time together with one friend, when both share stats
//   GET    /v1/me/summary?month=     your Pod time that month and the friend you spent most with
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
// Time together (docs/plans/friends-tab-2.1.md).
const HOUR_MS = 3600 * 1000;
const MAX_TOGETHER_PODS = 20;
const MAX_TOGETHER_TRACKS = 500;
const MAX_POD_MS = 24 * HOUR_MS;
const MAX_TEXT = 200;
const MIN_TRACK_MS = 30 * 1000;
const TOP = 5;
const MAX_LOVED = 60;
const MAX_DAYS = 400;
const DAY_MS = 24 * HOUR_MS;
const ID = /^[0-9a-f]{64}$/;
const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const PROVIDERS = new Set(["spotify", "tidal", "youtube_music", "qobuz", "apple_music", "soundcloud", "simulated", "other"]);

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
  // Older copies do not send share_stats; their profile leaves the choice as it was.
  const share = typeof body.share_stats === "boolean" ? (body.share_stats ? 1 : 0) : null;
  const statements = [
    db
      .prepare(
        `INSERT INTO people (id, name, hue, picture, show_online, online_until_ms, seen_ms, share_stats)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, COALESCE(?7, 0))
         ON CONFLICT (id) DO UPDATE SET name = ?2, hue = ?3, picture = ?4, show_online = ?5,
           online_until_ms = CASE WHEN ?5 = 1 THEN online_until_ms ELSE 0 END, seen_ms = ?6,
           share_stats = COALESCE(?7, share_stats)`,
      )
      .bind(me, name, hue, picture ?? null, show, now, share),
  ];
  // Turned off: what was kept for this person goes, for every friend.
  if (share === 0) statements.push(...forgetStats(db, me));
  await db.batch(statements);
  return json({ ok: true });
}

/** The statements that delete every count kept with or for `me`. */
function forgetStats(db, me) {
  return [
    db.prepare("DELETE FROM pair_pods WHERE a = ?1 OR b = ?1").bind(me),
    db.prepare("DELETE FROM pair_tracks WHERE a = ?1 OR b = ?1").bind(me),
    db.prepare("DELETE FROM person_pods WHERE id = ?").bind(me),
    db.prepare("DELETE FROM pair_loved WHERE a = ?1 OR b = ?1").bind(me),
    db.prepare("DELETE FROM pair_days WHERE a = ?1 OR b = ?1").bind(me),
  ];
}

/** The statements that delete what two people kept together. */
function forgetPair(db, one, other) {
  const [a, b] = pair(one, other);
  return [
    db.prepare("DELETE FROM pair_pods WHERE a = ? AND b = ?").bind(a, b),
    db.prepare("DELETE FROM pair_tracks WHERE a = ? AND b = ?").bind(a, b),
    db.prepare("DELETE FROM pair_loved WHERE a = ? AND b = ?").bind(a, b),
    db.prepare("DELETE FROM pair_days WHERE a = ? AND b = ?").bind(a, b),
  ];
}

/** Days since 1970 for YYYY-MM-DD, or null. */
function dayNumber(text) {
  if (typeof text !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(text)) return null;
  const ms = Date.parse(`${text}T00:00:00Z`);
  return Number.isNaN(ms) || new Date(ms).toISOString().slice(0, 10) !== text ? null : Math.round(ms / DAY_MS);
}

/** The current run of days in a row, ending today or yesterday (UTC), and the longest. */
function streaksOf(days, now) {
  const numbers = [...new Set(days.map(dayNumber).filter((n) => n !== null))].sort((x, y) => x - y);
  let longest = 0;
  let run = 0;
  let last = null;
  for (const day of numbers) {
    run = last === day - 1 ? run + 1 : 1;
    longest = Math.max(longest, run);
    last = day;
  }
  const today = Math.floor(now / DAY_MS);
  return { streak: last === today || last === today - 1 ? run : 0, longest };
}

async function forgetMe(db, me) {
  await db.batch([
    ...forgetStats(db, me),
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
    ...forgetPair(db, me, other),
  ]);
  return json({ ok: true });
}

/** Text as a player gave it: printable, trimmed, cut to 200 characters. */
function textOf(value) {
  if (typeof value !== "string") return null;
  const text = value.replace(/[\u0000-\u001f\u007f]/g, "").trim().slice(0, MAX_TEXT);
  return text.length > 0 ? text : null;
}

function wholeIn(value, low, high) {
  return Number.isSafeInteger(value) && value >= low && value <= high ? value : null;
}

/**
 * One Pod of a report, checked, or null. Times are milliseconds since 1970. A Pod's time is at
 * most its span plus a minute and at most a day; the counts kept before 2.1 ("import") may span
 * years, so there the bound is the span plus a day.
 */
function reportedPod(row, now) {
  if (row === null || typeof row !== "object") return null;
  const pod = typeof row.pod === "string" && (/^[0-9a-f]{64}$/.test(row.pod) || row.pod === "import") ? row.pod : null;
  const first = wholeIn(row.first_ms, 0, now + SKEW_MS);
  const last = wholeIn(row.last_ms, first ?? 0, now + SKEW_MS);
  if (pod === null || first === null || last === null) return null;
  const imported = pod === "import";
  const bound = imported ? last - first + 24 * HOUR_MS : Math.min(last - first + 60 * 1000, MAX_POD_MS);
  const own = wholeIn(row.ms ?? 0, 0, bound);
  const month = typeof row.month === "string" && /^\d{4}-(0[1-9]|1[0-2])$/.test(row.month) ? row.month : null;
  if (own === null || !Array.isArray(row.with) || row.with.length > MAX_SEATS - 1) return null;
  const people = [];
  for (const other of row.with) {
    const id = typeof other?.id === "string" && /^[0-9a-f]{64}$/.test(other.id) ? other.id : null;
    const ms = wholeIn(other?.ms ?? 0, 0, bound);
    const pods = wholeIn(other?.pods ?? 1, 0, imported ? 100000 : 1);
    const tracks = [];
    for (const track of Array.isArray(other?.tracks) ? other.tracks : []) {
      const key = textOf(track?.track);
      const title = textOf(track?.title);
      const artist = textOf(track?.artist) ?? "";
      const played = wholeIn(track?.ms, 0, bound);
      if (key === null || title === null || played === null) return null;
      tracks.push({ key, title, artist, ms: played });
    }
    // Songs both loved, and the days of this Pod: within a day of its first and last time.
    const loved = Array.isArray(other?.loved) ? other.loved.map(textOf) : [];
    const days = Array.isArray(other?.days) ? other.days : [];
    const low = Math.floor(first / DAY_MS) - 1;
    const high = Math.floor(last / DAY_MS) + 1;
    const daysOk = days.every((day) => {
      const n = dayNumber(day);
      return n !== null && n >= low && n <= high;
    });
    if (loved.length > MAX_LOVED || loved.some((key) => key === null) || days.length > 3 || !daysOk) return null;
    if (id === null || ms === null || pods === null) return null;
    people.push({ id, ms, pods, tracks, loved, days });
  }
  return { pod, first, last, own, month, people };
}

/**
 * This side's running totals: per Pod, the time with each friend there and what played. Kept
 * only for friends who are friends now and where both share stats. The larger of a side's old
 * and new totals stays, so a report sent twice, or out of order, changes nothing.
 */
async function together(db, me, body, now) {
  const mine = await db.prepare("SELECT share_stats FROM people WHERE id = ?").bind(me).first();
  if (mine === null) return refuse(409, "no profile");
  if (mine.share_stats !== 1) return refuse(409, "stats are off");
  if (!Array.isArray(body.pods) || body.pods.length > MAX_TOGETHER_PODS) return refuse(400, "not a report");
  const pods = body.pods.map((row) => reportedPod(row, now));
  if (pods.some((pod) => pod === null)) return refuse(400, "not a report");
  const tracks = pods.reduce((n, pod) => n + pod.people.reduce((m, p) => m + p.tracks.length, 0), 0);
  if (tracks > MAX_TOGETHER_TRACKS) return refuse(413, "too many tracks");
  const sharing = await db
    .prepare(
      `SELECT p.id FROM friends f JOIN people p ON p.id = CASE WHEN f.a = ?1 THEN f.b ELSE f.a END
       WHERE (f.a = ?1 OR f.b = ?1) AND p.share_stats = 1`,
    )
    .bind(me)
    .all();
  const friends = new Set(sharing.results.map((row) => row.id));
  const statements = [];
  for (const pod of pods) {
    if (pod.month !== null && pod.pod !== "import") {
      statements.push(
        db
          .prepare(
            `INSERT INTO person_pods (id, pod, month, ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id, pod) DO UPDATE SET ms = MAX(ms, ?4)`,
          )
          .bind(me, pod.pod, pod.month, pod.own),
      );
    }
    for (const other of pod.people) {
      if (!friends.has(other.id)) continue;
      const [a, b] = pair(me, other.id);
      const side = me === a ? "a" : "b";
      statements.push(
        db
          .prepare(
            `INSERT INTO pair_pods (a, b, pod, ms_${side}, pods_${side}, first_ms, last_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (a, b, pod) DO UPDATE SET ms_${side} = MAX(ms_${side}, ?4),
               pods_${side} = MAX(pods_${side}, ?5), first_ms = MIN(first_ms, ?6), last_ms = MAX(last_ms, ?7)`,
          )
          .bind(a, b, pod.pod, other.ms, other.pods, pod.first, pod.last),
      );
      for (const key of other.loved) {
        statements.push(
          db.prepare("INSERT OR IGNORE INTO pair_loved (a, b, track) VALUES (?, ?, ?)").bind(a, b, key),
        );
      }
      for (const day of other.days) {
        statements.push(db.prepare("INSERT OR IGNORE INTO pair_days (a, b, day) VALUES (?, ?, ?)").bind(a, b, day));
      }
      for (const track of other.tracks) {
        statements.push(
          db
            .prepare(
              `INSERT INTO pair_tracks (a, b, pod, track, title, artist, ms_${side})
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
               ON CONFLICT (a, b, pod, track) DO UPDATE SET ms_${side} = MAX(ms_${side}, ?7)`,
            )
            .bind(a, b, pod.pod, track.key, track.title, track.artist, track.ms),
        );
      }
    }
  }
  if (statements.length > 0) await db.batch(statements);
  return json({ ok: true });
}

/** Whether `me` and `other` are friends who both share stats. */
async function bothShare(db, me, other) {
  if (!(await areFriends(db, me, other))) return false;
  const row = await db
    .prepare("SELECT COUNT(*) AS n FROM people WHERE id IN (?1, ?2) AND share_stats = 1")
    .bind(me, other)
    .first();
  return row !== null && row.n === 2;
}

/** Time together with one friend: hours, Pods, first and last time, top artists and tracks,
 *  songs both loved and the listening streak. */
async function stats(db, me, other, now) {
  if (!(await areFriends(db, me, other))) return refuse(404, "not found");
  if (!(await bothShare(db, me, other))) return json({ shared: false });
  const [a, b] = pair(me, other);
  const [totals, tracks, artists, loved, days] = await db.batch([
    db
      .prepare(
        `SELECT COALESCE(SUM(MAX(ms_a, ms_b)), 0) AS ms, COALESCE(SUM(MAX(pods_a, pods_b)), 0) AS pods,
                MIN(first_ms) AS first_ms, MAX(last_ms) AS last_ms
         FROM pair_pods WHERE a = ? AND b = ? AND MAX(ms_a, ms_b) > 0`,
      )
      .bind(a, b),
    db
      .prepare(
        `SELECT track, MAX(title) AS title, MAX(artist) AS artist, SUM(MAX(ms_a, ms_b)) AS ms
         FROM pair_tracks WHERE a = ? AND b = ? GROUP BY track HAVING ms >= ? ORDER BY ms DESC LIMIT ?`,
      )
      .bind(a, b, MIN_TRACK_MS, TOP),
    db
      .prepare(
        `SELECT artist, SUM(MAX(ms_a, ms_b)) AS ms FROM pair_tracks
         WHERE a = ? AND b = ? AND artist != '' GROUP BY artist HAVING ms >= ? ORDER BY ms DESC LIMIT ?`,
      )
      .bind(a, b, MIN_TRACK_MS, TOP),
    db.prepare("SELECT COUNT(*) AS n FROM pair_loved WHERE a = ? AND b = ?").bind(a, b),
    db.prepare("SELECT day FROM pair_days WHERE a = ? AND b = ? ORDER BY day DESC LIMIT ?").bind(a, b, MAX_DAYS),
  ]);
  const row = totals.results[0] ?? {};
  const { streak, longest } = streaksOf(days.results.map((d) => d.day), now);
  return json({
    shared: true,
    listened_ms: row.ms ?? 0,
    pods: row.pods ?? 0,
    first_ms: row.first_ms ?? null,
    last_ms: row.last_ms ?? null,
    tracks: tracks.results.map((t) => ({ title: t.title, artist: t.artist, ms: t.ms })),
    artists: artists.results.map((t) => ({ artist: t.artist, ms: t.ms })),
    loved: loved.results[0]?.n ?? 0,
    streak,
    longest,
  });
}

/** Your own Pod time in a month, and the friend you spent most of that month's Pods with. */
async function summary(db, me, month, now) {
  const wanted = /^\d{4}-(0[1-9]|1[0-2])$/.test(month ?? "") ? month : new Date(now).toISOString().slice(0, 7);
  const start = Date.parse(`${wanted}-01T00:00:00Z`);
  const [year, number] = wanted.split("-").map(Number);
  const end = Date.UTC(number === 12 ? year + 1 : year, number === 12 ? 0 : number, 1);
  const [own, top] = await db.batch([
    db.prepare("SELECT COALESCE(SUM(ms), 0) AS ms FROM person_pods WHERE id = ? AND month = ?").bind(me, wanted),
    db
      .prepare(
        `SELECT p.id, p.name, p.hue, p.picture IS NOT NULL AS has_picture, SUM(MAX(t.ms_a, t.ms_b)) AS ms
         FROM pair_pods t JOIN people p ON p.id = CASE WHEN t.a = ?1 THEN t.b ELSE t.a END
         WHERE (t.a = ?1 OR t.b = ?1) AND t.pod != 'import' AND t.last_ms >= ?2 AND t.last_ms < ?3
         GROUP BY p.id ORDER BY ms DESC LIMIT 1`,
      )
      .bind(me, start, end),
  ]);
  const best = top.results[0];
  return json({
    month: wanted,
    pod_ms: own.results[0]?.ms ?? 0,
    most: best === undefined || best.ms <= 0 ? null : { ...person(best), ms: best.ms },
  });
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
              l.until_ms AS listed_until, p.share_stats,
              (SELECT MAX(t.last_ms) FROM pair_pods t WHERE t.a = MIN(?1, p.id) AND t.b = MAX(?1, p.id)) AS together_ms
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
  // Streaks, from the days kept with each friend who shares stats.
  const since = new Date(now - MAX_DAYS * DAY_MS).toISOString().slice(0, 10);
  const days = await db
    .prepare("SELECT a, b, day FROM pair_days WHERE (a = ?1 OR b = ?1) AND day >= ?2")
    .bind(me, since)
    .all();
  const daysOf = new Map();
  for (const d of days.results) {
    const other = d.a === me ? d.b : d.a;
    if (!daysOf.has(other)) daysOf.set(other, []);
    daysOf.get(other).push(d.day);
  }
  return json({
    friends: friends.results.map((row) => ({
      ...person(row, now),
      since_ms: row.since_ms,
      online: row.show_online === 1 && row.online_until_ms > now,
      shares_stats: row.share_stats === 1,
      last_together_ms: row.together_ms ?? null,
      streak: streaksOf(daysOf.get(row.id) ?? [], now).streak,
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
  if (!/^\/v1\/(me|friends|people|listed|together)(\/|$)/.test(path)) return null;
  const length = Number(request.headers.get("content-length") ?? "0");
  if (length > MAX_BODY) return refuse(413, "too large");
  const raw = await request.arrayBuffer();
  if (raw.byteLength > MAX_BODY) return refuse(413, "too large");
  // The signed path holds the query too (only /v1/me/summary has one).
  const me = await signer(request, path + url.search, raw, now);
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
  if (path === "/v1/together" && method === "POST") return together(db, me, body, now);
  if (path === "/v1/me/summary" && method === "GET") return summary(db, me, url.searchParams.get("month"), now);
  if ((match = /^\/v1\/friends\/([0-9a-f]{64})\/stats$/.exec(path)) && method === "GET") return stats(db, me, match[1], now);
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
    db.prepare("DELETE FROM pair_pods WHERE a IN (SELECT id FROM people WHERE seen_ms < ?1) OR b IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM pair_tracks WHERE a IN (SELECT id FROM people WHERE seen_ms < ?1) OR b IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM person_pods WHERE id IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM pair_loved WHERE a IN (SELECT id FROM people WHERE seen_ms < ?1) OR b IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM pair_days WHERE a IN (SELECT id FROM people WHERE seen_ms < ?1) OR b IN (SELECT id FROM people WHERE seen_ms < ?1)").bind(old),
    db.prepare("DELETE FROM people WHERE seen_ms < ?").bind(old),
  ]);
}

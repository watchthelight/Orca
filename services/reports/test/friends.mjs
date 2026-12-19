// <wtl> project: orca | file: services/reports/test/friends.mjs | author: watchthelight </wtl>
// End-to-end check of friends, online status and listed Pods against a running copy of the
// service, normally `wrangler dev` on this computer with its local database:
//   node test/friends.mjs http://127.0.0.1:8799
// Add --presence to run only the offline and reconnect checks after acceptance.
// The test uses fresh keys and lets the service's 150 second heartbeat expire.
import { createHash, generateKeyPairSync, sign } from "node:crypto";

const base = process.argv[2] ?? "http://127.0.0.1:8799";

function person(name, hue) {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const raw = publicKey.export({ format: "der", type: "spki" }).subarray(-32);
  return { name, hue, id: Buffer.from(raw).toString("hex"), privateKey };
}

async function call(who, method, path, body, { seconds, tamper } = {}) {
  const raw = body === undefined ? Buffer.alloc(0) : Buffer.from(JSON.stringify(body));
  const at = seconds ?? Math.floor(Date.now() / 1000);
  const hash = createHash("sha256").update(raw).digest("hex");
  const text = ["orca/1 api", method, path, String(at), hash].join("\n");
  let signature = sign(null, Buffer.from(text), who.privateKey).toString("hex");
  if (tamper) signature = `${signature[0] === "0" ? "1" : "0"}${signature.slice(1)}`;
  const response = await fetch(base + path, {
    method,
    headers: { authorization: `Orca ${who.id}.${at}.${signature}`, "content-type": "application/json" },
    body: method === "GET" ? undefined : raw,
  });
  const type = response.headers.get("content-type") ?? "";
  const data = type.includes("json") ? await response.json() : await response.arrayBuffer();
  return { status: response.status, data };
}

let failures = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failures += 1;
}

// A 1x1 WebP.
const webp = "UklGRiQAAABXRUJQVlA4IBgAAAAwAQCdASoBAAEAAwA0JaQAA3AA/vuUAAA=";

const kai = person("Kai", 200);
const ren = person("Ren", 30);
const sam = person("Sam", 120);

check("an unsigned request is turned down", (await fetch(`${base}/v1/friends`)).status === 401);
check("a bad signature is turned down", (await call(kai, "GET", "/v1/friends", undefined, { tamper: true })).status === 401);
const stale = await call(kai, "GET", "/v1/friends", undefined, { seconds: Math.floor(Date.now() / 1000) - 3600 });
check("an old time is turned down", stale.status === 401, stale);
check("a code before a profile is refused", (await call(kai, "POST", "/v1/friends/code")).status === 409);
check("a picture that is not WebP is refused", (await call(kai, "PUT", "/v1/me", { name: "Kai", hue: 200, picture: "aGVsbG8=" })).status === 400);

for (const who of [kai, ren, sam]) {
  const put = await call(who, "PUT", "/v1/me", { name: who.name, hue: who.hue, picture: webp, show_online: who !== sam });
  check(`${who.name} has a profile`, put.status === 200, put);
}

const made = await call(kai, "POST", "/v1/friends/code");
check("Kai gets an eight-letter code", made.status === 200 && /^[A-Z]{8}$/.test(made.data.code), made);
const own = await call(kai, "POST", "/v1/friends/ask", { code: made.data.code });
check("Kai cannot befriend his own code", own.status === 400, own);
const asked = await call(ren, "POST", "/v1/friends/ask", { code: made.data.code.toLowerCase() });
check("Ren asks with the code, in any case", asked.status === 200 && asked.data.asked === kai.id, asked);

let kaiList = await call(kai, "GET", "/v1/friends");
check("Kai sees Ren's request", kaiList.data.incoming?.length === 1 && kaiList.data.incoming[0].name === "Ren", kaiList.data);
const accepted = await call(kai, "POST", "/v1/friends/answer", { id: ren.id, accept: true });
check("Kai accepts", accepted.data.friends === true, accepted);

if (process.argv.includes("--presence")) {
  const list = async (who) => {
    const result = await call(who, "GET", "/v1/friends");
    if (result.status !== 200) throw new Error(`friends list returned ${result.status}`);
    return result.data.friends;
  };
  const renFor = async (who) => (await list(who)).find((friend) => friend.id === ren.id);
  const pictureFor = (who) => call(who, "GET", `/v1/people/${ren.id}/picture`);
  const here = async () => {
    check("Ren checks in", (await call(ren, "POST", "/v1/me/here", {})).status === 200);
  };
  const update = async (picture, show) => {
    const body = { name: ren.name, hue: ren.hue, picture, show_online: show };
    check("Ren updates the profile", (await call(ren, "PUT", "/v1/me", body)).status === 200);
  };
  try {
    await here();
    check("Kai sees Ren online", (await renFor(kai))?.online === true);
    check("Sam has no presence or picture access", !(await renFor(sam)) && (await pictureFor(sam)).status === 404);
    // Stop heartbeats just as a disconnected copy would. Do not advance the server clock.
    await new Promise((done) => setTimeout(done, 151000));
    const offline = await renFor(kai);
    check("the missed heartbeat leaves Ren offline and still a friend", offline?.online === false);
    await update(null, true);
    await here();
    const back = await renFor(kai);
    check("Kai sees the reconnect without the old picture", back?.online === true && back.has_picture === false);
    check("the cleared picture is unavailable", (await pictureFor(kai)).status === 404);
    await update(webp, false);
    await here();
    const hidden = await renFor(kai);
    check("the next heartbeat respects hidden presence", hidden?.online === false && hidden.has_picture);
    const image = await pictureFor(kai);
    check("the current friend receives Ren's picture", image.status === 200 && Buffer.from(image.data).toString("base64") === webp);
    check("Kai removes Ren", (await call(kai, "DELETE", `/v1/friends/${ren.id}`)).status === 200);
    await update(webp, true);
    await here();
    check("neither side sees the other after removal", !(await renFor(kai)) && !(await list(ren)).some((f) => f.id === kai.id));
    check("no later picture reaches Kai or Sam", (await pictureFor(kai)).status === 404 && (await pictureFor(sam)).status === 404);
    check("Ren cannot see Kai's picture", (await call(ren, "GET", `/v1/people/${kai.id}/picture`)).status === 404);
  } finally {
    for (const who of [kai, ren, sam]) await call(who, "DELETE", "/v1/me");
  }
  console.log(failures === 0 ? "all passed" : `${failures} failed`);
  process.exit(failures === 0 ? 0 : 1);
}

// Sam and Kai ask each other: friends at once.
await call(sam, "POST", "/v1/friends/ask", { id: kai.id });
const mutual = await call(kai, "POST", "/v1/friends/ask", { id: sam.id });
check("two requests the other way make friends at once", mutual.data.friends === true, mutual);

await call(ren, "POST", "/v1/me/here", {});
await call(sam, "POST", "/v1/me/here", {});
kaiList = await call(kai, "GET", "/v1/friends");
const byName = Object.fromEntries(kaiList.data.friends.map((f) => [f.name, f]));
check("Kai has two friends", kaiList.data.friends.length === 2, kaiList.data);
check("Ren shows as online", byName.Ren?.online === true, byName.Ren);
check("Sam, who keeps it hidden, does not", byName.Sam?.online === false, byName.Sam);

const picture = await call(kai, "GET", `/v1/people/${ren.id}/picture`);
check("a friend's picture can be read", picture.status === 200, picture.status);
const stranger = person("Stranger", 10);
await call(stranger, "PUT", "/v1/me", { name: "Stranger", hue: 10 });
check("a stranger cannot read it", (await call(stranger, "GET", `/v1/people/${ren.id}/picture`)).status === 404);

// Ren lists a Pod; the stranger sees it and asks to join.
const invitation = "orca://join/made-up-invitation-for-a-test";
const listedNow = await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 1, seats: 3 } });
check("Ren lists a Pod", listedNow.status === 200, listedNow);
const pods = await call(stranger, "GET", "/v1/listed");
const renPod = pods.data.pods?.find((pod) => pod.host.id === ren.id);
check("anyone sees it, without the invitation", renPod !== undefined && renPod.invitation === undefined, pods.data);
check("the list leaves out the asker's own Pod", (await call(ren, "GET", "/v1/listed")).data.pods.every((p) => p.host.id !== ren.id));
const kaiPods = await call(kai, "GET", "/v1/listed");
check("a friend's Pod is marked so", kaiPods.data.pods.find((p) => p.host.id === ren.id)?.friend === true, kaiPods.data);
check("the host's picture can be read while listed", (await call(stranger, "GET", `/v1/people/${ren.id}/picture`)).status === 200);
const join = await call(stranger, "POST", `/v1/listed/${ren.id}/ask`);
check("asking to join hands over the invitation", join.data.invitation === invitation, join);
kaiList = await call(kai, "GET", "/v1/friends");
check("friends see Ren hosting", kaiList.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "tidal", kaiList.data);
await call(ren, "POST", "/v1/me/here", {});
check("unlisted, the Pod is gone", (await call(stranger, "POST", `/v1/listed/${ren.id}/ask`)).status === 404);
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 3, seats: 3 } });
check("a full Pod cannot be asked", (await call(stranger, "POST", `/v1/listed/${ren.id}/ask`)).status === 409);
// A Pod of eight (docs/decisions/0019-eight-person-pods.md): four of eight can be asked, eight
// of eight cannot, and a claim of more than eight is held to eight.
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 4, seats: 8 } });
check("four of eight can be asked", (await call(stranger, "POST", `/v1/listed/${ren.id}/ask`)).status === 200);
kaiList = await call(kai, "GET", "/v1/friends");
const eight = kaiList.data.friends.find((f) => f.name === "Ren")?.hosting;
check("friends see four of eight", eight?.people === 4 && eight?.seats === 8, eight);
// And one on SoundCloud's web player (Orca 3.0).
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "soundcloud", people: 1, seats: 3 } });
{
  const seen = await call(kai, "GET", "/v1/friends");
  check("a soundcloud pod keeps its service", seen.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "soundcloud", seen.data);
}
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 8, seats: 8 } });
// A Pod on YouTube Music is listed under its own name (Orca 2.2), not as "other".
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "youtube_music", people: 1, seats: 3 } });
{
  const seen = await call(kai, "GET", "/v1/friends");
  check("a youtube music pod keeps its service", seen.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "youtube_music", seen.data);
}
// And one on Qobuz (Orca 2.5).
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "qobuz", people: 1, seats: 3 } });
{
  const seen = await call(kai, "GET", "/v1/friends");
  check("a qobuz pod keeps its service", seen.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "qobuz", seen.data);
}
// And one on Apple Music's web player (Orca 2.5).
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "apple_music", people: 1, seats: 3 } });
{
  const seen = await call(kai, "GET", "/v1/friends");
  check("an apple music pod keeps its service", seen.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "apple_music", seen.data);
}
// And one on SoundCloud's web player (Orca 3.0).
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "soundcloud", people: 1, seats: 3 } });
{
  const seen = await call(kai, "GET", "/v1/friends");
  check("a soundcloud pod keeps its service", seen.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "soundcloud", seen.data);
}
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 8, seats: 8 } });
check("eight of eight cannot be asked", (await call(stranger, "POST", `/v1/listed/${ren.id}/ask`)).status === 409);
// A guest leaves: the host lists seven of eight and the Pod opens again (audit-2.0, not run live).
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 7, seats: 8 } });
check("seven of eight can be asked again after eight of eight", (await call(stranger, "POST", `/v1/listed/${ren.id}/ask`)).status === 200);
// And one on SoundCloud's web player (Orca 3.0).
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "soundcloud", people: 1, seats: 3 } });
{
  const seen = await call(kai, "GET", "/v1/friends");
  check("a soundcloud pod keeps its service", seen.data.friends.find((f) => f.name === "Ren")?.hosting?.provider === "soundcloud", seen.data);
}
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 8, seats: 8 } });
await call(ren, "POST", "/v1/me/here", { listed: { invitation, provider: "tidal", people: 9, seats: 20 } });
kaiList = await call(kai, "GET", "/v1/friends");
const held = kaiList.data.friends.find((f) => f.name === "Ren")?.hosting;
check("more than eight is held to eight", held?.people === 8 && held?.seats === 8, held);

// Time together kept on the service (docs/plans/friends-tab-2.1.md). The service lets one
// address make 60 friends requests a minute, so the test waits for a fresh minute first.
await new Promise((done) => setTimeout(done, 61000));
const podId = "a".repeat(64);
const month = new Date().toISOString().slice(0, 7);
const t0 = Date.now() - 20 * 60 * 1000;
const t1 = Date.now() - 60 * 1000;
const report = (ms, tracks, withId) => ({
  pods: [{ pod: podId, first_ms: t0, last_ms: t1, ms, month, with: [{ id: withId, ms, tracks }] }],
});
const profile = (who, extra) => call(who, "PUT", "/v1/me", { name: who.name, hue: who.hue, picture: webp, show_online: who !== sam, ...extra });
check("a report with stats off is refused", (await call(kai, "POST", "/v1/together", report(1000, [], ren.id))).status === 409);
await profile(kai, { share_stats: true });
const songA = { track: "spotify:track:a", title: "Song A", artist: "Artist One" };
const songB = { track: "spotify:track:b", title: "Song B", artist: "Artist Two" };
check("Kai reports with stats on", (await call(kai, "POST", "/v1/together", report(600000, [{ ...songA, ms: 200000 }], ren.id))).status === 200);
let renStats = await call(kai, "GET", `/v1/friends/${ren.id}/stats`);
check("nothing is kept while Ren does not share", renStats.data.shared === false, renStats.data);
await profile(ren, { share_stats: true });
await call(kai, "POST", "/v1/together", report(600000, [{ ...songA, ms: 200000 }], ren.id));
await call(ren, "POST", "/v1/together", report(540000, [{ ...songA, ms: 250000 }, { ...songB, ms: 20000 }], kai.id));
await call(kai, "POST", "/v1/together", report(600000, [{ ...songA, ms: 200000 }], ren.id));
const fromKai = await call(kai, "GET", `/v1/friends/${ren.id}/stats`);
const fromRen = await call(ren, "GET", `/v1/friends/${kai.id}/stats`);
check("the larger report counts, once, sent twice", fromKai.data.listened_ms === 600000 && fromKai.data.pods === 1, fromKai.data);
check("both friends read the same numbers", JSON.stringify(fromKai.data) === JSON.stringify(fromRen.data), [fromKai.data, fromRen.data]);
check("a track counts at its larger report, one under 30 s does not", fromKai.data.tracks.length === 1 && fromKai.data.tracks[0].ms === 250000, fromKai.data.tracks);
check("artists add up from tracks", fromKai.data.artists[0]?.artist === "Artist One", fromKai.data.artists);
// Songs both loved and the days together: either side may say so, and a key sent twice counts
// once. Yesterday and today make a streak of two.
const today = new Date().toISOString().slice(0, 10);
const yesterday = new Date(Date.now() - 86400000).toISOString().slice(0, 10);
const withLove = (who, other, loved, days) => ({
  pods: [{ pod: podId, first_ms: t0, last_ms: t1, ms: 600000, month, with: [{ id: other.id, ms: 600000, tracks: [], loved, days }] }],
});
await call(kai, "POST", "/v1/together", withLove(kai, ren, ["isrc:A"], [yesterday, today]));
await call(ren, "POST", "/v1/together", withLove(ren, kai, ["isrc:A"], [today]));
const lovedStats = await call(ren, "GET", `/v1/friends/${kai.id}/stats`);
check("a song both loved counts once", lovedStats.data.loved === 1, lovedStats.data);
check("yesterday and today make a streak of two", lovedStats.data.streak === 2 && lovedStats.data.longest === 2, lovedStats.data);
const renList = await call(ren, "GET", "/v1/friends");
check("the list has the streak", renList.data.friends.find((f) => f.id === kai.id)?.streak === 2, renList.data.friends);
const farDay = await call(kai, "POST", "/v1/together", withLove(kai, ren, [], ["2001-01-01"]));
check("a day far from the Pod is refused", farDay.status === 400, farDay);
await call(kai, "PUT", "/v1/me", { name: "Kai", hue: 200, picture: webp, show_online: true });
check("a profile without the field (an older copy) leaves it on", (await call(kai, "GET", `/v1/friends/${ren.id}/stats`)).data.shared === true);
kaiList = await call(kai, "GET", "/v1/friends");
const renRow = kaiList.data.friends.find((f) => f.name === "Ren");
check("the list says when they were last together and who shares", renRow?.last_together_ms === t1 && renRow?.shares_stats === true, renRow);
const sum = await call(kai, "GET", `/v1/me/summary?month=${month}`);
check("the summary has the month's Pod time and the friend of the month", sum.data.pod_ms === 600000 && sum.data.most?.id === ren.id, sum.data);
const tooLong = report(3 * 3600 * 1000, [], ren.id);
check("more time than the Pod lasted is refused", (await call(kai, "POST", "/v1/together", tooLong)).status === 400);
check("a report about a stranger is ignored", (await call(kai, "POST", "/v1/together", report(1000, [], stranger.id))).status === 200);
await profile(ren, { share_stats: false });
await profile(ren, { share_stats: true });
renStats = await call(kai, "GET", `/v1/friends/${ren.id}/stats`);
check("turning it off deletes what was kept for both", renStats.data.shared === true && renStats.data.listened_ms === 0, renStats.data);
check("a stranger cannot read stats", (await call(stranger, "GET", `/v1/friends/${ren.id}/stats`)).status === 404);
await profile(sam, { share_stats: true });
await call(kai, "POST", "/v1/together", report(300000, [], sam.id));
check("Kai and Sam have time kept", (await call(kai, "GET", `/v1/friends/${sam.id}/stats`)).data.listened_ms === 300000);

// The Friends list and the picture endpoint must agree when a merged
// picture gives way to one fronting member with no picture, then returns.
const samSeenByKai = async () => (await call(kai, "GET", "/v1/friends")).data.friends.find((f) => f.id === sam.id);
const samPicture = () => call(kai, "GET", `/v1/people/${sam.id}/picture`);
await profile(sam, { name: "Solo", picture: null });
const solo = await samSeenByKai();
check("a solo front without a picture clears the previous image", solo?.name === "Solo" && solo.has_picture === false);
check("the previous picture is no longer served", (await samPicture()).status === 404);
await profile(sam, { name: "First", show_online: true });
await call(sam, "POST", "/v1/me/here", {});
const back = await samSeenByKai();
check("the returning front has the new name and a picture", back?.name === "First" && back.has_picture && back.online);
const restored = await samPicture();
check("the friend gets the current WebP", restored.status === 200 && Buffer.from(restored.data).toString("base64") === webp);

check("Kai ends the friendship with Sam", (await call(kai, "DELETE", `/v1/friends/${sam.id}`)).status === 200);
await profile(sam, { name: "Next", show_online: true });
await call(sam, "POST", "/v1/me/here", {});
check("a former friend sees no later front or presence", (await samSeenByKai()) === undefined);
check("a former friend cannot fetch the new picture", (await samPicture()).status === 404);
await call(sam, "POST", "/v1/friends/ask", { id: kai.id });
await call(kai, "POST", "/v1/friends/ask", { id: sam.id });
const again = await call(kai, "GET", `/v1/friends/${sam.id}/stats`);
check("friends again start at zero: Remove deleted it for both", again.data.listened_ms === 0, again.data);
check("Kai ends it again", (await call(kai, "DELETE", `/v1/friends/${sam.id}`)).status === 200);
check("Sam no longer has Kai", (await call(sam, "GET", "/v1/friends")).data.friends.length === 0);

for (const who of [kai, ren, sam, stranger]) await call(who, "DELETE", "/v1/me");
const after = await call(ren, "GET", "/v1/friends");
check("forgetting removes the friendships too", after.data.friends.length === 0 && after.data.incoming.length === 0, after.data);

console.log(failures === 0 ? "all passed" : `${failures} failed`);
process.exit(failures === 0 ? 0 : 1);

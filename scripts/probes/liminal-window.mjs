// <wtl> project: orca | file: scripts/probes/liminal-window.mjs | author: watchthelight </wtl>
// Exercise the embedded reader with synthetic page requests and no browser or network.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const source = readFileSync(new URL("../../crates/players/src/attach/liminal_window.rs", import.meta.url), "utf8");
const tap = source.split('pub const TAP: &str = r#"')[1].split('"#;')[0];
const first = "/rest/v1/rpc/members_slim?offset=0&limit=1";
const second = "/rest/v1/rpc/members_slim?offset=1&limit=1";
const active = "/rest/v1/front_log?ended_at=is.null";
const rows = new Map([
  [first, [{ id: "a", name: "First", private_note: "omit" }]],
  [second, [{ id: "b", name: "Second" }]],
  [active, [{ member_id: "b", started_at: "today", note: "omit" }]],
]);
const window = {
  async fetch(url) {
    const data = rows.get(url);
    return { ok: data !== undefined, json: async () => data };
  },
};
runInNewContext(tap, { window, URL, location: { href: "https://example.invalid/" } });
const read = () => window.__orcaLiminal.refresh().catch(() => null);
const members = url => window.fetch(url, { method: "POST" });
const loading = members(first);
assert.equal(window.__orcaLiminal.view().ready, false);
await loading;
await members(second);
await window.fetch(active);
const both = await read();
assert.equal(both.members.map(m => m.id).join(), "a,b");
assert.equal(both.front[0].member_id, "b");
assert(!JSON.stringify(both).includes("omit"));
rows.set(first, [{ id: "a", name: "Changed" }]);
assert.equal((await read()).members[0].name, "Changed");
rows.delete(second);
assert.equal(await read(), null);
rows.set(first, []);
await members(first);
assert.equal(await read(), null);
rows.set(first, [{ id: "c", name: "Other" }]);
rows.set(active, []);
await members(first);
assert.equal((await read()).members.map(m => m.id).join(), "c");
rows.delete(active);
assert.equal(await read(), null);
rows.set(active, []);
rows.delete(first);
assert.equal(await read(), null);
rows.set(first, [{ id: "c", name: "Other" }]);
const pending = read();
await members(first);
assert.equal(await pending, null);
console.log("Liminal page replay passed");

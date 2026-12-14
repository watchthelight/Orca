// <wtl> project: orca | file: apps/desktop/src/control-room.test.js | author: watchthelight </wtl>
// The relay's room for Web Control (services/reports/src/control.js), run here with a made-up
// store and the test's own clock: what happens to a call the host did not take in time, how
// large an answer may be, and what the page is sent under. No Worker and no network is used.
//
// Plain JavaScript, as the Worker is.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ControlRoom, controlPage, pagePolicy } from "../../../services/reports/src/control.js";

function store() {
  const kept = new Map();
  return {
    storage: {
      get: async (key) => kept.get(key),
      put: async (key, value) => void kept.set(key, value),
      setAlarm: async () => {},
      deleteAll: async () => void kept.clear(),
    },
  };
}

/** A request as the room reads one: its action, its headers and its body. */
function request(action, headers, body, length) {
  const text = JSON.stringify(body ?? {});
  return {
    url: `https://room/${action}`,
    headers: new Headers({ ...headers, "content-length": String(length ?? text.length) }),
    json: async () => JSON.parse(text),
  };
}

async function opened() {
  const room = new ControlRoom(store());
  await room.fetch(request("open", {}, { hostKey: "host-key", token: "phone-token" }));
  return {
    room,
    call: (kind, payload) => room.fetch(request("call", { "x-orca-token": "phone-token" }, { kind, payload })),
    pull: () => room.fetch(request("pull", { "x-orca-host-key": "host-key" })),
    reply: (id, result, length) =>
      room.fetch(request("reply", { "x-orca-host-key": "host-key" }, { id, result }, length)),
  };
}

describe("the relay's room", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("hands a call to the host and the host's answer to the phone", async () => {
    const { call, pull, reply } = await opened();
    const waiting = call("command", { do: "pause" });
    const taken = await (await pull()).json();
    expect(taken.call).toMatchObject({ kind: "command", payload: { do: "pause" } });
    await reply(taken.call.id, { ok: true });
    expect(await (await waiting).json()).toEqual({ result: { ok: true } });
  });

  it("takes back a call the host did not take before the phone was told there was no answer", async () => {
    const { call, pull } = await opened();
    // The host is not asking: the add waits in the room.
    const waiting = call("command", { do: "add", track: { title: "Blue hour" } });
    await vi.advanceTimersByTimeAsync(10_000);
    const told = await waiting;
    expect(told.status).toBe(504);
    // The host asks again. The phone already said "no response": the add is not handed out
    // now, or the track would be added after the listener was told it might not have been.
    let taken = null;
    const asking = pull().then((response) => (taken = response));
    await vi.advanceTimersByTimeAsync(1_000);
    expect(taken).toBeNull();
    // What comes after it is handed out as ever.
    const next = call("command", { do: "pause" });
    await vi.advanceTimersByTimeAsync(0);
    await asking;
    expect((await taken.json()).call.payload).toEqual({ do: "pause" });
    await vi.advanceTimersByTimeAsync(10_000);
    await next;
  });

  it("takes an answer from the host that is larger than a call may be", async () => {
    const { call, pull, reply } = await opened();
    const waiting = call("state");
    const taken = await (await pull()).json();
    const accepted = await reply(taken.call.id, { queue: "a long one" }, 300 * 1024);
    expect(accepted.status).toBe(200);
    expect((await waiting).status).toBe(200);
    // A call from the phone keeps the small limit.
    const { room } = await opened();
    const big = await room.fetch(
      request("call", { "x-orca-token": "phone-token" }, { kind: "search", payload: {} }, 300 * 1024),
    );
    expect(big.status).toBe(400);
  });

  it("wants the phone's token and the host's key", async () => {
    const { room } = await opened();
    expect((await room.fetch(request("call", { "x-orca-token": "wrong" }, { kind: "state" }))).status).toBe(401);
    expect((await room.fetch(request("pull", { "x-orca-host-key": "wrong" }))).status).toBe(401);
  });
});

describe("the page the relay sends", () => {
  it("carries a fresh nonce on its one script, and the policy lets only that script run", async () => {
    const first = controlPage();
    const second = controlPage();
    const page = await first.text();
    const nonce = /<script nonce="([A-Za-z0-9_-]{16,})">/.exec(page)?.[1];
    expect(nonce).toBeDefined();
    expect(page).not.toContain("__orca_nonce__");
    expect(page.match(/<script/g)).toHaveLength(1);
    const policy = first.headers.get("content-security-policy");
    expect(policy).toBe(pagePolicy(nonce));
    expect(policy).toContain(`script-src 'nonce-${nonce}'`);
    expect(policy.split(";").find((part) => part.trim().startsWith("script-src"))).not.toContain("unsafe-inline");
    expect(policy).toContain("default-src 'none'");
    expect(policy).toContain("frame-ancestors 'none'");
    // Covers come from the music services, over HTTPS only.
    expect(policy).toContain("img-src https: data:");
    expect(await second.text()).not.toContain(nonce);
    expect(first.headers.get("cache-control")).toBe("no-store");
  });
});

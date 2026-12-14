// <wtl> project: orca | file: scripts/probes/relay-local.mjs | author: watchthelight </wtl>
// Drives the Web Control relay as a phone and as a host, against a Worker that runs on this
// computer and is not reachable from anywhere else:
//
//   cd services/reports && npx wrangler dev --local --port 8798
//   node scripts/probes/relay-local.mjs http://127.0.0.1:8798
//
// It shows three things the unit tests take on trust: that the Worker sends the phone page
// under a policy whose nonce is the one in the page and is new for every answer, that a call
// is carried to the host and back, and that a call the phone was told got no answer is not
// handed to a host that asks later. The host here is this script. No Pod, no player.
// Takes about 12 seconds, most of it the relay's own wait.
const base = process.argv[2] ?? "http://127.0.0.1:8798";
const out = {};
const post = (path, headers, body) =>
  fetch(base + path, { method: "POST", headers: { "content-type": "application/json", ...headers }, body: body === undefined ? undefined : JSON.stringify(body) });

const opened = await post("/v1/control/open", {}).then((answer) => answer.json());
const { room, hostKey, token } = opened;
out.roomOpened = typeof room === "string" && typeof hostKey === "string" && typeof token === "string";

async function page() {
  const answer = await fetch(`${base}/control/${room}`);
  const policy = answer.headers.get("content-security-policy") ?? "";
  const text = await answer.text();
  const inPolicy = /script-src 'nonce-([A-Za-z0-9_-]+)'/.exec(policy)?.[1] ?? null;
  const scripts = [...text.matchAll(/<script\b([^>]*)>/g)].map((found) => found[1]);
  return { status: answer.status, policy, inPolicy, scripts, placeholderLeft: text.includes("__orca_nonce__"), handlers: / on[a-z]+="/.test(text) };
}
const [first, second] = [await page(), await page()];
out.page = {
  status: first.status,
  scripts: first.scripts.length,
  nonceInPolicyIsTheScripts: first.inPolicy !== null && first.scripts[0]?.includes(`nonce="${first.inPolicy}"`) === true,
  newNonceForEveryAnswer: first.inPolicy !== second.inPolicy,
  placeholderLeft: first.placeholderLeft,
  inlineHandlerAllowed: /script-src[^;]*'unsafe-inline'/.test(first.policy),
  handlerAttributesInThePage: first.handlers,
  policy: first.policy.replace(first.inPolicy ?? "", "(fresh)"),
};

const pull = () => post(`/v1/control/${room}/pull`, { "x-orca-host-key": hostKey });
const call = (body) => post(`/v1/control/${room}/call`, { "x-orca-token": token }, body);
const reply = (id, result) => post(`/v1/control/${room}/reply`, { "x-orca-host-key": hostKey }, { id, result });

// A call that the host takes and answers.
{
  const host = pull().then(async (answer) => {
    const { call: got } = await answer.json();
    await reply(got.id, { echoed: got.kind });
    return got.kind;
  });
  const phone = await call({ kind: "state" });
  out.answeredCall = { status: phone.status, result: await phone.json(), hostSaw: await host };
}

// A call nobody takes: the phone is told so after the relay's wait. A host that asks after
// that must not be handed it. The next call is the one it gets.
{
  const began = Date.now();
  const lost = await call({ kind: "command", payload: { name: "lost" } });
  const waited = Date.now() - began;
  const next = call({ kind: "command", payload: { name: "next" } });
  const handed = await pull().then((answer) => (answer.status === 204 ? null : answer.json()));
  if (handed?.call) await reply(handed.call.id, { ok: true });
  out.lostCall = {
    status: lost.status,
    waitedMs: Math.round(waited / 100) * 100,
    hostThenHandedTheCall: handed?.call?.payload?.name ?? null,
    theLostCallWasHandedOver: JSON.stringify(handed ?? "").includes("lost"),
    nextCallStatus: (await next).status,
  };
}

out.wrongToken = (await post(`/v1/control/${room}/call`, { "x-orca-token": "wrong" }, { kind: "state" })).status;
out.wrongHostKey = (await post(`/v1/control/${room}/pull`, { "x-orca-host-key": "wrong" })).status;
console.log(JSON.stringify(out, null, 2));
const good =
  out.roomOpened && out.page.status === 200 && out.page.scripts === 1 && out.page.nonceInPolicyIsTheScripts &&
  out.page.newNonceForEveryAnswer && !out.page.placeholderLeft && !out.page.inlineHandlerAllowed &&
  out.answeredCall.status === 200 && out.lostCall.status === 504 && !out.lostCall.theLostCallWasHandedOver &&
  out.wrongToken === 401 && out.wrongHostKey === 401;
process.exit(good ? 0 : 1);

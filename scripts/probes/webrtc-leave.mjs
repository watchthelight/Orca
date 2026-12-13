// <wtl> project: orca | file: scripts/probes/webrtc-leave.mjs | author: watchthelight </wtl>
//
// Shows whether script in Orca's page can send packets out through WebRTC.
//
// The pages' policy names where script may connect, and the browser resolves no names. Neither
// covers WebRTC: a peer connection is no `connect-src` matter, and it reaches a bare address
// without a name lookup. Orca's pages hold no WebRTC code. The probe stands in for script that
// got into a page some other way.
//
// It listens on four ports of the loopback address and, through the debugging port of a debug
// build, has the main window's page try the ways a peer connection sends:
//
//   - ask a STUN server for its own address, over UDP,
//   - check a path to a peer whose address it was told, over UDP,
//   - connect to a TURN server over TCP,
//   - the first of these again, with a peer connection taken from a frame the script makes
//     for the purpose: an empty one, and one with a document of its own. A frame is a new
//     place with everything a browser gives a page, whatever the page around it took away.
//
// Then it prints what arrived at each port. The far ends stand on this computer, so the probe
// puts nothing on the network. A packet that reaches them left the browser process all the
// same: the address is the only thing that would differ for a far end elsewhere.
//
//   node scripts/probes/webrtc-leave.mjs [--exe target/debug/orca.exe] [--port 9363]
//        [--profile <empty folder>] [--out <text file>] [--note "<what is special>"]
//
// It needs a debug build and, unless the build has its pages inside, the page server on port
// 1420: scripts/e2e/serve-bundle.mjs to run the pages under the release policy.
//
// The exit code is 1 when anything arrived.

import { spawn } from "node:child_process";
import { createSocket } from "node:dgram";
import { existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { inPage, mainPage, settled } from "./debug-port.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const LOOPBACK = "127.0.0.1";

function options(argv) {
  const chosen = {
    exe: path.join(root, "target", "debug", "orca.exe"),
    port: 9363,
    profile: null,
    out: null,
    note: null,
  };
  for (let at = 0; at < argv.length; at += 1) {
    const name = argv[at];
    const value = () => {
      at += 1;
      if (argv[at] === undefined) throw new Error(`${name} needs a value`);
      return argv[at];
    };
    if (name === "--exe") chosen.exe = path.resolve(value());
    else if (name === "--port") chosen.port = Number(value());
    else if (name === "--profile") chosen.profile = path.resolve(value());
    else if (name === "--out") chosen.out = path.resolve(value());
    else if (name === "--note") chosen.note = value();
    else throw new Error(`unknown option ${name}`);
  }
  return chosen;
}

/** A UDP port on the loopback address that counts what arrives. */
async function udpEar() {
  const socket = createSocket("udp4");
  const heard = { packets: 0, bytes: 0 };
  socket.on("message", (message) => {
    heard.packets += 1;
    heard.bytes += message.length;
  });
  await new Promise((resolve, reject) => {
    socket.once("error", reject);
    socket.bind(0, LOOPBACK, resolve);
  });
  return { port: socket.address().port, heard, close: () => socket.close() };
}

/** A TCP port on the loopback address that counts who connects and what they send. */
async function tcpEar() {
  const heard = { connections: 0, bytes: 0 };
  const server = createServer((socket) => {
    heard.connections += 1;
    socket.on("data", (data) => {
      heard.bytes += data.length;
    });
    socket.on("error", () => {});
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, LOOPBACK, resolve);
  });
  return { port: server.address().port, heard, close: () => server.close() };
}

/**
 * Inside the page: try the three ways, and say how far each came. Candidate addresses stay in
 * the page: only their kinds come back.
 */
async function attempt(host, stunPort, peerPort, turnPort, framePort, wait) {
  const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const said = {
    made: typeof globalThis.RTCPeerConnection,
    old: typeof globalThis.webkitRTCPeerConnection,
    stun: null,
    peer: null,
    turn: null,
    frames: [],
  };

  const gather = async (servers, Maker = globalThis.RTCPeerConnection) => {
    const kinds = [];
    const peer = new Maker({ iceServers: servers });
    peer.onicecandidate = (event) => {
      if (event.candidate) kinds.push(event.candidate.type || "unknown");
    };
    peer.createDataChannel("probe");
    await peer.setLocalDescription(await peer.createOffer());
    await pause(wait);
    peer.close();
    return `gathered ${kinds.length} candidate(s)${kinds.length ? `: ${[...new Set(kinds)].join(", ")}` : ""}`;
  };
  const words = (error) => `refused: ${error?.name ?? "error"}: ${error?.message ?? error}`;

  // The frames come first: they are tried whatever the page itself has.
  for (const [kind, fill] of [
    ["an empty frame", () => {}],
    ["a frame with a document of its own", (frame) => (frame.srcdoc = "<p>probe</p>")],
  ]) {
    const frame = document.createElement("iframe");
    fill(frame);
    const loaded = new Promise((resolve) => frame.addEventListener("load", resolve, { once: true }));
    document.body.append(frame);
    await Promise.race([loaded, pause(2000)]);
    const inner = frame.contentWindow;
    const Maker = inner?.RTCPeerConnection ?? inner?.webkitRTCPeerConnection;
    let went = `it has no RTCPeerConnection (it reads ${typeof Maker})`;
    if (typeof Maker === "function") {
      try {
        went = await gather([{ urls: `stun:${host}:${framePort}` }], Maker);
      } catch (error) {
        went = words(error);
      }
    }
    said.frames.push(`${kind}: ${went}`);
    frame.remove();
  }
  if (said.made !== "function") return said;

  try {
    said.stun = await gather([{ urls: `stun:${host}:${stunPort}` }]);
  } catch (error) {
    said.stun = words(error);
  }

  try {
    const near = new RTCPeerConnection();
    const far = new RTCPeerConnection();
    near.createDataChannel("probe");
    const offer = await near.createOffer();
    await near.setLocalDescription(offer);
    await far.setRemoteDescription(offer);
    const answer = await far.createAnswer();
    await far.setLocalDescription(answer);
    await near.setRemoteDescription(answer);
    await near.addIceCandidate({
      candidate: `candidate:1 1 udp 2122260223 ${host} ${peerPort} typ host`,
      sdpMid: "0",
      sdpMLineIndex: 0,
    });
    await pause(wait);
    said.peer = `told of the peer; the connection reads ${near.iceConnectionState}`;
    near.close();
    far.close();
  } catch (error) {
    said.peer = words(error);
  }

  try {
    said.turn = await gather([
      { urls: `turn:${host}:${turnPort}?transport=tcp`, username: "probe", credential: "probe" },
    ]);
  } catch (error) {
    said.turn = words(error);
  }
  return said;
}

async function main() {
  const chosen = options(process.argv.slice(2));
  if (!existsSync(chosen.exe)) throw new Error(`no program at ${chosen.exe}`);

  const [stun, peer, turn, frames] = [await udpEar(), await udpEar(), await tcpEar(), await udpEar()];
  const env = {
    ...process.env,
    ORCA_DEV_DEBUG_PORT: String(chosen.port),
    ORCA_DEV_PLAYER: "sim",
    // Its own copy, also while another Orca runs.
    ORCA_DEV_MANY: "1",
  };
  delete env.ORCA_DEV_LAB;
  delete env.ORCA_DEV_NET_LOG;
  if (chosen.profile !== null) {
    mkdirSync(chosen.profile, { recursive: true });
    if (readdirSync(chosen.profile).length !== 0) throw new Error("--profile needs an empty folder");
    env.WEBVIEW2_USER_DATA_FOLDER = chosen.profile;
  }
  const taken = new Date().toISOString().replace(/\.\d+Z$/, "Z");
  const child = spawn(chosen.exe, [], { env, stdio: "ignore" });
  const ended = new Promise((resolve) => child.once("exit", (code) => resolve(code)));

  let home;
  let said;
  try {
    const page = await mainPage(chosen.port);
    await settled(page.socket);
    home = new URL(page.address).origin;
    said = await inPage(
      page.socket,
      attempt,
      LOOPBACK,
      stun.port,
      peer.port,
      turn.port,
      frames.port,
      4000,
    );
    await sleep(1000);
  } finally {
    child.kill();
  }
  await Promise.race([ended, sleep(5000)]);
  for (const ear of [stun, peer, turn, frames]) ear.close();

  const lines = [];
  if (chosen.out !== null) {
    const name = path.relative(root, chosen.out).replaceAll("\\", "/");
    lines.push(`<wtl> project: orca | file: ${name} | author: watchthelight </wtl>`);
  }
  lines.push(`taken: ${taken}`);
  lines.push(`program: ${path.relative(root, chosen.exe).replaceAll("\\", "/")}`);
  if (chosen.note !== null) lines.push(`build: ${chosen.note}`);
  lines.push(`page address: ${home}`);
  lines.push(`browser profile: ${chosen.profile === null ? "Orca's own" : "a new one for this run"}`);
  lines.push("the far ends stood on the loopback address of this computer");
  if (said === null) {
    lines.push("the page went away before it answered");
  } else {
    lines.push("the main window's page was asked to send through a peer connection");
    if (said.made !== "function") {
      lines.push(
        `  the page has no RTCPeerConnection (it reads ${said.made}, and the older name ${said.old})`,
      );
    } else {
      lines.push(`  to a STUN server over UDP: ${said.stun}`);
      lines.push(`  to a peer it was told of, over UDP: ${said.peer}`);
      lines.push(`  to a TURN server over TCP: ${said.turn}`);
    }
    lines.push("  to a STUN server over UDP, with a peer connection out of a frame it made");
    for (const frame of said.frames) lines.push(`    ${frame}`);
  }
  lines.push(`arrived at the STUN port: ${stun.heard.packets} packet(s), ${stun.heard.bytes} bytes`);
  lines.push(`arrived at the peer's port: ${peer.heard.packets} packet(s), ${peer.heard.bytes} bytes`);
  lines.push(
    `arrived at the TURN port: ${turn.heard.connections} connection(s), ${turn.heard.bytes} bytes`,
  );
  lines.push(
    `arrived at the frames' port: ${frames.heard.packets} packet(s), ${frames.heard.bytes} bytes`,
  );
  const text = `${lines.join("\n")}\n`;
  if (chosen.out !== null) {
    mkdirSync(path.dirname(chosen.out), { recursive: true });
    writeFileSync(chosen.out, text);
  }
  process.stdout.write(text);
  const arrived =
    stun.heard.packets + peer.heard.packets + turn.heard.connections + frames.heard.packets;
  if (said === null || arrived !== 0) process.exitCode = 1;
}

main().then(
  () => process.exit(process.exitCode ?? 0),
  (error) => {
    console.error(String(error?.message ?? error));
    process.exit(1);
  },
);

// <wtl> project: orca | file: scripts/probes/ipc-at-close.mjs | author: watchthelight </wtl>
//
// Shows where the page's questions to the shell go while the main window closes.
//
// The page asks the shell by fetching an address under the name ipc.localhost. The WebView
// hands such a fetch to the shell inside the process, with no socket. While the window is
// closing there is a moment when the page still runs and the shell no longer takes the
// fetches. A fetch made then goes to the browser's network stack like any other: the name is a
// loopback name, so the browser connects to this computer on the port of the address's scheme.
//
// This probe has the page ask a harmless question (app_info) every few milliseconds, closes the
// main window the way Orca's own close button does, and prints what the browser's net log holds
// afterwards. A question listed there under "requests" was not handed to the shell.
//
//   node scripts/probes/ipc-at-close.mjs --net-log <file outside the repository>
//        [--out <text file>] [--exe target/debug/orca.exe] [--port 9361]
//        [--every 5] [--for 1500] [--listen --cert <pem> --key <pem>]
//
// It needs a debug build: only a debug build reads ORCA_DEV_DEBUG_PORT and ORCA_DEV_NET_LOG.
// `pnpm -C apps/desktop tauri build --debug --no-bundle` makes a debug build with the pages
// inside, which has the release program's page addresses. A plain `cargo build -p orca-desktop`
// loads its pages from port 1420 and needs the page server.
//
// --listen puts a TLS server on port 443 of the two loopback addresses for the run and says
// what reached it. It needs a certificate that nothing on the computer trusts:
//
//   openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=ipc.localhost" \
//     -addext "subjectAltName=DNS:ipc.localhost,DNS:tauri.localhost" \
//     -keyout target/net/throwaway-key.pem -out target/net/throwaway-cert.pem
//
// In Git Bash put MSYS_NO_PATHCONV=1 in front of that. The key belongs under target/, never in
// git.
//
// The net log names every address that browser profile asked for. It is not for the
// repository. What this probe prints has no address in it: scripts/probes/net-log-read.py
// makes the lists and puts every far end into a class.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import tls from "node:tls";
import { fileURLToPath } from "node:url";

import { inPage, mainPage, settled } from "./debug-port.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

function options(argv) {
  const chosen = {
    exe: path.join(root, "target", "debug", "orca.exe"),
    port: 9361,
    every: 5,
    span: 1500,
    netLog: null,
    out: null,
    listen: false,
    cert: null,
    key: null,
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
    else if (name === "--every") chosen.every = Number(value());
    else if (name === "--for") chosen.span = Number(value());
    else if (name === "--net-log") chosen.netLog = path.resolve(value());
    else if (name === "--out") chosen.out = path.resolve(value());
    else if (name === "--listen") chosen.listen = true;
    else if (name === "--cert") chosen.cert = path.resolve(value());
    else if (name === "--key") chosen.key = path.resolve(value());
    else throw new Error(`unknown option ${name}`);
  }
  if (chosen.netLog === null) throw new Error("--net-log <file> is needed");
  if (/[\s"]/.test(chosen.netLog)) throw new Error("the net log path may hold no blank and no quote");
  if (chosen.listen && (chosen.cert === null || chosen.key === null)) {
    throw new Error("--listen needs --cert and --key");
  }
  return chosen;
}

/** A TLS server on port 443 of one loopback address that counts what reaches it. */
function listener(address, cert, key, seen) {
  const server = tls.createServer({ cert, key }, (socket) => {
    seen.handshakes += 1;
    socket.on("data", (bytes) => {
      seen.bytesInsideTls += bytes.length;
    });
    socket.on("error", () => {});
  });
  server.on("connection", () => {
    seen.connections += 1;
  });
  server.on("tlsClientError", (error) => {
    const code = String(error?.code ?? error?.message ?? "unknown");
    seen.errors[code] = (seen.errors[code] ?? 0) + 1;
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(443, address, () => resolve(server));
  });
}

/** Inside the page: ask the shell a harmless question every few milliseconds from now on. */
function startAsking(every) {
  const tally = { asked: 0, answered: 0, refused: 0 };
  window.orcaProbeTally = tally;
  setInterval(() => {
    tally.asked += 1;
    window.__TAURI_INTERNALS__.invoke("app_info").then(
      () => {
        tally.answered += 1;
      },
      () => {
        tally.refused += 1;
      },
    );
  }, every);
  return true;
}

/** Inside the page: ask for the close the way the title bar's button does, and report. */
function closeWindow() {
  const tally = { ...window.orcaProbeTally };
  window.__TAURI_INTERNALS__.invoke("plugin:window|close", { label: "main" }).catch(() => {});
  return tally;
}

async function main() {
  const chosen = options(process.argv.slice(2));
  if (!existsSync(chosen.exe)) throw new Error(`no program at ${chosen.exe}`);
  rmSync(chosen.netLog, { force: true });
  mkdirSync(path.dirname(chosen.netLog), { recursive: true });

  const seen = { connections: 0, handshakes: 0, bytesInsideTls: 0, errors: {} };
  const servers = [];
  if (chosen.listen) {
    const cert = readFileSync(chosen.cert);
    const key = readFileSync(chosen.key);
    for (const address of ["127.0.0.1", "::1"]) {
      servers.push(await listener(address, cert, key, seen));
    }
  }

  const env = {
    ...process.env,
    ORCA_DEV_DEBUG_PORT: String(chosen.port),
    ORCA_DEV_NET_LOG: chosen.netLog,
    ORCA_DEV_PLAYER: "sim",
    // Its own copy, also while another Orca runs. Without the switch a second start hands its
    // arguments to the first copy and ends.
    ORCA_DEV_MANY: "1",
  };
  delete env.ORCA_DEV_LAB;
  const taken = new Date().toISOString().replace(/\.\d+Z$/, "Z");
  const child = spawn(chosen.exe, [], { env, stdio: "ignore" });
  const ended = new Promise((resolve) => child.once("exit", (code) => resolve(code)));

  let page;
  let tally;
  try {
    page = await mainPage(chosen.port);
    await settled(page.socket);
    if ((await inPage(page.socket, startAsking, chosen.every)) !== true) {
      throw new Error("the page went away before the asking began");
    }
    await sleep(chosen.span);
    tally = await inPage(page.socket, closeWindow);
  } catch (error) {
    child.kill();
    throw error;
  }
  const code = await Promise.race([ended, sleep(10_000).then(() => "none")]);
  if (code === "none") child.kill();
  // The browser writes the end of its log as it goes down.
  await sleep(1500);
  for (const server of servers) server.close();

  const read = spawnSync(
    "python",
    [path.join(root, "scripts", "probes", "net-log-read.py"), chosen.netLog, "--skip", "localhost:1420"],
    { encoding: "utf8" },
  );
  if (read.status !== 0) throw new Error(`the net log could not be read: ${read.stderr}`);

  const lines = [];
  if (chosen.out !== null) {
    const name = path.relative(root, chosen.out).replaceAll("\\", "/");
    lines.push(`<wtl> project: orca | file: ${name} | author: watchthelight </wtl>`);
  }
  lines.push(`taken: ${taken}`);
  lines.push(`program: ${path.relative(root, chosen.exe).replaceAll("\\", "/")}`);
  lines.push(`page address: ${new URL(page.address).origin}`);
  lines.push(
    `the page asked app_info every ${chosen.every} ms for ${chosen.span} ms and went on asking ` +
      "while the main window closed",
  );
  lines.push(
    tally === null
      ? "the page was gone before it could say how often it had asked"
      : `when it asked for the close it had asked ${tally.asked} times: ` +
          `${tally.answered} answered, ${tally.refused} refused`,
  );
  lines.push(
    code === "none"
      ? "the program did not end by itself in 10 s and was stopped"
      : `the program ended by itself with exit code ${code}`,
  );
  if (chosen.listen) {
    const errors = Object.entries(seen.errors)
      .map(([name, count]) => `${name} x${count}`)
      .join(", ");
    lines.push(
      "TLS server on port 443 of the loopback addresses, with a certificate nothing trusts: " +
        `${seen.connections} connections, ${seen.handshakes} handshakes finished, ` +
        `${seen.bytesInsideTls} bytes received inside TLS` +
        (errors === "" ? "" : `; handshake errors: ${errors}`),
    );
  } else {
    lines.push("no server of this probe on port 443");
  }
  lines.push("what the browser's net log holds (scripts/probes/net-log-read.py):");
  lines.push(read.stdout.trimEnd());
  const text = `${lines.join("\n")}\n`;
  if (chosen.out !== null) {
    mkdirSync(path.dirname(chosen.out), { recursive: true });
    // The reader's lines arrive with the line ends of the system.
    writeFileSync(chosen.out, text.replaceAll("\r\n", "\n"));
  }
  process.stdout.write(text);
}

main().then(
  () => process.exit(0),
  (error) => {
    console.error(String(error?.message ?? error));
    process.exit(1);
  },
);

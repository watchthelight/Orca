// <wtl> project: orca | file: scripts/probes/si-profile.mjs | author: watchthelight </wtl>
// Starts a program, lets it settle, and asks System Informer what the program and every
// process under it held and used over the seconds that followed: memory by kind, processor
// time, threads, handles, input and output. The numbers are System Informer's own, read
// through its MCP broker (simcp.exe), so two programs measured this way can be laid side by
// side (docs/decisions/0025).
//
//   node scripts/probes/si-profile.mjs --out <file.json> [--settle 12] [--window 10]
//        [--set NAME=VALUE]... -- <program> [arguments]
//
// System Informer has to be running with its AgentTools plugin on. The program is started
// with the caller's environment plus the --set entries, is left alone for --settle seconds
// and then for --window seconds, which is the stretch System Informer's history is read
// over. Afterwards the program and what it started are ended with taskkill: only run it on a
// test copy. Nothing is read from any process but those of the tree it started.
import { spawn, spawnSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import readline from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";

const BROKER = "C:\\Program Files\\SystemInformer\\simcp.exe";

const options = { settle: 12, window: 10, set: [], out: null };
const rest = process.argv.slice(2);
let command = [];
while (rest.length) {
  const word = rest.shift();
  if (word === "--") {
    command = rest.splice(0);
  } else if (word === "--set") {
    options.set.push(rest.shift());
  } else {
    options[word.replace(/^--/, "")] = rest.shift();
  }
}
if (!command.length || !options.out) {
  console.error("usage: si-profile.mjs --out <file.json> [--settle s] [--window s] [--set N=V]... -- <program> [arguments]");
  process.exit(2);
}

const broker = spawn(BROKER, [], { stdio: ["pipe", "pipe", "ignore"] });
const waiting = new Map();
let next = 0;
readline.createInterface({ input: broker.stdout }).on("line", (line) => {
  try {
    const message = JSON.parse(line);
    if (waiting.has(message.id)) {
      waiting.get(message.id)(message);
      waiting.delete(message.id);
    }
  } catch {
    // A line that is not an answer is the broker's own chatter.
  }
});
const send = (method, params) =>
  new Promise((resolve, reject) => {
    const id = ++next;
    const timer = setTimeout(() => reject(new Error(`System Informer did not answer ${method}`)), 30000);
    waiting.set(id, (message) => {
      clearTimeout(timer);
      resolve(message);
    });
    broker.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
  });
const ask = async (name, parameters) => {
  const answer = await send("tools/call", { name, arguments: parameters });
  if (answer.error || answer.result?.isError) throw new Error(`${name}: ${JSON.stringify(answer.error ?? answer.result?.content)}`);
  return answer.result.structuredContent;
};

const hello = await send("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "orca-si-profile", version: "1" } });
broker.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");

const environment = { ...process.env };
for (const entry of options.set) {
  const at = entry.indexOf("=");
  environment[entry.slice(0, at)] = entry.slice(at + 1);
}
const started = Date.now();
const child = spawn(command[0], command.slice(1), { env: environment, stdio: "ignore" });
await sleep((Number(options.settle) + Number(options.window)) * 1000);

// The tree: the program and everything that names one of the tree as its parent.
const tree = [];
const seen = new Set();
let layer = [child.pid];
const root = (await ask("list_processes", { pids: [child.pid] })).processes ?? [];
for (const one of root) {
  tree.push(one);
  seen.add(one.pid);
}
while (layer.length) {
  const below = [];
  for (const parent of layer) {
    const answer = await ask("list_processes", { parent_pid: parent });
    for (const one of answer.processes ?? []) {
      if (seen.has(one.pid)) continue;
      seen.add(one.pid);
      tree.push(one);
      below.push(one.pid);
    }
  }
  layer = below;
}

const rows = [];
for (const one of tree) {
  try {
    const detail = await ask("get_process", { pid: one.pid, include_statistics: true });
    const history = await ask("get_process_history", { pid: one.pid, window_seconds: Number(options.window) });
    const memory = (await ask("get_process_memory_regions", { pid: one.pid, summary_only: true })).summary;
    rows.push({
      pid: one.pid,
      name: one.name,
      kind: (/--type=([a-z-]+)/.exec(detail.command_line ?? "") ?? [null, "main"])[1],
      private_bytes: one.private_bytes,
      working_set_bytes: one.working_set_bytes,
      private_working_set_bytes: detail.working_set_private_bytes,
      shared_commit_bytes: detail.shared_commit_bytes,
      committed_bytes: memory?.committed_bytes,
      threads: one.thread_count,
      handles: one.handle_count,
      processor_seconds: (detail.kernel_time ?? 0) + (detail.user_time ?? 0),
      hard_faults: detail.hard_fault_count,
      context_switches: detail.context_switches,
      disk_read_bytes: detail.disk_counters?.read_bytes,
      disk_write_bytes: detail.disk_counters?.write_bytes,
      cpu_share: { average: history.cpu_usage?.average, maximum: history.cpu_usage?.maximum, samples: history.sample_count },
      private_bytes_in_window: history.private_bytes,
      gpu: Object.fromEntries(Object.entries(detail).filter(([key]) => key.startsWith("gpu"))),
    });
  } catch (error) {
    rows.push({ pid: one.pid, name: one.name, failed: String(error.message ?? error) });
  }
}
const system = await ask("get_system_info", {});
spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
broker.kill();

const sum = (key) => rows.reduce((total, row) => total + (row[key] ?? 0), 0);
const processors = system.processor_count ?? system.logical_processors ?? system.cpu?.logical_processors ?? null;
const cpuAverage = rows.reduce((total, row) => total + (row.cpu_share?.average ?? 0), 0);
const result = {
  program: command.join(" "),
  system_informer: hello.result?.serverInfo?.version,
  taken: new Date(started).toISOString(),
  settle_seconds: Number(options.settle),
  window_seconds: Number(options.window),
  logical_processors: processors,
  totals: {
    processes: rows.length,
    private_bytes: sum("private_bytes"),
    working_set_bytes: sum("working_set_bytes"),
    private_working_set_bytes: sum("private_working_set_bytes"),
    threads: sum("threads"),
    handles: sum("handles"),
    processor_seconds_since_start: sum("processor_seconds"),
    hard_faults: sum("hard_faults"),
    cpu_share_of_machine_average: cpuAverage,
    cpu_percent_of_one_processor_average: processors ? cpuAverage * processors * 100 : null,
  },
  processes: rows,
};
writeFileSync(options.out, JSON.stringify(result, null, 1));
const megabytes = (bytes) => (bytes / 1048576).toFixed(1);
console.log(`${rows.length} processes; private ${megabytes(result.totals.private_bytes)} MB; working sets ${megabytes(result.totals.working_set_bytes)} MB, of them private ${megabytes(result.totals.private_working_set_bytes)} MB; threads ${result.totals.threads}; handles ${result.totals.handles}; processor ${result.totals.processor_seconds_since_start.toFixed(2)} s since start; over the window ${result.totals.cpu_percent_of_one_processor_average === null ? "?" : result.totals.cpu_percent_of_one_processor_average.toFixed(3)} percent of one processor (${processors} logical)`);
for (const row of rows) {
  console.log(row.failed ? `  ${row.pid} ${row.name}: ${row.failed}` : `  ${String(row.pid).padEnd(6)} ${row.name.padEnd(22)} ${String(row.kind).padEnd(12)} private ${megabytes(row.private_bytes).padStart(7)} MB  working set ${megabytes(row.working_set_bytes).padStart(7)} MB  threads ${String(row.threads).padStart(3)}  handles ${String(row.handles).padStart(5)}  cpu ${(100 * (row.cpu_share?.average ?? 0)).toFixed(4)} percent of the machine`);
}
process.exit(0);

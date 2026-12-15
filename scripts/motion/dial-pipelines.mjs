// <wtl> project: orca | file: scripts/motion/dial-pipelines.mjs | author: watchthelight </wtl>
// Which programs the graphics process had to build while the dial did something, read from a
// trace that scripts/motion/dial-profile.mjs recorded (docs/design/sun-dial-frames.md, "The
// first opening").
//
//   DIAL_TRACE_MORE=toplevel,gpu.dawn,disabled-by-default-skia.gpu,disabled-by-default-skia.shaders \
//     node scripts/motion/dial-profile.mjs <address:port> <folder> open
//   node scripts/motion/dial-pipelines.mjs <folder>/open.trace.json
//
// The browser draws with Skia's Graphite on Dawn. The first time something is drawn in a way
// nothing was drawn before, a render pipeline is made for it: the shaders are written out,
// compiled by Direct3D's compiler on a worker thread, and the graphics process's main thread
// waits for them before it draws on. The browser keeps the compiled programs in its profile,
// so this shows on a profile that has never drawn the thing, and again after an update of the
// browser or of the graphics driver.
//
// Between the two marks the page set, prints: every task of the graphics process's main thread
// over 5 ms, and every pipeline built, longest first, with the label Skia gives it (the kind of
// shape, then what fills it) and the long task it fell into. Times are milliseconds.

import { readFileSync } from "node:fs";

const file = process.argv[2];
if (file === undefined) {
  console.error("usage: node scripts/motion/dial-pipelines.mjs <trace.json>");
  process.exit(2);
}
const events = JSON.parse(readFileSync(file, "utf8")).traceEvents;
const processes = new Map();
for (const event of events) {
  if (event.ph === "M" && event.name === "process_name") processes.set(event.pid, event.args.name);
}
const mark = (name) => events.find((event) => event.name === name && (event.cat ?? "").includes("blink.user_timing"))?.ts;
const begin = mark("dial-begin");
const end = mark("dial-end");
if (begin === undefined || end === undefined) {
  console.error("the trace has no dial-begin and dial-end marks");
  process.exit(1);
}
const ms = (us) => Math.round(us / 100) / 10;
const graphics = events.filter(
  (event) => event.ph === "X" && (processes.get(event.pid) ?? "").includes("GPU") && event.ts >= begin && event.ts <= end,
);
const tasks = graphics.filter((event) => event.name === "GPUTask" && event.dur > 5000).sort((a, b) => a.ts - b.ts);
const built = graphics.filter((event) => event.name === "CreatePipelineAsyncEvent::InitializeImpl");
const compiles = graphics.filter((event) => event.name === "CompileShaderFXC");
const sum = (list) => ms(list.reduce((total, event) => total + event.dur, 0));

console.log(
  JSON.stringify(
    {
      windowMs: ms(end - begin),
      longTasks: tasks.map((task) => ({ at: ms(task.ts - begin), ms: ms(task.dur) })),
      longTasksMs: sum(tasks),
      pipelinesBuilt: built.length,
      pipelinesMs: sum(built),
      shaderCompiles: compiles.length,
      shaderCompilesMs: sum(compiles),
      pipelines: built
        .sort((a, b) => b.dur - a.dur)
        .map((event) => ({
          ms: ms(event.dur),
          at: ms(event.ts - begin),
          inTask: tasks.findIndex((task) => task.ts <= event.ts && event.ts <= task.ts + task.dur),
          label: event.args?.label ?? "",
        })),
    },
    null,
    2,
  ),
);

// <wtl> project: orca | file: scripts/motion/dial-frames.mjs | author: watchthelight </wtl>
// Counts the frames in the traces that scripts/motion/dial-profile.mjs recorded
// (docs/design/sun-dial-frames.md).
//
//   node scripts/motion/dial-frames.mjs <folder> [case ...]
//
// For every <case>.trace.json in the folder, between the two marks the page set:
// - the interval the browser's frame source runs at, as the browser itself says it
//   (`interval_us` of the frames it begins);
// - the frames the page's compositor accounted for, by what became of them: presented,
//   dropped, or no change to show;
// - the times at which the display compositor showed a frame, the gaps between them, and
//   the gaps longer than one and a half intervals with the time they fell at;
// - the times at which a new picture from the page's main thread reached the compositor.
//   The dial is moved by script, so this is the count that says whether the dial itself
//   moved on a frame: the display can show a frame in time that has nothing new in it;
// - what the page's main thread did: script (events, callbacks, timers), style, layout,
//   pre-paint, paint, layerize and commit, per frame it began and in total;
// - raster work on the page's worker threads and the time the graphics process spent drawing
//   and presenting.
//
// Times are milliseconds. Prints one JSON object.
import { readdirSync, readFileSync } from "node:fs";

const [folder, ...named] = process.argv.slice(2);
if (folder === undefined) {
  console.error("usage: node scripts/motion/dial-frames.mjs <folder> [case ...]");
  process.exit(2);
}
const files = readdirSync(folder)
  .filter((name) => name.endsWith(".trace.json"))
  .map((name) => name.replace(".trace.json", ""))
  .filter((name) => named.length === 0 || named.includes(name));

const round = (n, places = 2) => Math.round(n * 10 ** places) / 10 ** places;
function spread(list) {
  if (list.length === 0) return null;
  const sorted = [...list].sort((a, b) => a - b);
  const at = (q) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
  return {
    n: sorted.length,
    median: round(at(0.5)),
    p95: round(at(0.95)),
    max: round(sorted[sorted.length - 1]),
    sum: round(sorted.reduce((a, b) => a + b, 0)),
  };
}

function count(name) {
  const events = JSON.parse(readFileSync(`${folder}/${name}.trace.json`, "utf8")).traceEvents;
  const begin = events.find((e) => e.name === "dial-begin")?.ts;
  const end = events.find((e) => e.name === "dial-end")?.ts;
  if (begin === undefined || end === undefined) return { error: "no marks" };
  const inside = (e) => e.ts >= begin && e.ts <= end;
  const ms = (us) => us / 1000;

  const threads = new Map();
  for (const e of events) {
    if (e.ph === "M" && e.name === "thread_name") threads.set(`${e.pid}/${e.tid}`, e.args.name);
  }
  const on = (e, thread) => threads.get(`${e.pid}/${e.tid}`) === thread;

  // The interval of the frame source.
  const intervals = events
    .filter((e) => e.name === "Scheduler::BeginFrame" && inside(e))
    .map((e) => e.args?.args?.interval_us)
    .filter((n) => typeof n === "number");
  const interval = intervals.length === 0 ? 16667 : intervals.sort((a, b) => a - b)[intervals.length >> 1];

  // What became of every frame the page's compositor began.
  const states = {};
  let smooth = 0;
  let smoothDropped = 0;
  for (const e of events) {
    if (e.name !== "PipelineReporter" || e.ph !== "b" || !inside(e)) continue;
    const report = e.args?.frame_reporter;
    if (report === undefined) continue;
    const state = String(report.state).replace("STATE_", "").toLowerCase();
    states[state] = (states[state] ?? 0) + 1;
    if (report.affects_smoothness === true) {
      smooth += 1;
      if (state === "dropped") smoothDropped += 1;
    }
  }

  // When a frame was shown.
  const shown = events
    .filter((e) => e.name === "Display::FrameDisplayed" && inside(e))
    .map((e) => e.ts)
    .sort((a, b) => a - b);
  const gaps = shown.slice(1).map((t, i) => ms(t - shown[i]));
  const long = [];
  gaps.forEach((gap, i) => {
    if (gap > ms(interval) * 1.5) long.push({ at: Math.round(ms(shown[i] - begin)), gap: round(gap, 1) });
  });
  const span = shown.length > 1 ? ms(shown[shown.length - 1] - shown[0]) : 0;
  const possible = span > 0 ? Math.round(span / ms(interval)) + 1 : 0;

  // When a picture from the main thread became the one the compositor draws.
  const fresh = events
    .filter((e) => e.name === "ActivateLayerTree" && inside(e))
    .map((e) => e.ts)
    .sort((a, b) => a - b);
  const freshGaps = fresh.slice(1).map((t, i) => ms(t - fresh[i]));
  const late = [];
  freshGaps.forEach((gap, i) => {
    if (gap > ms(interval) * 1.5) late.push({ at: Math.round(ms(fresh[i] - begin)), gap: round(gap, 1) });
  });
  const freshSpan = fresh.length > 1 ? ms(fresh[fresh.length - 1] - fresh[0]) : 0;
  const missed = late.reduce((sum, one) => sum + Math.round(one.gap / ms(interval)) - 1, 0);

  // The main thread of the page.
  const main = events.filter((e) => e.ph === "X" && on(e, "CrRendererMain") && inside(e));
  const KINDS = {
    script: ["EventDispatch", "FunctionCall", "FireAnimationFrame", "TimerFire", "EvaluateScript", "RunMicrotasks"],
    style: ["UpdateLayoutTree"],
    layout: ["Layout"],
    prePaint: ["PrePaint"],
    paint: ["Paint"],
    layerize: ["Layerize"],
    commit: ["Commit"],
  };
  // Script events nest (an event calls a function): only the outermost of them counts.
  const scripts = main.filter((e) => KINDS.script.includes(e.name)).sort((a, b) => a.ts - b.ts);
  const outer = [];
  let until = -1;
  for (const e of scripts) {
    if (e.ts >= until) {
      outer.push(e);
      until = e.ts + e.dur;
    }
  }
  // Style and layout that script forced run inside a script event and are taken out of it.
  const within = (e, list) => list.some((o) => e.ts >= o.ts && e.ts + e.dur <= o.ts + o.dur);
  const kindOf = {};
  for (const [kind, names] of Object.entries(KINDS)) {
    kindOf[kind] = kind === "script" ? outer : main.filter((e) => names.includes(e.name));
  }
  const forced = [...kindOf.style, ...kindOf.layout].filter((e) => within(e, outer));
  const forcedMs = forced.reduce((sum, e) => sum + ms(e.dur), 0);

  const frames = events
    .filter((e) => e.name === "BeginMainThreadFrame" && on(e, "CrRendererMain") && inside(e))
    .map((e) => e.ts)
    .sort((a, b) => a - b);
  // Work is booked to the frame that began last before it; script before the first frame
  // (an event that asks for the frame) is booked to the frame that follows.
  const perFrame = frames.map(() => ({ script: 0, style: 0, layout: 0, prePaint: 0, paint: 0, layerize: 0, commit: 0 }));
  const frameOf = (ts, kind) => {
    let i = frames.findIndex((t) => t > ts);
    if (i === -1) i = frames.length;
    if (kind === "script") return Math.min(frames.length - 1, i);
    return Math.max(0, i - 1);
  };
  if (frames.length > 0) {
    for (const [kind, list] of Object.entries(kindOf)) {
      for (const e of list) perFrame[frameOf(e.ts, kind)][kind] += ms(e.dur);
    }
    for (const e of forced) perFrame[frameOf(e.ts, "script")].script -= ms(e.dur);
  }
  const totals = perFrame.map((f) => Object.values(f).reduce((a, b) => a + b, 0));
  const worst = totals.length === 0 ? null : totals.indexOf(Math.max(...totals));

  const tasks = main.filter((e) => e.name === "RunTask");
  const layouts = kindOf.layout.map((e) => e.args?.beginData?.dirtyObjects ?? 0);
  const styles = kindOf.style.map((e) => e.args?.elementCount ?? 0);
  const paints = kindOf.paint.map((e) => {
    const c = e.args?.data?.clip;
    return Array.isArray(c) ? Math.abs((c[2] - c[0]) * (c[5] - c[1])) : 0;
  });

  // Raster on the page's workers, drawing and presenting in the graphics process.
  const raster = events.filter((e) => e.ph === "X" && e.name === "RasterTask" && inside(e));
  const draws = events.filter((e) => e.ph === "X" && e.name === "Display::DrawAndSwap" && inside(e));
  const presents = events.filter((e) => e.ph === "X" && e.name === "DXGISwapChainImageBacking::Present" && inside(e));
  const dirty = {};
  for (const e of presents) dirty[e.args?.dirty_rect ?? "?"] = (dirty[e.args?.dirty_rect ?? "?"] ?? 0) + 1;
  const gpuMain = events.filter((e) => e.ph === "X" && e.name === "GPUTask" && inside(e));

  return {
    seconds: round(ms(end - begin) / 1000),
    intervalMs: round(ms(interval), 3),
    compositorFrames: { ...states, countedForSmoothness: smooth, ofThoseDropped: smoothDropped },
    shown: {
      frames: shown.length,
      possible,
      gapMs: spread(gaps),
      longGaps: long.length,
      longGapsAt: long.slice(0, 12),
    },
    newPictures: {
      frames: fresh.length,
      possible: freshSpan > 0 ? Math.round(freshSpan / ms(interval)) + 1 : 0,
      missed,
      gapMs: spread(freshGaps),
      lateAt: late.slice(0, 12),
    },
    mainThread: {
      framesBegun: frames.length,
      perFrameMs: {
        script: spread(perFrame.map((f) => f.script)),
        style: spread(perFrame.map((f) => f.style)),
        layout: spread(perFrame.map((f) => f.layout)),
        prePaint: spread(perFrame.map((f) => f.prePaint)),
        paint: spread(perFrame.map((f) => f.paint)),
        layerize: spread(perFrame.map((f) => f.layerize)),
        commit: spread(perFrame.map((f) => f.commit)),
        all: spread(totals),
      },
      worstFrame:
        worst === null
          ? null
          : { at: Math.round(ms(frames[worst] - begin)), ...Object.fromEntries(Object.entries(perFrame[worst]).map(([k, v]) => [k, round(v)])) },
      forcedStyleAndLayout: { times: forced.length, ms: round(forcedMs) },
      styleRecalcs: { times: styles.length, elements: spread(styles) },
      layouts: { times: layouts.length, dirtyObjects: spread(layouts) },
      paints: { times: paints.length, areaPx: spread(paints) },
      longestTaskMs: tasks.length === 0 ? 0 : round(Math.max(...tasks.map((e) => ms(e.dur)))),
      tasksOver8ms: tasks.filter((e) => e.dur > 8000).length,
    },
    raster: { tasks: raster.length, ms: spread(raster.map((e) => ms(e.dur))) },
    graphicsProcess: {
      drawAndSwapMs: spread(draws.map((e) => ms(e.dur))),
      presentMs: spread(presents.map((e) => ms(e.dur))),
      presentedRect: dirty,
      gpuTaskMs: spread(gpuMain.map((e) => ms(e.dur))),
    },
  };
}

const result = {};
for (const name of files) result[name] = count(name);
console.log(JSON.stringify(result, null, 1));

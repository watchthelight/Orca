# <wtl> project: orca | file: scripts/motion/pace-native.py | author: watchthelight </wtl>
"""Frame pacing of the native program, in the lines scripts/motion/pace.mjs prints.

Reads what scripts/vm/vm-pace-native.ps1 copied back: for each run a frame record
(<case>-<run>.frames, written by the program when ORCA_DEV_FRAME_LOG is set) and the marks
scripts/probes/pace-drive.ps1 wrote (<case>-<run>.marks.json: where the case began and ended on
the performance counter). Prints one JSON line per run with the keys pace.mjs has (label, scene,
dpr, frames, medianMs, p95Ms, worstMs, dropped, long) and a few more.

Usage: python scripts/motion/pace-native.py <folder> [--label <text>]

How this counts, against pace.mjs:

- pace.mjs asks the page for a callback on every refresh and takes the spacing of those
  callbacks inside the case's window. The native program draws only when something changed or
  moves, so there are no frames while nothing happens. A pause with nothing to draw is not a
  dropped frame, so a spacing counts only when the earlier frame asked for another one at once
  (its `more` flag: a transition or a scroll was on its way). That is the spacing of frames
  while something animates, which is what pace.mjs's spacing is made of. A frame drawn because
  of an event (a pointer move) and not followed by another is the end of a spacing that is not
  counted. The line `all` repeats the numbers with every spacing counted, pauses included.
- A frame's moment is when it went to the screen: the counter's reading at its vertical blank,
  from IDXGISwapChain::GetFrameStatistics (SyncQPCTime), matched to the frame by its present
  count. pace.mjs's moment is when the page's callback ran, a little before the page's frame is
  composed. Frames the swap chain replaced before they were shown have no moment and are
  counted in `replaced`. Without statistics the moment is when Present returned (`base`).
- median, p95 and worst are taken as pace.mjs takes them: the sorted spacings at index
  floor(p * (n - 1)), rounded to a tenth of a millisecond. A frame is dropped when its spacing
  is more than one and a half medians. Spacings over 25 ms are listed in `long` as
  +<ms from the start of the case>:<spacing>.
- `frames` counts the frames shown inside the window (pace.mjs: callbacks inside it).
  `presented` counts the frames handed to Present inside it. `cpuMedianMs`, `cpuP95Ms` and
  `cpuMaxMs` are the time from the start of a frame's work to the picture being submitted.
"""

import glob
import json
import math
import os
import re
import sys


def read_log(path):
    hz = None
    frames = []
    stats = []
    with open(path, encoding="ascii", errors="replace") as handle:
        for line in handle:
            line = line.strip()
            if line.startswith("# orca frame log"):
                hz = int(re.search(r"qpc_hz=(\d+)", line).group(1))
                continue
            kind, _, rest = line.partition(" ")
            fields = dict(item.split("=", 1) for item in rest.split() if "=" in item)
            if kind == "frame":
                frames.append({k: int(v) for k, v in fields.items()})
            elif kind == "stats":
                stats.append({k: int(v) for k, v in fields.items()})
    return hz, frames, stats


def quantile(sorted_gaps, p):
    return round(sorted_gaps[int(math.floor(p * (len(sorted_gaps) - 1)))] * 10) / 10


def spacing(times, flags, start):
    """The spacings between neighbours: (gap ms, ms from start of the earlier one)."""
    out = []
    for i in range(1, len(times)):
        if flags[i - 1]:
            out.append((times[i] - times[i - 1], round(times[i - 1] - start)))
    return out


def summarize(gaps):
    ordered = sorted(g for g, _ in gaps)
    if not ordered:
        return {"medianMs": None, "p95Ms": None, "worstMs": None, "dropped": 0, "intervals": 0}
    median = quantile(ordered, 0.5)
    return {
        "medianMs": median,
        "p95Ms": quantile(ordered, 0.95),
        "worstMs": round(ordered[-1] * 10) / 10,
        "dropped": sum(1 for g in ordered if g > median * 1.5),
        "intervals": len(ordered),
    }


def run_line(folder, case, run, label):
    hz, frames, stats = read_log(os.path.join(folder, f"{case}-{run}.frames"))
    with open(os.path.join(folder, f"{case}-{run}.marks.json"), encoding="utf-8-sig") as handle:
        marks = json.load(handle)
    if hz != marks["hz"]:
        raise SystemExit(f"{case}-{run}: the program's clock ({hz}) is not the driver's ({marks['hz']})")
    start, end = marks["start"], marks["end"]
    ms = 1000.0 / hz

    shown = {}
    for source in frames + stats:
        if source.get("shown", 0) > 0 and source.get("sync", 0) > 0:
            shown[source["shown"]] = source["sync"]
    base = "SyncQPCTime" if shown else "Present returned"

    rows = []
    replaced = 0
    for f in frames:
        t = shown.get(f["id"]) if shown else f["ret"]
        if t is None:
            replaced += 1 if start <= f["ret"] <= end else 0
            continue
        rows.append((t, f))
    rows.sort(key=lambda row: row[0])
    inside = [(t, f) for t, f in rows if start <= t <= end]
    times = [(t - start) * ms for t, _ in inside]
    more = [f["more"] == 1 for _, f in inside]

    animating = spacing(times, more, 0)
    everything = spacing(times, [True] * len(times), 0)
    main = summarize(animating)
    longs = [f"+{at}ms:{round(g)}" for g, at in animating if g > 25]
    work = sorted((f["end"] - f["start"]) * ms for f in frames if start <= f["start"] <= end)
    handed = sum(1 for f in frames if start <= f["ret"] <= end)
    every = summarize(everything)
    line = {
        "label": label,
        "scene": case,
        "run": run,
        "dpr": marks.get("scale"),
        "frames": len(inside),
        "medianMs": main["medianMs"],
        "p95Ms": main["p95Ms"],
        "worstMs": main["worstMs"],
        "dropped": main["dropped"],
        "long": longs,
        "intervals": main["intervals"],
        "presented": handed,
        "replaced": replaced,
        "cpuMedianMs": round(work[len(work) // 2] * 100) / 100 if work else None,
        "cpuP95Ms": round(work[int(0.95 * (len(work) - 1))] * 100) / 100 if work else None,
        "cpuMaxMs": round(work[-1] * 100) / 100 if work else None,
        "all": {k: every[k] for k in ("medianMs", "p95Ms", "worstMs", "dropped", "intervals")},
        "windowMs": round((end - start) * ms),
        "base": base,
    }
    if "top_before" in marks:
        line["windowMovedPx"] = marks["top_after"] - marks["top_before"]
    return line


def main(argv):
    label = "native"
    args = list(argv)
    if "--label" in args:
        at = args.index("--label")
        label = args[at + 1]
        del args[at : at + 2]
    if len(args) != 1:
        raise SystemExit("usage: pace-native.py <folder> [--label <text>]")
    folder = args[0]
    found = []
    for path in glob.glob(os.path.join(folder, "*-*.marks.json")):
        match = re.match(r"(.+)-(\d+)\.marks\.json$", os.path.basename(path))
        if match:
            found.append((match.group(1), int(match.group(2))))
    order = {"drag": 0, "row-drag": 1, "next-track": 2, "screen": 3, "idle": 4}
    for case, run in sorted(found, key=lambda item: (order.get(item[0], 9), item[1])):
        print(json.dumps(run_line(folder, case, run, label)))


if __name__ == "__main__":
    main(sys.argv[1:])

# <wtl> project: orca | file: scripts/motion/pace-presentmon.py | author: watchthelight </wtl>
"""Frame pacing on the display, from a PresentMon record, for any program that draws Orca.

pace.mjs (2.5.6, WebView2) times the page's animation frames and pace-native.py (2.6) times
the native window's Presents. Neither sees what the display did. PresentMon does, for both,
so this is the like-for-like measure: for each scene it takes the frames the program handed to
the display while the scene ran, and the spacing of the moments they reached the screen.

    python scripts/motion/pace-presentmon.py <frames.csv> --app <exe name> --marks <folder> [--label L]

<folder> is a pacing run's output. For the native harness it holds <case>-<run>.marks.json with
the scene's start and end on the performance counter. For pace.mjs it holds run-<n>/log.txt
whose JSON lines carry hrStartNs and hrEndNs (process.hrtime, the same counter in nanoseconds).

A gap between two frames reaching the screen counts as dropped when it is longer than one and a
half refreshes and shorter than 100 ms. Longer gaps are a scene standing still (nothing to
draw), which both programs do between steps, and are counted apart as `still`.

In a machine that shares its graphics card through GPU-P (the test machine orca-test) Windows
gives PresentMon no display events, and the record then holds only the moments each program
presented. The spacing is taken from those instead (`basis: presented`), the same way for both
programs. Where the folder also holds the native window's frame record (<case>-<run>.frames),
a gap after a frame that asked for no further frame (more=0) is the window standing still and
is counted as `still` too, as pace-native.py counts it.
"""
import argparse, bisect, csv, glob, json, os, re, statistics

STILL_MS = 100.0


def load_frames(path, app):
    with open(path, newline="", encoding="utf-8-sig", errors="replace") as f:
        reader = csv.DictReader(f)
        cols = reader.fieldnames or []
        start_col = next((c for c in cols if c.lower() in ("cpustartqpc", "cpustarttime", "timeinseconds")), None)
        if start_col is None:
            raise SystemExit(f"no start time column in {cols}")
        rows = []
        for row in reader:
            if row.get("Application", "").lower() != app.lower():
                continue
            rows.append(row)
    return rows, start_col, cols


def num(value):
    try:
        v = float(value)
    except (TypeError, ValueError):
        return None
    return v


def windows_from(folder):
    out = []
    for path in sorted(glob.glob(os.path.join(folder, "*.marks.json"))):
        m = re.match(r"(.+)-(\d+)\.marks\.json$", os.path.basename(path))
        marks = json.load(open(path, encoding="utf-8-sig"))
        out.append((m.group(1), int(m.group(2)), marks["start"], marks["end"], marks.get("hz", 10_000_000)))
    for path in sorted(glob.glob(os.path.join(folder, "run-*", "log.txt"))):
        run = int(re.search(r"run-(\d+)", path).group(1))
        for line in open(path, encoding="utf-8", errors="replace"):
            if line.startswith("{") and "hrStartNs" in line:
                j = json.loads(line)
                hz = 10_000_000
                out.append((j["scene"], run, int(j["hrStartNs"]) * hz // 1_000_000_000,
                            int(j["hrEndNs"]) * hz // 1_000_000_000, hz))
    return out


def settled_frames(path, hz):
    """For a native frame record: a test of whether the frame presented at a time (ms) asked
    for no further frame. None when there is no record (2.5.6)."""
    if not os.path.exists(path):
        return None
    ends, more = [], []
    for line in open(path, encoding="utf-8", errors="replace"):
        if line.startswith("frame "):
            d = dict(re.findall(r"(\w+)=(\S+)", line))
            ends.append(int(d["ret"]) / hz * 1000)
            more.append(d.get("more") == "1")
    order = sorted(range(len(ends)), key=ends.__getitem__)
    ends = [ends[i] for i in order]
    more = [more[i] for i in order]

    def settled(t):
        i = bisect.bisect_left(ends, t)
        near = [j for j in (i - 1, i) if 0 <= j < len(ends)]
        if not near:
            return False
        j = min(near, key=lambda k: abs(ends[k] - t))
        return abs(ends[j] - t) < 2.0 and not more[j]

    return settled


def q(sorted_values, p):
    if not sorted_values:
        return None
    return sorted_values[min(len(sorted_values) - 1, int(p * (len(sorted_values) - 1) + 0.5))]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("csv")
    ap.add_argument("--app", required=True)
    ap.add_argument("--marks", required=True)
    ap.add_argument("--label", default="run")
    ap.add_argument("--refresh", type=float, default=1000 / 60)
    a = ap.parse_args()
    rows, start_col, cols = load_frames(a.csv, a.app)
    qpc = start_col.lower() == "cpustartqpc"
    for scene, run, start, end, hz in windows_from(a.marks):
        inside = []
        for r in rows:
            t = num(r[start_col])
            if t is None:
                continue
            t_qpc = t if qpc else t * hz
            if start <= t_qpc <= end:
                inside.append((t_qpc, r))
        shown, not_shown, gpu = [], 0, []
        if "MsUntilDisplayed" not in cols:
            # No display tracking (a GPU-P machine): the moments the program presented, on the
            # swap chain that presented most in the scene (Chromium can have more than one).
            counts = {}
            for _, r in inside:
                counts[r["SwapChainAddress"]] = counts.get(r["SwapChainAddress"], 0) + 1
            main_chain = max(counts, key=counts.get) if counts else None
            inside = [(t, r) for t, r in inside if r["SwapChainAddress"] == main_chain]
            for _, r in inside:
                t = num(r.get("TimeInQPC"))
                if t is not None:
                    shown.append(t / hz * 1000)
            inside_for_gpu = []
        else:
            inside_for_gpu = inside
        for t_qpc, r in inside_for_gpu:
            until = num(r.get("MsUntilDisplayed"))
            g = num(r.get("MsGPUTime")) or num(r.get("MsGPUBusy"))
            if g is not None:
                gpu.append(g)
            # PresentMon writes NA for a frame that never reached the screen.
            if until is None:
                not_shown += 1
                continue
            shown.append(t_qpc / hz * 1000 + until)
        shown.sort()
        gaps = [b - a_ for a_, b in zip(shown, shown[1:])]
        # The native window's own record says which frames asked for another (more=1). A gap
        # after a frame that asked for none is the window standing still, not a frame missed.
        settled = settled_frames(os.path.join(a.marks, f"{scene}-{run}.frames"), hz)
        if settled is not None:
            gaps = [g for t, g in zip(shown, gaps) if not settled(t)] + [
                STILL_MS for t in shown[:-1] if settled(t)]
        moving = sorted(g for g in gaps if g < STILL_MS)
        dropped = [g for g in moving if g > a.refresh * 1.5]
        gpu.sort()
        print(json.dumps({
            "label": a.label, "scene": scene, "run": run,
            "basis": "displayed" if inside_for_gpu else "presented",
            "presents": len(inside), "shown": len(shown), "notShown": not_shown,
            "medianMs": round(statistics.median(moving), 1) if moving else None,
            "p95Ms": round(q(moving, 0.95), 1) if moving else None,
            "worstMs": round(moving[-1], 1) if moving else None,
            "dropped": len(dropped), "still": len(gaps) - len(moving),
            "gpuMedianMs": round(statistics.median(gpu), 2) if gpu else None,
            "gpuMaxMs": round(gpu[-1], 2) if gpu else None,
        }))


if __name__ == "__main__":
    main()

# <wtl> project: orca | file: scripts/motion/dial-collections.py | author: watchthelight </wtl>
"""What the page had to work out again, and what the browser stopped to clear away, while the
sun dial did one thing (docs/design/sun-dial-frames.md, "What is cleared away").

    python scripts/motion/dial-collections.py <folder> [case ...]

The folder is one that scripts/motion/dial-profile.mjs wrote its traces to. For each case,
between the marks `dial-begin` and `dial-end`: how often the page worked out styles, how often
for more than 100 elements at once (the whole page), how many elements in all, the time it
took, and every full garbage collection with the moment it fell at, how long it held the
page's thread, its kind and the size of the heap before it. Without a case: drag, dusk, throw.
"""
import json
import sys
from pathlib import Path


def read(path):
    events = json.loads(path.read_text(encoding="utf-8"))["traceEvents"]
    marks = {
        e["name"]: e["ts"]
        for e in events
        if "blink.user_timing" in e.get("cat", "") and e.get("name") in ("dial-begin", "dial-end")
    }
    begin, end = marks["dial-begin"], marks["dial-end"]
    inside = [e for e in events if e.get("ph") == "X" and begin <= e["ts"] <= end]
    styles = [e for e in inside if e.get("name") == "UpdateLayoutTree"]
    counts = [e["args"].get("elementCount", 0) for e in styles]
    collections = [
        {
            "atMs": round((e["ts"] - begin) / 1000),
            "ms": round(e["dur"] / 1000, 1),
            "kind": e["args"].get("type", ""),
            "heapBeforeMb": round(e["args"].get("usedHeapSizeBefore", 0) / 1048576, 1),
        }
        for e in inside
        if e.get("name") == "MajorGC"
    ]
    return {
        "styleRuns": len(styles),
        "wholePage": sum(1 for n in counts if n > 100),
        "elements": sum(counts),
        "styleMs": round(sum(e["dur"] for e in styles) / 1000),
        "fullCollections": collections,
    }


def main():
    if len(sys.argv) < 2:
        print("usage: python scripts/motion/dial-collections.py <folder> [case ...]")
        return 2
    folder = Path(sys.argv[1])
    cases = sys.argv[2:] or ["drag", "dusk", "throw"]
    found = {}
    for case in cases:
        path = folder / f"{case}.trace.json"
        if path.is_file():
            found[case] = read(path)
    print(json.dumps(found, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())

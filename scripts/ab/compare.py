# <wtl> project: orca | file: scripts/ab/compare.py | author: watchthelight </wtl>
"""Lays the Rust interface's pictures over 2.5.6's, state by state.

    python scripts/ab/compare.py --ref <folder of 2.5.6 pictures> --out <folder> [--scale 1]
        [--states home,join] [--still target/debug/examples/still.exe]

The 2.5.6 pictures come from scripts/ab/reference.mjs (or scripts/vm/vm-reference.ps1, which
runs it in the test machine): `<state>@<scale>.png`, the state's `&` written as `_`. For each
state the Rust side is drawn off screen by the still example (crates/interface/examples/still.rs)
at the same scale, and the two are compared pixel by pixel. A pixel counts as different when
one of its channels differs by more than 3 of 255. Differing pixels are grouped into places
(pixels within 4 of each other), largest first.

Writes <out>/<state>@<scale>.png (the Rust picture), <out>/<state>@<scale>-diff.png (the
difference, four times as strong) and <out>/compare.json, and prints one line a state.
Needs Pillow, numpy and scipy.
"""

import argparse
import json
import os
import subprocess
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

THRESHOLD = 3


def places(a, b):
    d = np.abs(a.astype(int) - b.astype(int)).max(2)
    m = d > THRESHOLD
    out = []
    if m.any():
        lab, _ = ndimage.label(ndimage.binary_dilation(m, iterations=4))
        for sl in ndimage.find_objects(lab):
            count = int(m[sl].sum())
            if count:
                out.append({
                    "pixels": count,
                    "worst": int(d[sl].max()),
                    "x": int(sl[1].start), "y": int(sl[0].start),
                    "w": int(sl[1].stop - sl[1].start), "h": int(sl[0].stop - sl[0].start),
                })
    out.sort(key=lambda p: -p["pixels"])
    return int(m.sum()), int(d.max()) if d.size else 0, out, d


# Views the reference takes under a fixed clock of its own (scripts/ab/extra/screens.mjs `clock`):
# the still draws the same instant and place.
STILL_ARGS = {
    "intro-sky-on": ["--live", "1797422400", "--place", "52.5,13.4", "--utc-offset", "60"],
    # Settings, Follow the sun on with no place: the static Sunrise (lib/sky.ts SUNRISE_ELEVATION).
    "settings-sky-on": ["--sky", "7"],
    # The dial turned to midnight: the night sky, as reference.mjs --night 0 draws it.
    "dial-moved": ["--night", "0"],
    # The place typed in the entry, at the entry's clock.
    "settings-sky-placed": ["--live", "1797422400", "--place", "40.7128,-74.006", "--utc-offset", "-300"],
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--ref", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--scale", default="1")
    parser.add_argument("--states", default="")
    parser.add_argument("--still", default=os.path.join("target", "debug", "examples", "still.exe"))
    parser.add_argument("--sky", default="30")
    # A night picture of reference.mjs --night: the same minutes, drawn with the night sky.
    parser.add_argument("--night", default="")
    args = parser.parse_args()
    os.makedirs(args.out, exist_ok=True)
    tag = args.scale.rstrip("0").rstrip(".") if "." in args.scale else args.scale
    if args.states:
        states = args.states.split(",")
    else:
        states = sorted(f[: -len(f"@{tag}.png")] for f in os.listdir(args.ref) if f.endswith(f"@{tag}.png"))
    results = []
    for state in states:
        ref_path = os.path.join(args.ref, f"{state}@{tag}.png")
        if not os.path.exists(ref_path):
            print(f"{state:22} no 2.5.6 picture")
            continue
        rust_path = os.path.join(args.out, f"{state}@{tag}.png")
        ref = Image.open(ref_path).convert("RGB")
        size = f"{round(ref.width / float(args.scale))}x{round(ref.height / float(args.scale))}"
        run = subprocess.run(
            [args.still, state.replace("_", "&"), rust_path, "--scale", args.scale, *(["--night", args.night] if args.night else STILL_ARGS.get(state) or ["--sky", args.sky]), "--size", size],
            capture_output=True, text=True,
        )
        if run.returncode != 0 or not os.path.exists(rust_path):
            print(f"{state:22} not drawn: {run.stderr.strip().splitlines()[-1] if run.stderr.strip() else run.returncode}")
            results.append({"state": state, "drawn": False})
            continue
        rust = Image.open(rust_path).convert("RGB")
        if rust.size != ref.size:
            print(f"{state:22} size {rust.size} against {ref.size}")
            results.append({"state": state, "drawn": True, "size": False})
            continue
        total, worst, found, d = places(np.asarray(ref), np.asarray(rust))
        Image.fromarray(np.clip(d * 4, 0, 255).astype("uint8")).save(os.path.join(args.out, f"{state}@{tag}-diff.png"))
        share = total / (ref.width * ref.height)
        print(f"{state:22} {total:7} px ({share:.4%})  worst {worst:3}  places {len(found)}")
        results.append({"state": state, "drawn": True, "pixels": total, "share": share, "worst": worst, "places": found[:20]})
    with open(os.path.join(args.out, "compare.json"), "w", encoding="utf-8") as f:
        json.dump({"ref": args.ref, "scale": args.scale, "threshold": THRESHOLD, "states": results}, f, indent=1)
    return 0


if __name__ == "__main__":
    sys.exit(main())

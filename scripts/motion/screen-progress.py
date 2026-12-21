# <wtl> project: orca | file: scripts/motion/screen-progress.py | author: watchthelight </wtl>
"""Compare Home to Settings in pace-drive screen archives or off-screen stills.

Pass screen-*.zip files or a path to the still executable. Requires Pillow
and numpy. Progress is the projection of RGB change onto the final change
in the Settings rail. It includes both layers, not just the incoming alpha.
"""
import io
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

import numpy as np
from PIL import Image


def rail(file, scale):
    with Image.open(file) as image:
        region = image.crop((0, round(54 * scale), round(365 * scale), round(340 * scale)))
        return np.asarray(region.convert("RGB"), dtype=np.float32)


def report(label, times, frames):
    start = frames[0]
    delta = frames[-1] - start
    mask = np.max(abs(delta), axis=2) > 60
    if not mask.any():
        raise ValueError(f"{label} has no visible change")
    change = delta[mask]
    total = np.sum(change ** 2)
    progress = [np.sum((frame[mask] - start[mask]) * change) / total for frame in frames]
    print(label, *[next(t for t, p in zip(times, progress) if p >= mark)
                   for mark in (0.02, 0.5, 0.9, 0.99)])


def captured(path):
    with zipfile.ZipFile(path) as archive:
        names = sorted(archive.namelist(), key=lambda n: int(n.split("-")[0]))
        times = [int(Path(n).stem.split("-")[1]) for n in names]
        report(path.name, times, [rail(io.BytesIO(archive.read(n)), 1) for n in names])


def stills(exe):
    times = [0, 25, 50, 65, 80, 100, 125, 150, 175, 200, 225, 250, 300]
    with tempfile.TemporaryDirectory() as folder:
        picture = Path(folder) / "frame.png"
        for scale in (1, 1.25, 1.5, 2):
            for sky in (30, -30):
                frames = []
                for ms in times:
                    subprocess.run([exe, "settings", picture, "--cpu", "--scale", str(scale),
                                    "--sky", str(sky), "--enter", "screen", "--from", "home",
                                    "--at", str(ms)], check=True, stdout=subprocess.DEVNULL)
                    frames.append(rail(picture, scale))
                report(f"scale={scale} sky={sky}", times, frames)


if __name__ == "__main__":
    print("first sample at 2%, 50%, 90%, 99% (ms)")
    for arg in sys.argv[1:]:
        path = Path(arg)
        if path.suffix.lower() == ".zip":
            captured(path)
        else:
            stills(path)

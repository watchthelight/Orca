# <wtl> project: orca | file: scripts/probes/glass-frames.py | author: watchthelight </wtl>
"""Record Settings, a nested page, the player menu and a sky change on Windows.

python scripts/probes/glass-frames.py OUT PATH_TO_2_5_6_DIST_LAB
python scripts/probes/glass-frames.py OUT --timing-only
Add --pod to the first form for a guest menu over the playing fixture.
Build it with cargo build --locked -p orca-interface --example still.
Native guest frames sample the animation curve off-screen at fixed times.
Build the reference with node build-lab.mjs in apps/desktop of tag v2.5.6.
Requires Pillow, NumPy, Playwright and Edge. Only the isolated test window gets
mouse messages. Reference pages are served from disk by Playwright.
Times mark completed captures, not scanout. Inspect the PNGs too.
"""
import argparse
import ctypes as c
import io
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import time
import traceback
from urllib.parse import urlsplit
from zipfile import ZipFile

from PIL import Image

here = Path(__file__).resolve().parent
probe = runpy.run_path(str(here / "multiple-displays.py"))
# Just past midnight. At the bottom of the ring 2.5.6 can round the
# held time to 1440 and return to Sunrise while the dial closes.
NIGHT = (840, 250)


def record(root, name, capture, press, x, y):
    frames = [(0, capture())]
    start = time.perf_counter()
    press(x, y)
    while frames[-1][0] < 550:
        pic = capture()
        frames.append((round((time.perf_counter() - start) * 1000), pic))
        time.sleep(.006)
    with ZipFile(root / (name + ".zip"), "w") as archive:
        for index, (ms, pic) in enumerate(frames):
            data = io.BytesIO()
            pic.save(data, format="PNG")
            archive.writestr(f"{index}-{ms}.png", data.getvalue())
    frames[-1][1].save(root / (name + ".png"))


def native(root, timing_only):
    if (os.environ.get("ORCA_DEV_DATA_DIR") != str(root / "data")
            or os.environ.get("ORCA_DEV_PLAYER") != "sim" or os.environ.get("ORCA_DEV_ACCOUNTS") != "off"):
        raise RuntimeError("expected an isolated debug profile")
    exe = Path("target/debug/orca-native.exe").resolve()
    probe["startup"]["check_debug"](exe)
    user = c.windll.user32
    user.SetThreadDpiAwarenessContext(c.c_void_p(-4))
    with (root / "trace.txt").open("wb") as log:
        process = subprocess.Popen([exe], stdout=subprocess.DEVNULL, stderr=log)
        try:
            hwnd = probe["window"](process)

            def press(x, y):
                point = x | y << 16
                for msg, pos in [(512, point - 1), (512, point), (513, point), (514, point)]:
                    if not probe["owned"](hwnd, process) or not user.PostMessageW(
                            hwnd, msg, int(msg == 513), pos):
                        raise RuntimeError("lost the test window")

            def capture():
                if not probe["owned"](hwnd, process) or user.GetDpiForWindow(hwnd) != 96:
                    raise RuntimeError("expected the 96 DPI test window")
                return probe["print_window"](hwnd, (1100, 740))

            def gesture(name, x, y):
                if timing_only:
                    press(x, y)
                    time.sleep(.9)
                else:
                    record(root, name, capture, press, x, y)

            time.sleep(5)
            gesture("screen", 61, 712)
            press(105, 282)
            time.sleep(.6)
            gesture("terms", 437, 146)
            press(32, 80)
            time.sleep(.7)
            if not timing_only:
                capture().save(root / "returned.png")
            press(968, 20)
            time.sleep(1)
            gesture("sky", *NIGHT)
            time.sleep(.8)
            gesture("dismiss", 150, 600)
            gesture("menu", 700, 298)
            if probe["owned"](hwnd, process):
                user.PostMessageW(hwnd, 16, 0, 0)
            process.wait(timeout=8)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


def reference(root, lab, pod):
    from playwright.sync_api import sync_playwright

    def serve(route):
        url = urlsplit(route.request.url)
        path = (lab / (url.path.lstrip("/") or "index.html")).resolve()
        if url.hostname == "orca.test" and path.is_relative_to(lab) and path.is_file():
            route.fulfill(path=path)
        else:
            route.abort()

    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        print("Edge", browser.version)
        page = browser.new_page(viewport=dict(width=1100, height=740))
        page.route("**/*", serve)

        def capture():
            return Image.open(io.BytesIO(page.screenshot())).convert("RGB")

        page.goto("http://orca.test/?lab=settings&pane=privacy")
        page.wait_for_timeout(1100)
        record(root, "ref-terms", capture, page.mouse.click, 437, 146)
        # Follow the same path as the native window. A fixed elevation
        # gives the reference a dark gradient without the stars behind the menu.
        page.goto("http://orca.test/?lab=home")
        page.wait_for_timeout(1100)
        page.mouse.click(968, 20)
        page.wait_for_timeout(1000)
        record(root, "ref-sky", capture, page.mouse.click, *NIGHT)
        page.wait_for_timeout(800)
        page.wait_for_function("""() => {
            const held = parseFloat(localStorage.getItem('sky.held'));
            return held >= 0 && held < 30 && document.documentElement.dataset.sky === 'night';
        }""", timeout=5000)
        record(root, "ref-dismiss", capture, page.mouse.click, 150, 600)
        record(root, "ref-menu", capture, page.mouse.click, 700, 298)
        if pod:
            page.evaluate("localStorage.removeItem('sky.held')")
            page.goto("http://orca.test/?lab=playing")
            page.wait_for_timeout(1500)
            box = page.locator(".person--menu").first.bounding_box()
            record(root, "ref-guest", capture, page.mouse.click,
                   box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        browser.close()


def guest_frames(root):
    still = Path("target/debug/examples/still.exe").resolve()
    path = root / "guest.png"
    with ZipFile(root / "guest.zip", "w") as archive:
        for index, ms in enumerate(range(0, 251, 25)):
            subprocess.run([still, "guest-menu", path, "--enter", "menu", "--at", str(ms)],
                           check=True, stdout=subprocess.DEVNULL)
            archive.write(path, f"{index}-{ms}.png")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("lab", type=Path, nargs="?")
    parser.add_argument("--timing-only", action="store_true")
    parser.add_argument("--pod", action="store_true")
    parser.add_argument("--child", action="store_true")
    args = parser.parse_args()
    if args.pod and args.timing_only:
        parser.error("--pod requires the reference lab and captures")
    if not args.timing_only and not args.lab:
        parser.error("provide a lab directory or --timing-only")
    root = args.out.resolve()
    if args.child:
        try:
            native(root, args.timing_only)
        except Exception:
            (root / "failure.txt").write_text(traceback.format_exc(), encoding="utf-8")
            raise
        return
    root.mkdir(parents=True)
    startup = probe["startup"]
    startup["check_debug"](Path("target/debug/orca-native.exe"))
    env = startup["debug_env"](root, root.parent / "sky")
    env["ORCA_DEV_SIZE"] = "1100x740"
    env["ORCA_DEV_FRAME_LOG"] = str(root / "motion.frames")
    profile = root / "data/profile.json"
    data = json.loads(profile.read_text())
    data["sky.held"] = "397"
    profile.write_text(json.dumps(data), encoding="ascii")
    launch = runpy.run_path(str(here / "dial-desktop.py"))["launch"]
    if launch([sys.executable, str(Path(__file__).resolve()), *sys.argv[1:], "--child"], env):
        raise RuntimeError("check failure.txt in the output directory")
    if not args.timing_only:
        reference(root, args.lab.resolve(), args.pod)
        if args.pod:
            guest_frames(root)
    for path in sorted(root.glob("*.zip")):
        summarize(path)
        if path.stem.endswith("sky"):
            summarize(path, plate=True)
    timing(root)


def timing(root):
    trace = (root / "motion.frames").read_text(encoding="ascii")
    hz = int(re.search(r"qpc_hz=(\d+)", trace)[1])
    actions = ["Settings", "Privacy", "Terms", "Home", "dial", "night", "dismiss", "menu"]
    blocks = trace.split("what=MouseInput")[2::2]
    for label, block in zip(actions, blocks, strict=True):
        frames = [tuple(map(int, values)) for values in re.findall(
            r"frame id=\d+ start=(\d+) end=(\d+) ret=(\d+) .*?more=(\d+)", block)]
        peak = max(end - start for start, end, _, _ in frames)
        gap = max(b[2] - a[2] for a, b in zip(frames, frames[1:]) if a[3])
        print(f"{label}: peak draw {1000 * peak / hz:.2f} ms, peak gap {1000 * gap / hz:.2f} ms")


def summarize(path, plate=False):
    """Project each crop onto the final change, as screen-progress.py does for Settings."""
    import numpy as np

    region = {"guest": (209, 94, 459, 277), "dismiss": (710, 40, 985, 300),
              "sky": (40, 80, 140, 180), "terms": (230, 145, 790, 410),
              "screen": (20, 60, 200, 399), "menu": (390, 320, 710, 540)}[path.stem.removeprefix("ref-")]
    if plate:
        region = (713, 42, 740, 80)
    with ZipFile(path) as archive:
        frames = [(int(Path(n).stem.split("-")[1]),
                   np.asarray(Image.open(io.BytesIO(archive.read(n))).crop(region).convert("L"), float))
                  for n in archive.namelist()]
    start = frames[0][1]
    delta = frames[-1][1] - start
    total = np.sum(delta ** 2)
    if np.abs(delta).mean() < 1:
        raise ValueError(f"no change in {path.name}")
    if path.stem.endswith("guest"):
        # The cover changes colour at y=212. Avoid menu text and the plate border.
        def edge(pic):
            strip = pic[211 - region[1]:213 - region[1], 225 - region[0]:239 - region[0]]
            return abs(strip[1].mean() - strip[0].mean())

        print(path.name, "ms:artwork edge contrast", " ".join(
            f"{ms}:{edge(pic):.1f}" for ms, pic in frames))
    print(path.name, region, "ms:progress%:mean horizontal difference")
    for ms, pic in frames:
        print(f"{ms}:{100 * np.sum((pic - start) * delta) / total:.0f}:"
              f"{np.abs(np.diff(pic)).mean():.1f}", end=" ")
    print()


if __name__ == "__main__":
    main()

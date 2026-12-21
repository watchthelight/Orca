# <wtl> project: orca | file: scripts/probes/service-selection.py | author: watchthelight </wtl>
"""Check the Home service menu and restart with an isolated Windows profile.

    python scripts/probes/service-selection.py OUT

Use a fresh folder. Requires the native debug build, Pillow and a 96 DPI
primary display. Never open a player or create a Pod. Only the test window
on the separate desktop receives messages.
"""
import ctypes as c
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time
import traceback

here = Path(__file__).resolve().parent
probe = runpy.run_path(str(here / "multiple-displays.py"))
services = ["spotify", "tidal", "youtube_music", "qobuz", "apple_music", "soundcloud"]
exe = Path("target/debug/orca-native.exe").resolve()


def check(root, restart):
    if (os.environ.get("ORCA_DEV_DATA_DIR") != str(root / "data")
            or os.environ.get("ORCA_DEV_ACCOUNTS") != "off"):
        raise RuntimeError("expected isolated test profile")
    user = c.windll.user32
    process = subprocess.Popen([exe], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        hwnd = probe["window"](process)

        def click(x, y):
            point = x | y << 16
            for msg, pos in [(512, point - 1), (512, point), (513, point), (514, point)]:
                if not probe["owned"](hwnd, process) or not user.PostMessageW(
                        hwnd, msg, int(msg == 513), pos):
                    raise RuntimeError("lost the test window")
            time.sleep(.5)

        time.sleep(5)
        if user.GetDpiForWindow(hwnd) != 96:
            raise RuntimeError("expected 96 DPI")
        current = 1 if restart else 0
        for target in ([None] if restart else [1, 2, 3, 4, 5, 0, 1]):
            click(430, 298)
            picture = probe["print_window"](hwnd, (1100, 740))
            name = "restart" if restart else services[current]
            picture.save(root / (name + ".png"))
            # The only mark at the right edge is the selected row's check.
            marked = []
            for i in range(len(services)):
                y = 359 + 48 * i
                lo, hi = picture.crop((686, y - 9, 706, y + 9)).convert("L").getextrema()
                if hi - lo > 60:
                    marked.append(i)
            if marked != [current]:
                raise RuntimeError(f"{name}: unexpected menu checks {marked}")
            if target is None:
                break
            click(510, 359 + 48 * target)
            current = target
            data = json.loads((root / "data/profile.json").read_text(encoding="utf-8"))
            if data.get("orca.player") != services[current]:
                raise RuntimeError("service choice not saved")
        if probe["owned"](hwnd, process):
            user.PostMessageW(hwnd, 16, 0, 0)
        process.wait(timeout=8)
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()


if __name__ == "__main__":
    root = Path(sys.argv[1]).resolve()
    if sys.argv[2:] == ["--child"]:
        try:
            c.windll.user32.SetThreadDpiAwarenessContext(c.c_void_p(-4))
            check(root, False)
            check(root, True)
        except Exception:
            (root / "failure.txt").write_text(traceback.format_exc(), encoding="utf-8")
            raise
    else:
        root.mkdir(parents=True)
        probe["startup"]["check_debug"](exe)
        env = probe["startup"]["debug_env"](root, root.parent / "sky")
        env.pop("ORCA_DEV_PLAYER")
        env["ORCA_DEV_SIZE"] = "1100x740"
        launch = runpy.run_path(str(here / "dial-desktop.py"))["launch"]
        if launch([sys.executable, str(Path(__file__).resolve()), str(root), "--child"], env):
            raise RuntimeError("check failure.txt in the output directory")
        print("All six menu checks matched. TIDAL was selected on restart.")

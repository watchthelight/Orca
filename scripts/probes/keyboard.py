# <wtl> project: orca | file: scripts/probes/keyboard.py | author: watchthelight </wtl>
"""Run keyboard and UI Automation checks on a separate desktop. Use a new output folder.

python scripts/probes/keyboard.py OUT [--host]

With --host also create and end an empty Pod with a simulated player.
This uses the network. Set ORCA_DEV_TEXT_PERCENT for a larger text check.
"""
import ctypes as c
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time

here = Path(__file__).resolve().parent
helpers = runpy.run_path(str(here / "multiple-displays.py"))
startup = helpers["startup"]
exe = Path("target/debug/orca-native.exe").resolve()


def child(root, scene):
    if (os.environ.get("ORCA_DEV_DATA_DIR") != str(root / "data")
            or os.environ.get("ORCA_DEV_PLAYER") != "sim" or os.environ.get("ORCA_DEV_ACCOUNTS") != "off"):
        raise RuntimeError("expected an isolated debug profile")
    with (root / "output.txt").open("wb") as output:
        process = subprocess.Popen([exe], stdout=subprocess.DEVNULL, stderr=output)
        try:
            hwnd = helpers["window"](process)
            time.sleep(3)
            subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-File",
                            str(here / "keyboard.ps1"), str(hwnd.value), str(process.pid), scene],
                           stdout=output, stderr=output, check=True, timeout=60)
            if helpers["owned"](hwnd, process):
                c.windll.user32.PostMessageW(hwnd, 16, 0, 0)
            if process.wait(timeout=8):
                raise RuntimeError("Orca did not close cleanly")
        finally:
            if process.poll() is None:
                process.kill()
            process.wait()


if __name__ == "__main__":
    startup["check_debug"](exe)
    root = Path(sys.argv[1]).resolve()
    if len(sys.argv) == 3 and sys.argv[2] in ("home", "playing", "host"):
        child(root, sys.argv[2])
    else:
        launch = runpy.run_path(str(here / "dial-desktop.py"))["launch"]
        scenes = ("host", "playing") if sys.argv[2:] == ["--host"] else ("home", "playing")
        for scene in scenes:
            out = root / scene
            out.mkdir(parents=True)
            env = startup["debug_env"](out, root / "sky")
            env["ORCA_DEV_SIZE"] = "1100x740"
            if "ORCA_DEV_TEXT_PERCENT" in os.environ:
                env["ORCA_DEV_TEXT_PERCENT"] = os.environ["ORCA_DEV_TEXT_PERCENT"]
            if scene == "playing":
                env["ORCA_DEV_LAB"] = scene
            if launch([sys.executable, str(Path(__file__).resolve()), str(out), scene], env):
                raise RuntimeError(f"see {out / 'output.txt'}")

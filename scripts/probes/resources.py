# <wtl> project: orca | file: scripts/probes/resources.py | author: watchthelight </wtl>
"""Measure one isolated Windows debug process. Requires psutil and Pillow.

    python scripts/probes/resources.py OUT [--seconds 15]

Use a fresh output folder. The playing scene is a static lab fixture. Network
counts are socket snapshots. No addresses are recorded. Restore uses the
Windows system command because the tray needs the active input desktop.
"""
import argparse
import csv
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time
import traceback

import psutil

here = Path(__file__).resolve().parent
probe = runpy.run_path(str(here / "multiple-displays.py"))
exe = Path("target/debug/orca-native.exe").resolve()
pdh = c.WinDLL("pdh")
user = c.windll.user32


class Value(c.Structure):
    _fields_ = [("status", w.DWORD), ("number", c.c_double)]


class Sample(c.Structure):
    _fields_ = [("name", w.LPWSTR), ("value", Value)]


class Gpu:
    """Busiest engine belonging to this process at each PDH sample."""
    def __init__(self, pid):
        self.prefix = f"pid_{pid}_"
        self.query, self.counter = w.HANDLE(), w.HANDLE()
        if pdh.PdhOpenQueryW(None, 0, c.byref(self.query)):
            raise RuntimeError("PDH query unavailable")
        path = r"\GPU Engine(*)\Utilization Percentage"
        if pdh.PdhAddEnglishCounterW(self.query, path, 0, c.byref(self.counter)):
            self.close()
            raise RuntimeError("GPU Engine counter unavailable")
        pdh.PdhCollectQueryData(self.query)

    def read(self):
        if pdh.PdhCollectQueryData(self.query):
            return None
        size, count = w.DWORD(), w.DWORD()
        args = (self.counter, 0x200, c.byref(size), c.byref(count))
        pdh.PdhGetFormattedCounterArrayW(*args, None)
        if not size.value:
            return None
        data = c.create_string_buffer(size.value)
        if pdh.PdhGetFormattedCounterArrayW(*args, data):
            return None
        items = (Sample * count.value).from_buffer(data)
        valid = [item.value.number for item in items
                 if item.name.startswith(self.prefix) and item.value.status in (0, 1)]
        return max(valid, default=None)

    def close(self):
        pdh.PdhCloseQuery(self.query)


def measure(process, output, seconds, scene):
    hwnd = probe["window"](process)
    proc = psutil.Process(process.pid)
    time.sleep(5)
    gpu = Gpu(process.pid)
    report = csv.writer(output)
    report.writerow(("phase", "seconds", "cpu_one_core_pct", "gpu_max_engine_pct",
                     "private_mib", "working_set_mib", "handles", "tcp", "udp"))

    def sample(phase):
        proc.cpu_percent()
        gpu.read()
        start = time.monotonic()
        for _ in range(seconds):
            time.sleep(1)
            if not probe["owned"](hwnd, process):
                raise RuntimeError("lost test window")
            memory = proc.memory_info()
            busy = gpu.read()
            report.writerow((phase, round(time.monotonic() - start, 3), proc.cpu_percent(),
                             None if busy is None else round(busy, 4),
                             round(memory.private / 2**20, 2), round(memory.rss / 2**20, 2),
                             proc.num_handles(), len(proc.net_connections("tcp")),
                             len(proc.net_connections("udp"))))
            output.flush()

    def post(handle, msg, key, pos):
        if not probe["owned"](handle, process):
            raise RuntimeError("lost test window")
        if not user.PostMessageW(handle, msg, key, pos):
            raise c.WinError()

    def wait_for(iconic):
        for _ in range(100):
            if not probe["owned"](hwnd, process):
                raise RuntimeError("lost test window")
            if bool(user.IsIconic(hwnd)) == iconic and (iconic or user.IsWindowVisible(hwnd)):
                time.sleep(.35)
                return
            time.sleep(.05)
        raise RuntimeError("minimize failed" if iconic else "restore failed")

    try:
        sample(scene)
        if scene == "home":
            for n in range(3):
                if not probe["owned"](hwnd, process):
                    raise RuntimeError("lost test window")
                scale = user.GetDpiForWindow(hwnd) / 96
                client = w.RECT()
                if not user.GetClientRect(hwnd, c.byref(client)):
                    raise c.WinError()
                pos = (client.right - round(92 * scale)) | (round(20 * scale) << 16)
                post(hwnd, 0x200, 0, pos - 1)
                post(hwnd, 0x200, 0, pos)
                post(hwnd, 0x201, 1, pos)
                post(hwnd, 0x202, 0, pos)
                wait_for(True)
                if n == 0:
                    sample("minimized")
                post(hwnd, 0x112, 0xF120, 0)  # WM_SYSCOMMAND, SC_RESTORE
                wait_for(False)
            sample("system_restored")
    finally:
        gpu.close()
        if probe["owned"](hwnd, process):
            user.PostMessageW(hwnd, 16, 0, 0)


def child(out, seconds, scene):
    if (os.environ.get("ORCA_DEV_DATA_DIR") != str(out / "data")
            or os.environ.get("ORCA_DEV_PLAYER") != "sim" or os.environ.get("ORCA_DEV_ACCOUNTS") != "off"):
        raise RuntimeError("expected isolated test environment")
    with (out / "samples.csv").open("w", newline="", encoding="ascii") as output:
        process = subprocess.Popen([exe], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            measure(process, output, seconds, scene)
            if process.wait(timeout=8):
                raise RuntimeError("test window did not exit cleanly")
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--seconds", type=int, default=15)
    parser.add_argument("--child", choices=("home", "playing"))
    args = parser.parse_args()
    if args.seconds < 1:
        parser.error("--seconds must be positive")
    root = args.out.resolve()
    probe["startup"]["check_debug"](exe)
    if args.child:
        try:
            child(root, args.seconds, args.child)
        except Exception:
            (root / "failure.txt").write_text(traceback.format_exc(), encoding="utf-8")
            return 1
        return 0
    launch = runpy.run_path(str(here / "dial-desktop.py"))["launch"]
    for scene in ("home", "playing"):
        out = root / scene
        out.mkdir(parents=True)
        env = probe["startup"]["debug_env"](out, root / "sky")
        env["ORCA_DEV_SIZE"] = "1100x740"
        if scene == "playing":
            env["ORCA_DEV_LAB"] = scene
        command = [sys.executable, str(Path(__file__).resolve()), str(out),
                   "--seconds", str(args.seconds), "--child", scene]
        if launch(command, env):
            raise RuntimeError(f"see {out / 'failure.txt'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

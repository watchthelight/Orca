# <wtl> project: orca | file: scripts/probes/dial-desktop.py | author: watchthelight </wtl>
"""Run dial-idle.ps1 on a separate, never activated Windows desktop.

    python scripts/probes/dial-desktop.py OUT [--warm-step 13] [--reverse] [--exe DEBUG_EXE]

Use a fresh directory for each run. Expect a 96 DPI primary screen. Timings
cover input and Present returns only. This cannot measure visible scanout.
"""

import argparse
import csv
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import re
import runpy
import subprocess
import uuid

user = c.WinDLL("user32", use_last_error=True)
kernel = c.WinDLL("kernel32", use_last_error=True)


class Startup(c.Structure):
    _fields_ = [
        ("size", w.DWORD), ("reserved", w.LPWSTR), ("desktop", w.LPWSTR),
        ("title", w.LPWSTR), ("geometry", w.DWORD * 7), ("flags", w.DWORD),
        ("show", w.WORD), ("reserved_size", w.WORD), ("reserved_data", c.c_void_p),
        ("handles", w.HANDLE * 3),
    ]


class Process(c.Structure):
    _fields_ = [("process", w.HANDLE), ("thread", w.HANDLE), ("pid", w.DWORD), ("tid", w.DWORD)]


def launch(command, env):
    name = "OrcaDial-" + uuid.uuid4().hex
    user.CreateDesktopW.restype = w.HANDLE
    # Create windows, read and write desktop objects. Never switch desktops.
    desktop = user.CreateDesktopW(name, None, None, 0, 0x83, None)
    if not desktop:
        raise c.WinError(c.get_last_error())
    try:
        startup = Startup(size=c.sizeof(Startup), desktop=name)
        child = Process()
        args = c.create_unicode_buffer(subprocess.list2cmdline(command))
        block = c.create_unicode_buffer("".join(f"{k}={v}\0" for k, v in sorted(env.items())))
        if not kernel.CreateProcessW(None, args, None, None, False,
                                     subprocess.CREATE_NO_WINDOW | 0x400,
                                     block, None, c.byref(startup), c.byref(child)):
            raise c.WinError(c.get_last_error())
        kernel.CloseHandle(w.HANDLE(child.thread))
        handle = w.HANDLE(child.process)
        try:
            code = w.DWORD()
            if kernel.WaitForSingleObject(handle, -1) or not kernel.GetExitCodeProcess(handle, c.byref(code)):
                raise c.WinError(c.get_last_error())
            return code.value
        finally:
            kernel.CloseHandle(handle)
    finally:
        user.CloseDesktop(w.HANDLE(desktop))


def report(root):
    trace = (root / "data/idle.frames").read_text(encoding="ascii")
    hz = int(re.search(r"qpc_hz=(\d+)", trace)[1])
    sent = re.findall(r"sent=(\d+)", (root / "result.txt").read_text(encoding="ascii"))
    received = re.findall(r"wake at=(\d+) what=MouseInput", trace)
    if len(sent) != 2 or len(received) not in (4, 6):
        raise ValueError("missing input timestamps")
    with (root / "data/times.csv").open(encoding="ascii") as handle:
        rows = list(csv.DictReader(handle))
    for i, action in enumerate(("open", "night")):
        delay = 1000 * (int(received[2 * i]) - int(sent[i])) / hz
        peak = max(float(row["draw"]) for row in rows if row["action"] == action)
        print(f"{action}: input {delay:.2f} ms, peak draw {peak:.2f} ms")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("target/debug/orca-native.exe"))
    parser.add_argument("--warm-step", type=int, default=-1)
    parser.add_argument("--reverse", action="store_true", help="drag across sunrise and back")
    args = parser.parse_args()
    root = args.out.resolve()
    root.mkdir(parents=True)
    probe = Path(__file__).with_name("dial-idle.ps1").resolve()
    helpers = runpy.run_path(str(probe.with_name("radeon-startup.py")))
    helpers["check_debug"](args.exe)
    env = helpers["debug_env"](root, root.parent / "sky")
    powershell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    code = launch([str(powershell), "-NoProfile", "-NonInteractive", "-File", str(probe),
                   "-DesktopOut", str(root), "-DebugExe", str(args.exe.resolve()),
                   "-WarmStep", str(args.warm_step)] + (["-Reverse"] if args.reverse else []), env)
    result = root / "result.txt"
    if result.exists():
        print(result.read_text(encoding="ascii"))
    if code or not (root / "data/times.csv").is_file():
        raise SystemExit(f"dial probe failed ({code})")
    report(root)


if __name__ == "__main__":
    main()

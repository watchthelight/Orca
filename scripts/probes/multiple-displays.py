# <wtl> project: orca | file: scripts/probes/multiple-displays.py | author: watchthelight </wtl>
"""Move one native debug window while the dial opens. Windows, Pillow.

    python scripts/probes/multiple-displays.py OUT 2 1 5 1 2 [--adapter "exact DXGI name"]

Numbers refer to Windows DISPLAYn devices. Start on the primary display.
Use fresh output directories under the same scratch folder to share sky maps.
Inspect Home, Settings and dial PNGs. Only the test HWND receives messages.
For the 60/165 Hz regression, flag a median Present interval closer to the
other rate than the destination. This measures the app, not panel scanout.
"""

import argparse
import ctypes as c
from ctypes import wintypes as w
import json
from pathlib import Path
import re
import runpy
import subprocess
import time

from PIL import Image, ImageChops

startup = runpy.run_path(str(Path(__file__).with_name("radeon-startup.py")))
pace = runpy.run_path(str(Path(__file__).parents[1] / "motion" / "pace-native.py"))
user = c.windll.user32


def print_window(hwnd, size):
    # PrintWindow with PW_RENDERFULLCONTENT draws only this window, even if occluded.
    gdi = c.windll.gdi32
    gdi.CreateCompatibleDC.restype = w.HDC
    gdi.CreateDIBSection.restype = w.HBITMAP
    gdi.SelectObject.restype = w.HANDLE
    width, height = size
    header = (w.LONG * 10)(40, width, -height, 1 | (32 << 16))
    pixels = c.c_void_p()
    dc = w.HDC(gdi.CreateCompatibleDC(None))
    if not dc:
        raise c.WinError()
    try:
        bitmap = w.HBITMAP(gdi.CreateDIBSection(dc, header, 0, c.byref(pixels), None, 0))
        if not bitmap:
            raise c.WinError()
        previous = w.HANDLE(gdi.SelectObject(dc, bitmap))
        try:
            if not previous or not user.PrintWindow(hwnd, dc, 2):
                raise c.WinError()
            data = c.string_at(pixels, width * height * 4)
            return Image.frombytes("RGB", size, data, "raw", "BGRX")
        finally:
            gdi.SelectObject(dc, previous)
            gdi.DeleteObject(bitmap)
    finally:
        gdi.DeleteDC(dc)


class Device(c.Structure):
    _fields_ = [("size", w.DWORD), ("name", w.WCHAR * 32), ("adapter", w.WCHAR * 128),
                ("flags", w.DWORD), ("id", w.WCHAR * 128), ("key", w.WCHAR * 128)]


class Mode(c.Structure):
    # DEVMODEW for a display, through dmDisplayFrequency.
    _fields_ = [("name", w.WCHAR * 32), ("version", w.DWORD), ("size", w.WORD),
                ("extra", w.WORD), ("fields", w.DWORD), ("origin", w.POINT),
                ("options", c.c_byte * 88), ("width", w.DWORD), ("height", w.DWORD),
                ("flags", w.DWORD), ("hz", w.DWORD), ("rest", c.c_byte * 32)]


def displays():
    found = {}
    device, mode = Device(), Mode()
    device.size, mode.size = c.sizeof(device), c.sizeof(mode)
    index = 0
    while user.EnumDisplayDevicesW(None, index, c.byref(device), 0):
        index += 1
        if user.EnumDisplaySettingsW(device.name, -1, c.byref(mode)):
            found[device.name.split("DISPLAY")[-1]] = dict(
                adapter=device.adapter, x=mode.origin.x, y=mode.origin.y,
                width=mode.width, height=mode.height, hz=mode.hz)
    return found


def owned(hwnd, process):
    pid = w.DWORD()
    user.GetWindowThreadProcessId(hwnd, c.byref(pid))
    return pid.value == process.pid and process.poll() is None


def window(process):
    found = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def visit(handle, unused):
        hwnd = w.HWND(handle)
        rect = w.RECT()
        if (owned(hwnd, process) and user.IsWindowVisible(hwnd)
                and user.GetClientRect(hwnd, c.byref(rect)) and rect.right >= 900):
            found.append(hwnd)
        return True

    for _ in range(150):
        user.EnumWindows(visit, 0)
        if found:
            return found[0]
        if process.poll() is not None:
            break
        time.sleep(.1)
    raise RuntimeError("no test window")


def qpc():
    ticks = c.c_longlong()
    c.windll.kernel32.QueryPerformanceCounter(c.byref(ticks))
    return ticks.value


def exercise(process, root, route, screens):
    hwnd = window(process)

    def capture(label):
        if not owned(hwnd, process):
            raise RuntimeError("lost test window")
        picture = print_window(hwnd, size)
        picture.save(root / f"{step}-{number}-{label}.png")
        return picture

    def click(x, y):
        pos = round(x * scale) | (round(y * scale) << 16)
        # Queue move, down and up together. Polling between them lets Windows send
        # WM_MOUSELEAVE mid-click since the real pointer stays outside the test window.
        post = user.PostMessageW
        if not (owned(hwnd, process) and post(hwnd, 0x200, 0, pos)
                and post(hwnd, 0x201, 1, pos) and post(hwnd, 0x202, 0, pos)):
            raise RuntimeError("lost test window")

    marks = []
    time.sleep(2)
    for step, number in enumerate(route):
        screen = screens[number]
        rect = w.RECT()
        if not user.GetWindowRect(hwnd, c.byref(rect)):
            raise c.WinError()
        dpi = user.GetDpiForWindow(hwnd)
        scale = dpi / 96
        size = (round(900 * scale), round(640 * scale))
        x, y = screen["x"], screen["y"]
        print(step, number, dpi, rect.left, rect.top, rect.right, rect.bottom, flush=True)
        if not (x <= rect.left < rect.right <= x + screen["width"]
                and y <= rect.top < rect.bottom <= y + screen["height"]
                and (rect.right - rect.left, rect.bottom - rect.top) == size):
            raise RuntimeError("window outside requested display or wrong size")
        moved_picture = capture("moved") if step else None
        if step:
            click(150, 560)
            time.sleep(.55)
        home = capture("home")
        click(66, 612)
        time.sleep(.6)
        settings = capture("settings")
        click(32, 80)
        time.sleep(.6)
        start = qpc()
        click(768, 20)
        time.sleep(.8)
        marks.append(dict(display=number, dpi=dpi, case="dial", start=start, end=qpc()))
        dial = capture("dial")
        # Check the dark Create button and the white dial panel against the fixed noon sky.
        button = (round(300 * scale), round(330 * scale))
        panel = (round(525 * scale), round(24 * scale))
        if not (home.getpixel(button)[0] < 60 < settings.getpixel(button)[0]
                and dial.getpixel(button)[0] < 60 and home.getpixel(panel)[0] < 200
                and dial.getpixel(panel)[0] > 200):
            raise RuntimeError("check the Settings, Back and dial hits in the captures")
        if moved_picture is not None:
            # Compare the panel at native resolution, down to the tick marks and text.
            box = tuple(round(n * scale) for n in (510, 10, 780, 280))
            diff = ImageChops.difference(dial.crop(box), moved_picture.crop(box))
            marks[-2]["panel_difference"] = diff.getbbox()
        click(150, 560)
        time.sleep(.55)
        if step + 1 < len(route):
            destination = route[step + 1]
            target = screens[destination]
            click(768, 20)
            time.sleep(.06)
            start = qpc()
            # Keep the window's size, activation and stacking order. Windows handles DPI.
            if not owned(hwnd, process) or not user.SetWindowPos(
                    hwnd, None, target["x"] + 80, target["y"] + 80, 0, 0, 0x15):
                raise RuntimeError("move failed")
            moved = qpc()
            time.sleep(.85)
            marks.append(dict(display=destination, case="moving", start=start,
                              moved=moved, end=qpc()))
    if not owned(hwnd, process) or not user.PostMessageW(hwnd, 0x10, 0, 0):
        raise RuntimeError("could not close the test window")
    return marks


def check_pacing(report):
    problems = []
    for mark in report["marks"]:
        number = mark["display"]
        hz = report["screens"][number]["hz"]
        result = mark["present"]
        median = result["medianMs"]
        if result["intervals"] < 5:
            problems.append(f"{number} {mark['case']}: too few frames")
        elif hz in (60, 165) and (median < (1000 / 60 + 1000 / 165) / 2) != (hz == 165):
            problems.append(f"{number} {mark['case']}: {median} ms at {hz} Hz")
    if problems:
        raise SystemExit("\n".join(problems))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("route", nargs="+")
    parser.add_argument("--adapter")
    args = parser.parse_args()
    if not user.SetThreadDpiAwarenessContext(c.c_void_p(-4)):
        raise c.WinError()
    screens = displays()
    print(screens, flush=True)
    if len(set(args.route)) < 2 or any(n not in screens for n in args.route):
        parser.error("supply two or more active displays")
    root = args.out.resolve()
    exe = Path("target/debug/orca-native.exe").resolve()
    startup["check_debug"](exe)
    root.mkdir(parents=True)
    env = startup["debug_env"](root, root.parent / "sky")
    trace = root / "motion.frames"
    env["ORCA_DEV_FRAME_LOG"] = str(trace)
    if args.adapter:
        env["ORCA_DEV_ADAPTER"] = args.adapter
    log = root / "stderr.txt"
    with log.open("wb") as errors:
        process = subprocess.Popen([exe], env=env, stderr=errors, stdout=subprocess.DEVNULL)
        try:
            marks = exercise(process, root, args.route, screens)
            if process.wait(timeout=10):
                raise RuntimeError("Orca failed")
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    renderer = re.search(r"orca::graphics: (.+) at \d+x\d+", log.read_text(encoding="utf-8"))
    if not renderer or (args.adapter and args.adapter.casefold() != renderer[1].casefold()):
        raise RuntimeError("could not verify render adapter")
    hz, frames, _ = pace["read_log"](trace)
    for mark in marks:
        if "moved" in mark:
            # Include the DPI resize stall even when it falls inside SetWindowPos.
            before = [f for f in frames if f["ret"] < mark["start"]][-1]
            if not before["more"]:
                raise RuntimeError("window moved outside the animation")
            crossing = [before] + [f for f in frames if mark["start"] <= f["ret"] <= mark["end"]]
            mark["worstAcrossMoveMs"] = round(max(
                (b["ret"] - a["ret"]) * 1000 / hz
                for a, b in zip(crossing, crossing[1:]) if a["more"]), 1)
        rows = [f for f in frames if mark.get("moved", mark["start"]) <= f["ret"] <= mark["end"]]
        times = [(f["ret"] - mark["start"]) * 1000 / hz for f in rows]
        mark["present"] = pace["summarize"](pace["spacing"](times, [f["more"] for f in rows], 0))
        print(mark["display"], mark["case"], mark["present"])
    report = dict(renderer=renderer[1], screens=screens, qpc_hz=hz, marks=marks)
    (root / "summary.json").write_text(json.dumps(report, indent=2) + "\n", encoding="ascii")
    if any(mark.get("panel_difference") for mark in marks):
        raise SystemExit("moved and stationary dial differ, inspect PNGs")
    check_pacing(report)


if __name__ == "__main__":
    main()

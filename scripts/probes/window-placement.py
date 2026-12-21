# <wtl> project: orca | file: scripts/probes/window-placement.py | author: watchthelight </wtl>
"""Exercise a native debug window without changing desktop settings.

    python scripts/probes/window-placement.py OUT

Use a fresh output directory. Only the test process receives messages.
Placing the window in half a work area and beyond the desktop simulates
the resulting geometry. Check Windows Snap and unplugging separately.
"""

import argparse
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import re
import runpy
import subprocess
import time

probe = runpy.run_path(str(Path(__file__).with_name("multiple-displays.py")))
user = c.windll.user32


def tray_window(process):
    found = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def visit(handle, unused):
        hwnd = w.HWND(handle)
        name = c.create_unicode_buffer(128)
        if probe["owned"](hwnd, process) and user.GetClassNameW(hwnd, name, len(name)):
            if name.value == "tray_icon_app":
                found.append(hwnd)
        return True

    user.EnumWindows(visit, 0)
    if len(found) != 1:
        raise RuntimeError("expected one tray icon")
    return found[0]


def exercise(process, root):
    hwnd = probe["window"](process)
    tray = tray_window(process)

    def check(handle):
        if not probe["owned"](handle, process):
            raise RuntimeError("lost test window")

    def post(handle, msg, key, pos):
        check(handle)
        if not user.PostMessageW(handle, msg, key, pos):
            raise c.WinError()

    def rect():
        check(hwnd)
        box = w.RECT()
        if not user.GetWindowRect(hwnd, c.byref(box)):
            raise c.WinError()
        return box.left, box.top, box.right - box.left, box.bottom - box.top

    def place(x, y, width, height):
        check(hwnd)
        if not user.SetWindowPos(hwnd, None, x, y, width, height, 0x14):
            raise c.WinError()
        time.sleep(.4)
        print("placed", rect(), flush=True)

    def click(x, y):
        pos = x | (y << 16)
        # winit drops repeated coordinates even after WM_MOUSELEAVE.
        post(hwnd, 0x200, 0, pos - 1)
        post(hwnd, 0x200, 0, pos)
        post(hwnd, 0x201, 1, pos)
        post(hwnd, 0x202, 0, pos)

    def wait_for(condition, label):
        for _ in range(100):
            check(hwnd)
            if condition():
                time.sleep(.35)
                return
            time.sleep(.05)
        raise RuntimeError(label)

    minimized = []

    def minimize_and_restore(label):
        scale = user.GetDpiForWindow(hwnd) / 96
        client = w.RECT()
        check(hwnd)
        if not user.GetClientRect(hwnd, c.byref(client)):
            raise c.WinError()
        click(client.right - round(92 * scale), round(20 * scale))
        wait_for(lambda: user.IsIconic(hwnd), "minimize")
        minimized.append(probe["qpc"]())
        # tray-icon callback with WM_LBUTTONUP, as in tray-menu.ps1.
        post(tray, 6002, 0, 0x202)
        wait_for(lambda: user.IsWindowVisible(hwnd) and not user.IsIconic(hwnd), label)
        return capture(label)

    def capture(label):
        box = rect()
        print(label, box, user.GetDpiForWindow(hwnd), flush=True)
        probe["print_window"](hwnd, box[2:]).save(root / f"{label}.png")
        return box

    time.sleep(1)
    work = w.RECT()
    if not user.SystemParametersInfoW(0x30, 0, c.byref(work), 0):  # SPI_GETWORKAREA
        raise c.WinError()
    width, height = rect()[2:]
    half = (work.right - work.left) // 2
    if width > half or height > work.bottom - work.top:
        raise RuntimeError("use a primary display large enough for two debug windows")
    for side, x in (("left", work.left), ("right", work.right - half)):
        expected = (x, work.top, half, work.bottom - work.top)
        place(*expected)
        if minimize_and_restore(side) != expected:
            raise RuntimeError("half-screen bounds changed")

    screens = list(probe["displays"]().values())
    top = min(d["y"] for d in screens) - 100
    right = max(d["x"] + d["width"] for d in screens) + 100
    size = user.GetSystemMetrics(0) | (user.GetSystemMetrics(1) << 16)
    failures = []
    for name, x, y in (("bar", work.left + 40, top), ("gone", right, work.top + 40),
                       ("restore-bar", work.left + 40, top), ("restore-gone", right, work.top + 40),
                       ("move-end", work.left + 40, top), ("display-change", right, work.top + 40)):
        if name == "move-end":
            post(hwnd, 0x231, 0, 0)  # WM_ENTERSIZEMOVE
            time.sleep(.1)
        place(x, y, width, height)
        if name.startswith("restore-"):
            # The saved normal bounds can be stranded while the maximized bar is visible.
            post(hwnd, 0x112, 0xF030, 0)  # WM_SYSCOMMAND, SC_MAXIMIZE
            wait_for(lambda: user.IsZoomed(hwnd), "maximize")
            post(hwnd, 0x7E, 32, size)
            if name == "restore-gone":
                minimize_and_restore("zoomed-after-change")
                if not user.IsZoomed(hwnd):
                    raise RuntimeError("tray restore lost maximized state")
            post(hwnd, 0x112, 0xF120, 0)  # SC_RESTORE
            wait_for(lambda: not user.IsZoomed(hwnd), "restore")
        elif name == "move-end":
            held = rect()
            post(hwnd, 0x7E, 32, size)
            time.sleep(.4)
            if rect() != held:
                raise RuntimeError("display change interrupted the move")
            post(hwnd, 0x232, 0, 0)  # WM_EXITSIZEMOVE
        elif name == "display-change":
            post(hwnd, 0x7E, 32, size)  # WM_DISPLAYCHANGE to the test window alone
        else:
            post(tray, 6002, 0, 0x202)
        time.sleep(.5)
        a, b, w1, h1 = capture(name)
        if not any(d["x"] <= a <= d["x"] + d["width"] - w1
                   and d["y"] <= b <= d["y"] + d["height"] - h1 for d in screens):
            failures.append(name)
    # The recovered bar must still take input. Double-click blank space twice.
    recovered = rect()
    for zoomed in (True, False):
        scale = user.GetDpiForWindow(hwnd) / 96
        for _ in range(2):
            click(round(260 * scale), round(20 * scale))
            time.sleep(.08)
        wait_for(lambda: bool(user.IsZoomed(hwnd)) == zoomed, "title bar double-click")
        if zoomed:
            expected = capture("maximized")
            if minimize_and_restore("maximized-tray") != expected or not user.IsZoomed(hwnd):
                raise RuntimeError("lost maximized state")
        elif capture("restored") != recovered:
            raise RuntimeError("lost restored bounds")
    for index, screen in enumerate(screens):
        if (screen["x"], screen["y"]) == (0, 0):
            continue
        check(hwnd)
        if not user.SetWindowPos(hwnd, None, screen["x"] + 80, screen["y"] + 80, 0, 0, 0x15):
            raise c.WinError()
        time.sleep(.6)
        expected = rect()
        if minimize_and_restore(f"secondary-{index}") != expected:
            raise RuntimeError("secondary monitor bounds changed")
    post(hwnd, 0x10, 0, 0)
    if process.wait(timeout=10):
        raise RuntimeError("Orca failed")
    if failures:
        raise RuntimeError(f"unreachable window: {failures}")
    trace = (root / "motion.frames").read_text(encoding="ascii")
    shows = [int(t) for t in re.findall(r"wake at=(\d+) what=user-show", trace)]
    if len(shows) != len(minimized) + 2:
        raise RuntimeError("check the minimize and tray events")
    for t in minimized:
        end = next(at for at in shows if at >= t)
        hidden = trace[:trace.index(f"wake at={end} what=user-show")].rsplit("what=Resized(", 1)[-1]
        if "what=resize-start" in hidden or "frame id=" in hidden:
            raise RuntimeError("drew while minimized")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    root = parser.parse_args().out.resolve()
    if not user.SetThreadDpiAwarenessContext(c.c_void_p(-4)):
        raise c.WinError()
    exe = Path("target/debug/orca-native.exe").resolve()
    probe["startup"]["check_debug"](exe)
    root.mkdir(parents=True)
    env = probe["startup"]["debug_env"](root, root.parent / "sky")
    env["ORCA_DEV_FRAME_LOG"] = str(root / "motion.frames")
    with (root / "stderr.txt").open("wb") as errors:
        process = subprocess.Popen([exe], env=env, stderr=errors, stdout=subprocess.DEVNULL)
        try:
            exercise(process, root)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


if __name__ == "__main__":
    main()

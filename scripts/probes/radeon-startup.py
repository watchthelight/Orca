# <wtl> project: orca | file: scripts/probes/radeon-startup.py | author: watchthelight </wtl>
"""Check a native debug window before and after idle on Windows. Requires Pillow.

    python scripts/probes/radeon-startup.py OUT [--before OLD_DEBUG_EXE]
        [--adapter "exact DXGI name"] [--single] [--overlay on|off]

Run once per driver overlay setting, using a new OUT outside the repository.
The overlay label records the operator's setting. This never changes it.
For a cold run, invoke first after boot. A fresh profile alone cannot prove a
cold start. With --before, run the earlier build first, replace the scratch
copy and exercise Orca's restart argument. No download or installer is tested.
--adapter and --single apply to both builds. If the earlier build cannot
select the requested adapter, omit --adapter and check both names in the summary.
Inspect the PNGs locally. The centre check only rejects blank content.
"""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

from PIL import Image


def content(path):
    # A counter or a driver badge in the corner can pass a whole-window colour count.
    with Image.open(path) as picture:
        w, h = picture.size
        middle = picture.crop((w // 4, h // 4, 3 * w // 4, 3 * h // 4)).convert("L")
        low, high = middle.getextrema()
        return high - low >= 32 and middle.getcolors(7) is None


def capture(exe, dest, env, idle, previous=None):
    command = [
        "powershell.exe", "-NoProfile", "-NonInteractive", "-File",
        str(Path(__file__).with_name("window-capture.ps1")), "-Exe", str(exe),
        "-OutDir", str(dest), "-DurationMs", "7000", "-IntervalMs", "200",
    ]
    if idle:
        command += ["-IdleSeconds", str(idle), "-AfterIdle"]
    if previous:
        command += ["-AfterUpdatePid", str(previous)]
    subprocess.run(command, env=env, stdout=subprocess.DEVNULL, check=True)
    run = json.loads((dest / "capture.json").read_text(encoding="ascii"))["runs"][0]
    if run["exit_code"] or run["had_to_be_killed"] or len(run["windows"]) != 1:
        raise RuntimeError("expected one Orca window and a clean exit")
    return run


def check_debug(source):
    # Release builds ignore the isolated player and account switches.
    binary = source.read_bytes()
    if not all(key in binary for key in (b"ORCA_DEV_DATA_DIR", b"ORCA_DEV_PLAYER", b"ORCA_DEV_ACCOUNTS")):
        raise ValueError("use a native Orca debug build")
    return binary


def debug_copy(source, target):
    target.write_bytes(check_debug(source))


def idle_frames(trace, idle):
    # PrintWindow itself can cause a redraw. Exclude the capture on either side.
    starts = re.findall(r"^frame id=\d+ start=(\d+)", trace.read_text(encoding="ascii"), re.M)
    if not starts:
        raise RuntimeError("missing frame trace")
    return sum(idle["start_qpc"] <= int(t) < idle["end_qpc"] for t in starts)


def debug_env(root, sky=None):
    profile = root / "data"
    profile.mkdir()
    (profile / "profile.json").write_text(json.dumps({
        "orca.carried-over": "1", "orca.intro-seen": "2.0.0", "orca.name": "Test",
        "orca.updateChecks": "0", "sky.held": "720",
    }), encoding="ascii")
    sky = sky or profile / "sky"
    sky.mkdir(exist_ok=True)
    for name in ("glow-8k.bin", "glow-16k.bin"):
        cached = Path(os.environ["LOCALAPPDATA"]) / "org.watchthelight.orca" / "sky" / name
        if cached.is_file() and not (sky / name).exists():
            shutil.copyfile(cached, sky / name)

    env = {k: v for k, v in os.environ.items() if not k.startswith("ORCA_")}
    env.update(LOCALAPPDATA=str(root / "local"), ORCA_DEV_PLAYER="sim", ORCA_DEV_ACCOUNTS="off",
               ORCA_DEV_DATA_DIR=str(profile), ORCA_DEV_FRIENDS_DIR=str(profile / "friends"),
               ORCA_DEV_SKY_DIR=str(sky), ORCA_DEV_MANY="1", ORCA_DEV_SIZE="900x640", ORCA_DEV_AT="40,40")
    return env


def graphics(log, adapter, single, stage):
    card = re.search(r"orca::graphics: (.+) at \d+x\d+", log)
    samples = re.search(r"orca::graphics: samples per pixel: (\d+)", log)
    if not card or not samples:
        raise RuntimeError(f"{stage} missing graphics records")
    if adapter and card[1].casefold() != adapter.casefold():
        raise RuntimeError(f"{stage} drew on {card[1]} instead of {adapter}")
    if single and samples[1] != "1":
        raise RuntimeError(f"{stage} did not select the requested single sample")
    return card[1], int(samples[1])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--exe", type=Path, default=Path("target/debug/orca-native.exe"))
    parser.add_argument("--before", type=Path)
    parser.add_argument("--adapter")
    parser.add_argument("--overlay", choices=("on", "off", "unknown"), default="unknown")
    parser.add_argument("--single", action="store_true")
    parser.add_argument("--idle", type=int, default=15)
    args = parser.parse_args()
    if args.idle < 1:
        parser.error("idle must be at least one second")
    root = args.out.resolve()
    root.mkdir(parents=True)
    env = debug_env(root)
    exe = root / "orca-native.exe"
    if args.adapter:
        env["ORCA_DEV_ADAPTER"] = args.adapter
    if args.single:
        env["ORCA_SAMPLES"] = "1"
    previous = before_adapter = before_samples = None
    if args.before:
        debug_copy(args.before, exe)
        before = capture(exe, root / "before", env, 0)
        before_adapter, before_samples = graphics(
            "\n".join(before["stderr"]), args.adapter, args.single, "Earlier build")
        previous = before["process_id"]
        exe.rename(root / "orca-native.exe.old")
    debug_copy(args.exe, exe)
    env["ORCA_DEV_FRAME_LOG"] = str(root / "startup.frames")
    dest = root / "after"
    run = capture(exe, dest, env, args.idle, previous)
    log = "\n".join(run["stderr"])
    adapter, samples = graphics(log, args.adapter, args.single, "Current build")
    if previous and ("the copy before ended: true" not in log or (root / "orca-native.exe.old").exists()):
        raise RuntimeError("the update restart did not complete")
    idle = run["idle"]
    if not idle or len(idle["pictures"]) != 1 or not idle["processes"]:
        raise RuntimeError("missing idle measurement or final picture")
    first = next((f for f in run["frames"] if content(dest / f["file"])), None)
    final = content(dest / idle["pictures"][0])
    result = dict(adapter=adapter, samples=samples, forced_single=args.single,
                  before_adapter=before_adapter, before_samples=before_samples,
                  overlay_label=args.overlay, idle_frames=idle_frames(root / "startup.frames", idle),
                  after_update=bool(previous), first_frame_ms=run["reported"]["first_frame_ms"],
                  first_content_ms=first["ms"] if first else None, visible_after_idle=final,
                  idle_seconds=idle["seconds"], cpu_percent_of_one_core=idle["cpu_percent_of_one_core"])
    print(json.dumps(result, indent=2))
    (root / "summary.json").write_text(json.dumps(result, indent=2) + "\n", encoding="ascii")
    if not first or not final:
        raise SystemExit("no visible centre at startup or after idle")


if __name__ == "__main__":
    main()

# <wtl> project: orca | file: scripts/probes/test_radeon_startup.py | author: watchthelight </wtl>
"""Checks for the startup probe. No GPU or running window required."""

import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

from PIL import Image


probe = runpy.run_path(str(Path(__file__).with_name("radeon-startup.py")))


class Startup(unittest.TestCase):
    def run_update(self, old_adapter, single=False):
        launches = []

        def capture(exe, dest, env, idle, previous=None):
            launches.append((env.get("ORCA_DEV_ADAPTER"), env.get("ORCA_SAMPLES")))
            card = "Intel" if previous else old_adapter
            samples = 1 if single else 4
            if previous:
                Path(str(exe) + ".old").unlink()
            return {
                "process_id": 1, "frames": [{"file": "first.png", "ms": 100}],
                "reported": {"first_frame_ms": 50},
                "stderr": [f"orca::graphics: {card} at 900x640",
                           f"orca::graphics: samples per pixel: {samples}", "the copy before ended: true"],
                "idle": {"pictures": ["idle.png"], "processes": ["orca"],
                         "seconds": 15, "cpu_percent_of_one_core": 0},
            }

        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder) / "out"
            args = ["probe", str(out), "--before", "old.exe", "--adapter", "Intel"]
            if single:
                args.append("--single")
            with patch("sys.argv", args), patch("sys.stdout", io.StringIO()), patch.dict(
                probe["main"].__globals__, debug_env=lambda root: {}, capture=capture,
                debug_copy=lambda source, target: target.touch(), content=lambda path: True,
                idle_frames=lambda path, idle: 0,
            ):
                probe["main"]()
            return launches, json.loads((out / "summary.json").read_text())

    def test_update_selects_and_records_both_adapters(self):
        launches, result = self.run_update("Intel")
        self.assertEqual(launches, [("Intel", None)] * 2)
        self.assertEqual(result["before_adapter"], "Intel")
        self.assertEqual(result["adapter"], "Intel")
        self.assertEqual(result["before_samples"], 4)

    def test_single_sample_applies_to_both_launches(self):
        launches, result = self.run_update("Intel", single=True)
        self.assertEqual(launches, [("Intel", "1")] * 2)
        self.assertEqual((result["before_samples"], result["samples"]), (1, 1))
        with self.assertRaisesRegex(RuntimeError, "single sample"):
            probe["graphics"]("orca::graphics: Intel at 900x640\norca::graphics: samples per pixel: 4",
                              "Intel", True, "Earlier build")

    def test_old_build_ignoring_the_adapter_is_reported(self):
        with self.assertRaisesRegex(RuntimeError, "NVIDIA"):
            self.run_update("NVIDIA")

    def test_corner_overlay_cannot_pass_for_home(self):
        frame = Image.new("L", (320, 240))
        for i in range(64):
            frame.putpixel((i, 10), i * 4)
        self.assertGreater(len(frame.getcolors()), 8)
        for y, expected in [(10, False), (120, True)]:
            for i in range(64):
                frame.putpixel((128 + i, y), i * 4)
            with io.BytesIO() as png:
                frame.save(png, "PNG")
                self.assertEqual(probe["content"](png), expected)

    def test_idle_omits_frames_from_the_two_captures(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "test.frames"
            path.write_text("frame id=1 start=99\nframe id=2 start=100\nframe id=3 start=200\n")
            self.assertEqual(probe["idle_frames"](path, {"start_qpc": 100, "end_qpc": 200}), 1)
            path.write_text("warm step=1 start=150\n")
            with self.assertRaises(RuntimeError):
                probe["idle_frames"](path, {"start_qpc": 100, "end_qpc": 200})


if __name__ == "__main__":
    unittest.main()

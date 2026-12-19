# <wtl> project: orca | file: scripts/probes/test_radeon_startup.py | author: watchthelight </wtl>
"""Checks for the startup probe. No GPU or running window required."""

import io
from pathlib import Path
import runpy
import tempfile
import unittest

from PIL import Image


probe = runpy.run_path(str(Path(__file__).with_name("radeon-startup.py")))


class Startup(unittest.TestCase):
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

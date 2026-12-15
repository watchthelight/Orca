#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/sky/milkyway.py | author: watchthelight </wtl>
"""Builds the Milky Way tiles of the night sky (docs/design/milky-way.md) from NASA's map.

  python scripts/sky/milkyway.py <milkyway_2020_16k.exr> <out dir> [--preview]

The source is milkyway_2020_16k.exr of NASA SVS Deep Star Maps 2020 (svs.gsfc.nasa.gov/4851):
the sky without the Hipparcos and Tycho stars, in plate carree, right ascension 0h in the middle
and increasing to the left, linear light. Needs numpy and opencv-python, run with
OPENCV_IO_ENABLE_OPENEXR=1 (the script sets it).

Writes, into the out dir:
  colour.bin    1024 x 512 RGB: the colour of the sky, each pixel at its brightest channel 255,
                blurred, as colour changes slowly across the sky. Two tiles.
  glow-4k.bin   the glow, one byte a pixel on the display curve, at 4096 x 2048, in tiles.
  glow-8k.bin   the same at 8192 x 4096.
  glow-16k.bin  the same at 16384 x 8192.

A tile file: "ORCASKY1", then little-endian u32 width, height, tile, channels, count, then count
pairs of u32 (offset, length), then the tiles. Each tile is (tile + 2) squared pixels, one pixel
of the neighbours round it (wrapped east and west, held at the poles), so the page can filter
across a seam, and is deflated on its own (zlib), so the page can open only the tiles it shows.
"""
import os
import struct
import sys
import zlib
from pathlib import Path

os.environ["OPENCV_IO_ENABLE_OPENEXR"] = "1"
import cv2  # noqa: E402
import numpy as np  # noqa: E402

TILE = 256
# The display curve. Under FLOOR the map is the light of stars too faint to see one by one,
# spread thin over the whole sky: it is left black, so a cheap or bright screen does not show it
# as a grey veil. Above it the light is pressed into 8 bits by an inverse hyperbolic sine, which
# is even in the faint part and gentle at the top. TOP is the light that reaches 1.
FLOOR = 0.0009
KNEE = 0.0006
SOFT = 0.0035
TOP = 0.055


def curve(lum):
    def knee(over):
        # A soft knee instead of a cut, so the edge of the glow has no contour.
        return 0.5 * (over + np.sqrt(over * over + KNEE * KNEE))

    over = np.maximum(knee(lum - FLOOR) - knee(-FLOOR), 0)
    return np.clip(np.arcsinh(over / SOFT) / np.arcsinh((TOP - FLOOR) / SOFT), 0, 1)


def quantize(values):
    """To 8 bits. Not dithered here: noise does not compress, and the page dithers what it draws."""
    return np.clip(np.round(values * 255), 0, 255).astype(np.uint8)


def luminance(bgr):
    return 0.2126 * bgr[..., 2] + 0.7152 * bgr[..., 1] + 0.0722 * bgr[..., 0]


def tiles_of(plane, tile):
    """Cuts a plane (H x W or H x W x C) into tiles with a one pixel border."""
    height, width = plane.shape[:2]
    wrapped = np.concatenate([plane[:, -1:], plane, plane[:, :1]], axis=1)
    held = np.concatenate([wrapped[:1], wrapped, wrapped[-1:]], axis=0)
    for row in range(height // tile):
        for col in range(width // tile):
            yield np.ascontiguousarray(held[row * tile: row * tile + tile + 2, col * tile: col * tile + tile + 2])


def write(path, plane, tile):
    height, width = plane.shape[:2]
    channels = 1 if plane.ndim == 2 else plane.shape[2]
    blobs = [zlib.compress(t.tobytes(), 9) for t in tiles_of(plane, tile)]
    head = b"ORCASKY1" + struct.pack("<5I", width, height, tile, channels, len(blobs))
    offset = len(head) + 8 * len(blobs)
    index = b""
    for blob in blobs:
        index += struct.pack("<2I", offset, len(blob))
        offset += len(blob)
    with open(path, "wb") as out:
        out.write(head + index + b"".join(blobs))
    print(f"{path.name}: {width}x{height}, {len(blobs)} tiles, {offset / 1e6:.2f} MB")


def main():
    source, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    full = cv2.imread(str(source), cv2.IMREAD_UNCHANGED)[..., :3].astype(np.float32)
    if full.shape[:2] != (8192, 16384):
        sys.exit(f"expected 16384 x 8192, found {full.shape[1]} x {full.shape[0]}")
    # The faintest Gaia stars are single pixels at this size: a light blur makes them the glow
    # they are to the eye.
    full = cv2.GaussianBlur(full, (0, 0), 1.2)
    for width, name in ((16384, "glow-16k.bin"), (8192, "glow-8k.bin"), (4096, "glow-4k.bin")):
        level = full if width == 16384 else cv2.resize(full, (width, width // 2), interpolation=cv2.INTER_AREA)
        write(out / name, quantize(curve(luminance(level))), TILE)
        del level
    small = cv2.GaussianBlur(cv2.resize(full, (1024, 512), interpolation=cv2.INTER_AREA), (0, 0), 1.5)
    colour = small / np.maximum(small.max(axis=2, keepdims=True), 1e-9)
    write(out / "colour.bin", quantize(colour[..., ::-1]), 512)
    if "--preview" in sys.argv:
        glow = cv2.resize(full, (2048, 1024), interpolation=cv2.INTER_AREA)
        tint = cv2.resize(colour, (2048, 1024), interpolation=cv2.INTER_LINEAR)
        cv2.imwrite(str(out / "preview.png"), quantize(tint * curve(luminance(glow))[..., None]))

if __name__ == "__main__":
    main()

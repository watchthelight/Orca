# <wtl> project: orca | file: scripts/probes/backdrop-contrast.py | author: watchthelight </wtl>
"""Contrast of the pale Luminous text against the ground of the queue column.

Reads captures of the Pod screen taken at 1100 by 740 (scripts/probes/window-capture.ps1 with
ORCA_DEV_LAB="playing&art=<kind>") and prints, for each, the relative luminance of the ground
under the queue's text at the median, the 95th and the 99.5th percentile, with the contrast
ratio of the main text color and of the soft one against it (WCAG 2.x formula).

The ground is the picture with a 31 pixel median filter over it, which takes the letters out
and leaves the cover's light and the wash of the row that plays. The soft color is the main
one at the given alpha over that ground.

Needs numpy and OpenCV (cv2). Reads only.

    python scripts/probes/backdrop-contrast.py --soft 0.82 capture.png [capture.png ...]
"""

import argparse
import sys

import cv2
import numpy as np

FG = np.array([247.0, 242.0, 233.0])
# The queue's text in a window of 1100 by 740: left of the buttons, right of the thumbnails.
ROWS = slice(120, 660)
COLUMNS = slice(552, 1060)


def luminance(rgb):
    part = np.asarray(rgb, dtype=np.float64) / 255.0
    linear = np.where(part <= 0.04045, part / 12.92, ((part + 0.055) / 1.055) ** 2.4)
    return 0.2126 * linear[..., 0] + 0.7152 * linear[..., 1] + 0.0722 * linear[..., 2]


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--soft", type=float, default=0.82, help="alpha of the soft text color")
    parser.add_argument("captures", nargs="+")
    args = parser.parse_args()
    for path in args.captures:
        picture = cv2.imread(path)
        if picture is None:
            print(f"{path}: not readable")
            return 1
        if picture.shape[0] < 700 or picture.shape[1] < 1090:
            print(f"{path}: not a capture of 1100 by 740")
            return 1
        region = np.ascontiguousarray(picture[ROWS, COLUMNS, ::-1])
        ground = cv2.medianBlur(region, 31).astype(np.float64).reshape(-1, 3)
        light = luminance(ground)
        order = np.argsort(light)
        parts = []
        for share in (0.5, 0.95, 0.995):
            at = order[int(share * (len(order) - 1))]
            main_ratio = (luminance(FG) + 0.05) / (light[at] + 0.05)
            soft = args.soft * FG + (1 - args.soft) * ground[at]
            soft_ratio = (luminance(soft) + 0.05) / (light[at] + 0.05)
            parts.append(
                f"p{share * 100:g} ground {light[at]:.3f} main {main_ratio:.1f} soft {soft_ratio:.1f}"
            )
        name = path.replace("\\", "/").rsplit("/", 1)[-1]
        print(f"{name}: " + " | ".join(parts))
    return 0


if __name__ == "__main__":
    sys.exit(main())

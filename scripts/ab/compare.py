# <wtl> project: orca | file: scripts/ab/compare.py | author: watchthelight </wtl>
"""Lays one picture of a screen over another and counts where they differ, for the A/B
comparison of the WebView interface and the native one (docs/plans/native-interface-2.6.md).

  python scripts/ab/compare.py <a.png> <b.png> [<sheet.png>]

Prints the size, how many pixels are more than 3 and more than 16 levels apart in some
channel, the largest difference and the box that holds every difference of more than 16.
With a third name it writes a sheet: a, b, and the differences (white where alike, darker
with the size of the difference). Needs Pillow.
"""
import sys

from PIL import Image, ImageChops


def main():
    a = Image.open(sys.argv[1]).convert("RGB")
    b = Image.open(sys.argv[2]).convert("RGB")
    if a.size != b.size:
        print(f"sizes differ: {a.size[0]} by {a.size[1]} and {b.size[0]} by {b.size[1]}")
        width, height = min(a.size[0], b.size[0]), min(a.size[1], b.size[1])
        a, b = a.crop((0, 0, width, height)), b.crop((0, 0, width, height))
    apart = ImageChops.difference(a, b)
    red, green, blue = apart.split()
    largest = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    counts = largest.histogram()
    pixels = a.size[0] * a.size[1]
    over_3 = sum(counts[4:])
    over_16 = sum(counts[17:])
    worst = max(level for level, count in enumerate(counts) if count)
    box = largest.point(lambda level: 255 if level > 16 else 0).getbbox()
    print(f"{a.size[0]} by {a.size[1]}: {pixels} pixels, more than 3 levels apart {over_3} "
          f"({100 * over_3 / pixels:.3f} percent), more than 16 apart {over_16} "
          f"({100 * over_16 / pixels:.3f} percent), worst {worst}, box of the larger ones {box}")
    if len(sys.argv) > 3:
        shown = largest.point(lambda level: 255 - min(255, level * 6))
        sheet = Image.new("RGB", (a.size[0] * 3 + 16, a.size[1]), (255, 0, 255))
        sheet.paste(a, (0, 0))
        sheet.paste(b, (a.size[0] + 8, 0))
        sheet.paste(shown.convert("RGB"), (a.size[0] * 2 + 16, 0))
        sheet.save(sys.argv[3])


if __name__ == "__main__":
    main()

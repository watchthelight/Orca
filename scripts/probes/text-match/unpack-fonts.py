# <wtl> project: orca | file: scripts/probes/text-match/unpack-fonts.py | author: watchthelight </wtl>
"""Unpacks the three faces Orca ships from their WOFF2 files to TrueType, for
scripts/probes/text-match. Needs fonttools and brotli (pip install fonttools brotli).

  python unpack-fonts.py <apps/desktop/node_modules> <out folder>
"""
import os
import sys

from fontTools.ttLib import TTFont

FACES = [
    ("@fontsource-variable/dm-sans/files/dm-sans-latin-opsz-normal.woff2", "dm-sans.ttf"),
    ("@fontsource-variable/cormorant-garamond/files/cormorant-garamond-latin-wght-normal.woff2", "cormorant.ttf"),
    ("@fontsource/dm-mono/files/dm-mono-latin-400-normal.woff2", "dm-mono-400.ttf"),
]


def main():
    modules, out = sys.argv[1], sys.argv[2]
    os.makedirs(out, exist_ok=True)
    for source, name in FACES:
        font = TTFont(os.path.join(modules, source))
        font.flavor = None
        font.save(os.path.join(out, name))
        print(name)


if __name__ == "__main__":
    main()

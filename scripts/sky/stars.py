#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/sky/stars.py | author: watchthelight </wtl>
"""Builds the night sky's stars (docs/design/milky-way.md) from the Hipparcos catalogue.

  python scripts/sky/stars.py <heasarc_hipparcos.tdat.gz> <out file> [limit]

The source is the Hipparcos Main Catalogue (ESA 1997) as HEASARC serves it
(heasarc.gsfc.nasa.gov/FTP/heasarc/dbase/tdat_files/heasarc_hipparcos.tdat.gz). Its places are
ICRS at epoch J1991.25; each star is moved by its proper motion to 2026.0, which is good to a
fraction of a pixel for every star the eye can see for decades either side.

Keeps every star with a V magnitude at or brighter than the limit (6.5, the eye's limit under a
dark sky) and writes them brightest first, five little-endian float32 each: x, y, z of the unit
vector in the J2000 equatorial frame (x to 0h, z to the north pole), V, and B-V (0.65 where the
catalogue has none, the colour of the Sun).
"""
import gzip
import math
import struct
import sys

EPOCH = 2026.0


def main():
    source, out = sys.argv[1], sys.argv[2]
    limit = float(sys.argv[3]) if len(sys.argv) > 3 else 6.5
    columns = None
    stars = []
    with gzip.open(source, "rt", encoding="latin-1") as lines:
        data = False
        for line in lines:
            if line.startswith("line[1] = "):
                columns = line[len("line[1] = "):].split()
            if line.startswith("<DATA>"):
                data = True
                continue
            if not data or line.startswith("<END>") or "|" not in line:
                continue
            row = dict(zip(columns, line.rstrip("\n").split("|")))
            if not row.get("vmag") or not row.get("ra") or not row.get("dec"):
                continue
            vmag = float(row["vmag"])
            if vmag > limit:
                continue
            ra, dec = float(row["ra"]), float(row["dec"])
            years = EPOCH - 1991.25
            if row.get("pm_ra") and row.get("pm_dec"):
                dec_now = dec + float(row["pm_dec"]) * years / 3.6e6
                ra += float(row["pm_ra"]) * years / 3.6e6 / max(math.cos(math.radians(dec)), 1e-6)
                dec = dec_now
            bv = float(row["bv_color"]) if row.get("bv_color") else 0.65
            a, d = math.radians(ra), math.radians(dec)
            stars.append((math.cos(d) * math.cos(a), math.cos(d) * math.sin(a), math.sin(d), vmag, bv))
    stars.sort(key=lambda s: s[3])
    with open(out, "wb") as file:
        for star in stars:
            file.write(struct.pack("<5f", *star))
    print(f"{out}: {len(stars)} stars to V {limit}, brightest {stars[0][3]:.2f}")


if __name__ == "__main__":
    main()

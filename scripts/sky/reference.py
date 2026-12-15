#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/sky/reference.py | author: watchthelight </wtl>
"""Altitude and azimuth of five stars by astropy, the reference lib/heavens.test.ts holds Orca to.

  python scripts/sky/reference.py   (needs astropy; IERS download off, no refraction)
"""
from astropy.coordinates import SkyCoord, EarthLocation, AltAz
from astropy.time import Time
import astropy.units as u, json, sys
from astropy.utils import iers
iers.conf.auto_download = False
loc = EarthLocation(lat=40*u.deg, lon=-75*u.deg, height=0)
out = []
for iso in ["2026-12-16T04:00:00", "2027-07-15T03:30:00"]:
    t = Time(iso, scale="utc")
    frame = AltAz(obstime=t, location=loc, pressure=0)  # no refraction
    for name, ra, dec in [("Vega",279.2347,38.7837),("Betelgeuse",88.7929,7.4071),("Sirius",101.2872,-16.7161),("Deneb",310.3580,45.2803),("GC",266.4168,-29.0078)]:
        aa = SkyCoord(ra=ra*u.deg, dec=dec*u.deg, frame="icrs").transform_to(frame)
        out.append([iso, name, ra, dec, aa.alt.deg, aa.az.deg])
print(json.dumps(out))

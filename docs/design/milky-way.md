<!-- <wtl> project: orca | file: docs/design/milky-way.md | author: watchthelight </wtl> -->
# The night sky: real stars and the Milky Way

At night the window shows the sky as it stands over the listener's place at that moment: the
stars of the Hipparcos catalogue and the Milky Way from NASA's map, turning with the Earth, one
full turn a sidereal day (about 15 degrees an hour). The stars come out as the sky goes dark; the
Milky Way only once the sun is past astronomical twilight. It replaces the 150 seeded dots of
1.9.0, which stay only as the stand-in where WebGL 2 is not there.

Files: `lib/heavens.ts` (where things are), `lib/nightsky.ts` (drawing), `lib/skytiles.ts`
(the tile files), `lib/skyfetch.ts` and `src-tauri/src/skymap.rs` (the finer maps), `chrome/Stars.svelte` (when to draw), `scripts/sky/milkyway.py` and
`scripts/sky/stars.py` (building the data), `scripts/sky/reference.py` (the check against
astropy), `scripts/probes/night-sky.mjs` (measurements).

## What the window shows

The sky as seen lying on one's back with the head to the north: the zenith in the middle, north
at the top, east on the left, west on the right, as a star chart is held over the head. The
projection is stereographic, which keeps the shapes of the constellations, and the corners reach
70 degrees from the zenith, so everything higher than 20 degrees is in the window. Nothing is
chosen for looks: where the Milky Way is low or set, it is low or set in the window too.

The place is the one set for the live sky. Without one (a time held on the dial with no place
set) the sky is seen from 40 degrees north, the latitude of the dial's even day, at the longitude
of the middle of the computer's time zone.

## How exact

`lib/heavens.ts` works out the Julian day, Greenwich mean sidereal time (Meeus 12.4), the local
sidereal time and the precession from J2000 to the date (Meeus 21.2, IAU 1976 angles), and from
them one matrix from J2000 to the horizon. Both the stars and the Milky Way are turned by that
one matrix, so they cannot drift apart.

`lib/heavens.test.ts` holds it to Meeus' worked examples 12.a, 12.b and 21.b, and to astropy
(`scripts/sky/reference.py`) for five stars at two instants: every one within 0.01 degrees.
Left out, each under a pixel: nutation and aberration (under 0.01 degrees), and refraction
(under 0.05 degrees above 20 degrees of altitude). Star places are Hipparcos moved by their
proper motion to 2026.0.

Light is dimmed near the horizon by 0.25 magnitudes for each air mass past the first, for stars
and Milky Way alike.

## When it comes out

| Sun elevation | Stars (`--stars`, lib/sky.ts) | Milky Way (`glowOf`) |
| --- | --- | --- |
| above -15.5 | none | none |
| -15.5 to -21 | brightest first, all by -21 | none above -18 |
| -18 to -21 | | from nothing to full |

The elevation is worked out for the moment of each draw, not once a minute, so the dark deepens
without steps. Where the sun never gets 18 degrees under the horizon (summer far north) there is
no Milky Way, as there is none in that sky.

## Drawing

One WebGL 2 canvas under everything else in the window, drawn only when something changed:

- the sky turned far enough to move a star at the corners by a third of a device pixel
  (`redrawMs`: about every 4 to 5 seconds for a window of 1100 by 740 at 150 percent, sooner on a
  larger one); each draw is a new matrix and one draw call, nothing is resampled on the CPU;
- the window changed size, the place or the held time changed, or the dark changed;
- never while the document is hidden (minimized, in the tray), never while a cover lights the
  window over it, and under reduced motion only once a minute.

The Milky Way pass maps each pixel back to the sky and samples the map with `textureGrad`, so
the seam at 0h and the poles filter cleanly. A fixed dither (interleaved gradient noise, half a
step) keeps the faint edge free of bands on 8-bit screens; it does not change between draws.

Stars are points sized in device pixels: a Gaussian whose light is integrated over each pixel
(`erf`), so a star is as sharp at 300 percent as at 100, and keeps its brightness while it
crosses from one pixel to the next as the sky turns. Size and brightness follow the magnitude;
the colour follows B-V (Ballesteros' temperature, a black body), half of it, as the eye sees
little colour in a point at night.

## Strength behind the interface

The brightest part of the Milky Way is drawn at 0.32 of white (`GLOW_GAIN`), and keeps 35
percent of the map's colour (`GLOW_COLOUR`). The map's faintest light (stars too faint to see one
by one, spread over the whole sky) is cut to black under a soft knee (`FLOOR` and `KNEE` in
`scripts/sky/milkyway.py`), so a cheap or bright screen does not show a grey veil or blotches.
The data is stored without loss: no compression artifacts in the dark.

## The data

| File | Size | What |
| --- | --- | --- |
| `assets/sky/glow-4k.bin` | 4.65 MB | Milky Way, 4096 by 2048, one byte a pixel, 128 tiles |
| `assets/sky/colour.bin` | 0.55 MB | its colour, 1024 by 512 RGB |
| `assets/sky/stars.bin` | 0.18 MB | 8874 stars to V 6.5 |

These ship in the program (sizes from `scripts/sky/milkyway.py` and `scripts/sky/stars.py`).
Nothing is loaded before the first dark, and the GPU's memory is given back five minutes after
the dark ends.

Finer levels exist, built by the same script: 8192 by 4096 (17.5 MB) and 16384 by 8192
(60.8 MB). They matter only where a window needs more than 11.4 pixels per degree at its
corners: a window much larger than 1100 by 740 at 150 percent, or a 4K screen filled. The
renderer takes one in tiles and holds only those in view, at most 400 (27 MB of GPU memory).

They do not ship. The first time a window needs one, the shell fetches it whole from Orca's own
service (`https://api.orca.watchthelight.org/v1/sky/1/glow-8k.bin` or `glow-16k.bin`, R2 bucket
`orca-sky`, services/reports), checks its size and SHA-256, and keeps it in the program's data
folder (`%LOCALAPPDATA%\<app id>\sky`), so it is fetched once per computer
(`src-tauri/src/skymap.rs`, the command `sky_map`). The page gets the bytes as it gets a cover
and checks the hash again (`lib/skyfetch.ts`). The page's own browser still reaches no other
computer: no name resolves in it (`NO_NAMES` in lib.rs), and the content policy's
`connect-src` has `'self'` only, for the files that ship.

The request carries no cookie and nothing about the listener, and it is always the whole file,
never the tiles in view, because which tiles are in view tells the place and the hour. When the
fetch fails the sky stays at the level that ships and asks again at the next change of size. In
a development build a folder can stand in for the service
(`localStorage["orca.dev.skyTiles"]`).

## Sources and licenses

- Milky Way: NASA/Goddard Space Flight Center Scientific Visualization Studio, Deep Star Maps
  2020 (svs.gsfc.nasa.gov/4851), `milkyway_2020_16k.exr`, the map without the Hipparcos and
  Tycho stars. NASA's visualization is public domain. The page asks for the credit "NASA/Goddard
  Space Flight Center Scientific Visualization Studio. Gaia DR2: ESA/Gaia/DPAC". ESA distributes
  Gaia data under CC BY-NC 3.0 IGO.
- Stars: the Hipparcos Main Catalogue (ESA 1997) from NASA HEASARC. ESA distributes its archive
  data under CC BY-NC 3.0 IGO, credit ESA.

The credits are in the notices that ship with every copy (`scripts/notices/build.mjs`, Settings,
"Show licenses") and in docs/LICENSING.md. The Yale Bright Star Catalogue was not used: HEASARC
offers it for scientific research only, and Yale keeps the copyright.

## Measured

On the development machine, by `scripts/probes/night-sky.mjs`: see
docs/evidence/night-sky.md.

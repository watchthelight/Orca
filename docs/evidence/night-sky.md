<!-- <wtl> project: orca | file: docs/evidence/night-sky.md | author: watchthelight </wtl> -->
# The night sky, measured

Taken 2026-12-15 by `node scripts/probes/night-sky.mjs 43197 1100x740` on the development machine
(Windows 11 build 26200, display at 150 percent, WebView2 with Skia Graphite on D3D11), in the
debug build with the pages inside (`pnpm -C apps/desktop tauri build --debug --no-bundle`), a
simulated player and no accounts. Nobody touched the machine during the run. An earlier run the
same day was thrown away because the window was moved and resized during it.

The probe sets a place at latitude 40 where the local solar time is about noon for the day
figures and about 1:00 for the night figures, so the real sky at that moment is day or full
night.

| What | Day | Night |
| --- | --- | --- |
| Sky draws in the time watched | 0 in 6 s | 11, one every 6.7 s |
| Page thread per draw | | median 0.1 ms, longest 0.3 ms |
| Maps in, first dark (fetch, inflate, upload, shaders) | | 140 ms |
| Frames over 20 s (`requestAnimationFrame`) | | 3297, median 6.1 ms, none over 1.5 times the median, worst 6.5 ms |
| GPU memory of the GPU process, dedicated | 49.5 MB | 66.1 MB |
| GPU memory of the GPU process, shared | 1.5 MB | 19.4 MB |
| Private memory, GPU process | 111.3 MB | 156.9 MB |
| Private memory, page | 45.0 MB | 39.9 MB |
| 3D engine use by the GPU process | 0 percent | 0.007 percent |

| Stopping | Measured |
| --- | --- |
| Minimized: `document.hidden` | true |
| Minimized: draws in 20 s | 0 |
| Restored: first draw | 297 ms after the restore |
| Reduced motion: draws in 30 s | 1 (the sky's own once-a-minute painting) |
| Forced colours: the canvas | `display: none` |

The 6.1 ms frames are the display's 165 Hz; the sky adds no frames of its own between draws.
The GPU and memory figures come from the Windows performance counters (`GPU Process Memory`,
`GPU Engine`) and `Get-Process` for the copy's own WebView2 processes, found by its own profile
folder.

## The finer maps, ahead of the night

Taken 2026-12-15 by `node scripts/probes/sky-ahead.mjs` on the same machine, same build kind.
Its largest display wants the 16384 map. The first start of a run has an empty map folder and an
empty WebView2 profile, the second the same ones again. The times come from the shell's own log
(`revealed_ms` of the startup line, and the `orca::sky` lines), counted from launch.

Three designs were measured in turn the same day.

1. The map for the largest display only, fetched in the background, the window not waiting:
   first start, window at 1013 ms, 16384 map on disk at 3891 ms, after the window. Second
   start, kept map checked at 329 ms, window at 1245 ms.
2. The same, with the map as a step of the loading window: first start, map on disk at 3323 ms
   and the window at 3323 ms, after it. Second start, 272 ms and 1156 ms.
3. Every level up to the largest display's, fetched side by side at normal priority, the page
   holding only the one its window needs (what the program does now). Two runs:

| Start | Window shown | 8192 map on disk | 16384 map on disk |
| --- | --- | --- | --- |
| Run a, first | 8747 ms | 4641 ms | 8747 ms |
| Run a, second | 913 ms | 235 ms | 260 ms |
| Run b, first | 9233 ms | 1591 ms | 9257 ms |
| Run b, second | 955 ms | 282 ms | 306 ms |

In run b the 16384 map came 24 ms after the nine seconds (`FIRST_START_WAIT`), so the window
came up without it and it was on disk a moment later. The 8192 map, the one a 1100 by 740 window
at 100 or 150 percent needs, was on disk long before the window in all four starts.

The line to the service varies from one try to the next: `curl` took 2.2 to 2.8 s for the 16384
file (22 to 27 MB/s), and the same request from the shell's own code, run as a test, took 0.8 s
of body for the 8192 file at 22.7 MB/s in one try and 3.1 s in all in another seconds later.
In the program the 8192 map took 3.7 s with the fetch in the thread's background mode, and 4.0
and 4.3 s in the next two starts at normal priority, so the line, not that mode, looks like the
cause. The fetch stays at normal priority because the loading window waits for it.

In the page, at night, 1100 by 740 at 100 percent, design 3: the page had the 8192 map
218 ms and 221 ms after it asked in the two first starts, and the fade took
2001 ms and 2004 ms. The fade is `--t-sky` (2000 ms).

## Holding the finer map

Taken 2026-12-15 by `node scripts/probes/night-sky.mjs 43197 <size>` with `ORCA_DEV_SKY_DIR` on a
folder holding both maps, design 3, nobody at the machine. The day column is 6 s after the page
was put at noon; the page asks for its map when it gets its size, whatever the hour, so the day
figures include reading it.

| Window | Map held | Draw, median / longest | Draws | Frames over 20 s: over 1.5 times the median, worst | Private memory, page, day / night | GPU process, private, night |
| --- | --- | --- | --- | --- | --- | --- |
| 800 by 500 | none | 0.1 / 0.2 ms | one every 8.6 s | 0, 6.3 ms | 90.8 / 44.3 MB | 134 MB |
| 1100 by 740 | 8192 | 0.1 / 0.2 ms | one every 6.5 s | 0, 6.3 ms | 119.6 / 59.6 MB | 233.1 MB |
| 2400 by 1300 | 16384 | 0.1 / 0.4 ms | one every 1.2 s | 0, 8 ms | 262.8 / 110.6 MB | 342.3 MB |

The same probe on design 2, where the page held the 16384 map at every size: at 1100 by 740 the
draw took a median 4.9 ms and at most 12.7 ms, the sky drew every 1.7 s, 7 frames ran over 1.5
times the median (worst 24.2 ms), and the page held 117.7 MB at night. That is what moved the
page to hold only the level its window needs.

The page's memory by day is taken a few seconds after the start and is higher than at night in
every run, the 800 by 500 one too, which reads no map: memory of the start that is freed later.
The night figures are taken about a minute later.

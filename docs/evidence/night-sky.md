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

## The finer map, ahead of the night

Taken 2026-12-15 by `node scripts/probes/sky-ahead.mjs` on the same machine, same build kind.
Its largest display wants the 16384 map (60.8 MB). The first start has an empty map folder and an
empty WebView2 profile, the second the same ones again. The times come from the shell's own log
(`revealed_ms` of the startup line, and the `orca::sky` line), counted from launch.

Before the loading window waited for the map:

| Start | Window shown | Map on disk | Before the window? |
| --- | --- | --- | --- |
| First, nothing on disk | 1013 ms | 3891 ms (fetched) | no |
| Second, same folder | 1245 ms | 329 ms (kept from before, checked) | yes |

The line was the limit: `curl` took 2.2 and 2.8 s for the same file from the same address (22
to 27 MB/s), longer than the window took to appear.

With the map as a step of the loading window (`sky` in `startup.rs`), same probe, same day:

| Start | Window shown | Map on disk | Before the window? |
| --- | --- | --- | --- |
| First, nothing on disk | 3323 ms | 3323 ms (fetched) | yes, the reveal follows it |
| Second, same folder | 1156 ms | 272 ms (kept from before, checked) | yes |

A first start now loads for about as long as the download takes. Later starts are as before.

In the page, at night, with a 1100 by 740 window at 100 percent. In the first start the page was
put at night and loaded again after the map was on disk; the second start was at night from the
beginning. The first column is from the run before the change, the second from the run after.

| What | Before, first / second start | After, first / second start |
| --- | --- | --- |
| Page has the map (`sky_map`, read and hash checked) | 702 / 729 ms after the page asked | 669 / 666 ms |
| Fade-in of the map, start to end | 2005 / 2011 ms | 2013 / 2006 ms |

The fade is `--t-sky` (2000 ms).

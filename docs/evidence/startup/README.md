<!-- <wtl> project: orca | file: docs/evidence/startup/README.md | author: watchthelight </wtl> -->

# Startup captures of the first shell build

Taken on 2026-12-11 with `scripts/probes/window-capture.ps1`. The times inside the files are UTC.
Every number below is copied from the file named next to it.

These pictures show the first look of the loading window and of the screen behind it. The owner
rejected that look the same day ([design-intervention.md](../../prompts/design-intervention.md)).
They are kept as the starting point of the visual correction, not as the design.

## Machine and programs

- Windows 11 Pro build 26200, Intel Core Ultra 9 275HX, 24 logical processors, 31.4 GB of memory,
  WebView2 runtime version 159.0.4402.55. The display was 1920 by 1080 at 100 percent, with other
  programs open.
- `target/release/orca.exe`, 4,903,424 bytes, from `pnpm -C apps/desktop tauri build --no-bundle`.
- `target/debug/orca.exe`, 9,854,464 bytes, from
  `pnpm -C apps/desktop tauri build --debug --no-bundle`. The two fault switches only exist in
  this debug program.

## Files

| File | Program and options | What it holds |
| --- | --- | --- |
| `normal.json`, `loading.png`, `main-window.png` | release, `-DurationMs 2500 -Inspect` | one ordinary start; the pictures are its frames at 625 ms and 1156 ms |
| `stall.json`, `stalled.png` | debug, `-Set ORCA_DEV_HOLD_INTERFACE=1 -DurationMs 12000 -Inspect -Press "Close ORCA"` | the notice after ten seconds without a ready interface, closed with its button |
| `fail.json`, `failed.png` | debug, `-Set ORCA_DEV_FAIL_MAIN=1 -DurationMs 2500 -Inspect -Press "Close ORCA"` | the notice when the main window cannot be opened, closed with its button |
| `fail-closed.json` | debug, `-Set ORCA_DEV_FAIL_MAIN=1 -DurationMs 2500 -NoPictures` | the same failure, loading window closed the way a person closes a window |
| `hold-closed.json` | debug, `-Set ORCA_DEV_HOLD_INTERFACE=1 -DurationMs 3000 -NoPictures` | loading window closed before the main window exists |
| `starts-timed.json` | release, `-DurationMs 2200 -NoPictures -Runs 10` | ten starts, watched without taking pictures |
| `starts-pictured.json` | release, `-DurationMs 2200 -Runs 10` | ten starts with pictures, which is what tells when a window first showed content |
| `idle.json` | release, `-DurationMs 2500 -NoPictures -IdleSeconds 30 -Runs 3` | memory and processor time of the process tree over 30 seconds, three times |

`idle.json` was written before the probe wrote plain ASCII with line feeds. Its byte order mark and
carriage returns were removed afterwards. No value in it was touched.

## What the files say

Times are milliseconds: median, then lowest to highest.

| Measured | Value | File |
| --- | --- | --- |
| Loading window on screen | 29.8 (27.8 to 60) | `starts-timed.json` |
| Loading window shows content | 375.2 (364.6 to 413.5) | `starts-pictured.json` |
| Main window on screen | 981.4 (954 to 1013.9) | `starts-timed.json` |
| Main window shows content | 1008.2 (991.1 to 1023) | `starts-pictured.json` |
| Program's own clock: shell started | 241 (235 to 263) | `starts-timed.json` |
| Program's own clock: loading window drawn | 350 (328 to 382) | `starts-timed.json` |
| Program's own clock: interface ready | 429 (410 to 467) | `starts-timed.json` |
| Program's own clock: main window shown | 956 (930 to 990) | `starts-timed.json` |
| Idle, processes in the tree | 7 in each run | `idle.json` |
| Idle, private memory of the tree | 189.4 MB (186 to 191.2) | `idle.json` |
| Idle, working sets added up | 363.5 MB (363.2 to 363.8) | `idle.json` |
| Idle, processor time | 0.2 percent of one core (0.1 to 0.31) | `idle.json` |

Exit codes: 0 after the stall notice was closed with its button (`stall.json`), 1 after the
failure notice was closed with its button (`fail.json`), 1 after the failed start was closed by
hand (`fail-closed.json`), 0 when the loading window was closed by hand before the main window
existed (`hold-closed.json`).

## Reading these numbers

- The probe's clock starts just before it creates the process. The program's own clock starts at
  the first line of `main`. The probe therefore reads later for the same moment.
- Pictures come from `PrintWindow`. They hold what the window drew and leave out the rounded
  corners and the shadow the compositor adds on screen.
- Working sets overlap where processes share pages, so their sum counts those pages more than
  once. Private memory does not.
- Six of the seven processes are the WebView2 runtime's own. The screen behind the loading window
  held three short lists and nothing else when this was measured.

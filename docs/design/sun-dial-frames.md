<!-- <wtl> project: orca | file: docs/design/sun-dial-frames.md | author: watchthelight </wtl> -->
# Where the sun dial's frames go

The dial (docs/design/sun-dial.md) did not feel smooth in the real program. This is where the
smoothness was lost, measured in the real program on a computer with a graphics card, what was
changed for it, and what is left. Taken on 2026-12-14.

## How it was measured

Two scripts, both new:

- `scripts/motion/dial-profile.mjs` drives the page of a debug build through its debugging
  port and records the browser's own trace of every one of its processes while the dial does
  one thing. It also asks the browser what draws (`gpu`), turns the sun with a hand that
  trembles (`hand`), checks that the sky's colours arrive at the elements that draw with them
  (`reach`) and takes pictures (`look`).
- `scripts/motion/dial-frames.mjs` counts from those traces.

Unlike `scripts/motion/sun-dial.mjs`, the profiler reads nothing from the page while it
records. The older driver asks the page for rectangles on every frame, which makes the page
lay out on every frame, so its frame times are partly its own.

The program: a debug build with the pages inside (`tauri build --debug --no-bundle`), the
simulated player, the design laboratory's home screen, window 1100 by 740. WebView2
159.0.4402.55. The computer: Windows 11 build 26200 on mains power, an NVIDIA GeForce RTX
5070 Laptop GPU (driver 32.0.16.1742) and Intel graphics, three displays: 2560 by 1600 at
165 Hz and 150 percent, 1920 by 1080 at 60 Hz which is the main display, and a second 1920
by 1080 at 60 Hz. The window stood on the 165 Hz display in every run. The pointer of every
run is the page's own, sent through the port: one position for every frame the page draws.

"Before" is 1.9.0, commit 9b835f4, in three runs: the first with a browser profile that had
never drawn anything (a), a second in the same session (b), a third after the program was
started again (c). "After" is commit ce5cb3f. Two more runs of the same changes on 9b835f4
came out alike and are named where they add something.

Two counts are given for frames. "Shown" is what the browser's display stage put out
(`Display::FrameDisplayed`). "New pictures" is how many of those had a new drawing from the
page in them (`ActivateLayerTree`). For motion that script drives, the second is the one a
person sees: a frame that is shown with the old drawing in it is a stutter all the same.

## What draws

Passed live: the graphics card draws everything. From `dial-profile.mjs gpu`, which asks the
browser itself (`SystemInfo.getInfo`):

- compositing: enabled. Rasterization: enabled, on several threads. Canvas: enabled. WebGL,
  WebGPU and video decoding: enabled.
- The renderer is "ANGLE (NVIDIA, NVIDIA GeForce RTX 5070 Laptop GPU, Direct3D11)", the
  drawing library is Skia Graphite on Dawn on Direct3D 11, the graphics run in their own
  process and the window is put together through DirectComposition.
- Nothing fell back to software, so there was nothing to fix here.

The 1.9.0 that the owner runs (not a debug build, so it has no port to ask through) has a
graphics process of its own that holds memory on the NVIDIA card. That was read by hand from
Windows' process list and its counters for graphics memory, not by a script.

The test machine of docs/design/sun-dial.md has no graphics card and draws in software. Its
numbers in that note are that machine's and say little about a computer with a card.

## The frame rate

Left to itself the browser draws 60 frames a second on the 165 Hz display: the time between
two frames it
offers the page is 16.7 ms (`refreshMs` of `dial-profile.mjs`, the median of 120), and its
compositor's own interval is 16667 microseconds (`Scheduler::BeginFrame` in the traces). 60 Hz
is the rate of the main display. Windows' own compositor reports 165 Hz
(`DwmGetCompositionTimingInfo`, asked by hand). So the browser takes its rate from the main
display and not from the display its window is on, and a 165 Hz display that is not the main
one gets 60 pictures a second, each shown for two or three of its refreshes in turn.

Since commit 2b98e8c the shell adds `--enable-features=UseCompositorClockVSyncInterval` to
the browser's arguments (`BROWSER_ARGUMENTS`), on the owner's word of 2026-12-14. With it the
browser takes its interval from Windows' compositor: 6.06 ms, 165 Hz, on the same display
(`refreshMs` 6.1 and `Scheduler::BeginFrame` in the traces of two runs of a debug build of
that commit, with the argument read on the browser process's command line). "At 165 frames a
second", below, has those runs. A first try with a throwaway build gave the same interval
and 744 frames of 748 in the drag.

The switch is one of the browser's own features. Its name was found in the runtime's own
files, and Microsoft's list of WebView2 browser flags does not have it (the source of that
page, read on 2026-12-14). If a later runtime drops it, the rate falls back to the main
display's and nothing else changes: `dial-profile.mjs <port> <folder> idle` shows the rate.
The network records were taken again with it (docs/evidence/network). Not tested: the switch
with a 165 Hz display as the main one, on a computer with one display, on battery, in a
release build, on Windows 10, and over a longer time.

## What every frame cost before

At 60 frames a second the budget is 16.7 ms. The page's main thread took this much of it
per frame (`dial-frames.mjs`, `mainThread.perFrameMs`, run c):

| What moves | Median | 95th | Worst | Of which style |
| --- | --- | --- | --- | --- |
| Opening | 1.30 ms | 1.78 | 1.88 | 0.50 |
| Closing | 1.27 ms | 1.56 | 1.56 | 0.46 |
| Sun turned 1.25 times round in 4 s | 2.56 ms | 4.57 | 47.3 | 1.66 |
| An hour and a half through dusk in 4 s | 2.36 ms | 2.91 | 9.01 | 1.53 |
| Thrown: a third of the ring in 600 ms | 2.27 ms | 2.84 | 4.10 | 1.46 |

Raster tasks ran about 0.02 ms each and the graphics process drew and presented a frame in
0.1 to 0.2 ms. So a steady frame was cheap, and what was lost was lost in single long frames
and in what the frames were made of:

1. **Every frame of a drag worked out the style of every element of the page.** The sky sets
   ten custom properties on the root for each frame the sun moves. All were registered as
   inherited, and the gradient was itself an inherited variable on the body, so all 270
   elements got a new style 60 times a second (`styleRecalcs.elements`: median 270). That was
   two thirds of the frame's cost, and 270 thrown-away styles a frame for the garbage
   collector.
2. **A garbage collection in the middle of the drag**, once in each of the three runs: 23.9,
   23.1 and 43.6 ms (`MajorGC` in the traces), each time inside the style work of a pointer
   move. The picture came 40 to 67 ms after the one before.
3. **The pointer handler read layout.** `angleAt` asked for the face's rectangle on every
   move, after the move before it had changed the styles, so the page worked out its styles
   a second time in the frame: 36 to 57 times in a drag, 36 to 86 ms together
   (`forcedStyleAndLayout`).
4. **The first time, the graphics card's programs are compiled.** With a browser profile that
   had never drawn the panel, the first opening lost 11 of 51 pictures and stood for 204 ms:
   one flush in the graphics process took 216.9 ms. The first time through the night the
   same process took 24 and 49 ms. None of it came back after the program was started again
   with the same profile (run c), because the browser keeps the compiled programs on disk.
5. **The foreground's change at dusk and dawn** styles every element once and then for the
   150 ms the inks cross: 10 to 17 ms in one frame, before.
6. **The sun was put under the pointer on the frame the pointer moved**, one to one, so every
   tremble of the hand was in the sun and in the sky.

## What was changed

Nothing of the design: the pictures of 1.9.0 and of the changed build with the sky held at
seven times of day, panel shut and open, are the same point for point (14 pictures of 1650 by
1110, `dial-profile.mjs look`, compared with Pillow's `ImageChops.difference`: no point
differs).

- The sky's custom properties are not inherited any more (`styles/tokens.css`). The body
  takes them from the root by name and draws the gradient with them in its own background,
  and the three elements that draw with the others take them down a short chain
  (`styles/base.css`, `chrome/Frame.svelte`, `chrome/Stars.svelte`, `pod/Backdrop.svelte`).
  `dial-profile.mjs reach` checks the chain: 21 of 21 values arrive, and none is the value
  it starts with.
- The face's place is read once when a press begins (`measure` in `chrome/Sundial.svelte`),
  and again only while the panel is still opening.
- The mark that a hand is on the sun is written once, not on every move (`lib/livesky.ts`).
- The sun follows the hand instead of being put under it (below).

## After

The same runs on commit ce5cb3f, 60 frames a second on the 165 Hz display
(`dial-frames.mjs`). "Before" gives the three runs a, b and c.

| Sun turned 1.25 times round in 4 s | Before | After |
| --- | --- | --- |
| New pictures missed | 8, 1, 3 | 0 |
| Longest time between two new pictures | 66.9, 40.3, 61.0 ms | 18.8 ms |
| Longest task on the main thread | 31.8, 29.0, 47.4 ms | 8.3 ms |
| Main thread per frame, median | 2.56 ms (c) | 1.25 ms |
| Of which style | 1.66 ms (c) | 0.39 ms |
| Elements styled per frame, median | 270 | 11 |
| Style worked out twice in a frame | 57, 57, 36 times | 0 |
| Garbage collection in a frame | 23.9, 23.1, 43.6 ms | none |

The two earlier runs of the same changes: 0 missed in both, longest task 5.0 and 4.4 ms.

| | Before | After |
| --- | --- | --- |
| Dusk, longest task | 18.1, 13.2, 19.9 ms | 5.0 ms |
| Dusk, main thread per frame, median | 2.36 ms (c) | 1.23 ms |
| Thrown, longest task | 13.0, 24.3, 5.2 ms | 3.4 ms |
| Thrown, new pictures missed | 0, 1, 0 | 0 |
| Opening, new pictures missed | 11, 0, 0 | 0 |
| Opening, main thread per frame, median | 1.30 ms (c) | 1.37 ms |
| Closing, new pictures missed | 0, 0, 0 | 0 |

The dusk run counts one frame without a new picture, before and after. After, it is at the
very start, where the eased hand moves the sun by less than can be drawn: the page ran on
time in that frame and had nothing to paint.

### At 165 frames a second

Two runs, g and h, of a debug build of commit 2b98e8c on the same display
(`dial-profile.mjs gpu idle open close drag dusk throw hand reach`, then `dial-frames.mjs`).
The interval is 6.06 ms in every trace. A frame "shown" is one the browser put on the
display, with or without a new picture from the page.

| | g | h |
| --- | --- | --- |
| Drag, frames shown of those possible | 747 of 747 | 749 of 749 |
| Drag, longest time between two frames shown | 6.4 ms | 6.2 ms |
| Drag, new pictures missed | 3 | 4 |
| Drag, longest time between two new pictures | 21.2 ms | 24.4 ms |
| Drag, main thread per frame, median | 0.96 ms | 0.90 ms |
| Drag, the same at the 95th of a hundred | 2.71 ms | 2.61 ms |
| Drag, longest task | 16.2 ms | 21.2 ms |
| Dusk, frames shown of those possible | 681 of 681 | 681 of 681 |
| Dusk, times a frame was shown one interval late | 3 | 1 |
| Dusk, new pictures missed | 3 | 3 |
| Dusk, longest task | 5.9 ms | 5.0 ms |
| Thrown, new pictures missed | 2 | 0 |
| Thrown, longest task | 10.5 ms | 5.0 ms |
| Opening, frames shown, new pictures missed | 111 of 111, 0 | 110 of 110, 0 |
| Opening, main thread per frame, median | 0.97 ms | 0.90 ms |
| Closing, frames shown, new pictures missed | 78 of 78, 0 | 78 of 78, 0 |

The same drag had 271 frames at 60 a second. Each drag has one frame with a garbage
collection in it, of 14.6 ms in g and 17.1 ms in h (`MajorGC` in the traces): two and three
of the missed pictures. The other one of each drag is in its first 25 ms and was not looked
into. One of the two in the thrown run g is a collection of 7.8 ms. The late frames of the
dusk runs were not looked into.

The trembling hand at this rate: the hand is rough by 3.5 to 3.8 px and the sun by 0.16 px
in the slow turn and 0.36 and 0.30 px in the fast one, it runs 83 ms behind, and the sky
changed in every frame in which the sun moved (483 of 483 and 406 of 406 in g, 482 of 482
and 411 of 411 in h). The sky's colours reach 21 of 21 readers (`reach`), and the card draws
everything as before (`gpu`).

What is left:

- A frame in every 20 or so of a long drag still styles all 270 elements: the 150 ms in which
  the foreground's inks cross after the sky went dark or light. The inks are used by
  everything, so they are inherited by right. Such frames are the dearest of the drag now:
3.1 ms at the 95th of a hundred and 3.5 at the worst.
- The garbage collector is not gone, it has less to do. No collection fell into a frame in
  the three runs at 60 frames a second. At 165, with almost three times the frames in the
  same four seconds, one does in each drag: 14.6 and 17.1 ms.
- The compile of the graphics card's programs on the very first use of a browser profile is
  not touched: 204 ms once, at the first opening after an install.
- The 165 frames a second rest on a switch of the browser that Microsoft does not list
  (above).

## The sun follows the hand

The owner asked for a drag that is less twitchy. The sun is not put under the pointer any
more. On every frame it goes part of the way to where the hand has it (`follow` in
`lib/dial.ts`): what lies between them falls to about a third in `FOLLOW_S`, 0.08 s, and the
same way is gone in two short frames as in one long one, so it is the same at 60 and at 165
frames a second. A hand nearer the middle than the ring turns the sun further for the same
travel, and the sun takes its time over it in the same measure, up to four times (`slowAt`).
The sky is still set on every frame the sun moves, from where the sun is. Let go, the sun
keeps the speed it had and runs on as before, or goes the rest of the way to where the hand
left it. A press takes it again at any moment. With less motion asked for, the sun is where
the hand is, as it was.

Measured with a hand that trembles (`dial-profile.mjs hand`): an even turn with every report
of the pointer up to 2.5 pixels off it, on the grid of the display's pixels. "Rough" is how
much the travel of one frame differs from that of the frame before, as a root mean square,
in pixels along the ring: 0 is an even turn.

| | Quarter of the ring in 2 s (83 px/s) | Half the ring in 1.3 s (256 px/s) |
| --- | --- | --- |
| The hand, rough | 3.6 px | 3.2 px |
| The sun before, rough | 3.6 px | 3.1 px |
| The sun after, rough | 0.44 px | 0.40 px |
| Frames the sun went backward, before | 34 of 123 | 2 of 81 |
| Frames the sun went backward, after | 1 | 1 |
| The sun behind the hand, after | 7.5 px, 90 ms | 22.8 px, 89 ms |
| Frames the sun moved, and the sky changed in | 165, 165 | 148, 148 |

So an eighth of the hand's tremble reaches the sun, the sky changes on every frame the sun
moves, and the price is a sun that is about 90 ms behind a moving hand.

Not tested: a hand on a real mouse. Whether it feels right is the owner's to say, and
`FOLLOW_S` is the one number to turn: smaller is tighter and rougher.

## Every property that moves

Read from `chrome/Sundial.svelte` and the styles, with what the traces show it costs.

| What | Property | Per frame |
| --- | --- | --- |
| Plate and face growing | `transform: scale`, `opacity` | compositor only |
| Sun's place and size | `translate`, `scale` | compositor only |
| Marks, read-out and halo coming up | `opacity` | compositor only |
| Plate's and button's corners | `border-radius` | paint, the panel's rectangle only, 0.33 ms |
| Sun's colour while opening | `color` | paint, the sun only |
| Sky under a hand | the body's gradient | paint and present of the whole window, 0.08 ms of painting on the main thread, the rest on the graphics card |
| Stars | `opacity` of 150 circles in one picture | paint, only while the stars come out or go |
| Clock | text | layout of 13 objects, 0.1 ms |
| Panel over a moving sky at night | `backdrop-filter` | drawn again by the graphics card with the sky under it |

No layout runs in the opening and closing. All of these are driven by script, one spring and
one frame callback: `--p` for the panel, the sun's place and the sky's colours. The transform
and opacity work is the compositor's, but the number that drives it comes from the main
thread on every frame, 1.3 ms of it for the opening and for the drag. It was left there. A
spring that can be bent at any moment and a sky worked out from the sun's place are not what
the compositor can run by itself, and at 1.3 ms of a 16.7 ms frame (6.06 ms at 165 Hz) the
main thread is not what drops frames once the long tasks are gone.

## Verdict

The hitching was not the hardware and not a missing graphics card: everything is drawn by
the card. It was choices in the page: inherited variables that restyled the whole document
on every frame of a drag and fed a garbage collection of 23 to 44 ms once a drag, a layout
read in the pointer handler, and a sun tied one to one to a hand. Those are changed, inside
Tauri and WebView2, and the drag now misses no picture at 60 frames a second in three runs.

Two things are the browser's and not the page's. It compiles the card's programs the first
time, once per browser profile. And it drew 60 frames a second on a fast display that is
not the main one. One of its own switches, now among the shell's arguments, lifts that to
165: in two runs every frame of the display is shown during a drag, the page's work is a
sixth of the shorter frame at the median, and one garbage collection of 15 to 17 ms falls
into a drag of four seconds. Nothing measured here is a ceiling that
another way of drawing would be needed to get over.

Not tested: the window on the 60 Hz main display, a computer with one display, battery
power, a Pod screen with a cover behind it, a hand on a real mouse, and the switch in a
release build or on Windows 10.

The traces are not in the repository: a trace names every process and path of the computer
it was taken on.

## The first opening (2026-12-15)

Cause 4 above was left as it was found: on a browser profile that had never drawn the panel,
the first opening stood still. The design review of 2.2.0 asked for it to be traced (finding
16). It was, on the branch of that review's changes, a debug build on the development pages,
WebView2 159, Windows 11, the RTX 5070 through Direct3D 11.

Every cold run starts the program with a new, empty folder for the browser's profile
(`WEBVIEW2_USER_DATA_FOLDER`), waits four seconds, and records the opening with
`dial-profile.mjs open` and the trace categories named in `dial-pipelines.mjs`. A warm run
starts the program again on the folder of a cold run. `dial-frames.mjs` counts the pictures
and `dial-pipelines.mjs` lists what the graphics process built.

### What it was

The browser draws with Skia's Graphite on Dawn. A way of drawing that was never used before
needs a render pipeline: shaders are written, Direct3D's compiler compiles them on a worker
thread, and the main thread of the graphics process waits. In the cold opening it built 25 and
23 pipelines (runs a and b), and three of them made one task of 142.4 and 143.8 ms:

| Pipeline, as Skia labels it | Built in (a, b) | What draws it |
| --- | --- | --- |
| `AnalyticRRectRenderStep + SweepGradientBuffer + sRGB+Gamut+sRGB + Dither` | 125.2, 125.9 ms | The ring: `conic-gradient(in oklab, ...)` of 73 colours in a round box |
| `AnalyticRRectRenderStep + RadialGradient4 + Dither` | 96.7, 97.6 ms | The ring's `mask: radial-gradient(...)` |
| `CoverBoundsRenderStep + SweepGradientBuffer + sRGB+Gamut+sRGB + Dither` | 76.7, 76.2 ms | The same gradient, drawn into the masked layer |

The three are compiled side by side, so the wait is as long as the longest. Nothing of it is
the page's: its main thread's longest task in those openings was 2.0 ms.

### What was changed

The ring is a picture now. `paintRing` in `lib/dial.ts` paints it into a canvas that stays
with the processor, once when the dial is made and again when the day or the display's scale
changes, and the browser draws it as it draws any picture. It is painted the way the style
sheet drew it: the same 73 colours with the colours between them mixed in Oklab, the middle
taken out by the same radial mask, and the rim thinned out over one device pixel by the
square of the distance, which is what rounding the gradient and its mask alike came to.

### Before and after

| First opening on a new profile | Before (a, b) | After (2, 3) |
| --- | --- | --- |
| Frame interval of the display the window was on | 6.94 ms | 6.06 ms |
| New pictures missed, of those possible | 28 of 109, 28 of 109 | 16 of 110, 15 of 110 |
| Longest time between two new pictures | 140.3, 139.1 ms | 27.0, 27.0 ms |
| Longest task of the graphics process | 142.4, 143.8 ms | 28.8, 28.6 ms |
| Tasks of the graphics process over 5 ms, together | 242.1, 238.5 ms | 135.4, 147.9 ms |
| Pipelines built, time on worker threads | 25 in 445.6 ms, 23 in 448.2 ms | 23 in 164.5 ms, 20 in 161.8 ms |
| Page's main thread, longest task | 2.0, 1.9 ms | 1.8, 2.2 ms |

The window came up on a display of 144 frames a second in the runs before and on one of 165
in the runs after, so the counts of missed pictures are not on one scale: a stall of 27 ms is
four frames at 144 and five at 165. The times are.

A warm run, before and after: 0 pictures missed (of 96 and of 110), longest time between two
7.7 and 7.1 ms.

What is left in a cold opening is seven or eight tasks of 6 to 29 ms, from about twenty
pipelines of 2 to 22 ms each: the luminance mask of the sun's crescent, the masks' blends, two
blurs, the fills of the marks, and the ring's picture under the panel's rounded clip (19 to 25
ms near 400 ms, which the picture brought with it). No single one stands out. They could be
built ahead by opening the panel once unseen while the program idles after its start. That was
not done: it is machinery of its own, and the owner has not asked for it.

### The same picture

`dial-profile.mjs look`, before the change and after, at the display's own scale and with
`DIAL_LOOK_SCALE` at 1.5 and 2: seven times of day, panel shut and open, 14 pictures each,
compared with Pillow's `ImageChops.difference`.

| Scale | Pictures | Largest difference in any point, of 255 levels |
| --- | --- | --- |
| 1 (1100 by 740) | 7 shut, 7 open | shut: none. Open: 2 |
| 1.5 (1650 by 1110) | 7 shut, 7 open | 2, in the better of two takes |
| 2 (2200 by 1480) | 7 shut, 7 open | 2, in the better of two takes |

The gradient was dithered and the picture is not, which is the 1 and 2 levels.

At the two larger scales the pictures after the change were taken twice, because a take is
not steady there: in each take one to two of the 14 pictures differed from the picture before
by more, 3 levels round the button's sun or 10 to 23 levels over most of the sky, in a
different picture each time, one of them a picture of the shut panel, where no ring is drawn.
The two takes of the same build differed from each other in the same way (3 levels in one
picture, 23 in another). The sky is caught while it settles after the scale is set. Every one
of the 28 pictures matched the picture before to within 2 levels in at least one take.

### Turning the sun afterwards

Three runs of `dial-profile.mjs drag` on a profile that had drawn the whole day before, at 165
frames a second, after the change: 742 of 746, 746 of 748 and 748 of 748 frames shown; 7, 6
and 4 new pictures missed; the longest time between two 33.2, 32.0 and 23.5 ms. Each run has
one full garbage collection in a frame, of 26.1 ms in the first and 16.3 ms in the third, as
the runs g and h above had (14.6 and 17.1 ms, with 3 and 4 pictures missed). The graphics
process's longest task was under 2 ms. The page's main thread took 0.83 ms a frame at the
median; it was 0.92 ms before the arithmetic for the small text (docs/design/live-sky.md) was
made to halve its way to the answer, which it now does on every frame the sun moves.

The first drag on a profile that had only opened the panel missed 23 pictures, with a longest
time between two of 49.6 ms: the night's and the dusk's own programs are built the first time
the sun goes through them, as cause 4 says. That is not changed.

On the way there: a ring stroked on the canvas differed by up to 77 levels at both edges and 8
in the band; with the colours between mixed in Oklab and the style sheet's own mask, by up to
48 at the rim alone; with the rim smoothed by distance, as a round corner is, about the same.
The square of that was the match.

## Every small stall (2026-12-15)

The owner, after the first opening was traced: "Yes, all stutters should be removed". Three
were left: about twenty smaller programs of the graphics card built on the first opening, more
of them on the first turn through dusk and night, and a pause of the garbage collector once in
every long turn. A fourth came with the night sky of real stars (docs/design/milky-way.md).

All of it was measured in the debug shell on the built pages, served by
`scripts/e2e/serve-bundle.mjs` under the release's policy, in a window of 1100 by 740 on the
display at 165 frames a second (6.06 ms a frame). Traces: `scripts/motion/dial-profile.mjs`.
Frames: `scripts/motion/dial-frames.mjs`. Programs built: `scripts/motion/dial-pipelines.mjs`.
Style runs and collections: `scripts/motion/dial-collections.py`. A cold run has a new browser
profile, a warm one a profile that has drawn everything before.

### The rehearsal

The browser builds a program for the graphics card the first time something is drawn in a new
way, and keeps it. So the dial draws everything once before anyone asks: a second dial,
mounted inside the real one a moment after the page has come to rest
(`chrome/Sundial.svelte`, `rehearse`), all but clear (opacity 0.001, in a layer of its own, so
it is drawn in full and composed to nothing) and inert. It goes the way open and shut in 96
steps on a solid ground and on glass, crosses between the two in 24, turns the sun once round
the day, and shows its hover, its cover and its two buttons. `lib/rehearsal.ts` walks the
style sheet's own transitions through fixed steps, so every stage of a fade is drawn. It
waits for a page that is visible and still, gives way to a hand at once, and runs again when
the display's scale changes.

It is not seen: `scripts/motion/dial-unseen.mjs` took 53 and 58 pictures of the window while
it worked, and 0 differ from the picture after, byte for byte. (With the unseen dial before
the button in the page, the button's icon was drawn 19 levels differently at its edges while
it worked: the button was then drawn over a layer of its own. It stands after the button.)

One thing was in the way: a canvas clips what is outside it, and that clip cost a program of
its own, 17 to 22 ms, on the frame the panel reached its full size. The ring's canvas draws
nothing outside itself, so it clips nothing now (`overflow: visible`).

Cold profile, one run each:

| | before (development pages) | after (built pages, with the night sky) |
| --- | --- | --- |
| Opening: programs built | 22, 162 ms in all | 0 |
| Opening: pictures missed | 12 of 110 | 0 of 110 |
| Closing: programs built | 1, 7.3 ms | 0 |
| Turn of the sun: programs built | 9, 143 ms in all | 3, 1.3 ms in all |
| Dusk and throw: programs built | not counted apart | 0 and 0 |

### What is cleared away

The pause in a turn was the browser's collector clearing its own heap of styles, 14 to 28 ms
in one frame. What filled it: every element of the page got a new style on a quarter of the
frames of a turn. The sky sets two inherited values on the root in small steps with the sun
(how firm the soft foreground is, how strong the row tints are), and the root crossed to each
new value, and to each new foreground, over 150 ms: 25 frames of the whole page for every
step.

- Under a hand the root crosses nothing (`styles/base.css`). The sky still turns at the
  horizon over 150 ms, drawn frame for frame, and the foreground changes in one step in the
  middle of that turn (`wear` in `lib/livesky.ts`), where it changed over 150 ms before.
  Without a hand nothing is different.
- The firmness goes in steps of 8 percent, rounded up (`FIRM_STEP` in `lib/sky.ts`): fewer
  steps, and the small text is up to 7 percent nearer the strong foreground than it has to be.
- The arithmetic for the small text makes no arrays any more (`lib/sky.ts`).

Warm profile, three cases (turn, dusk, throw):

| | before, one run | after, three runs |
| --- | --- | --- |
| Full collections in a frame | 24.2; 12.8, 16.3 and 6.1; 27.5 ms | 1.4 to 2.8 ms, 9 of 9 cases |
| Style runs over the whole page | 196, 204, 83 | 82 to 84, 38 to 40, 44 to 45 |
| Longest task of the page's thread | 28.5, 19.4, 27.6 ms | 2.9 to 4.2 ms |
| Pictures missed | 5, 11, 6 | 1 to 3, 6 to 8, 1 |

### The night sky under a hand

With the night sky of real stars a throw of the sun through the night missed 121 to 129 of
about 350 pictures, and a turn 17 to 24 of 746, in five runs; the page's thread was held for
40 to 54 ms at a time. The finer map of the Milky Way is cut into tiles, each unpacked on
the page's thread when it comes into view, and under a hand the sky goes round in seconds:
every frame wanted new tiles, about a hundred at once, each out of view again before it was
in.

- While a hand turns the sun no tile is fetched (`fetching` in `lib/nightsky.ts`, set in
  `chrome/Stars.svelte`). The map that ships shows meanwhile, as it does wherever a tile is
  not in yet.
- Two tiles are unpacked at a time, and only tiles that have a place to go.

After, two runs, 25 s after the page loaded: 1 and 0 pictures missed in the turn, 0 and 0 at
dusk, 0 and 0 in the throw; the longest time between two pictures 7.9 to 10.7 ms; the page's
thread held for 2.2 to 3.1 ms at most; collections of 1.0 to 1.4 ms. In the 5 s after a throw
came to rest in the night (`DIAL_DUMP`, counting the page's own frames): 826 frames, the
longest 6.3 ms apart, and the finer map began to fade in 1.2 s after the release.

### The night sky ahead

The night sky made its context, built its shaders and sent its maps to the card on the first
dark frame. It does that now when the dark may come soon (`darkAhead` in `lib/livesky.ts`):
in the rehearsal's quiet moment, and when the pointer comes to the dial. One whole sky is
drawn and cleared in the same task, so the card has built what draws it. If no dark comes it
is let go after five minutes, as after a dark that ended. Not measured before and after on
the real sky. With the context alone made on the first dark frame, that frame held the page's
thread for 13.2 and 14.7 ms in a throw, and for 5.2 ms with the context made ahead.

### What is left

- A turn begun within a few seconds of the start can meet one collection of what the start
  left behind: 14.1, 16.4 and 27.1 ms in 3 of 9 cases begun 7 s after the page loaded. 25 s
  after it, none was over 1.4 ms in 6 of 6.
- The cold run was not taken again after the tiles were held.
- Appearance: the two changes named above (the foreground's one step under a hand, the small
  text's firmness in steps of 8) were not compared picture for picture.

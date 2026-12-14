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

The browser draws 60 frames a second on the 165 Hz display: the time between two frames it
offers the page is 16.7 ms (`refreshMs` of `dial-profile.mjs`, the median of 120), and its
compositor's own interval is 16667 microseconds (`Scheduler::BeginFrame` in the traces). 60 Hz
is the rate of the main display. Windows' own compositor reports 165 Hz
(`DwmGetCompositionTimingInfo`, asked by hand). So the browser takes its rate from the main
display and not from the display its window is on, and a 165 Hz display that is not the main
one gets 60 pictures a second, each shown for two or three of its refreshes in turn.

An experiment, not committed: a build whose shell adds
`--enable-features=UseCompositorClockVSyncInterval` to the browser's arguments. With it the
interval is 6.06 ms, 165 Hz, and the drag of the table below puts out 744 frames of 748
possible, with a median of 1.2 ms of the page's main thread in each (`dial-profile.mjs idle
drag`, `dial-frames.mjs`). The switch is one of the browser's own features and not a
documented one. It changes `BROWSER_ARGUMENTS`, so it wants the owner's word, and the
network records of docs/evidence/network taken again. Not tested: the same switch with a
165 Hz display as the main one, on a computer with one display, on battery, and over a longer
time.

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

What is left:

- A frame in every 20 or so of a long drag still styles all 270 elements: the 150 ms in which
  the foreground's inks cross after the sky went dark or light. The inks are used by
  everything, so they are inherited by right. Such frames are the dearest of the drag now:
3.1 ms at the 95th of a hundred and 3.5 at the worst.
- The garbage collector is not gone, it has less to do. No collection fell into a frame in
  the three runs at 60 frames a second. In the 165 Hz experiment, with almost three times
  the frames in the same four seconds, one of 21 ms did.
- The compile of the graphics card's programs on the very first use of a browser profile is
  not touched: 204 ms once, at the first opening after an install.
- The browser's 60 frames a second on a 165 Hz display that is not the main one (above).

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
time, once per browser profile. And it draws 60 frames a second on a fast display that is
not the main one, which one of its own switches lifts to 165 in the experiment above, with
the page's work at a fifth of the shorter frame. Nothing measured here is a ceiling that
another way of drawing would be needed to get over.

Not tested: the window on the 60 Hz main display, a computer with one display, battery
power, a Pod screen with a cover behind it, and a hand on a real mouse.

The traces are not in the repository: a trace names every process and path of the computer
it was taken on.

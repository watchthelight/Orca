<!-- <wtl> project: orca | file: docs/design/sun-dial.md | author: watchthelight </wtl> -->
# The sun dial

A small button in the title bar, left of the window's own controls, where a switch between
light and dark would sit. Pressed, it grows into a square panel with a ring for the 24 hours of
a day and the sun on it. The sun can be taken with the pointer and turned round the ring, and
the sky behind the whole window follows it on the frame it moves. It is the live sky
(docs/design/live-sky.md) with a hand on it, not a preview of it: what the dial shows is what
the window wears.

Released in 1.9.0.

## What is on it

- The ring: noon at the top, midnight at the bottom, six in the morning on the left and six in
  the evening on the right. It is coloured with the sky of each hour, so the place the sun is
  dragged to shows what it will bring. With a place set in Settings the colours, the shade of
  the night and the two marks for sunrise and sunset are those of today at that place. Without
  one the day is an even one: the sun up at six and down at six.
- The time is set in the face of the headings, not in the mono of 1.8.3's code: a clock in a
  mono read as a terminal, not as a dial.
- The sun, which is the same element as the sun in the button. It becomes a moon below the
  horizon.
- The time and a word for the light (Day, Golden hour, Dusk, Twilight, Night, Dawn).
- Right under the word, one switch between the sky and the cover of the track that plays
  (docs/design/live-sky.md, "The cover as the light"), named by what the next press does:
  "Hide the sky" lets the cover light the window, "Show the sky" takes it away again. It is the same choice
  as "Light the window with the cover" in Settings, and it is there only while a cover could
  light the window; with none, the sky cannot be hidden. While a cover is the light the dial
  says "Behind the cover" and the sun cannot be taken. Until the owner's word of 2026-12-14
  this was two controls, a picture button in the panel's corner and "Show the sky" under the
  time; one switch with a label says plainly which way it goes.
- Under the switch, once the sun was moved off the sky the window would show, a button that
  gives the sun back: "Back to Sunrise", or "Follow the sun" where the live sky is on. In the
  2.0 candidate the switch stood under this button's place, on the six o'clock mark and
  against the ring. Now the switch is the third line, in the middle under the word, and the
  way back is the fourth (case `read`, under Measured).

## Where the sun rests

The static Sunrise is one of the skies of the ramp: the one for a sun 7 degrees up
(`SUNRISE_ELEVATION` in `lib/sky.ts`; `lib/sky.test.ts` holds the six colours equal). So the
sun rests at the minute of the morning when it reaches 7 degrees (`lib/dial.test.ts`), which
on the even day is 06:37 (minute 397, read by the driver below after the sun was given back),
and taking it from there changes no colour. A time set by hand is kept on
the computer (`sky.held`, minutes of the day) until it is given back.

## How it moves

One number, `p`, runs from 0 (the button) to 1 (the panel), and everything is drawn from it:
the panel's ground is a plate that is the button's 32 pixels at rest and 280 open, scaled from
the corner the two share, with its corner radius divided by the scale so that it is 8 pixels
as the button and 12 as the panel at every size between. The face is printed on the plate and
comes up once the plate is large enough to read. The sun travels from the middle of the button
to its place on the ring. `p` is driven by the springs of `lib/motion.ts`: `SPRING_SMOOTH` to
open, `SPRING_SNAPPY` to close, so it leaves faster than it comes. A press while it moves
bends it toward the other end from where it is.

Only `transform` and `opacity` change in the opening. The sky under a hand is the exception to
that rule of docs/design/motion.md: its colours are set for every frame the sun moves, because
a sky that lagged behind the sun is what the dial must not have. The slow fade of the sky is
off for as long as the hand is on the sun (`data-sky-hand`, `styles/base.css`).

The sun is not put under the pointer. It follows the hand, part of the way on every frame
(`follow` in `lib/dial.ts`, `FOLLOW_S`, 0.08 s), so a hand that trembles does not make the sun
and the sky tremble. docs/design/sun-dial-frames.md has what that does to a drag, and where
the dial's frames go in the real program on a computer with a graphics card.

Let go while it moves, the sun runs on and comes to rest (`coast` in `lib/dial.ts`, a speed
that dies away over `COAST_S`, 0.28 s). Put down, it goes the rest of the way to where the
hand left it. Keys: the arrows move it ten minutes, onto the ten
minute marks, Page Up and Page Down an hour, Home to noon, End to midnight, Escape closes the
panel. The panel takes no input and no focus while it is closed.

Open, the button is the panel's corner that closes it. Its ground has the panel's own curve at
the corner the two share, and it is flat at the two corners that lie on the panel's straight
edges, so no sliver of the panel shows between them.

Whoever asked Windows for less motion gets the panel and the sky as cuts.

## The window's own buttons

Next to the dial the title bar had the glyphs of Windows for minimize, maximize and close.
Since 1.9.0 Orca draws the three itself (`ui/Icon.svelte`: `minimize`, `maximize`, `restore`,
`x`), in buttons of 32 pixels with the corner of a row, the size and shape of the dial's own
button. The close button keeps its red under the pointer. This and the clock's face came from
a friend's three notes on a capture of 2026-12-14, and the owner chose them over what was
there.

## Where the ink changes

The page has three sets of foreground colours under the sky: warm and dark, cool and dark
under the blue of the day, pale in the dark (`data-sky`, `styles/tokens.css`). Where the sun
passes from one to the next, the grounds that are the page's own (the panel of the dial, a
button's fill, the washes) ease across over `--t-state`, and the ink on them changes in one
step, halfway. Ink that eased along with its ground passed through the ground's own tone in
the middle: the first recording of a drag in the real program showed the dial's panel and its
text in one grey for several pictures in a row.

## Measured

All of it by `scripts/motion/sun-dial.mjs`, which drives the page through a debugging port
and reads the drawing on every animation frame. On 2026-12-14, on commit 543f07b.

The real program (debug build, pages inside) in the test machine, WebView2 158.0.4370.61 as
the port's `/json/version` gives it, window 1100 by 740 at 150 percent. That machine has no
graphics card: its WebView2 draws in software (Microsoft Basic Render Driver, read through the
same port with `SystemInfo.getInfo`).

| Case | Frames read | Gap between frames, median and worst | Frames longer than 1.5 refreshes | What else |
| --- | --- | --- | --- | --- |
| Open | 83 | 15.5 ms, 16.6 ms | 0 | `p` from 0 to 1 over 657 ms, largest step 0.085; the plate from 32 to 280 px |
| Close | 70 | 15.7 ms, 16.6 ms | 0 | over 469 ms, largest step 0.119 |
| Pressed three times, 130 ms apart | 105 | 15.6 ms, 17.2 ms | 0 | `p` never left 0 to 1, largest step 0.089, at rest after 1000 ms |
| Sun turned 1.25 times round in 4 s | 307 | 15.9 ms, 48.8 ms | 1 | 128 pointer positions sent; the sun moved in 123 frames and was never more than 0.01 px off the ring; 66 different skies; the time was kept afterwards |
| Thrown: a quarter turn in 220 ms, let go | 159 | 15.6 ms, 17.8 ms | 0 | ran on 461 minutes of the day over 1481 ms, and the time it stopped at was kept |
| Given back | 100 | 15.7 ms, 23.4 ms | 0 | at rest at minute 397 (06:37), nothing kept |

The long frame of the drag is that machine: three earlier builds of the same day read 11, 4
and 4 there, and the same drag in a browser that draws with a graphics card read none (below).
The real program on a computer with a graphics card is in docs/design/sun-dial-frames.md.
Not tested: a hand on a real mouse.
The pointer of every run is the page's own, sent through the port.

Keys, same run: focus is on the sun once the panel is open, Right gives "06:50 AM, Day", Page
Up "07:50 AM, Day", Escape puts the focus back on the button and the panel takes no input.

Ink on its ground (the contrast ratio of WCAG 2; cases `dusk` and `fade`), same run:

- The sun dragged from five in the afternoon to nine at night in 550 ms. The dial's clock on
  its panel: 10.6 before, 15.6 after, never below 3.0 on the way.
- The page's own ink on the sky's middle colour in that drag: 2.2 in the frame before the
  foreground changed, and 1.0 at the worst after it: the sky under a hand changes on the
  frame, and the ink takes its one step half of `--t-state` later (75 of 150 ms). Text on the
  open sky cannot be read for those frames. It is the price of one ink for the page and its
  panels, and it is paid only by a sun that crosses dusk in a fraction of a second.
- The slow fade, from the static Sunrise to midnight with no hand on the dial: the sky's middle
  colour went 255 232 191, 195 178 148, 132 121 103, 70 65 59, 6 7 13 at 0, 500, 1000, 1500 and
  2500 ms, through 129 colours. The foreground changed at 1016 ms, the middle of it. Lowest
  contrast of the page's ink on that colour: 2.3, in the frames around the change.
- A start with midnight held: two skies in the 194 frames read, the second the night's (the
  run before, on commit 272d929, read one).
- Case `ink`, the page's ink on the six colours of the sky, from the light end to the far end,
  with the sky held on the even day. At noon, under the blue: 10.9, 9.0, 7.5, 6.3, 5.4, 4.7,
  and the soft ink 7.4, 6.1, 5.1, 4.3, 3.7, 3.2. At nine and at three, under the blue: 11.6
  down to 5.4, the soft ink 7.9 down to 3.7. At five, under the warm set: 10.5 down to 7.4, the
  soft ink 6.4 down to 4.5.
- Case `fit`, the page told it is the least window the program allows, 880 by 600: the open
  panel lies from 484, 4 to 764, 284, inside the window, and the page does not scroll.

The same script against the development pages in headless Edge 159.0.4402.55, which draws with
the graphics card of the development computer. This is not the program: it is the pages alone,
and they were the pages of commit 05542fb, before the window's buttons and the clock's face
changed.

- Open: 77 frames, worst gap 17.5 ms, none long, 667 ms. Close: 63 frames, worst 17.0 ms,
  467 ms.
- The same drag: 283 frames, worst gap 25.7 ms, none long, 239 pointer positions, 106 different
  skies, largest step between two skies 62.8 of 441 (the test machine: 122.1, with 128
  positions in the same four seconds).
- Dusk: the clock on its panel never below 3.6.
- With `less-motion`: open and close are one step of `p` from 0 to 1, the sky of the fade case
  is 2 colours with the foreground changed at 12 ms, and the clock at dusk is never below 9.3.
- Cases `ink` and `fit`: the same numbers as in the program, but for the panel's place, 454 to
  734 across, since the window's buttons were wider then.

The turn at the horizon and the place of the switch, on 2026-12-14, on the working tree that
became the commits after 60377f7. The real program (debug build, pages inside, simulated
player) on the development computer, WebView2 159.0.4402.55, window 1100 by 740 at 150
percent, on the display at 165 Hz.

- Case `ink`, the page's ink on the six colours of the sky with the sky held on the even day,
  from the sun's side to the far side. Half past five in the afternoon: 10.5 down to 6.6, the
  soft ink 6.3 down to 4.0. A quarter to six: 9.6 down to 5.4, soft 5.8 down to 3.2. Six, the
  last of the light, warm ink: 8.4, 7.0, 6.0, 5.7, 5.5, 5.4, soft 5.1, 4.3, 3.7, 3.4, 3.3, 3.2.
  A minute past six, the first of the dark, pale ink: 4.7, 5.0, 5.7, 7.0, 8.7, 10.4, soft 3.4,
  3.7, 4.1, 4.9, 6.0, 7.0. A quarter past: 5.2 up to 11.4, soft 3.8 up to 7.5. Half past: 5.7
  up to 12.5. Seven: 8.9 up to 14.8. A minute before six in the morning reads as a minute past
  six in the evening, and six in the morning as six in the evening. Before the turn the dark
  ink at the horizon stood at 8.4, 6.0, 4.2, 3.0, 2.1 and 1.3.
- Case `dusk`, with the cover not lighting the window: the sun dragged from five to nine in
  550 ms. The page's ink on the sky's middle colour: 5.8 in the frame before the foreground
  changed, 2.0 at the worst, in the 150 ms of the turn. The dial's clock on its panel: 10.6
  before, 15.6 after.
- Case `fade`: the foreground changed at 1007 ms of the 2 s, lowest contrast 2.3 around it, as
  before.
- Case `read`, the open panel at 880 by 600, 1100 by 740 and 1920 by 1080, each at scales 1,
  1.25, 1.5, 1.75 and 2, with the cover as the light ("Show the sky") and with the sky showing
  and the sun held at three ("Hide the sky"): 30 runs. The switch was there in all 30, from 8
  above the middle of the face to 20 below it, off the centre line by 0 at the most. Farthest
  corner from the middle at 1100 by 740: 54.9 units for "Show the sky", 52.6 for "Hide the sky"; the hour
  marks begin at 80 and the ring at 98. The part that comes nearest the marks is the way back,
  at 73.3: 6.7 clear, the least of the 30 runs.
- Frames, `scripts/motion/dial-profile.mjs` and `dial-frames.mjs`, the build before the turn
  and the build with it in turn, twice each, start screen. The drag through dusk: 680 of 682
  and 680 of 680 frames shown before, 683 of 682 and 681 of 681 with the turn; main thread per
  frame, median 1.71 and 1.62 ms before, 1.88 and 1.44 ms with it. Nothing in it that the turn
  costs.
- Six captures of the Pod screen with the cover not lighting the window, at a quarter to six,
  six, a minute past and a quarter past in the evening and a minute before six and six in the
  morning, were looked at: every line reads. They are not kept in the repository.

## Pictures

Taken in the test machine by the same run, and looked at before they were kept.

- `captures/sun-dial/morph.png`: eight frames of the opening and eight of the closing.
- `captures/sun-dial/skies.png`: at rest, open, and the sky held at 09, 12, 15, 17, 18, 19, 21,
  00 and 06 o'clock, on the home screen. Taken before the sky turned at the horizon: 18 and 06
  show the old horizon sky, and the panel shows the switch at its old place.
- `captures/sun-dial/dusk.png`: the pictures of the crossing in the drag through dusk, in the
  order they were presented.
- `motion/sun-dial-open-close.mp4` and `motion/sun-dial-drag.mp4`: the opening and closing, and
  the turn of 1.25 times round, made from the recorded pictures with the times they were
  presented at.

## Known

- While the sky turns at the horizon, 2 s with the real sun and 150 ms under a hand, it passes
  through colours no ink reads on (2.3 and 2.0 at the worst, above). No time of day can be
  held there. Up to 1.9.0 the horizon sky itself ran from apricot to magenta and the dark ink
  stood at 1.3 on its far side; docs/design/live-sky.md, "The turn at the horizon".
- The soft ink on the far end of the noon sky is at 3.2, under the 4.5 that small text wants.
  It is the far corner of the window, where the version number and the lowest row stand.
- The blue needs a high sun: the softer blue is the anchor at 24 degrees. On the dial of a
  place at 50 degrees north on 2026-12-14 (development pages, a place typed in for the look)
  the ring had no blue in it and the sky at three in the afternoon was the cream of a low sun.
  A winter day far from the equator is pale, not blue. Whether that is wanted is the owner's
  call.
- The driver's pointer comes through a network port: 128 positions arrived in the four seconds
  of the drag in the test machine, 239 in a browser on the same computer. A mouse reports more
  often. The largest step between two skies depends on it.

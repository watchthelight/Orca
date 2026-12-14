<!-- <wtl> project: orca | file: docs/design/visual-audit.md | author: watchthelight </wtl> -->

# Visual audit, 2026-12-12

What the interface looks like on a real window, what is wrong with it, and what was changed.
The owner's correction (docs/prompts/design-intervention.md, sections 14 to 16) asks for this
to be done from captures of the running program and not from the source.

## How it was looked at

A debug build of Orca with the design laboratory (`ORCA_DEV_LAB=<state>`, development pages
only), one window per state, captured with `scripts/probes/window-capture.ps1`. The covers are
the six drawn ones of the laboratory, so no picture here belongs to anybody else. The players
were the simulated one, which is why every line that would name Spotify or TIDAL says
"Simulated player".

- 33 states at 1100 by 740 on a display at 100 percent.
- Five at the least size, 880 by 600.
- One at 1900 by 1000, which is as close to a maximized window as a capture of a set size gets.
- Two on a display at 150 percent.
- The compact player at 360 by 160.

Nine captures are kept under `docs/design/captures`. The others were looked at and not kept.

Not looked at: displays at 125 and 200 percent (the development machine has none, and its
display settings were left alone), a window maximized by Windows, the first change from
Sunrise to a cover as a row of frames, buffering, quick skipping, and two people changing
the queue at once. The laboratory shows one window in one state. The end-to-end script does
the last three with two windows but keeps no pictures of them.

## What was compared

The owner's three mockups: Sunrise home, Sunrise hosting, and the Luminous player he named as
his preferred layout. They are not in the repository yet.

| Screen | Same as the mockup | Different |
| --- | --- | --- |
| Home | the mark and name, the player with its state, two actions, Settings and the version in the corners, nothing else | the mockup's type and controls are larger against its window. Its window size is not known, so the sizes were left at what Windows uses: 14 pixel text, 16 pixel actions |
| Hosting | the two people with a dotted line between them, the code in wide letters, Copy link and Copy code, End Pod and the state in the corners | the mockup draws a figure in the host's disc, Orca an initial. Orca's discs are smaller. Orca has one switch more, "Ask before letting anyone in" |
| Pod | the cover on the left with title and artist under it, the queue on the right behind one line, the people above, the timeline and controls below, the instrument line in the lower left corner | at 1100 by 740 the queue's type is smaller against the cover than drawn |

## Problems

### 1. Pale text over the light parts of a cover

What was wrong: the cover behind the Pod screen was darkened by its mean brightness. A dark
cover with a sun or lamps in it stayed light where those were, and lines of the queue stood
right on them. Measured with `scripts/probes/backdrop-contrast.py` on the captures, the main
text fell to 2.7 to 1 and the small text to 2.1 to 1 on the cover with lamps.

Principle: readability, and the correction's own check ("Use contrast checks to evaluate
accessibility").

Change: the cover is darkened by its lightest 4 percent, to a relative luminance of 0.08
(`apps/desktop/src/lib/art.ts`), and the soft text color went from 72 to 82 percent
(`apps/desktop/src/styles/tokens.css`). Nothing was laid over or under the text.

Why this and not a panel under the queue: the owner's layout has no enclosing card, and a
darker picture keeps the cover's own colors.

Contrast of the queue's text against its ground, lightest half percent of the column, before
and after. The first number is the main text, the second the soft text.

| Cover | Before | After |
| --- | --- | --- |
| muted (the default) | 5.7, 3.8 | 6.7, 5.1 |
| dark | 11.4, 6.7 | 11.5, 8.3 |
| bright | 3.6, 2.7 | 5.4, 4.3 |
| one color | 4.0, 2.9 | 7.1, 5.4 |
| saturated | 3.2, 2.4 | 5.6, 4.4 |
| warm, with lamps | 2.7, 2.1 | 5.6, 4.4 |

The main text is above 4.5 to 1 everywhere now. The soft text is at 4.3 to 4.4 in the
lightest half percent of three covers and above 4.5 in the rest of the column. Lower would
make every pale cover close to black, so it was left there.

Captures: `captures/saturated-before.png` and `saturated-after.png`, `captures/warm-before.png`
and `warm-after.png`.

### 2. The cover's shapes came back in a large window

What was wrong: the blur was 24 pixels at any size, and the picture grows with the window. At
1900 by 1000 the stripes of the saturated cover lay behind the queue as bands.

Principle: consistency between sizes. The environment is light, not a picture.

Change: the blur is 2.6 percent of the window's longer side, between 24 and 56 pixels
(`--art-blur` in the tokens). Looked at again at 1900 by 1000: the bands are gone.

### 3. A pale cover gives a gray room

What is wrong: the bright cover, mostly off-white, turns into a gray-brown ground once it is
dark enough for pale text. It reads as dull beside the others.

Not changed. A dark foreground on pale covers would mean a third environment and a second set
of colors for every control. Open.

Tried and taken back: more saturation the darker a cover is made (1.15 rising to about 2.2).
On the captures the pale cover's room gained a little blue and olive and still read as gray,
and the warm cover's room turned a hard red. The filter is as it was.

### 4. At the least size the cover is small

What is wrong: at 880 by 600 the cover is 244 pixels wide, 28 percent of the window. The
owner's layout has it dominate.

Not changed. The rows above and below the cover keep their height, and the cover takes what
is left. Open.

### 5. In a wide window the content is a narrow column, and the cover is small in it

What is wrong: the content kept to 1280 pixels in the middle, whatever the height. At 1900 by
1000 the cover was 567 pixels wide with empty ground above it, though the height had room for
more, and the people's row began 335 pixels from the left edge, far from the mark in the title
bar above it.

Principle: the cover leads, and the layout follows the window it is in.

Changed: the column is as wide as 1.6 times the window's height when that is more than 1280
(`.pod` in `apps/desktop/src/screens/Pod.svelte`). Measured on captures at 1900 by 1000: the
cover is 657 pixels wide and begins at the top of its row, and the content begins 175 pixels
from the left edge. Capture: `captures/pod-wide.png`.

Still open: the title bar runs from edge to edge and the content does not, so the two do not
share a left edge in a window that is wider than the column.

### 6. The player's name three times

Seen only with the simulated player: both people's lines and a mark at the end of the row all
say "Simulated player". With real players the lines say Spotify and TIDAL and the mark is not
shown. The mark is there so a simulated Pod is never taken for a real one. Left as it is.

## A second composition

Section 14 of the correction asks for two compositions that differ in hierarchy, space, type
and surface, and for the stronger one to be refined. After writing it the owner sent the
three mockups and named the third his preferred full-size layout. The Pod screen follows that
one. No second composition was built against a layout he had already chosen. If he wants the
comparison, it is still to do (#19).

## The checks of section 15, for the Pod screen

- One focal point: the cover. In a blurred grayscale copy of the capture the cover is the
  largest shape, the play button the lightest, and the row that plays a band.
- Containers: one, the wash under the row that plays. The queue has no card. The panel for
  sync has rules between its rows and no box.
- Borders: the line between cover and queue, the line over the timeline. Both are in the
  owner's layout.
- Badges: none. The state of a person is the second line under the name.
- Glass: none on the Pod screen. Menus and the question before quitting are the only raised
  surfaces, a dark tint over a 16 pixel blur.
- Capitals: "Orca" everywhere. "P2P" and "RTT" in the instrument line are abbreviations.
- Stability when the cover changes: the layout does not move. Only the ground and the cover
  cross-fade (docs/design/environment-state-machine.md).

Keyboard and pointer states were not looked at in this audit.

## Again on 2026-12-13, in the test machine

After the cover behind the Pod screen became a small copy blurred in its own pixels, with a
saturation per cover (`apps/desktop/src/lib/art.ts`), the change of tone went in three steps
(`apps/desktop/src/lib/tone.ts`) and the stage title went to weight 600 and grew with the
stage. Captured in the Hyper-V machine of `scripts/vm/new-test-vm.ps1` with
`scripts/vm/vm-capture.ps1`, display at 100 percent, laboratory build. The windows came out at
1102 by 742, one pixel of frame on each side.

Contrast from `scripts/probes/backdrop-contrast.py --soft 0.82`, lightest half percent of the
queue column. The first number is the main text, the second the soft text.

| Cover | 2026-12-12 | 2026-12-13 |
| --- | --- | --- |
| muted (the default) | 6.7, 5.1 | 6.7, 5.2 |
| dark | 11.5, 8.3 | 11.0, 8.0 |
| bright | 5.4, 4.3 | 5.6, 4.4 |
| one color | 7.1, 5.4 | 7.3, 5.6 |
| saturated | 5.6, 4.4 | 6.4, 4.9 |
| warm, with lamps | 5.6, 4.4 | 8.6, 6.4 |

The main text stays above 4.5 to 1 on every cover. The soft text is above 4.5 on five of the
six and at 4.4 on the bright one, where the lightest ground is the wash under the row that
plays.

On 2026-12-14, for version 1.8.0, the six covers were captured again the same way and the
grounds came out as on 2026-12-13 to the last digit, so nothing in 1.8.0 moved the backdrop.
The soft text color then went from 82 to 85 percent (`--fg-soft` under Luminous in
`styles/tokens.css`) to take the bright cover over 4.5 to 1. The probe does not read the soft
color from the picture: it lays the main color at the given alpha over the measured ground. So
the second number below is `--soft 0.85` over the grounds of the 2026-12-14 captures.

| Cover | 2026-12-14, soft at 85 percent |
| --- | --- |
| muted (the default) | 6.7, 5.4 |
| dark | 11.0, 8.4 |
| bright | 5.6, 4.6 |
| one color | 7.3, 5.9 |
| saturated | 6.4, 5.1 |
| warm, with lamps | 8.6, 6.8 |

Both kinds of text are above 4.5 to 1 on all six.

Also looked at: no cover, the least size (880 by 600), 1900 by 1000 and the compact player.
Nothing was cut off or overlapped. At 1900 by 1000 the queue's type is still small against
the cover, as the comparison with the mockups above says for 1100 by 740. None of these captures is kept.

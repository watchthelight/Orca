<!-- <wtl> project: orca | file: docs/design/environment-state-machine.md | author: watchthelight </wtl> -->

# The two environments and how the window moves between them

The window is in one of two environments. Sunrise is the pale light before anything plays.
Luminous is the cover of the recording that plays, blurred and darkened, behind the whole
window. The rule that decides which one shows is a small state machine in
`apps/desktop/src/lib/environment.ts`, with no clock and no network in it, so it is tested as
plain data (`environment.test.ts`). `surroundings.svelte.ts` feeds it and
`apps/desktop/src/pod/Backdrop.svelte` draws what it says.

## States

| State | What shows | Foreground |
| --- | --- | --- |
| `sunrise` | the Sunrise light | dark brown |
| `to_luminous` | still Sunrise. The first cover is being fetched and decoded | dark brown |
| `luminous` | the cover of the recording that plays | pale |
| `track_transition` | the cover of the recording before. The next one is being prepared | pale |
| `to_sunrise` | the cover, fading out over Sunrise | dark brown |

## Events

| Event | From whom | What it does |
| --- | --- | --- |
| `began` | the Pod's view names a current recording | asks for that recording's cover. From Sunrise the state is `to_luminous`, from a cover it is `track_transition`. A recording whose cover already shows goes straight to `luminous` |
| `artwork` | the cover is decoded | puts it into the picture that is not showing, then makes that one the front |
| `no_artwork` | no cover could be had | from `to_luminous` back to `sunrise`, from `track_transition` to `to_sunrise` |
| `cleared` | nothing plays any more | a cover fades out (`to_sunrise`). Sunrise stays Sunrise |
| `faded` | 760 ms after the fade began | `sunrise` |

## Rules that follow from it

- A cover is shown only once it is decoded. The window never passes through an empty or a
  white frame on its way to a cover.
- Every answer carries the name of its recording. An answer for any recording but the one
  wanted now is dropped, so a slow cover for an earlier track cannot land on a later one. Quick
  skipping ends on the last track's cover.
- Pause changes nothing. The cover of a paused recording stays.
- Two pictures take turns. The new cover fades in over the old one in 250 ms, then the old
  one is dropped.
- A change between Sunrise and an artwork goes in order (`apps/desktop/src/lib/tone.ts`):
  the foreground colors switch on the one element that carries the environment (`data-env` in
  `apps/desktop/src/chrome/Frame.svelte`) together with a backing of the new tone's own ground
  at 90 percent, the backdrop crosses under it in 420 ms, and the backing fades in 220 ms once
  the backdrop is still. The screen and the title bar stay drawn and usable throughout, and no
  text sits on a ground halfway between light and dark. No component animates its own colors.
- With reduced motion the changes happen without a fade.
- In forced colors the cover is not drawn at all.

## How dark the cover is made

Pale text has to stay readable on any cover. `prepare` in `apps/desktop/src/lib/art.ts` reads
the cover at 24 by 24, takes the lightest 4 percent of those cells and darkens the picture
until they are at a relative luminance of 0.08. A cover is never made lighter than 75 percent
of itself nor darker than 30 percent. The blur is 2.6 percent of the window's longer side,
between 24 and 56 pixels, and the layer adds 6 percent of black at the top and 22 at the
bottom, where the small text is.

The measure used to be the cover's mean. docs/design/visual-audit.md has the numbers for both.

## Without a cover

A recording without a cover leaves the window in Sunrise, or brings it back there, and the
place of the cover is an empty tile. The Pod works the same.

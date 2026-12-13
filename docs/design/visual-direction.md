<!-- <wtl> project: orca | file: docs/design/visual-direction.md | author: watchthelight </wtl> -->

# Visual direction

The owner set the direction on 2026-12-11 in two documents that are kept word for word,
docs/prompts/design-intervention.md and docs/prompts/interface-language-correction.md, and in
three mockups. This page says how the interface follows them and where each choice lives in
the code. What the result looks like, and what is still wrong with it, is in
docs/design/visual-audit.md.

## Two environments, one layout

Before anything plays the window is in Sunrise: pale yellow light from the upper left that
warms to peach in the lower right, with dark brown text. Once a recording plays, its cover
becomes the light, blurred and darkened behind the whole window, with pale text. The layout
is the same in both. The rule for the change is in
docs/design/environment-state-machine.md.

Sunrise is a single gradient through six colors (`--sunrise` in
`apps/desktop/src/styles/tokens.css`): four straight from the owner's palette, one lighter
than his lightest, and his last one tuned on the real window. There is no picture, no grain
and no shape in it.

## Screens

- Home: the mark and the name, the music player with its state, Create a Pod, Join a Pod.
  Settings and the version stand in the lower corners. No heading.
- Hosting: the two people with a dotted line between them, the code, two ways to copy it.
- Pod: the cover with the title under it on the left, the queue on the right behind one
  line, the two people above, the timeline and the controls below. The queue has no card.
- Compact player: the cover, the title, three buttons, the other person, one line.

## Type

Segoe UI Variable for the interface and Cascadia Mono for measured values and codes. Both
ship with Windows 11, so nothing is downloaded and the text matches the desktop around it.
Seven sizes, from 11 pixel instrument text to the 28 pixel title of what plays. Sentence
case everywhere.

## Color

The foreground is warm brown in Sunrise and off-white on a cover, never black or pure white.
One soft step of each for second lines. The players' marks are drawn in one quiet color, not
in brand colors. The only saturated color in the interface comes from a cover.

## Surfaces

Text and controls stand on the environment itself. The row that plays has a faint wash.
Menus and the question before quitting are the only raised surfaces. Lines are few: one
between cover and queue, one over the timeline, and thin ones between the rows of the sync
panel.

## Motion

A press takes 120 ms, a move 180 ms, a change of cover 250 ms. A change of environment takes
760 ms in three steps: the foreground out, the backdrop across, the foreground in, so text is
never drawn over a ground on its way between light and dark. Nothing moves while nothing
happens. With reduced motion the changes are immediate.

## Words

One catalog of strings in `apps/desktop/src/strings`. The vocabulary is the owner's list. A
session is a Pod. A message names the problem and what to do next.

## What stays out

These are the things the correction names as the look to get away from, and the interface
has none of them:

- headings that sell ("Listen together") and any tagline
- cards around things that are already grouped by where they stand
- glass panels as the main surface
- badges and pills for states that a line of text can say
- gradients on text, glows, and decoration that moves by itself
- a dashboard of numbers. The measured values are one small line, and a panel for whoever
  asks for it
- numbers that are not measured
- capitals for effect

A separate list of anti-patterns would repeat this section, so there is none.

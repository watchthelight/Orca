<!-- <wtl> project: orca | file: docs/design/live-sky.md | author: watchthelight </wtl> -->
# The live sky

Sunrise, the warm light behind the window, follows the real sun. In the morning it is the warm
cream Orca starts with; with the sun high it is the blue of a clear day; as the sun nears the
horizon it turns hard orange and red; after sunset it falls through violet and deep blue to near
black, where the stars come out, and climbs back at dawn. It is Orca's own take on a sun-aware
wallpaper.

1.8.3 brought the sky that follows the sun at a place. 1.9.0 added the blue day, the light on
the sun's side, the stars, the choice about the cover and the time held by hand, with the dial
(docs/design/sun-dial.md).

## How the sun is found

`lib/sun.ts` works out the sun's elevation and azimuth from the moment and a place, using NOAA's
own solar equations (a United States government work, in the public domain; written out from the
formulas, not copied). It reads the instant in UTC and takes a longitude, so the device's time
zone never changes the answer. It is good to about a hundredth of a degree, far finer than the sky
needs.

The place is the listener's own latitude and longitude, asked for once with their yes and kept on
the computer. It is used only here, to place the sun, and is never sent anywhere. See the privacy
policy. Without a place the sky holds the daytime Sunrise it always had.

## How the colour is chosen

`lib/sky.ts` keeps a short list of anchor skies, each tied to a sun elevation on the same scale the
twilight bands use: 0 at the horizon, -6 civil, -12 nautical, -18 astronomical. For a given
elevation it finds the two anchors the sun falls between and mixes them in Oklab, so the ramp stays
even and never greys in the middle. There are eleven: at 50 degrees and above the clear blue of
a high day, at 24 a softer blue, at 12 a low day whose light has warmed round the sun, at 7 the
static Sunrise itself, at 3 the golden hour, at 0 the horizon, which has two (below), at -4
civil dusk, at -9 the blue hour, at -15 deep navy, at -18 and below near black.

## The turn at the horizon

Text stands on every part of the window, and the page wears one foreground at a time. Up to
1.9.0 the sky near the horizon ran from apricot on the sun's side to magenta on the far side,
and no one foreground can be read on both. With the cover not lighting the window, the Pod
screen's title, its people and its line of measurements could not be read on the far side at
those hours. A colour of middling lightness, the orange-red and the red of that sky, is read
in neither foreground.

So the sky turns at the horizon (`TURN` in `lib/sky.ts`, 0 degrees), and the horizon has two
skies. With the sun on it or above, every colour is light enough for the dark foreground: the
golden hour and the last of the light run from apricot round the sun to a hard orange, and no
deeper. With the sun under it, every colour is dark enough for the pale one: the red of the
afterglow on the sun's side, falling through rose into violet. Nothing is mixed between the
two. The red and the magenta that stood on the far side of the horizon sky are the sky just
under the horizon now.

`lib/sky.test.ts` holds it: at every tenth of a degree from straight overhead to the middle of
the night, and a thousandth of a degree on either side of the turn, the foreground the sky
asks for stands at 4.5 to 1 or better on all six colours and on the flat colour of the compact
window, and the soft foreground at 3.2 or better. 4.5 is what WCAG asks of text. 3.2 is where
the soft foreground stood on the far end of the noon sky before, so no hour is worse than
noon. The test reads the foregrounds from `styles/tokens.css`, so a change to either side
fails it. docs/design/sun-dial.md has what the real program showed.

How the sky gets across:

- With the real sun the page's slow fade (`--t-sky`, 2 s) carries it, and the foreground is
  put on in the middle of the fade ("The foreground", below).
- Under a hand on the dial there is no fade. The turn is drawn frame for frame over the time
  the foreground takes to change (`--t-state`, 150 ms; `draw` in `lib/livesky.ts`, with
  `data-sky-turn` on the root while it runs), so the foreground takes its one step half way
  across, as it does on the page's own grounds. It is one step: under a hand the root crosses
  nothing, because a crossing of inherited values styles the whole page on every frame
  (docs/design/sun-dial-frames.md, "What is cleared away"). A hand that goes back over the horizon half
  way through starts the turn again from what is on the window.
- For whoever asked Windows for less motion it is a cut.

What it costs: the window no longer shows apricot and magenta at once, and for the two seconds
of the fade, or the 150 ms under a hand, the sky passes through the colours no foreground
reads on. It cannot be held there: every time of day the dial can hold lies on one side.

The anchor at 7 degrees is the static Sunrise, colour for colour (`SUNRISE_ELEVATION`;
`lib/sky.test.ts` holds the six stops and the backing equal to the stylesheet's). So a sky that
is turned on, or a sun that is moved from its rest on the dial, starts from the light the
window already had.

The blue is a colour Orca did not have before. It is there on the owner's word of 2026-12-14,
that daytime is not the colour of a sunrise.

## Which side the light is on

The gradient runs away from the sun. `applySky` is given the sun's bearing on the clock of the
day (noon at the top, as on the dial; `angleOf` in `lib/dial.ts`) and sets the gradient's angle
to that bearing turned half round (`--sky-angle`). In the morning the light corner is on the
left, at noon at the top, in the evening on the right. The static Sunrise keeps the angle it
always had, 128 degrees.

## The foreground

Text and controls take one of three sets of colours from the sky, by the anchors the sun is
between (`ink` in `lib/sky.ts`; `data-sky` on the root; `styles/tokens.css`): the warm dark
brown of Sunrise, a deep blue under the blue of the day, and a pale set in the dark. Artwork,
when it is the background, sets its own on the app element and wins there, as before.

Where the sky fades slowly from one set to the next, the set is put on at the middle of the
fade (`wear` in `lib/livesky.ts`): put on at the start, pale ink would stand on a sky that is
still light for the whole of it. Under a hand on the dial, and for whoever asked Windows for less motion,
it is put on at once. The numbers are in docs/design/sun-dial.md.

## Stars

Once the sun is 15.5 degrees under the horizon, where the sky is all but black, stars begin to
come out, and at 21 degrees all of them are out (`--stars`, 0 to 1). The bright ones come
first. From the release after 2.2.0 they are the real stars of the Hipparcos catalogue, with the Milky Way from
NASA's map once the sun is past astronomical twilight, where they stand over the listener's place
and turning with the Earth: docs/design/milky-way.md. The 150 seeded dots of before
(`lib/stars.ts`) stand in only where WebGL 2 is not there. Artwork covers them.

## The cover as the light

While a track plays, its cover can light the window in place of the sky, as it always did.
Since 1.9.0 this is a choice: "Light the window with the cover" in Settings, under Sky, and the
same switch in the corner of the dial (`lib/coverlight.svelte.ts`). It is on unless it was
turned off, and it is kept on the computer.

## A time held by hand

The dial in the title bar can hold the sky at a time of day (`holdSky`, `releaseSky` in
`lib/livesky.ts`; kept as `sky.held`, minutes of the day). A held time wins over the clock.
With a place, the sun of that time is today's sun at that place. Without one it is the sun of
an even day, up at six and down at six (`EVEN_DAY` in `lib/dial.ts`), so the dial works for
whoever never gave a place. Given back, the sky is the real sun's again, or the static Sunrise
where the live sky is off.

## Updating

The sky is worked out again once a minute and when the window wakes. The colour variables are
registered, and the body eases them over two seconds (`--t-sky`), so a step of the sun is
never seen as a step.

In 1.8.3 that ease does nothing, and the sky changes in one frame: the gradient was put
together on the root, and a value that refers to other variables is worked out where it is
declared, so it took the root's colours, which are not eased. Since 1.9.0 the gradient is
put together on the body (`styles/tokens.css`). Measured in the real program with the case
`fade` of `scripts/motion/sun-dial.mjs`: from the static Sunrise to midnight the sky went
through 129 colours on the way (docs/design/sun-dial.md).

Two things follow from a fade that works, and both are handled in `lib/livesky.ts`. A start
would fade down from the cream of the stylesheet to the sky of the hour, so the first sky of a
start is a cut (`data-sky-cut` for two frames). And the fade's length is read from the
stylesheet to find its middle: the built program writes it as `2s` where the source says
`2000ms`, and `msOf` in `lib/sky.ts` reads both.

While a hand turns the sun on the dial the ease is off and the sky is set on every frame the
sun moves (`data-sky-hand`).

## Where it is turned on

In Settings, under Sky, and on a page of the intro ("Follow the sun"), since 1.8.3. Both have
the same button, "Use my location", and the same promise beside it: Windows gives Orca the
latitude and longitude once, when the button is pressed; they stay on this computer and are
never sent anywhere. Nothing is asked of Windows before the button is pressed, and the sky
stays off for whoever leaves the page without pressing it.

Somebody new sees the page with the rest of the intro, before the page about privacy. Somebody
who finished an earlier intro sees this page alone, once, on the first start of 1.8.3 or later
(`lib/intro.ts`, `lib/intro.test.ts`): the old intro could not have asked them. When Windows
gives no place, the page says so and points at Settings, which has a field for a place; the
intro page has none (`src/strings/strings.test.ts`).

Not tested: a real answer from Windows' location service. The test machine has none, so the
button was only seen to fail there and in the laboratory, with the line for it.

## Small text on a deep sky

The soft foreground carries 12 px text: times in the queue, a player's state, the version. Until
2.2.0 it was one colour for each sky and was held at 3.2 to 1, and the design review of
2026-12-15 measured 2.90 to 1 for the time on the row that plays at sunset (finding 03). Now:

- The soft foreground is a mix. `--fg-soft-drawn` is the colour as drawn, and `--soft-firm` says
  how far it goes toward `--fg`, in percent. `firmOf` in `lib/sky.ts` finds the least that holds
  4.5 to 1 on all six colours of the sky and the compact window's ground, bare and under the
  tint of a row the pointer is on, in steps of 8 percent, rounded up. At night it is 0, on the
  static Sunrise 24, at the horizon 88, under the high blue 80.
- The row tints (`--wash`, `--wash-strong`) carry `--tint-hold`, 0 to 1. `holdOf` lowers it where
  a tinted row would take the strong foreground under 4.5 to 1: only right under the horizon,
  where the afterglow is as light as a sky gets under the pale foreground (0.1 at the turn, 0.5
  by 4 degrees under, whole from 9). The row that plays keeps its mark there.
- The time on the row that plays is in the strong foreground.
- The blue foreground went from `#1c2f47` to `#102037`, so the high blue keeps its tints whole.

`lib/sky.test.ts` checks every tenth of a degree, and that the style sheet and the arithmetic
hold the same colours. Over artwork (Luminous) nothing changed.

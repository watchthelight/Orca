<!-- <wtl> project: orca | file: docs/design/typography.md | author: watchthelight </wtl> -->
# Type

How Orca sets text, since 1.8.3. The values live in one place,
`apps/desktop/src/styles/tokens.css` ("Type"), the faces in `styles/fonts.css`, and
`src/styles/type.test.js` holds every stylesheet to them.

## What was asked, and what went wrong first

The owner asked on 2026-12-14 for type that is not the generic system face, and named a site
whose pairing he liked: Cormorant Garamond with DM Mono. The first build took that pairing
whole: the serif for every title down to 20 px, the mono for all text. He looked at it and said
the same day that it had gone too far: "some titles are now hard to read", and that legibility
comes first, "especially for titles and anything meant to be scanned".

Both halves of that first build were wrong for an interface, and the sources say why:

- Cormorant is "a free display type family" (its designer's own description,
  github.com/CatharsisFonts/Cormorant). A display face has thin strokes and a small x-height.
  At 20 px on a 100 percent display its hairlines are one pixel or less.
- "There are no good reasons to use monospaced fonts" for text; code is "more legible in
  monospaced type" (Butterick, practicaltypography.com/monospaced-fonts.html). Every letter as
  wide as an m makes a label longer and its word shapes flatter.

## The system

Three faces, each with one job. All three ship inside the program (SIL Open Font License 1.1),
nothing is fetched, and a script a face does not cover falls back to the face Windows has.

| Face | Token | Job | Never |
| --- | --- | --- | --- |
| DM Sans (Colophon Foundry) | `--font-ui` | everything read at text size: labels, rows, buttons, text, screen and panel titles | |
| Cormorant Garamond (Christian Thalmann) | `--font-display` | large titles: the track on the stage, the one line a page of the intro is about | under 28 px, lighter than 600, for a label, a row or text |
| DM Mono (Colophon Foundry) | `--font-mono` | codes and measured numbers: the Pod code, a friend code, latency, drift, the position | for words |

Why these three:

- **DM Sans for text.** It has an optical size axis (9 to 40; google/fonts,
  ofl/dmsans/METADATA.pb), which the engine sets from the font size by itself (MDN,
  font-optical-sizing: "enabled by default for fonts that have an optical size variation
  axis"). Small text is drawn sturdier and more open, large text finer. It is the sans made
  beside DM Mono, so the two share their shapes.
- **Cormorant for large titles only.** That is what it was drawn for. At 34 px and semibold
  its strokes hold on a 100 percent display, and it is what gives the window its own voice.
  28 px is the floor because that is where the Windows type ramp's own title step begins;
  no source gives a size for this face, so the floor is our judgment, checked by eye in the
  program at 100 and 150 percent.
- **DM Mono for codes and numbers.** A code is compared character by character and a
  measured number is read digit by digit: there equal widths help. Two families is the usual
  limit for text ("Few can tolerate a third", Butterick, mixing-fonts.html); the mono is not a
  third voice for words, it is the instrument face, and it is the one face of the pairing the
  owner named that survived whole.

### The scale

| Token | Face | Weight | Size / line | Used for |
| --- | --- | --- | --- | --- |
| `--text-meta` | sans | 400 | 12 / 16 | second lines, captions, section labels (600) |
| `--text-body` | sans | 400 | 14 / 20 | text, fields, rows |
| `--text-strong` | sans | 600 | 14 / 20 | the name in a row |
| `--text-action` | sans | 500 | 16 / 22 | buttons |
| `--text-label` | sans | 600 | 16 / 22 | the product's name in the bar, the chosen player, the compact player's track |
| `--text-heading` | sans | 600 | 18 / 24 | the title of a screen or a panel: Queue, Settings, Add tracks |
| `--text-subtitle` | sans | 400 | 15 to 20 / 1.4 | who the track on the stage is by |
| `--text-title` | serif | 600 | 34 to 48 / 1.12 | the track on the stage |
| `--text-display` | serif | 600 | 34 / 40 | the title of an intro page |
| `--text-code` | mono | 500 | 32 / 44 | a code to read out |
| `--text-code-small` | mono | 500 | 22 / 28 | the same in the compact player |
| `--text-instrument` | mono | 400 | 12 / 16 | latency, drift, the position |

- **Sizes.** 12, 14, 16 and 18 at text size, then the titles. They are steps of the Windows
  ramp (caption 12/16, body 14/20, body large 18/24, title 28/36;
  learn.microsoft.com/windows/apps/design/signature-experiences/typography), picked by hand
  and not from one ratio: a dense window has no room for the big jumps a ratio makes.
- **Nothing under 12 px.** The same page gives 12 px regular and 14 px semibold as the
  smallest sizes. Two tokens that were 11 px before are 12 now.
- **Weights.** 400 to read, 500 for what can be pressed, 600 for what names something.
  Nothing lighter: "avoid Ultralight, Thin, and Light font weights, which can be difficult to
  see, especially when text is small" (Apple, Human Interface Guidelines, Typography).
- **Line height.** 1.33 to 1.43 at text size and 1.12 to 1.18 for the titles. Butterick gives
  120 to 145 percent for text; the Windows ramp is 1.33 to 1.43 at these sizes and 1.29 for
  its title. The serif title is tighter than that because it is one or two lines, never a
  paragraph.
- **Spacing.** The two serif titles are set 1 percent tighter (`--track-title`); large type
  is commonly tightened (Butterick, letterspacing.html). Text sizes are left as drawn: the
  optical size axis already opens the small sizes. Codes keep their wide spacing, which is
  there to be read out one character at a time.
- **Numerals.** Cormorant's own numerals hang below the line like lowercase letters. In a
  title a number stands at full height, so the lining ones are asked for at the face
  (`fonts.css`). Times and counts in rows are tabular, so they do not shift as they change.
- **Color.** Unchanged. No color was added or altered for this.

### One source

A stylesheet takes its type from a `--text` token. It may add a weight of 400, 500 or 600 or
turn a line of text into the mono (`font-family: var(--font-mono)`), and nothing else:
no face, no size, no shorthand of its own. `src/styles/type.test.js` reads the tokens and every
stylesheet and fails on the display face under 28 px or under 600, on text under 12 px or
lighter than 400, on a face that names no file that is there, on an address in the font
stylesheet, and on any stylesheet that sets type itself. Broken on purpose in two places, it
failed four of its tests.

## What was looked at

Recorded in the laboratory build inside the test machine's WebView2, at 100 percent, with
`scripts/vm/vm-capture.ps1`: the first build and this one, the same eleven screens each.
Passed simulation: the pages are the real ones, the Pod behind them is made up.

- `captures/type-1.8.3/before-after.png` sets the titles that were hard to read beside what
  they are now: the name in the bar, Queue, Settings, Friends, the track title, the Pod code,
  the start screen, the telemetry line.
- `captures/type-1.8.3/specimen-webview2.png` is the laboratory's own page (`?lab=type`,
  `src/lab/Type.svelte`) in that WebView2. It measures, in the engine that draws it, whether
  each face is the shipped file or a fallback. It read: DM Sans drawn from the shipped file
  (a line 248.89 px wide where the fallback alone is 236.78), Cormorant Garamond from the
  shipped file (523.09 against 676.14), DM Mono from the shipped file (237.61 against
  232.03), the optical size axis active (12 px text 214.14 px wide with it, 215.23 without),
  the serif's numerals lining (ink 2 px under the line at 100 px; a hanging face reads 19).
- The built pages hold 11 font files, 270172 bytes, all woff2 (`pnpm exec vite build`, then
  the files under `dist/assets`). `scripts/notices/build.mjs` puts the three license texts
  into the third-party notices.
- In a headless browser at 1100 by 740, 880 by 600 and 360 by 160: no text wider than its
  box on eleven screens except the three long names the laboratory makes up to be cut, and
  no sideways scrolling.

Not tested: a person reading it on a real display at 125, 175 or 200 percent; a screen
magnifier; Windows' own text size setting; a script the faces do not cover (Cyrillic and
Vietnamese titles get the serif, their text falls back to Segoe UI).

## Not changed

The phone pages (Web Control) keep the phone's own system face. The Same Wi-Fi page must not
fetch anything from the internet, and a font inside it would add its weight to every answer
of a small local server. The loading window uses the same tokens as the main one.

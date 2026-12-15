<!-- <wtl> project: orca | file: docs/design/audit-2.2.0.md | author: watchthelight </wtl> -->
# The design review of 2.2.0, and what became of each finding

On 2026-12-15 the owner handed in a design review of Orca 2.2.0 at `8bae603` ("Does Orca look
vibecoded?", 15 pages, 21 findings). It was made from the compiled pages with fixtures in Linux
Chromium, with no Windows computer. This page goes through its findings one by one: whether the
code showed the same, what was changed, and what was left for the owner to decide.

## How the changes were checked

| Where | What it is | Status word |
| --- | --- | --- |
| Unit tests (`pnpm -C apps/desktop test`) | `lib/chat.test.ts`, `lib/sky.test.ts` | Passed simulation |
| The design laboratory in the program's own window (debug build, development pages, WebView2 159, Windows 11, a display of 144 frames a second), driven over the debugging port | The real components with a made-up Pod and simulated players | Passed simulation |

No real player was involved, and nothing here was heard. The counters are Chromium's own
(`Performance.getMetrics`), one run each; docs/design/motion.md has the table.

## The findings

| # | Finding | In the code? | What was done |
| --- | --- | --- | --- |
| 01 | A reply to a send erases what was typed meanwhile; closing chat discards the draft | Yes: the field was emptied when the answer came, and it lived in the panel | Only the line that went is taken out (`lib/chat.ts`, `afterSent`). The draft lives with the Pod screen and goes with the Pod. A line that failed stays to be sent again. Checked: "half written" was there after closing and opening the panel |
| 02 | A skip lays the list out once for each row | Yes: `lib/reflow.ts` read a row's place after starting the row before it | Every place is read first, then the moves start; rows out of sight before and after are left alone. One skip: 9 layouts at 8, 24 and 72 tracks to come |
| 03 | Small text at 2.90 to 1 at sunset; the soft foreground was tested at 3.2 only | Yes | The soft foreground goes toward the strong one as far as each sky asks, the row tints step back right under the horizon, the time on the row that plays is in the strong one, and the blue foreground is a little deeper. 4.5 to 1 at every tenth of a degree, on tinted rows too (docs/design/live-sky.md, "Small text on a deep sky") |
| 04 | Search rows can be pressed while invisible; results wait for covers | Yes: 1.2 s for covers at most, then a staggered rise | Rows show when the answer is there, all at once, with a 150 ms fade from 0.4. No wait for covers, no stagger. Checked: 11 rows 299 ms after the key, the fifth seen and pressable at once |
| 05 | The chat list jumps to the end on every view | Yes: the effect ran on each new view, about one a second | A new line pulls the list along only when the listener wrote it or is reading the end. Checked: scrolled to the top, it stayed at 0 through 2.5 s of views (the review saw it go to 273) |
| 06 | Back and Escape leave the focus on the document | Yes | Chat, Sync and Phone give it back to the control that opens them. In Settings, a page inside a category focuses its heading when it opens, and Back finds the control that opened it again by what it opens. Checked for chat and the privacy policy |
| 07 | The edge loop of a carried row reads the list's place on every frame | Yes | Read once for the carrying, again when the list changes size. Not measured |
| 08 | A saved name is confirmed twice and moves the picture down 24 px | Yes | One mark, beside the heading. One line under the field, always there: why a save failed, that the name is too long, or when a saved name shows. Checked: "Your picture" stayed at 248 |
| 09 | A cover option stands between Follow the sun and the place; filled coordinates lose their names | Yes | The place follows the sun's switch, each number has its name above it, and the cover option comes after, a group's distance away |
| 10 | When the friend settings cannot be read, the pane holds one button | Yes | The pane says that they could not be read, with Retry beside it |
| 11 | In a small window the measurements push the Sync settings under the edge | Yes | The preset, the three settings, Follow the Pod and Resync come first. The measurements follow |
| 12 | A guest's menu holds rights for all guests | In part: the group already had the heading "All guests" | Each right now names whom it is about: "Guests can change the queue", "Guests can control playback". The menu was not rearranged |
| 13 | A first reaction widens its button and moves the others; the corner was square; two hearts | Yes | The buttons are 44 px wide with or without a count, and take the row corner. The two hearts were left: see below |
| 14 | The empty Pod's blank tile looks like a failed picture | A judgment | Left: see below |
| 15 | A playing track costs a layout on every frame | Yes, and measured in the window: 289 layouts and 169 ms in 2 s | The position slider's moving part is drawn by `transform`. 4 layouts and 3 ms in 2 s |
| 16 | The first opening of the dial froze for 204 ms on a fresh profile (1.9.0) | Yes, on 2.2.0 too: 140 ms, twice | Traced on the owner's word. Three programs of the graphics card, compiled the first time for the ring's conic gradient and its mask, took 125, 97 and 77 ms. The ring is now a picture painted by the processor: 27 ms is the longest stall left, and the dial looks the same to within 2 levels of 255 at three scales (docs/design/sun-dial-frames.md, "The first opening"). The smaller stalls went after that, on the owner's word: the dial draws itself once unseen after the start, and a first opening on a new profile builds no program and misses 0 of 110 pictures ("Every small stall") |
| 17 | Fast arrow keys in Settings leave four pages mounted for a moment | Not tried | Left: the review saw no ghosting and the choice was right at the end |
| 18 | A saved track gets a ring as well as a filled heart | A judgment | Left: see below |
| 19 | With reduced motion the old cover keeps a timed drop | Yes: a plainer selector lost to the rule it meant to undo | The reduced-motion rule names the picture behind as its own rule does |
| 20 | The first run opens on the credit and staggers its parts | A judgment | Left: the credit and its place are the owner's |
| 21 | A friend's row presses to 0.99; the phone page repeats timing numbers | Yes | The row's 0.99 is now written down as the rule for a row as wide as its pane (docs/design/motion.md, "Press"). The phone page was not touched |

Also from the review's page 12: the stage and the surroundings each measured the cover that
plays. `prepare` in `lib/art.ts` now answers the second one with the first one's work.

## Left for the owner

- **Two hearts (13).** The heart beside the artist saves the track to the listener's own
  library; the heart in the row under it is a reaction the Pod sees. Telling them apart means
  changing one of the two pictures or moving one, which changes a look the owner chose.
- **The empty Pod (14).** The review would take the blank tile away until a track plays. Without
  it the left half of the window holds "Nothing is playing" alone. Both are defensible.
- **The ring on a saved track (18)** and **the first run (20).** Both are deliberate
  (docs/design/motion.md, "Success"; the credit).
- **A bright cover still makes a dark room (page 8).** A light room lit by the cover needs a
  dark foreground over artwork, which is a design of its own.
- **The rest of the dial's first opening (16).** About twenty small programs are still built
  the first time, 6 to 29 ms a task. Opening the panel once unseen while the program idles
  would build them ahead; it was not done.

## Not checked

The review asks for its page 11 actions on the released program at 100, 125 and 200 percent and
at 60 Hz and a high rate. That was not done here: everything above ran in one window, on the
development pages, on displays of 144 and 165 frames a second.

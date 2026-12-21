<!-- <wtl> project: orca | file: docs/design/settings-ab.md | author: watchthelight </wtl> -->
# Settings A/B pairs, 2026-12-14

The brief is watchthelight note 93fa44a633ef4e298f94831a2ef49984 ("Orca Settings A/B refinement
brief"). Four decisions, two working alternatives each, shown from the running program next to
the current Settings of 2.1.0, then one picked per decision.

Picked: **1A, 2B, 3A, 4A**. Bash asked on 2026-12-14 for "the visually best one" to be picked
and the work finished; the picks below are the session's, made on that word, not his.

## How the pictures and numbers were taken

- Laboratory build (`pnpm -C apps/desktop tauri build --debug --no-bundle --config
  src-tauri/tauri.lab.conf.json`) in the Hyper-V test machine, opened by
  `scripts/vm/vm-session.ps1`. Players simulated, accounts off. Nothing ran on the owner's
  desktop.
- Same made-up data in every picture (lab/Lab.svelte, `lab=settings`): twelve friends, one of
  them hosting with room, one with a long name, one incoming request. The sky is held at one
  sun height (`sky=40`) and the avatar colour at one hue, so only the variant changes.
- `scripts/motion/settings-ab.mjs <address:port> <folder> stills|measure|clips` took the stills
  (880x600, 1100x740, 1600x900, at 1 and 1.5 device pixels per CSS pixel), the measurements
  (docs/evidence/settings-ab/measure.json) and the normal-speed clips (the browser's screencast,
  encoded with ffmpeg).
- Sizes and scaling are emulated inside one real window (`Emulation.setDeviceMetricsOverride`).
  One check against a real 880x600 window at 150 percent in the same machine: layout, type and
  controls matched the emulated still; the sky colour differed because the real capture was
  taken while the sky was still fading in. Other sizes were not checked in a real window.
- Pictures: docs/design/captures/settings-ab/ (Current, A, B side by side, 1100x740 at 100
  percent; the full grid stayed outside the repository).

Every result here is Passed simulation at best.

## 1. Friends order

Current (2.1.0): this month's time, your code and the add form stand above the requests and the
people. A failed list shows only words. Opening a friend and going Back lands at the top of the
list with focus on nothing.

Both variants: Refresh and Friend settings in the title row; Try again beside a failed list;
Back returns to the friend's row and focuses it; this month last.

- **A**: requests, then people, then adding someone and your code. With nobody yet, adding
  comes first.
- **B**: requests, then one "Add a friend" group with your code under it, then people.

At 880x600, 100 percent, one request and twelve friends (measure.json, `friends`):

| | Current | A | B |
|---|---|---|---|
| Scroll to see the request whole (px) | 12 | 0 | 0 |
| Scroll to see the first friend (px) | 180 | 0 | 0 |
| Scroll to Ask to join on Kai (px) | 138 | 0 | 0 |
| Scroll to Make a code (px) | 0 | 856 | 0 |
| Clicks: accept / copy a code / join Kai | 1 / 2 / 1 | 1 / 2 / 1 | 1 / 2 / 1 |
| Add field from the pane's top, no friends (px) | 444 | 112 | 112 |
| Try again beside a failed list | no | yes | yes |
| Pane scroll after open last friend and Back | 0 of 1104 | 898 of 898 | 956 of 956 |
| Focus after Back | page body | that friend's row | that friend's row |

Tradeoff: A shows five friends without scrolling and puts the code 856 px down once there are
friends; B keeps adding someone in view and shows three friends.
Recommendation and pick: **A**. People come first, and adding someone is first exactly when
there is nobody to show.

## 2. Wording

Current: a name save shows a "Saved" chip and a line under the field at once, and the controls
below move down 24 px (40 px for a Pod refusal). A name the Pod refused is kept on this computer
but reported as not taken, and the field does not count it as saved.

Both variants: one line under the name field, in a place of its own height, saying what became
of the save. The program now tells Settings apart "kept here, refused by the Pod" from "not
kept" (`NameResult` in lib/settings.ts, App.svelte `renamed`).

- **A**: a line of help under each control, shortened.
- **B**: help kept only where it changes a decision, prevents a mistake or explains a
  recovery. What is shared with Discord and the usage counts stays visible, and so do mutual
  opt-in and whose history a removal or Forget deletes.

Words of help per category (measure.json, `words.helpWords`):

| | Profile | Player | Sky | Friends | Friend settings | Privacy | Updates | Help |
|---|---|---|---|---|---|---|---|---|
| Current | 26 | 29 | 46 | 21 | 107 | 112 | 35 | 23 |
| A | 27 | 25 | 28 | 21 | 83 | 74 | 19 | 23 |
| B | 5 | 9 | 7 | 11 | 54 | 58 | 6 | 7 |

Controls moved by a name save: current 24 px (refused 40 px), A 0, B 0.

Tradeoff: B scans by labels alone and halves Privacy; a first-time reader gets less
explanation under self-explanatory switches.
Recommendation and pick: **B**.

## 3. Proportions and grouping

Both variants: Use my location and the two coordinates sit under Follow the sun, the fields
named Latitude and Longitude above them (they stay named when filled), with "Stays on this
computer"; Cover light is a group of its own. Sidebar 200 px, inset 32 px, column 560 px kept.
The sidebar title and the pane heading share one top (64 px) in all three.

- **A**: 8 px inside a group, 24 px between groups.
- **B**: 8 px and 32 px.

At 880x600 every category but Friends fits without scrolling in all three; Help scrolls by
51 px (current), 35 px (A), 51 px (B). With 32 px the first group of Profile starts 6 px lower
than in A (quiet first heading), not seen as a fault, not corrected.

Tradeoff: B separates groups more clearly and costs height; A keeps the 1:3 rhythm of the
brief.
Recommendation and pick: **A**.

## 4. Motion

Current: the sidebar ground glides 240 ms while the whole page crossfades with a 2 px blur
(lib/enter.ts, `label`). A quick reversal stacks the leaving pages.

- **A**: the glide leads, arriving on the enter curve, and the page changes at once.
- **B**: no glide; the page fades in (150 ms, 2 px blur) from the frame on screen.

Arrow down twice, then up after 80 ms, and a click on Friends then Music player after 80 ms,
1100x740, rAF readings for 700 ms (measure.json, `motion`):

| | Current | A | B |
|---|---|---|---|
| Most page layers on screen at once (keys) | 3 | 1 | 1 |
| Frames with two or more layers (keys / mouse) | 11 / 11 | 0 / 0 | 0 / 0 |
| Frames over 25 ms (keys / mouse) | 0 / 2 | 0 / 0 | 0 / 0 |
| Largest glide step per frame, mouse (px) | 25.3 | 40.5 | 114 (jump) |
| aria-selected after key (ms) | 3 | 4 | 4 |
| Focus on the selected tab at the end | yes | yes | yes |
| Reduced motion: layers, glide | 1, jumps | 1, jumps | 1, jumps |

Tradeoff: A moves the eye along the sidebar and the page simply is there; B gives the page the
movement and the sidebar none.
Recommendation and pick: **A**. No ghost text, the glide retargets from where it is.

## Release audit: each setting through save and restart

`scripts/probes/settings-restart.mjs` in the real program (no laboratory) in the test machine,
with one kept browser profile, restart by `vm-session.ps1 -Restart -Profile keep`.
Records: docs/evidence/settings-ab/restart-*.json.

| Setting | Result |
|---|---|
| Your name | Passed simulation (kept after restart) |
| Music player (Spotify or TIDAL) | Passed simulation |
| Follow the sun, place | Passed simulation |
| Light the window with the cover | Passed simulation |
| Send usage counts | Passed simulation (choice only; no report was sent) |
| Check for updates automatically | Passed simulation |
| Show Orca in my Discord status | Not tested: the build has no Discord app id, switch disabled |
| Your picture: Spotify or Discord picture | Not tested: accounts off |
| TIDAL sign-in, Clear matches | Not tested |
| Friend choices, Forget my Orca id | Not tested: kept by the report service in production |

Findings in 2.1.0, sorted:

- Broken: double confirmation and a 24 to 40 px jump on a name save; a Pod-refused name shown
  as not saved though it was kept; Back from a friend loses the list's place and focus; quick
  category changes stack pages (ghost text); a failed Friends list has no Try again.
- Missing: visible names on filled coordinate fields.
- Deferred: the "Measured" section of docs/design/settings-2.0.md stays open.
- Untested: the rows marked Not tested above.

## Not verified

- Scaling and window sizes are emulated, apart from the one 880x600 at 150 percent check.
- The 150 percent stills were taken; motion was measured at 100 percent only.
- The test machine draws at 60 Hz; the 165 Hz display of the development machine was not used.

## Integrated

The four picks are the plain code since commit "settings: fold in picks 1a 2b 3a 4a, preview
code removed". The `ab=` address word, lib/preview.ts and strings/settings-ab.ts are gone; the
2B wording now stands in strings/settings.ts, friends.ts, help.ts and picture.ts, and the lines
2B leaves out (Follow the sun's line, Track matches, Send logs, the picture line) are out of the
markup. Two 2B lines were kept longer than the preview so they still say what is kept:
Friend settings' opening line and "Keep our time together".

After the change: svelte-check 0 errors 0 warnings, vitest 316 passed and 1 expected fail,
`cargo test --workspace` 568 passed 0 failed. One still per pair was taken again from the
rebuilt laboratory in the test machine (`settings-ab.mjs ... integrated`, 1100x740 and 880x600
at 150 percent emulated) and looked at: Friends with requests first and the buttons in the
title row, the empty and failed lists, the refused name on one line, Friend settings and
Privacy in the short wording, and Sky with named fields. Those stills stay outside the
repository; the side-by-side pictures above are the record.

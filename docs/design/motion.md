<!-- <wtl> project: orca | file: docs/design/motion.md | author: watchthelight </wtl> -->
# Motion

Orca moves things to explain a change: where a row went, which screen took over, that somebody
arrived, that the music changed. Nothing moves to decorate. This page is the reference for every
animation in the interface, written for 1.3.0, and the place to look before adding one.

## Principles

1. **Motion carries a relationship.** A row slides because it changed places; a cover crosses
   because the track changed. If a change has no spatial meaning, it fades where it stands or
   happens at once.
2. **Nothing waits for an animation.** Every input is taken the moment it comes. A screen that
   is replaced starts to leave at once and the new one is already arriving over it; the new
   one takes input from its first frame. Apple's guideline: "Don't make people wait for
   an animation to complete before they can do anything."
3. **Interruptible and reversible.** A movement that is still running when the next change
   comes bends toward the new target from where it is drawn now; it never restarts or jumps.
4. **Things leave faster than they arrive.** Exits are about two thirds of an entrance.
5. **No overshoot, no bounce.** Springs are critically damped (Apple, WWDC 2018 "Designing
   Fluid Interfaces": start at 100 percent damping). UI chrome never wobbles.
6. **Compositor only.** Animations change `transform` and `opacity`. Layout properties are not
   animated, so movement does not cost layout per frame (web.dev, "Stick to compositor-only
   properties"). One exception, kept narrow: a blur of at most `--soft` (2 px) on a small
   thing while it crosses another, which hides the moment two different shapes stand in one
   place (Emil Kowalski: "a bit of `filter: blur()` to mask those imperfections"). It is
   allowed on the column in the middle of a screen and on a control's label, never on a
   screen, the window or anything as large, because a blur costs by the area it covers. It
   comes only from `lib/enter.ts` (`soft`, `label`), and `src/lib/motion.test.ts` holds its
   size. A second exception since 1.9.0: the sky under a hand on the sun dial is painted every
   frame the sun moves (its colours are custom properties, not a transform), because a sky
   that lagged behind the hand is what the dial must not have ("The sun dial" below).
7. **Less motion when asked.** With Windows' Animation effects off
   (`prefers-reduced-motion: reduce`) every movement becomes an instant change; slow ambient
   crossfades become cuts too.

What Orca does not do, on purpose: staggered entrances, hover lifting or growing, decorative
pulsing or looping, scaling on arrival, springs that overshoot, animations that hold the next
input. `src/motion-rules.test.ts` reads every stylesheet and fails if one of those appears, if a
duration is written as a number instead of a token, or if a file that moves has no
reduced-motion rule.

## Tokens

The values live in `apps/desktop/src/styles/tokens.css` and, for script, in
`apps/desktop/src/lib/motion.ts`. `src/lib/motion.test.ts` holds the two equal.

| Token | Value | Used for | Source |
| --- | --- | --- | --- |
| `--t-press` | 100 ms | hover, press, focus | Fluent `durationFaster` 100; Material `short2` 100 |
| `--t-state` | 150 ms | switches, a row's actions showing, a selection | Fluent `durationFast` 150; Material `short3` |
| `--t-enter` | 220 ms | something arriving: a panel, a seat, a dialog | WinUI ControlNormal 250 and Material `short4` 200, between the two |
| `--t-exit` | 150 ms | something leaving | about two thirds of an entrance (Material, Fluent) |
| `--t-menu-in` / `--t-menu-out` | 167 / 83 ms | menus and popovers | WinUI ControlFast / ControlFaster |
| `--t-screen` | 200 ms | a screen arriving in the place of another | Fluent: top-level navigation is a quick fade; Material and NN/g: 200 to 300 ms for a change of screen |
| `--t-screen-out` | 140 ms | the screen it replaces, leaving | exits shorter than entrances (principle 4) |
| `--t-screen-lag` | 50 ms | how long the new screen holds back, so the old one thins first and the two never stand at full strength together | Material "fade through", shortened until no frame was near empty (Measurements) |
| `--soft` | 2 px | the blur of principle 6 | Emil Kowalski, 2 px on a crossing label |
| `WAIT_MS` | 180 ms | how long a wait may last before the interface says so | our own choice; NN/g: under about a second a looping indicator distracts, and 0.1 s is the limit of "at once" |
| `--t-move` | 240 ms | rows making room for a dragged one | Material `short4` to `medium1` |
| `--t-art` | 400 ms | covers crossing, on the stage and behind the window | Fluent `durationSlower` 400 |
| `--t-hold` | 900 ms | a success standing still before it goes | the owner's word for 1.5.0: a success is felt, not only shown |
| `--ease` | cubic-bezier(0.2, 0, 0, 1) | most movement | Material `standard` |
| `--ease-enter` | cubic-bezier(0, 0, 0, 1) | arrivals | WinUI "fast out, slow in"; Fluent `curveDecelerateMid` |
| `--ease-exit` | cubic-bezier(0.3, 0, 1, 1) | departures | Material `standard-accelerate` |
| `--ease-ambient` | cubic-bezier(0.33, 0, 0.67, 1) | light and color, where no edge moves | Fluent `curveEasyEase` |
| `SPRING_SMOOTH` | response 0.42 s, damping 1 (settles in 618 ms) | rows moving to new places, a drop settling | Apple's spring model; critically damped |
| `SPRING_SNAPPY` | response 0.30 s, damping 1 (442 ms) | small settles | the same |

The change of tone between Sunrise and Luminous keeps its own steps (a backing at once, 420 ms
across under it, 220 ms for the backing to go) in `lib/tone.ts`, for the contrast reason
written there.

Springs run on the compositor like any curve: `springEasing` samples the critically damped
spring into a CSS `linear()` function of 41 points.

## Surfaces

### The queue

- **Reordering by drag.** The row in the hand is lifted by a shadow and a raised surface, not
  scaled, and stays under the pointer one to one. Its neighbours move aside on `--t-move` to show
  exactly the order the drop will make (`lib/drag.ts`, tested in `drag.test.ts` for every pair of
  places). Where the row would land is read from the rows' places in the layout, not where they
  are drawn, so it does not flicker while they move. On release the row settles from under the
  pointer into its place on `SPRING_SMOOTH`; the neighbours are already where they belong.
- **Every other change of order** (Alt with the arrow keys, Move to top, the other person's edit,
  the host's answer, a refused move going back, the next track coming up) goes through
  `lib/reflow.ts`: where each row is drawn is noted before the list changes and the row travels
  from there after it (the FLIP technique with the Web Animations API). Because the place is read
  as drawn, a change that comes while rows are still moving bends their path instead of
  restarting it. New rows fade in where they land; a removed row fades out where it was, as a
  copy that takes no space, so its neighbours close the gap at once.
- The queue's own order stays the host's: the animation only plays what the list became.
  Scroll position and focus are untouched, and the keyboard keeps working during a movement.
- **Two listeners at once (1.8.0).** What is drawn is the host's list with this side's
  unanswered changes replayed on top, each by the id of its row (`replay` in `lib/queue.ts`).
  The row in the hand is placed from the layout on every frame, so it stays under the pointer
  when someone else's track arrives above it or the list scrolls. A row held within 36 pixels
  of an edge scrolls the list. The travel of `lib/reflow.ts` is added to a row's own transform
  (`composite: "add"`), and the row in the hand is left out of it.
- **Waiting, accepted, refused.** A change the host has not answered shows nothing for
  `WAIT_MS` (180 ms, `lib/motion.ts`). After that its row dims to half and carries "Waiting for
  host". The delay is timed in script: a row that the list moved starts its styles again, which
  would restart a delay written in CSS. An accepted change shows the visible confirmation it
  had before. A refused one travels back through the same reflow and its reason is said.
  A row another listener added or moved gets a wash for 1.4 s and a line in the live region.
  `scripts/motion/queue-stress.js` runs eleven such cases against the laboratory.

### Screens

Every screen stands in one cell of one surface (`ui/Surface.svelte`), and so does every face
of the Pod screen (invitation, waiting, player, over). A change of screen is one movement on
that surface: the old screen thins out in `--t-screen-out` on the exit curve while the new one
comes up in `--t-screen` on the entrance curve, `--t-screen-lag` behind. For about 90 ms both
are there. Nothing moves and nothing changes size: screens have no spatial order between them
(Material "fade through"; Fluent: quick fade for top-level navigation). The window's bar, the
light behind the window and its tone do not take part; they stay as they are, which is what
makes it read as one window changing and not as pages being swapped. The small column in the
middle of Home, Join, the name screen and the invitation carries the 2 px blur of principle 6
while it crosses. What the bar offers in a Pod arrives and leaves in the same time as the Pod.

The screen that leaves is inert from the first frame, so a press during the change goes to the
new screen or to nothing. Each movement is one Svelte transition for both ways
(`transition:`, `lib/enter.ts`), so a screen that has to leave while it is still arriving
goes from the opacity it has: leaving a Pod 130 ms after it was made runs back from there
without a jump (`scripts/motion/flow.js`, case `interrupted`).

**Creating or joining a Pod has no screen of its own.** The press is answered where it was
made. A Pod that is there within `WAIT_MS` simply arrives: no "Connecting" is ever drawn and
nothing is held back to make room for one. Past `WAIT_MS` the pressed button's label crosses
to "Connecting" in place (`ui/Swap.svelte`), the other choices dim and go inert, and
Cancel takes the place of the second button, so a slow connection can always be left. When the
Pod comes, the screen changes as above. When it fails, nothing has left: the label crosses
back and the reason stands under the button. A join that is refused, unreachable or
unanswered before the Pod opened returns to the code field with the reason, not to an empty
Pod. There is no spinner: the label is the state (NN/g: "For anything that takes less than
1 second to load, it is distracting to use a looped animation").

With less motion asked for, every one of these is a cut, and the label changes at once.

### The sun dial

- The button in the title bar and the panel it opens into are one thing at two sizes. One
  number runs from 0 to 1 on `SPRING_SMOOTH` to open and `SPRING_SNAPPY` to close, and the
  panel's ground, the face on it and the sun's place are all drawn from it: the ground is
  scaled from the corner it shares with the button, its corner radius divided by the scale,
  and the sun in the button is the sun on the ring. A press while it moves bends it toward the
  other end from where it is (docs/design/sun-dial.md).
- The sky under a hand is the one place where colours are set for every frame: while the sun
  is held, the sky's slow fade is off (`data-sky-hand`) and each frame the sun moves paints
  its sky. Let go while moving, the sun runs on and comes to rest over `COAST_S`.
- Left alone, the sky fades over `--t-sky`. Where a fade crosses from one set of foreground
  colours to the next, the set is put on at the middle of the fade. Grounds that are the
  page's own ease across over `--t-state` and the ink on them changes in one step, halfway:
  ink that eased with its ground passed through the ground's own tone and could not be read
  there.
- The first sky of a start is a cut (`data-sky-cut`). With less motion asked for, the panel
  and the sky are cuts.
- Measured in the real program in the test machine (`scripts/motion/sun-dial.mjs`, software
  drawing): open 657 ms, close 469 ms, no frame over 1.5 refreshes in either (83 and 70
  frames read).

### Sunrise, Luminous and covers

- The change of tone follows `lib/tone.ts`: the text color and a backing of the new ground switch
  together, the backdrop crosses under the backing, and the backing goes once the backdrop is
  still. The controls never disappear, and text never sits on a ground it is not legible on.
- Two cover buffers take turns behind the window. The new cover fades in over the old on
  `--t-art` with `--ease-ambient`. The picture behind holds full opacity until it is covered and
  then drops out, also when it was still fading in itself: a third cover that comes quickly
  crosses over a full picture, never over the dark ground (fixed in 1.3.0: a quick second change
  used to darken the window for a moment).
- On the stage, a cover that takes longer than 600 ms to arrive no longer leaves an empty frame
  at once: the cover before fades out on `--t-exit`, and the new one fades in when it comes.
- Small covers in rows fade in as they arrive instead of appearing in one frame.

### Dialogs and menus

Dialogs, the player menu and the guest menu fade in where they open (`--t-enter` for a dialog,
`--t-menu-in` for a menu). A menu fades out faster than it came; a dialog that its own answer
closes goes at once, so the answer is never held up. The dim behind a dialog follows the
dialog. As they fade in they grow from 0.97 of their size, and shrink back to it as they go;
nothing in Orca grows from nothing. They do not slide: where they appear is the relationship.
Done in CSS with
`@starting-style` and `allow-discrete` transitions, so the browser's own `<dialog>` and
`popover` keep their focus handling.

### Panels, people, controls

- The panel beside the cover (queue, Add tracks, Sync) fades in where it stands when it changes,
  and replaces the one before at once.
- Somebody arriving in the Pod, or the empty seat coming back after they left, fades in in
  place. Going away and coming back dims and restores the avatar on `--t-move`.
- The playhead moves with every frame the screen draws while the Pod plays, instead of stepping
  every 250 ms. A window nobody sees is given no frames and computes nothing.
- Hover and press answer on `--t-press` everywhere: buttons, rows in the queue and in search
  results, menu items. A row's actions fade in on `--t-state`.
- The title bar fades in with the screen when the compact player becomes the full window again,
  instead of appearing ahead of it.

### Press

A button gives a little under the pointer: it goes to 0.97 of its size on `--t-press` and
settles back on `--t-state` when it is let go, so the release is softer than the press. The
shared buttons, the play buttons, the player picker and the tabs of Add tracks do it. A button
that cannot work does not move, and the window's own buttons in the title bar keep the feel of
Windows' own.

A row that opens something is as wide as its pane. At 0.97 its ends would move by several
pixels, which reads as the row jumping. A friend's row in Settings gives to 0.99 for that
reason: the same answer to the press, at the size of the thing pressed.

### Pages

The intro's pages share one place. The page going away slides 28 px the way the listener is
going and fades out on `--t-exit` with the exit curve, growing smaller toward 0.97. The page
that arrives comes from the other side, part by part from the top, each part on the smooth
spring from 0.97 of its size, with delays that grow by a logarithm of its place
(`lib/pages.ts`). Going back runs the other way. The privacy policy and the terms open and
close the same way, and the bar with Back and Next steps aside while they are open. The dot of
the page on show draws out into a short bar, and a button that says something new shows its
new word arriving.

### Results

Search results, and the lists opened in Add tracks (an album, a playlist, an artist, the
library), show as soon as the answer is there: title, artist and the row's buttons together,
with a 150 ms fade from 0.4 for all rows at once. The cover has its place in the row from the
start and comes in when it is decoded. Nothing rises and nothing is staggered. Until 2.2.0 the
rows waited for their covers, for 1.2 s at most, and then rose one after the other; a row
late in that line could be pressed while it was still invisible (the design review of
2026-12-15, finding 04), and on every new search the ceremony ran again.

### Success

A success is felt, not only shown. When a change is saved in Settings (the name once the typing
rests, the picture, the player, the friends switches, usage reports, update checks), when a
sign-in or a sign-out goes through, when a track is liked or taken out of the liked songs, and
when one is added to a playlist, a check and a few words arrive (`ui/Confirm.svelte`), stand
still for `--t-hold`, and go. A like also sends one soft ring out of the heart that fades while
the word holds. Nothing waits for it: the next press is taken at once, and a new success starts
the moment again. With less motion asked for, the words stand still for the same moment and
then go, without moving.

## Measurements

Every number here comes from the scripts named with it, run on 2026-12-13.

**Pacing in the laboratory in a browser** (`scripts/motion/record-queue.js` and
`record-scenes.js`, headless Chromium through the Playwright tool, 60 Hz):

| Scene | Before 1.3.0 | 1.3.0 |
| --- | --- | --- |
| Queue drag, then a keyboard move during the settle | median 16.7 ms, 1 frame over 25 ms | median 16.7 ms, the same single early frame |
| Three keyboard moves 70 ms apart | not recorded | median 16.7 ms, worst 16.8 ms |
| Two track changes 150 ms apart | not recorded | median 16.7 ms, worst 16.8 ms |
| Start screen to Settings and back | not recorded | median 16.7 ms, worst 16.8 ms |

**Pacing in the real program** (`scripts/motion/pace.mjs`: the laboratory build of Orca, driven
through its debugging port with synthetic input):

| Display | Scene | Frames | Median | Worst | Frames over 1.5 refreshes |
| --- | --- | --- | --- | --- | --- |
| side display, 60 Hz, 100 % | queue drag (6 runs) | 174 to 176 | 16.7 ms | 16.9 ms | 0 |
| side display, 60 Hz, 100 % | two track changes | 75 | 16.7 ms | 16.8 ms | 0 |
| side display, 60 Hz, 100 % | screen change | 85 | 16.7 ms | 33.3 ms | 1, as Settings mounts |
| laptop panel, 165 Hz, 150 % | queue drag | 174 | 16.7 ms | 66.8 ms | 1, at the first press of a cold start |
| laptop panel, 165 Hz, 150 % | two track changes | 73 | 16.7 ms | 33.4 ms | 1 |
| laptop panel, 165 Hz, 150 % | screen change | 84 | 16.7 ms | 33.4 ms | 1 |

What the numbers say:

- Movement itself keeps every frame. The single long frames come where something new is built:
  the first input of a freshly started program, and a screen mounting. Three further warm runs of
  the drag had no long frame at all, with and without the lifted row's background blur.
- **WebView2 draws at 60 Hz on the 165 Hz panel.** The page's animation frames come every
  16.7 ms there too. The primary display of that computer runs at 60 Hz, and the WebView's
  compositor follows it; Orca has no setting that changes this. Motion is timed in milliseconds,
  not frames, so it runs at the same speed either way.

**Recordings.** `record-queue.js` and `record-scenes.js` write every frame the browser painted
to `target/motion/<scene>-<before|after>/` through `scripts/motion/frame-sink.mjs`. The queue
drag before and after is in `docs/design/motion/queue-before.mp4` and `queue-after.mp4`.

**The way into a Pod, in the test machine's WebView2** (1.8.3; `scripts/vm/vm-open.ps1` opens
the laboratory build there, `scripts/motion/flow-webview.mjs` drives it through its debugging
port and reads every animation frame; WebView2 158, a 64 Hz display). "Least on show" is the
sum of the opacities of the screens present at the emptiest frame: 1 is one full screen, 0
would be an empty window. "Said" is whether the pressed button said Connecting.

| Case | Median frame, ms | Worst frame, ms | Frames over 1.5 refreshes | Frames with two screens | Least on show | Most blur, px | Said | Ends on |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Pod there at once | 15.5 | 23.1 | 0 | 10 | 0.56 | 1.7 | nothing | pod |
| Pod after 120 ms | 15.6 | 18.7 | 0 | 9 | 0.69 | 1.7 | nothing | pod |
| Pod after 900 ms | 15.5 | 21 | 0 | 9 | 0.56 | 1.7 | Connecting | pod |
| fails after 500 ms | 15.5 | 17.9 | 0 | 0 | 1.00 | 0 | Connecting | home |
| no answer, Cancel at 500 ms | 15.6 | 17.2 | 0 | 0 | 1.00 | 0 | Connecting | home |
| Pod left 130 ms after it came | 15.6 | 17.3 | 0 | 14 | 0.56 | 1.4 | nothing | home |
| join, Pod after 700 ms | 15.6 | 29 | 1 | 11 | 0.43 | 1.7 | Connecting | pod |
| leaving a playing Pod | 15.5 | 17.1 | 0 | 10 | 0.56 | 2 | nothing | join |
| Pod at once, less motion | 15.5 | 17.1 | 0 | 0 | 1.00 | 0 | nothing | pod |

The same script records what the browser presents, and once with every animation at a tenth of
its speed for the frame-by-frame look; those pictures were looked at one by one and stay
outside the repository. Two faults were found this way and fixed before these numbers were
taken: the wrapper the screens stand in was named `surface`, a class `styles/ui.css` already
gives to raised panels, so it took their backdrop blur as large as the window, and the Pod
screen with a cover behind it drew every 35.7 ms instead of every 15.6
(`src/styles/classes.test.js` now fails a component that reuses a shared class); and a screen
called back while it was leaving waited out the 50 ms hold-back first, which left 0.15 of one
screen on show (`src/lib/motion.test.ts`).

Leaving a Pod that plays over its cover changes the window's tone too. The tone keeps its own
order (`lib/tone.ts`): the new ground lies under everything at once, for contrast, and the
screens cross on it.

Not measured: a real display at another refresh rate, and the real program with a real player
(the Pod in these cases is made up).

### Layout work after the design review of 2026-12-15

The review of 2.2.0 traced the compiled pages in Linux Chromium and found two places where the
page was laid out far more often than it changed (findings 02 and 15). Both were measured again
in the program's own window before and after the fix: a debug build on the development pages,
WebView2 159, Windows 11, a display that gave the page 145 frames in a second, the design
laboratory's Pod with simulated players. The display's scale was not noted. The numbers are Chromium's own counters (`Performance.getMetrics` over the
debugging port: `LayoutCount`, `LayoutDuration`, `RecalcStyleDuration`), read before and after
the stretch of time named. One run each.

| What | Before | After |
| --- | --- | --- |
| A track playing, nothing touched, 2 s (24 tracks to come) | 289 layouts, 169 ms; style 129 ms | 4 layouts, 3 ms; style 10 ms |
| The same Pod paused, 2 s | 0 layouts | 0 layouts |
| One skip, 1.2 s, 8 tracks to come | not measured here (the review: 11 layouts with script) | 9 layouts, 5 ms |
| One skip, 1.2 s, 24 tracks to come | not measured here (the review: 27) | 9 layouts, 7 ms |
| One skip, 1.2 s, 72 tracks to come | 178 layouts, 194 ms, with the reads already in one pass | 9 layouts, 15 ms |

The playing track: the position slider was a range control whose value and fill were set on
every frame, and each set was a layout. Now the control is moved a second at a time, unseen,
and the played part and the knob are drawn over it and moved by `transform` (`ui/Slider.svelte`,
`glide`). The skip: `lib/reflow.ts` read each row's place right after it set the row before it
moving, which made the browser lay the list out once for every row; it now reads every place
first and leaves rows alone that were out of sight and still are. The 72-track row "before" was
taken after that change and before the slider's, so it shows the slider's share alone.

The edge loop of a carried row read the list's place on every frame (finding 07); it now reads
it once for the carrying and again when the list changes size (`pod/Queue.svelte`). That one is
not measured here.

## Taking the measurements again

1. `pnpm -C apps/desktop exec vite --port 1420` for the laboratory, and
   `node scripts/motion/frame-sink.mjs target/motion 8791`.
2. Run `scripts/motion/record-queue.js` and `record-scenes.js` through the Playwright tool's
   `browser_run_code_unsafe` with the file; set their `RUN` or `LABEL`.
3. Build the laboratory program and run `node scripts/motion/pace.mjs <label> <x,y> [port]`
   with a place on each display to be measured (see CLAUDE.md for `ORCA_DEV_AT` units). Each run
   shows a window for about fifteen seconds; the person's own pointer does not move.

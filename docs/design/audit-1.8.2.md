<!-- <wtl> project: orca | file: docs/design/audit-1.8.2.md | author: watchthelight </wtl> -->
# Audit for 1.8.2: what a hostile review of 1.8.0 found, and what was done

After 1.8.0 was published the owner handed over a review that had set out to break it. Its
verdict was that 1.8.0 should not have been released as it stood: seven confirmed defects,
three of them rated high. Each one was
checked against the code before anything was changed. All seven were there. Reading around
them turned up more of the same kind, and the owner added two notes of his own while the work
ran. This page is the table, with the test or probe that holds each row.

Version 1.8.1, between the two, is a different fault (the player scripts of a released
program could not be called) and has its own notes: docs/releases/v1.8.1.md.

## How it was run

| Where | What it is | Status word for its results |
| --- | --- | --- |
| `pnpm test` in apps/desktop, on every commit | 198 tests in 22 files. New for this version: the two phone pages as shipped, loaded in jsdom against a made-up Pod with a clock the test moves (`webcontrol-page.test.js`, 48 tests), the relay's room (`control-room.test.js`, 5), the queue's news and moves as pure functions (`lib/queue.test.ts`, 33), Friends (`lib/friends.test.ts`, 9) | Passed simulation |
| `cargo test` | The session's guest and host through a refused second move (`crates/session/tests/pod.rs`, 9 tests), the phone server's policies, state cap and refusal reasons (`webcontrol` in the shell, 10), the friends client reading the service's answer to a request | Passed simulation |
| Laboratory pages in a headless browser (`scripts/motion/queue-stress.js`) | The real queue component with a made-up Pod that answers late, refuses the nth command (`refuse=move:2`) and can run ahead of its host as a guest's engine does (`ahead=1`, answers in both orders) | Passed simulation |
| The two phone pages in a headless browser with touch, 390 by 844, under the policies Orca and the relay send them with (`scripts/probes/webcontrol-page.js` against `scripts/probes/webcontrol-mock.mjs`) | What only a browser shows: that the policy lets the page's one script run and nothing else, finger taps, sizes of targets, 500 rows | Passed simulation |
| The laboratory build in the test machine (`scripts/vm/vm-capture.ps1`) | The Tauri program with simulated players at 100, 125, 150 and 200 percent | Passed simulation |
| Spotify, TIDAL, a real phone, two computers, a screen reader | Not run | Not tested |

Nothing was run on the owner's desktop, and no player was started or steered.

## The review's seven

| # | Review | Was | Now | Held by |
| --- | --- | --- | --- | --- |
| 1 | High: false confirmation | The phone page counted copies of a track in the queue. An add whose answer was lost became "Added" as soon as anyone's copy of that track arrived | "Added" is said only on the Pod's `ok: true` for this request. A lost answer says "No response. Check the queue before retrying." and stays, whatever the queue shows afterwards | `webcontrol-page.test.js` (both pages); probe: after the queue showed the track the line and the button were unchanged, 1 row added |
| 2 | High: duplicate submissions | The Add button was live while it showed "Added" for 1.6 s, and while its request was unanswered. The desktop row had no guard either | A button whose request is unanswered, or that shows "Added", takes no press (`aria-disabled`, focus kept). The same for Remove on the phone, for a desktop row and for "Add all" | Tests as above; probe: three finger taps on Add, 1 row; three on Remove, 1 row gone and no error line |
| 3 | High: wrong queue announcement | Stood at 4, moves to 3 and to 2 sent quickly, the host takes the first and refuses the second: Orca said "moved to position 2" | A move is said once per row, when nothing of this side is still unanswered, with the place the host's list gives. The engine's view carries the count of this side's unanswered queue changes (`queue.unanswered`) | `movesToSay` in `queue.test.ts`; `with_nothing_drawn_in_the_guest_shows_the_queue_of_the_host` in the session tests; queue-stress: said once, "Low tide moved to position 3", on a host and on a guest's engine with the answer before and after the queue |
| 4 | Medium: stale search results | A search that failed left the results of the search before it on show and usable | Results of an older text go inert when the text changes. A failed search clears them, keeps what was typed and shows "Try again" (96 by 44) | Tests; probe: 1 older result before, 0 after, text kept, focus back in the field after "Try again" |
| 5 | Medium: quotation marks cut button names | A title went into `aria-label="..."` written as text. With the page's policy allowing inline script, a crafted title could also have carried a handler | Rows are built with DOM calls. The page's one script runs by a nonce made new for every response; there are no handler attributes | Tests with three hostile titles; probe under the real policy: the title shown as text, both buttons named in full, a handler written into markup refused by `script-src-attr`, nothing ran |
| 6 | Medium: 50 rows, silently | `slice(0, 50)` of a queue that can hold 500 | Every row, the count in the heading ("Up next (500)"). Through the relay the host cuts the state to 60 KiB and the page says "Showing the first 120 of 500 tracks." | Rust test for the cap; probe: 500 rows on show in 518 ms on the home-network page and 212 ms on the relay page, no entrance animation played |
| 7 | Medium: adjacent swap names the wrong track | When two neighbours change places, either may have been carried. The first candidate was named | Reported as a swap: "Low tide and Night drive changed places", both rows marked | `changeOf` in `queue.test.ts`; queue-stress: 2 rows marked, and a far move is still named as one track |

The numbers in the last column are from the run on the final code. The 120 of 500 is what the
mock was told to cut to; how many rows fit in 60 KiB depends on the titles.

## Found alongside

| # | Where | Was | Now | Held by |
| --- | --- | --- | --- | --- |
| 8 | Relay room | A call answered 504 after 10 s stayed queued. A host that asked later still carried out a command the phone had been told got no answer | The call is taken out of the room when its wait runs out. Not live until the Worker is deployed | `control-room.test.js` (fails without the one line); `relay-local.mjs` on a Worker run on this computer |
| 9 | Phone page | One command without an answer dimmed the whole page as out of reach | The line says "No response from Orca." and the page stays usable. Out of reach is said when the state itself stops arriving | Probe: not dimmed after one lost command; dimmed, then "Connected again", when the mock went away and came back |
| 10 | Phone page | The play button showed the wanted state at once, and a state that arrived before the command's answer flipped it back | A state asked for before a command's answer is not drawn and is asked for again | Tests |
| 11 | Phone page | A fault while drawing one state stopped every later update without a word | The page keeps asking, and after three says "This page stopped updating. Reload it." | Tests |
| 12 | Phone library | A long playlist showed its first page as if that were all of it | "Show more" by pages; a library with more playlists than one answer says so | Probe: 3, 6, then 9 rows and no further button |
| 13 | Desktop queue | Your own "Clear queue" was announced as "8 tracks were removed" | "Queue cleared" when the clear was yours and the host's queue is empty. A refused clear says nothing | queue-stress |
| 14 | Desktop queue | After your own shuffle, or a refused one, another listener's reorder went unsaid for 1.5 s | One answered shuffle of yours covers one new order, and a refused one covers none | queue-stress: nothing said after your own, "The queue order changed" after theirs 700 ms later, in both cases |
| 15 | Add tracks | "Add all" said "The queue is full." for every list added in part | It says how many were added and the Pod's own reason | `strings/library.ts`, read in the laboratory |
| 16 | Friends | "Request sent" when the service had answered that the two are friends | "You're friends." The shell passes the service's answer on instead of dropping it | Rust test of the answer; laboratory with `already=1` |
| 17 | Friends | "Cancel request" on a list older than their yes ended the friendship: the service has one call for both | The list is read first. If they accepted, nothing is sent and the page says "Sam accepted your request. You're friends now." | `cancelOf` in `friends.test.ts`; laboratory with `accepted=1`: 0 removals sent |
| 18 | Settings | A switch stayed flipped when its save failed. A usage choice that could not be saved gave no reason: the line was made and never shown | The box shows what is saved, and both switches say why ("Couldn't save this choice: network") | The Settings page in a headless browser with a shell that refuses the save: both boxes back, both lines shown |
| 19 | Settings, the owner's note | A Spotify row under Sign-in that said no sign-in is needed | Sign-in lists a service only if it has a sign-in. Spotify's state and Open button are under Music player, where they were | Laboratory and the test machine's captures |
| 20 | Queue, the owner's note | The focus ring was drawn on the inner button: 408 px wide with an 8 px corner inside a row of 602 px with the row's own corner | The ring is the row's: 602 px, the row's corner, and none after a pointer press | Measured in the headless page before and after |
| 21 | Queue | Every row's buttons were named "Remove" and "Move to top" | "Remove Low tide", "Move Low tide to top". The tooltip keeps the short word | `strings.test.ts`; read from the page |

## Why seven defects passed a green build

The phone page had no test that ran by itself. A probe driven by hand looked at it, and it
looked at what the author expected. The swap test asserted only that some change was reported,
not which track. The move announcement was read from the list as drawn, which on a guest is
ahead of the host. Each of the three is now held by a test.

One number needs its caveat: the new page tests were also run against the 1.8.0 pages, and 44
of 48 failed. That is not a count of defects. Many fail only because a sentence or an id
changed.

## Wording

Every sentence of the app and the phone page was read again against five rules, and
docs/design/wording-1.8.2.md lists each one that changed, before and after. No test bans a
word. Tests hold what a sentence claims.

## Captures in the test machine

Eighteen screens at each of four scales, from a laboratory build of the pages after the
wording pass (two later changes, the names of a row's buttons and the line for a usage choice
that could not be saved, do not show in a still): Settings, Friends, Add tracks, a Pod with
eight tracks and a failed join at 1100 by 740; home, the intro, Settings, Join a Pod, three
Pods, Add tracks, Sync, Friends and the Web Control panel at the minimum size of 880 by 600;
the compact player twice. The pictures are outside the repository, in
`C:\OrcaVM\caps-182-<scale>`.

| Scale | Pictures | Windows as drawn, in pixels | What was seen |
| --- | --- | --- | --- |
| 100 percent | 18 | 1102 by 742, 882 by 602, 362 by 162 | Sign-in lists TIDAL only. Nothing cut or overlapping |
| 125 percent | 18 | 1377 by 927, 1102 by 752, 452 by 202 | The same layout, sharp |
| 150 percent | 18 | 1654 by 1097, 1324 by 904, 544 by 244 | The same. The larger window is cut at the machine's screen: 1097 high where 1112 would be |
| 200 percent | 18 | 1928 by 1099, 1764 by 1099, 724 by 324 | The machine's screen is shorter than Orca's smallest window at this scale, so both sizes are cut to 550 units of height, 50 under the minimum. The Pod still holds: the title wraps to two lines, four queue rows show, no control is lost. Settings scrolls |

Against 1.8.0: the thirteen screens at the smallest size and in the compact player that were
also captured for 1.8.0, at 100 and at 150 percent, were compared pixel by pixel (a pixel
counts when it is more than 10 levels off). Six are identical at both scales: both compact
players, Add tracks, Friends, the intro, and the Pod of three with long names. The other
seven differ in at most 0.68 percent of their pixels, and each difference was looked at: the
picture line in Settings ("Using your color."), the line under Hosted Pods, the hint in the
Web Control panel, the version in the corner of the home screen, and running numbers (the
position in the track, the sync readings) on the three Pod screens.

Only a still at one moment is compared here. Nothing about motion follows from it.

## Found and left alone

- A call the host had already taken when the relay's 10 seconds ran out is still carried out.
  The page does not claim otherwise ("Check the queue before retrying"). An id that the host
  echoes would make a retry safe; it changes the command format and has to work with older
  hosts behind a newer page, so it was not done here.
- The Same Wi-Fi page shows no covers and no longer asks for them. Its policy has no
  `img-src`, and docs/legal/privacy.md says of that mode that nothing goes over the internet.
  Covers there are a change to that sentence, which is the owner's.
- docs/legal/privacy.md still names the setting "Look for updates by itself". The interface
  says "Check for updates automatically". Legal text was not edited.
- The drag handle of a queue row is named "Drag to reorder" in every row. It is not in the tab
  order (the keyboard moves a row with Alt and the arrow keys).
- The phone's library reads one answer of playlists and albums. When there are more it says
  so; it does not page them.

## Not tested

- Any of this with Spotify or TIDAL. No released version since 1.5.5 had been run against a
  real player before it was published, which is how 1.8.1's fault lasted seven releases.
- A real phone, a real touch screen, two computers.
- A screen reader. Names, roles and live regions were read from the page, not listened to.
- The deployed relay. The Worker still serves the page of 1.8.0 until the owner says to
  deploy. The new one was driven on this computer only (`scripts/probes/relay-local.mjs`
  against `wrangler dev`, with the script as phone and as host): the page came under a policy
  whose nonce was the script's and was new for each answer, a call went to the host and back,
  a call nobody took was answered 504 after 10 seconds, and the host that asked next was
  handed the following call and not that one. Passed simulation.
- `scripts/motion/pace.mjs`, `scripts/e2e/two-instances.mjs` and the network records
  (docs/evidence/network): each needs a window on the owner's desktop. This version changes no
  browser argument, page address or transport setting.
- Recordings. The evidence is stills and the values the probes returned.

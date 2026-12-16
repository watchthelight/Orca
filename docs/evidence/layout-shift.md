<!-- <wtl> project: orca | file: docs/evidence/layout-shift.md | author: watchthelight </wtl> -->
# Content that arrives late and moves what is on show

Taken on 2026-12-15 on the development machine, on branch `qobuz`, with
`scripts/motion/layout-shift.mjs`. The script lists the browser's own "layout-shift" records for
a page: every element already on show that changed its place, where it stood and where it stands.
The "before" rows were taken with an earlier copy of the same watcher, before it was put in the
repository.

Status: Passed simulation. The pages were the design laboratory (made-up data, with every answer
of the friends desk and the accounts list 300 ms late: `slow=300`) and a test copy with the
simulated player (`ORCA_DEV_PLAYER=sim`). Nothing here was measured against a live music service
or the live friends service, and no player was started, loaded or moved.

## What moved, and what was done

| Where | Before | Cause | After |
| --- | --- | --- | --- |
| Settings, Friends tab | code and add groups at 741 ms, requests and list at 1044 ms, the month at 1350 ms, which pushed all of them 100 px down | three readings shown one after the other | one arrival, 0 movements |
| Friends screen | groups came in two steps | the same | one arrival, 0 movements |
| A friend's page | "Remove" stood at 236 px, then at 474 px when the numbers came | the numbers were read after the page was on show | what is under the name waits and arrives as one, 0 movements |
| Opening a friend's page from Settings | the page jumped up 52 px | Refresh stood above both views and left | Refresh belongs to the list, 0 movements |
| Settings, Profile | the line under the picture buttons moved 16 px and the buttons grew from 36 to 80 px | Discord, the accounts and the kept picture were read one after the other | read in one go when the app starts, 0 movements |
| Settings, Music player | the sign-in group moved 61 px | the accounts list came late | 0 movements |
| Settings, Privacy | the switches moved 16 and then 24 px | the usage choice and Discord's state came late | 0 movements |
| Every screen, first 150 ms of a page | labels changed their width by 3 to 8 px | text was drawn in the fallback face and then in Orca's | the faces are read before the first screen is built, 0 movements |
| Add tracks, a second search | the old results moved 32 px down and back | the "Searching" line entered the list's flow | the line is for the screen reader while results are on show, 0 movements |

Not measured, changed by reading the code: a track row keeps the room of its heart and of its way
into a playlist while those are still being read (they come after the results), and the Join
screen's list of hosted Pods hangs under one line of fixed height, so the field above does not
move when the list comes. Both need a signed-in library and a friend who hosts to be seen; the
simulated player answers at once and has neither.

## How Settings stands complete in its first frame

`apps/desktop/src/lib/known.ts` keeps what the screens last read from the shell, in memory. The
app reads the friend settings, the usage choice, Discord's state, the accounts and the picture
choices once when it starts. A tab that still lacks a reading is laid out and not seen, and comes
in as one over the time of a change of state (150 ms); after 1.5 s it shows whatever it has.

## The sweep

33 laboratory states, 1.5 s each, one command:

    node scripts/motion/layout-shift.mjs --port <port> --ms 1500 --lab home --lab name ...

home, name, intro, join, hosting, asking, connecting, waiting, pod-empty, playing, playing-guest,
paused, away, add, sync, playing with the chat panel, with the phone panel, compact, with eight
people, over-left, over-ended, over-unreachable, join-failed, starting, support, friends, and the
seven tabs of Settings: 0 movements in sight in 32 of them. In "starting" the label of the button
crosses from "Create a Pod" to "Connecting" in place, which is meant (lib/enter.ts, `label`).

In the test copy with the simulated player: the start of the app, the six pages of the intro, the
seven tabs of Settings, Friends, Join, a Pod with its queue, Add tracks with three searches, the
chat and phone panels, the invite, the compact player and back, and the end of the Pod. 0
movements that did not follow a press; after a press only labels that changed their words.

Out of sight and left alone: inside the closed sun dial the way back moves 32 px when a cover
arrives, as its own note says it does (`--all` lists it).

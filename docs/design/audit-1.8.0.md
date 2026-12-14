<!-- <wtl> project: orca | file: docs/design/audit-1.8.0.md | author: watchthelight </wtl> -->
# Audit for 1.8.0: one track from search to playback

The owner asked for an audit before any change: follow one track from search to playback, with
two listeners changing the queue at once, and then review the writing and the visual hierarchy.
This page is the table that came out of it, with what was measured before and after each change.

## How it was run

| Where | What it is | Status word for its results |
| --- | --- | --- |
| Laboratory pages in a headless browser (`?lab=...`, `scripts/motion/queue-stress.js`) | The real components with a made-up Pod that can answer late, refuse, and take another listener's changes (`lag`, `refuse`, `window.__lab`) | Passed simulation |
| The two phone pages against `scripts/probes/webcontrol-mock.mjs`, driven by `scripts/probes/webcontrol-page.js` at 390 by 844 | The pages as shipped, with a made-up Pod behind both transports | Passed simulation |
| The laboratory build in the test machine (`scripts/vm/vm-capture.ps1`) | The Tauri program with simulated players, at 100 and 150 percent | Passed simulation |
| Spotify, TIDAL, a real phone, two computers | Not run for this version | Not tested |

Nothing here was run on the owner's desktop, and no player was started or steered.

## Findings

"Before" is the source at a75a41b (version 1.6.2). Every "after" is Passed simulation unless the
row says otherwise.

| # | Finding | Kind | Before | What a listener meets | Decision | After |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | A drag while a guest inserts above | Missing | The carried row sat 86 px off the pointer and the drop sent no move | The track jumps away from the hand and the change is lost | Draw the host's list with unanswered changes replayed by row id (`lib/queue.ts`), place the carried row from the layout | 0 px off the pointer, the move is sent, the row lands between the rows under the pointer |
| 2 | Holding a track at the edge of the list | Missing | 0 px scrolled | A long queue cannot be reordered past what is on screen | Scroll while a row is held within 36 px of an edge | 526 px scrolled in the last run, 0 px off the pointer |
| 3 | Alt+Up right after a drop | Inconsistent | Focus lost, the key press lost | Keyboard and pointer do not mix | Keep focus by row id across list changes | The row moves once more, focus stays, "moved to position 2" is said once |
| 4 | Escape, a lock, or the track removed, during a drag | Inconsistent | Escape with focus elsewhere did nothing; a lock left three rows pushed aside; a removal left two | The queue looks broken until the Pod screen is left | Cancel on Escape from the window, on a lock and on removal, and say why | Nothing sent, nothing left pushed aside, "The host has locked the queue." |
| 5 | A refused move | Inconsistent | "moved to position 3" was announced before the answer and again after the refusal | A screen reader is told the opposite of what happened | Announce after the host's answer only | Nothing claimed while waiting; the row goes back, focus kept, the reason is said |
| 6 | Waiting for the host | Missing | No sign that a change is unanswered | A guest on a slow link cannot tell a pending change from an accepted one | Dim the row and say "Waiting for host" after 180 ms, never sooner | Opacity 1 at 90 ms, 0.5 at 700 ms with a 900 ms host, 1 after the answer |
| 7 | Who changed the queue | Missing | Another listener's add, removal or move arrived silently | "Which track moved, who added it" has no answer | Say it in the live region and mark the row for 1.4 s | "Friend added Weightless", "Low tide was removed"; the first visible row moved 0 px |
| 8 | "Added" in Add tracks | Inconsistent | Shown at the press | A refused add reads as done | Show "Adding" after 180 ms and "Added" on the answer | Nothing at 90 ms, "Adding" at 440 ms, "Added" after the answer (lag 700 ms) |
| 9 | A guest's line in the host's view | Inconsistent | Cut 16 px short by a negative margin: "Reconnect...", "Invite one ..." | Status words unreadable at 880 and 1100 wide | Let the line use the width it has | 0 px cut at 1100; a 40 character name still gives way with an ellipsis |
| 10 | Phone page: heading | Inconsistent | "ORCA", forced to capitals, with a dot and "control" | The name is Orca | "Orca" | Read from both pages |
| 11 | Phone page: the queue under changes | Inconsistent | Every change rebuilt every row: 0 of 5 rows kept, 12 entrances replayed, focus lost | A tap lands on a row that was just replaced | Keep rows by item id | 7 of 7 rows kept, 1 entrance (the new row), focus on the same button |
| 12 | Phone page: "Added" | Inconsistent | Said at the tap, and kept after a refusal. The home page read the HTTP status, which is 200 for a refusal | A listener believes a track is queued that is not | Read `ok` in the Pod's answer | "Add" while waiting, "Adding" after 180 ms, "Added" on yes |
| 13 | Phone page: refusal against a lost answer | Missing | Both ended in the same button | After a lost answer the track may be queued; adding again doubles it | Say each beside the button. A lost answer points at the queue and settles when the queue shows the track | "Not added. The Pod did not accept that." with 0 rows added; "No answer from Orca. Look at the queue before you add it again." turning to "Added" with 1 row added |
| 14 | Phone page: Play now and Remove | Inconsistent | Remove was drawn inside the row that plays the track, 44 by 36 | A miss by a few pixels plays instead of removing | Two buttons side by side | 279 by 64 and 44 by 44, each with its own name |
| 15 | Phone page: failed search | Inconsistent | Nothing said, same as no matches | The listener retypes a query that was fine | Say which it was, keep the typed text, clear the line on the next good answer | Three different lines, text kept |
| 16 | Phone page: safe areas | Inconsistent | Bottom only | The heading sits under a notch when the phone is held sideways | All four sides | Read from the style |
| 17 | Phone page: a request without an answer | Missing | The button waited for ever | No recovery but reloading | Give up after 12 s (15 s through the relay) | Not tested with a real timeout: the mock breaks the answer off instead |
| 18 | Friends: "Ask", "Asked", "Take back" | Inconsistent | Beside "Ask to join", which asks a host for a place | Two different requests share one verb | "Send request", "Request sent", "Cancel request"; "Ask to join" stays | Read from the screen; a test keeps the two apart |
| 19 | Friends: request sent, list not read again | Inconsistent | The failure of the second step replaced the success of the first, and the form cleared its field by comparing English text | "Request sent" never shows although it was sent | Keep the two outcomes apart (`changeThenRead`), offer Refresh | "Request sent" stays, the field clears, Refresh is offered |
| 20 | "Copied" after a refused copy | Inconsistent | Friends and Settings said it either way | The listener pastes something else | Say what happened and select the text | Allowed: "Copied". Refused after that: "The code was not copied. It is selected, so Ctrl+C copies it.", selection is the code |
| 21 | The menu on a guest | Inconsistent | Named "What Sam can do", over switches that hold for every guest | The host believes one guest was restricted | "Guest options"; "All guests" over the switches; the name on Remove | Tooltip "Guest options", spoken "Friend, guest options" |
| 22 | About: the license | Inconsistent | "PolyForm Noncommercial 1.0.0" | Wrong since 1.5.5 | The title of LICENSE, held by a test | "Orca Source License 1.0" |
| 23 | "The host has locked this." | Inconsistent | Said for every refusal of that kind | A lock is claimed that the screen does not show | Name the lock only when the view confirms it | Four cases in `standing.test.ts` |
| 24 | Search refused by the service | Inconsistent | Told Spotify listeners about a user list that no longer applies | A recovery step that cannot work | Send only TIDAL listeners to the sign-in | Test in `standing.test.ts` |
| 25 | Web Control panel in the app | Inconsistent | Styled with names of tokens the app does not have: the back arrow was a dot, the two choices looked like headings, and "Scan this" stood there before there was anything to scan | The host cannot tell what is a button | The app's own type and buttons; each choice's cost under it | Captured at 880 by 600 |
| 26 | Lines that repeat their control | Inconsistent | Sign-in said twice that Spotify needs none; Privacy opened with a sentence about the policy above the button that opens it | More to read, nothing more known | Cut | Captured |
| 27 | The update question during a Pod | Inconsistent | "End the Pod and update" for host and guest alike | A guest is told the Pod ends | Host: "End Pod and update". Guest: "Leave Pod and update" | Test in `strings.test.ts` |
| 28 | Intro: privacy lines | Inconsistent | "only when you do something" followed by a line about automatic update checks | The two lines contradict each other | The order and the words of the policy's short version | Read from the screen |
| 29 | The queue grip | Missing | 24 by 32 | A small target for the most frequent drag | Take a press on 40 by 56, the row's own height and gaps | Probed: no overlap with the next row or the cover |
| 30 | Group headings in Friends and Join | Inconsistent | They carried a class that only Settings styles, so they fell back to the browser's heading: 22 px bold under a 16 px screen title | "Hosted Pods" and "Your friend code" outweigh the screen they are part of and the action beside them | Two alternatives were set against the baseline at 880 by 600: (A) the label Settings uses, 12 px semibold in the soft color; (B) 14 px semibold in the main color. A was taken: one kind of group label in the whole app, the title leads, and two more rows fit | Captured; names and actions now carry the weight |
| 31 | Buttons with the same name in Friends | Inconsistent | Two "Remove" buttons, told apart only by position | A screen reader user cannot tell whom a button removes | The visible word first, then the person: "Remove: Kai" | Read from the page: no control without a name on Friends, the Pod screen or the phone page |
| 32 | Soft text on a bright cover | Missing | 4.4 to 1 at the lightest half percent of the queue column (`scripts/probes/backdrop-contrast.py`, captures of 2026-12-13 and again of 2026-12-14) | The artist line and the times are the hardest text to read over the brightest covers | Soft text from 82 to 85 percent of the main color under Luminous | 4.6 to 1 on the bright cover, 5.1 or more on the other five; the main text is unchanged at 5.6 or more |

## What works and stayed

- Clocks, offsets and the instrument strip use tabular digits (`.controls__clock`, `.strip`,
  `.row__time`), read from the computed style.
- The press scale of 0.97, the staged entrances and the cover that fades only when the picture
  changes are as they were. The phone page uses the same press scale.
- Compact mode, the sync readout and the queue's place beside the stage are unchanged.

## Where Orca differs on purpose

These were looked at against the four videos' advice and kept on the owner's word.

| What | Why it stays |
| --- | --- |
| Sunrise before playback, Luminous with a sharp cover over the blurred one after | The owner's direction for this audit: "Keep yellow-peach Sunrise until confirmed playback, then Luminous" |
| The dots in the instrument strip and in the line under a name (the service, a dot, "Host") | They separate measured values in one line of mono type; the owner called meaningful indicators intentional |
| "Made with love, by Bash", the artist credit and its link | The owner's word, twice in this audit |
| "End Pod" for the host, "Leave Pod" for a guest | The difference says who is affected |
| "No audio is sent between you. Each of you hears the music from your own app." | It reads like a contrast for effect, but it is the one fact that tells a new listener why both need a player, so it was left as written |
| No heading "Listen together." on Home | docs/prompts/owner-messages.md: "I'd also remove the \"Listen together.\" heading". The intro's page of that name is now "How Orca works" |

## Found and left alone

- docs/legal/privacy.md names the setting "Look for updates by itself". The interface calls it
  "Check for updates automatically". The policy was not edited: legal text is the owner's.
- The live sky is on the branch `sky` and is not in this version.

## Not tested

- Any of this with Spotify or TIDAL, on a real phone, with touch, or between two computers.
- A screen reader. The live regions and names were read from the page, not listened to.
- 125 and 200 percent scaling. `vm-capture.ps1` now takes both values; no captures were made.
- `scripts/motion/pace.mjs`. It opens a window on a real display, and the owner's desktop was
  off limits for this audit.
- The network records (docs/evidence/network) were not taken again, for the same reason. This
  version changes no browser argument, page address or transport setting.
- The relay's phone page against a real host. The Worker was deployed on the owner's word on
  2026-12-14, and the page it serves was read back and compared with the source. No phone and
  no Pod were behind it.
- `scripts/e2e/two-instances.mjs`, the run of two real windows through a Pod. It opens the tray
  menu at the pointer and takes the foreground on the desktop.
- Recordings. The evidence is stills and the numbers the probes returned.

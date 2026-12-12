<!-- <wtl> project: orca | file: docs/evidence/e2e/README.md | author: watchthelight </wtl> -->

# Two Orca windows through a whole Pod

Run on 2026-12-12 with `scripts/e2e/two-instances.mjs`. The times inside the files are UTC. Every
number below is copied from the file named next to it, or the text says that no file was kept.

The script starts two Orca windows on one machine and takes them through a Pod the way two people
would: one creates it, the other joins with the code and is let in, tracks are added, playback is
steered from both sides, the queue is edited from both sides, the guest leaves and comes back with
the link, and the host ends the Pod. Each window has its own engine, and the two are joined by the
real link. The script clicks and types in Orca's own windows only. It never drives a music player.

## Results

| Pairing | Status | File |
| --- | --- | --- |
| Spotify hosts, TIDAL joins | Passed live | `live-spotify-host.json` |
| TIDAL hosts, Spotify joins | Passed live | `live-tidal-host.json` |
| Spotify with Spotify | Not tested | |
| TIDAL with TIDAL | Not tested | |
| Simulated players on both sides | Passed simulation | `sim.json` |
| Simulated players, built pages under the release policy | Passed simulation | `bundle-sim.json` |
| Spotify hosts, TIDAL joins, built pages under the release policy | Passed live | `bundle-live.json` |

A live pass here was made with the real Spotify and TIDAL programs on one machine, within the
limits listed under "Reading these numbers" at the end. The two same-service pairings need a
second machine or a second account and were not run. The last two rows are the same Pod on the
built pages and have their own section below.

## Machine and programs

- Windows 11 Pro build 26200, Intel Core Ultra 9 275HX, 24 logical processors, 31.4 GB of memory,
  WebView2 runtime version 159.0.4402.55. Other programs were open.
- `target/debug/orca.exe` from `cargo build -p orca-desktop`, with its pages served by the vite
  development server. The source is that of commit `1e5c4f8`; the run in which Spotify hosts was
  made a few minutes before that source was committed. This is not the release build.
- The two runs on the built pages used the same debug program at the source of commit
  `74250ed`, with the pages from `pnpm -C apps/desktop build`.
- The desktop programs: Spotify version 1.3.13.2972 and TIDAL version 2.48.0.0. The TIDAL account
  plays an excerpt of 30 or 60 seconds of each track, so the seeks went to 8 percent of the track
  (`--seek 0.08`).
- Both players were at 1 percent in the Windows volume mixer during the live runs. The script
  sets that and puts the volumes back.
- TIDAL's catalog was searched with the development credentials from the environment. Orca has no
  access to Spotify's catalog yet (issue #2), so the Spotify side got its tracks by link.

The simulated run:

```
node scripts/e2e/two-instances.mjs
```

The two live runs, the second with `--host tidal --guest spotify --out target/e2e/live-tidal-host`:

```
node scripts/e2e/two-instances.mjs --players live --host spotify --guest tidal --listen 10 --seek 0.08
  --tracks "Subwoofer Lullaby|Mice on Venus|Living Mice|Haggstrom"
  --queries "C418 Subwoofer Lullaby|C418 Mice on Venus|C418 Living Mice|C418 Haggstrom"
  --links "spotify:track:2hLRXbh7TwezpksciMibG1|spotify:track:1gXIOLjnh36fww7bdZ1NhK|spotify:track:5NkhjCiXwRdadCqbkZqdsj|spotify:track:0Ncumev5aG7HZHsKrgFYCq"
```

## Files

| File | What it holds |
| --- | --- |
| `sim.json` | the scenario with simulated players and a made-up catalog, started 12:47:41 |
| `live-spotify-host.json` | Spotify as the host's player, TIDAL as the guest's, started 12:40:18 |
| `live-tidal-host.json` | TIDAL as the host's player, Spotify as the guest's, started 12:43:35 |
| `bundle-sim.json` | simulated players on the built pages under the release policy, started 14:12:45 |
| `bundle-live.json` | Spotify as the host's player, TIDAL as the guest's, on the built pages under the release policy, started 14:13:42 |
| `seek-lag-spotify.txt` | output of `scripts/probes/seek-lag-probe.ps1 -App Spotify`, 12 seeks |
| `seek-lag-tidal.txt` | output of `scripts/probes/seek-lag-probe.ps1 -App TIDAL -Seeks 8 -LowMs 3000 -HighMs 12000` |

The five `.json` files are the script's `result.json`, unchanged. In the two `.txt` files the
first line is this repository's file header, added afterwards, and the line ends were changed to
line feeds. Nothing else in them was touched.

The script also takes pictures of both windows. The pictures of the live runs show the cover of a
commercial album and are not kept here.

## What the files say

All 20 steps held in each of the first three runs. The time each step took, in milliseconds:

| | Step | `sim.json` | `live-spotify-host.json` | `live-tidal-host.json` |
| --- | --- | --- | --- | --- |
| 1 | both windows open on the start screen | 493 | 502 | 487 |
| 2 | host creates a Pod | 7291 | 6755 | 6706 |
| 3 | copy code answers on the page | 156 | 171 | 171 |
| 4 | guest asks to join with the code | 1092 | 1044 | 1045 |
| 5 | host lets the guest in | 390 | 374 | 408 |
| 6 | host adds two tracks and the first one plays on both sides | 1489 | 5447 | 4917 |
| 7 | both players stay on the Pod's position (12 s simulated, 10 s live) | 14467 | 16557 | 16521 |
| 8 | guest pauses and both players stop | 297 | 568 | 594 |
| 9 | guest plays and both players go on | 488 | 486 | 345 |
| 10 | guest adds a track to play next and the host sees who added it | 570 | 1048 | 1393 |
| 11 | host skips and both players change to the next track | 1102 | 4024 | 3986 |
| 12 | host seeks and both players follow | 7817 | 7534 | 7801 |
| 13 | guest seeks and both players follow | 7988 | 7504 | 8112 |
| 14 | host adds a third track and the guest drags it to the top | 1259 | 1914 | 1720 |
| 15 | host moves a track to the top with its button | 34 | 50 | 25 |
| 16 | guest removes a track and it leaves both queues | 33 | 33 | 33 |
| 17 | host locks the queue and the guest's add control says why | 234 | 350 | 350 |
| 18 | guest leaves and the host keeps the Pod | 332 | 420 | 424 |
| 19 | guest comes back with the link and is let in without a question | 1179 | 764 | 732 |
| 20 | host ends the Pod and the guest is told | 613 | 646 | 1464 |

How far each player was from the Pod's position, in milliseconds: the position the player
reported minus the position the Pod's timeline said it should have. Median, then lowest to
highest. A negative number is a player behind the Pod. The values are under `measured` in each
file.

| When | Whose player | `sim.json` | `live-spotify-host.json` | `live-tidal-host.json` |
| --- | --- | --- | --- | --- |
| While following (`following`) | host | -26 (-27 to -26) | -71 (-72 to -71) | 8 (7 to 8) |
| | guest | -26 (-27 to -26) | -2 (-2 to -2) | -79 (-80 to -79) |
| After the host's seek (`after_seek`) | host | 9 (9 to 9) | 23 (23 to 24) | -8 (-9 to -8) |
| | guest | 9 (9 to 9) | -1 (-2 to -1) | -42.5 (-43 to -42) |
| After the guest's seek (`after_guest_seek`) | host | 5 (4 to 5) | -49 (-50 to -49) | -3.5 (-4 to -3) |
| | guest | 6 (5 to 6) | -4.5 (-5 to -4) | 47 (47 to 48) |

The following rows have 24 samples in the simulated run and 20 in the live runs, taken over the
listening time. The rows after a seek have 8 samples each, taken over 4 seconds once both sides
showed "In sync" again.

| Measured | `sim.json` | `live-spotify-host.json` | `live-tidal-host.json` |
| --- | --- | --- | --- |
| Sync state of both sides in all three parts | locked | locked | locked |
| Corrections made, host and guest | 0 and 0 | 0 and 1 | 1 and 0 |
| Both sides in sync again after the host's seek | 3672 ms | 3396 ms | 3664 ms |
| Both sides in sync again after the guest's seek | 3694 ms | 3389 ms | 3910 ms |
| Both timelines when paused | 14642 ms and 14642 ms | 18246 ms and 18246 ms | 17253 ms and 17253 ms |
| Path between the windows | direct | local | local |
| Round trip the transport reports for the path | 4.3 to 6.0 ms | 4.9 to 6.0 ms | 5.2 to 6.1 ms |
| Round trip of the clock exchange | 0.42 to 0.43 ms | 0.40 to 0.46 ms | 0.41 to 0.44 ms |
| Host clock minus guest clock, as the guest estimates it | -0.66 to -0.64 ms | 0.44 to 0.47 ms | 0.49 to 0.57 ms |
| Uncertainty of that estimate | 0.21 to 0.24 ms | 0.21 to 0.25 ms | 0.21 to 0.29 ms |
| Correction threshold in force | 120 ms | 120 ms | 120 ms |

The one correction in each live run was made on the side that plays through TIDAL.

## Seek lag

`scripts/probes/seek-lag-probe.ps1` seeks a playing player back and forth and prints how long each
seek took by the player's own reports. Orca aims that far ahead when it moves a running player.

| Player | Seeks | By the first report | By the last report within 1500 ms | File |
| --- | --- | --- | --- | --- |
| Spotify | 12 | 8 ms (5 to 21) | 175 ms (114 to 240) | `seek-lag-spotify.txt` |
| TIDAL | 8 | 14 ms (5 to 43) | 30 ms (19 to 43) | `seek-lag-tidal.txt` |

Spotify answers a seek twice. The first report comes within about 30 ms and says the seek took
almost no time. A second report follows 114 to 240 ms after the seek and moves the position back
by that much. The second one is the one that holds, so Orca starts Spotify's lead at 180 ms
(`seek_lead_guess` in `apps/desktop/src-tauri/src/pod.rs`) and leaves TIDAL at the general
starting value of 30 ms.

An earlier run of the same probe against Spotify, also 12 seeks, ended with these two lines:
first report 7 ms (5 to 21), last report 189 ms (113 to 222). Its output was not saved to a file,
so its single seeks are not on record.

## The built pages under the release policy

The three runs above loaded their pages from the vite development server: source files served
one by one, without the release program's content security policy. The release program carries
the bundle that `pnpm -C apps/desktop build` writes, under the policy in
`apps/desktop/src-tauri/tauri.conf.json`. It has no debugging port, so the script cannot click
in it.

`scripts/e2e/serve-bundle.mjs` covers the pages and the policy, and not the program. It serves
the built bundle on the port the debug program loads from and sends the policy from
`tauri.conf.json` as a response header, with a report address added. The WebView reports every
resource the policy blocks, and the server writes each report to a file. With `--policy-reports`
the Pod script reads that file in a 21st step, and the run fails when anything was blocked
during the Pod. The same step then makes the host's window break the policy twice on purpose,
with a style attribute and with a picture from another site, and waits for both reports. An
empty file could otherwise also mean that reports do not arrive.

```
pnpm -C apps/desktop build
node scripts/e2e/serve-bundle.mjs
node scripts/e2e/two-instances.mjs --policy-reports target/e2e/csp-reports.jsonl --out target/e2e/bundle
```

The live run had the options of the first live run above, with `--policy-reports` and
`--out target/e2e/bundle-live` added.

| Measured | `bundle-sim.json` | `bundle-live.json` |
| --- | --- | --- |
| Steps that held | 21 of 21, in 48 s | 21 of 21, in 63 s |
| Blocked by the policy during the Pod | 0 | 0 |
| Blocks made on purpose that were reported | `style-src-attr`, `img-src` | `style-src-attr`, `img-src` |
| While following, host's player | -43 (-45 to -43) | -19.5 (-21 to -19) |
| While following, guest's player | -44 (-45 to -43) | 8 (8 to 9) |
| After the host's seek, host's player | 6.5 (6 to 7) | -22 (-22 to -21) |
| After the host's seek, guest's player | 6 (6 to 7) | 3 (2 to 3) |
| After the guest's seek, host's player | 6 (6 to 7) | -32 (-32 to -32) |
| After the guest's seek, guest's player | 6 (5 to 7) | 2 (2 to 2) |
| Sync state of both sides in all three parts | locked | locked |
| Corrections made, host and guest | 0 and 0 | 0 and 1 |
| Both sides in sync again after the host's seek | 3395 ms | 3672 ms |
| Both sides in sync again after the guest's seek | 3667 ms | 3146 ms |
| Both timelines when paused | 14818 ms and 14818 ms | 17433 ms and 17433 ms |
| Path between the windows | local | local |

The player rows are milliseconds from the Pod's position, median and range, as in the tables
above.

In the live run each window showed the cover its own player gave it and the backdrop drawn from
that cover. The pictures were looked at and are not kept, for the reason given under "Files".
A simulated Pod shows no covers on the built pages, because the drawn covers of the made-up
catalog belong to the development pages. So the way a cover takes through the policy (fetched by
the shell, handed to the page as a blob, read back from a canvas for the backdrop's brightness)
is covered by the live run only.

What this leaves out: the program was the debug build, and the policy came from a response
header. In the release program Tauri applies the policy itself. That program was started and
its home screen captured (`docs/evidence/startup/README.md`), and no Pod has been driven in it.

Seven runs were made against the built pages on 2026-12-12. Times are UTC.

| Started | Players | Outcome | File |
| --- | --- | --- | --- |
| 13:37 | simulated | passed, 20 steps | not kept |
| 13:41 | simulated | failed at step 14 | not kept |
| 13:57 | simulated | passed, 20 steps | not kept |
| 14:02 | Spotify hosts, TIDAL joins | passed, 20 steps | not kept |
| 14:08 | Spotify hosts, TIDAL joins | passed, 20 steps | not kept |
| 14:12 | simulated | passed, 21 steps | `bundle-sim.json` |
| 14:13 | Spotify hosts, TIDAL joins | passed, 21 steps | `bundle-live.json` |

The first five had no policy step yet. After each of them the report file was read by hand and
was empty. The run of 13:37 used an earlier copy of the server that was not kept.

The run of 13:41 failed with "never happened: both queues have the new order": the guest's drag
did not move the row. The pictures of both windows showed the queue as it was before the drag,
with no row dimmed and no notice. The cause was not found. The same drag was then repeated 43
times in one simulated Pod, with a copy of the script that does only that step and is not kept,
and it moved the row every time. The owner was working on the machine during the run. Real
pointer input in a test window ends a drag the script is making, which fits what the pictures
showed and is still a guess.

Reading the drag code for that failure turned up a fault of its own: a row whose drag lost the
pointer stayed dimmed until the next release on a handle. That is fixed in commit `566a635`.

In the run of 14:02 the script recorded 20303 ms as the guest's position after the guest's
seek, next to 6000 ms for the host. It had read the guest's view before the host's answer
reached it. The pictures taken after the next step showed 0:15 in both windows. The step now
waits until both sides show one place (commit `5cfedc6`).

## Runs whose files were not kept

Each run writes over the result of the one before. Four earlier live runs of the same day, all
with Spotify as the host's player, are known only from the session's log:

- 12:07, failed at step 6. The script gave up with "never happened: both players play the first
  track" and Orca showed "The player took too long to load the track." The Spotify program had
  stopped answering the Windows media controls. It was restarted and the fault did not come back.
- 12:17, passed. The script had 19 steps then. The guest's seek was added after this run.
- 12:29, passed, with Spotify's lead set to 220 ms. While following, the host's player was 12 ms
  behind and the guest's 11 ms ahead. After the guest's seek the host's player sat 99 ms ahead.
  The probe above was written because of that number, and the lead was set to 180 ms.
- 12:36, failed at step 11. The script gave up with "never happened: both players play the next
  track" and Orca showed "The player loaded a different track." For a moment after a skip Spotify
  reports the new title together with the old length. Orca now waits a second and a half for the
  two to agree before it calls a track wrong (`mismatch_patience` in
  `crates/players/src/win/player.rs`, commit `01f6136`). While following in this run, the host's
  player was 19 ms ahead and the guest's 8 ms behind.

The two live runs recorded above came after that change.

## Reading these numbers

- A position here is what a player reports through the Windows media controls. Nothing in these
  files measures sound. Two players that report the same position can still be audibly apart.
- Both windows ran on one machine. The path was local and both sides read the same clock, so the
  clock offset near half a millisecond and the short round trips say nothing about two homes. A
  Pod between two machines over the internet has not been run.
- Orca corrects a player only when it is more than the threshold from the Pod's position, and the
  threshold was 120 ms. That is why a player 71 or 79 ms behind while following was left alone.
  In both recorded live runs that player was Spotify. Where it settles differs from run to run:
  in the earlier runs it was 12 ms behind and 19 ms ahead, and in the three live runs on the
  built pages 13, 89 and 19.5 ms behind. Only the last of those three is in a kept file.
- After a seek the Spotify side was between 49 ms behind and 47 ms ahead. Spotify takes 114 to
  240 ms to act on a seek and Orca aims 180 ms ahead, so one seek can land about 65 ms to either
  side.
- The simulated player sat 26 ms behind while following in `sim.json` and 43 to 44 ms behind
  in `bundle-sim.json`. The cause has not been looked into.
- The transport's round trip for the path is about ten times the round trip of the clock
  exchange on the same link. The two are measured by different parts of the program, and the gap
  between them has not been looked into either.
- The TIDAL account played excerpts, so no track was followed past its first minute on that side.
- Step 6 and step 11 take four to five seconds in the live runs because that is how long the two
  players need to load a track by link and report it.

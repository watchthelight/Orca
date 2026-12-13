<!-- <wtl> project: orca | file: docs/evidence/e2e/README.md | author: watchthelight </wtl> -->

# Two Orca windows through a whole Pod

Run on 2026-12-12 with `scripts/e2e/two-instances.mjs`. The times inside the files are UTC. Every
number below is copied from the file named next to it, or the text says that no file was kept.

The script starts two Orca windows on one machine and takes them through a Pod the way two people
would: one creates it, the other joins with the code and is let in, tracks are added, playback is
steered from both sides, the queue is edited from both sides, the guest leaves and comes back with
the link, and the host ends the Pod. Each window has its own engine, and the two are joined by the
real link. The script clicks and types in Orca's own windows only. It never drives a music player.
Since commit `f4290e9` part of the Pod is steered from the two tray icons ("The tray icons").

A Pod between two computers, with the time each step took on each side, has its own record:
[two-machines.md](two-machines.md).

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
| Simulated players, built pages under the release policy, after the link work | Passed simulation | `bundle-sim-4ae3ef8.json` |
| Simulated players, built pages under the release policy, with the tray icons | Passed simulation | `bundle-sim-f4290e9.json` |
| Simulated players, built pages under the release policy, with the compact player | Passed simulation | `bundle-sim-fa6b27f.json` |
| Simulated players, development pages, with the question about closing the window | Passed simulation | `dev-sim-close-question.json` |
| Simulated players, development pages, after sign-in and the ignored-relay note went in | Passed simulation | `dev-sim-sign-in.json` |
| Simulated players, built pages under the release policy, with that question, the wider Pod column and the new darkening of the cover | Passed simulation | `bundle-sim-21c64aa.json` |

A live pass here was made with the real Spotify and TIDAL programs on one machine, within the
limits listed under "Reading these numbers" at the end. The two same-service pairings need a
second machine or a second account and were not run. The last two rows are the same Pod on the
built pages and have their own section below. The row after them is that Pod once more, at the
source that the first tag is meant for ("After the link work"). The row after that has six more
steps, taken on the tray icons ("The tray icons"), and the last row one more in the compact
player ("The compact player").

## Machine and programs

- Windows 11 Pro build 26200, Intel Core Ultra 9 275HX, 24 logical processors, 31.4 GB of memory,
  WebView2 runtime version 159.0.4402.55. Other programs were open.
- `target/debug/orca.exe` from `cargo build -p orca-desktop`, with its pages served by the vite
  development server. The source is that of commit `1e5c4f8`; the run in which Spotify hosts was
  made a few minutes before that source was committed. This is not the release build.
- The two runs on the built pages used the same debug program at the source of commit
  `74250ed`, with the pages from `pnpm -C apps/desktop build`.
- The run with the tray icons used the debug program and the built pages at the source of
  commit `f4290e9`.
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
| `bundle-sim-4ae3ef8.json` | simulated players on the built pages under the release policy, after the link work, started 18:34:30 |
| `bundle-sim-f4290e9.json` | simulated players on the built pages under the release policy, with six steps on the tray icons, started 19:55:01 |
| `bundle-sim-fa6b27f.json` | simulated players on the built pages under the release policy, with one more step in the compact player, started 20:48:41 |
| `dev-sim-close-question.json` | simulated players on the development pages, 27 steps, with the question about closing the window answered in step 11, started 21:11:04 |
| `dev-sim-sign-in.json` | simulated players on the development pages, 27 steps, after the sign-in commands and the ignored-relay note went in; a stand-in run has no sign-in, so it shows only that nothing else broke. Started 2026-12-12T22:19:02.724Z |
| `bundle-sim-21c64aa.json` | simulated players on the built pages under the release policy at `21c64aa`, 28 steps, started 21:23:01 |
| `silent-window.json` | a run that was made to fail: the guest's browser was suspended on purpose, started 18:29:27 |
| `seek-lag-spotify.txt` | output of `scripts/probes/seek-lag-probe.ps1 -App Spotify`, 12 seeks |
| `seek-lag-tidal.txt` | output of `scripts/probes/seek-lag-probe.ps1 -App TIDAL -Seeks 8 -LowMs 3000 -HighMs 12000` |

The nine `.json` files are the script's `result.json`, unchanged. In the two `.txt` files the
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
the Pod script reads that file in one more step at the end, the 21st then, and the run fails
when anything was blocked during the Pod. The same step then makes the host's window break the
policy twice on purpose, with a style attribute and with a picture from another site, and waits
for both reports. An empty file could otherwise also mean that reports do not arrive.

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

## After the link work

The work on invitation links and on the page of a hidden window (commits `08dd146` to `001e49e`)
came after every run above. Later on 2026-12-12 the simulated Pod was run again on the built
pages under the release policy, with the debug program and the pages at the source of commit
`4ae3ef8` and the socket probe around it (`../network/pod-sim.json`):

```
node scripts/e2e/two-instances.mjs --linger 20
  --policy-reports target/e2e/csp-reports.jsonl --out target/e2e/retake-sim
```

| Measured | `bundle-sim-4ae3ef8.json` |
| --- | --- |
| Steps that held | 21 of 21, in 68 s, 20 of them the wait that `--linger` adds at the end |
| Blocked by the policy during the Pod | 0 |
| Blocks made on purpose that were reported | `style-src-attr`, `img-src` |
| While following, host's player | -25 (-26 to -25) |
| While following, guest's player | -26 (-26 to -25) |
| After the host's seek, host's player | 4 (4 to 4) |
| After the host's seek, guest's player | 4 (4 to 4) |
| After the guest's seek, host's player | 3 (3 to 4) |
| After the guest's seek, guest's player | 3 (2 to 3) |
| Sync state of both sides in all three parts | locked |
| Corrections made, host and guest | 0 and 0 |
| Both sides in sync again after the host's seek | 3631 ms |
| Both sides in sync again after the guest's seek | 3618 ms |
| Both timelines when paused | 14861 ms and 14861 ms |
| Path between the windows | direct |

Four runs were made for it. Times are UTC.

| Started | Outcome | File |
| --- | --- | --- |
| 18:02 | failed at step 3 after 723 s, because the guest's window had stopped answering | not kept |
| 18:18 | passed, 21 steps | not kept |
| 18:29 | failed at step 7 after 48 s, as intended: the guest's browser was stopped on purpose | `silent-window.json` |
| 18:34 | passed, 21 steps | `bundle-sim-4ae3ef8.json` |

The runs of 18:02, 18:18 and 18:34 wrote to one folder, so the files of the last one replaced
the others. Read from the file of the 18:18 run before that: while following, the host's player
was 30.5 ms behind and the guest's 45.5 ms, and the path was local.

### A window that stopped answering

The run of 18:02:42 held step 1 in 473 ms. In step 2 the host created its Pod and the script
asked both windows for a picture. The guest's window did not answer. The script had no time
limit on a window's answers then, and it waited 709.5 s. When the picture came the invitation
code had run out, the host's page said "The code has expired." and offered "New code", and step
3 failed on the missing "Copy code" button.

Read while the script waited:

- Both main windows were visible, not minimized and where the script had put them.
- The host's debugging port answered, and its page called itself visible. The guest's port took
  a connection and gave no answer within 8 s.
- Over 5 s none of six processes used any processor time: both copies of `orca.exe`, both
  browser processes and both GPU processes.
- Windows counted the guest's `orca.exe` as responding. A capture of its window showed the home
  screen, fully drawn.
- Of the windows inside the guest's main window, the one the GPU process presents into (class
  "Intermediate D3D Window") was 1536 by 1080 pixels. The host's was 1100 by 740, the size of
  the page, and in a later ordinary start both were. The guest's GPU process had used 2.6 s of
  processor time and the host's 0.4 s.

At 18:14:33 the guest's browser went on by itself and gave the picture it had been asked for.
Read afterwards:

- System Informer's list of the browser process's threads, taken 18 s later, had none
  suspended. Two threads had been started during the wait, at 18:12:42 and 18:13:43. A burst of
  new ones began at 18:14:33.111, six of them in `oneauth.dll`, the sign-in library in the
  runtime's folder.
- In the guest's profile folder several databases that a browser opens shortly after its start
  carry the time 18:14:33. One file that the host's profile wrote at 18:07:42, five minutes
  after the start, was written in the guest's at 18:14:33.
- Windows' System log has no entry between 18:00 and 18:16, so no reset of the display driver.
  The Application log has no hang report, and the profile's folder for crash reports is empty.
- Windows' log of its Microsoft account service has a token request to Microsoft's account
  server at 18:02:45, three seconds after the two windows started, with the answer at 18:02:46.
  The service stopped itself at 18:05:46, three minutes after that answer, and started again at
  18:14:33 with the next request.

So the guest's browser stood still from a few seconds after its start, and it moved again in
the second in which the account service next started. The runtime asks that service for a token
when it starts (`../network/README.md`, "What the runtime does by itself"), and here two
browsers started in the same second. That the guest's browser was waiting for an answer on that
path fits the times. It was not seen: nobody read what the browser's main thread was waiting
for, and which program made the request of 18:14:33 is not known. A `tasklist`, a PowerShell
read of the screens and of the browser's version, and the thread list were all started by the
session in that second, and none of them is known to reach that service. The owner was not at
the machine.

Nothing in Orca's own code explains it: in an ordinary start the shell tells the webview
nothing about visibility (those calls run on a change only), the guest's `orca.exe` went on
answering, and the socket probe does not open or stop the processes it watches. That is
reading, not measurement.

It did not happen again in eleven further starts of the pair: two whole runs, the run that was
stopped on purpose, six starts of 28 s each, and two starts for measurements of the windows. Two
of them, by their times, needed a token request of their own, as the stalled one did.

### What the script does about it

`send` in `scripts/e2e/two-instances.mjs` now gives a window 30 s for an answer. After that the
step fails with the side and the request in its message. The script then prints one line for
each process of that window, with its kind, its processor time and the states of its threads
(`scripts/probes/process-threads.ps1`), puts the lines into `result.json` under `silent`, and
ends everything the windows started.

The run of 18:29 tried that. In the middle of step 7 the guest's browser process was suspended
from outside, with `NtSuspendProcess` from a script that is not kept. The run failed about 30 s
later with "guest: the window did not answer Runtime.evaluate within 30 s" and listed the
browser with "64 Suspended" threads, next to six processes whose threads waited as usual
(`silent-window.json`).

A suspended browser also looked different from the stalled one. A capture of its window came
back blank in one try, with 2 colors in a sample, and did not come back within two minutes in
another, where the stalled window's capture showed the page. So the stall was probably not a
process stopped from outside. That rests on one try each.

If a window stops answering again, the thread states are in the script's output. The next thing
to read is what the browser's main thread waits for, before anything else is started on the
machine.

## The tray icons

After the tag the tray menu got its Pod entries (commits `845bc07` and `4e7f232`): host or
guest, one line on how the Pod stands, play or pause, resync, and leaving or ending the Pod. The
script got six steps that read the menus and use them. With the policy step a run now has 27.

A tray menu is no part of a page, so the debugging port does not reach it.
`scripts/probes/tray-menu.ps1` posts the icon's hidden window the message Windows sends it for a
right click on the icon, and the program opens its menu as it does for a person. The probe reads
the open menu with the menu calls of Windows and closes it. To choose an entry it posts the
command Windows posts for a click on that entry, so everything from the menu event on is the
program's own path. An entry that is greyed out is never chosen. Each reading puts the menu on
screen at the pointer for a moment, and the test window takes the foreground for it.

```
node scripts/e2e/two-instances.mjs --policy-reports target/e2e/csp-reports.jsonl --out target/e2e/bundle-tray
```

The six steps, with the time each took in `bundle-sim-f4290e9.json`:

| | Step | ms | What has to hold |
| --- | --- | --- | --- |
| 10 | both tray icons say what their window measured | 4011 | Each menu reads, from the top: Open Orca, Host or Guest, the line for the sync state, Pause, Resync, End Pod or Leave Pod, Quit. The sync line is compared with the lock state the same window reports at that reading. Both read "In sync" |
| 11 | host's window goes to the tray, and Pause on its icon stops both players | 2214 | The host's window is closed to the tray and its page calls itself hidden. Pause on the host's menu pauses both players. Both menus then read "Connected" and offer Play. Open Orca brings the window back |
| 12 | guest plays on the tray icon and both players go on | 921 | Play on the guest's menu starts both players |
| 13 | guest resyncs on the tray icon and both players are held again | 4511 | Resync on the guest's menu. Both sides were locked again 3918 ms later |
| 14 | host chooses End Pod on the tray icon, is asked first and says no | 822 | The window asks "End Pod?" with the line "This ends the Pod for Friend too.". After Cancel the Pod is open and plays on both sides |
| 26 | a host who is alone ends a Pod on the tray icon and is not asked | 6085 | After the first Pod both menus read "Not in a Pod". The host creates a second Pod. Its menu reads "Waiting for your friend", with "Nothing is playing" greyed out where Play would be. End Pod ends it without a question, and the menu reads "Not in a Pod" again |

The rest of the run, in the terms of the tables above:

| Measured | `bundle-sim-f4290e9.json` |
| --- | --- |
| Steps that held | 27 of 27, in 67 s |
| Blocked by the policy during the Pod | 0 |
| Blocks made on purpose that were reported | `style-src-attr`, `img-src` |
| While following, host's player | -28 (-28 to -27) |
| While following, guest's player | -27.5 (-29 to -27) |
| After the host's seek, host's player | 0 (-1 to 0) |
| After the host's seek, guest's player | -0.5 (-1 to 0) |
| After the guest's seek, host's player | 7 (7 to 8) |
| After the guest's seek, guest's player | 7 (6 to 8) |
| Sync state of both sides in all three parts | locked |
| Corrections made, host and guest | 0 and 0 |
| Both sides in sync again after the host's seek | 3657 ms |
| Both sides in sync again after the guest's seek | 2869 ms |
| Both timelines when paused | 14985 ms and 14985 ms |
| Path between the windows | direct |

Before the first run the probe was tried on one debug copy that was in no Pod. It read "Open
Orca", "Not in a Pod" greyed out and "Quit", and Quit chosen through it ended the program within
3 s. No file was kept of that.

Five runs followed. Times are UTC.

| Ended | Outcome | File |
| --- | --- | --- |
| 19:46 | failed at step 10. The script expected a menu without the dividing line between the status lines and the actions. The menu was as built | not kept |
| 19:47 | failed at step 11. The script looked up the word "Connected" under a wrong name. Both players had paused and the menu read as it should | not kept |
| 19:49 | passed, 27 steps | not kept |
| 19:51 | passed, 27 steps. The first run with the host's window in the tray for step 11 | not kept |
| 19:56 | passed, 27 steps | `bundle-sim-f4290e9.json` |

The first four ran on the working tree that became commits `845bc07` to `f4290e9`. The last
used the debug program and the pages built at `f4290e9`.

What this leaves out:

- The players were simulated. The tray entries were not used with Spotify or TIDAL.
- The probe starts where Windows hands the program the click. Where the icon sits on screen and
  a click on it by hand were not part of a run, and neither was the keyboard in the menu.
- In step 14 the script says no. The End Pod button of that question was not pressed. The Pod
  screen's own End Pod ends the Pod in step 25.
- Play, pause and resync on the icon can be refused, for one when the host locks playback
  between two readings of a guest's menu. The window then comes up and the Pod screen says why.
  No run brought a refusal about.
- Quit in a Pod was not chosen on the icon. The question it leads to is older than this work
  and is in no step either.

## The compact player

The compact player is the Pod in a window of 360 by 160 (commits `65c5893`, `bcb5ade` and
`eeffa32`). The script got one step that takes the host's window through it (`fa6b27f`). With
the policy step a run now has 28.

Whether a window is kept above others, and whether its edge can be pulled, is nothing a page
knows. `scripts/probes/window-state.ps1` reads it from Windows: the rectangle of the window
titled "Orca" in the process it is given, the part the page draws in, the scale of the display,
and the styles for "above other windows" and "has an edge to pull". It reads and sends nothing.

```
node scripts/e2e/two-instances.mjs --policy-reports target/e2e/csp-reports.jsonl --out target/e2e/bundle-compact
```

Step 15, "host's window becomes the compact player, steers both players and comes back", took
2273 ms in `bundle-sim-fa6b27f.json`. What has to hold, in order:

1. The host presses "Compact player" on the Pod screen. The part of the window the page draws
   in becomes 360 by 160 in the design's units, and the window has no edge to pull, is not kept
   above other windows and is not maximized.
2. The page offers "Full window", and a picture of both windows is taken.
3. Pause in the compact player pauses both players, and Play starts both again.
4. "Always on top" is pressed and Windows says the window is kept above others. It is pressed
   again and Windows says it no longer is.
5. "Full window" is pressed. The window has the rectangle it had before step 1, has an edge to
   pull again, and the Pod screen is back with its "Compact player" control.
6. The Pod is open and plays on both sides.

The record of that step holds the two sizes and the scale: 360 by 160, then 1100 by 740, on a
display at 100 percent.

The rest of the run:

| Measured | `bundle-sim-fa6b27f.json` |
| --- | --- |
| Steps that held | 28 of 28, in 68 s |
| Blocked by the policy during the Pod | 0 |
| Blocks made on purpose that were reported | `style-src-attr`, `img-src` |
| While following, host's player | -28 (-29 to -27) |
| While following, guest's player | -26 (-27 to -26) |
| After the host's seek, host's player | 8 (7 to 8) |
| After the host's seek, guest's player | 8 (7 to 8) |
| After the guest's seek, host's player | 8 (7 to 8) |
| After the guest's seek, guest's player | 7.5 (7 to 8) |
| Sync state of both sides in all three parts | locked |
| Corrections made, host and guest | 0 and 0 |
| Both sides in sync again after the host's seek | 3669 ms |
| Both sides in sync again after the guest's seek | 3403 ms |
| Both timelines when paused | 14847 ms and 14847 ms |
| Path between the windows | local |

Two runs were made, both passed. The first, at 20:44 UTC, used the development server and the
working tree that became `fa6b27f`, had 27 steps and no policy step, and its file was not kept.
The second is the one on record, with the debug program and the pages built at `fa6b27f`.

Before the runs the compact player was looked at on a real window through the design
laboratory, which draws one screen in one state: playing, paused, nothing playing, a host
alone, somebody asking to join, a guest who is cut off, a Pod that is over, and the laboratory's
bright, saturated, one-color and missing covers. A scratch script pressed the three controls on
one laboratory window and read the window after each: from a window of 1100 by 740, from a
maximized window, and on a display at 150 percent, where the page's picture was 540 by 240
pixels for the same 360 by 160. Each time the window came back to the rectangle it had, and
the maximized one came back maximized. No file was kept of those looks.

What this leaves out:

- The players were simulated. The compact player was not used with Spotify or TIDAL.
- The controls were pressed through the debugging port. Nobody pressed them by hand, nobody
  dragged the compact player, and the keyboard was not used in it.
- The run was on a display at 100 percent. At 150 percent only the laboratory window was looked
  at.
- A join request was answered in the compact player in no run. That state was looked at in the
  laboratory only, where the buttons do nothing.
- The window grows back by itself for a question that has to be answered: quitting from the
  tray, End Pod from the tray, an invitation link opened during a Pod. No run brought one of
  those about while the window was compact.
- A refusal, or a window that cannot be changed, is said in the compact player's line. No run
  brought one about.
- Whether a window kept above others stays above a program that fills the whole screen was not
  looked at.

## The players' own catalogs, live

2026-12-13, one computer, both real players, `scripts/e2e/two-instances.mjs --players live`
with `--queries` and without `--links`, test copies started with `ORCA_DEV_ACCOUNTS=off`. No
sign-in and no client secret were in reach, so every search and every lookup went through the
players' own pages (decision 0009). The result files stayed outside the repository: their
pictures show album covers.

| Run | Host | Guest | Result | Steps |
| --- | --- | --- | --- | --- |
| 04:47 UTC | TIDAL | Spotify | Passed live | 27 of 27 |
| 05:08 UTC | Spotify | TIDAL | Passed live | 27 of 27 |

Numbers from the two `result.json` files, player position minus the Pod's position:

| | TIDAL hosts | Spotify hosts |
| --- | --- | --- |
| Host creates a Pod | 3662 ms | 3704 ms |
| Guest joins with the code | 3468 ms | 1605 ms |
| First track plays on both sides | 2278 ms | 3732 ms |
| Host skips, both on the next track | 2219 ms | 2161 ms |
| Following for 10 s, host median | -10 ms | -14 ms |
| Following for 10 s, guest median (minimum) | -58 ms (-59) | 14 ms (-131) |
| Corrections while following, host and guest | 0 and 0 | 0 and 2 |
| Held again after the host's seek | 6833 ms | 3649 ms |
| Held again after the guest's seek | 3661 ms | 3392 ms |

These are positions the players report, on one computer. Nothing here says what was heard: both
players were muted in the second run, and TIDAL in the first.

Six more runs of that night failed or were stopped, and three faults came out of them. The
fixes are in the same commit as this record.

- Spotify gives a track two lengths. A track its page loaded paused shows 208562 ms in the
  media controls, and 208563 ms once it plays. Orca tells tracks apart by title, artists and
  length, took the second for another track, and after its patience ran out asked the Pod to
  go on to the next one. A development build now prints such a request, and the host's line of
  the run at 05:04 UTC reads "the player asks Skip ... it shows Other Playing". The first run
  in the table passed only because Spotify already held the first track from a test before it.
  The length a track landed with is now kept for it.
- TIDAL keeps a position it is given while paused, and goes there when it next plays, whatever
  track that is by then. Shown with `live load` and `live observe` on TIDAL alone: a track
  loaded at 50 s and never played, then another loaded at 0, began at 50.4 s. The load script
  now gives the start of the track too, when a position may still be kept.
- TIDAL writes its own level into the Windows mixer a moment after every track load: 0.01
  before a load, 0.16 after it. A volume chosen in Orca was lost at the next track. Orca now
  watches over the chosen level for two seconds after a load. A test cannot keep TIDAL at
  1 percent from outside for the same reason, and the script mutes both players instead.

A third run with TIDAL hosting and all three fixes was stopped by the owner during its last
step, after 26 steps had passed. It does not count as a run.

Not covered: a release program, two computers, a track played to its end.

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
- The simulated player sat 26 ms behind while following in `sim.json`, 43 to 44 ms behind in
  `bundle-sim.json`, 25 to 26 ms behind in `bundle-sim-4ae3ef8.json` and 27.5 to 28 ms behind in
  `bundle-sim-f4290e9.json`. The cause has not been looked into.
- The transport's round trip for the path is about ten times the round trip of the clock
  exchange on the same link. The two are measured by different parts of the program, and the gap
  between them has not been looked into either.
- The TIDAL account played excerpts, so no track was followed past its first minute on that side.
- Step 6 and step 11 take four to five seconds in the live runs because that is how long the two
  players need to load a track by link and report it.

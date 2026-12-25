<!-- <wtl> project: orca | file: PROJECT_STATE.md | author: watchthelight </wtl> -->
# Orca project state

Last updated: 2026-12-25.

## Published 3.1.54 (2026-12-25 23:44 UTC)

Tag v3.1.54 at 582d7b5. A patch release for the [web player skips](#web-player-skips-2026-12-23)
(#102), the [correction storms](#correction-storms-2026-12-25) (#103),
the [YouTube Music faults](#youtube-music-live-run-2026-12-25) below and
the late Qobuz load (#98). No audit increment. PR #95 is not in it.

- The upgrade step of the release workflow installs signed 3.1.53 first.
- The pre-commit run at 1054b60, with these version numbers in the
  tree, passed 1417 Rust tests with 40 ignored and 379 desktop tests
  with one expected failure.
- On the 3.1.54 native debug build, on a desktop that is not shown, with
  the simulated player, at Home: `net-surface.ps1 -Root orca-native
  -Seconds 40` saw Orca in 845 of 845 readings, no TCP listener, 6
  outgoing rows and no UDP binding. No Pod was open.
- Passed live. [Run 51864662046](https://github.com/watchthelight/Orca/actions/runs/51864662046)
  built and signed the native app. Windows startup, installation,
  uninstall and upgrade from signed 3.1.53 passed. The opening window
  still extended past the right and bottom edges in the screenshot of
  the 1024 by 768 desktop (#69).
- The draft notes matched docs/releases/v3.1.54.md. All three SHA-256
  sums matched the downloads. Authenticode showed a valid timestamped
  signature from the same publisher as 3.1.53. File and product versions
  were 3.1.54. The update example verified the signature and
  embedded-scripts.mjs checked 20 scripts. `gh attestation verify`
  matched the program, update list and notices to the release workflow,
  tag and commit.
- Passed live. The public update check from 3.1.53 offered 3.1.54,
  verified 40209680 bytes and placed the file in a scratch folder.
  sha256sum matched it to the draft. Asked as 3.1.54, it found nothing
  newer. No website or service deployment.
- Not tested. `scripts/probes/keyboard.py`: it needs the screen, which
  was in use. Two computers, and the fixes in a signed program with a
  real player.

## YouTube Music live run (2026-12-25)

On the owner's word: the YouTube Music page itself hosts a Pod, the
guest is a simulated player in the same program, the window is
minimized and the browser has its sound off (`--mute-audio`). Windows 11
build 26200, Edge 159, real attach scripts. The harness is not in the
repository. Keep 3.1.82 open. No audit increment.

- Passed live, at 131753a, signed in with Premium: three whole songs of
  126, 156 and 214 s with a pause and two seeks, 487 s. No skip. Two
  corrections by the host, of 456 and 222 ms just after a first start,
  none by the guest. Otherwise about 46 ms off.
- No page changed a song's artist or length under one id in that run, so
  the cause of the skips (#102) was not met live. It stays Passed
  simulation.

Three faults came out of it, fixed here:

- A YouTube Music host muted from Orca, with its window minimized, was
  paused by the browser 0.1 s after every start. Orca's mute is now the
  player at level 0. Passed live: the same Pod, muted and minimized,
  52 s, no correction, 41 ms off at most.
- A volume read from the page and written back came out quieter: 31 read
  as 9. Now 9, 31, 50 and 0 percent each read back as written, also
  while muted. Passed live on the signed-in page and on a signed-out one
  whose layout has no volume slider. Closed while muted, the signed-in
  page came back with its own volume.
- A song behind a long advertisement was given up after 30 s, tried once
  more, and the Pod started without that side about 65 s after the song
  was due. The advertisement seen took up to 190 s. The Pod now waits up
  to five minutes, and the host can start anyway. Passed live, signed
  out: behind 39 s of advertisement both sides started together. The
  host skipped a song during its advertisement and both sides held the
  next one 3 s later. The longer ones, a second one in a row, one that
  stands still and "Start anyway" are Passed simulation
  (`cargo test -p orca-session --test pod`).

A guest who joins or comes back during an advertisement, and a new host,
are told of it again (Passed simulation, `cargo test -p orca-engine
--test pod an_advertisement`).

In one more run the page did not answer for about 30 s, most of its
memory was paged out, and the Pod started without it. The next run did
not show it. The cause is not known.

While this computer compiled, the YouTube Music page fell behind by
100 to 350 ms now and then and was corrected. With nothing compiling it
slipped once, by 72 ms, in the 40 s watched signed out, and not at all in
the 52 s above.

Not tested: a page muted by its own button and minimized (the browser
pauses it), a signed-out page closed while muted, Chrome, two computers.

## Correction storms (2026-12-25)

The owner counted 24 corrections in one evening's Pod. Fixed in
crates/sync, crates/session, crates/engine and the Windows seek in
crates/players. Status: Passed simulation. Not run on a real player.
Keep 3.1.112 and 3.1.82 open. No audit increment.

What the review of the code found. Each has a test now. The seek tests
were written with the new code and were not run against the old one:

- A seek read back from the media controls was thrown away when the
  page answered more than 40 ms after the player had published. The same
  position was then sent again, up to five times, half a second apart,
  to a player that ran. Loads failed the same way ("timed out at seek")
  when the player stood at the start and published nothing.
- One report was enough for a correction. A read-only watch of Spotify
  on this computer saw a report every 4.5 seconds or so, and one that
  was 125 ms off by itself. The threshold is 120 ms.
- One slow seek on a busy computer was learned as what the player is
  like, so the next one missed the other way.
- A length that moved by a millisecond made a track another track, and
  the Pod skipped. #102 fixed that for the web players. Now a track is
  its title and artists, with a length within two seconds, everywhere.
- A second reading of the change found eight more faults, in it and
  around it. Among them: a seek of less than 60 ms in a web player or
  Qobuz was never published, so it was made again.

`crates/session/tests/stress.rs` plays Pods of nine tracks with pauses,
one of 71 minutes, on simulated players that are late, lose seeks and
report wrong places. 24 seeds a case, 288 starts a case, both sides
counted, `ORCA_STRESS_SEEDS=24 cargo test -p orca-session --test stress
-- --nocapture`. Before is b0e29f9 with the old resend in the stand-in
player. That switch was taken out of the test afterwards.

| Case | Corrections before, after | Jumps before, after | Off at 95 percent before, after |
| --- | --- | --- | --- |
| Steady, TIDAL host, Spotify guest | 48, 48 | 50, 50 | 90, 91 ms |
| Steady, web host, Spotify guest | 0, 0 | 6, 6 | 92, 92 ms |
| Busy, TIDAL host, Spotify guest | 607, 309 | 1678, 323 | 462, 135 ms |
| Busy, both Spotify | 601, 304 | 1983, 353 | 461, 138 ms |
| Busy, web host, TIDAL guest | 476, 293 | 1006, 295 | 413, 120 ms |
| Busy, rough link, both Spotify | 629, 328 | 2075, 371 | 458, 136 ms |

- No skip nobody asked for in any case. Before there was one, in the
  third. On a steady link no start or resume cost a side more than one
  correction.
- How often a real computer is as busy as the busy cases is not known.
  The real Pod's log names no single correction, so which of these
  faults made the 24 cannot be told. From now on the log has a line for
  each correction, seek, unconfirmed seek and lost track, with numbers
  and no titles (targets orca::sync and orca::players).
- Another program's media session: a read-only probe kept the same
  Spotify session with one present. That it makes Orca forget a track
  is not shown, and nothing was changed for it beyond the length rule.
- Not covered: a TIDAL track that shows the length of the one before it
  until it plays. Discord Sync keeps its finer threshold of 40 ms and
  so corrects more often than an ordinary Pod.

## Published 3.1.53 (2026-12-22 23:48 UTC)

Tag v3.1.53 at 8153bb6. A patch release for the
[TIDAL silent start](#tidal-silent-start-2026-12-22) at 36f195c. No audit increment. It also ships what main got after 3.1.52
(#52, #55 and #97). PR #95 and PR #98 are not in it.

- Read from `git diff v3.1.52` over apps/native and crates. The shipped
  program gets the reworked update code (one change at a time, and the
  new copy starts in its own folder) and one visible change: with Orca
  installed for the account, a portable copy no longer takes over the
  `orca` link scheme. The install, update and uninstall calls of #52 are
  in the program, and nothing in the native interface calls them for
  the installed copy. The new Friends and Settings pages are in the web
  shell only. The changes under crates/interface are tests.
- The upgrade step of the release workflow installs signed 3.1.52 first.
- On the 3.1.53 native debug build, `scripts/probes/keyboard.py OUT --host`
  passed. `net-surface.ps1 -Root orca-native -Seconds 48` saw Orca in 755
  of 1061 readings, no TCP listener, 12 outgoing rows, 16 UDP bindings
  and 14 brief sockets.
- The pre-commit run at 8de0ac7 passed 1379 Rust tests with 40 ignored
  and 379 desktop tests with one expected failure. The tree of 8153bb6
  is the same. CI on main passed before the tag.
- Passed live. [Run 51197966036](https://github.com/watchthelight/Orca/actions/runs/51197966036)
  built and signed the native app. Windows startup, installation,
  uninstall and upgrade from signed 3.1.52 passed. The opening window
  still extended past the right and bottom edges in the screenshot
  of the 1024 by 768 desktop. No local test VM was available, and the
  owner accepted the upgrade on GitHub's machine in its place.
- The draft notes matched docs/releases/v3.1.53.md. All three SHA-256
  sums matched the downloads. Authenticode showed a valid timestamped
  signature from the same publisher as 3.1.52. File and product
  versions were 3.1.53. The update example verified the signature and
  embedded-scripts.mjs checked 20 scripts. `gh attestation verify`
  matched the program, update list and notices to the release
  workflow, tag and commit. The digests, notes and tag were the same
  right before publication, and the public files equal the draft.
- Passed live. The public update check from 3.1.52 offered 3.1.53.
  `update fetch 3.1.52 target/update-from3152-a` verified 40141584
  bytes and placed the file in a scratch folder. sha256sum matched it
  to the draft. Asked as 3.1.53, it found nothing newer. No website or
  service deployment.
- Not tested. The TIDAL fix with TIDAL itself: the owner released it
  without that run. An update started from inside a 3.1.53 program,
  which needs a later release to find.

## Published 3.1.52 (2026-12-21 00:40 UTC)

Tag v3.1.52 at 668afae includes [Pod admission](#pod-admission-switch-2026-12-20)
at abe6dbd, [TIDAL fixes](#tidal-retest-2026-12-20) at 1be7147 and
[web player recovery](#youtube-music-retest-2026-12-20) at a637942.
The release pre-commit run passed 1367 Rust tests with 40 ignored and
379 desktop tests with one expected failure. Svelte reported no errors
or warnings. scripts/checks/protocol_fixtures.py checked 216 files.

- Passed live. [Run 50700597068](https://github.com/watchthelight/Orca/actions/runs/50700597068)
  built and signed the native app. Windows startup, installation,
  uninstall and upgrade from signed 3.1.51 passed. The opening window
  still extended past the right and bottom edges in the screenshot
  of the 1024 by 768 desktop. No local test VM was available.
- The draft notes matched docs/releases/v3.1.52.md. All four GitHub
  digests and all three SHA-256 sums matched the downloads. Authenticode
  showed a valid timestamped signature from the same publisher as
  3.1.51. File and product versions were 3.1.52. The update example
  verified the signature and embedded-scripts.mjs checked 20 scripts.
  `gh attestation verify` matched the program, update list and notices
  to the release workflow, tag and commit.
- Passed live. The public update check from 3.1.51 offered 3.1.52.
  `update fetch 3.1.51 target/audit52/update` verified 40149264 bytes
  and placed the file in a scratch folder. Get-FileHash matched it to
  the draft. No website or service deployment.

## Web player skips (2026-12-23)

A Pod could skip a song by itself while a member played from YouTube
Music. Fixed in crates/players/src/win/web.rs, which Apple Music and
SoundCloud share. Keep 3.1.82 open for a live run. No audit increment.

- The report of 2026-12-22 named a host on YouTube in Chrome. Orca's
  logs name neither skips nor track details, so they cannot confirm it.
  On that day the log at hand was a guest's, with Spotify.
- Orca tells tracks apart by title, artists and length. Any change of
  those for 700 ms counts as the member's own choice of another song.
  The YouTube Music script, run in Node against a stand-in page, gave the
  channel's name as the artist until the media session was filled, then
  the artist's name, under one track id. A length that moved by 21 ms was
  passed on too.
- A loaded track now keeps the details it landed with for as long as the
  page shows its id. Another id is still another track. An
  advertisement still shows no track.
- Passed simulation. `cargo test --locked -p orca-players --lib win::web`
  changes the artists, album, length and title under one id, shows a
  new id, and loads the next track. With the rule taken out, three of
  its 11 tests failed. `another_track_in_the_player_skips_the_pod` in
  crates/session/tests/follow.rs still passes.
- Not tested live. Not covered: a page that changes the id itself during
  a song, and Qobuz, whose own watcher in qobuz.rs has no such rule.

## Qobuz retest (2026-12-21)

On 769824f with this fix, Windows 11 build 26200 and the Qobuz app
8.3.0-b028, signed in. Run with `crates/players/examples/live.rs` and the
real attach scripts, on the owner's word. Qobuz's own volume was 0 and
its mixer sessions were muted. Its queue, index, position, volume and
mixer mute were put back and read back. Keep 3.1.87 open for a
link pasted into the app, a release the account may not stream and a
delay on a real slow network. No audit increment.

- Failed before the fix. A load that ended without an answer took its
  mute off and nothing paused the track. With the track held back 8 s,
  Orca gave up at 6.6 s, the track started at 8.6 s and played on until
  it was paused by hand. With the lookup held back 16 s, Orca gave up at
  14.6 s and the queue was replaced at 16.7 s. The delays were put into
  the page by a test script. The app's requests do not go through its
  page, so slowing the page's network changed nothing.
- Passed live after the fix. The late track was paused 45 ms after
  the app reported it playing. The late lookup left the player alone. A
  load that was overtaken by a newer one did not replace it. Orca
  now keeps the mute for up to 30 s after such a load and pauses the
  track if it comes. Another track playing, a new load, a play or a
  change of the mute ends the wait. The mute itself was not measured,
  because the mixer was muted for the run.
- Passed live. Loads of "Sweden" took 340 to 750 ms in six runs and
  stopped paused at 60 s. Three wrong recordings were refused by title.
  Two ids that are not in the catalog were refused and the player kept
  its track.
- The script half is in the private Orca-attach repository, pinned in
  the release workflow at fa4c809. It has not shipped.
  `cargo test --locked -p orca-players --lib qobuz` passed 7 tests.

## YouTube Music retest (2026-12-20)

At a637942 on Windows 11 build 26200 with Edge 159.0.4402.72. Keep
3.1.82 open for Google sign-in persistence, actual background playback
and recovery with the service after closing its window. No audit
increment. The release uses a patch version.

- Failed before the fix. Restart closed the entire browser. The second
  tab reported `unrelated tab still open: Closed`. Restart now closes
  the player page and waits for it to go away. Multiple matching
  player tabs block control and restart until only one remains.
- Passed in Edge with a disposable profile and a local page. The page
  reported visible. During the restart another tab stayed open and its
  silent audio clock advanced. The replacement page had a new tab ID
  and read back the saved storage marker. No account or track was used.
  Ran `cargo test --locked --workspace --all-targets --quiet --
  youtube_music_restart_leaves_the_other_tab_playing --ignored --nocapture`
  and repeated the exact test twice with the player test binary.
- Passed `cargo test --locked --workspace --all-targets --no-fail-fast --
  youtube_music win::web::tests a_closed_page each_player_has_its_own_port
  admission_switch` with 12 player, two engine and one catalog test.
  A brief timeout leaves the player alone. After five seconds without
  an answer, the next failed poll clears playback and ad status. A
  fresh reading restores the player. Position comparisons now use
  the same measurement time as the published position.
- On the 3.1.52 native debug build, `scripts/probes/keyboard.py OUT --host`
  created and ended a Pod with a simulated player and checked the
  playing fixture. Both runs logged a tray icon removal warning on
  exit on the isolated desktop. `net-surface.ps1 -Root orca-native
  -Seconds 48` saw Orca in 829 of 1027 readings, no TCP listener,
  13 outgoing rows, 16 UDP bindings and 18 brief sockets.

## TIDAL retest (2026-12-20)

Passed simulation at 1be7147 on Windows 11 build 26200 with Cargo
1.99.1. Get-Item on TIDAL.exe reported 2.49.0.0. Get-Process found
no running TIDAL player. It stayed closed. Keep 3.1.77 open for a
live restart, exact playback, seek and volume check. No audit increment.

- Failed before the fix. A shuffled album page put disc two first,
  a gap before track three gave a skip count of one, and a missing
  mixer reading counted as stable enough to release the startup mute.
- Passed simulation. Mock API replies checked album page order by
  disc and track, exact recording IDs, repeated playlist entries,
  multiple pages and incomplete metadata. An ambiguous position
  leaves the track available without a skip count.
- Local player tests checked the 1 ms TIDAL seek target for a return
  to the start, a new media session after a restart and the first
  play while the mixer is missing. A replacement session retries the
  page, drops the previous load's state and accepts a repeated volume
  request. The startup mute still has a bounded timeout.
- `cargo test --locked --workspace --all-targets --no-fail-fast --
  tidal::tests tidal_is tidals_helper a_tidal_row by_id_takes_only
  seek_moves_the_position volume_is_kept a_volume_move a_first_play
  tidal_restart tidal_seek admission_switch the_host_hands` passed
  31 catalog, nine player and three engine tests. The pre-commit
  run passed 1365 Rust tests with 39 ignored.

## TIDAL silent start (2026-12-22)

The first track after TIDAL was started could play almost silent for
about ten seconds. Fixed in crates/players/src/win/player.rs. Keep
3.1.77 open for a live run of the fix. No audit increment.

- Seen live once on 2026-12-22 with Orca 3.1.52. TIDAL's own level was
  0.09 and its mixer level 0.000 when the load ended. Orca took 0.000
  as the level to keep and wrote it back three times: twice over 1.000
  and once over the right 0.090.
- Orca's logs since 2026-12-13 hold 76 TIDAL loads with a settled
  level. One settled at 0.000 with an own level above 0, and all three
  lines with "put back to 0.000" belong to it. In 25 others both levels
  were 0, which is a listener at 0.
- A mixer log with a look every 15 ms covered four starts of TIDAL. In
  all four the session of TIDALPlayer.exe stood at 0.000 until the first
  track, then went to 1.000. In three the load ended after that. In the
  fourth it ended 31 ms before. Orca had written no level by then. Why
  TIDAL's session begins at 0 is not known.
- When the mixer reads 0 and TIDAL's own level is above 0, both watches
  now keep the own level. They only ever lower the mixer. With both at
  0, or an own level that cannot be read, 0 stays. A level chosen in
  Orca is not replaced.
- Passed simulation. `cargo test --locked -p orca-players --lib
  win::player::tests` runs both watches against a player that writes its
  mixer the way the log shows. With the old rule put back, the tests for
  mixer 0 with own 0.09 and for the jump to 1.000 failed.
- Not tested live with the fix. It shipped in 3.1.53.

## Pod admission switch (2026-12-20)

At abe6dbd on Windows 11 build 26200. This is the unnumbered Pod
admission item. No version change.

- Failed before the fix. With "Ask before letting anyone in" off, a
  valid code still left the guest waiting. The host only skipped the
  question for links. Code review also found that Friends turned the
  switch back on when it renewed a listing. The renewal now only
  reports presence. New hosts start with approval on. Turning it off
  admits anyone with a valid invitation, including through a listing.
- Passed live on loopback. The orca-engine pod test binary ran
  `--exact admission_switch_on_loopback` five more times. Each run
  used two real transport endpoints on this PC with relays disabled
  and simulated players. Four new guests joined in turn. The code and
  link joined without a prompt with approval off. Both waited after
  the host turned it back on. Guests could not change the setting.
  No public Pod was listed.
- Passed simulation. `admission_switch_controls_links_and_codes_in_the_same_pod`
  ran those checks in memory. `the_host_hands_the_pod_to_a_guest_who_says_yes`
  checked the new host's default. The suite also refused replaced,
  cancelled and expired invitations. The pre-commit run passed 1359
  Rust tests with 39 ignored and 379 desktop tests with one expected
  failure. Svelte reported no errors or warnings and the protocol
  checker passed all 216 fixtures.

## Published 3.1.51 (2026-12-20 17:55 UTC)

Tag v3.1.51 at f621522 includes the [Spotify library fixes](#spotify-library-retest-2026-12-20)
at 5dfedeb and [Discord Sync timing checks](#discord-sync-player-timing-2026-12-20)
at 69413d1. The release pre-commit run passed 1357 Rust tests with 39
ignored and 379 desktop tests with one expected failure. Svelte reported
no errors or warnings. scripts/checks/protocol_fixtures.py checked 216 files.

- Passed live. [Run 50658312317](https://github.com/watchthelight/Orca/actions/runs/50658312317)
  signed the native app and checked Windows startup, installation,
  uninstall and upgrade from signed 3.1.50. The installed screenshot
  still shows the opening window extending beyond the right and bottom
  edges of the runner's 1024 by 768 desktop. No local VM was available.
- Checked the draft notes and SHA-256 sums. Authenticode showed the same
  publisher as 3.1.50, a valid signature and a timestamp. Both file and
  product versions matched. The update example verified the signature.
  gh attestation verify matched all three files to the release workflow,
  tag and commit. embedded-scripts.mjs checked all 20 player scripts.
- Passed live. The local read-only probe `node target/audit51/check-signed.mjs
  target/audit51/draft/Orca.exe read` identified the embedded Spotify
  library reader by the 108 member names in the pinned source. It repeated
  the five desktop comparisons below. Page splits, overlaps where present
  and fresh reads all matched. Account reconnect and a two-computer
  Discord listening test remain open.
- Passed live. After publication the update example's fetch command as
  3.1.50 offered 3.1.51 and verified 39977232 bytes in a scratch folder.
  Get-FileHash matched the public download to the draft. No website or
  service deployment.

## Spotify library retest (2026-12-20)

Partially supported at 5dfedeb on Windows 11 build 26200 with Spotify
1.3.14.3042. Keep 3.1.72 open for a live Spotify account reconnect.
The reader reconnected to the desktop app. No account was signed out,
no library entry changed and the probe did not control playback.
3.1.51 is a patch release without an audit increment.

- Passed live for reads. A local read-only probe, `node target/library-read.mjs`,
  ran the desktop library reader at private revision 9747637. It opened a
  fresh connection for each request and compared IDs in memory. Two
  25-row reads matched the first 50-row page. An overlapping read from
  offset 25 matched the end of page one and the start of page two.
  The first page also matched a fresh read. This covered 100 liked
  songs, 100 playlists, 100 tracks in a playlist, 87 saved albums and
  the first page of a 30-track album. No account or library identifiers
  are in the record.
- Failed before the fix. Four tests reproduced duplicate search and
  shelf rows, acceptance of an empty cursor and a later page failure
  hiding loaded tracks. The desktop reader now checks that the next
  offset advances and fits the request range. The native panel keeps
  playlist repeats, remembers the next offset even on a filtered page,
  and leaves Show more available after a failure.
- Passed simulation. `cargo test --locked -p orca-native -p orca-catalog
  -p orca-interface --no-fail-fast -- page_library:: spotify::tests
  spotify_library_ library::tests an_opened_list playlist_filter
  library_refresh a_failed_first library_artwork scrolling_a_long`
  passed 24 catalog, 10 interface and 14 native tests on the 3.1.51
  build tree. This includes overlapping pages, an Add all with no
  playable rows on an intermediate page, a failed read and a retry.
- The 3.1.51 native debug build ran `scripts/probes/keyboard.py OUT --host`
  with isolated profiles and a simulated player. The test created and
  ended a Pod and checked the playing fixture. Both processes exited
  with a tray removal warning on the separate desktop. In 48 seconds
  `net-surface.ps1 -Root orca-native` saw the process in 758 of 1027
  readings, no TCP listener, 13 outgoing rows, four UDP bindings and
  eight brief sockets.

## Discord Sync player timing (2026-12-20)

At 69413d1, Pod protocol minor 14 adds timing checks for opted-in
participants. Older clients can still join. Both ends need the new
checks to confirm the group. See [Discord Sync](docs/design/discord-sync.md).

- Passed simulation. `cargo test --locked -p orca-session --test pod
  discord_verifies -- --nocapture` changed the receiver buffer from
  40 to 940 ms and back. With the host singing, the settled player gaps
  were 225, 1126 and 226 ms. With the guest singing they were 224, 1124
  and 225 ms. The targets were 225, 1125 and 225 ms. Removing the
  listener's measured buffer cleared full timing confirmation at both ends.
- Passed live for local detection. The native test binary ran
  `discord_call:: --include-ignored --nocapture --test-threads=1`.
  Five reads found an active USB microphone session and shared render
  route with ping from 28 to 33 ms. No buffer was visible in those reads.
  No audio was captured. Two-computer audible alignment remains unverified.
  Discord presence after a restart remains a separate open check.

## Published 3.1.50 (2026-12-20 14:14 UTC)

Tag v3.1.50 at ef60809 includes ac9cb38. This patch fixes Spotify
queue capture across brief locks, reconnects and read failures.
[The audit](#spotify-queue-capture-retest-2026-12-20) remains open
for live transfer and removal. The release pre-commit run passed
1347 Rust tests with 39 ignored and 379 desktop tests with one
expected failure. Svelte had no errors or warnings.
scripts/checks/protocol_fixtures.py checked 216 files.

- Passed live. [Run 50634912175](https://github.com/watchthelight/Orca/actions/runs/50634912175)
  signed the native app and checked Windows startup, installation,
  uninstall and upgrade from 3.1.49. The installed screenshot again
  showed part of the opening window beyond the runner desktop.
- Checked the draft notes, SHA-256 sums, Authenticode publisher against
  3.1.49, timestamp and versions. The update example verified the
  signature, gh attestation verify matched all three files to the tag,
  and embedded-scripts.mjs checked the 20 player scripts.
- Passed live. After publication the update example's fetch command
  as 3.1.49 offered 3.1.50 and verified 39954192 bytes. Get-FileHash
  matched the draft and public SHA-256. No service deployment.

## Published 3.1.49 (2026-12-20 13:40 UTC)

Tag v3.1.49 at 06f77c5 includes 3.1.35 through 78c59f0, the window,
Discord, transition and search fixes through a72cb0d and the
[accessibility retest](#accessibility-retest-2026-12-20) at c100816.
The release pre-commit run passed 1341 Rust tests with 39 ignored,
379 desktop tests with one expected failure and Svelte with no errors
or warnings. scripts/checks/protocol_fixtures.py checked 216 files.

- Passed live. [Run 50630965099](https://github.com/watchthelight/Orca/actions/runs/50630965099)
  built and signed the native app. The Windows runner checked startup,
  install, uninstall and upgrade from signed 3.1.35. Its installed
  screenshot showed the opening screen extending beyond the runner
  desktop. The separate window placement audit remains open. No local
  orca-test VM was available for the older NSIS migration.
- The draft matched the release notes and SHA-256 sums. Checked the
  Authenticode publisher against 3.1.35, timestamp, both version fields
  and the update signature with the update example's verify command.
  gh attestation verify matched the tagged workflow and all three
  subjects. embedded-scripts.mjs checked all 20 player scripts.
- Passed live. After publication the update example's fetch command as
  3.1.35 offered 3.1.49 and verified 39918352 bytes. Get-FileHash
  matched the draft and published SHA-256. No service deployment.

## Published 3.1.35 (2026-12-20 01:29 UTC)

Tag v3.1.35 at 7635922 includes the shared UTC checks from ab9e2fd.
The pre-commit run passed 1322 Rust tests with 36 ignored and 379
desktop tests with one expected failure. Svelte had no warnings or
errors. scripts/checks/protocol_fixtures.py checked 216 files.

- Passed live on one computer. The tagged engine's live_utc_reference
  test confirmed two rounds against NIST and Cloudflare. Its second
  uncertainty bound was 30.981 ms. net-surface.ps1 observed four brief
  UDP sockets and no TCP listener in this isolated test. This does
  not measure the time a voice takes to reach another listener.
- Passed simulation. closed_pods_and_failed_reads_retire_join_actions
  covered an out-of-order response, a failed refresh and removal of the
  Join action. Hosts order their listing updates before sending totals.
  A lost connection can leave a listing until the service expires it.
- Passed live for read-only Spotify lookup. The previous desktop script
  failed to resolve a track by id. The pinned spotify-catalog.js at
  770a624 returned both requested ids on this computer. The first
  playlists page returned 50 items and a cursor. Passed simulation
  for searching later pages, refresh and queue identity checks.
  No live queue entry was moved or removed.
- Before the debug window reader change, repeated_call_statistics read
  five pings from 32 to 69 ms and no jitter buffer. The parser test
  covers decimal commas. Audible two-person sync, the new nested debug
  window path and the reported remote presence case still need live checks.
- Passed live. [Run 50563627591](https://github.com/watchthelight/Orca/actions/runs/50563627591)
  signed the Windows program and checked startup, install, uninstall
  and upgrade from 3.1.34. Checked the draft's sums, publisher,
  timestamp, update signature, provenance and embedded player scripts.
  After publication the update example fetched 39909136 bytes as version
  3.1.34 and verified the signed 3.1.35 update against the draft.
  No service deployment.

## Published 3.1.34 (2026-12-20 00:36 UTC)

Tag v3.1.34 at 30b3ab8 combines the sync changes at b1a5f73 with the
diagnostics, Discord presence and Liminal changes through 35df08f.
The release pre-commit run passed 1314 Rust tests with 35 ignored,
216 protocol fixtures and 379 desktop tests with one expected failure.
Svelte reported no warnings or errors.

- Passed simulation. `cargo test --locked -p orca-session --test pod discord_listener_resync -- --nocapture`
  measured player gaps of 187, 86 and 137 ms at manual offsets of +50,
  -50 and 0 ms. The corresponding targets were 170, 70 and 120 ms.
  The native manual_offset test checked editing and immediate Resync.
- Passed live. [Run 50558932550](https://github.com/watchthelight/Orca/actions/runs/50558932550)
  signed the app and checked startup, install, uninstall and upgrade
  from 3.1.29 on Windows. The draft passed SHA-256, publisher, timestamp,
  update signature, provenance and embedded-scripts.mjs checks.
- Passed live. After publication the update example's fetch command
  as version 3.1.29 offered 3.1.34 and verified 39865616 bytes. The
  downloaded program matched the draft by SHA-256.
- Not tested live for audible alignment between two people. Discord
  presence still needs its live restart check. No service deployment.

## Published 3.1.29 (2026-12-19 23:00 UTC)

Tag v3.1.29 at 585513f combines Discord Sync at d23ef8b and the
Friends audit at 9dd4a07. The 3.1.25 preparation was never tagged.
The release pre-commit run passed 1303 Rust tests with 31 ignored
and 379 desktop tests with one expected failure. Svelte reported no
warnings or errors.

- Passed live. [Run 50549710175](https://github.com/watchthelight/Orca/actions/runs/50549710175)
  built and signed the native app, checked Windows startup, install,
  uninstall and upgrade from 3.1.24, and produced the draft.
  The draft checks passed SHA-256 sums, Authenticode publisher and
  timestamp, update signature, provenance and the 20 embedded scripts.
- Passed live. After publication, the update example's fetch command
  with current version 3.1.24 downloaded and verified 39850256 bytes.
  The SHA-256 matched the draft and release checksums.
- Two-person audible alignment and Bluetooth switching remain unverified.
  Discord presence is the next open audit. No service deployment.

## Discord output timing and live adjustments (2026-12-19)

Commits 6429c0e and af3e008 on discord-listener-offset. Unreleased.
[Discord Sync](docs/design/discord-sync.md) covers Sing and Listen, the
optional cue, the live graph and the meaning of Players synced. The
[output timing notes](docs/design/discord-alignment.md#output-timing)
give the sources, limits and test commands.

- Passed live for local route identification. The read-only Windows
  render probe found active Spotify and Discord sessions sharing USB.
- Passed simulation. The Pod test discord_output_estimates_and_confirmation_follow_the_active_singer
  confirmed both host directions and checked expiry. The interface tests
  cover missing observations and breaks in the graph. The full pre-commit
  run passed with 1303 Rust tests, 30 ignored, 379 desktop tests and one
  expected failure. Svelte reported no warnings or errors. The protocol
  change passed 216 fixtures.
- Not tested live for audible alignment, a Bluetooth device switch or
  cue playback. The cue test checks the generated samples silently.

## Automatic Discord alignment (2026-12-19)

Commit 884e73a on discord-listener-offset, after 3.1.24. Unreleased.
See [automatic alignment](docs/design/discord-alignment.md) for the
source review and reproducible measurements. No new user controls.

- Passed simulation. Windows build 26200, pre-commit reported 1297
  Rust tests passed with 29 ignored, 216 protocol fixtures, 379 desktop
  tests passed with one expected failure and no Svelte warnings or errors.
  The session Pod tests filtered by discord_ compared both host directions
  and checked the minor 11 player report against older participants.
- Not tested live for the new alignment. The owner heard a singer behind
  the music in the earlier version. No measurement of audible delay,
  precise capture time or device output latency is available here.

## Published 3.1.24 (2026-12-19 22:08 UTC)

Tag v3.1.24 at 70e9bb7. GitHub Actions run 50544645458 passed the
signed build, Windows verification including upgrade from 3.1.22,
and draft. No separate trial. The 3.1.24 gate passed 1292 Rust tests
with 29 ignored and 379 desktop tests with one expected failure.

- Passed live for album lookup. Spotify search returned the correct
  album, but its desktop snapshot omitted the module with the album
  operation. Release packaging pins the private Spotify library fix
  in 0995e95. Through the same page library request, Minecraft - Volume
  Alpha returned 20 tracks then four, and the obfuscated script returned
  24 distinct tracks in one request. Three private script tests passed
  with node --test. No player or queue changes.
- Checked draft hashes, publisher, timestamp, Authenticode, attestations,
  update signature and 20 embedded scripts. The orca-update example
  fetched 39763216 bytes as version 3.1.23 and the download matched the
  draft. No website deployment or merge to main.

## Published 3.1.23 (2026-12-19 21:55 UTC)

Tag v3.1.23 at 48040e1. GitHub Actions run 50543099868 passed build,
Windows verification and draft. Separate trial 50543080616 cancelled
on request. Use a single tag build for future releases (92e3c8a).

- Includes shared relay recovery, direct reconnection, Add tracks layout
  and Discord Sync. Commit 4b9c825 adds selection and turn transitions
  with a minute of follower changes and individual ping readings.
  The interface tests checked the time window, independent playback gaps
  and three panel sizes. Inspected the still renders at 1100x740 and
  860x560. Short windows scroll.
- The pre-commit gate passed 1292 Rust tests with 29 ignored, 379 desktop
  tests with one expected failure and no Svelte warnings or errors.
  The protocol check passed 216 fixtures.
- Passed live on one computer. Four live_relay and two net::tests checks
  passed with public relays. net-surface.ps1 saw five outgoing connections
  and no TCP listeners over 30 seconds for live_relay. The older desktop
  shell's webrtc-leave.mjs probe saw no packets. Spotify answered the
  read-only attachment check. TIDAL was closed. No playback test.
- Passed simulation. With two local servers, services/relay/check.py
  measured 5.05 seconds to detect loss, then 3.38 ms to the first frame
  on the backup. Direct redial took 2.51 ms with both servers down.
  A second network and remote vocal alignment remain untested.
- The Windows runner upgraded signed 3.1.22 and checked the profile marker.
  No local VM or legacy NSIS upgrade. Checked SHA-256 sums, Authenticode,
  publisher, timestamp, tag provenance for all three attested files, the
  update signature and 20 embedded scripts. After publication, the
  orca-update example fetched 39767824 bytes from 3.1.22 and the file
  matched the draft. No website or relay deployment.

## Discord Sync (2026-12-19)

Windows build 26200. Pod turns in 33a9b16, native controls, call timing
and transition ordering in 93ef6b3. See [Discord Sync](docs/design/discord-sync.md).

- Passed live for local ping. With Call Debug closed,
  `cargo test --locked -p orca-native discord_call:: -- --include-ignored --nocapture`
  read a 28 ms ping from the connected call in the final run. A separate
  Windows UI Automation inspection while Call Debug was open found ping,
  packet loss, late packets, jitter and both buffer values. The native
  parser used sample fields in its test. No microphone or sign-in used.
- Passed simulation. The engine and session Pod tests filtered by
  `discord` covered simultaneous choices, track rotation, pairing,
  listener delay on either side, a manual offset, a dropped singer
  and a minor 9 guest. The interface test `discord_sync` checked three
  sizes. Inspected the `still` example at 1100x740 and 860x560.
- The pre-commit run passed 1290 Rust tests with 29 ignored. The desktop
  passed 379 with one expected failure. Svelte reported no warnings
  or errors. The protocol fixture check passed all 216 files.
- Not tested live with singers on separate computers, non-English
  Discord clients or the native reader against an open debug window.
  The separate Discord presence audit stays open. No release.

## Add tracks and Pod reconnection (2026-12-19)

Windows build 26200. Changes after 3.1.22 on the release branch.

- 2b75eb1. `cargo test --locked -p orca-interface --test add_layout`
  reproduced a first track starting 191.55 pixels to the right at a
  panel width of 360. After the change, the first and middle frames of
  the fade and the outgoing rows matched the settled layout at widths
  of 360 and 640. Covered short and scrolling lists and mixed search
  results. The desktop hook reported 379 passes and one expected failure.
- 16d3786. The pre-commit hook passed 1283 Rust tests with 28 ignored.
  The ignored public relay checks in `net::tests` and `live_relay` passed
  separately, six in all. Both peers ran on this computer.
- `python services/relay/check.py` used two local iroh 1.7.0 servers.
  With direct paths disabled, detecting a stopped relay took 5.06 s.
  Redial through the other server, seat hello and a control frame took
  another 3.23 ms. A direct link survived both servers stopping and
  reconnected in 2.12 ms including the seat hello and control frame.

An initial remote join needs a common reachable relay. The new regional
service template has no public deployment. The Linux service unit,
joining the remote host from the affected network and a live player
session with this build remain untested. No audit box or version changed.

## Shared relay fallback (2026-12-19)

Follow-up in 727cb85. The owner confirmed a remote guest joined a
3.1.22 Pod in the reverse direction. Hosting worked on the network
where joining failed. A Windows Packet Monitor trace of a separate
TLS probe showed the invalid reply arriving over Wi-Fi. The specific
filter is unconfirmed. No router or firewall settings changed.

- The Pod and doorbell can add missing routes after losing their relay
  connections. The guest rechecks on redial. Windows build 26200, 1279
  Rust tests passed with 28 ignored in the pre-commit hook.
- `cargo test --locked -p orca-transport -- --ignored --nocapture --test-threads=2`
  passed six live checks on one computer. The test
  `a_recovered_relay_keeps_both_identities` withheld a working public
  relay at startup and refreshed both peers, then checked their keys
  and socket shutdown. A physical network switch remains untested.

After 3.1.22, a listed Pod's relay failed HTTPS from the guest network.
The guest had another working public relay. The host needs to listen
there too. Commit e85661b checks both sides and keeps one admission
gate across the host's routes. No change to invitation bytes.

- Windows build 26200. The pre-commit hook passed 1279 Rust tests with
  27 ignored and 379 desktop tests with one expected failure.
- `cargo test --locked -p orca-transport -- --ignored --nocapture`
  passed five live checks on one machine. The test
  `different_first_choices_connect_over_the_shared_backup` supplied
  different relay choices and exchanged a datagram over the only
  shared public relay with direct paths disabled. The test
  `an_old_relay_hint_does_not_strand_an_invitation` admitted a link
  guest with a different relay in the ticket.
- Still open. Verify Ask to join and a link with two updated computers
  on different networks. Both need at least one shared route.

## Published 3.1.22 (2026-12-19 20:00 UTC)

Tag v3.1.22 at 62c8767. GitHub Actions trial 50530499090 and release
50531498719 passed. The Windows runner verified the portable program,
links, install and uninstall, then upgraded a signed 3.0.3 installation
and kept the profile marker. The local orca-test VM was unavailable.
No legacy NSIS upgrade, website deployment or merge to main.

- Windows build 26200. The pre-commit hook passed 1279 Rust tests
  with 25 ignored and 379 desktop tests with one expected failure.
  `scripts/probes/liminal-window.mjs` passed. The orca-players example
  `live attached` found Spotify and TIDAL. No playback test.
- The three live relay tests passed again. `scripts/probes/net-surface.ps1`
  on the test process recorded five TCP connections on port 443 and no
  listening TCP ports in 25 seconds. `services/reports/test/friends.mjs`
  passed 69 checks on local Wrangler 4.173.1 and D1, including a listed
  Pod's invitation. No remote friend join was confirmed.
- Not tested. The older WebView shell could not create a window on the
  isolated desktop for `scripts/probes/webrtc-leave.mjs` (0x80070578).
  The release is native. The Windows runner saw no listening TCP port
  on Home in the trial.
- Get-FileHash, Get-AuthenticodeSignature, `gh attestation verify` and
  `update verify` checked the draft, publisher, timestamp and provenance.
  `scripts/probes/embedded-scripts.mjs` passed all 20 scripts.
- The latest redirect briefly served 3.0.3 after publication. The
  orca-update example `update fetch 3.0.3` then downloaded and verified
  39443728 bytes twice. Get-Process and Get-FileHash confirmed the
  installed 3.1.22 was responding and matched the signed release.

## Co-fronting names (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1. Follow-up to the earlier picture
audit on `fix-cofront-names`, commit `b895138`. The working version stays
at 3.1.34. No release.

- Failed before the fix at `3bd52a5` with the updated tests. The live
  window returned two active members but the shared name contained only
  the first. The native switch test reproduced it with made-up members.
- Passed live. With `ORCA_DEV_ACCOUNTS=off`, ran
  `cargo test --locked -p orca-app --lib live_liminal_cofront_name -- --ignored`.
  The isolated reader joined both names with ` + ` in snapshot order and
  cleared the name on sign-out. No names were printed or saved. The test
  had no Pod or Friends connection. The browser stayed signed in.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native -- liminal more_cofront local_data_after_sign_out`
  passed 61 tests with eight ignored. A guest on the in-memory network
  received the changed names as members joined, changed order and left.
  The simulated Friends list showed the same names. The limit checks
  covered 40 characters, 120 UTF-8 bytes and the count of omitted names.
- `scripts/precommit.py` passed with 1308 Rust tests passed and 34 ignored,
  216 protocol fixtures, 379 desktop tests passed and one expected failure.
  Svelte reported no errors or warnings. `cargo build --locked -p orca-native`
  passed. No live account data was sent to peers.

## Co-fronting confirmation (2026-12-19)

The owner confirmed Liminal co-fronting was resolved. This closes the
3.1.12 checklist item after the display and first interaction checks
and moves the working version from 3.1.17 to 3.1.22.

Windows build 26200, Cargo 1.99.1, Node 26.15.1, source at 9cb5aaf.

- Passed simulation. `node scripts/probes/liminal-window.mjs` passed.
  `cargo test --locked -p orca-native more_cofront` passed 12 tests and
  ignored five. `cargo test --locked -p orca-app -p orca-native -p orca-players liminal`
  passed 59 tests and ignored eight. No new live front change was observed.

## Pod invitations and test player isolation (2026-12-19)

Windows build 26200, Cargo 1.99.1. At 9cb5aaf the public host checks the
existing HTTPS ping route on iroh's configured relays in parallel. It
keeps the original map if none answer. Guest ticket filtering is unchanged.

- Failed before the fix. The public code check timed out waiting 30 seconds
  for a relay. The link check also missed the app's four second wait.
- Passed live. `cargo test --locked -p orca-transport --test live_relay -- --ignored --nocapture`
  passed three tests. The host for a new link was online after 4.31 seconds.
  A guest with direct routes disabled connected and passed admission.
  The code test reached a local path. Both peers ran on this machine.
  The original remote Pod and the Friends request were not tested.
- Windows EnumDesktopWindows found Spotify on a hidden test desktop.
  The simulated player had left Open and Restart connected to real apps.
  `simulation_never_runs_a_desktop_player_action` passed. The glass probe
  with the fix left Spotify on the normal desktop with the same processes.

## Pod menu and dismissal retest (2026-12-19)

Windows build 26200, RTX 5070 Laptop GPU, 1100x740 at 96 DPI, cee91b4.
`python scripts/probes/glass-frames.py OUT LAB --pod` compared the simulated
guest menu with the 2.5.6 lab. In isolated-pod the artwork edge contrast
fell from 32 to 10 at 25 ms and reached zero at 150 ms in the off-screen
native samples. Edge fell from 30 to 6 at 141 ms and reached zero at 221 ms.
The live window still had a 28.37 ms peak gap closing the dial at night.
The transition and sky suites passed 29 tests. Keep the timing check open.

## Installation and updates audit (2026-12-19)

Passed simulation at f43470c. Windows 11 build 26200, Cargo 1.99.1.
Keep 3.1.152 open. Hyper-V reported no VM named `orca-test`, so
`scripts/vm/vm-install-test.ps1` did not run. Portable and installed
upgrades, a real legacy install and clean restart still need that VM.

- `cargo test --locked -p orca-install -p orca-update` passed 18
  installer tests and six updater tests. Temporary files and test
  registry keys covered legacy replacement, missing and failed
  uninstallers, rollback on launch failure, profile retention and
  relaunching a copy of the test program.
- A loopback HTTP fixture announced 100 bytes, sent four and closed.
  The body reader reported four bytes and returned a network error
  without a program. The production release host checks remain in
  place. Signature tests rejected truncated and changed files, a
  different version and the wrong key.
- Startup cleanup discarded a partial .new file. Blocking the .old
  path left the original intact. After removing the obstacle, a retry
  replaced the file and cleanup preserved the profile. Pre-commit
  passed 1277 Rust tests with 23 ignored.

## Resource use audit (2026-12-19)

Partially supported at 76a8668 with probe 8d54507. Windows 11 build
26200, native debug build, 1100x740, isolated desktop, accounts off,
simulated player. Python 3.11.9 and psutil 7.2.2. Keep 3.1.147 open
for playback, repeated joins, tray use, network traffic and the same
measurements on 2.5.6.

`python scripts/probes/resources.py OUT --seconds 20` took 20 samples
per phase at about one second intervals. CPU is the mean percent of
one core. Memory columns are means in MiB. Playing is a static lab
scene in a separate process.

| Phase | CPU | Working set | Private | Handles | TCP sockets |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home | 0.47 | 312.65 | 782.85 | 647-652 | 0-1 |
| Minimized | 0.00 | 312.15 | 782.22 | 638-647 | 0 |
| After three restores | 0.32 | 312.06 | 782.13 | 638-646 | 0-1 |
| Playing fixture | 0.48 | 315.21 | 783.58 | 651-656 | 0-1 |

- The busiest GPU engine for each process read 0 percent in every
  PDH sample. No UDP sockets were observed. Socket counts do not
  measure bytes transferred. The debug working set exceeded the
  preferred 200 MB target in all four phases.
- Two trial runs timed out on tray restore. The tray library ignores
  clicks if Windows cannot read the cursor on the inactive desktop.
  The measured run used the native minimize button and Windows
  SC_RESTORE. Both processes exited cleanly.

## Phone controls audit (2026-12-19)

Passed simulation at 76a8668. Windows 11 build 26200, Cargo 1.99.1.
Keep 3.1.142 open for pairing a phone, testing remote queue and
playback permissions, disconnecting and retrying revoked links.

- Closing a Pod left the old link in the native window. Closing now
  clears it and late replies from the previous Pod are ignored.
  Starting requires an active Pod. Stopping or replacing a pending
  start cancels it. Request tasks now belong to the server and end
  with it.
- `cargo test --locked -p orca-native -p orca-app -- webcontrol::tests
  phone_controls_require phone::tests a_phone_link_is_forgotten`
  passed 20 tests. The lifecycle cases used synthetic tasks. No phone
  connected. Pre-commit passed 1276 Rust tests with 23 ignored and
  379 desktop tests with one expected failure.

## Synced lyrics audit (2026-12-19)

Partially supported at aa382ff. Windows 11 build 26200, Cargo 1.99.1.
Keep 3.1.137 open for a live Pod changing tracks, seeking and toggling
lyrics on two devices.

- `cargo test --locked -p orca-app live_lookup_of_a_well_known_song
  -- --ignored` passed against LRCLIB. The fixed public query returned
  synced lyrics with a current line at 60 seconds. No player ran.
- `cargo test --locked -p orca-lyrics` passed 17 tests on timing,
  offsets, seeking, line selection and matching. The app filter
  `lyrics::tests` passed 11 offline tests including stale requests,
  track changes, disabling in flight, missing and instrumental results.
  `cargo test --locked -p orca-interface --test lyrics` passed 13 tests
  including reduced motion and screen reader announcements in the tree.

## Pod Chat and reactions audit (2026-12-19)

Passed simulation at aa382ff. Windows 11 build 26200, Cargo 1.99.1.
Keep 3.1.132 open for a live disabled-chat Pod, identity changes in
chat and switching Pods on two devices.

- The old Pod's successful reply could clear the next Pod's draft.
  An unanswered reaction also stayed pending across Pods. The new
  native tests failed before the fix. Chat, reaction and refusal
  replies now carry the Pod generation. Leaving clears the pending
  reaction map and the sent draft.
- `cargo test --locked -p orca-native -p orca-engine -- a_late_send
  a_new_pod_has a_chat_line a_second_press a_refused_command
  a_line_goes a_refused_line what_was_typed a_line_is_cut chat_reaches
  a_note_travels a_new_name_shows` passed 12 tests. They covered order,
  the 500-character limit, disabled submission, reaction removal,
  changing the name during playback and draft retention. A first
  Clippy pass caught a shadowed library turn. After separating the
  two counters, `scripts/precommit.py` passed 1273 Rust tests with 23
  ignored and 379 desktop tests with one expected failure.

## Network recovery audit (2026-12-19)

Passed simulation at f89c770 with late reply checks at aa382ff.
Windows 11 build 26200, Cargo 1.99.1. Keep 3.1.127 open for switching
physical networks and suspending Windows with a peer offline.

`cargo test --locked -p orca-session -p orca-engine -- a_dropped_link
a_missed_event a_closed_player resync_moves appended_copies
concurrent_queue_changes a_dropped_offer a_pod_from_its_code`
passed eight tests. These covered missed events repaired from a
snapshot, a returning player, a guest returning to one seat, queue
IDs and permissions, and refusal of a late handoff acceptance.
The in-memory link test also left a guest offline until the seat
was freed. The native shell now checks the Pod generation on startup
views and command refusals. See the Pod Chat tests for late replies.

## Host handoff audit (2026-12-19)

Passed simulation at f89c770. Windows 11 build 26200, Cargo 1.99.1,
in-memory links and simulated players. Keep 3.1.122 open for live
transfer and a disconnect after the guest accepts.

`cargo test --locked -p orca-engine --test pod -- a_dropped_offer
the_host_hands --nocapture` passed two tests. Losing the link ended
the first offer. A late acceptance on return got NoOffer. The guest
sent an append and acceptance together on a fresh offer. Both sides
kept the same current ID and exactly one copy of the pending item,
credited to the guest in the new host seat. The three-player case
covered refusal, transfer during playback, chat, the third seat and
handing back. `scripts/precommit.py` passed 1271 Rust tests with 23
ignored.

## Queue consistency audit (2026-12-19)

Passed simulation at f5c54e4. Windows 11 build 26200, Cargo 1.99.1,
simulated players on an in-memory Pod with a paused clock. Keep 3.1.117
open for concurrent edits on live clients.

`cargo test --locked -p orca-engine --test pod -- concurrent_queue
appended_copies the_queue_is_balanced --nocapture` passed three tests.
The host and guest added copies while moving and removing other items,
then requested Shuffle and Balance together. Both views agreed on the
current item, four upcoming IDs in order and the revision before and
after losing the link. There were no unanswered edits or extra seats.
Separate cases covered queue locks, ownership and balancing by listener.
`scripts/precommit.py` passed 1270 Rust tests with 23 ignored.

## Playback timing audit (2026-12-19)

Passed simulation at 68b6195. Windows 11 build 26200, Cargo 1.99.1.
Keep 3.1.112 open for real services on separate devices.

- `cargo test --locked -p orca-session --test together -- --nocapture`
  passed ten tests. The simulated Spotify-like host and TIDAL-like guest
  with exact timers started 267 ms apart. The worst gap after correction
  was 103 ms. With timers up to 15 ms late the gaps were 274 and 99 ms.
- `cargo test --locked -p orca-engine --test pod -- two_clocks --nocapture`
  used a paused clock, simulated players, a guest running 1500 ppm fast
  and an in-memory link with 55 ms delay each way, up to 25 ms jitter
  and 15 percent datagram loss probability. Two runs gave the same
  absolute position gaps. At two and ten seconds they were 5.2 and
  17.2 ms. The paused gap was zero. Six seconds after a seek to
  90 seconds the gap was 7.0 ms. Over the next 120 seconds sampled
  every 250 ms it peaked at 106.8 ms and ended at 80.2 ms with one
  guest correction. `scripts/precommit.py` passed 1269 Rust tests
  with 23 ignored.

## Invitations and access audit (2026-12-19)

Passed simulation at 51c86cc. Windows 11 build 26200, Cargo 1.99.1,
in-memory links, simulated players and a paused Tokio clock. Keep
3.1.107 open for the same checks between live clients.

`cargo test --locked -p orca-session -p orca-engine -- replaced_cancelled
a_code_nobody a_pod_from_its_code a_link_needs_no_answer a_link_lets_the_guest
the_host_can_say_no every_seat_fills eight_people_hold` passed eight tests.
The new test replaced and cancelled links and codes, then tried a code
after its five-second test lifetime. No attempt reached Waiting or Open.
The host saw neither a request nor an occupied guest seat. Valid links,
code admission, refusal, the eighth seat and rejection of a ninth person
passed. `scripts/precommit.py` passed 1268 Rust tests with 23 ignored.

## Cross-service matching audit (2026-12-19)

Passed simulation at 9816fac. Windows 11 build 26200, Cargo 1.99.1,
simulated catalogs, players and Pods with a temporary match file.
Keep 3.1.102 open for a comparison on live services and a real app restart.

- The engine test `a_verified_manual_choice` lost the chosen recording
  on a fresh resolver. A separate test found identical text cache keys
  for clean and explicit tracks. The fix separates those keys and saves
  the listener's verified choice for that source recording. It takes
  precedence over automatic results. A link that the catalog cannot
  verify stays local to the item. The loader accepts valid compound
  SoundCloud IDs and rejects invalid paths.
- `cargo test --locked -p orca-engine -p orca-catalog -p orca-app --
  matching::tests resolver::tests a_verified_manual_choice
  a_side_without_a_catalog forgetting_removes clearing_matches`
  passed 29 tests. These included studio, live and remaster comparisons.
  A fresh Pod restored the correction. Removing the test match file
  restored the automatic result in a third Pod. Separate app tests
  exercised Clear matches and browser profile retention.
- `cargo test --locked -p orca-catalog a_choice_follows` passed for
  changed artwork, another source and a different version.
  `scripts/precommit.py` passed 1267 Rust tests with 23 ignored.

## SoundCloud audit (2026-12-19)

Passed simulation at b4c6b2f. Windows 11 build 26200, Cargo 1.99.1.

`cargo test --locked -p orca-catalog -p orca-players --
soundcloud win::web::tests a_closed_page volume_is_kept an_id_that_is_not_an_id_is_unavailable` passed 15 tests.
The fixtures covered share codes, numeric and address lookups, the
kept profile, a preview and simulated volume. The generic web page
tests used YouTube Music data. Keep 3.1.97 open for real short link
resolution, private or removed tracks, sign-in and volume on restart.

## Apple Music audit (2026-12-19)

Passed simulation at b4c6b2f. Windows 11 build 26200, Cargo 1.99.1.

`cargo test --locked -p orca-catalog -p orca-players --
apple_music a_preview_of_ninety a_thirty_second_excerpt a_mute_nobody a_mute_leaves win::held::tests` passed 9 tests.
The fixtures covered profile selection, links, a catalog lookup by
code, 30 and 90 second previews, mute ownership and the local mute
record. Keep 3.1.92 open for both real account states, preview limits
and volume and mute recovery in the app.

## Qobuz audit (2026-12-19)

Passed simulation at b4c6b2f. Windows 11 build 26200, Cargo 1.99.1.

`cargo test --locked -p orca-catalog -p orca-players --
qobuz the_wanted_track a_wrong_title a_wrong_artist another_length a_failed_load loading_shows a_load_takes` passed 14 tests.
The tests covered link forms, player ID checks, title, artist and
length mismatches, whole-second seeks, an unnamed track and a
simulated slow or failed load. Keep 3.1.87 open for actual imports,
recording choice, unavailable releases and delayed player recovery.

## YouTube Music audit (2026-12-19)

Passed simulation at b4c6b2f. Windows 11 build 26200, Cargo 1.99.1.

`cargo test --locked -p orca-catalog -p orca-players --
youtube_music win::web::tests a_closed_page each_player_has_its_own_port` passed 11 tests.
The web player tests checked a dedicated profile, link and ID forms,
the page's track and position reports, ads, waiting after a closed
page and leaving a listener's mute alone. Keep 3.1.82 open for real
sign-in persistence, background playback, closing and reopening the
window and checking unrelated browser audio.

## TIDAL audit (2026-12-19)

Passed simulation at b4c6b2f. Windows 11 build 26200, Cargo 1.99.1.

A repeated album position produced an incorrect skip count in
`album_positions_must_be_complete_and_unambiguous` before the fix.
The catalog now keeps the exact track without supplying a skip count
when positions overlap, metadata is missing or a later page fails.

`cargo test --locked -p orca-catalog -p orca-players -- tidal::tests
tidal_is tidals_helper a_tidal_row by_id_takes_only seek_moves_the_position
volume_is_kept a_volume_move a_first_play` passed 34 tests. Mock HTTP
pages covered multiple volumes, order, ID selection and incomplete
albums. Seek and volume checks used simulated players and local state.
`scripts/precommit.py` passed 1263 Rust tests with 23 ignored. Keep
3.1.77 open for playback, seeking and volume after a real restart.

## Spotify library audit (2026-12-19)

Passed simulation at 9d36295. Windows 11 build 26200, Cargo 1.99.1,
mock HTTP responses and native shell fixtures. Keep 3.1.72 open
for an account reconnect and comparison with the live library.

- The catalog accepted a local entry and an explicitly unplayable
  one and repeated one ID in search. The new tests failed before
  the fix. Liked songs, playlists and album tracks now skip those
  entries but advance by the raw page length. The second page in
  each fixture started at offset four. Search keeps the first hit
  per ID, distinct recordings with the same title and their order.
  The playlist retained its repeated track.
- The artwork test failed at track 115. Only the first 48 tracks
  and 96 shelves were requested regardless of scroll. The request
  range now follows the view. The test covered 500 tracks and 500
  albums, including scrolling back. This also applies to 3.1.57.
- `cargo test --locked -p orca-native -p orca-catalog --no-fail-fast
  -- library_artwork scrolling_a_long an_opened_list a_failed_first
  spotify::tests` passed 17 catalog and four shell tests, including
  one token refresh on 401. `scripts/precommit.py` passed 1262 Rust
  tests with 23 ignored and 379 desktop tests with one expected failure.

## Spotify queue capture retest (2026-12-20)

Partially supported at ac9cb38, based on 5df510d. Windows 11 build
26200, Cargo 1.99.1, Node 26.15.1. Keep 3.1.67 open for live transfer
and exact removal under decision 0030. The move from 3.1.49 to 3.1.50
is a patch release. No audit increment.

- Failed before the fix. With the capture task running against two
  engines in memory, a_short_lock_between_polls took the guest entry
  made during a lock. reconnect_does_not_consume took an old entry
  again when it disappeared for the first read after reconnect. The
  task now watches Pod permission and connection changes between
  reads. It skips the first snapshot on return and keeps the entry IDs
  for the lifetime of this Pod.
- Passed simulation. `cargo test --locked -p orca-app -p orca-engine -p orca-players -- spotify_queue:: appended_copies`
  passed ten tests. With the Tokio clock paused and simulated players,
  repeated_host_and_guest_copies checked three copies of one track.
  Both sides agreed on the item IDs and owners. The guest's copy stayed
  in the manual queue until the host's answer arrived. A dropped link
  with an unanswered addition and a lock through the retry left that
  entry alone. The other cases covered a failed Spotify read, an
  off and on cycle, a lock between polls and the reconnect above.
  scripts/precommit.py passed 1347 Rust tests with 39 ignored.
- Passed simulation. Ran `node queue-test.mjs` at the pinned private
  control revision 1a7b34c. The page refused duplicate or ambiguous
  matches and a mismatched track. Only the exact copy was removed.
- Passed live for reads. A local read-only probe (`node lookup.mjs`,
  outside git) ran the release's Spotify queue control at 1a7b34c and
  catalog at 770a624 on the existing desktop connection. The manual
  queue was empty before and after the two by-ID lookups. Both IDs
  matched the catalog search. No live entry was added or removed.
  No playback, library change or player restart.
- Built the native 3.1.50 debug app with Cargo. The isolated Windows
  run of `scripts/probes/keyboard.py OUT --host` created and ended a
  Pod with a simulated player and ran the playing fixture. Both closed
  with a tray removal warning on the separate desktop. Alongside it,
  `net-surface.ps1 -Root orca-native -Seconds 48` saw the process in
  957 of 1392 readings, no TCP listener, 14 outgoing rows, four UDP
  bindings and eight brief sockets. The native app has no WebView2 page.

## Spotify queue capture audit (2026-12-19)

Passed simulation at 63c07d8. Windows 11 build 26200, Cargo 1.99.1,
simulated catalogs and players, in-memory Pod and paused Tokio clock.
Keep 3.1.67 open for live transfer and exact removal under decision 0030.

- `cargo test --locked -p orca-app -p orca-engine -p orca-players --
  spotify_queue::tests appended_copies` passed four tests. A starting
  snapshot and repeated entry IDs were ignored. Two copies require
  distinct Spotify entry IDs. Only the matching Pod item, listener
  and service track in a confirmed current or upcoming queue qualified.
  Optimistic or historical copies did not.
- The host and guest appended the same song, lost the link and
  reconnected after the host locked the queue and added another copy.
  Both sides agreed on all three item IDs and owners. The guest's
  next append was refused. No real Spotify queue was read or changed.
- `scripts/precommit.py` passed 1259 Rust tests with 23 ignored.

## Accessibility retest (2026-12-20)

Passed 3.1.62 at c100816 on top of 78c59f0. Working version
3.1.44 to 3.1.49. Windows 11 build 26200, RTX 5070 Laptop GPU,
1100x740, 96 DPI. Separate desktop, test profile, accounts off.
No music or player app was started.

- Passed live for keyboard and focus. Built with
  `cargo build --locked -p orca-native`. With ORCA_DEV_TEXT_PERCENT=120,
  `python scripts/probes/keyboard.py OUT --host` created and ended an
  empty Pod using the simulated player. Tab and Down reached Profile
  and Music player. Back returned focus to Settings on both Home and
  the Pod. All inspected focusable controls had names. The playing
  fixture also passed row navigation, Next, Volume and Pod chat.
  Both processes exited cleanly. The separate desktop reported a tray
  icon removal error on exit.
- Passed live for NVDA 2026.3.2 reading focused controls. A local
  NVDA scratchpad probe on the isolated desktop used FindFirstBuildCache
  for HasKeyboardFocus under the test window every 65 ms and called
  speech.speakObject on changes. Its silent speech log included the
  Settings button, Profile and Music player tabs, Add tracks, Volume
  with its value, Pod chat with its toggle state and Full window.
  The inactive desktop did not deliver ordinary foreground announcements.
  Automatic speech on an active desktop and audible output remain untested.
- Passed live for larger text. A local Windows probe (`live.py` and
  `motion.ps1`, outside git) set TextScaleFactor to 120 for startup,
  restored the absent value and used the keyboard steps above. The old
  window used only DPI. The first enlarged Pod picture showed Mute on
  top of Next. After allowing the volume slider to shrink, the UI
  Automation bounds left 10 pixels between them. Inspected the picture.
  The full window fits the increase to its minimum layout. The fixed
  compact window keeps display DPI.
- Passed live for motion. The same probe turned client area animation
  off through SystemParametersInfoW during the compact transition and
  restored it in a finally block. GetClientRect went from 1099x740 to
  360x160 in 16 ms with no intermediate size observed. Returned to the
  full window and ended the Pod with the keyboard.
- Failed before the fixes. `reducing_motion_midway_finishes_either_direction`
  kept moving and `larger_text_leaves_next_and_mute_separate` reproduced
  the overlap. Passed after the fixes. `cargo test --locked -p orca-ui --lib`
  passed 42 tests and `cargo test --locked -p orca-interface --test names`
  passed three. The pre-commit run passed 1341 Rust tests with 39 ignored.
- `net-surface.ps1 -Root orca-native -Seconds 48` alongside the keyboard
  probe saw Orca in 1101 of 1533 readings, no TCP listener, 15 outgoing
  rows including loopback attempts, four UDP bindings and eight brief
  sockets. The native program has no WebView2 page. The old page and
  WebRTC probes do not exercise this release.

## Accessibility audit (2026-12-19)

Partially supported at 42541c5. Windows 11 build 26200, 1100x740,
RTX 5070 Laptop GPU, debug native window on an isolated desktop.
Keep 3.1.62 open for a screen reader, larger Windows text, an actual
Pod and changing Animation effects in Windows during a transition.

- `python scripts/probes/keyboard.py target/audits/keyboard5` used
  Windows UI Automation and window key messages with accounts off.
  Tab reached Settings and Profile. Down focused Music player. Activating
  Back returned focus to Settings. In the playing lab fixture, Down moved
  from Blue hour to Weightless. Tab reached Add tracks, Next, Volume
  and Pod chat. No focusable control inspected had an empty name.
  Both processes exited with code zero and logged a tray icon removal
  error on the separate desktop. No spoken output was tested.
- `cargo test --locked -p orca-ui -p orca-native --no-fail-fast
  reducing_motion_midway` reproduced continued scrolling and dial
  movement after the in-process preference changed. Both now stop at
  the next frame. Tests cover a held sun, a throw, keeping a time and
  returning to the live sky.
- Rerunning with filters `reducing_motion_midway more_focus::tests
  dial::tests focus_scrolls reduced_motion_scrolls` passed 27 tests.
  The interface suites `names` and `motion` and UI suite `speech`
  passed ten more. `scripts/precommit.py` passed 1257 Rust tests with
  23 ignored and 379 desktop tests with one expected failure.

## Search and scrolling retest (2026-12-20)

Passed 3.1.57. Base `6916bb8`, fixes `8c48843` and `d10f8f0`, probes
`65b0111`. The working version advances from 3.1.39 to 3.1.44.
Windows 11 build 26200, RTX 5070 Laptop GPU, 1100x740, Cargo 1.99.1.
Python 3.11.9, Pillow 12.2.0. No player was opened. No playback,
library edits, tag or release.

- Failed before the fixes. `an_edit_retires` accepted a stale reply
  between a field edit and the next frame. `a_late_heart_read` let a
  second read undo a confirmed like. `scrolling_past_a_failed_cover`
  kept waking the window for a retry that could only run on screen.
  The field now retires requests on input. Reads fill only unknown
  hearts and only covers still in view schedule a wake.
- Passed simulation. `cargo test --locked -p orca-native search_frames_keep -- --ignored --nocapture`
  drew the native Add panel off screen with a 10,000-track list. Before
  the fix the jump to row 5000 produced a blank frame. Starting a new
  search there did the same. The list now uses the current scroll
  position for rows and covers and keeps the old rows until a reply
  replaces them. Inspected the fixture PNGs from `ORCA_DEV_SEARCH_FRAMES`.
  Seven rows were visible at the top, at 5000 before and after the
  cover arrived, during search, at 9990 and back at the top.
  `replacing_search_results` also caught a playlist action still
  accepted after its menu closed. Only the open row handles it now.
- Passed live for TIDAL search, library and artwork. With Orca closed,
  ran the native test binary with `--ignored --nocapture live_tidal_search_and_library_order`,
  the Orca app client ID in `ORCA_TIDAL_CLIENT_ID` and the kept sign-in.
  The test drew live responses in a fixture Pod on the GPU without
  saving pictures. The saved library sample had six tracks. Search
  returned 20. Four edits with 15 ms waits while covers were pending
  produced one new query. The playlist button, Play next, Add and
  heart kept their bounds. The replacement kept the catalog order.
  For the long list the test read 100 tracks in five pages from a
  public album through the same library API. The first visible rows
  were 0, 45, 92 and 0, with 8, 9, 8 and 8 rows in order.
- Passed live for service selection. Built with
  `cargo build --locked -p orca-native`. `python scripts/probes/service-selection.py OUT`
  used a separate desktop, 96 DPI, an isolated profile and accounts
  off. The Home menu checkmark matched all six choices. The profile
  matched each press and the window reopened on TIDAL. Only TIDAL
  supplied live library data. `reopening_add` simulated late Spotify
  replies after changing to TIDAL.
- `cargo test --locked -p orca-ui --lib scroll::tests` passed 14 tests.
  At `65b0111`, `scripts/precommit.py` passed. The Rust suite had
  1330 passes and 38 ignored tests. The desktop suite had 379 passes
  and one expected failure. Svelte reported no errors or warnings.

## Search and scrolling audit (2026-12-19)

Passed simulation at 80d0306. Windows 11 build 26200, Cargo 1.99.1,
native shell with made-up library replies and no accounts. Keep 3.1.57
open for visible icons, scrolling and service changes in a live library.

- On aff01ef, `typing_again` and `reopening_add` reproduced two races.
  An answer during the typing delay could replace the visible hits.
  A second Add panel could reuse the previous player's request number.
  An edit now retires pending searches. Each opening identifies its
  own catalog, search, library and queue replies.
- `early_typing` and `replacing_search_results` also failed before
  their fixes. The field now waits for the service before reporting
  no catalog. Replacing hits closes the old track's playlist menu.
- `cargo test --locked -p orca-native -- early_typing replacing_search_results
  scrolling_a_long reopening_add typing_again late_search_results only_a_join
  a_pause_in_typing the_rows_on_show` passed all nine. The long list
  test moved the visible range between the beginning, middle and end
  of 10,000 tracks and back. Order, heart state and menu index held.
  The cover test kept visible art and pending requests. Only a successful
  join saved the local service. `cargo test --locked -p orca-interface
  rows_that_touch_the_list` passed.
- `scripts/precommit.py` passed 1254 Rust tests with 23 ignored and
  379 desktop tests with one expected failure.

## Transitions and glass retest (2026-12-20)

Passed 3.1.52. Base `f115693`, fix and probes `660c8a9`. The working
version advances from 3.1.34 to 3.1.39. No tag or release.

Windows 11 build 26200, RTX 5070 Laptop GPU, 1100x740 at 96 DPI, Cargo
1.99.1, Python 3.11.9. Built with `cargo build --locked -p orca-native`
and `cargo build --locked -p orca-interface --examples`. The native debug
window ran on an isolated desktop with a simulated player and accounts
off. Built LAB with `node build-lab.mjs` in apps/desktop from v2.5.6
(`d5a3e36`). Headless Edge 159.0.4402.72 served the lab from disk.

- Failed intermittently before the fix. Three runs of
  `python scripts/probes/glass-frames.py OUT --timing-only` gave peak
  gaps between Present returns of 37.99, 17.99 and 18.51 ms on first
  dismissal at midnight. The slow frame spent 22.73 ms between paint
  and submission. Preparing two more frames at 27 and 80 ms left the
  animation duration unchanged. Repeating at midnight gave 17.26,
  19.95 and 17.64 ms. A separate turn into night peaked at 27.70 ms,
  including 13.58 ms waiting for Present to return.
- `cargo run --locked -p orca-interface --example dial_frames -- --prepare --dismiss --hz=360`
  found first-use costs of 25.25 and 17.88 ms near 28 and 78 ms of
  motion with the old preparation. After the fix the first pass peaked
  at 9.97 ms and a separate run with `--hz=300` peaked at 9.92 ms.
  These are off-screen draws with GPU readback.
- Passed live for the native window. Inspected frames from
  `python scripts/probes/glass-frames.py OUT LAB --pod`. The probe now
  turns both dials to 00:09 and checks that 2.5.6 holds night before
  dismissal. At exact midnight the reference sometimes returned to
  Sunrise. Dismissal reached 44, 88 and 100 percent at 44, 72 and
  169 ms in the native capture. The reference reached 79 and 100
  percent at 160 and 325 ms. The stars stayed visible in both.
  Three timing-only repeats at 00:09 gave peak dismissal gaps of
  17.17, 17.31 and 17.05 ms. Turning into night peaked at 21.64 ms.
- Both Privacy pages faded into blurred Terms text before it cleared.
  Native progress reached 25, 90 and 98 percent at 49, 105 and 126 ms.
  Edge captured one intermediate sample at 19 percent. Both player
  menus opened over stars and settled on a solid background. The
  native sky and dial plate reached 94 and 93 percent at 240 ms and
  both reached 99 percent by 266 ms. In Edge the plate was still
  light at 69 percent sky progress. Both settled by the next sample.
- Passed simulation for guest menu acrylic over artwork. Contrast
  across the cover edge fell from 32 to 10 at 25 ms and to zero at
  150 ms in fixed-time native frames. Edge went from 30 to 6 at
  127 ms and to zero at 263 ms. Blur was visible as the menu opened.
  Screenshot times measure capture completion. The sparse browser
  frames cannot establish relative display speed.
- `cargo test --locked -p orca-interface --test transition --test sky`
  passed 29 tests. Native filters `a_nested_settings`, `horizon_turn`,
  `the_dial_panel`, `artfade` and `rounding_into_midnight_keeps_the_night_sky`
  passed ten. The ignored GPU test `first_night_turn` passed with a
  14.37 ms peak on reversal. The fix passed `scripts/precommit.py`
  with 1325 Rust tests passed and 36 ignored.

## Cover and sky fade (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1. Base `bce8c4b`, fix and tests
`9fd9011`. The dial now fades the whole backdrop over the sky in 800 ms.
Foreground colours, panel, ring and sun follow the same clock. The dial
accepts another press during the fade. Reduced motion changes the light
immediately. The track crossfade keeps its own clock.

- Failed before the fix. In the native test
  `cover_light_crosses_the_sky_without_a_colour_step`, Show the sky
  changed the red channel by 239 in one step on the default adapter.
- Passed simulation on real GPUs. Ran
  `cargo test --locked -p orca-native cover_light_crosses -- --ignored --nocapture`
  with `ORCA_DEV_ACCOUNTS=off` on the NVIDIA GeForce RTX 5070 Laptop GPU.
  Repeated with the same test binary and `ORCA_DEV_ADAPTER=Intel(R) Graphics`.
  The native shell drew a simulated Pod with a blue test cover and the dial
  open, 900x640 with four samples. GPU readback at (9, 320) every 25 ms
  of animation went from RGB (7, 22, 68) to (246, 238, 210) and back.
  The largest channel step was 12 on each adapter in each direction.
  Reversing at 400 ms kept the colour within two levels at the turn and
  returned to the original cover. Inspected the NVIDIA frames saved with
  `ORCA_DEV_COVER_FRAMES`. This measures rendered colours. Display timing
  was not tested. No player was started.
- `cargo test --locked -p orca-native -- artfade the_dial_panel` passed
  seven tests including reversal, reduced motion, day and night colours.
  `scripts/precommit.py` passed with 1320 Rust tests passed and 36
  ignored, 379 desktop tests passed and one expected failure. No tag
  or release. The full comparison with 2.5.6 remains open.

## Transitions and glass audit (2026-12-19)

Partially supported at 1ccc39f. Probe `aec7554`. Keep 3.1.52 open.
Windows build 26200, RTX 5070 Laptop GPU, 1100x740 at 96 DPI, native
debug build, isolated desktop, simulated player and accounts off.

- `python scripts/probes/glass-frames.py OUT LAB` recorded PrintWindow
  frames in `target/audits/glass/frames` and `repeat`. LAB was dist-lab
  from `node build-lab.mjs` on v2.5.6 with local dependencies. Edge
  159.0.4402.72 ran the reference pages headless with network access
  blocked by the probe. Capture rates differ between the two programs.
- `python scripts/motion/screen-progress.py` on the three 2.5.6 archives
  in frames261/ref4 (Windows build 26300 per log.txt) put the first
  sample at or above half the Settings rail change at 210, 178 and
  215 ms. The two native screen.zip recordings gave 207 and 183 ms.
- The probe projects each crop onto the final change. In the first
  native recording Privacy to Terms reached 18, 83 and 98 percent at
  60, 109 and 136 ms. The reference had one intermediate sample at
  38 percent. The native sky and dial plate reached 56 and 42 percent
  at 151 ms and both settled within two percent by 285 ms. The player
  menu reached 65 percent at 70 ms and 99 percent at 166 ms. Both
  versions use a solid player menu at night. The dial uses glass.
- The first Settings transition had a long gap. The probe found
  78.24 and 74.18 ms between consecutive Present returns during motion.
  The Terms peaks were 17.08 and 16.09 ms. Capture can stall the window.
  The sparse reference frames cannot rule out a late blur.
- `cargo test --locked -p orca-interface --test transition --test sky`
  passed 29 tests. The native tests filtered by `a_nested_settings` and
  `horizon_turn` both passed. No animation durations changed.

Retest at `ac94fa8` on the same machine. A local copy of the probe with
captures disabled gave a 93.34 ms peak gap on Settings. The layout
repeatedly shaped the same paragraphs and the GPU had only prepared
the whole screen blur. The fix reuses matching lines across adjacent
layouts and prepares the nested fade and blur together.

- `python scripts/probes/glass-frames.py OUT --timing-only` gave 17.48 ms
  for Settings. With captures and the same LAB the peak was 17.10 ms.
  Pillow ImageChops.difference on the final Terms and returned Home
  PNGs from frames and fixed found no different pixels.
- The dial dismissal still took 36.07 ms between Present returns without
  captures. Compare a Pod menu over artwork and retest dismissal before
  closing this check. `scripts/precommit.py` passed 1249 Rust tests with
  23 ignored and 379 desktop tests with one expected failure.

## First interaction audit (2026-12-19)

Passed live for the native window in 3.1.47. Fix and probes `5ad4225`.
This is the third completed check. The version advances from 3.1.12 to
3.1.17. Window placement still needs a physical disconnect and Snap.

Windows 11 build 26200, GeForce RTX 5070 Laptop GPU, 96 DPI, 1100x740,
local sky maps, Cargo 1.99.1, Python 3.11.9 and Windows PowerShell 5.1.
`cargo build --locked -p orca-native` produced the debug executable.
`python scripts/probes/dial-desktop.py OUT` ran `dial-idle.ps1` on a
separate desktop with an isolated profile, simulated player and accounts
off. Input went only to the test process. The startup runs added
`--warm-step 13`. Idle runs waited ten seconds then another 65 seconds.
Both retests added `--reverse`.

One process per row. Input measures posting to the first MouseInput
event. Draw ends at submission. All times are milliseconds from the
performance counter in the probe and the frame log.

| Build and press | Open input | Peak open draw | Night input | Peak night draw |
| --- | ---: | ---: | ---: | ---: |
| 50db2a7 startup | 209.22 | 17.98 | 12.30 | 14.24 |
| Fixed startup | 30.60 | 6.11 | 64.64 | 8.06 |
| 50db2a7 idle | 3.50 | 3.90 | 0.36 | 7.92 |
| Fixed idle | 3.56 | 3.16 | 0.31 | 8.21 |

- Failed before the fix. Step 14, the dark glass panel, took 241.39 ms.
  In a separate run with the warm-painted marker, painting took 0.82 ms
  and submission took 235.63 ms. Starting map decoding earlier left
  step 14 at 233.46 ms. That experiment was reverted.
- The window now prepares that panel before showing. This moved work
  into launch. `python scripts/probes/radeon-startup.py OUT --idle 2`
  captured first content at 1103.8 ms before and 1437.1 ms after the
  change. Both runs had visible content after idle. The startup night
  press still waited for later preparation. These probes do not measure
  scanout or guarantee a frame budget.
- Both runs saved midnight. The probe dragged the sun to 10:00 and back.
  PrintWindow measured mean green in a 40x40 sky patch at (80,80).
  It read 5, 227 and 5 in both runs. Local evidence is under
  `target/audits/dial` in `check-50db2a7-start`, `check-50db2a7-idle`,
  `measured13`, `earlier13`, `testreverse`, `verifiedidle`, `first-before`
  and `first-final`.
- Passed simulation. `cargo test --locked -p orca-native first_night_turn -- --ignored --nocapture`
  in full mode passed with the local maps. The test checked both sunrise
  crossings and the return to midnight. Peak reversal draw including GPU
  readback was 7.47 ms.
  `scripts/precommit.py` passed with 1248 Rust tests passed, 23 ignored,
  379 desktop tests passed and one expected failure. No tag or release.

## Window placement after maximize (2026-12-20)

Base `bec1e97`, fix and tests `a757fbc`. Windows 11 build 26200, Cargo
1.99.1, Python 3.11.9 and Pillow 12.2.0. Built the native debug window
with `cargo build --locked -p orca-native`. The probes used an isolated
profile, simulated player and accounts off. Keep 3.1.42 open at 3.1.34.

- Failed before the fix. `python scripts/probes/window-placement.py OUT`
  put a 900x640 window above the desktop and beyond its right edge.
  After maximizing, posting WM_DISPLAYCHANGE and restoring, the window
  returned to (40, -100) and (2020, 40). The second case included
  minimizing and returning through the tray while maximized.
- Passed simulation for display loss. The same probe recovered the
  window to (40, 0) and (1020, 40). Between WM_ENTERSIZEMOVE and
  WM_EXITSIZEMOVE a display change left the placement alone until the
  move ended. A separate SetWindowPos check with the same maximize,
  display change and restore sequence put the bar in the gap above
  display 5 at (-4000, 400). GetWindowRect returned (-4000, 977) for
  the restored top left, at the top of that display.
- Passed live for window controls. The placement probe verified both
  half-screen bounds, maximize and restore by double-click, minimize
  and tray return on the primary and secondary displays. The frame
  trace showed no drawing or buffer resize while minimized.
- `python scripts/probes/multiple-displays.py OUT 2 1 5 2` passed the
  size, control, dial and pacing checks at 96 and 144 DPI across the
  NVIDIA and Intel displays. The longest interval across a move was
  67.7 ms on the way to display 5. `cargo test --locked -p orca-ui --lib`
  passed 39 tests. `scripts/precommit.py` passed with 1325 Rust tests
  passed and 36 ignored.
- Not tested live with Windows Snap, a held pointer drag or a physical
  display disconnect. The probe used SetWindowPos and messages to the
  test window. No version change, tag or release.

## Window placement audit (2026-12-19)

Partially supported. Keep 3.1.42 open at version 3.1.12. Fix and probe
`1522aed`. Windows 11 build 26200, NVIDIA GeForce RTX 5070 Laptop GPU,
Cargo 1.99.1, Python 3.11.9 and Pillow 12.2.0. Built with
`cargo build --locked -p orca-native`. The debug window used an isolated
profile, simulated player and accounts off.

- Failed at `c4dedc8`. In the first tray checks of
  `python scripts/probes/window-placement.py OUT`, a 900x640 window
  stayed at (40, -100) with the title bar above the desktop. A second
  placement at (2020, 40) left the entire window beyond the right edge.
  On minimize, Windows reported 146x28 and the frame trace showed a
  buffer resize and a draw at that size.
- Passed live for minimize and tray restore. The probe clicked Minimize
  and sent the tray icon's left button release to the test process.
  Both 960x1032 halves of the primary work area, the maximized window
  and both secondary window positions survived. The secondary windows
  measured 1350x960 at 144 DPI on display 1 and 900x640 at 96 DPI on
  display 5. The trace showed no resize of the buffers or draw between
  the minimized size event and the tray callback in all five cases.
- Passed simulation for stranded positions. The tray callback returned
  the window to (40, 0) and (1020, 40). Repeating the placements
  and posting WM_EXITSIZEMOVE and WM_DISPLAYCHANGE to the test window
  gave the same results. Double-clicking the recovered bar maximized
  and restored it. Local traces and captures are under
  `target/audits/placement` in `before3` and `probe2`.
- `python scripts/probes/multiple-displays.py OUT 2 1 5 2` passed the
  DPI, control, panel and pacing checks. `cargo test --locked -p orca-ui --lib`
  passed 35 tests including four placement regressions.
  `scripts/precommit.py` passed with 1248 Rust tests passed and 23 ignored.
- Not tested live with Windows Snap, a held pointer drag or a physical
  disconnect. SetWindowPos supplied the half-screen bounds. Repeat with
  Snap, drag across the gap between displays, then unplug the display
  holding Orca. Check that the bar can move the window again both
  immediately and after tray restore. No tag or release.

## Multiple displays audit (2026-12-19)

Passed live for the multiple displays check listed at 3.1.37. Fix and
probe `e55e70c`. This is the second completed audit, so the version
advances five patches from 3.1.7 to 3.1.12. Co-fronting through Radeon
startup remain open. No tag or release.

Windows 11 build 26200, Cargo 1.99.1, Python 3.11.9, Pillow 12.2.0.
Windows reported these outputs through EnumDisplayDevices and
EnumDisplaySettings. GetDpiForWindow supplied the DPI at each stop.
Driver versions came from Win32_VideoController.

| Display | Adapter | Driver | Pixels | Hz | DPI |
| --- | --- | --- | --- | ---: | ---: |
| 2 (primary) | NVIDIA GeForce RTX 5070 Laptop GPU | 32.0.16.1771 | 1920x1080 | 60 | 96 |
| 1 | Same NVIDIA | 32.0.16.1771 | 2560x1600 | 165 | 144 |
| 5 | Intel(R) Graphics | 32.0.101.9150 | 1920x1080 | 60 | 96 |

- Failed before the fix at `189bc04`. With NVIDIA drawing, moving the
  opening dial from 2 to 1 kept the median interval at 16.7 ms. Moving
  from 1 to 5 kept it at 6.9 ms. With Intel drawing, even a fresh
  opening on 1 took 17.0 ms per frame at the median. The beat thread
  kept the old output during motion and the swap chain missed displays
  on the other adapter. Orca now matches the window's monitor across
  adapters and caps its wait before Present at half a refresh.
- Retested the native debug build with `cargo build --locked -p orca-native`
  and `python scripts/probes/multiple-displays.py OUT 2 1 5 1 2 5 2`.
  Run once with the default NVIDIA renderer and once with
  `--adapter "Intel(R) Graphics"`. Each run kept its rendering device,
  moved one real window with SetWindowPos during animation and used
  an isolated profile with the simulated player and accounts off.
- All 12 crossings preserved a 900x640 logical window. PrintWindow
  captured 900x640 and 1350x960 pixels. The dial text and ticks stayed
  sharp. The panel crop after each move matched a fresh opening on the
  destination pixel for pixel. At all 14 stops, DPI-scaled mouse messages
  to the test window hit Settings, Back and the dial. The physical
  pointer did not move as part of the test.

The probe uses `scripts/motion/pace-native.py` on performance counter
traces. Ranges below cover individual moves after SetWindowPos returned.
Only intervals where the earlier frame requested another count. DXGI
reported too few displayed frames on some outputs to measure scanout.
These times measure returns from Present.

| Renderer | Destination | Median (ms) | p95 (ms) |
| --- | --- | ---: | ---: |
| NVIDIA | 60 Hz | 16.6-16.7 | 17.0-17.1 |
| NVIDIA | 165 Hz | 6.0-6.1 | 6.6 |
| Intel | 60 Hz | 16.6-16.7 | 17.0-17.1 |
| Intel | 165 Hz | 6.0 | 6.4-7.1 |

One pause remains during the first DPI resize from 1 to 5 with NVIDIA
drawing. Including the move itself, the longest interval was 78.9 ms.
Repeating with `OUT 2 1 5 1 5 2` and the resize markers in `motion.frames`
gave 83.3 ms on that crossing and 17.1 ms on its repeat. The time
between `resize-buffers` and `resize-wrap` inside the DXGI resize was
65.9 ms and 4.6 ms respectively. Intel's longest interval across any
move on the original route was 24.6 ms. Local PNGs and traces are in
`target/audits/displays` under `final-nv`, `final-intel` and `resize-nv`.

`cargo test --locked -p orca-ui --lib` passed 31 tests, including the
output change and fast display regressions. The wait test failed with
the old six millisecond delay. `python scripts/probes/test_radeon_startup.py`
passed both tests. `scripts/precommit.py` passed at `e55e70c` with
1244 Rust tests passed and 23 ignored. Rebuilding at 3.1.12 and running
the same probe with `OUT 2 1 5 2` passed on NVIDIA.

## Radeon startup retest (2026-12-20)

Base `5240ee7`, probe and tests `c18f5fb`. Windows 11 build 26200,
Cargo 1.99.1, Python 3.11.9 and Pillow 12.2.0. Win32_VideoController
listed Intel(R) Graphics 32.0.101.9150 and NVIDIA GeForce RTX 5070
Laptop GPU 32.0.16.1771. Keep 3.1.32 open at 3.1.34.

- Failed before the fix. With `--before OLD_DEBUG_EXE --adapter "Intel(R) Graphics"`,
  the earlier build drew on NVIDIA and the replacement drew on Intel.
  The probe reported only Intel. The saved capture logs for the Intel
  update row on 2026-12-19 show the same switch. That row measures the
  replacement only. The probe now applies the adapter and sample options
  to both launches, checks each log and records both choices.
- Passed simulation. `python scripts/probes/test_radeon_startup.py`
  passed five tests, including rejection of a build that ignored the
  adapter selection. `cargo test --locked -p orca-ui --lib window::sample_tests`
  passed four fallback tests. The pre-commit scans and Python compilation
  passed.
- Passed live on Intel and NVIDIA. Built with `cargo build --locked -p orca-native`.
  Ran `python scripts/probes/radeon-startup.py OUT` with a fresh folder
  per row, a simulated player and accounts off. Used `--adapter "Intel(R) Graphics"`
  for Intel, the default for NVIDIA and `--single` for one sample.
  Home was visible in each first content capture and after idle.
- Passed simulation for update restarts. `--before OLD_DEBUG_EXE` replaced
  a debug copy of 3.1.22 with 3.1.34 in the same isolated profile. Both
  launches used the same adapter and four samples in each update run.

| Adapter and start | Samples | First content (ms) | Idle (s) | CPU (% of one core) |
| --- | ---: | ---: | ---: | ---: |
| Intel, fresh profile | 4 | 945.9 | 15.07 | 0.00 |
| Intel, update restart | 4 | 881.4 | 15.08 | 0.00 |
| Intel, fresh profile | 1 | 505.0 | 15.08 | 0.31 |
| NVIDIA, fresh profile | 4 | 888.5 | 15.08 | 0.00 |
| NVIDIA, update restart | 4 | 908.8 | 15.08 | 0.10 |

One observation per row. First content includes capture time. The trace
showed no frame starts during idle. CPU values are rounded by
`window-capture.ps1`. The driver overlay setting was unknown.

Not tested live on the affected Radeon. The first start after boot and
the update restart still need captures and idle measurements with the
overlay on and off. No version change, tag or release.

## Radeon startup audit (2026-12-19)

Probe and tests `4733d0a`. Windows 11 build 26200, Intel(R) Graphics
32.0.101.9150 and NVIDIA GeForce RTX 5070 Laptop GPU 32.0.16.1771
from Win32_VideoController. Cargo 1.99.1, Python 3.11.9, Pillow 12.2.0.
Native debug build 3.1.7, 900x640 at 96 DPI. Keep 3.1.32 open.

- Passed live on these two adapters. `cargo build --locked -p orca-native`
  then `python scripts/probes/radeon-startup.py OUT` for each row below
  with a fresh output folder, simulated player and accounts off. Intel
  used `--adapter "Intel(R) Graphics"`. Windows chose NVIDIA by default.
  The one-sample run added `--single`. Automatic selected four samples.
- Passed simulation for the update restart. `--before OLD_DEBUG_EXE`
  ran a debug build of v3.0.3 (`37e4b6e`) on NVIDIA, closed it and put
  3.1.7 in its place with the same isolated profile. The replacement
  confirmed the previous process had ended and removed its old file.
  This exercised `--after-update` without installing or fetching an update.

| Adapter and start | Samples | First content (ms) | Idle (s) | CPU (% of one core) |
| --- | ---: | ---: | ---: | ---: |
| Intel, fresh profile | 4 | 711.3 | 15.17 | 0.41 |
| Intel, update restart | 4 | 832.6 | 15.13 | 0.21 |
| Intel, fresh profile | 1 | 565.5 | 15.13 | 0.31 |
| NVIDIA, update restart | 4 | 525.9 | 15.14 | 0.41 |

One observation per row. First content includes PrintWindow capture time.
The first and post-idle pictures showed Home in each run. No frame began
inside any CPU measurement interval in the performance counter trace.
The probe records the overlay setting supplied by the operator. These
runs used unknown. No driver setting changed.

- Passed simulation. `cargo test --locked -p orca-ui --lib window::sample_tests`
  passed four tests covering working, black, uniform, unreadable and
  unallocated targets and fallback after resize.
  `python scripts/probes/test_radeon_startup.py` passed two tests for
  ignoring a corner overlay on black and counting only idle frames.
  `scripts/precommit.py` passed with 1242 Rust tests passed and 23 ignored.
- Not tested live on the affected Radeon. Repeat automatic selection on
  the first launch after boot and after updating, with the driver overlay
  on and off. Compare CPU with the trace and inspect the images. The
  [reported driver thread](#radeon-follow-up-2026-12-18) remains unverified.
  No tag, deployment or release.

## Local data and diagnostics audit (2026-12-19)

### Sign-out diagnostics retest (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1, Python 3.11.9, Node 26.15.1.
Fixes and native sign-out test `68bc68d`, private test launcher
`c757dda`. This closes checklist item 3.1.27 and advances the working
version from 3.1.29 to 3.1.34.

- Failed before the fixes. `local_data_after_sign_out` found the short
  authorization value in the log. `credentials_and_pod_codes_are_removed_even_when_short`
  exposed an API key after an equals sign. The scrubber now handles
  header values after either separator and token fields in camel case.
  `report_tails_scrub_lines_from_older_versions` checked an older file.
- Failed before the fixes. `signed_readings_never_format_member_or_front_rows`
  found private fields in the window reader's debug text. It now prints
  only the kind of reply. `old_member_debug_output_does_not_reach_a_report`
  reproduced a leak from a flattened record. The scrubber now covers
  both flattened and multiline records and keeps the stack heading.
- Passed simulation. `cargo test --locked -p orca-app -p orca-diag -p orca-native -p orca-players -- local_data_after_sign_out liminal signed_in_picture scrub:: logfile:: crash:: diag::`
  passed 71 tests with nine ignored. The isolated sign-out test checked
  the reopened profile, log, crash file, report previews, crash text
  and clipboard command. It kept the timing fields and found none of
  the synthetic markers. No report was sent or clipboard changed.
  `cargo test --locked -p orca-catalog token::tests` passed 19 tests.
  `node scripts/probes/liminal-window.mjs` passed.
- Partially supported. `python -I scripts/probes/local-data.py` read
  one installed profile and two logs with no matches or read errors.
  No snapshot or crash note was present. The scan cannot identify
  unlabelled private text or establish that sign-out just happened.
- The initial `live_liminal_window_sign_in` run returned Waiting
  instead of On. Signing out of Liminal in the window can leave a
  Google session active. The test launcher now offers
  [a separate private window](docs/decisions/0027-liminal-profile-sync.md#testing-another-account).
  `private_liminal_window_keeps_the_saved_sign_in_separate` checked
  the profile path and Edge and Chrome launch arguments.
- Passed live. After sign-in in the separate Edge InPrivate window
  opened by `liminal-live --private-window`, ran
  `cargo test --locked -p orca-native live_local_data_after_sign_out -- --ignored`
  with `ORCA_DEV_ACCOUNTS=off`. The native test read a signed-in
  system, kept sharing off, pressed Sign out in an isolated copy and
  reopened its profile. The reader was off. The snapshot and temporary
  profile files were absent.
- No checked member ids, names, nicknames, picture links, test
  credentials or invitations appeared in the profile, log, panic note,
  crash report text, previews or clipboard export. The test compared
  member fields in memory and checked values under five characters
  only when quoted. It triggered a panic and used a Pod fixture.
  It removed its temporary files without changing the saved browser
  profile, sending a report or writing to the clipboard. Orca's
  Sign out stops the reader and leaves the browser session intact.
- At `68bc68d`, `scripts/precommit.py` passed with 1306 Rust tests and
  33 ignored. The desktop suite passed 379 tests with one expected
  failure. No tag, deployment or release.

### Earlier sign-out checks (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1, Node 26.15.1, Python 3.11.9.
Sign-out fix `093eb94`, diagnostics and probe `2f00353`. Version 3.1.7.

- Failed before the fix. Signing out while a browser reply or token
  response was pending let the old sign-in store a refresh token again.
  Orca checks for sign-out before the exchange and again under the lock
  that protects both the token store and memory.
- Passed simulation. `cargo test --locked -p orca-catalog token::tests`
  passed 19 tests. Both late replies left the mock store empty and
  a fresh sign-in worked.
- Failed before the fix. Short credentials and Windows account names
  survived log scrubbing. A thread name put an invitation in a panic
  note. Liminal debug output included private member data. An older log
  could pass an invitation straight to a report. Orca now scrubs the
  whole panic note and rechecks older lines when building reports.
  It leaves existing files in place.
- Passed simulation. `cargo test --locked -p orca-app -p orca-diag -p orca-native -- local_data_after_sign_out liminal signed_in_picture scrub:: logfile:: crash:: diag::`
  passed 58 tests and skipped six live checks. In an isolated process,
  `local_data_after_sign_out` used a made-up signed-in member, pressed
  Sign out and reopened the profile. The profile, log, panic note,
  report previews, crash report text and clipboard export contained
  none of the test markers. The export kept the timing fields. The
  worker left its cache folder empty, and the private picture test
  kept the listener's own picture on disk. No report was sent.
- Partially supported. `python -I scripts/probes/local-data.py` checked
  one installed profile and two logs. No credential, invitation or
  member patterns matched. No snapshot or crash file was present.
  The scan prints counts only and cannot rule out unlabelled names.
- `scripts/precommit.py` passed with 1241 Rust tests passed and 23
  ignored. The desktop had 379 passed and one expected failure.
  Svelte reported no errors or warnings.
- Not tested live during the earlier checks. The retest above
  covers the sign-out sequence with a signed-in system.

## Discord presence audit (2026-12-19)

### Discord quick toggle and count confirmation (2026-12-20)

Windows 11 build 26200, Discord Phoenix (Discord.exe file version
0.1.0.2383), Cargo 1.99.1. Base `0dd9195`, fix and tests `e6d4280`.
Audit 3.1.22 remains open. The audit branch stays at 3.1.34.

- Failed before the fix. `cargo test --locked -p orca-app --lib -- a_quick_toggle a_pending_count`
  reproduced both failures on Windows test pipes. Switching off and on
  before the worker ran sent 3 of 8 to the old account instead of a clear.
  Settings also reported an unanswered count as accepted after Discord
  acknowledged the previous count.
- Passed simulation. The same tests passed after the fix and on 20 more
  runs of the orca-app test binary. The first pipe received a clear,
  the second account received 3 of 8 after a new handshake, and an
  unanswered count no longer showed as confirmed.
  `cargo test --locked -p orca-app -p orca-native discord` passed 28 tests
  and ignored four. The restart test restored 2 of 8, changed to 3 of 8
  and cleared on switch-off.
- Passed live for the connection and clear only. Before and after the fix,
  `live_discord_acknowledges_a_clear --ignored --nocapture` in the orca-app
  test binary received READY and a matching clear reply. The application
  id was supplied at runtime. No Pod was shown by this check.
- Not tested live. The [restart check](docs/design/discord-presence.md#checks)
  needs an opted-in test profile. Verify 2 of 8 before and after restart,
  then 3 of 8 and removal from the profile when sharing stops.
- `scripts/precommit.py` passed the scans, formatting, workspace Clippy
  and workspace tests with 1323 passed and 36 ignored. No tag or release.

### Discord activity retry (2026-12-19)

Windows 11 build 26200, Discord Phoenix 2.0.101989, Cargo 1.99.1.
Base `8ff6c74`, fix and tests `bbea277`. Keep 3.1.22 open at 3.1.34.

- Failed before the fix. `cargo test --locked -p orca-app --lib a_dropped_first_activity`
  timed out after READY when the first listener dropped the activity.
  The worker stopped scanning before it reached the working listener.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native discord`
  passed 26 tests and ignored four. The new Windows pipe test skipped a
  different account and sent the same 2 of 8 to a matching listener, then
  cleared it. The restart test allowed a new account after switch-off.
  Privacy distinguishes a failed connection from an unconfirmed activity.
- Failed live. `live_discord_acknowledges_a_clear --ignored --nocapture`
  in the orca-app test binary with the application id supplied at runtime
  received no READY. Fresh connections to both pipes closed before a write.
  Windows `GetNamedPipeServerProcessId` matched both to Discord. A separate
  `CreateFileW` check of the documented path also ended with Windows
  error 109 on both pipes. No status or clear was sent. The cause is unknown.
- Not tested live. Profile visibility, counts, recovery after restart and
  removal still require a working connection. No release or version change.
- `scripts/precommit.py` passed with 1321 Rust tests passed and 36
  ignored. The desktop had 379 passed and one expected failure.
  Svelte reported no errors or warnings.

### Discord connection and switch retest (2026-12-19)

Windows 11 build 26200, Discord 2.0.101989, Cargo 1.99.1. Base
`6f14194`, fix and tests `31f2ecf`. Keep 3.1.22 open at version 3.1.34.

- Failed before the fix. With the new tests,
  `cargo test --locked -p orca-app --lib -- a_refused_activity a_blocked_count_write`
  timed out on a refused activity and a count write blocked during switch-off.
  Orca now retries after refusal. Each write and its reply share a five
  second deadline. A partially written frame ends the connection.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native discord`
  passed 25 tests and ignored four. A Windows pipe closed before READY.
  Settings reported a retry and another pipe accepted 2 of 8 without a
  Pod change, then accepted the clear. Idle Privacy schedules a refresh
  while the enabled switch is visible. Settings distinguishes acceptance
  by Discord from whether another person can see the activity.
- Failed live. Ran `live_discord_acknowledges_a_clear --ignored --nocapture`
  in the orca-app test binary with the app id supplied at runtime. Both
  pipes closed without READY. Both fresh connections also closed before
  any write in the 100 ms check. No activity or clear was sent. The
  reason for the early disconnect is unknown. No restart this time.
- Not tested live. Profile visibility, count changes, recovery across
  restart and removal still need a working Discord connection.
- `scripts/precommit.py` passed with 1318 Rust tests passed, 35 ignored,
  379 desktop tests passed and one expected failure. No release or tag.

### Discord reconnect retest (2026-12-19)

Windows 11 build 26200, Discord 2.0.101989, Cargo 1.99.1. Base
`585513f`, fix and tests `f99ae59`. Keep 3.1.22 open at version 3.1.29.

- Failed before the fix. At `585513f` with the new test,
  `a_missing_count_reply_retires_the_pipe_even_if_discord_pings` timed
  out after six seconds. A pipe that accepted the initial activity but
  never answered the new count could keep the worker waiting forever.
  Orca now waits five seconds for the latest activity reply before
  dropping the connection. A ping does not reset that deadline.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native discord`
  passed 20 tests and ignored three. On Windows named pipes,
  `a_stalled_pipe_is_replaced_with_the_latest_count` started at 2 of 8.
  The server stopped answering when the count changed to 3 of 8.
  Without a further Pod change the worker reconnected on another pipe,
  sent 3 of 8 with the same start time and cleared on switch-off.
  The native shell test covered open, away and leave.
- Failed live. Ran the orca-app test binary with the application id
  supplied at runtime, `--ignored --nocapture` and the test names below.
  `live_discord_acknowledges_a_clear` got no READY on either pipe
  before or after restarting Discord. Windows
  `GetNamedPipeServerProcessId` identified Discord as the server of
  both pipes. A separate `NamedPipeClientStream` check saw broken
  pipes on write. The cause remains unknown.
- With `ORCA_DEV_DISCORD_PRESENCE=on`,
  `live_discord_presence_across_restart` requested 2 of 8. Discord
  restarted while the worker was waiting for its first connection.
  The check timed out after 90 seconds without an acknowledgement.
  The handshake failed before the worker could send the activity.
- Not tested live. Restart Discord with a Pod already showing, verify
  the restored count, change the count and turn presence off. Confirm
  the activity disappears from the profile. See the
  [live check](docs/design/discord-presence.md#checks).
- `scripts/precommit.py` passed at `f99ae59` with 1305 Rust tests
  passed and 32 ignored. No tag, deployment or release.

### Earlier pipe tests (2026-12-19)

Windows 11 build 26200, Discord 2.0.101989, Cargo 1.99.1, Node 26.15.1.
Fix and tests `ac0c8b7`. Version 3.1.7.

- Failed before the fix. `only_the_latest_activity_reply_updates_shown`
  accepted a late reply for the previous status. In
  `a_ping_does_not_acknowledge_a_clear` the pipe closed on a ping before
  Discord confirmed the clear. `a_count_change_keeps_a_partly_read_frame`
  lost the rest of a frame when a guest joined. Orca now keeps the read
  in progress and matches replies to the latest request. On switch-off
  it waits up to five seconds for the clear reply while answering pings.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native discord`
  passed 14 tests and skipped the live check. On Windows named pipes the
  worker reconnected to a different pipe without another Pod update,
  restored 2 of 8 with the original start time, sent 3 of 8, cleared on
  switch-off and sent 2 of 8 on switch-on. The native shell counted only
  seated people in open and away views and removed the count on leave.
- `scripts/precommit.py` passed. Rust had 1234 passed and 23 ignored.
  The desktop had 379 passed and one expected failure. Svelte reported
  no errors or warnings.
- Failed live. Ran `live_discord_acknowledges_a_clear` with `--ignored`
  in the orca-app test binary with the application id set at runtime.
  Neither Discord pipe returned READY, including on retries ten seconds
  apart. No activity or clear was sent. The cause is unknown.
- Not tested live. Restart Discord during a Pod, confirm the count after
  reconnecting and check that turning presence off removes the visible
  status. Keep 3.1.22 open. No tag, deployment or release.

## Friends and presence audit (2026-12-19)

### Friends reconnect check (2026-12-19)

Passed live at `f8cfd11` on Windows 11 build 26200, Cargo 1.99.1. This
closes checklist item 3.1.17 and advances the working version from
3.1.24 to 3.1.29. No tag, deployment or release.

With `ORCA_DEV_ACCOUNTS=off`, `ORCA_DEV_FRIENDS_AT=https://api.orca.watchthelight.org`
and both `ORCA_DEV_FRIENDS_DIR` and `ORCA_DEV_DATA_DIR` unset, run
`cargo test --locked -p orca-app --lib friends_reconnect -- --ignored --nocapture`.
The test ran three headless Orca App instances in one process with
separate data folders. It used the deployed service and a test WebP.
It did not exercise the desktop controls.

- Both friends saw each other online and read the expected picture
  after accepting a request by code. A stranger saw no presence
  or picture for the requester.
- One client kept sending heartbeats. It saw the other offline after
  151 seconds without a heartbeat. Reopening the second client kept
  its id. The first saw it online with the picture cleared, then
  offline with the picture restored when it hid its presence.
- With the second client closed again, the first removed the friend.
  After reconnecting with presence on, both lists and request queues
  were empty. Neither former friend could read the other's picture.
  The stranger still had no access. The test deleted all three
  service profiles and their temporary folders.
- `scripts/precommit.py` passed at `f8cfd11`. The workspace run
  passed 1292 Rust tests and ignored 30, including the live check
  run separately above.

### Earlier local checks (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1, Node 26.15.1, Wrangler 4.176.0.
Native fix `ecf5382`, local service test `7852cfc`. Version 3.1.7.

- Failed before the fix. `removing_one_of_two_friends_with_the_same_name_uses_the_selected_id`
  selected the second friend but the confirmation targeted the first.
  The details page now uses the Orca id for removal, retries and stats.
  A refresh updates the name or closes the page if the friend is gone.
- Failed before the fix. `turning_friends_off_retires_pending_presence_and_picture_reads`
  found a late reply could turn Friends back on in the window. Turning
  it off clears the lists and cached pictures. Old replies no longer
  replace a newer Friends list or list of hosted Pods.
- Passed simulation. `cargo test --locked -p orca-native friend` passed
  six tests, including both regressions and a delayed list and picture
  arriving after removal.
- Passed simulation. `node services/reports/test/friends.mjs http://127.0.0.1:18817 --presence`
  passed 31 checks with temporary identities and local D1. After acceptance
  the test stopped heartbeats for 151 seconds. The friend went offline,
  came back without a picture, then hid presence and restored the picture.
  After removal and another heartbeat neither side saw the other in the
  list or could fetch the other's picture. A stranger had no access.
- The same command without `--presence` first stopped on a response
  without a friends list. The status was not recorded. All 69 checks
  passed on rerun. `scripts/precommit.py` passed with 1228 Rust tests
  passed and 22 ignored, 379 desktop tests passed and one expected failure.
- Not tested live during the local run. The reconnect check above
  covers the remaining two-client test.

## Liminal co-fronting audit (2026-12-19)

At `41aafce` with the Friends changes, a further public check at 13:46 UTC
with `cargo run --locked -p orca-app --example liminal-live -- <profile>`
found two fronting on `sameoldshell` and one on `geministarlights`.
The change within one system remains unverified.

### Public profiles and guest checks (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1, Node 26.15.1. Public reader at
`c4d37cb`, guest and Friends tests at `a3a03e9`. Version 3.1.7.

- Passed live for two steady public profiles. `cargo run --locked -p orca-app --example liminal-watch -- 180 0.19 <folder> sameoldshell geministarlights`
  read each profile four times from 13:04 to 13:13 UTC. The first kept
  the same two members in order, both with pictures. The second stayed
  at one member. These were separate systems. The watcher was stopped
  during its final sleep. The temporary pictures and watch log were removed.
- Passed simulation with public pictures. With `ORCA_DEV_COFRONT_DIR`
  set to the first watch snapshot, `cargo test --locked -p orca-native real_liminal_pictures_read_compose_and_fit -- --ignored --nocapture`
  composed a 6114-byte WebP. A guest connected through `MemoryNet`
  received the first member's name and the same bytes and decoded them.
- Passed simulation. `cargo test --locked -p orca-native more_cofront`
  passed 12 tests. The guest now reads the engine's view after each
  change from one to two, reversed order, three, six and back to one.
  The seat and an existing Pod Chat line lost the picture together.
  `cargo test --locked -p orca-interface --lib cofront` passed 14 tests.
  `cargo test --locked -p orca-interface --test cofront_places --test avatar_fade`
  passed 12 tests.
- Passed simulation. `node services/reports/test/friends.mjs http://127.0.0.1:18799`
  passed 69 checks against the local Worker and D1 with Wrangler 4.176.0.
  Test accounts saw the picture disappear and return with the new name.
  A former friend could no longer read it or see presence. Wrangler
  4.98.0 could not load the configured compatibility date.
- `scripts/precommit.py` passed. Rust reported 1225 passed and 22 ignored.
  Desktop reported 379 passed and one expected failure.
- Not tested live. A single system changing from one to several and
  back, with a peer checking order, missing pictures and the extra
  count in seats, Pod Chat and Friends. Keep 3.1.12 open. No release.

### Initial co-fronting checks (2026-12-19)

Windows 11 build 26200, Cargo 1.99.1, Node 26.15.1. Version 3.1.7
at `d732c50`, Friends fix at `84a0f4c`. Target 3.1.12 remains open.

- Passed live for a steady public front. The native test built at
  `416677f`, `real_liminal_front_is_followed_by_the_worker_and_recomposed_once`,
  watched the public test profile `sameoldshell` for six minutes. It saw
  two members fronting and composed one 6114-byte WebP. No change of
  front was observed. The temporary picture and log were removed.
- Failed before the fix. In
  `a_peer_loses_the_merged_picture_when_one_member_without_a_picture_remains`,
  Friends kept the merged picture after the list reported no picture.
  Seats and Pod Chat cleared it. Each list now respects its own picture
  flag. When no list needs the picture, Orca drops it and ignores late
  replies from that request.
- Passed simulation. `cargo test --locked -p orca-native more_cofront`
  passed 12 tests. Two local shells followed one, two, the same two in
  reverse order, six and one again. The test supplied the Pod view and
  Friends replies locally. `a_late_picture_cannot_restore_a_previous_front`
  covered separate list updates and replies after a new request.
- Passed simulation. `cargo test --locked -p orca-interface --lib cofront`
  passed 14 tests for order, initials, slices and the extra count.
  `cargo test --locked -p orca-interface --test cofront_places --test avatar_fade`
  passed 12 drawing and transition tests. `cargo test --locked -p orca-engine --test pod picture`
  passed four tests with an in-memory Pod.
- `scripts/precommit.py` passed for the fix. Rust reported 1225 passed
  and 22 ignored. Desktop reported 379 passed and one expected failure.
- Not tested live. Follow one member to several and back on a real
  system. Check the order, missing pictures and extra count with a peer
  watching seats, Pod Chat and Friends. No tag or release.

## Liminal sign-in audit

### Sign-in audit closed (2026-12-19)

The owner confirmed the audit was already complete and asked to check
off 3.1.7. The version moves from 3.1.2 to 3.1.7. No tag or release.

Retest at `416677f`, Windows 11 build 26200, Cargo 1.99.1, Node 26.15.1.

- Passed live for public recovery. `cargo test --locked -p orca-native live_liminal_closed_window_recovery -- --ignored --nocapture`
  applied the public name and picture, restored the listener with sharing
  off and cleared the cache on disconnect. The private front was simulated.
- Passed simulation. `node scripts/probes/liminal-window.mjs` passed.
- `scripts/precommit.py` passed for `d732c50`. Rust reported 1223 passed
  and 22 ignored. Desktop reported 379 passed and one expected failure.
  `cargo test --locked -p orca-app -p orca-native -p orca-players liminal`
  passed 58 tests and ignored eight after the Friends fix.
- Failed. `cargo test --locked -p orca-app live_liminal_window_sign_in -- --ignored`
  returned `Waiting` instead of `On`. This run did not independently verify
  a signed-in switch, expiry or reconnect.

### Separate Chrome launch and location fade (2026-12-19)

Commit `3efac47`, Windows 11 build 26200, Chrome 159, Cargo 1.99.1,
Node 26.15.1. Version 3.1.2. No release.

- Passed live for launching Chrome and loading the reader. With regular
  Chrome running and no advertised debugging address, launched Chrome
  with the arguments in decision 0031. The separate profile published a
  loopback port. `cargo test --locked -p orca-players live_liminal_separate_chrome_opens -- --ignored`
  opened a Liminal tab there and found the page reader.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native -p orca-players liminal`
  checked the profile path and launch arguments, refusal, session loss
  and restoration. The first sign-in can take longer than one page read.
- Not tested live. Follow the signed-in checks below. In the separate
  Chrome profile, sign in on Liminal once. Only the regular profile needs
  Chrome's connection approval. Keep 3.1.7 open.
- Passed simulation. Before the fix, `sharing_location_eases_from_the_sky_already_on_screen`
  found the transition complete halfway through the two-second sky fade.
  `cargo test --locked -p orca-native scenes::tests` passed with the new
  fade, reversal, shorter rotation, dial control and reduced motion.
  `cargo test --locked -p orca-native first_night_turn -- --ignored`
  passed on the local GPU with the off-screen shell.
- `scripts/precommit.py` passed. Rust reported 1223 passed and 22 ignored.
  Desktop reported 379 passed and one expected failure. The local debug
  build opened with a fresh profile.

### Chrome sign-in and public recovery (2026-12-19)

Commit `7fe8c79`, Windows 11 build 26200, Chrome 159, Edge 159,
Cargo 1.99.1, Node 26.15.1. Target 3.1.7 remains open at 3.1.2.

- Passed live. `cargo run --locked -p orca-app --example liminal-live -- geministarlights`
  found four public members and one fronting. The earlier network failure
  below did not recur. `cargo test --locked -p orca-native live_liminal_closed_window_recovery -- --ignored --nocapture`
  applied the public name and picture, restored the listener's name and
  picture with sharing off and removed the public cache on disconnect.
  The intervening private identity was simulated. No Pod or Friends
  service was used.
- Failed. `cargo test --locked -p orca-app live_liminal_window_sign_in -- --ignored`
  got `Waiting` instead of `On` in the separate window.
- Passed live for installation detection only.
  `cargo test --locked -p orca-players live_liminal_chrome_installation -- --ignored`
  verified a supported Chrome executable. The browser did not publish a
  debugging endpoint. No Chrome session was read.
- Passed simulation. `cargo test --locked -p orca-app -p orca-native -p orca-players liminal`,
  `cargo test --locked -p orca-native more_cofront` and
  `node scripts/probes/liminal-window.mjs` covered refusal, approval for a
  new tab, tab closure, source changes, expired consent, late replies
  and restoration. The private picture stayed off disk.
- `scripts/precommit.py` passed. Rust reported 1220 passed and 21 ignored.
  Desktop reported 379 passed and one expected failure.
  `cargo build --locked -p orca-native` built the debug app.
- Not tested live. With a signed-in system and a fronting picture,
  enable remote debugging in Chrome and run
  `cargo test --locked -p orca-native live_liminal_chrome_switch_and_disconnect -- --ignored --nocapture`.
  Approve in Chrome. This checks public to signed-in and disconnect.
  Also switch back to public, expire the signed-in session and reconnect.
  Verify the original name and picture and a fresh choice to share after
  each change. No version change, tag or release.

### Public reader and sign-in retest (2026-12-19)

Local changes against `dce4fa3`, Windows build 26200, Cargo 1.99.1,
Node 26.15.1. The first audit stays open at 3.1.2.

- Failed before the fix. `discovery_distinguishes_unavailable_pages_from_a_missing_script`
  got a missing-script error when both pages returned HTTP 503. The reader
  now reports the request error if neither page supplies a script.
- Passed simulation. `cargo test --locked -p orca-app -p orca-players liminal`
  passed 38 tests and skipped the live check. The regression covers either
  page failing, both failing and two pages without a script.
  `node scripts/probes/liminal-window.mjs` passed.
  `cargo test --locked -p orca-app -p orca-players --lib` passed 227 tests
  and ignored four. Clippy passed for both crates with all targets and
  warnings denied.
- Failed live. `liminal-live geministarlights` now reports `Network` instead
  of a missing script. The public profile could not be verified.
- Failed. `live_liminal_window_sign_in` returned `Waiting` instead of `On`.
  `curl.exe` could not resolve liminaldid.com. This run cannot establish
  whether the window had a valid session.
- Not tested live. With a fronting member in Orca's own window, switch
  between public and signed-in systems, expire the session, reconnect and
  disconnect. Check that sharing stops and the original name and picture
  return after each change.
- `python scripts/precommit.py` passed scans and formatting. Workspace
  Clippy and the native test build stopped at skia-bindings. The download
  failed with curl error 6 and the source build could not find LLVM.

### Initial sign-in check (2026-12-18)

2026-12-18, release-3.1.2, commit `ec712af`. Windows 11 build 26200,
Microsoft Edge 159.0.4402.55. Target 3.1.7 stays open.

- Passed live. `cargo run -p orca-app --example liminal-live -- <profile>`
  read both public test profiles from decision 0027.
- Failed. `cargo test -p orca-app live_liminal_window_sign_in -- --ignored`
  expected a signed-in system and got `Waiting`. Edge skipped the reader
  before the fix. With Page enabled, the reader ran and the member request
  returned an empty list. The probe closed the window it opened.
- Passed simulation. `node scripts/probes/liminal-window.mjs` checked page
  replay. `cargo test -p orca-app -p orca-native -p orca-players liminal`
  covered switching sources, losing the session and refusing a late picture
  after the same members returned. `cargo test -p orca-native more_cofront`
  checked the saved picture, the bytes used for sharing and the Settings
  view on disconnect. The signed-in picture now stays in memory. The
  Friends preferences test `a_display_name_is_not_a_saved_friend_preference`
  checks that the display name stays out of new saves.
- `scripts/precommit.py` passed. Rust reported 1213 passed and 17 ignored.
  Desktop reported 379 passed and one expected failure.
- Not tested. With a real signed-in system that has a fronting member,
  switch from public to signed-in and back. Expire the session, then
  reconnect and disconnect. Verify that sharing stops and the listener's
  name and picture return each time. No version change, tag or release.

### Recovery check (2026-12-18)

Commit `93f8745` on release-3.1.2, Windows 11 build 26200, Edge 159.
`cargo run -p orca-app --example liminal-live -- --open-window` opened
the test window. `live_liminal_window_sign_in` still returned `Waiting`.
The dashboard visible in regular Chrome does not verify Orca's reader.

- Passed live for the public profile and disconnect.
  `cargo test -p orca-native live_liminal_public_recovery -- --ignored --nocapture`
  ran the native Settings handlers and the worker with a public test profile
  and a signed-out window. The listener's saved name and picture bytes came
  back. Disconnect cleared the public cache and both readers stopped.
- Passed simulation for the private part of that test. It inserted a
  synthetic signed-in front. Sharing required a new opt-in on the switch
  and stayed off when the public profile returned. The test checked the
  bytes used for sharing locally, with no Pod or Friends service.
- Passed simulation. `a_window_with_only_deleted_members_is_no_longer_signed_in`
  previously found `On` after all members were filtered out. The worker now
  drops the snapshot and picture and enters `Waiting`.
- `scripts/precommit.py` passed. Rust reported 1214 passed and 18 ignored.
  Desktop reported 379 passed and one expected failure. The signed-in live
  check remains open at 3.1.2. No tag or release.

### Session changes and late replies (2026-12-18)

Commit `e53f9d3` on release-3.1.2. Windows 11 Pro build 26200, Cargo 1.99.1,
Node 25.5.0. No players, Pod peers or Friends service were used.

- Failed before the fix. With the new assertions on `01c59cd`,
  `cargo test -p orca-native signed_in_` returned the previous system's
  name before the next frame. A Settings read that started during picture
  composition also replaced the new picture when it finished late.
- Passed simulation. `cargo test -p orca-app -p orca-native -p orca-players liminal`
  and `cargo test -p orca-native more_cofront` covered both cases. The
  worker now drops the shared name with the private picture on session
  loss or a change of system. Pod and Friends requests carry the listener's
  own name until the app looks up the current choice. An expired reading
  cannot restore sharing even when the same members return. Applying or
  restoring a picture retires outstanding Settings reads.
  `node scripts/probes/liminal-window.mjs` passed the page replay.
- Passed live for public recovery.
  `cargo test -p orca-native live_liminal_closed_window_recovery -- --ignored --nocapture`
  used a public test profile from decision 0027 with Orca's Liminal
  window closed. The saved name and picture returned, public sharing
  stayed off until selected again, and disconnect removed the cache.
  The intervening private front was simulated.
- `scripts/precommit.py` passed. Rust reported 1214 passed and 19 ignored.
  Desktop reported 379 passed and one expected failure.
- Not tested live. A real signed-in system with a fronting member is
  still needed for the public and private switches, expiry, reconnect
  and disconnect. Check the original name and picture and confirm sharing
  stays off after each change. The audit remains open at 3.1.2.

## 3.1.2 in preparation (2026-12-18)

Branch release-3.1.2 starts at 7522bb0 and includes the Liminal changes
below. git merge-base --is-ancestor confirmed v3.0.3, origin/v3.1 and
origin/audit-3.1 are in its history. The owner asked to hold the release.
No tag, release build or publication.

[TODO.md](TODO.md) tracks the audit order and target versions. All checks
start open at 3.1.2. Each completed audit advances the patch by five,
ending at 3.1.152. Version changes do not grant permission to release.

## Liminal follow-up (2026-12-18)

Branch liminal-sync-304 starts from release-3.0.3. Decision 0027 records
how signed-in follow works without a public username, source changes,
pagination, stale reads and independent public polling. Window sharing
needs a fresh opt-in. No release or tag.

scripts/probes/liminal-window.mjs runs the embedded reader with simulated
page requests. scripts/precommit.py at d1f6212 passed 1209 Rust tests
and 379 desktop tests with one expected failure. The liminal-live example
read both public test profiles. The signed-in account switch and active
co-front were tested in simulation only. A signed-in live reading and
a peer seeing a real front change remain unverified.

## Published 3.0.3 (2026-12-18 19:50 UTC)

gh release view confirmed v3.0.3 latest, tag on 37e4b6e. Release run
50373092668 passed build, verification and draft. scripts/precommit.py
passed 1203 Rust tests (16 ignored), 379 desktop tests and one expected
failure. Get-AuthenticodeSignature found a valid timestamped signature
with the same signer as 3.0.2. Get-FileHash and gh attestation verify
checked the program, notices and update list against the sums and tag.
scripts/probes/embedded-scripts.mjs checked all 20 scripts.

The VM check verify303.ps1 installed the signed 3.0.2 and replaced it
with 3.0.3. Both hashes matched, both windows responded and the test
profile survived. scripts/probes/net-surface.ps1 saw no listening TCP
ports during a 12 second sample on Home. The VM test install was removed
and the original profile restored. The crates/update example verified
the draft and then fetched 3.0.3 from the public feed as 3.0.2.
Get-FileHash matched the public download to the draft. No site deploy
or merge to main. Radeon and live Spotify removal remain unverified.

Branch release-3.0.3 includes the dial work and opt-in Spotify queue
capture (decision 0030). The release workflow takes only Spotify controls
from the private spotify-queue commit. No real playback or removal tests.

scripts/probes/dial-idle.ps1 -WarmStep 15 in orca-test with local maps
and debug builds. With db9a92a and then with background map decoding,
the opening press to MouseInput in ORCA_DEV_FRAME_LOG took 247.73
and 141.83 ms respectively. Peak opening draw was 20.07 and 23.37 ms,
night draw 13.75 and 18.70 ms. Both selected midnight. One run each.
Preparation still occupies the window thread during GPU uploads.

## First night turn (2026-12-18)

On fea5406 the live ORCA_DEV_FRAME_LOG trace after idle still showed a
59.01 ms first turn frame (56.31 ms painting). The priority pass now
draws night right after the panel, before other screen transitions.
The last warm-up draw refreshes the sky textures within the same cache
budget. Midnight rounding also wraps to the start of the day.

apps/native/src/dial_gpu_tests.rs first_night_turn (ignored), simulated
player, local maps, RTX 5070 Laptop GPU. One fresh process per
ORCA_DEV_NIGHT_TEST mode, 60 Hz input. Peak milliseconds including
GPU readback for opening, first midnight, and a later drag and reversal:

| Mode | Open | First midnight | Reverse |
| --- | ---: | ---: | ---: |
| cold (preparation disabled) | 119.03 | 224.55 | 13.88 |
| early (priority pass complete) | 3.91 | 10.22 | 13.08 |
| full (both passes complete) | 4.39 | 9.61 | 12.43 |
| purge (eviction after opening) | 6.63 | 11.36 | 12.61 |

These off-screen runs exclude Present and input during preparation.
The idle check below uses real windows with the simulated player.

scripts/probes/dial-idle.ps1, orca-test VM, RTX 5070 Laptop GPU,
debug builds, local sky maps. Open after 10 seconds of startup plus
65 seconds idle, then press midnight. Both builds saved midnight on
both runs. Swap the executable names for the second run. Peaks in ms
from ORCA_DEV_FRAME_LOG, measured with Get-DialTimes in the probe.

| Order | Build | Opening draw | Night draw | Night Present return gap |
| --- | --- | ---: | ---: | ---: |
| First | fea5406 | 4.50 | 110.18 | 119.87 |
| Second | db9a92a | 4.77 | 7.88 | 17.16 |
| First | db9a92a | 4.48 | 8.11 | 18.05 |
| Second | fea5406 | 4.42 | 92.53 | 102.11 |

The earlier build spent 108.30 and 90.56 ms in paint on the slow frames.
The VM reported zero sync timestamps. Present return gaps do not measure
display time. This leaves input during startup and Radeon unverified.
The longest individual warm step on db9a92a in these frame logs took
676.72 ms, so early input could still wait for preparation.

Branch dial-night-warm follows dial-smooth-302. The GPU now draws the
dark dial, star mesh and Milky Way off screen during warm-up. Loading
the maps and compiling the Skia effects left work for the first turn.

crates/interface/examples/dial_frames.rs --stars, then --stars --prepare
in a fresh process on the RTX 5070 Laptop GPU with the local sky maps.
The slowest sampled frame of the first simulated turn fell from 240.157
to 5.933 ms. Sky preparation including readbacks took 200.638 and
498.317 ms respectively. Both runs prepared the opening. The probe
steps through sky elevations with the dial at midnight. It measures
off-screen drawing with readback, not presentation or a live drag.

## Dial follow-up after 3.0.2 (2026-12-18)

Branch dial-smooth-302 starts from the release tag. The spring uses
elapsed time from the press. Opening stages are prepared first and
preparation pauses for live motion. The dial and sky ease together on
a reversal. Sunrise and sunset marks stay clear of the controls.

crates/interface/examples/dial_frames.rs on the RTX 5070 Laptop GPU.
Run target/debug/examples/dial_frames.exe --hz=N in separate processes
with and without --prepare, then again with --dark. Slowest frame of
the first opening in ms, including readback, on this branch.

| Simulated Hz | Light cold | Light prepared | Dark cold | Dark prepared |
| --- | --- | --- | --- | --- |
| 60 | 120.966 | 3.338 | 109.482 | 4.734 |
| 120 | 128.120 | 3.564 | 104.164 | 8.185 |
| 165 | 128.306 | 3.689 | 102.543 | 7.312 |

The same probe measured 409 to 559 ms total preparation rounded to ms,
including a readback per picture. The app splits this over idle turns
without readback. The probe uses a simulated day, no star map and no
visible window. A press before preparation finishes, actual display
pacing and Radeon still need live checks. No new tag.

## Published 3.0.2 (2026-12-18 12:39 UTC)

gh release view reports v3.0.2 as latest. The tag points at 34ba509 on
release-3.0.2. scripts/precommit.py passed (1196 Rust tests passed,
15 ignored, 379 desktop tests passed and one expected failure).
Release run 50294739117 passed build, second-machine verification and
draft. Get-AuthenticodeSignature confirmed a valid timestamped signature.
The executable versions, Get-FileHash against SHA256SUMS, gh attestation
verify for all three files and the crates/update example verify passed.
After publication the same example's fetch from 3.0.1 downloaded 3.0.2
into scratch and Get-FileHash matched the draft. No site deployment or
merge to main. The Radeon follow-up below remains open for live testing.

## 3.0.2 motion audit (2026-12-18)

Branch release-3.0.2 includes the Radeon probe and Liminal list. An opaque
artwork layer still requested four samples after fallback. It now uses the
window's selection, including during warm-up. The orca-interface still
example rendered playing with --samples 1 and --samples 4 on the RTX 5070
Laptop GPU. Both produced visible content. The affected Radeon and its
driver CPU use remain unverified. Hyper-V denied access in this session.

scripts/motion/screen-progress.py projects the Settings rail's RGB change
on the final change. With saved pace-drive.ps1 screen archives, the first
sample past halfway was 178 to 215 ms in 2.5.6 and 130 to 145 ms in the
native 2.6.1 daytime test build. Those times include input and capture
latency. They do not isolate the easing curve. With the still executable,
the first samples at 2, 50, 90 and 99 percent were 65, 100, 175 and 225 ms
from the animation start at all four scales in both themes. This measures
off-screen output, not display latency. Keep the screen durations from
enter.ts. The transition tests check the curve at simulated refresh rates.

The old Settings page rebuilt the sidebar and reset the glide target on
each frame. Only its page content now leaves. The test
departing_pages_leave_the_glide_alone_and_pod_actions_leave_inert checks
tab travel and the Pod title bar fade. quiet_slider_and_play_follow_the_control_clock
checks focus, presses and reduced motion. One iroh_loopback run reported
Direct instead of Local. The isolated test and full rerun passed unchanged.

## Radeon follow-up (2026-12-18)

Branch fix-radeon-msaa, bf4b76e, after the 3.0.1 release. The affected
machine still showed black after the Present change. The owner's forwarded
report (Skia readback probe and local build with ORCA_SAMPLES=1) found
visible content with one sample. The report also found a busy thread in
amdxc64.dll with either sample count. That remains open.

The window now checks a known drawing on the actual off-screen target at
startup. Failed readback or wrong colours select one sample for this run,
including resizes. ORCA_SAMPLES=1 forces that path on this branch only.
scripts/precommit.py passed (1190 Rust tests passed, 15 ignored).
scripts/vm/vm-perf.ps1 in the NVIDIA VM found content with automatic selection
(four samples) and with the override (one sample). The black readback and
resize case passed simulation in window::sample_tests. Check automatic
selection and idle CPU on the affected Radeon before calling it verified.
No new release. The Liminal list change is on its own branch.

## Published 3.0.1 (2026-12-18 03:00 UTC)

Tag v3.0.1 points at a39da47 on release-3.0.1. The owner requested release
without a trial. Release run 50212001129 passed build, second-machine checks
and draft. Get-AuthenticodeSignature, the file and product versions, SHA256SUMS,
gh attestation verify and the crates/update example (verify) passed. After
publication the same example (fetch 3.0.0) offered 3.0.1, verified the download
and placed a file matching the draft SHA256 in scratch. Radeon verification
is pending. No site deployment or merge to main.

Separate from the tag, fix-liminal-front-list at 1faa5d4 shows all names
reported in Profile. The Pod still uses the first name and combined picture.
Passed simulation in profile_includes_an_active_co_conscious_member_from_the_window.
A closed Liminal window only leaves the public profile available. An active
member missing from that response cannot be identified from the public list.

## Native fixes after 3.0.0 (2026-12-18)

Branch fix-icon-flicker started at v3.0.0. The following fixes shipped in 3.0.1.
653c747 requests Present access from Skia before submitting a swap chain
buffer, checks the result before showing the window, logs graphics failures
and limits repeated immediate refresh waits. The Windows 11 Radeon black
window and busy core still need a check on affected hardware. No software
renderer was added. The VM uses NVIDIA.

The same change remembers the local service when a Pod opens, keeps visible
covers through cache turnover, ends the replay of row fades after an idle
pause, fades service answers and samples the guest menu backdrop during its
transition. Switching players in a live Pod is unchanged. Search and Add
passed simulation in scripts/vm/vm-pace-native.ps1 (row-drag). On this debug
build scripts/vm/vm-perf.ps1 saw content and reported 0 percent of one core
over 15.04 seconds idle in one run. This is not a release comparison.

7f62af9 makes compact artwork and text drag the window and passes packed
screen coordinates for Windows moves and resizes. scripts/vm/vm-pace-native.ps1
(drag) moved both the full window and the compact lab player. Local variants
of scripts/probes/pace-drive.ps1 also dragged the full window from 32 pixels
down after minimize, restore and maximize, and after left snap, minimize and
restore. scripts/precommit.py passed with 1187 Rust tests passed, 15 ignored
and none failed on the window change.

## Published 3.0.0 (2026-12-18 02:06 UTC)

The owner approved publication after reviewing the trial comparison. Tag v3.0.0
points at 208a2cb on release-3.0.0. Trial 50202450956 and tagged run 50204495681
passed. The signed file, update list and notices passed gh attestation verify.
The update example in crates/update (fetch 2.6.0) offered 3.0.0 after publication,
verified the download and placed a byte-for-byte match of the release in scratch.
No site deployment. The release branch still needs integration into main.

scripts/vm/vm-perf.ps1 (three runs, 15 seconds idle) measured median first content
of 664.8 ms and private memory of 184.5 MB for the signed trial, against 680.2 ms
and 139.8 MB for 2.6.0 and 1459.2 ms and 278.2 MB for 2.5.6. The last captured
1100x740 window in the trial and 2.6.0 matched in a NumPy RGB comparison.
The network recheck with scripts/probes/net-surface.ps1 in the VM saw LRCLIB over
HTTPS only with lyrics on in a simulated Pod. An unidentified port 80 connection
in the first run did not recur.

## Pre-release handoff (2026-12-18)

The next version after 2.6.0 is 3.0.0. Use release-3.0.0. The owner combined the
window, SoundCloud, Liminal including co-fronting, Sponsor, Balance and lyrics work
into one release. There is no separate 2.6.1 or 3.1.0 planned for this work.
The earlier branch names below describe development history only.

The release workflow takes the SoundCloud scripts
from private d77fd84 when the private default branch lacks them. Keep the newer
Apple Music catalog from the private default branch. The public tree holds placeholders.
scripts/probes/embedded-scripts.mjs passed on a local fixture with all 20 obfuscated
scripts. That was a fixture, not a signed executable. The test did not call the players.
The Liminal picture workers check the request before writing and before applying a
reply. The public co-front check passed live for composition. The worker test
real_liminal_front_is_followed_by_the_worker_and_recomposed_once ran for one minute
on 2026-12-18 UTC, composed once and kept one WebP. A change of front passed simulation
only. No peer check in a real Pod. See decision 0027. No release or deployment.
The web lockfile includes the semver fix.

## Earlier handoff (2026-12-18)

All Claude agents were stopped on the owner's word ("Stop all agents. I will have Codex do
these things."). The newest state of each line of work is its branch tip.

### 2.6.0: published 2026-12-18 00:33 UTC

Tag v2.6.0 on main 70282c9 (PR #50 then PR #54). Release run 50191537966 green; draft
checked (sums, Authenticode same signer as 2.5.6, version 2.6.0, attestation from the tag,
scripts/probes/embedded-scripts.mjs 17 of 17). latest.json reads 2.6.0.

Not done: getorca.online still links v2.5.6. web/app/release.ts reads the latest release at
build time, so a rebuild and deploy is all it needs (cd web; npm ci; npm run build; npx
wrangler@4 deploy, vault entry cloudflare-orca). Deploying is an internet-facing step: it
needs the owner's yes.

Gotcha: never give the window a shadow with winit's with_undecorated_shadow (it moves the
client area a pixel and blurs the whole window); crates/ui/src/window.rs `shadow` uses
DwmExtendFrameIntoClientArea instead.

### Native window changes included in 3.0.0

Commit a7300ec batches GPU stars with the square fallback, prepares the maps and effects
during warmup, requests display frames while the dial moves, blends across the horizon
and crosses nested Settings pages. The blur durations are unchanged. The nested Settings
test in apps/native/src/shell_tests.rs checks the blur and the inert departing page both ways.

On the RTX 5070 Laptop, crates/interface/examples/still.rs dial --night 0 --bench 25
measured a median 7.629 ms at v2.6.0 and 3.317 ms with batching. These are off-screen
draws with readback. The VM comparison used a local frames.ps1 adaptation of
scripts/vm/vm-pace-native.ps1 with CopyFromScreen during Home to Settings. Incoming
text softened then sharpened on both builds. This is not a full performance sign-off.

The live-check changes from the three feature branches are integrated. The private
default branch has the newer Apple Music catalog. Keep it when adding SoundCloud.
The release notes are in docs/releases/v3.0.0.md.

### Rules that bind any tool

Commits as watchthelight <admin@watchthelight.org>, lowercase `area: what changed`, no
trailers of any kind. ASCII, wtl headers, slop_lint, check_headers, pre-commit gate. `env -u
CC cargo`. Never publish without the owner's yes; never move a tag. Small fixes do not wait
on the PR's Rust tests (owner, 2026-12-17). No test makes a player play. No windows on the
owner's desktop except when he asks; the VM `orca-test` is for that. Delete each build
output once checked.

## State on 2026-12-14

The sections below this one were written for the first releases and are kept as the record of
that time. What holds today:

- `v2.3.0` was published 2026-12-15 20:06 UTC on the owner's word
  ("Publish signed 2.3.0 directly when done", "no trial build"): the tag at `bb19f9f`, run
  49631780814 (build, verify, draft passed); sums, Authenticode valid with a timestamp and the
  same signer as 2.2.0, version 2.3.0, attestation, `update verify` for 26503440 bytes, all 10
  scripts callable (`scripts/probes/embedded-scripts.mjs`), started once in the test machine
  (window drawn); after publishing `latest.json` read 2.3.0 and `update -- fetch 2.2.0` was
  offered 2.3.0 after 296 ms and got the released `Orca.exe`, SHA-256
  `1d5feb22c39a89c06f779751262af76d7bd566e8fe4e1d681dccb1c59a33f39f`. It holds the real night
  sky (stars and Milky Way, the finer maps fetched on the first start), the recap for whoever
  ends or leaves a Pod, the player window put back after a link load, the lookup that waits
  for a player that is still starting, the chat count, the design review of 2.2.0
  (docs/design/audit-2.2.0.md) and sixteen corrections to movement in the window
  (CHANGELOG.md). The program is 5.6 MB larger than 2.2.0, for the sky maps inside it. Not
  tried before publishing: a real player with the released program, and the network records
  were not taken again by this session (the night sky's first start is on record,
  docs/evidence/network). Not in it: TIDAL's Normalize volume and the loud start.
  Next version: 2.5.0, on the owner's word of the same day: Qobuz as a fourth player, the
  YouTube Music to Spotify lookup of one named track, and who a search result is available
  for before it is added.
- `v2.5.0` was published 2026-12-16 04:07 UTC on the owner's word
  ("please fully public 2.5.0"; and of the trial build: "I dont care for a trial build it wastes
  time"). The tag is at `3f05ecf`, run 49713404940 (build, verify, draft passed). Checked on the
  draft: sums, Authenticode valid with a timestamp (same subject and issuer as 2.3.0, a newer
  three-day certificate), version 2.5.0, attestations of `Orca.exe` and `latest.json`,
  `update verify` for 27003152 bytes, all 17 scripts callable
  (`scripts/probes/embedded-scripts.mjs`), and started once in the Windows 11 test machine
  (the process ran and answered, with its WebView2 processes; its window was not captured).
  After publishing the address Orca reads named 2.3.0 for about twenty seconds more, then
  2.5.0, and `update -- fetch 2.3.0` was offered 2.5.0 after 380 ms and got the released
  `Orca.exe`, SHA-256 `ca3cd9de7409d318d8ab80d18b6c4dbbf1bd3665cab8d57508ebbb4403bf32f1`.
  A trial build of the branch had also passed (run 49667859893). Not done before
  publishing: the network records, and a Pod on Spotify, TIDAL or YouTube Music with the
  changed player code (the list further down); Spotify, by itself, answered a catalog search
  through the new code.
- Work on `2.6.0` began on 2026-12-16, on the owner's word of that day: "Please release 2.6 as
  a full Rust UI, but carefully research how to do it perfectly and most performantly without
  making visual changes", and "Show me A/B visual and perf reports before asking me if you can
  publish." Decided so far (docs/decisions/0025-native-interface-on-skia.md): the interface is
  written in Rust and drawn with Skia through DirectWrite, the only option that draws Orca's
  text as WebView2 does (`scripts/probes/text-match`: 0 of 17103 text pixels more than 3
  levels apart at 100 percent, 146 of 32361 at 150; a Rust rasterizer 14051 of 17103).
  Built of the new interface so far: `crates/interface` with the sky's colour arithmetic
  (`sky.rs`, held to the TypeScript sky at 1969 points by `tests/sky.rs`), the sun's place
  (`sun.rs`, 64 points), the sun dial's arithmetic (`dial.rs`, 105 lines of points), the
  motion numbers, curves and springs (`motion.rs`), and the first screen, Home, with the title
  bar (`chrome.rs`, `screens/home.rs`). `crates/ui` draws it: text through Skia and
  DirectWrite, Chromium's superellipse corners, the icons, a box tree laid out by Taffy, and
  the graphics card through Direct3D 12 with four samples a pixel as WebView2 draws. Drawn off
  screen (`cargo run -p orca-interface --example still -- home <out.png>`) and laid over 2.5.6
  at 100 percent: 129 of 814000 pixels more than 3 levels apart, all in the title bar's mark
  and sun (docs/decisions/0025, "Measured: the first screen"). No window yet, no other
  screen, not compared at 150 percent; start time, memory and frames of the interface itself
  are not measured. The fonts the Rust interface reads are in `assets/fonts/` with their
  licenses. The plan is docs/plans/native-interface-2.6.md, the A/B tools are in `scripts/ab`.
  The WebView interface keeps shipping until every screen has been laid over
  2.5.6. 2.6.0 is not published without the owner's word.
- `v2.5.6` is the latest published release: published 2026-12-16 13:53 UTC on the owner's word
  ("merge both PRs, release as 2.5.5, and bring the website online at getorca.online"; 2.5.5
  was already published, so the next number). The tag is at `d5a3e36`, run 49810556156
  (build, verify, draft passed). No trial build. Checked on the draft: sums, Authenticode
  valid with a timestamp (same subject and issuer as 2.5.5), version 2.5.6, attestations of
  `Orca.exe` and `latest.json`, `update verify` for 27320080 bytes, all 17 scripts callable
  (`scripts/probes/embedded-scripts.mjs`), and in the Windows 11 test machine the signed
  program under the name `Orca-Install.exe` installed itself, ran and answered as 2.5.6 from
  the account's programs folder, and uninstalled with nothing left
  (`scripts/vm/vm-install-walk.ps1 -Stage check`). After publishing the address Orca reads
  named 2.5.6 within half a minute, and `update -- fetch 2.5.5` was offered 2.5.6 after
  350 ms and got the released `Orca.exe`, SHA-256
  `27b82493774e8b242a9f275190f0e3a69533871ec091fd19cf8131cd6e81e21c`. Not done before
  publishing: the network records, and a Pod with real players on the released program.
- The website is live at https://getorca.online and https://www.getorca.online since
  2026-12-16, on the owner's word of that day: the Cloudflare Worker `orca-web`, the exported
  pages of `web/` and no code (`web/wrangler.jsonc`). Built and deployed again after 2.5.6
  was published, so its download button names v2.5.6. Read from the live pages with curl:
  both names answer 200 with the owner's headline and the link to the released `Orca.exe`.
  Open: the plain http address answers by itself and does not send the visitor on to https,
  and `www` shows the page and does not send the visitor on to the bare name.
- What `2.5.6` holds, three things by samboland, pull requests 40 and 41:
  - Orca installs itself for one account (`crates/install`), with a "Desktop shortcut" switch
    in Settings: its own tests pass, and it was run in the Windows 11 test machine with a
    release build of the branch (`scripts/vm/vm-install-walk.ps1`): installed, a second run
    refused, the switch made the link, uninstalled, nothing left behind. Seen once there: the
    desktop link's icon showed only after the desktop was refreshed. Not tested: Windows 10,
    an install next to an older machine-wide one, an update of an installed copy.
    `Orca-Install.exe` is not a file of the release (docs/RELEASING.md).
  - The loading window opens complete: seen in the same run, in the first frame it showed.
  - The website in `web/`, for getorca.online, with the owner's headline.
- `v2.5.5` was published 2026-12-16 06:06 UTC on the owner's word
  ("then publish the signed 2.5.5 release directly (no trial build)"). The tag is at `85f1c19`,
  run 49730115101 (build, verify, draft passed). Checked on the draft: sums, Authenticode
  valid with a timestamp (same subject and issuer as 2.5.0), version 2.5.5, attestations of
  `Orca.exe` and `latest.json`, `update verify` for 27284752 bytes, all 17 scripts callable
  (`scripts/probes/embedded-scripts.mjs`), and started once in the Windows 11 test machine
  (the process ran and answered for 30 seconds, with its WebView2 processes; its window was
  not captured). After publishing the address Orca reads named 2.5.5 at the first reading,
  and `update -- fetch 2.5.0` was offered 2.5.5 after 451 ms and got the released
  `Orca.exe`, SHA-256 `065c7baf9d26038ad5468aab189fb158843f9ac4b094fa29f48b7d340fb60099`.
  No trial build. Not done before publishing: the network records (a guest's Orca now
  listens after it accepts a hand-over, which the records do not show yet), and any Pod
  with real players on the released program.
- What `2.5.5` holds, two things on the owner's word of 2026-12-15 and 2026-12-16:
  - Who has a track, much faster (docs/decisions/0022, "Faster, in 2.5.5"): Passed live for
    the catalogs of Apple Music, Spotify and TIDAL in a Pod of three, nothing played: every
    mark on ten rows after 0.7 to 1.0 s, where the code of 2.5.0 took 5.0 and 9.0 s
    (`scripts/e2e/who-has-timing.mjs`, docs/evidence/e2e/who-has-timing.md). Not tested: a
    track a service lacks, Qobuz and YouTube Music, the marks in the page with live players.
  - The host hands the Pod to a guest who says yes (protocol minor 8,
    docs/decisions/0024-handing-the-pod-to-a-guest.md): Passed simulation, in the engine's
    test and between three copies of the program with simulated players over the real
    transport on one computer (`scripts/e2e/host-transfer.mjs`,
    docs/evidence/e2e/host-transfer.md): about 3.6 s from the yes to everyone with the new
    host, no player stopped, every player locked afterwards. The menu item, the request,
    Decline and Accept were also pressed in the pages of two such copies. Not tested: real
    players, two computers, a Pod of eight, a guest that is away when the Pod moves,
    Windows 10.
- What `2.5.0` holds, seven things on the owner's word of 2026-12-15, with what was measured
  for each:
  - Qobuz as a fourth player: Passed live, host of a Pod with a guest on Spotify
    (docs/evidence/e2e/qobuz.md) and guest of a host on Apple Music.
  - Apple Music's web player as a fifth player, with a kept profile: Passed live, signed in,
    on its own, as the host of a Pod with a guest on Qobuz, and signed in after its window was
    closed and opened again three times (docs/evidence/e2e/apple-music.md). Not tested: as a
    guest, with Spotify, TIDAL or YouTube Music, an update of Orca over the profile, Windows 10.
  - "Twinklestar" from YouTube Music to Spotify: Passed live; the fault was the one 2.3.0
    fixed (docs/evidence/e2e/lookup-while-starting.md).
  - Who has a track before it is queued (protocol minor 7, docs/decisions/0022): Passed
    simulation, and Passed live between Apple Music and Qobuz for tracks both sides have, through
    the command and in the pages of both copies. Not tested: a track one side lacks on a live
    service.
  - Friends lists and a friend's page without pop-in, and nothing that loads late moving the
    layout: Passed simulation, 33 lab states and a walk through a test copy with the simulated
    player (docs/evidence/layout-shift.md, `scripts/motion/layout-shift.mjs`).
  - Playlist covers that showed the browser's broken picture (the owner's report of the same
    day): the cover cache let a cover go while it was on its way to its row. With the first
    100 playlists of his library (98 different covers, read from the Spotify app without
    playing anything) `scripts/probes/cover-list.mjs` showed rows 1 and 2 broken before the
    fix and none of 100, and none of 118 for the whole list, after it. Passed simulation: the
    development build's loader with the real addresses, not the list in his own window.
  - A player Orca starts opens behind it: Passed live for Qobuz, TIDAL, YouTube Music and
    Apple Music; Partially supported for Spotify, whose cold start has not been run again
    (docs/evidence/e2e/open-behind.md).
  Not run again since they changed: YouTube Music in a Pod (the watcher's 60 ms, the page
  treated as on show, `WebPlayer` in place of its own player type), and Spotify and TIDAL
  since the shared code around them changed, because the owner's own Orca was using the
  players. The Rust tests, the page tests and the type check pass. Orca-attach's `master`
  holds the seventeen scripts since the release. Still to do: take the network records again (two new hosts' covers and
  music.apple.com are the players' own traffic, not Orca's).
  The friends Worker was deployed on 2026-12-15 (version 62cf8f5b) from this branch, so a Pod
  on Qobuz or Apple Music is listed under its name; its own test passed before, and the
  deployed service was only asked for its front page and for the friends list without a key (200 and 401).
- `v2.2.0` was published on 2026-12-15 14:48 UTC on the owner's word: the tag at `8bae603`,
  run 49564156440 (build, verify, draft passed); sums, Authenticode valid with the same signer
  as 2.1.2, version 2.2.0, attestation, `update verify` for 20889360 bytes, all 10 scripts
  callable, started once in the test machine; after publishing `update -- fetch 2.1.2` got the
  released `Orca.exe`, SHA-256
  `ceb2c8f8f738b669ff5935ea82ba2e804ce25bf2482296805007bd4d5cf91089`. It holds YouTube Music as
  a third player, the advertisements shown to the Pod (protocol minor 6) and the lookup that
  is tried again. The network records were not taken again for it.
- `v2.0.1` was published on 2026-12-15 on the owner's word, with no trial run: the tag at
  `af21527`, run 49434846708 (build, verify, draft passed); sums, Authenticode valid with the
  same signer, version 2.0.1, attestation, `update verify` for 20277520 bytes, 7 scripts
  callable; after publishing `update -- fetch 2.0.0` was offered 2.0.1 and got the released
  `Orca.exe`, SHA-256 `76d1ad9b91fb4b974bc56b582e356a87ce8635bb7ae97ad002acdc4357ed3c6e`. It
  holds the picture buttons as one stack, "Invite someone", and a tray that reads every guest.
  The latest published release is `v2.1.2`, published 2026-12-15 03:30 UTC on the owner's word,
  no trial run: tag at `1a005fc` (moved there from an early commit on his word), run
  49453511378 (build, verify, draft passed); sums, Authenticode valid with the same signer,
  version 2.1.2, attestation, `update verify` for 20653328 bytes, 7 scripts callable; after
  publishing `update -- fetch 2.1.0` was offered 2.1.2 and got the released `Orca.exe`, SHA-256
  `93b40b64832f3bf4b9e282c4aff27c73a1876bac90387a383a0ef66f31d09986`. It holds Pod chat as a
  panel beside the stage (protocol minor 5), the friend settings page, the dial's crescent, the
  chat line in the privacy policy and the follower's retry of a failed load. `v2.1.1` was built
  but never published; its draft stays a draft. Next version: TIDAL's Normalize volume and
  Orca's start handling.
- YouTube Music is on `main` since 2026-12-15 (PR #30, merge `f501d88`; the closed scripts in
  Orca-attach PR #1), unreleased, for 2.2.0 (CHANGELOG "2.2.0 - unreleased"). Orca opens it in
  an Edge app window of its own and drives it through its page
  (docs/decisions/0020-youtube-music-through-its-page.md); protocol minor 6 tells the Pod whose
  player plays an advertisement, and the host waits for it. Measured in the test machine:
  docs/evidence/e2e/youtube-music.md. The friends service that lists a YouTube Music Pod under
  its name was deployed the same day (version `45da66ea`). Not tested: YouTube Music against
  Spotify or TIDAL on real players, a Premium window, Chrome, Windows 10. A release now carries
  ten closed scripts, and the probe and the release copy loop expect ten.
  Before it, `v2.1.0`, published 2026-12-15 02:36 UTC on the owner's word,
  no trial run: the tag at `5cef8dc`, run 49445630203 (build, verify, draft passed); sums,
  Authenticode valid with the same signer, version 2.1.0, attestation, `update verify` for
  20655888 bytes, 7 scripts callable; after publishing `update -- fetch 2.0.2` was offered 2.1.0
  and got the released `Orca.exe`, SHA-256
  `fb3f15d069402c6100c6869ae3acdc74378477aac7b27b46b36f0d5ba468eda6`. It holds the Friends tab in
  Settings with shared stats (Worker and D1 migration 0004 deployed the same day), reactions,
  notes, the recap, streaks and the live phone theme (CHANGELOG.md). Main after it holds 2.1.1
  work: friend settings page, the dial's crescent, the commit hook for branches.
  Before it, `v2.0.2`, published 2026-12-15 01:31 UTC on the owner's
  word, no trial run: the tag at `40ace98`, run 49437137754 (build, verify, draft passed); sums,
  Authenticode valid with the same signer, version 2.0.2, attestation, `update verify` for
  20273936 bytes, 7 scripts callable; after publishing `update -- fetch 2.0.1` was offered 2.0.2
  and got the released `Orca.exe`, SHA-256
  `988a385bc5a45dadbbd07c0e8ffaa8a8ea9ff3f6362be15e2b0dacfecde164cd`. It holds the friends name
  fix: the name, color and picture go to the friends service at start and on every change.
- Before it, `v2.0.0`, published on 2026-12-15 (UTC) on the owner's word
  ("this is our final release of version 2 ... Do not make a trail build, release everything
  fully"), with no trial run: the tag at `b251382`, built by run 49431324374 (build, verify and
  draft all passed). Before publishing: the sums held, Authenticode valid with a timestamp and
  the same signer as 1.9.0, version 2.0.0, `gh attestation verify` ended with 0, `update verify`
  held for the 20271376 bytes, all 7 scripts callable. The program was not started by hand;
  `verify` started it on its own machine. After publishing, `latest.json` read 2.0.0 and
  `update -- fetch 1.9.0` was offered 2.0.0 after 283 ms and got the released `Orca.exe`,
  SHA-256 `d484baa240eeb2fd4ec348a9c3081fa87d0a79489012d9e3ba8bd32133ac298d`. It holds Pods
  of eight (protocol minor 3, so 1.9 and 2.0 do not share Pods), the local mute, Settings as a
  list of seven, the name shown at once in a running Pod, Friends and the picture in the intro,
  the Discord status and the Discord picture (docs/design/discord-presence.md), and the dial
  session's horizon turn and sky switch. The Discord app id is the repository variable
  `ORCA_DISCORD_CLIENT_ID`. Not retaken before it: the network records
  (docs/evidence/network/README.md); 2.0 adds Discord's local pipe and, once the Discord picture
  is chosen, discord.com and cdn.discordapp.com. Not run on the owner's word ("everything works
  except for the things i specified"): the upgrade from 1.9 with friends on and off, a rename in
  a Pod as host and guest, the Discord head count up and down. The Discord picture sign-in ran
  against a stand-in only; the first real one is its proof. docs/design/audit-2.0.md lists the
  gaps still open (tray "In sync", credit after a seat is reused, the lost host after naming).
- Before it, the latest published release was `v1.9.0`, published on 2026-12-14 on the owner's word ("Merge
  and release the next build fully"), the tag at `00679d3`, built by run 49383465853 after a
  trial run (49380564192). Before publishing: sums, Authenticode valid, version 1.9.0,
  attestation, `update verify` for the 20127504 bytes, all 7 scripts callable, started in the
  test machine; after, `update -- fetch 1.8.3` was offered 1.9.0 and got the released
  `Orca.exe`, SHA-256 `0ce70a9a7895d19dfbf04997b18c83ad4217afaac7df6cfcecc8fa5f692117c1`. It holds: the sun dial, a blue day, stars, the cover as a choice, Orca's own
  window buttons, and the fix of the sky fade that did not fade in 1.8.3
  (docs/design/sun-dial.md, docs/design/live-sky.md).
  Known in 1.9.0, Failed, fixed in 2.0.0 (Passed simulation, docs/design/live-sky.md): with "Light the window with the cover" turned off (it is on unless
  turned off), the Pod screen at the horizon hours stands on the magenta side of the sky, and
  its track title, people row and telemetry line cannot be read in the dark ink there. Worked
  out from the colours in lib/sky.ts with the WCAG formula, not read from a capture: the dark
  ink on the six stops of the horizon sky is 8.4, 6.0, 4.2, 3.0, 2.1 and 1.3 to 1, and the pale
  ink 1.1 to 7.0, so no one ink reads on the whole of it. On a real day it lasts while the sun
  is within a few degrees of the horizon; the dial can hold that hour. A fix is a change to
  the horizon's far colours or to where the dark end may lie. Partially supported for the
  start screen at those hours (docs/design/sun-dial.md, "Known").
- Before it, `v1.8.3`, published on 2026-12-14 on the owner's word. It is
  the tag at `f687e7b`, built by run 49368896460, after a trial run (49366118941). It holds the
  live sky with a page for it in the intro (shown alone, once, to whoever saw an earlier
  intro), Web Control for guests, the way into a Pod as one movement (docs/design/motion.md,
  "Screens" and Measurements) and Orca's own type (docs/design/typography.md). Before
  publishing: the sums held, the Authenticode signature was valid, the version read 1.8.3,
  `gh attestation verify` ended with 0, `update verify` said the signature holds for the
  20122384 bytes, all 7 scripts were callable, the notices hold the three font licenses, and
  the program started in the test machine. After publishing, `latest.json` read 1.8.3 and
  `update -- fetch 1.8.2 <folder>` was offered 1.8.3 and got the released `Orca.exe`, SHA-256
  `31157f8d8fc33d199a0451dbc9735d236fe4472bf57ea9a21d17b56acbdb0038`. Every result is Passed
  simulation; not tested: Windows' location service, a real phone, real players, two
  computers. The relay Worker was deployed the same day on the owner's word (version
  20a6a85a-3ee8-432d-af53-c039dbd8ca6c), so phones over the relay get the page of 1.8.3;
  `scripts/probes/relay-local.mjs` against it: page 200, a nonce new for every answer, a lost
  call 504 after 10 s and never handed over, wrong token and host key 401. It counts two
  scripts there where the local Worker serves one: Cloudflare's edge adds its own
  bot-detection script and gives it the page's nonce. That is a setting of the zone, left as
  it is until the owner decides. docs/legal/privacy.md had three facts corrected on the
  owner's word (the sky's version, guests' Web Control, the update setting's name); the copy
  shown inside the program changes with the next release.
  Known in 1.8.3, found by the session working on the sun dial: the 2 s fade of the light behind
  the window never eases, because `--sunrise` is declared on `:root` and the body inherits the
  finished gradient; turning the Sky switch cuts instead of fading. The fix is on branch
  `sundial` and ships with it.
- Before it, `v1.8.2`, published on 2026-12-14 on the owner's word
  ("Release the current 1.8.2 work"), which also took the place of his reading of
  docs/design/wording-1.8.2.md before the tag. It is the tag at `c123b5e`, built by run
  49355186086, after a trial run (49352388242). It holds the corrections after a review of
  1.8.0 that set out to break it: seven defects, all of them there, and more of the same kind
  found beside them (docs/design/audit-1.8.2.md, every result Passed simulation), and an
  editorial pass over every sentence of the app and the phone page
  (docs/design/wording-1.8.2.md lists each one before and after). Before publishing: the sums
  held, the Authenticode signature was valid, the version read 1.8.2, `gh attestation verify`
  ended with 0, `update verify` said the signature holds for the 19832592 bytes,
  `scripts/probes/embedded-scripts.mjs` found all 7 scripts callable in the signed program,
  and the program started in the test machine. After publishing, `latest.json` read 1.8.2,
  and `update -- fetch 1.8.1 <folder>` was offered 1.8.2 and the download was the released
  `Orca.exe`, SHA-256 `e40d538c935dd2bddb86af89c6c8b86eaa37f18a524fee177a090b11c560f478`.
  Not tested: a real Spotify or TIDAL, a real phone, two computers, a screen reader. The
  relay's part of 1.8.2 (the phone page, its policy, a timed-out call taken back) reaches
  phones only when the Worker is deployed, on the owner's word; until then the page over the
  relay is the one of 1.8.0.
- Before it, `v1.8.1` was published on 2026-12-14 on the owner's word. It is
  the tag at `b0299bf`, built by run 49338336098 (its bundling step failed once on a 504 from
  GitHub while fetching an installer part, and the failed job was run again), after a trial run
  (49334482662). It fixes one fault: in every release from 1.5.5 to 1.8.0 the player scripts
  could not be called, so nothing Orca asks of the Spotify and TIDAL apps themselves worked
  (docs/releases/v1.8.1.md). The release build tangled each script into several statements
  where Orca's call needs one function; no development build does that step, so no test saw
  it. Before publishing: the sums held, the Authenticode signature was valid, the version
  read 1.8.1, `gh attestation verify` ended with 0, `update verify` said the signature holds
  for the 19793680 bytes, `scripts/probes/embedded-scripts.mjs` found all 7 scripts callable
  in the signed program (the same probe finds 0 of 7 in the 1.8.0 program), and the program
  started in the test machine. After publishing, `update -- fetch 1.8.0 <folder>` was offered
  1.8.1 and the download was the released `Orca.exe`, SHA-256
  `78f5c740fa892f20ee4333134f067e831a8720d2e5091fceb4b934eb267f992c`. Not tested: a real
  Spotify or TIDAL. A trial run started by mistake before the fix (49331051480) failed on a
  network reset and released nothing.
- Before it, `v1.8.0` was published on 2026-12-14 on the owner's word at the
  verified draft. It is the tag at `371e069`, built by run 49325681973, after a trial run
  (49320661316). Before publishing: the sums held, the Authenticode signature was valid, the
  version in `Orca.exe` read 1.8.0, `gh attestation verify` ended with 0, `update verify` said
  the signature holds for the 19797776 bytes, and the signed program started in the test
  machine. After publishing, `update -- fetch 1.6.2 <folder>` was offered 1.8.0 and the download
  was the released `Orca.exe`, SHA-256
  `f7b00b9f70be51be2088ccf1bba9107e77f5de87f0f44c677a9d3e60baed039d`.
- Version 1.8.0 is an audit of the path from search to playback with two listeners changing
  the queue at once, and of the writing and the visual hierarchy. No features were added. The
  table of findings, with what was measured before and after, is docs/design/audit-1.8.0.md.
  Every result in it is Passed simulation. Nothing in 1.8.0 was run with Spotify, TIDAL, a real
  phone or two computers.
- The report service was deployed the same day on the owner's word, with the phone page of
  1.8.0 for the relay (version id `8543002b-9ed2-440d-8bde-51645507b963`). The page that
  `https://api.orca.watchthelight.org/control/<room>` serves was read back and holds the marked
  parts of `services/reports/src/control.js`. It was not driven against a real host.
- A live sky that follows the sun's real position (meant as 1.7) is on the branch `sky`,
  committed and not merged. Version 1.8.0 was built from `main` without it.
- The phone page of Web Control exists twice with one text: `crates/app/src/webcontrol.html`
  for the home network and `services/reports/src/control.js` for the relay.
  `node scripts/webcontrol-sync.mjs` copies the marked parts from the first to the second, and
  `apps/desktop/src/webcontrol-pages.test.ts` fails when they differ.

Waiting on the owner:

| What | Why it waits |
| --- | --- |
| Covers on the Same Wi-Fi phone page | The page asks for none, because docs/legal/privacy.md says nothing goes over the internet in that mode. Allowing them changes that sentence |
| Cloudflare's bot-detection script on the relay's phone page | A setting of the zone watchthelight.org; the edge gives it the page's nonce, so it runs on the phone |
| A live run of 1.8.1 to 1.8.3 | No release since 1.5.5 was run against a real player before publishing |
| How the live sky is numbered and released | 1.8.0 went ahead of it |
| A live run of 1.8.0 | Two listeners with real players, and Web Control from a real phone, on both ways of connecting |

## Current gate

**G2, the design laboratory**, is the open gate. G0 closed on 2026-12-11. G1, architecture and
protocol, closed on 2026-12-12 with the threat model (#16). No later gate is closed.

On 2026-12-11 the owner asked for the app to be built through to an end-to-end test without a stop
at each gate. Work that belongs to G2 (the interface), G3 (the vertical slice) and G4 (the real
players) was therefore done alongside G1, and is listed below under the gate it belongs to.

What runs today: two copies of the app on one machine go through a whole Pod. One creates the Pod
and shows its code and link, the other joins with either, and from then on both share one queue
and each keeps its own player on the Pod's position. A script drove two real windows through that
from the first screen to the end of the Pod: with simulated players, with Spotify hosting and
TIDAL joining, and with TIDAL hosting and Spotify joining (docs/evidence/e2e/README.md). The
same script went through the Pod on the built pages under the release program's content
security policy, with simulated players and with Spotify hosting TIDAL, and the policy blocked
nothing. The simulated Pod on the built pages was run once more at the source that the first
tag is meant for. After the tag the tray menu got its Pod entries, and the script read and used
them on both windows in a simulated Pod. The compact player came next, and the script takes the
host's window through it.

On 2026-12-13 a Pod ran between two computers for the first time, TIDAL hosting and Spotify
joining, with every track loaded through the players' pages (decision 0007). A script timed
each step on both sides (docs/evidence/e2e/two-machines.md). A change of track took about 2 s
until both players ran, and they stood within 80 ms of the Pod's position without being moved.

What that does not cover: the Pod between two computers ran in debug builds with a guest that
had no sign-in, and nothing listened to the sound. The two same-service pairings are untested,
and no Pod has been driven in the release program itself. Since decision 0009 a copy of Orca
finds tracks through the player it started, without a sign-in or development credentials.
That was measured by a test that calls the shell's lookup, not in a Pod.

One copy of Orca runs at a time, and an `orca://` link that is opened outside it lands in the
code field of the copy that runs (docs/evidence/links/README.md). GitHub Actions builds the
program and a per-user installer, tries the installed program on a second machine and leaves
a release draft for a tag (docs/RELEASING.md). The tag `v0.1.0` was pushed on 2026-12-12. Its
run left a draft prerelease with the attested files. On 2026-12-13 the owner asked for version
1, and `v1.0.0` is published: one signed program, `Orca.exe`, that can replace itself with a
newer release from its settings (see "Latest release").

What the program connects to was measured from outside the code (docs/evidence/network). At the
home screen Orca's own process holds no socket. In a Pod it listens on no TCP port and connects
out on port 443 to the iroh project's lookup service and relays, and to nothing else. The
WebView2 runtime under the pages makes one connection of its own that Orca could not stop (#21).
Five of those records were taken again at the source of `4ae3ef8` and say the same.

In one test start the browser under a window stood still for almost twelve minutes and then
went on. The cause was not established (#25).

## Waiting on the owner

None of these stops work on the code. Items 1 and 4 have to be settled before G4 can finish.

| # | What | Issue |
| --- | --- | --- |
| 1 | Decide on the terms risk of connecting Spotify and TIDAL. Both providers' developer terms have clauses against combining services. | #1 |
| 2 | Done: the Spotify developer app exists and the owner signed in on 2026-12-12. Its user list holds 1 of 5 accounts, his own. Another listener searches through their own player (decision 0009) and needs no place on that list. | #2, closed |
| 3 | Done: the TIDAL app has its redirect address and the owner signed in on 2026-12-12. | #3, closed |
| 4 | The TIDAL account on the development machine plays previews only. A subscribed account is needed for real tests. | #4 |
| 5 | Done on 2026-12-13: the owner named the host on 2026-12-12 (`orca.watchthelight.org`, decision 0010) and gave his word for the DNS record and the page on 2026-12-13. The CNAME is in his zone and the page answers over HTTPS. A changed page is published by starting the `invite page` workflow by hand. | #6 |
| 6 | Done: the release workflow signs with Azure Artifact Signing, and `v1.0.0` went out signed. | #7, closed |
| 7 | Say whether NotchPixel's source exists somewhere this machine cannot see. Only the installed Store package was found. | docs/research/notchpixel.md |
| 8 | Say whether Attune's live path (restart both players and inject script) should be run once for comparison. Default: not run. | docs/research/attune.md |
| 9 | Which of the two listeners is on which service, and is the Spotify account Premium? It decides which pairings get tested first. | |
| 10 | A second Windows machine was lent for the test of 2026-12-13 (docs/evidence/e2e/two-machines.md). It is not a standing test machine. | |
| 11 | Where the orca picture comes from, and whether the Spotify and TIDAL marks may be shown. The repository is public, so this comes first. | docs/LICENSING.md |
| 12 | `v1.0.0` is published on the owner's word. The older draft of `v0.1.0` is still there, unpublished: delete it or leave it. | docs/RELEASING.md |
| 13 | Rely on the iroh project's public relays and lookup service, or run our own. Every Pod between two networks goes through them, and Orca has no agreement with the project. | #22 |
| 14 | Say whether the Tauri project and Microsoft should be told about what the measurements found in the WebView: a page's request reaches the network while its window closes, a refused navigation sends its request first, and once the browser stood still for twelve minutes after a start (#25). Orca works around the first two. Nobody has been told. | docs/architecture/threat-model.md |
| 15 | Turn on Dependabot version updates, or keep moving the dependencies and the action pins on by hand. The audit only says when something is known to be wrong. | docs/RELEASING.md |
| 16 | Make the CI jobs required checks on `main`. Today a push to `main` is checked after it has landed. | |

## Completed work

### G0, research and repository initialization

| Directive item | Result | Evidence |
| --- | --- | --- |
| Create private GitHub repository | done: `watchthelight/Orca`, `main` protected against force pushes and deletion. Made public on 2026-12-12 on the owner's instruction, after a scan of the whole history. | docs/LEDGER.md |
| Clone and inspect Attune | done: commit `021aa7c0`, built, 207 Rust and 262 Node tests pass against mocked players; live path not run | docs/research/attune.md |
| Locate PixelDock | the app is NotchPixel; only the installed Store package was found, no source; limitation recorded | docs/research/notchpixel.md |
| Research Luminous and Liquify | done | docs/research/visual-references.md |
| Research continuous-corner geometry | done; fitted values are marked DERIVED and get verified in G2 | docs/research/continuous-corners.md |
| Establish provider feasibility | done for what could be tested: media controls and link loading passed live on both players, TIDAL catalog API passed live; Spotify Web API not tested | docs/research/provider-capabilities.md, docs/research/provider-interfaces.md |
| Document licensing constraints | done. The owner chose the MIT license on 2026-12-12 (#5). | LICENSE, docs/LICENSING.md, docs/decisions/0001-no-attune-code.md |
| Establish baseline architecture | done | ARCHITECTURE.md |
| Initialize engineering records and CI | done: this file, the ledger, decision records, CI lint gate, issue templates, milestones G0 to G8, issues #1 to #19 | .github/workflows/ci.yml |

### G1, architecture and protocol

| Item | Result | Evidence |
| --- | --- | --- |
| Technology stack | decision 0004; Rust 1.99.1 pinned; workspace created | rust-toolchain.toml, Cargo.toml |
| Peer transport (#11) | QUIC through iroh 1.7.0 with its port mapper compiled out; a spike first, then the crate | docs/decisions/0005-peer-transport.md, docs/architecture/transport.md, spikes/link, crates/transport |
| Codes without a server of our own (#12) | a doorbell endpoint derived from the code hands out a one-time pass; links carry a token | docs/decisions/0006-invitations-without-a-server.md, docs/architecture/invitations.md |
| Session protocol (#13) | version 1, typed, with reference fixtures and vectors | docs/architecture/protocol.md, crates/protocol |
| Queue consistency model (#14) | written and implemented; a property test replays the host's events on a guest queue | docs/architecture/queue.md, crates/queue |
| Synchronization (#15) | designed and implemented. Passed simulation with all four pairings of two stand-in players. Passed live with the two mixed pairings of the real players on one machine, by the positions the players report | docs/architecture/synchronization.md, docs/evidence/e2e/README.md |
| Contracts between the engine crates | written | docs/architecture/engine.md |
| Threat model (#16) | written. Each claim is marked as measured, tested or read. Nothing in it was tested from a second machine | docs/architecture/threat-model.md |
| What the program connects to | measured with probes from outside the code: the sockets of Orca and of the WebView under it at the home screen and through a whole Pod, the browser's own net log, a page's requests while its window closes, and a page that tries to leave. What was found and what was done about each is in the threat model. One finding stays open (#21) | docs/evidence/network/README.md, scripts/probes |

### G2, interface (in part)

The owner replaced the first visual direction on 2026-12-11. His corrections are kept word for word
in docs/prompts/interface-language-correction.md and docs/prompts/design-intervention.md.

| Item | Result | Evidence |
| --- | --- | --- |
| Tauri shell with a loading window (#20) | done, captured and timed | docs/evidence/startup/README.md |
| Sunrise screens: home, name, join, waiting for a friend, settings. Custom title bar. One catalog of interface strings | done | apps/desktop/src/screens, apps/desktop/src/strings |
| The Pod screen: cover and title, playback controls, the queue beside them, the two listeners, the instrument strip and the sync panel behind it | done | apps/desktop/src/pod |
| The environment drawn from the playing cover, with Sunrise as the state before the first track | done. Looked at on a real window with the drawn covers of the simulated catalog and with one real album, the latter also on the built pages under the release policy | apps/desktop/src/pod/Backdrop.svelte, apps/desktop/src/lib/environment.ts |
| Player presence on the home screen | done through the Windows media controls | crates/app/src/players.rs |
| Tray icon. A click opens the window. The menu says host or guest and how the Pod stands, and offers play or pause, resync, leaving or ending the Pod, and quitting. Closing the window during a Pod hides it. Quitting in a Pod asks first, and so does ending a Pod with somebody else in it | done. The menus were read as Windows holds them and used in a simulated Pod. Not used with the real players | apps/desktop/src-tauri/src/tray.rs, docs/evidence/e2e/README.md ("The tray icons") |
| Icon and title-bar mark from the owner's hand-corrected picture | done. The owner calls it the logo (2026-12-12) | scripts/design/mark.py, docs/media/icon-sizes.png |
| Compact player: the Pod in a window of 360 by 160, with the cover, title and artists, previous, play or pause and next, the other person and one line on how the Pod stands. Optional always on top. A join request is answered there | done. Looked at on a real window at 100 and 150 percent with the laboratory's drawn covers, and used in a simulated Pod. Not used with the real players | apps/desktop/src/pod/Compact.svelte, apps/desktop/src-tauri/src/compact.rs, docs/evidence/e2e/README.md ("The compact player") |
| Sign-in to Spotify and TIDAL in Settings | built. Passed simulation: the flow's tests in `crates/catalog`. On a real window a Spotify sign-in was started, waited, refused a second one and was cancelled, and its port closed. A finished sign-in: the owner signed in to both services on 2026-12-12 in a local copy of the release program, and Windows keeps an entry for each (read by name with `cmdkey /list`). Orca writes that entry only after the service has traded the code for a sign-in, so TIDAL's trade without a client secret worked. A search on either sign-in: Not tested |
| The license texts in the app | done. Settings, About, "Show licenses" shows the file the installer puts beside the program. A copy without the file says so. Read once on a debug window from the locally built file (431,226 characters). The installed program: Not tested |
| Clearing the track matches Orca keeps | done, in the settings. The file removal has a test, and a real window's shell answered the command once with nothing to remove. Not run with match files of a real Pod in place | `forget_matches` in `crates/app/src/pod.rs` |
| A notice when the window hides to the tray | done as a question, asked once. The first close of a window during a Pod leaves the window open and says that the Pod goes on and Orca stays in the tray. A listener who has answered is not asked again. Passed simulation as step 11 of the end-to-end script. The later run, where the window closes without the question, was not run | docs/evidence/e2e/dev-sim-close-question.json |
| Opening an `orca://` link from outside the app, and one running copy | done. The link is put into the code field and nobody is contacted before Join. In a Pod the window asks first. Passed simulation in a debug build. Not tested from a browser or a chat program | docs/evidence/links/README.md |
| The page is told when its window is in the tray or minimized, so it draws nothing and stops looking for the players | done, read back from the page | docs/evidence/links/open-link.txt |
| Corner primitive (#18) | in use for every rounded part. The runtime was asked and draws superellipse corners. The comparison against a reference drawing and the click test are not done | docs/design/geometry.md |
| Text at 150 percent against Chrome (#17) | not done. The interface was looked at on a display at 150 percent, with the fonts Windows ships | docs/design/visual-audit.md |
| The design correction's audit and the documents under docs/design | done for 33 states at 1100 by 740, five at the least size, one wide window and a display at 150 percent. Six problems written down, two fixed: pale text over the light parts of a cover (measured before and after), and the cover's shapes showing in a large window. A third is partly fixed: the Pod column widens with the window's height, so the cover in a wide window is larger. Not looked at: 125 and 200 percent, a window maximized by Windows, buffering, quick skipping, two people changing the queue at once | docs/design/visual-audit.md, docs/design/captures, scripts/probes/backdrop-contrast.py |
| A second composition for the Pod screen (#19) | not built. The owner named his preferred layout after asking for the comparison, and the Pod screen follows it | docs/design/visual-audit.md ("A second composition") |

### G3 and G4, engine and app (in part)

| Part | What it is | How far it is proven |
| --- | --- | --- |
| `crates/transport` | the encrypted link, the invitations, the doorbell, and a link in memory for tests | 43 tests Passed simulation; 18 tests over real iroh on loopback Passed live; `live_relay` Passed live once (one machine, public relay and lookup, path Direct). A relayed path and two networks: Not tested |
| `crates/players` | the real players through their own pages (load, catalog, controls), media controls, links and the audio session, and a simulated player | 48 tests Passed simulation; load, play, pause, seek and volume Passed live on both players; the controls through the page once on each player (decision 0011), the silent version of that run Not tested; return of window focus Partially supported |
| `crates/catalog` | TIDAL and Spotify catalog clients, track matching, sign-in with PKCE | 122 tests Passed simulation; TIDAL token, search, ISRC lookup and matching Passed live with client credentials; every Spotify call Not tested; sign-in against the real services done once by the owner (see the sign-in row); a call on a sign-in Not tested (`live_search_on_the_kept_sign_in` in the shell's `accounts.rs` is the check, to run while no Orca runs) |
| `crates/queue` | the Pod queue | 14 tests Passed simulation |
| `crates/sync` | clock estimate, drift controller, latency estimate, tuning | 21 tests Passed simulation |
| `crates/session` | host and guest state machines, the follower that keeps one player on the timeline, and one object per side that joins the two | 44 tests Passed simulation, among them a Pod with both sides over a simulated link in all four pairings of a Spotify-like and a TIDAL-like stand-in |
| `crates/engine` | one side of a Pod as a running task: session, transport, player and catalog joined, with the views the screens are drawn from | 7 tests Passed simulation, among them a Pod from its code to its end over the link in memory |
| the app | the shell's Pod commands and events, and the screens | two windows through 20 steps of a Pod: Passed simulation, and Passed live with Spotify hosting TIDAL and with TIDAL hosting Spotify (`scripts/e2e/two-instances.mjs`, docs/evidence/e2e). The same on the built pages under the release policy, with a 21st step that reads the policy's reports: Passed simulation, and Passed live with Spotify hosting TIDAL (`scripts/e2e/serve-bundle.mjs`). After the tag, with six more steps on the tray icons: Passed simulation, 27 steps. With one more in the compact player: Passed simulation, 28 steps |

What the 20 steps are: both windows start, the host creates a Pod, the code is copied, the guest
asks to join with it and is let in, tracks are added and play on both sides, the players stay on
the Pod's position, the guest pauses and plays, the guest adds a track to play next, the host
skips, each side seeks, a track is dragged to the top and another moved there with its button, a
track is removed, the host locks the queue, the guest leaves and comes back with the link, and
the host ends the Pod.

The six steps on the tray icons: both menus are read and compared with what each window
measured, the host's window goes to the tray and Pause on its icon stops both players, the guest
plays and then resyncs on its icon, the host chooses End Pod there, is asked and says no, and at
the end a host who is alone ends a second Pod on the icon without a question
(docs/evidence/e2e/README.md, "The tray icons").

The step in the compact player: the host presses the control on the Pod screen and the window
is 360 by 160 with no edge to pull, Pause and Play there stop and start both players, always on
top is switched on and off again and read from the window each time, and Full window puts the
window back where it was, at its size (docs/evidence/e2e/README.md, "The compact player").

Built and not yet driven through a real window by that script: shuffle, repeat, clearing the
queue, the sync panel's settings, the path for a track one side does not have, a link that drops
and comes back, and the question before quitting.

## Pending work

1. The design correction on the real window: the audit's open problems, the states it did not
   reach, and the comparison of two compositions if the owner still wants it
   (docs/design/visual-audit.md).
2. Since 2026-12-13 search and lookup ask the player's own catalog first, through the player's
   page (decision 0009), measured with no sign-in in both directions. Not done: a Pod driven in
   a window with it, an untouched Spotify install, a Spotify from the Microsoft Store.
   Sign-in to the listener's own service is in Settings since 2026-12-12, now the second way.
   The owner signed in to both services on 2026-12-12. Next: a search on each sign-in
   (`cargo test -p orca-desktop --lib live_search -- --ignored --nocapture`, with both client
   ids set and no Orca running), then a Pod without development credentials. The release
   workflow has not built with the two client ids yet; a local build has.
3. The next release, for what landed after `v1.0.0`: the players' own catalogs and the HTTPS
   invitation link. The invitation page is on its host since 2026-12-13
   (`https://orca.watchthelight.org/join`, decision 0010). Publishing the release needs the
   owner's word. It is the first chance to run the update from one published version to the
   next.
4. A Pod between two machines ran on 2026-12-13 (docs/evidence/e2e/two-machines.md). Still
   open from it: a guest that finds its own tracks, Spotify hosting, the link route, the
   release build, and the two same-service pairings. The 6.4 s until a new Pod showed its
   code were looked into: the first code is now drawn while the Pod finds its relay, which
   took 3.3 s off on the development machine. No Pod between two computers has run since.
   On 2026-12-13 a Pod on one computer passed all 27 steps live with the players' own catalogs,
   once with TIDAL hosting and once with Spotify hosting (docs/evidence/e2e/README.md, "The
   players' own catalogs, live"). Three faults were found and fixed on the way: Spotify's two
   lengths for one track, TIDAL's kept position, and TIDAL's own level in the mixer. Still not
   run with these catalogs: two computers, a release program, a track played to its end.
5. What the threat model leaves open in the code: a check in the shell for a page that has
   stopped answering (#25). A page that opens a WebRTC connection (#24) is closed: packets
   did leave, and the shell now takes the peer connection away in every frame. The sync panel
   says when a relay named in an invitation was left out. No run has shown that line: the
   transport's test covers the flag, nothing drives it through a window.
6. G5 to G8 as the directive lists them.

## Blockers

Nothing blocks items 1, 2, 4 and 6 above. For the rest:

- No Pod has run on the listeners' own sign-ins yet (#2, #3). The end-to-end runs searched
  TIDAL on development credentials and pasted a Spotify link for every track by hand. A
  Spotify account that is not on the user list of Orca's app (1 of 5 used, the owner's) is
  expected to be refused. The players' own catalogs (decision 0009) need neither, and no Pod
  has run on them yet either.
- HTTPS invitation links open Orca from the next release on. `v1.0.0` copies an `orca://` link
  and does not register the scheme (item 5 above).
- TIDAL plays previews only on the development machine (#4).
- The terms question is open (#1).
- A Pod between two homes needs a second machine again (item 10 above).

## Architectural decisions

| Record | Decision |
| --- | --- |
| 0001 | No Attune code. It has no license. Orca is an independent implementation. |
| 0002 | Players are driven only through published interfaces: Windows media controls, registered link schemes, Core Audio sessions, official web APIs. No injection, no private endpoints. |
| 0003 | Each peer shows its own provider's artwork and text. Only ISRC, plain text, opaque ids and timing cross between peers. No audio, no artwork. |
| 0004 | Tauri 2, Rust, Svelte 5, TypeScript, Vite. Text rendering at 150 percent is tested before the design is fixed; Electron is the fallback if it fails. |
| 0005 | The peer link is QUIC through iroh, relay first and then a direct path. iroh's port mapper is compiled out, so no router is ever reconfigured. |
| 0006 | A six-character code works without a server of our own: a doorbell endpoint derived from the code gives out a one-time pass. Links carry a token. |
| 0007 | On the owner's word of 2026-12-12, 0002 is changed in one point: Orca starts Spotify and TIDAL with a debugging port on the loopback address and asks the player's own page to load an exact track, paused. A player without the port is loaded through its link as before. |
| 0008 | On the owner's word of 2026-12-12 Orca can update itself: a button in the settings reads the newest published release, and a second press downloads the program, checks the update key's signature over it and replaces the running program. Nothing asks by itself. The release is the portable program `Orca.exe`. |
| 0009 | On the owner's word of 2026-12-12 ("attach it to tidal and spotify so it uses their searches, their catalogues, their everything") Orca asks the player's own page for a text search and for one track by id, before the web API. A listener whose player Orca started needs no sign-in in Orca to search or to have the other side's track found. |
| 0010 | On the owner's word of 2026-12-12 ("use hostname orca.watchthelight.org") "Copy link" hands over `https://orca.watchthelight.org/join#<ticket>`, a static page there passes the ticket to Orca, and a release program registers itself for `orca:` links. The DNS record and the page are online since 2026-12-13 on his word. |
| 0011 | On the owner's word of 2026-12-13 ("3: move them.") play, pause, seek and volume go to the player's own page first, for a player Orca started with its port. The media controls and the mixer take a press the page cannot do. The volume in Orca is the player's own slider. |

Fixed rules and the component map are in ARCHITECTURE.md. What each crate offers the others is in
docs/architecture/engine.md, and docs/HOW-IT-WORKS.md walks through the code in plain words.

## Provider capabilities

Spotify 1.3.13 and TIDAL 2.48.0 on Windows 11. The first matrix and its numbers are in
docs/research/provider-capabilities.md (probe scripts, 2026-12-11). The load and silence rows
below come from `crates/players/examples/live.rs`, run by hand on 2026-12-11 with both players at
1 percent volume. The figures are the ones that run reported. Its raw output was not kept. The
seek time and pairing rows come from the files in docs/evidence/e2e.

| Capability | Spotify | TIDAL |
| --- | --- | --- |
| Observe track, artwork, position | Passed live | Passed live |
| Play, pause, seek | Passed live | Passed live |
| Load an exact track and hold it paused | Passed live: 0.84 to 0.97 s in the last three loads, 0.83 to 1.2 s over about 25, a few at 1.4 to 2.1 s | Partially supported (preview account): 1.57 to 1.68 s in the last three loads, 1.46 to 2.13 s over about 20 |
| Load an exact track through the player's own page (decision 0007) | Passed live on 2026-12-12: 734 ms, one load (`live load`) | Passed live on 2026-12-12, subscribed account: 148 to 800 ms over four loads, no album walk (`live load`) |
| Stay silent while loading | Passed live: the audio session was sampled about every 30 ms and was never both playing and unmuted, in about 2,000 samples over both players. Sound itself was not measured. | same run |
| Seek, read back | Passed live: exact. A seek sent less than 1 s after another was lost in 3 of about 20 tries. | Passed live: lands 8 to 24 ms past the target. A seek to 0 is sent as 1 ms. |
| Time a seek takes while playing | 113 to 240 ms over 24 seeks, by the second of the two reports Spotify makes (`scripts/probes/seek-lag-probe.ps1`) | 19 to 43 ms over 8 seeks |
| Window focus back after a link is opened | Passed live from a command line (more than 20 loads) | Partially supported: failed about 1 time in 4 from a command line. From inside the app: Not tested |
| Catalog search and ISRC lookup | Not tested (the app's client id is known to Spotify, `scripts/probes/client-id-known.sh`; the owner has signed in, no search was made on it) | Passed live with client credentials (`cargo test -p orca-catalog -- --ignored`); the owner has signed in, a search on the sign-in Not tested |
| Player's own queue | Not tested | Unsupported through permitted interfaces |
| Local volume | Passed live | Passed live |
| A whole Pod as host, the other service as guest | Passed live (one machine, TIDAL in preview mode) | Passed live (one machine, TIDAL in preview mode) |
| A whole Pod with the same service on both sides | Not tested | Not tested |

All timing is what the players report. Audible alignment has not been measured. How the two
players are kept together, and what the simulation and the two live Pods showed, is in
docs/architecture/synchronization.md.

## Known limitations

- TIDAL has no link that loads an exact track. Orca loads it through TIDAL's own page when it
  started the player (decision 0007). Without that port the album walk is what is left, and it
  breaks under shuffle (#8, closed).
- The media controls give no track id, so a track started by hand has to be identified by search (#9).
- Opening a track link takes window focus and replaces the player's own queue (#10).
- TIDAL ignores a seek to exactly 0 ms and loses a seek sent right after a track change.
- Spotify updates the duration before the title on a track change; TIDAL publishes a blank title for
  a moment. Observers wait for a consistent set, and a load waits a second and a half before it
  calls a track the wrong one.
- Each Spotify link starts a helper process (`spotify.exe --protocol-uri=...`), and some stay alive
  for more than a minute. They pile up during repeated loads. The cause is not known.
- Spotify stopped answering the media controls once on 2026-12-12 and was restarted. Orca can only
  say that the player did not answer in time.
- A typed code that is wrong cannot be told from a host that is offline until the dial times out.
- Whoever watches the public lookup service can ring a code's doorbell with wrong proofs and burn
  the code after three. The Pod is not exposed by that, but the host needs a new code.
- The last 0.6 s of every track is not played, and there is a silence of about two seconds between
  two tracks: a player cannot load the next track while it plays, and a player left to reach the
  end by itself goes on to something of its own (docs/architecture/synchronization.md).
- On the first track of a Pod the two sides may start up to about a quarter second apart until one
  correction has been made. Seen in simulation. In both live Pods the TIDAL side needed that one
  correction.
- A player is corrected only when it is more than 120 ms from the Pod's position. In the live Pods
  Spotify stayed 71 and 79 ms behind for a whole listening period, and a seek on the Spotify side
  landed up to 49 ms early or 47 ms late.
- A load mutes the player. If Orca is ended in the middle of one, the player stays muted until
  Orca is started again, which takes the mute off. Without that start the listener has to unmute
  the player in the Windows volume mixer.
- Without a catalog of its own service a side shows no cover in the queue rows, and the listener
  pastes a link for each track.
- The WebView2 runtime connects to `substrate.office.com` a few seconds after a start, whatever
  Orca passes it. What it sends is not known (#21). By the times in Windows' own log the runtime
  asks Windows for a token of a Microsoft account about 3 s after a start
  (docs/evidence/network/README.md).
- Once, when two test copies were started in the same second, the browser under one window
  stopped answering a few seconds after its start and went on by itself 11.8 minutes later. The
  times point at that token request. The cause was not established, and it did not happen again
  in eleven later starts (#25, docs/evidence/e2e/README.md). Orca has no check for a page that
  stands still.
- Quit, Leave Pod and End Pod on the tray icon go through the page, which asks or leaves. With
  a page that stands still they do nothing that can be seen. Play, pause and resync on the icon
  reach the Pod without the page.
- The tray menu was read and used by a script that starts where Windows hands the program a
  click on the icon. Nobody has yet clicked the icon by hand in a Pod, and the menu was not used
  with Spotify or TIDAL.
- The compact player was used by the same script, on one display at 100 percent, with simulated
  players. Its controls were pressed through the debugging port and never by hand, and it was
  not dragged. The buttons the Pod screen has for a track one side cannot play (open the
  player, follow the Pod again, resync) are not in it: its line names the trouble, and the full
  window or the tray has the button.
- The compact player has one size. Text that does not fit is cut with three dots, and the
  whole of it is in the tooltip.
- Three of the four browser arguments that keep the WebView off the network are not on Microsoft's
  list of supported flags. A runtime update can drop one without notice, so the network records
  are taken again before a release (docs/evidence/network/README.md).
- Whoever knows a Pod code can answer the door in the host's place and hand a guest a ticket to a
  Pod of their own. Only comparing the match number shows it (decision 0006).
- The match files in Orca's data folder keep a simplified title and the artists of every track
  that was matched until the listener clears them in the settings. Nothing clears them by
  itself.
- chrono is no longer maintained and stays in the tree through iroh. The audit sets that one
  advisory aside by its id (`deny.toml`).
- `v1.0.0` is signed (#7, closed). The unpublished draft of `v0.1.0` is not.
- "Check for updates" in the settings (decision 0008) replaces the program with the newest
  published release at the listener's press. Checked without the network by the tests of
  `crates/update`. Not tested: a real update from one published version to the next, which
  needs two published releases.
- The portable program registers nothing, so an `orca://` link opens only an installed Orca. It
  shares the data folder with an installed one, and only one of the two runs at a time.
- An `orca://` link was tried by starting Orca with the address, never by a click in a browser
  or a chat program. Whether the window comes to the front was not measured.
- Any program of the same account can put a link into the code field or bring the window up, by
  starting Orca again or by sending the message a second start sends.
- Nothing was tested between two machines: Windows Firewall, real routers, a network that blocks
  UDP.
- NotchPixel could only be observed from outside. No tokens, motion timings or geometry from it.
- Several provider terms were read from secondary renderings of the pages and are marked UNVERIFIED
  in docs/research/provider-interfaces.md.

## Relevant commits

| Commit | What |
| --- | --- |
| `07f3781` to `65ce4cd` | scaffolding, lint gate, the directive, probes, research, decisions 0001 to 0004, CI |
| `dbf0f21`, `67c7fe7` | transport spike and its measurements |
| `3fa40b6`, `114772e` | decisions 0005 and 0006 |
| `c81a75d` to `5745ea0` | transport, invitation and protocol documents |
| `8c39af7` to `9afcacb` | protocol crate with fixtures and vectors |
| `e2d997f` to `929dae2` | Tauri shell, loading window, captures |
| `15c433c` to `21671a2` | the owner's corrections, Sunrise shell, home and settings |
| `7330a24`, `0d0e150`, `a27c674` | the orca mark and icon |
| `a1b67be` | contracts between the engine crates |
| `f2d84be` to `e4f5f0e` | queue, sync, transport, players and catalog crates |
| `a7cc2cc` to `51ea387` | session crate: host, guest, follower, the two sides, and the simulation of a whole Pod |
| `1cd10fd`, `e696c10` | session contract and the synchronization design |
| `322c4eb` to `c3c7303` | engine crate and what the other crates needed for it |
| `be9608b` to `40ad2c2` | Pod commands in the shell, the Pod screens, the laboratory states |
| `6dec02c`, `39c38e4`, `4662c03` | clock offset as wall clocks, the debugging switch, the end-to-end script |
| `1376d6e`, `1fa6457`, `01f6136`, `1e5c4f8` | what the live runs changed: the seek lead, Spotify's starting value, patience with a half-changed track, seeks from both sides |
| `4577a5d`, `692c8ac` | the end-to-end record and the documents that rest on it |
| `a7546c9`, `8720d04` | the mute a killed load left behind, and the line for a player that does not answer |
| `566a635`, `5cfedc6`, `74250ed` | a drag that lost the pointer, the script's check after a seek, and the built pages under the release policy |
| `9f36871`, `9bb0ab2` | the transport's plain http check turned off; https page addresses, the name rule and the navigation guard in the shell |
| `9b22b9d`, `87ff156`, `6a13b57` | the cache test's name, the export without the track length, `--linger` in the end-to-end script |
| `9b56224` to `7a77dd0` | the network probes and their records |
| `3aa5a12` to `02312e6` | the threat model and the documents corrected with it |
| `c0c1eaf` to `94f6646` | version 0.1.0, the Rust, interface and protocol jobs in CI, the audit and its rules |
| `23f9775`, `19ce417`, `0a81e1d` | the license notices, the per-user installer, the release workflow |
| `08dd146`, `a4e9646` | one running copy and `orca://` links, with the probe and its record |
| `b641f5c`, `d12a00e`, `94f5e8e` | the checks of the installed program, a run for every commit on `main`, the release documents |
| `001e49e` | the page is told when its window is out of sight |
| `f35b7b0`, `4ae3ef8`, `7d7670e` | the records of the three release trials, and the documents for links and the release workflow |
| `1dccc7a` | the end-to-end script gives up on a window that stops answering |
| `3dc7dd4`, `c613a47` | the network records and the simulated Pod taken again, and the record of the window that stood still |
| `b0a2650` | the changelog and the documents for 0.1.0. The tag `v0.1.0` points here |
| `3396c3d` | the record of the tag, its run and the draft |
| `845bc07`, `4e7f232` | the Pod entries of the tray menu: the page's part and the shell's |
| `a6c610e`, `f4290e9` | the probe that reads the tray menu, and the tray steps of the end-to-end script |
| `65c5893`, `bcb5ade`, `eeffa32` | the compact player: the shell's command for the window, the wording rules the screens share with it, and the page's part |
| `fa6b27f` | the probe that reads how the window stands, and the compact player's step of the end-to-end script |
| `5ccc4f3` | `main` after the attach route (decision 0007), the fixes from the Pod between two computers and "Check for updates" (decision 0008). The tag `v1.0.0` points here |
| `b063020` | search and lookup through the players' own catalogs (decision 0009) |

Upstream references: Attune `021aa7c0cdd87f92ff14d7da34c7584098fd9222`, Luminous
`8b3730fc1bb42343a06e51d9b2e6a8e39773bf3e`, Liquify `c103c1473ad14b0b5646663d0d1f6a850584667b`.

## Latest release

`v1.2.1`, published on 2026-12-13 on the owner's word: "When I go to create a Pod, I don't
see my profile picture correctly. Fix this as 1.2.1." The screen with the Pod code drew the
host's color and letter instead of the chosen picture; `src/ui/avatar-pictures.test.ts` now
reads every screen for an avatar of a Pod member without its picture. It is the tag at
`a896601`, built by run 49148624419.

| File | SHA-256 |
| --- | --- |
| `Orca.exe` | `07f6a98418d3cba92029a07aaab652dbfb379a7a820cca0301f6e4e7a182a05f` |
| `latest.json` | `acbb26a13948937e03571a8bf6b94c8bef709dd2c688c7aa8585921a961f45ce` |
| `Orca-v1.2.1-THIRD-PARTY-NOTICES.txt` | `96366e03dab331de16331f6e4c0de119eb62de0f38b10782a74c82c177bc506c` |

Checked before publishing: the sums, the Authenticode signature (valid), the version written
into `Orca.exe` (1.2.1), the provenance attestation (`gh attestation verify`, exit 0) and the
update signature (`update verify`). The fix was seen in the test machine on the laboratory's
`hosting&picture=1` before the tag. After publishing,
`cargo run -p orca-update --example update -- fetch 1.2.0 <folder>` was offered 1.2.1 and the
download held, byte for byte the released `Orca.exe`.

`v1.2.0` came before it the same day (tag `7f6dd58`, run 49145891883, `Orca.exe`
`37e97734e6f88371077ca4a9f3e5b34f3a7a53a3e24913ada429714b2eb2899a`).

The report service (`services/reports`) was deployed the same day on the owner's word, with a
token made for Orca alone (vault entry `cloudflare-orca`). Its certificate was held back: the
CAA check for `api.orca.watchthelight.org` falls through to `orca.watchthelight.org`, a CNAME to
GitHub Pages, whose CAA allows only DigiCert, Let's Encrypt and Sectigo, and Cloudflare had
asked Google. With the owner's yes, two CAA records were added on `api.orca.watchthelight.org`
(`issue "pki.goog"`, `issue "letsencrypt.org"`).
## The draft of `v0.1.0`

`v0.1.0` exists as a draft prerelease that only the owner can see. It was never published.

The tag `v0.1.0` was pushed on 2026-12-12 at `b0a2650`. Run 49014450873 built the installer and
the portable program on GitHub's machines, a second machine installed the build for one
account, started it, handed it two invitation links and uninstalled it, and the third job
attested the files and left the draft (docs/evidence/release/README.md, "The tag `v0.1.0`").

| File | SHA-256 |
| --- | --- |
| `Orca-v0.1.0-windows-x64-setup.exe` | `48ae01719635bdaf3df5037cc8840840c6db5b6b6cba9d96cba2131a6a89e9b9` |
| `Orca-v0.1.0-windows-x64-portable.exe` | `76450e1691136f6b10d97aee0c0bbb6c07fa0725c3ad7ac8ecfa3dcc313749e2` |
| `Orca-v0.1.0-THIRD-PARTY-NOTICES.txt` | `5193dc86eca0bac5326b5976f98ff1f29cdbd76880617939a55c0254c94b41b6` |

Downloaded from the draft, the files matched these sums, and `gh attestation verify` accepted
each of them as built by the release workflow at that tag. The files are not signed. They were
not installed or started on the development machine.

What came after the tag is not in these files: the Pod entries of the tray menu and the compact
player (CHANGELOG.md, "Unreleased"). The draft's tray menu has Open and Quit.

Before the tag the workflow was tried three times by hand. GitHub keeps the files of those
runs for 30 days. They are not a release.

`tauri build --no-bundle` makes a release program on the development machine. Started there on
2026-12-12, before the link work, it showed the loading window and then the home
screen, with the page coming out of the program itself (docs/evidence/startup/README.md, "The
release program of 2026-12-12"). The portable program of the third trial was started on the
development machine without being installed, and its sockets were recorded at the home screen
for 92 s (docs/evidence/network/home-release.json). No Pod has been driven in a release
program: it has no debugging port for the script to click through. The built pages and the
release policy were driven in the debug program instead (docs/evidence/e2e/README.md, "The built
pages under the release policy" and "After the link work").

## Current test results

The first four rows are from the pre-commit runs of 2026-12-12 on the development machine: the
Rust rows and clippy from the run for `65c5893`, the interface row from the run for `eeffa32`.
Each other row names its own record.

| Suite | Result |
| --- | --- |
| `cargo test --workspace --all-targets` | 426 passed, 0 failed, 9 ignored (8 live checks that need the network or credentials, and one that only prints a review table) |
| by crate | catalog 122, desktop shell 51, engine 7, players 38, protocol 68, queue 14, session 44, sync 21, transport 61 |
| `pnpm -C apps/desktop test` | 42 passed in 5 files |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `node scripts/probes/open-link.mjs`, an embedded debug build with the simulated player | Passed simulation, all 8 lines held (docs/evidence/links/open-link.txt) |
| the release workflow, tried by hand at `94f5e8e` | `build` and `verify` passed, run 49005464727 (docs/evidence/release/trial-49005464727.txt) |
| the same on `main` at `4ae3ef8` | `build` and `verify` passed, run 49007316810 (docs/evidence/release/trial-49007316810.txt) |
| the release workflow for the tag `v0.1.0` at `b0a2650` | `build`, `verify` and `draft` passed, run 49014450873 (docs/evidence/release/tag-49014450873.txt) |
| the draft's files, downloaded: `sha256sum --check`, `gh attestation verify` | the three sums held and the three files were accepted (the same record, second part) |
| CI at `b0a2650`: lint gate, protocol fixtures, Rust on Windows, interface | pass, run 49013203747 |
| CI and the audit at `3396c3d` | pass, runs 49016112023 and 49016111981 |
| CI and the audit at `3d81644` | pass, runs 49019681391 and 49019681168 |
| the audit at `b0a2650`: `cargo deny check`, `pnpm audit` | pass, run 49013203866 |
| `node scripts/e2e/two-machines.mjs`, TIDAL hosts on one computer and Spotify joins on another | Passed live, 18 steps, three runs (docs/evidence/e2e/two-machines-3.json for the last) |
| `node scripts/e2e/two-instances.mjs`, simulated players | Passed simulation, 20 steps, 48 s (docs/evidence/e2e/sim.json) |
| the same, Spotify hosts and TIDAL joins | Passed live, 20 steps, 64 s (docs/evidence/e2e/live-spotify-host.json) |
| the same, TIDAL hosts and Spotify joins | Passed live, 20 steps, 65 s (docs/evidence/e2e/live-tidal-host.json) |
| the same on the built pages under the release policy, simulated players | Passed simulation, 21 steps, 48 s, nothing blocked (docs/evidence/e2e/bundle-sim.json) |
| the same on the built pages, Spotify hosts and TIDAL joins | Passed live, 21 steps, 63 s, nothing blocked (docs/evidence/e2e/bundle-live.json) |
| the same on the built pages at `4ae3ef8`, simulated players | Passed simulation, 21 steps, 68 s of which 20 s are the wait of `--linger`, nothing blocked (docs/evidence/e2e/bundle-sim-4ae3ef8.json) |
| the same on the built pages at `f4290e9`, simulated players, with six steps on the tray icons | Passed simulation, 27 steps, 67 s, nothing blocked (docs/evidence/e2e/bundle-sim-f4290e9.json) |
| the same on the built pages at `fa6b27f`, simulated players, with one more step in the compact player | Passed simulation, 28 steps, 68 s, nothing blocked (docs/evidence/e2e/bundle-sim-fa6b27f.json) |
| the same on the development pages, simulated players, with the question about closing the window answered in step 11 | Passed simulation, 27 steps, 70 s (docs/evidence/e2e/dev-sim-close-question.json) |
| the same after sign-in and the ignored-relay note went in | Passed simulation, 27 steps, 69 s (docs/evidence/e2e/dev-sim-sign-in.json). A stand-in run has no sign-in. |
| the same on the built pages at `21c64aa`, simulated players, with the question about closing the window | Passed simulation, 28 steps, 68 s, nothing blocked (docs/evidence/e2e/bundle-sim-21c64aa.json) |
| the same with the guest's browser suspended on purpose | Failed as intended after 30 s without an answer, with the state of the window's processes in the record (docs/evidence/e2e/silent-window.json) |
| `scripts/probes/net-surface.ps1`, the release program at the home screen for 92 s | `orca.exe` held no socket. The WebView made one connection, to `substrate.office.com` (docs/evidence/network/home-release.json) |
| the same through a Pod of two debug copies with simulated players, 100 s | `orca.exe` listened on no TCP port and connected out on port 443 to the lookup service and four relays only (docs/evidence/network/pod-sim.json) |
| `scripts/probes/ipc-at-close.mjs`, a page's requests while the main window closes | no address found and no socket opened (docs/evidence/network/ipc-at-close.txt) |
| `scripts/probes/leave-page.mjs`, a page that tries four ways of leaving | the window stayed on its page and 0 bytes went out (docs/evidence/network/leave-page.txt) |
| `scripts/probes/webrtc-leave.mjs`, a page that tries to send through a peer connection | development build, 2026-12-13: nothing arrived at four loopback ports, where 77 packets arrived before the change (docs/evidence/network/webrtc.txt, webrtc-before.txt). TCP not shown. |

The first three end-to-end runs were made at the source of commit `1e5c4f8`, before the commits
after it, and the two on the built pages at `74250ed`. One earlier run on the built pages failed
at the drag of step 14 and the cause was not found (docs/evidence/e2e/README.md). The network
records were taken from the working tree that became `9f36871` and `9bb0ab2`, and the ones named
"before", "http", "no-guard" or "guard-only" from builds without the change they measure.

After the link work, at the source of `4ae3ef8`, the simulated Pod on the built pages was run
again, and the last four rows of the table are from records taken again then
(docs/evidence/network/README.md, "Taken again"). The live runs were not repeated. One run of
that round stalled for twelve minutes on a window that had stopped answering (#25). The Rust
and interface suites run in the pre-commit hook on the development machine and again in CI.

## Next concrete actions

1. The audit's open problems: the gray room a pale cover gives, the small cover at the least
   size, the title bar's left edge against the content's in a wide window
   (docs/design/visual-audit.md).
2. The states the audit did not reach, and the owner's mockups into `docs/design/mockups`.

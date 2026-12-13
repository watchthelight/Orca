<!-- <wtl> project: orca | file: docs/research/provider-capabilities.md | author: watchthelight </wtl> -->
# Provider capability matrix

What Orca can observe and control on Spotify and TIDAL through interfaces the providers or Windows
publish, measured on the development machine on 2026-12-11. The scripts that produced every number
are in `scripts/probes/`. The terms side of the question is in
[provider-interfaces.md](provider-interfaces.md).

Status words used here, as the directive defines them: Passed live, Passed simulation, Partially
supported, Not tested, Failed, Unsupported through permitted interfaces.

## Findings in short

- Both desktop players can be observed and driven through the Windows system media controls (GSMTC,
  `Windows.Media.Control`): track, artwork, position, play, pause, seek, next, previous. This passed
  live on both players.
- Spotify loads and starts an exact track when its registered link `spotify:track:<id>` is opened,
  which also passed live.
- TIDAL has no link form that starts an exact track. `tidal://track/<id>?play=true` starts the album
  that holds the track from its first item. Walking forward with `next` reaches the exact track. That
  two-step load passed live (1.25 s for the third track of an album) and has two weaknesses: shuffle
  breaks it, and it was only tried on an account in preview mode.
- Since 2026-12-12 Orca loads an exact track on both players by asking the player's own page,
  through a debugging port on the loopback address
  ([decision 0007](../decisions/0007-attach-to-the-players.md)). That passed live on both: under a
  second, nothing audible, no album walk. The numbers are under "Loading through the player's
  page" below.
- Since 2026-12-13 Orca also asks the player's own catalog through that page: text search and one
  track by id on both, and on Spotify a search by ISRC
  ([decision 0009](../decisions/0009-the-players-own-catalogs.md)). Passed live on both with no
  sign-in in Orca. The numbers are under "The players' own catalogs" below.
- Since 2026-12-13 play, pause, seek and volume go to the player's own page first, with the media
  controls and the mixer behind them ([decision 0011](../decisions/0011-the-players-own-controls.md)).
  One run on each player went through the page; the numbers are under "Controls through the
  player's page" below.
- The TIDAL catalog API works with the registered third-party app, and passed live for search,
  lookup by ISRC and cover art.
- The Spotify Web API has not been tried, because no Spotify developer app exists yet.
- Everything measured here is the position the players report. How closely the audible output of
  two players lines up has not been measured yet.

## Test setup

| Item | Value |
| --- | --- |
| OS | Windows 11 Pro 10.0.26200 |
| Spotify | desktop 1.3.13, win32 installer build, GSMTC id `Spotify.exe` |
| TIDAL | desktop 2.48.0, Squirrel install, GSMTC id `com.squirrel.TIDAL.TIDAL` |
| TIDAL account state | preview mode: the client shows a Preview badge and plays 30 s or 60 s excerpts |
| Spotify account state | plays full tracks; plan not confirmed |
| Shell | Windows PowerShell 5.1 for GSMTC and Core Audio, PowerShell 7 for the web API |

TIDAL reported a 59977 ms timeline for a track whose catalog duration is 3 min 29 s, and 29976 ms for
its album neighbours. Every TIDAL playback result below therefore describes preview playback. Full
track playback on TIDAL is Not tested until the account has a subscription.

## Matrix

Mechanisms: GSMTC is the Windows system media controls. Link is the player's registered URI scheme.
Web API is the provider's official HTTP API.

| Capability | Spotify | TIDAL |
| --- | --- | --- |
| Track observation | Passed live (GSMTC: title, artist, duration; no track id) | Passed live (GSMTC: title, artist, duration; no track id; title and artist go blank for a moment on a track change) |
| Artwork | Passed live (GSMTC thumbnail) | Passed live (GSMTC thumbnail; catalog API cover art from 80 px to 1280 px) |
| Position | Passed live (GSMTC timeline, sparse, must be extrapolated) | Passed live (GSMTC timeline, one publication per state change, must be extrapolated) |
| Play | Passed live (GSMTC) | Passed live (GSMTC) |
| Pause | Passed live (GSMTC) | Passed live (GSMTC) |
| Seek | Passed live (GSMTC) | Passed live (GSMTC; a seek to exactly 0 ms is ignored, 1 ms works) |
| Next | Passed live (GSMTC) | Passed live (GSMTC) |
| Previous | Passed live (GSMTC) | Passed live (GSMTC) |
| Track loading | Passed live (link `spotify:track:<id>`, starts playing, takes window focus). Web API start with position: Not tested | Partially supported (link starts the track's album at item 1, then `next` presses; passed live in preview mode; no exact-track link found) |
| Search | Not tested (Web API; needs a developer app) | Passed live (catalog API with the developer app's client credentials). User sign-in flow: Not tested |
| Lookup by ISRC | Not tested (Web API search `isrc:`) | Passed live (catalog API, single and batched up to 20) |
| Queue observation | Not tested (Web API). GSMTC: Unsupported through permitted interfaces | Unsupported through permitted interfaces (play queue endpoints are internal tier) |
| Queue modification | Not tested (Web API can append only) | Unsupported through permitted interfaces |
| Playback event subscription | Not tested as events; the same data was read by 10 ms polling, Passed live | Not tested as events; the same data was read by 10 ms polling, Passed live |
| Local volume | Passed live (Core Audio session volume set and read back) | Passed live (Core Audio session volume set and read back) |
| Shuffle and repeat state | Readable (GSMTC flags present) | Unsupported through permitted interfaces (no flags published) |

Orca does not need the players' own queues. The Pod queue belongs to the Pod host, and each app loads
one track at a time into its local player.

### Pairings

| Host | Guest | Status |
| --- | --- | --- |
| Spotify | TIDAL | Passed live (2026-12-12, both windows on one machine, TIDAL in preview mode) |
| TIDAL | Spotify | Passed live (2026-12-12, both windows on one machine, TIDAL in preview mode) |
| Spotify | Spotify | Not tested |
| TIDAL | TIDAL | Not tested |

The two mixed pairings went through a whole Pod with `scripts/e2e/two-instances.mjs`: create, join,
play, pause, skip, seek from both sides, queue edits from both sides, leave, return and end. The
result files and the limits of those runs are in [docs/evidence/e2e](../evidence/e2e/README.md). No
Pod has run between two machines yet. The two same-service pairings need a second machine or a
second account.

## Spotify measurements

GSMTC, track paused at 25.8 s at the start and put back there afterwards.

| Action | Accepted | Time until the reported state changed | Notes |
| --- | --- | --- | --- |
| Seek while paused (+5 s) | yes | 129 ms | reported position exact |
| Play | yes | 38 ms | a second publication 230 ms later with the same position suggests audio began about 230 ms after the status changed (inferred, not measured) |
| Seek while playing (+10 s) | yes | 30 ms | reported position 18 ms past the target |
| Next | yes | 76 ms | new title |
| Previous | yes | 79 ms | original title |
| Pause | yes | 266 ms | |

Timeline publications during 5 s of steady playback: 4, with gaps of 8 ms, 230 ms and 3259 ms
(minimum, median, maximum). A reader has to compute the position as
`Position + (now - LastUpdatedTime)` while the status is Playing.

The 30 ms for a seek while playing is Spotify's first report, and it is not the last word. On
2026-12-12 `scripts/probes/seek-lag-probe.ps1` sent 24 seeks to a playing Spotify in two runs. Each
was followed by a first report that puts the time the seek took at 5 to 21 ms, and then by a second
report 113 to 240 ms after the seek that moves the position back by that much (medians of the two
runs: 175 and 189 ms). TIDAL showed no such second step over 8 seeks: 19 to 43 ms. The output of
one Spotify run and of the TIDAL run is kept in [docs/evidence/e2e](../evidence/e2e/README.md).

Link `spotify:track:<id>`, opened with the shell (two runs):

| Step | Run 1 | Run 2 |
| --- | --- | --- |
| Status Playing | 666 ms | 696 ms |
| Timeline shows the new track's duration | 666 ms | 696 ms |
| Title shows the new track | 1022 ms | 619 ms |

- The track starts from 0 without any further command.
- For up to 360 ms the title can still be the old track while the duration is already the new one.
  An observer must not treat the two as one atomic update.
- The Spotify window comes to the foreground.
- The play context the listener had (album, playlist, own queue) is replaced by the single track.

## TIDAL measurements

GSMTC, preview-mode account.

| Action | Accepted | Time until the reported state changed | Notes |
| --- | --- | --- | --- |
| Seek while paused (+5 s) | yes | 33 ms | reported position 15 ms past the target |
| Seek while paused to 0 ms | yes | never | accepted and ignored; a seek to 1 ms works and reports 11 ms |
| Play | yes | 305 ms | |
| Seek while playing (+10 s) | yes | 21 ms | reported position 8 ms past the target |
| Next | yes | 62 ms | first publication has an empty title and artist |
| Previous | yes | 122 ms | original title |
| Pause | yes | 30 ms | |

Timeline publications during 5 s of steady playback: 1. TIDAL publishes on state changes only.

Link forms, opened with the shell:

| Link | Result |
| --- | --- |
| `tidal://track/<id>` | window comes to the foreground and shows the track's album page; nothing loads or plays |
| `tidal://track/<id>?play=true` | the album that holds the track starts from item 1; Playing after 849 ms to 1039 ms over six runs |
| `tidal://album/<id>?play=true` | the album starts from item 1; Playing after 601 ms |
| `tidal://album/<albumId>/track/<id>?play=true` | no effect |
| `tidal://track/<id>/play` | no effect |
| `tidal://play/track/<id>` | no effect |

Exact-track load (`scripts/probes/tidal-load-probe.ps1`), target is item 3 of its album:

| Step | Run 1 | Run 2 |
| --- | --- | --- |
| Link until Playing | 874 ms | 870 ms |
| First `next` until new title | 180 ms | 149 ms |
| Second `next` until new title | 124 ms | 149 ms |
| On the target track, total | 1261 ms | 1251 ms |
| Seek to 12 s right after | lost (reported 11 ms) | 171 ms with read-back and retry, reported 12009 ms |

What follows from this for the TIDAL adapter:

- The album position of a track comes from the catalog API (`/albums/{id}/relationships/items`
  carries `trackNumber` and `volumeNumber`).
- One ISRC often maps to several TIDAL ids (album, single, deluxe edition). Picking the id with the
  lowest album position cuts the number of `next` presses. A single needs none.
- A seek sent right after a track change is accepted and lost. The adapter has to read the position
  back and retry.
- The adapter has to check the title after each `next`. If the order differs from the album order
  (shuffle is on), it must stop, report it and ask the listener to turn shuffle off. TIDAL publishes
  no shuffle flag, so this check is the only signal.
- The audio of the tracks walked over is audible unless the player's audio session is muted for the
  duration of the load. Muting through the Core Audio session is available (see below) and has not
  been exercised yet.
- Whether a subscribed account behaves the same way is Not tested.

A second route, also Not tested: keep one private playlist in the listener's TIDAL account through
the official API (the registered app has the `playlists.write` scope), put the one wanted track in
it, and open `tidal://playlist/<uuid>?play=true`. It would not depend on album order or shuffle. It
needs the listener to sign in to TIDAL through Orca, and it depends on how fast the desktop client
picks up a changed playlist.

## TIDAL catalog API measurements

Base URL `https://openapi.tidal.com/v2`, media type `application/vnd.api+json`, token from
`https://auth.tidal.com/v1/oauth2/token` with the client-credentials grant
(`scripts/probes/tidal-api-probe.ps1`).

| Call | Status | Time | Notes |
| --- | --- | --- | --- |
| Token | 200 | 320 ms to 420 ms | bearer, `expires_in` 14400 s |
| `GET /searchResults?filter[query]=...&include=tracks` | 200 | 320 ms to 390 ms | 20 track hits; relevance order is in `data[0].relationships.tracks.data`, not in `included` |
| `GET /tracks?filter[id]=...&include=artists,albums` | 200 | 110 ms to 135 ms | |
| `GET /tracks?filter[isrc]=<one>` | 200 | | can return several ids for one ISRC |
| `GET /tracks?filter[isrc]=<3 and 5 codes>` | 200 | | at least one track per ISRC |
| `GET /albums/{id}?include=coverArt` | 200 | | images at 1280, 1080, 750, 640, 320, 160 and 80 px on `resources.tidal.com` |
| `GET /albums/{id}/relationships/items` | 200 | | item ids with `volumeNumber` and `trackNumber` |

- Path forms `/searchResults/{query}` and `/searchResults/{query}/relationships/tracks` returned 400
  `INVALID_RESOURCE_ID`. The filter form above is the one that works.
- `filter[id]` and `filter[isrc]` take at most 20 values (from the published OpenAPI document,
  version 2026.12.10.1).
- No rate-limit headers came back on successful calls.
- Track attributes include `isrc`, `duration` (ISO 8601), `explicit`, `version`, `mediaTags`,
  `popularity`.
- The client-credentials grant needs the app's client secret. That secret must never ship inside
  Orca, so the released app has to use the authorization-code flow with PKCE, where each listener
  signs in. That flow is Not tested: the TIDAL app has no redirect URI registered yet.

Reference pair used for cross-service checks:

| Track | TIDAL id | Spotify id | ISRC | Duration |
| --- | --- | --- | --- | --- |
| C418, Subwoofer Lullaby | 488529245 | 2hLRXbh7TwezpksciMibG1 | TCAAW1157071 | 3:29 (TIDAL), 208562 ms (Spotify) |
| Kurt Vile, Wakin on a Pretty Day | 19754278 | 4cCoZML1dPIQxNjOwDmJGf | USMTD1303437 | 9:31 (TIDAL), 570733 ms (Spotify) |

## Local volume and mute

GSMTC has no volume control. The per-application volume and mute of the Windows mixer are reachable
through the Core Audio session API (`scripts/probes/app-audio.ps1`). Both players had one session on
the default playback device. Volume was set to 0.01 and back and read back correctly each time. The
audible level was not measured, and the mute call was not exercised. A player running in WASAPI
exclusive mode has no session volume.

The mixer level is a second volume on top of the player's own slider. Since decision 0011 Orca sets
the player's own slider through its page and uses the mixer only when the page cannot be reached.

## Controls through the player's page

Taken once on 2026-12-13 on the development machine with `live press <provider>` of
`crates/players/examples/live.rs`, TIDAL 2.48.0 and Spotify 1.3.13. The times are until the page
answered; "seen" is when the Windows media controls showed the new state.

| Press | Spotify | TIDAL |
|---|---|---|
| Play | 7 ms, seen at 659 ms | 17 ms, seen at 629 ms |
| Seek while playing | 41 ms, read back at the target | 63 ms, read back at the target |
| Pause | 6 ms, seen at 322 ms | 13 ms, seen at 174 ms |
| Seek while paused | 279 ms, read back at the target | 62 ms, read back at the target |
| Own volume moved and back | read back as set | read back as set |

The run was heard in the room although both players read as muted in the mixer on the default
device; why is not known. The example now sets the player's own volume to 0 through the page
before it plays, and stops unless 0 reads back. That version has not been run.

## Loading through the player's page

Taken on 2026-12-12 on the development machine with `live load` of
`crates/players/examples/live.rs`, which calls the adapter the app uses. TIDAL 2.48.0 on a
subscribed account, Spotify 1.3.13.2972. Both players were paused before and after each load and
neither made a sound: the example samples the player's state and audio session while the load
runs.

| Player | Track | Route | Time until held and paused at the asked position |
| --- | --- | --- | --- |
| TIDAL | item 20 of its album, held at 60 s | page | 800 ms, then 536 ms and 464 ms in later runs |
| TIDAL | a single, held at 208 s | page | 148 ms |
| TIDAL | the same single, before the adapter took the length from the page | link | 7,310 ms and 6,953 ms |
| Spotify | a track, held at 45 s | page | 734 ms |

What the runs showed about the players:

- TIDAL loads a track paused when its play queue is set to that one track. It does not publish a
  position for a track that has not played yet, so the hold position cannot be read back through
  the media controls. In two scratch runs before the adapter was written, play after a seek to
  60 s started at 60,025 ms and play after a seek to 45 s at 45,022 ms.
- TIDAL can leave the length of the track before in the media controls until the new one plays.
  That made the adapter reject its own load once (the two link rows above). It now takes the
  length from the page and the title and artists from the media controls.
- The same stale length reached the Pod: the adapter answered a load with the page's length
  while its reports went on with the old one, so the track was taken for another one and
  skipped. TIDAL also leaves the old track's position in the media controls after a page load,
  and the follower moved the player because of it about 2 s later. Both were seen in a Pod
  between two computers on 2026-12-13 (docs/evidence/e2e/two-machines.md, no file kept for
  these two). A track that the page loaded now keeps the page's length in every report, and
  its position is held back until the player reports a new one.
- A Spotify from the Microsoft Store takes the debugging port when it is started through its
  app execution alias (`%LOCALAPPDATA%\Microsoft\WindowsApps\Spotify.exe`), and the page
  load worked there in the same Pods: 0.8 to 1.0 s for a change of track.
- Spotify loads a track paused when its own play call is marked as initially paused. A start
  position in that call was ignored on this version. A seek through the media controls right
  after is read back while paused (45,000 ms asked, 45,000 ms read).
- `live restart tidal` closes TIDAL and starts it through the program its installer registers,
  with the argument. The page answered on the port 1,152 ms after the call.

Not tested: Orca's own restart of a Spotify from the Microsoft Store (it was started by hand
with the argument), a Spotify free account with an advertisement
playing (the script refuses then), a TIDAL that is casting to another device (the script refuses
a queue that is not local), and any version of either player but the two named.

## The players' own catalogs

Measured on 2026-12-13 on the development machine with TIDAL 2.48.0 and Spotify 1.3.13, both
started with their debugging ports, no Pod, nothing playing. The scripts are
`crates/players/src/attach/tidal-catalog.js` and `spotify-catalog.js`. Times are for one call of
the script, read by a scratch runner outside the repository, except the last two rows.

| Question | TIDAL | Spotify |
| --- | --- | --- |
| Text search, first time for that text | about 190 ms, rows carry the ISRC | 330 to 540 ms, rows carry no ISRC |
| The same text again | 6 ms, from the list the app keeps | the same as the first time |
| A text with no hit | an empty list after about 120 ms | an empty list |
| Search for an ISRC | finds unrelated tracks, so Orca does not ask | exact: 1 hit for a code on one album, 2 for a code on two, 0 for a code Spotify does not have, 150 to 470 ms |
| One track by id | 3 ms when the app holds it already | 85 to 480 ms |
| An id the service does not have | no answer, the script gives up after 5 s | "not found" at once |
| A search hit of TIDAL found on Spotify (`live_players_catalogs`) | | by ISRC, 681 ms |
| A search hit of Spotify found on TIDAL (`live_players_catalogs`) | by title, artist and length, 187 ms | |

What the search leaves alone in TIDAL: the text in the search field, the list of recent searches
and the page on show were the same before and after. Spotify's page names its questions by codes
that belong to its version. The script reads them from the app's script files, and a call with a
wrong code read the right one and answered in 328 ms. This Spotify install carries a third-party
theme tool that rewrites the app's script files. An untouched install was not run.

## What is still unknown

| Question | How it gets answered |
| --- | --- |
| Does the TIDAL load path behave the same with a subscription? | rerun `tidal-load-probe.ps1` on a subscribed account |
| Does the playlist route work on TIDAL? | needs a redirect URI on the TIDAL app and one sign-in |
| Spotify Web API search, ISRC lookup, start at a position | needs a Spotify developer app |
| GSMTC change events from a long-running process | the Rust adapter in G4 |
| Audible alignment between two players | compare the two audio sessions' peak meters (levels only, no audio is captured) in G4 and G6 |
| How far the reported position is from the audible position on each player | same measurement |

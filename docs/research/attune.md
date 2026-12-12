<!-- <wtl> project: orca | file: docs/research/attune.md | author: watchthelight </wtl> -->

# Attune: what it is and what Orca learns from it

Attune v0.1.15 is an open Windows desktop project that lets people on different music services listen together. It supports four providers: TIDAL, Spotify, YouTube Music and Apple Music. The last two are web players run in a Chromium or Edge window. It is not peer to peer and not host-authoritative: a relay server owns the session state, the sequence numbers and the clock, and the "host" only gates who may change playback. The relay is in-memory and speaks plain WebSocket JSON. It controls Spotify and TIDAL by force-restarting them and injecting script over the Chrome DevTools Protocol, which Orca does not do. The value for Orca is in the failure modes, constants and protocol decisions that Attune's history documents.

## Source

- Repository: Attune, release 0.1.15, remote `https://github.com/curlily/Attune` (taken from its updater URL).
- Commit examined: `021aa7c0cdd87f92ff14d7da34c7584098fd9222`.
- Date examined: 2026-12-11.
- Local clone: `.research/attune` (gitignored, study only).
- History: 144 commits, from 2026-11-10 to 2026-12-09.

## License

The repository has no LICENSE file, so all rights are reserved by its author. Orca reuses no Attune code, text or assets. Orca is an independent implementation informed only by the architectural findings in this note.

## Build and test results on the development machine

- `cargo test -p attune-protocol -p attune-core -p attune-server` (run with the CC environment variable unset) built in 1 m 24 s. 207 Rust tests passed, 0 failed (per test binary: 23, 19, 47, 51, 9, 44, 1, 13). The `src-tauri` crate was not built.
- `node --test` over the five JavaScript suites: 262 tests, 262 passed, 0 failed, about 97.6 s.
- `npm run check:bridges` exited 0.
- All of these run against mocked players.
- Attune's live injection path was not run. It force-restarts Spotify and TIDAL and injects script into both clients over the Chrome DevTools Protocol, which is outside the interfaces Orca allows itself. Running it needs the owner's explicit go-ahead.

| Claim | Status |
|---|---|
| Works against live Spotify and TIDAL installations | Not tested |

## Architecture

Authority sits in a relay server, not in a participant.

- The relay owns one `SessionCoordinator` per session (`coordinator.rs:1-31`, `server/src/hub.rs`).
- It assigns a monotone `sequence` (`coordinator.rs:512`).
- It evaluates every operation against its own state with the same pure `state::apply` that clients use to mirror that state.
- It also decides the acceptance rules.
- Clients mirror the state, drive the local provider through a bridge, and report local changes back as operations.

### Relay: `server/src/hub.rs`

- Role of `hub.rs`: session registry, join and create routing, rate limiter, actor loop, grace expiry (checked every 250 ms) and fan-out. All logic lives in `protocol/coordinator.rs`.
- Transport: axum 0.8.9 serves `GET /ws` (WebSocket) and `GET /healthz` (`lib.rs:64-71`). It binds `127.0.0.1:8787` by default (`main.rs`).
- There is no TLS in the binary. `wss://` is expected from a reverse proxy or tunnel (the comments mention Cloudflare Tunnel). The client supports both `ws://` and `wss://` (rustls).
- `TCP_NODELAY` is set, since Nagle added 25 to 55 ms (measured live, `lib.rs:79-85`).
- The default relay URL is injected at build time through the `ATTUNE_DEFAULT_SERVER_URL` environment variable, not in source. Without it the app defaults to `ws://127.0.0.1:8787/ws` (`settings.rs:24-27`).
- Storage is in-memory only, with no persistence. Each session is a tokio task (actor) owning a `SessionCoordinator`, with a bounded command channel (64).
- It logs only a short random `log_id`, never join codes or payloads.
- The relay is a trusted party that sees listening data.

Limits (`ServerConfig` defaults, `lib.rs:51-62`):

| Limit | Default |
|---|---|
| Sessions | 100 |
| Participants per session | 16 (including grace-period ones) |
| Reconnect grace | 60 s |
| Handshake timeout | 10 s |
| Max message size | 1 MiB |
| Failed joins per IP per minute | 10 (all configurable by environment variable) |

- Behind a proxy every client shares the proxy IP, so the join limit has to be raised.
- Other per-session limits: queue <= 1000, text <= 512 bytes, artists <= 32, provider-track-id <= 256, duration <= 24 h (`state.rs`), found-tracks <= 200 per message.
- No per-message rate limit was found.

### Key paths examined

All under `.research/attune/`:

- `core/src/bridge_controller.rs`
- `core/src/detect.rs`
- `core/src/providers.rs`
- `core/src/adapters/{spotify,tidal,matcher}.js`
- `core/src/session/runtime.rs`
- `core/src/network/client.rs`
- `protocol/src/{messages,model,state,coordinator}.rs`
- `server/src/{hub,lib,limiter,connection,main}.rs`
- `src-tauri/{tauri.conf.json,Cargo.toml,capabilities/*.json,src/{lib,links,updates,window,tray}.rs}`

## Protocol

`PROTOCOL_VERSION = 2` (`lib.rs:25`). `protocolVersion` must match exactly.

### Client to server (`messages.rs:52-86`)

- `session.create`
- `session.join`
- `session.check` (does a code exist; answered and closed)
- `session.operation {operationId, baseSequence, operation}`
- `participant.setStatus`
- `participant.setUnavailable`
- `session.snapshot.request`
- `session.leave`
- `time.ping {clientTimeMs}`
- `session.setControl {othersCanControl}`
- `tracks.found` (feature `foundTracks`)

### Server to client (`messages.rs:210-303`)

- `session.created {sessionId, rejoinSecret, snapshot, features}`
- `session.joined {snapshot, rejoinSecret, features, found}`
- `operation.ack {operationId, sequence, applied, acceptedAtMs}` (sender only)
- `operation.accepted {sequence, originClientId|null, operation, acceptedAtMs}` (everyone except the sender)
- `operation.rejected {operationId, code, message, currentSequence}`
- `session.snapshot`
- `session.participants {participants, control}`
- `session.left`
- `session.exists`
- `session.error`
- `time.pong {clientTimeMs, serverTimeMs}`
- `tracks.found`

### Codes and statuses

- `RejectCode`: `staleQueue`, `invalidOperation`, `notAllowed`.
- `ErrorCode`: `unsupportedVersion`, `invalidMessage`, `invalidCredentials`, `rateLimited`, `notJoined`, `alreadyJoined`, `invalidIdentity`, `invalidState`, `sessionFull`, `serverBusy`.
- `ParticipantStatus`: `synced`, `resyncing`, `waitingForNextSong`, `detached`, `error`.

### Operations (`model.rs:104-140`)

- `queue.replace {entries, currentEntryId, playback?}`
- `queue.insert {entry, index}`
- `queue.remove {entryId}`
- `queue.move {entryId, toIndex}`
- `playback.select`
- `playback.advance`
- `playback.seek {entryId, positionMs}`
- `playback.setPlaying {isPlaying}`
- `playback.setRepeat {Off|One}`

### Queue representation

- Entries have a stable `entryId` per occurrence, so duplicate tracks get distinct IDs.
- Removal, move, select and advance address by `entryId`. Insert and move use a positional index, which the server range-checks (`state.rs`). This is a hybrid.
- The state is "current first, history excluded": `queue[0]` is always the current entry, and `currentEntryId == queue[0].entryId`.
- The queue has at most 1000 entries (`MAX_QUEUE_ENTRIES`).
- `SessionPlayback` is `{isPlaying, positionMs, positionCapturedAtMs}` on the server clock. Position is extrapolated as `position + (now - capturedAt)` while playing (`state::position_at`).

### Revisions and conflicts

- A snapshot's `revision` equals the session sequence.
- Clients send `baseSequence` (last applied) and the server rejects a value greater than its own.
- Only `queue.replace` is staleness-checked: it is rejected as `staleQueue` if `baseSequence < last_queue_change_seq` (`coordinator.rs:476-486`). Pauses and seeks never invalidate it.
- Everything else is last-writer-wins, validated against current state.
- No-ops (`state::is_noop`) are acked with `applied:false` and no sequence. This dedupes N clients all reporting the same song-end advance.
- The client actor checks sequences, drops duplicates and emits `SequenceGap` for anything ahead (`client.rs:1148-1157`). The runtime then fetches a snapshot.
- Up to 256 accepted operations may be pending (`MAX_PENDING`) before a resync.
- The sender mirrors its own operation at the server's `acceptedAtMs` from the ack.

### Permissions (`coordinator.rs:893-915`)

- The host can always change things.
- Others can only if the host allows it (`othersCanControl`), except for a song-end advance in the last 5 s (`END_SLACK_MS`) or a repeat-one restart.
- When the host leaves, the longest-present participant becomes host and the session opens to everyone.

## Provider mechanisms

Both Spotify and TIDAL are controlled through private, version-pinned interfaces reached by script injection. No OAuth is used and Attune holds no provider tokens.

### Detection and attachment

Detection (`core/src/detect.rs:38-107`):

- `detect_providers()` uses sysinfo `processes_by_exact_name` on the exe name.
  - Spotify: `%APPDATA%\Spotify\Spotify.exe` (`providers.rs:185`).
  - TIDAL: `%LOCALAPPDATA%\TIDAL\TIDAL.exe` (`providers.rs:197`).
- "Ready" means the app is running and `http://127.0.0.1:<port>/json/list` shows a `type=page` target whose URL contains `page_url` (`music_client_running`, `bridge_controller.rs:1086-1112`).
  - Spotify page URL: `xpui.app.spotify.com`.
  - TIDAL page URL: `desktop.tidal.com`.
- Debug ports are fixed per provider (`providers.rs:158-161`): TIDAL 9222, Spotify 9223, YouTube Music 9224, Apple Music 9225. The comment says separate ports let both clients stay open.

Attach flow (`BridgeController::initialise`, `bridge_controller.rs:119-211`):

1. If the page is already on the port, attach without any restart.
2. Else if the port answers `/json/version` but the page is missing (mid-reload), wait. Restarting there "killed the user's client for nothing (seen live)" (`:124-128`).
3. Else kill and relaunch the app.
   - `kill_music_client` (`:1114`) runs `taskkill /IM <exe> /T /F`, treats exit code 128 as "not running", then polls sysinfo for up to 5 s.
   - `launch_music_client` (`:887`) runs the exe with `--remote-debugging-port=<port>` and null stdio.
   - A normally started app is force-killed once, and the UI is meant to warn first (`detect.rs:3-5`).
4. `wait_for_cdp` polls every 100 ms for up to 30 s.
5. `connect_cdp` (`:253`) calls chromiumoxide `Browser::connect("http://127.0.0.1:<port>")`, finds the `page` target and retries `get_page` up to 20 times at 100 ms.
6. `install_bridge` (`:359`):
   - It enables the Page, Runtime and Log domains.
   - It turns worker auto-attach off. Otherwise TIDAL's new workers sat paused after reload and the renderer froze for about 2 minutes (`:376-390`).
   - It adds the CDP binding `__jamEvent`.
   - It registers `Page.addScriptToEvaluateOnNewDocument` (`evaluate_on_new_document`) with the matcher plus adapter source.
   - It reloads the page so the adapter runs before the app's own scripts.
   - It waits for a `Ready` event (10 s on the first try, 30 s on the retry; on timeout it reconnects and retries once, `:176-194`).
   - It checks `window.__ATTUNE_BRIDGE_V1__.version == 1`.
7. The reload has fallbacks. After 2 s with no navigation it reloads from inside the page with `location.reload()`, because TIDAL 2.48 ignored `Page.reload` after a while (`:541-573`). It also auto-dismisses "Leave site?" dialogs (YouTube Music).
8. After attach it calls `settle` (`:220`), which waits for the app to restore itself, then pauses it.
   - TIDAL's adapter also rewrites `localStorage` `_TIDAL_*playerState.currentlyPlaying=false` at document start. Without that, TIDAL's resume-after-reload played loudly at full volume before the native player applied the user's volume (`tidal.js:62-82`).

Calls into the page:

- `Runtime.evaluate` with `awaitPromise`, `returnByValue` and `userGesture:true` (`:640-646`). The user-gesture flag is there so browsers allow playback.
- Methods are called as `window.__ATTUNE_BRIDGE_V1__.*`. Errors come back as an envelope `{ok, error, code, details}`. The code `trackUnavailable` maps to a typed Rust error.

Liveness:

- `watch_client` polls the debug port every 2 s. Two misses in a row emit `BridgeEvent::Closed` (`:112-116`, `:1062`).
- Port probes use a 250 ms connect timeout, because a closed port took 2.0 s to fail on Windows (`:1043-1048`).

Microsoft Store builds:

- They are detected and refused: the exe is under `WindowsApps`, or a launch alias exists in `%LOCALAPPDATA%\Microsoft\WindowsApps` (`detect.rs:86-96`).
- The message is "isn't supported yet... Install it from the website instead". The code comment says "hasn't been tested".
- Apple Music's Store app is native WinUI with no CDP, so Attune uses music.apple.com in a browser instead (`providers.rs:228`).

Browser-based providers:

- Attune launches Edge, Chrome or Brave (first found) with `--user-data-dir=%LOCALAPPDATA%\Attune\<X>Profile`, `--remote-debugging-port`, `--autoplay-policy=no-user-gesture-required` and `--app=<url>`.
- It uses a separate sign-in window launched without the debug port, because Google blocks sign-in in debugged browsers (`:1016-1028`).
- It spawns with `CREATE_BREAKAWAY_FROM_JOB`, falling back to PowerShell `Shell.Application.ShellExecute`. A browser inside cargo's job object could play no media (`:940-1003`).

Spotify docs note (`PROVIDER_ADAPTERS.md`, near line 460): the debug-port flag needs the `=` form. With a space Spotify ignores it silently.

### Adapters: Spotify (`core/src/adapters/spotify.js`, verified against Spotify 1.3.8)

The header comment of the adapters calls them "private... may change between releases" (`spotify.js:1-8`). Each dependency is feature-checked before use.

Finding the objects:

- `findPlatform()` (`:90-109`) walks React fibers (`__reactFiber*`) on every DOM element, up through `.return`.
- It looks for `memoizedProps.platform.getRegistry` (Spicetify-style), with a fallback to a bare `props.playerAPI`.
- `getService(name)` iterates `registry._map`, matching `Symbol.description`. Services used: `PlayerAPI` (required), `SettingsAPI`, `GraphQLLoader`.
- `contextPlayer = player._contextPlayer` (`:1819`), which is a private underscore property.

Observe:

- It subscribes to `PlayerAPI.getEvents()` for `update` and `queue_update` (`:605-640`), debounced 150 ms.
- It polls nothing. A hidden page's timers run at 1 Hz, so it reacts to events (`:594-603`).
- State comes from `player.getState()`.
- The full queue comes from `player._queue.getInternalQueue()` (`nextTracks`, `prevTracks`, `queueRevision`, `:411`). The state itself is capped at 50 next items.

Control:

- Pause and resume use `PlayerAPI.pause/resume`, and `seekTo`. Spotify refuses pause-when-paused (`not_paused`), so the adapter only asks for real changes.
- Starting a track uses `contextPlayer.play({preparePlayRequest:{context:{uri,url:"context://"+uri}, options:{initiallyPaused, seekTo:{value:BigInt(ms)}}, playOrigin}})` (`:793-806`). This loads at a position, paused or playing, in one call. `PlayerAPI.play` drops "start paused".
- Next uses `skipToNext`. Repeat and shuffle use `setRepeat` and `setShuffle`.
- Unloading uses `contextPlayer.stop({})`.

Search:

- It uses Spotify's own persisted-GraphQL `searchTracks` through `GraphQLLoader` (`:260-340`).
- The sha256 query hash is scraped at runtime from `window.__webpack_modules__` source (regex `"searchTracks","query","<64hex>"`). The fallback is `/xpui-routes-search.js`, then a hardcoded 1.3.8 hash (`:30-31`).
- Concurrency is 4 and the timeout 12 s.

Queue:

- Writes go through `contextPlayer.setQueue({nextTracks, prevTracks, queueRevision})`. This is a whole-queue write against a revision, retried up to 4 times (`:816-935`).
- Hard limit: 80 queued songs (verified live: a write of 91 showed 80 and timed out). The rest wait in an `overflow` list, refilled when fewer than 60 remain (`:33-37`).

Identifiers and artwork:

- The player has no ISRC, so Spotify tracks always carry `isrc: null` (`:229`).
- Spotify search does understand `isrc:XXXX`. That is how it resolves incoming ISRCs (`:344-350`).
- Track ID is the `spotify:track:` URI.
- Covers: `image_url` metadata or `spotify:image:<id>` mapped to `https://i.scdn.co/image/<id>` (`:210-215`).

Ads:

- `isAdPlaying()` checks `item.type==="ad"` or a `spotify:ad:` URI (`:196-204`).
- On an ad the adapter emits `Interruption{active:true, reason:"advertisement"}`. The runtime steps out of the session and rejoins afterwards (`runtime.rs:1620-1637`).
- The code comment says it was "read from code, not seen live: the test account has a subscription" (`:198-200`).

### Adapters: TIDAL (`core/src/adapters/tidal.js`, verified against TIDAL 2.48)

Finding the objects:

- It uses dynamic `import()` on every `.js` URL seen in `performance.getEntriesByType("resource")` plus a PerformanceObserver and `script[src]`, then scans the exports (`:86-125`).
- Redux store: it finds an exported function whose source contains the string "No global store set", calls it, and checks for `getState`, `dispatch` and `subscribe` (`:200-224`).
- Open-API client: an RTK Query object with `reducerPath==="tidalOpenPlatformApi"` and `endpoints.getTracks.initiate` (`:169-185`). It is optional.
- Player position: a tiny exported function whose source includes `.activePlayer?.getPosition()` (`:187-198`). It is optional.

Observe:

- It subscribes to `store.subscribe`, debounced 180 ms.
- It reads `playbackControls.{playbackState, desiredPlaybackState, mediaProduct}`, `playQueue.{elements, currentIndex, type}`, `content.mediaItems` and `session.countryCode`.
- "Playing" is derived carefully, because `desiredPlaybackState` can lie (`:741-760`).

Control:

- It dispatches TIDAL's action types directly:
  - `playbackControls/PLAY|PAUSE|SEEK` (seconds)`|SKIP_NEXT|TIME_UPDATE`
  - `playQueue/ADD_AT_INDEX|REMOVE_ELEMENT|MOVE_TRACK|APPEND_ELEMENTS|CLEAR_QUEUE|CLEAR_UPCOMING|RESET|MOVE_PREVIOUS|SET_REPEAT_MODE|ENABLE_SHUFFLE_MODE|DISABLE_SHUFFLE_MODE`
  - `content/FETCH_AND_PLAY_MEDIA_ITEM|LOAD_SINGLE_MEDIA_ITEM`
  - `search/SEARCH_FOR`
  - `settings/SET_AUTOPLAY`
  - `mix/LOAD_TRACK_LIST_FOR_MIX_ID`
- Queue edits are incremental, so the current song keeps playing, but only when `playQueue.type==="local"` (`:820-870`). Otherwise the adapter replaces the whole queue, which reloads the current track.
- The queue uses the element `uid` to carry the session entry ID, so IDs survive a bridge reload.

Search and identifiers:

- The preferred path is TIDAL's own open-platform client, riding the app's logged-in session (no Attune OAuth):
  - `getTracks` with `filter[isrc]` in batches of 20 (`ISRC_BATCH_SIZE`, `:420`).
  - `getSearchResults` with up to 6 parallel requests, about 400 ms each (`:589-640`).
- The fallback is the in-app `search/SEARCH_FOR`. Only one search can be in flight at a time, so they are serialized.
- ISRC comes from `item.isrc`.
- Cover: `https://resources.tidal.com/images/<uuid with / for ->/<size>x<size>.jpg` (`:346-352`).
- Product ID is the track ID.

Ads: no TIDAL ad handling was found.

### Feedback-loop suppression

Three layers.

Adapter, time window plus counter:

- Spotify (`:573-592`, `:544-545`): an `applying` counter and `suppressLocalChangesUntil = now + 300 ms` (`REMOTE_CHANGE_SUPPRESSION_MS`).
  - While `applying>0` or inside the window, `emitLocalChanges` returns after `rebase()`.
  - `rebase()` resets the baseline snapshot to the current state, so the app's own echo is not diffed as a user action.
- TIDAL: same constant, 300 ms (`:39-44`), with `rebaseLocalChanges` (`:905-930`).
  - The older 1.2 s window "swallowed real song-end advances".
  - Store-change debounce is 180 ms.
- TIDAL also keeps `ownSeek` memory for 5 s (`OWN_SEEK_MEMORY_MS`) to recognize its own seeks (`:955-980`).
- Spotify applies remote changes through a serialized `applyChain` promise.

Runtime, expected-state matching:

- `on_local` drops any local operation for which `state::is_noop(mirror, op, server_now)` holds (`runtime.rs:2371-2375`). That means the echo "matches the session".
- It drops an insert of an entry the session already has (`:2382-2392`).
- It first translates the operation with `session_operation` and `reinsert_unavailable`, so entries the provider lacks do not make the echo mismatch.
- A song-end advance is accepted from anyone (`song_is_ending`, 5 s slack, `SONG_END_SLACK_MS`).
- Rejected local operations (not allowed or stale) trigger `resync`, and `refuse_local` undoes the change locally. The user is notified at most every 20 s (`REFUSAL_NOTICE_EVERY`).

Server dedupe: no-ops are acked with `applied:false`.

Other:

- No generation counters exist in the mirror and bridge layer, apart from the `defer_long_tail` deferral counter and the session sequence itself.
- The docs admit "suppression is still partly time-based... A user action in that window is lost" (`PROVIDER_ADAPTERS.md`, Spotify problem 6, TIDAL problem 5).

### Fragility

- TIDAL: very high. It depends on action-type strings, state shapes, source-text signatures of minified exports, the RTK `reducerPath`, and `playbackState` semantics that need many "verified live" workarounds.
- Spotify: high. It depends on private underscore members (`_contextPlayer`, `_queue`), GraphQL hash scraping and the 80-item cap.
- The Rust side has only a bridge version check (`BRIDGE_VERSION=1`) and "is this app version supported" error strings. No per-app-version gating or kill-switch was found.

## Track matching

`core/src/adapters/matcher.js` is shared by all adapters.

### Order of attempts (header `:1-20`, `spotify.js:341-362`, `tidal.js:519-545`)

1. A known ID for this service. That is the queuer's own `providerTrackId` when `track.provider===service`, or an ID another listener found (`ids[service]`, via `tracks.found`). `knownId` is at `:490`.
2. ISRC lookup where the service supports it (TIDAL open API, Spotify `isrc:` query). `pickByIsrc` is at `:395`. It still requires a name or artist agreement, and a length difference of 4 s or less.
3. Text search, `searchText` (`:424`). It runs up to 3 query strings, stops at score 85 or more, and otherwise ranks all candidates together. The queries are:
   - title name plus version plus first artist
   - cleaned title plus first artist
   - cleaned title plus two artists

### Constants

- `MAX_LENGTH_DIFFERENCE_MS = 4000`: any candidate over 4 s off in length is rejected outright (`score` returns null).
- `ACCEPT_SCORE = 60`.
- `CONFIDENT_SCORE = 85`.

### Scoring (`score`, `:241-300`)

| Component | Points |
|---|---|
| Title name equal | +40 |
| Title name near (Dice on words >= 0.8, at least 3 words) | +25 |
| Anything else | rejected |
| Video-title-as-song equal | +5 |
| Subtitle mismatch | -2 or -3 |
| Any artist overlap | +30 |
| Same main artist | +5 |
| Cross-script artist names, length within 2 s | +20 |
| Length within 2.5 s | +15 |
| Length within 4 s | +8 |
| Album equal (after stripping "Deluxe Edition" etc.) | +6 |
| ISRC equal | +100 |
| ISRC different | -20 |

Title and artist comparison:

- Title text is NFKD-normalized, with accents, apostrophes and punctuation stripped and `&` mapped to "and".
- "Pt./Part/Vol." and Roman numerals are unified.
- Artist names split on `, & and x with feat ft`.
- Artist matching ignores "The", and accepts "X and ..." or "X with ..." when X is 4+ characters.

### Version markers (`parseTitle`, `:134-185`)

- Bracketed groups, " - " suffixes and "feat." are parsed out.
- Each group is classified:
  - Video tags such as "Official Video" or "Lyric Video" are ignored.
  - `NEUTRAL` groups are ignored. These are "Remaster(ed) [year]", "Radio Edit", "Single/Album Version", "Original Mix", "Mono/Stereo", "Explicit/Clean", "Deluxe" and "Bonus Track".
  - `VERSION_WORDS` groups, such as remix, live, acoustic, instrumental, karaoke, cover, sped/slowed/reverb, nightcore, demo, edit, version, session and flip, become `versions`.
- `compareVersions` (`:195-210`) returns null (a different recording) unless the version lists have the same length and, per slot, the same keyword set and similarity >= 0.6.
  - "Live" and "Live at Wembley" can match with -5.
  - "Remix" and "Krono Remix" never match.
  - A "(Live)" song never matches the original, and vice versa.

### Extras

- `songForVideo` swaps a YouTube music video for its audio song.
- Artist-name aliases are fetched in other languages (ja, zh-TW, ko, ru...) when scripts differ.
- A symbol-only title such as "." is kept as written.

### On failure (`TrackLookupError`, `trackUnavailable`)

- The adapter throws a coded error with `entryIds`. The queue still loads for the other entries.
- The client reports its complete unavailable set (`participant.setUnavailable`).
- The server-side coordinator skips a current entry that no listener can play (advance to the next playable entry, or pause).
- A client that is waiting on an unplayable song moves the session on itself after 5 s overdue, retrying every 10 s (`runtime.rs:89-91`, `:1770-1840`).
- The test corpus is `core/tests/corpus/youtube-music-search.json`.

## Clock and sync

### Clock offset (`network/client.rs:75-150`)

- It is not 4-timestamp NTP. It uses 3 timestamps: client send `t0`, server stamp `ts`, client receive `t1`. `offset = ts - (t0 + rtt/2)`, assuming symmetric delay (`ClockEstimate::from_probe`).
- It sends 5 probes at connect, 1 s apart (`CLOCK_PROBES_AT_START=5`, `CLOCK_PROBE_SPACING=1s`), then one per ping interval (30 s).
- It keeps the last 8 samples (`CLOCK_SAMPLES=8`) and picks the minimum-RTT sample, not a median. Samples with RTT over 5000 ms are ignored.
- All timestamps are wall-clock `SystemTime` ms.

### Starting playback

- There is no scheduled start at time T and no load-paused-then-play-at-T.
- A remote operation is applied immediately. The runtime shifts target positions forward by in-transit time `server_now - acceptedAtMs`, capped at 10 s (`MAX_CATCH_UP_MS`, `shift_position` at `runtime.rs:145-190`, used in `follow` at `:2144`).
- The adapter then adds its own elapsed time from call to ready (`Date.now() - calledAt`, `spotify.js:774-780`, `:969`; `tidal.js:1208-1217`).
- Spotify loads in one play request with `seekTo` and `initiallyPaused`.
- TIDAL loads the media item, then a "hold" loop (`startLoadedTrack`) repeatedly seeks, plays and verifies until stable.
  - Stability is 500 ms (1000 ms paused), with a 5 s timeout and 100 ms retry.
  - The tolerance is 1000 ms, and it is also applied to the player and the store separately.
- Local submits also advance the position by `clock().one_way_ms()` (rtt/2) (`submit_local`, `:2477-2483`).

### Drift correction (`runtime.rs:100-134`, `check_drift` at `:902-986`)

- It checks every 1 s (`DRIFT_CHECK_EVERY`).
- Tolerance is 2000 ms (`DRIFT_TOLERANCE_MS`). The drift must be seen for 3 consecutive readings (`DRIFT_READINGS`) before it is shown or acted on.
- Correction is a seek only, not rate adjustment or pause-wait. It happens only once the app is playing on (position moved >= 80 % of elapsed, `PLAYING_ON_SHARE=0.8`), at most every 5 s (`CATCH_UP_EVERY`) and 3 times per song (`MAX_CATCH_UPS_PER_SONG`).
  - The comment says seeking a slow connection repeatedly only makes it buffer more.
- After a pause, a paused provider is re-seeked to the session's paused position if off by more than 250 ms (`PAUSE_ALIGN_TOLERANCE_MS`, `align_paused_position`). The reason is that setPlaying carries no position, so each pause left apps 0.1 to 0.3 s apart.
- Snapshot reload is skipped if the provider already matches within 1500 ms (`state::POSITION_TOLERANCE_MS`, `provider_matches` at `:1680-1695`).
- A stopped-but-should-be-playing provider is restarted (`restart_if_stopped`).
- A `listening_offset_ms` setting exists (0 to 1000 ms, `settings.rs:29`). It was found only in settings and log code, with no use in `core/` or `commands/`, so it appears unwired. This is low confidence, since only the identifier was searched for.

### Provider command latency

- There is no measured per-command latency. Latency is only compensated by elapsed-time tracking inside the adapter (`calledAt`) and the in-transit shift above.
- The adapters use the app's own state events to wait for confirmation (`waitFor`, 5 s `CHANGE_TIMEOUT_MS` on Spotify).

## Invitations and admission

### Reconnect, client (`client.rs:150-185`, `:1176-1245`)

- WebSocket ping every 30 s. The connection counts as lost after 2 intervals without traffic.
- Reconnect backoff doubles from 500 ms to a 10 s cap, with up to 20 % jitter.
- It rejoins with the same `clientId` (a UUID per app run) plus `rejoinSecret`.
- Requests made offline fail immediately; nothing is queued.
- After rejoin the server snapshot wins (`SessionEvent::Rejoined`). If the user had stepped out they stay stepped out; otherwise the runtime moves to Resyncing and applies the snapshot.
- `InvalidCredentials` on reconnect means the session ended.

### Reconnect, server

- The seat is kept for 60 s (`reconnect_grace`, `ATTUNE_RECONNECT_GRACE_SECS`) with `connected:false`.
- A rejoin replaces the old connection.
- A slow consumer whose bounded queue fills is dropped to "disconnected" (`hub.rs:425-452`).
- After an app restart, `rejoin.json` stores the seat (including the rejoin secret). The UI offers rejoin only if the session still exists, checked with `session.check` (`commands/session.rs:230-250`).

### Codes

- Format: 4 letters from `ABCDEFGHJKLMNPQRSTUVWXYZ` (24 letters, no I or O). That is 24^4 = 331,776 codes, about 18.3 bits (`messages.rs:33-35`).
- Generation is rejection-sampled from UUIDv4 bytes (`hub.rs:61-74`). The code is also the session ID.
- Normalization: trim and uppercase.
- There is no expiry other than session lifetime. A session ends when its last participant leaves or its grace expires, and sessions are lost on server restart (`server/src/lib.rs:13-15`).
- Brute force is limited by a per-IP token bucket on failed joins only: 10 per minute, burst 10 (`limiter.rs`). A wrong rejoin secret and an unknown code give the same error.
- `session.check` also counts as a failed attempt when the code is unknown.
- The rejoin secret is two UUIDv4s concatenated as hex (`hub.rs:54`). The constant-time comparison is at `coordinator.rs:162`.

### Authentication

- None at the user level. Anyone can create a session.
- Joining needs only the code, plus the rejoin secret when the clientId already holds a seat.
- Identity is a client-chosen `clientId` and display name.
- Display names are limited to 32 chars and ids to 64 bytes.

### Deep link

- Scheme `attune://join/<CODE>` (`links.rs:9-27`, `tauri.conf.json` `plugins.deep-link.desktop.schemes=["attune"]`).
- Handling goes through `tauri-plugin-single-instance` with the `deep-link` feature. A second launch passes argv to the running copy.
- The code is stored in `PendingJoin` until the page calls `take_join_link`, and is also emitted as a `join-link` event.
- Discord: the presence has a "Listen along" button (`discord/*`, commit `474dd25`). How it builds the link was not traced.

## Desktop shell and packaging

### Versions

`src-tauri/Cargo.toml`:

- `tauri = "2"` with features `image-png`, `tray-icon`
- `tauri-plugin-opener "2"`
- `tauri-plugin-single-instance "2.5.5"` with `deep-link`
- `tauri-plugin-deep-link "2.6.3"`
- `tauri-plugin-autostart "2.7.0"`
- `tauri-plugin-updater "2"`
- `tauri-plugin-notification "2"`
- `tauri-build "2"`
- `windows-sys 0.61`, `windows-registry 0.6`

Resolved in `Cargo.lock`:

| Crate | Version |
|---|---|
| tauri | 2.12.1 |
| tauri-plugin-single-instance | 2.5.5 |
| tauri-plugin-deep-link | 2.6.3 |
| tauri-plugin-updater | 2.14.1 |
| tauri-plugin-autostart | 2.7.0 |
| tauri-plugin-opener | 2.7.0 |
| tauri-plugin-notification | 2.8.1 |
| chromiumoxide | 0.9.1 |
| sysinfo | 0.36.1 |
| axum | 0.8.9 |
| tokio-tungstenite | 0.28.0 (client) and 0.29.0 (also in the lock) |

- App version is 0.1.15 and the bundle identifier is `com.lilypad.attune`.
- The frontend uses Svelte 5, Vite 7 and `@tauri-apps/api` ^2.12.4.

### Main window (`tauri.conf.json:9-27`)

- Fixed 380 px wide (min and max). Height ranges from 96 to 640 px (collapsing).
- `decorations:false`, `resizable:false`, `shadow:true`, `visible:false` at start, `backgroundColor:#111215`, `center:true`.
- It is not transparent. An acrylic option was added and then removed (commits `90dd697`, `45ff10a`).
- Dragging uses `start-dragging` permissions.
- Always-on-top "pin" is available (`set_always_on_top`).

### Overlay window (`notify/overlay.rs:113-128`)

- `transparent`, `decorations(false)`, `always_on_top`, `skip_taskbar`, `focusable(false)`, and `set_ignore_cursor_events(true)` (click-through).
- It shows in-session activity over games.
- Its capability file allows only `event:allow-listen/unlisten`. The invoke handler also rejects every command except `overlay_ready` from any window not labeled "main" (`lib.rs`, near lines 110-118), because app commands are not covered by capabilities.

### Tray (`tray.rs`, `window.rs`)

- The icon is a generated cat face with a status dot, recolored for light or dark taskbar (registry read, `theme.rs`).
- Menu items: "Show Attune", "Step out", "Leave the session", "Quit". Left click toggles the window, with a 300 ms focus grace so the click does not instantly re-hide it.
- Close (X) hides to tray (`CloseRequested`, `prevent_close`).
- Autostart passes `--hidden`.

### Single instance and deep link

- The single-instance plugin is registered first (`lib.rs`).
- Deep-link `on_open_url` plus argv handling go through `links::handle`.

### Updater

- The Tauri updater plugin checks `https://github.com/curlily/Attune/releases/latest/download/latest.json`.
- It is verified with a minisign public key embedded in the config.
- `bundle.createUpdaterArtifacts:true`.
- Windows install mode is `passive`, with an NSIS target, `installMode: currentUser`.
- Flow (`updates.rs`): a launch-time check is skipped in debug builds and for a user-skipped version. Nothing downloads until the user chooses. `download_and_install` emits progress, then `app.restart()`.

### CSP (`tauri.conf.json:33`)

`default-src 'self'; img-src 'self' data: https://resources.tidal.com https://i.scdn.co https://lh3.googleusercontent.com https://i.ytimg.com https://yt3.ggpht.com https://yt3.googleusercontent.com; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost ws://localhost:1420`.

The WebSocket to the relay is in Rust, not the webview.

### Capabilities

- `default.json` (window `main`): `core:default`, `opener:default` and several window permissions (set-size, set-min-size, set-max-size, hide, start-dragging, start-resize-dragging, set-resizable, set-background-color, set-focus, webview set-background-color).
- Autostart, updater and notification permissions are not listed there. Those plugins are driven from Rust commands.

### Logging

A log is saved from Settings. It scrubs Discord activity and server URLs (`log.rs`).

### Operating systems

- The app is effectively Windows-only.
  - `taskkill` is called unconditionally (`bridge_controller.rs:1121`).
  - The executable paths use `%APPDATA%` and `%LOCALAPPDATA%` (`providers.rs`).
  - The NSIS bundle is the only target.
  - The tray theme comes from the Windows registry.
  - The overlay monitor, DPI and fullscreen checks use `windows-sys`.
- `cfg` sites:
  - `#[cfg(windows)]` / `not(windows)`: `bridge_controller.rs:950/1005` (job-breakaway launch), `notify/screen.rs:68/243/246/275`, `theme.rs:18/26/48/57`.
  - `#[cfg(windows)]` / `#[cfg(unix)]`: `discord/ipc.rs:107/120` (named pipe vs unix socket).
  - `cfg!(debug_assertions)`: `updates.rs:59`.
- There is no `target_os = "macos"` or `"linux"` code. Linux and macOS are stubs: autostart uses `MacosLauncher::LaunchAgent` and the theme code falls back to dark ("Follow Windows' light or dark mode; dark on Linux", commit `4da4775`). Nothing was evidenced as working on those platforms.

## Tests

### Rust

A static count gives about 242 `#[test]` and `#[tokio::test]` markers:

| Area | Count |
|---|---|
| `protocol/tests/coordinator.rs` | 51 |
| `core/tests/session_runtime.rs` | 47 |
| `protocol/tests/state.rs` | 44 |
| `core/tests/session_client.rs` | 19 |
| `server/tests/e2e.rs` | 13 |
| `protocol/tests/messages.rs` | 9 |
| Unit tests inside `src-tauri/src` | about 40 |
| Unit tests inside `core/src` | 23 (`bridge_controller.rs` 5, `detect.rs` 1, `client.rs` 7, `activity.rs` 5, `runtime.rs` 2, `status.rs` 3) |
| `server/src/limiter.rs` | 1 |

The executed run on the development machine (see the build section) covered the three crates other than `src-tauri` and passed 207 tests.

Coverage:

- coordinator rules, state transitions and wire format
- the runtime against a mock bridge and mock relay (`core/tests/support/mod.rs`, 356 lines)
- the real relay end to end
- clock estimation and reconnect delay
- deep-link parsing
- tray icon pixels
- settings
- Discord activity

### Node

`node --test` was counted statically at about 150 tests (matcher 15, Spotify 34, TIDAL 36, YouTube Music 41, Apple Music 24). The executed run on the development machine reported 262 tests, all passing.

- The adapters are loaded into a `node:vm` context against hand-built mock models of each player, which encode behaviour "as observed live".
- The matcher has a recorded search corpus.
- `npm test` also runs `node --check` on all five JS files.

### Examples (`core/examples/`)

- `detect`: prints what is installed and running.
- `live`: daemon plus CLI harness. It attaches to a real provider and sends operations, `state`, `events` and partial or missing-current tests.
- `live_session`: creates a session through `SessionRuntime` on a real provider. A scripted headless participant makes changes and the provider state is printed after each step.
- `live_pair`: a multi-provider daemon (spotify, youtube, apple, tidal) that logs every operation and status with timestamps, and has `eval` and `stepout` commands.
- `remote_check`: smoke test against a deployed relay with two clients. It checks create and join, an operation round trip with latency, the skip-unplayable rule, and leave.
- `events`, `playstate`: small helpers.

## Limitations

Detection and attach:

- Store builds are unsupported (`detect.rs:86`).
- Attach always force-kills a normally launched app, so audio is interrupted once.
- The reload-on-attach is flaky. Comments describe the `Page.reload` being ignored, the worker auto-attach freeze, and the "reconnect and retry once" path.

Fragility:

- Everything is private and version-pinned: Spotify 1.3.8 and TIDAL 2.48 are the "verified" versions.
- There is a hardcoded fallback GraphQL hash.
- Spotify:
  - No ISRC.
  - 80-item queue cap.
  - Shuffle never reorders queued songs.
  - Ads were never seen live.
  - Podcasts and local files are not handled.
  - Spotify Connect and other-device changes are untested.
  - Resumes run 0.3 to 0.9 s ahead.
  - After the queue ends, a remote insert reloads the finished song.
  - An intermittent hang of about 20 s ("did not show the new queue") was seen once.
- TIDAL:
  - A paused join can be heard from 0 for a moment because the player sometimes loads twice, for reasons unknown.
  - A remote Next while hidden is slow, with a hold up to 6 s.
  - Several edits replace the whole queue and restart the current track.
  - Casting and `cloudV2` are untested.
  - A full subscription at over 30 s was not tested.
  - A hidden window's timers run at 1 Hz, so waits are store-event driven rather than polled.
- Time-window suppression can swallow a real user action inside 300 ms (documented as open).
- The 2 s drift tolerance is above the human-audible sync threshold. Drift correction is seek-only.

Rejoin and session semantics:

- Sessions die on relay restart.
- Codes have 18 bits of entropy with rate limiting only, and there is no join auth, TTL or room password.
- `PROVIDER_ADAPTERS.md` has per-provider "Open problems" sections that expand on these.

TODO markers: a search for TODO or FIXME in `core`, `protocol`, `server`, `src-tauri` and `src` found none. The limitations are in prose comments and the docs instead.

## Lessons Orca takes

The lessons below are judged from Attune's code comments and from `git log --format='%h %cs %s'`.

1. **CDP attach is brittle, so build the fallbacks in from day one.** (Orca does not use CDP; the lesson applies to any attach path.)
   - Reload fallbacks: ignored `Page.reload` (fix: `location.reload()` inside the page after 2 s), worker auto-attach freezing the renderer, and a retry-once on the Ready timeout.
   - The "Leave site?" dialog.
   - Do not restart an app whose debug port is open but whose page is mid-reload.
   - Probe ports with a short connect timeout (Windows needs 250 ms against a 2 s default).
   - Commits: `d522832`, `ce95189`, `7978726`.
2. **Suppress the audible side effects of attaching.**
   - The attach reload triggers TIDAL's auto-resume at full volume. Fix: rewrite the saved `currentlyPlaying` flag before the app's scripts run, then settle and pause.
   - Commits: `f6d2fd2` ("keep TIDAL from blasting on connect"), `db4dfef`.
3. **Discovery by semantic signature, not by minified name.**
   - Spotify: React fiber props plus a service registry, and a GraphQL hash scraped from webpack module source.
   - TIDAL: a function whose source contains "No global store set" and an RTK `reducerPath`.
   - Add a version and bridge handshake and fail soft. Commits: `12b7765` and `034fbb0` (both rework adapters from live analysis), `b061b15`.
4. **Hidden-window timer throttling is real.** Page timers run at 1 Hz when the window is hidden and silent (a 25 ms timeout took 1000 ms). Wait on app events or store subscriptions, not timers (`1d5ac80`, `8c0a218`, `5d891ad`).
5. **Echo suppression needs more than a time window.**
   - Layers: an `applying` counter, a rebase of the baseline after the remote change settles, expected-state matching in the core (`is_noop`) and server-side dedupe.
   - A 1.2 s window ate real song-end advances, so Attune settled on 300 ms plus matching.
   - Even so, the docs still list the window as a known hole. Commits: `30b699d`, `5b94830`, `cc91bee`.
6. **Position is stamped with a capture time and extrapolated, never "current position".**
   - Apply a remote change with delivery time (accept time vs now, capped at 10 s) plus adapter elapsed time.
   - `setPlaying` carries no position, so re-align after pauses (0.1 to 0.3 s drift per pause cycle, `17f8b1f`). A play or pause command in Orca's own protocol needs to carry a position.
   - Drift detection needs readings in a row and a catch-up budget, otherwise a buffering client is seeked repeatedly (`ffe4122`).
   - Spotify's whole load-at-position-paused is one internal call. TIDAL needs a verify-and-hold loop.
   - Spotify resumes 0.3 to 0.9 s ahead, so a resume needs a position correction.
7. **Do not use wall-clock-only time, and pick a better clock estimate.** Attune uses wall-clock `SystemTime` for everything, with 3-timestamp minimum-RTT sampling. The 2 s tolerance hides its error. An independent design can use the full 4-timestamp NTP exchange and a monotonic clock.
8. **The queue is a many-fix area.**
   - The queue is current-first with no history.
   - Spotify's queue is capped at 80 and written whole against a revision. Items past the cap go in an overflow list.
   - Playlists "run on past" the session queue.
   - A queue ending leaves apps on another track.
   - Autoplay and shuffle must be switched off for the session and restored afterwards.
   - Entry IDs must be stable per occurrence, because the app reuses its own `uid`s.
   - Commits: `4377c2a`, `25dbe3a`, `c667321`, `c9e0d3e`.
9. **Matching took many iterations.** The sequence of matching commits (`07dca35`, `d74c447`, `bdb89bc`, `734a9e0`, `c056282`, `bdee19f`) shows that a single "title+artist" key fails.
   - What worked: share each service's found ID back to the session (`tracks.found`).
   - Fixes along the way: length as a hard gate (a music-video intro made a track 263 s vs 202 s), version words, remaster tags, band credits and cross-script names.
   - Spotify cannot expose ISRC from the player, so ISRC lookup helps in one direction only.
   - The thresholds (length gate 4000 ms, accept score 60, confident score 85, and the scoring table above) are worth testing as a starting point for Orca's own matcher, against Orca's own corpus.
10. **Per-track failure must not fail the queue.**
    - "Skip tracks a provider cannot find" came very early (`07dca35`).
    - The server-side "skip what nobody can play" came right after (`4c498ad`), followed by "move past songs nobody playing can end" (`d84af46`).
11. **Ads and interruptions need a step-out and rejoin path.** Added late (`0c933bc`) and still unverified live.
12. **Session protocol decisions that paid off.**
    - Sequence plus snapshot-on-gap.
    - Absolute, idempotent operations (not provider actions).
    - Server-stamped `acceptedAtMs`.
    - Per-operation `baseSequence`, with only structure-replacing edits staleness-checked.
    - Rejoin secret plus `clientId` seats with a grace period.
    - A feature negotiation list in the handshake.
    - Protocol 2 added `queue.replace.playback` because a resumed playlist position was lost (`9ceecc6`).
13. **Environment gotchas.**
    - A child process inside cargo's or Tauri dev's Windows job object plays no media, so spawn with breakaway or use ShellExecute (`bd995d9`).
    - Single-instance plus deep links must pass argv to the running copy and queue the code until the page is listening.
    - Windows Text-size scaling broke the fixed window size (`132e920`).
    - `TCP_NODELAY` matters: Nagle added 25 to 55 ms.
    - Spotify ignores `--remote-debugging-port <n>` written with a space; the `=` form is required.
14. **What Attune skipped that Orca's design can do better.**
    - No P2P and no scheduled-start sync.
    - No auth and no short-lived invites. An 18-bit code with per-IP failed-join throttling is the only guard.
    - Sessions are RAM-only.
    - The relay is a trusted party that sees listening data.
    - Whether the "listening offset" setting is applied is unclear (see the clock and sync section).

## Where Orca differs

- (a) Host-authoritative peer to peer: the Pod creator's app owns session state, queue, timeline and clock, and no central server does.
- (b) Exactly two participants. Attune allows up to 16 per session.
- (c) Provider control only through published interfaces (system media controls, registered link schemes, official web APIs), never client injection or remote debugging.
- (d) Four-timestamp clock exchange and a drift controller with hysteresis instead of a fixed 2000 ms tolerance.
- (e) Six-character invitation codes from an unambiguous alphabet plus high-entropy link tokens. Attune uses 4 letters (18.3 bits).

<!-- <wtl> project: orca | file: docs/decisions/0011-the-players-own-controls.md | author: watchthelight </wtl> -->
# 0011: Orca presses the players' own controls

- Status: accepted
- Date: 2026-12-13
- Gate: G2
- Extends: [0007](0007-attach-to-the-players.md), [0009](0009-the-players-own-catalogs.md)
- Changes: [0002](0002-published-interfaces-only.md), for a player Orca started with its port

## Context

Since 0002, Orca plays, pauses and seeks through the Windows media controls and sets a player's
volume in the Windows mixer. Both work and are measured, with known faults:

- A seek through the media controls right after a track change can be accepted and lost, so Orca
  reads the position back and repeats it (`seek_confirmed` in `crates/players/src/win/player.rs`).
- The mixer level is a second volume on top of the player's own slider. TIDAL 2.48 writes its own
  level into the mixer at every track load, so a level set from outside does not hold, and Orca
  had to watch over it for two seconds after each load.
- The listener sees one volume in the player and another in Orca.

0007 and 0009 already run script in a player's page through its debugging port, to load a track
and to search. Decision 0009 left the controls where they were. The owner then asked for them to
move too. Asked whether play, pause, seek and volume should go through the players' own pages,
he answered on 2026-12-13: "3: move them."

## Decision

For a player Orca started with its debugging port, Orca presses the player's own controls through
its page: play, pause, seek and the volume slider. The media controls and the mixer stay behind
them and take over for a press the page cannot do.

What the two scripts do, `crates/players/src/attach/tidal-control.js` and `spotify-control.js`.
Each knows five requests and nothing else: `play`, `pause`, `seek`, `volume` and `level`.

- TIDAL: one action to the app's own store, the one its play button, seek bar or volume slider
  hands it (`playbackControls/PLAY`, `PAUSE`, `SEEK`, `SET_VOLUME`). `level` reads the store's
  volume.
- Spotify: a call to the app's player and playback services, the ones its own buttons and slider
  call (`resume`, `pause`, `seekTo`, `setVolume`, `getVolume`).
- Each script reads whether the app holds a track and its volume. TIDAL's also reads whether it
  plays on this computer, and Spotify's whether it is paused and whether an advertisement plays,
  which it leaves alone. Nothing else is read. No cookie, token or account detail is read, and no request goes to
  a service: these are presses inside the app.
- A script that finds the app in a shape it does not know answers with a reason and does nothing.
  A throw inside the app is caught and answered the same way.

How the program uses them (`by_page` in `crates/players/src/win/player.rs`):

- A press tries the page first. When the page answers with a reason, is slow, or holds no track,
  that one press goes through the media controls or the mixer, and the next press asks the page
  again.
- When the port refuses the connection (the player runs without it), the page is left alone for
  15 seconds and every press in that time goes the Windows way. A track load or a press that the
  page does clears that at once (`PageGate` in `crates/players/src/win/watch.rs`).
- A seek through the page is read back like any other. Only a repeat of a lost seek goes through
  the media controls.
- Volume moves go to the page one at a time, and each sends the newest level when its turn comes,
  so a fast drag ends where the listener let go (`VolumeTurn`).
- When the page has taken over the volume, the mixer level is left as it is. Raising it could make
  the player louder at once. A level that an earlier Orca wrote into the mixer therefore still
  scales the player until the listener moves it in the Windows mixer.

The limits of 0007 and 0009 hold: no audio is read, DRM, sign-in, subscription and
advertisements are left alone, and the port is opened by Orca on the loopback address only.

## Consequences

- One volume: the slider in Orca moves the player's own slider, and TIDAL's level at a track load
  no longer fights Orca's.
- A press through the page is faster than through the media controls. Measured once on each
  player on 2026-12-13 with `cargo run -p orca-players --example live -- press <provider>`
  (TIDAL 2.48.0, Spotify 1.3.13): play answered in 7 ms (Spotify) and 17 ms (TIDAL), a seek while
  playing in 41 and 63 ms, pause in 6 and 13 ms, and each volume move read back as set. Those are
  the times until the page answered. The media controls showed the new state 174 to 659 ms after
  the press.
- That run was heard in the room although both players read as muted in the Windows mixer on the
  default device. Why is not known. The `press` example now sets the player's own volume to 0
  through the page first and stops before anything plays unless 0 reads back, and
  `scripts/probes/app-audio.ps1 -AllDevices` mutes a player's sessions on every playback device.
  No run of the controls since this change has been made: the change is checked by unit tests
  only, and a live run needs the owner's word.
- The scripts depend on more of the two pages than before: the names of TIDAL's playback actions
  and the shape of Spotify's services. A client update can break them without notice. The
  presses then go through the media controls and the mixer, as before this decision.
- A player Orca did not start has no port and runs on the media controls and the mixer alone, as
  under 0002.

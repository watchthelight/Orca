<!-- <wtl> project: orca | file: docs/design/local-mute.md | author: watchthelight </wtl> -->
# Mute on this computer

Asked for by the owner for 2.0: a way to step away from a Pod without stopping it for the
others, and to come back in time.

## What it does

The button left of the volume knob in the Pod's controls mutes the player on this computer.
It is a toggle (`aria-pressed`), its picture is the speaker crossed out while it holds, and its
title says which way the next press goes: "Mute on this computer only. The Pod keeps playing
for everyone." or "Unmute. You hear the Pod where it is now."

The player is not paused and its own volume is not touched. The mute is the one the Windows
mixer keeps for each program's audio session (Core Audio, which decision 0002 allows), so the
player goes on playing on the Pod's timeline and the follower keeps it in time. Unmuted, the
sound is where the Pod is. Nothing about the mute goes to the host or the other guests:
`Command::Mute` is carried out by `Core::shared` on the side that asked, like the volume.

## How it holds

- A load mutes the player for a moment and then puts each session's mute back
  (`MuteGuard`). While the listener holds the player muted, `raw::restore_mute` and
  `raw::unmute` leave it muted, so a new track does not undo the mute.
- TIDAL opens its playing session (`TIDALPlayer.exe`) only once it plays, and a player can open
  a new session with a new track. While the mute holds, `keep_muted` looks at the player's
  sessions every 250 ms and mutes any that is not.
- With no session at all the mute is still held and covers the first one that appears. A
  failed Core Audio call lets go of the hold and the Pod shows the player's refusal.
- The mute comes off when the Pod ends for this side (`Core::shutdown`). A run that is ended
  before that leaves a note (`own-mute-<player>.txt` in the mute notes folder), and the next
  start takes the mute off, as it does for a load that was cut short.

## Limits

- The view shows the mute Orca holds, not the mixer's own state. A mute set in the Windows
  mixer by hand is not shown, and Unmute in Orca takes it off too.
- Tested with the simulated player (`a_mute_leaves_playback_and_volume_alone` in
  crates/players, `a_mute_is_this_computers_alone_and_the_music_stays_in_time` in
  crates/engine/tests/pod.rs: the muted guest stays within 150 ms of the host through a track
  change, and its player is unmuted after it leaves). Not tested with Spotify or TIDAL.

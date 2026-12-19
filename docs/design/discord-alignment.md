<!-- <wtl> project: orca | file: docs/design/discord-alignment.md | author: watchthelight </wtl> -->
# Automatic Discord alignment

The listener wants the musical beat under the syllable. A singer whose
player is 70 ms late will hear the beat 70 ms late even if Discord's
network path stays constant. That error is visible to Orca. Another
70 ms in a headset, microphone processor or the singer's response can
produce the same audible result without changing any reading Orca sees.
These are examples of the measurement limit.

## What the reference implementations can measure

| Reference | Observation | Use in Orca |
| --- | --- | --- |
| Snapcast [clock](https://github.com/snapcast/snapcast/blob/8425cd33efe14e5d38812b0426f683663f021d13/client/time_provider.cpp) and [stream](https://github.com/snapcast/snapcast/blob/8425cd33efe14e5d38812b0426f683663f021d13/client/stream.cpp) | Filters clock differences, resets old history and combines stream timestamps with the output buffer delay. Several windows of playback error inform sample rate correction. | Keep changes only when successive measurements agree. Discard alignment history across turns and timeline changes. Spotify gives Orca no sample clock or output buffer to steer. |
| [Shairport Sync](https://github.com/mikebrady/shairport-sync/blob/c2a9f9083eb19b905059eb72d1139e5546f11735/player.c) | Converts a frame timestamp into local play time and accounts for the audio backend's current buffered frames. | Separate a player's reported position from the instant sound leaves a speaker. The existing seek lead estimates command latency only. |
| [Syncplay](https://github.com/Syncplay/syncplay/blob/49e2a1bf36e5be1fc397c5bea14bed350609a9ed/syncplay/client.py) | Decides whether to seek or adjust speed according to the player and its capabilities. | Orca's shared player interface permits seeks. Use confirmation, cooldown and a correction budget because a seek can be audible. |
| WebRTC NetEQ [delay manager](https://github.com/webrtc-mirror/webrtc/blob/3710345e71ad3a7c1f4ed4efef152fd4fc24869a/modules/audio_coding/neteq/delay_manager.cc), [underrun optimizer](https://github.com/webrtc-mirror/webrtc/blob/3710345e71ad3a7c1f4ed4efef152fd4fc24869a/modules/audio_coding/neteq/underrun_optimizer.cc) and [buffer filter](https://github.com/webrtc-mirror/webrtc/blob/3710345e71ad3a7c1f4ed4efef152fd4fc24869a/modules/audio_coding/neteq/buffer_level_filter.cc) | Packet arrival history informs the target. The current buffer is filtered separately. | Use Discord's displayed actual buffer first and its preferred value as a fallback. Adding packet jitter again risks counting the same delay twice. Orca sees no packet stream for recreating NetEQ. |
| [WebRTC statistics](https://www.w3.org/TR/webrtc-stats/) and [RFC 7679](https://www.rfc-editor.org/rfc/rfc7679.html) | Buffer residence, target delay and device playout are distinct. A round trip can cross two different paths. | Half of each endpoint's round trip is an approximation. The Windows reader has displayed millisecond readings only. It has no paired capture and playout timestamps. |

These sources informed the design. Orca uses its own implementation and
adds no third-party runtime or audio capture. No Sonos device was measured.
Sample-accurate distributed speakers require control of when the same
timestamped sound is rendered. Here two music players and a separate
voice call render independently.

## Control loop

1. Estimate the Discord path with the [existing call model](discord-sync.md).
   Filter ping and playout separately. A second sample waits for a third
   to resolve a spike. The actual buffer takes priority over the preferred
   buffer. With several streams the largest observed buffer still stands
   in for the unidentified singer.
2. While a singer's player follows the Pod, compare its reported position
   with its target. Use only locked, playing reports for the current
   generation with a position timestamp at or after the timeline anchor.
   Discard leads outside +/-120 ms and clock uncertainty above 120 ms.
3. Collect three reports per singer, spaced at least 750 ms apart within
   five seconds. Take the median when at least two agree within 20 ms.
   A duet needs both estimates and uses their midpoint. The host sends
   the aggregate to opted-in listeners with protocol minor 11. A newer
   guest of a minor 10 host can still follow a solo by that host using
   its ordinary status. Unavailable measurements leave the call estimate.
4. Subtract the singer lead from the path estimate. A late singer
   increases listener delay. An early singer reduces it. Clamp the active
   target to 25 through 400 ms. Zero releases the follower. The saved
   playback offset remains separate. While listening, the controller
   checks sustained local error against a 40 ms threshold. Its normal
   rate limits and seek learning still apply.
5. The first alignment and switching between listening and singing are
   immediate. During listening, changes below 25 ms are ignored. After
   the first adjustment, changes are spaced at least 12 seconds apart
   and pass through the ordinary drift controller. Discard comparisons
   from the previous target so they cannot contaminate seek learning.

## Repeatable measurements

Run `cargo test --locked -p orca-session --test pod discord_ -- --nocapture`.
The simulator compares player positions against a specified 160 or 180 ms
music gap. Both runs use the same listener controller. The control run
withholds singer timing. Median is the integer midpoint of the middle
pair and p95 uses nearest rank. The measurements are absolute timing
errors in milliseconds.

| Test | Samples per run | Without singer reports, median / p95 / max | Automatic, median / p95 / max |
| --- | ---: | ---: | ---: |
| `discord_tracks_singers_ahead_and_behind_across_jitter_and_seek_costs` | 60 | 63 / 106 / 109 | 2 / 16 / 19 |
| `discord_handles_asymmetry_and_changing_seek_costs_without_constant_seeks` | 1200 | 119 / 214 / 244 | 38 / 86 / 108 |

The first test varies which side sings, player start time, seek cost and
network jitter. It takes one reading per case after 15 seconds. The second
uses 24 one-minute runs per configuration. Each samples the last 50 seconds
once per second. It alternates seek costs from 115 to 240 ms and varies
network direction and asymmetry. The highest command count was five in
one minute, including alignment. Repeated samples in a run are correlated.

Neither test models a real Discord voice path. A live comparison needs
two computers with the same revision, both host directions, wired and
wireless output, and a singer and listener comparing the same passages.
Keep the ping, buffer and player drift readings separate from the listener's
judgment. A listener report of late vocals with little reported drift is
evidence of a remaining gap even if the simulation passes.

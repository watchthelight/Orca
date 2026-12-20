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
   The host sends the stable lead to opted-in listeners with protocol minor 11. A newer
   guest of a minor 10 host can still follow a solo by that host using
   its ordinary status. Unavailable measurements leave the call estimate.
4. Subtract the singer lead from the path estimate. A late singer
   increases listener delay. An early singer reduces it. Clamp the active
   target to 25 through 2000 ms. Zero releases the follower. The saved
   playback offset remains separate. While listening, the controller
   checks sustained local error against a 40 ms threshold. Its normal
   rate limits and seek learning still apply.
5. The first alignment and switching between listening and singing are
   immediate. During listening, changes below 25 ms are ignored. After
   the first adjustment, changes are spaced at least 12 seconds apart.
   Changes larger than the 120 ms singer lead limit can reach the
   controller after three seconds. The usual seek budget still applies. Discard comparisons
   from the previous target so they cannot contaminate seek learning.

## Output timing

The singer's drift is relative to their own offset target. Recover the
time the singer is behind the Pod by subtracting that drift from their
manual offset. The listener computes the following in milliseconds.

```text
path = 40 + ceil((singer RTT + listener RTT) / 2)
receiver = listener buffer + Discord output - music output
requested = path + receiver + singer music output + singer manual offset - singer drift
local shift = clamp(requested, 25, 2000) + listener manual offset
```

Shared listener output cancels. Output terms include only the Bluetooth
allowances below. A microphone engine period cannot measure capture delay.
The listener adds their own manual offset exactly once in the follower.

The Windows reader checks active render sessions on all endpoints, including
a non-default Discord device. It matches the selected desktop program or
TIDAL helper. For an Edge player it needs the process tree Orca launched
and a matching process creation time. A browser already running at startup
may be unavailable. Multiple matching outputs give no unique route.
Orca checks the device's parent bus and the current engine format. Two
matching scans establish a route. A missing route clears its allowance.
Local estimates expire after nine seconds without an update.

| Source | What it can tell us |
| --- | --- |
| [BlueZ MediaTransport](https://github.com/bluez/bluez/blob/fc302ab6774cbf2ad20bd7a020bb0eff353863de/doc/org.bluez.MediaTransport.rst) | A remote device may report delay in tenths of a millisecond. Windows render sessions do not supply that BlueZ property. |
| [PipeWire transport delay](https://github.com/PipeWire/pipewire/blob/6c5a49dd148c47013a8943d0b5b7fa2773d022d3/spa/plugins/bluez5/bluez5-dbus.c) | PipeWire prefers reports and otherwise uses codec estimates. Orca borrows the conventional stereo estimate of 125 ms for a stereo A2DP sink and 20 ms for mono hands-free. Windows does not confirm the active codec here. Low-latency codecs, unified profiles and players that already compensate can make these estimates too large. Unknown profiles, including unidentified LE Audio routes, receive no extra allowance. |
| [Microsoft audio clock](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclock-getposition) and [Chromium render path](https://github.com/chromium/chromium/blob/dbf0f52bb82536c181267c39964ed26831e59e52/media/audio/win/audio_low_latency_output_win.cc) | The renderer can compare written frames and clock position. Orca does not own the Spotify or Discord streams. |
| [Engine period](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient-getdeviceperiod), [stream latency](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient-getstreamlatency) and [PortAudio WASAPI](https://github.com/PortAudio/portaudio/blob/628552cae0e9fefc3d035cc86ad93fa7574928cf/src/hostapi/wasapi/pa_win_wasapi.c) | A processing period describes scheduling. Maximum stream latency and buffering are stream-specific. A new stream would measure a different path. |
| [WaveRT hardware latency](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/ksproperty-rtaudio-hwlatency) and [Windows loopback](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) | The WaveRT query targets an allocated pin. Loopback can copy the engine mix before hardware. Neither a virtual cable nor a tone alone observes a wireless receiver, transducer or Discord's remote playout. |

No third-party code was copied. No capture device, virtual driver or new
audio stream is needed for the observer. The optional half-second cue is
generated by Orca. Its waveform is checked silently by
`cue_is_half_a_second_bounded_and_faded`.

On protocol minor 14, the host reconstructs the requested delay and checks
each player's position at its measurement time against the shared timeline
minus both local offsets. The guest uses one clock estimate for position
and drift. Their integer projections may differ by one millisecond.
Confirmation requires advancing positions no more than five seconds old.
Repeated reports of a single position cannot establish agreement. Require locked followers, a position at or
after the timeline anchor, reported uncertainty at most 40 ms when
available, and confirmations at least 750 ms apart. A player awaiting
a delay change of 25 ms or more cannot confirm. Remove the compensated
singer lead before checking that the range of remaining player errors,
including zero, spans at most 40 ms. Reports expire after three seconds.
A change of turn, track or membership clears confirmation. This checks
reported playback against the model. Voice processing and the sound at
either ear are outside that check.

## Shared UTC reference

When the host and a compatible guest take part in Discord Sync, each
client independently queries the [NIST Internet Time Service](https://www.nist.gov/pml/time-and-frequency-division/time-distribution/internet-time-service-its)
and [Cloudflare time](https://blog.cloudflare.com/secure-time/).
NIST derives UTC(NIST) from atomic clocks. Network time transfer adds
uncertainty. Neither computer needs a correct date or time of day.
Each measures UTC at the zero of its own monotonic counter. Subtracting
the host's value from the guest's gives the host-minus-guest offset.

The reader in `crates/engine/src/utc.rs` uses connected UDP sockets and
a random origin echoed in the response. NTP here is unauthenticated.
A matching origin does not protect against an on-path observer.
Reject invalid, unsynchronized, leap-pending or delayed replies. Respect
a server refusal. Allow half the round trip after server processing,
half the magnitude of root delay, root dispersion and 1 ms of margin.
Reject uncertainty over 300 ms. Intersect the providers' ranges and
require two agreeing rounds. Allow 100 ppm of aging per clock.
Queries start at least eight seconds apart, then 32 seconds apart.
A missing result clears the check. References expire after 75 seconds.

A guest accepts a fresh pair only if the offset lies within the direct
Pod interval and differs by at most 100 ms. When the pair's uncertainty
is smaller, the midpoint of its overlap with the direct interval steers
the guest's clock. Neither side schedules from the system wall clock.
A stale Pod estimate cannot be revived by an external time service.

Passed live on one Windows PC. `cargo test --locked -p orca-engine --lib live_utc_reference -- --ignored --nocapture`
received no confirmed reference after the first round and a local
uncertainty estimate of 27786 us after the second. The test does not
measure the true error, another PC or the audio path.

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
network direction and asymmetry. Repeated samples in a run are correlated.

The second test also runs two controls with the same player costs.
The exact clock control centers the simulated answer at the true midpoint
without changing packet arrivals. The UTC case supplies simulated
references after nine seconds and again after 41 seconds, each with
10 ms uncertainty and a relative bias of 5 ms. These inputs are synthetic.
The test recorded at most six playback commands in a minute across all cases.

| Source | Clock error median / p95 / max (us) | Playback error median / p95 / max (ms) |
| --- | ---: | ---: |
| Pod clock with singer reports | 33797 / 37311 / 40333 | 38 / 86 / 108 |
| Exact clock with singer reports | 0 / 0 / 0 | 36 / 73 / 75 |
| Simulated UTC references with singer reports | 5000 / 7075 / 8418 | 35 / 83 / 128 |

The UTC case reduced median and p95 playback error. Its worst transient
increased when the singer repositioned during playback. A better clock
cannot remove the player's variable response to seeks.

The separate test
`discord_output_estimates_and_confirmation_follow_the_active_singer`
supplied a simulated 125 ms singer allowance on top of 160 ms. At 24
seconds the player gap was 284 ms with the guest singing and 285 ms
with the host singing. Both clients confirmed in both cases. Withholding
the estimate returned both gaps to within 40 ms of 160 ms after 26 seconds.
`split_shared_missing_and_ambiguous_routes` checks both directions of a
split route, a shared route, duplicate devices and missing sessions.

Run `cargo test --locked -p orca-players live_render_routes -- --ignored --nocapture`
to list the local transport classes and periods. The read-only check on
Windows build 26200 found Spotify and Discord active on one USB render
endpoint with a 10000 us processing period. It did not measure radio
latency. A live Bluetooth switch and the audible cue remain untested.

None of these tests models a real Discord voice path. A live comparison needs
two computers with the same revision, both host directions, wired and
wireless output, and a singer and listener comparing the same passages.
Keep the ping, buffer and player drift readings separate from the listener's
judgment. A listener report of late vocals with little reported drift is
evidence of a remaining gap even if the simulation passes.

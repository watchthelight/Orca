<!-- <wtl> project: orca | file: docs/design/discord-sync.md | author: watchthelight </wtl> -->
# Discord Sync

Join the same Discord call separately. In the Pod, open Discord Sync above
the playback measurements. Choose a part. Press that part again to opt out.
The control shows whose turn it is even with the panel closed. Escape
returns to the control. Discord presence and profile sign-in stay independent.

- Sing takes a solo turn or waits behind the current turn.
- Listen gives up a turn and delays this person's music while someone sings.

The host orders requests by arrival. Each new track moves the last singer
to the back. Singers waiting their turn hear the listener mix. Everyone
stays in rotation until they change parts, opt out or disconnect.
A skipped unplayable item costs nobody a turn. A guest
who drops out gives up their place. Choose again after rejoining or after
a host transfer. Older guests continue listening at their usual timing.

## What Orca reads

The native Windows client reads local call statistics through Windows UI
Automation. The worker runs off the window thread while this panel is open
or this person has opted in. It samples about every three seconds. It checks
the Discord executable, the user panel and the connected call control for
a displayed ping. Call Debug can also supply ping, loss, late packets,
jitter and the actual and preferred jitter buffer. The window can be closed
for ordinary ping on the tested build. Another client, language, tray state
or Discord update may expose different controls or none. Missing readings
are identified in the panel. Orca never opens or clicks a Discord window.

Windows can identify a unique active Discord microphone session. Orca
shows its transport and engine period after two matching scans. It never
opens a capture stream or reads audio. A mic marked active can still
be muted inside Discord. The reader
uses the displayed values and has no access to measurements Discord keeps
internal. It cannot verify that two Pod members joined the same channel.
Private messages, identities, channel names, server addresses and debug
reports are never sent to the Pod. Sharing begins with a part selection.
The Pod sees the selected part and rounded ping.
The host can also send an aggregate of existing player drift reports
to listeners on protocol minor 11. Minor 12 adds a confirmation flag
and an estimated output allowance. Minor 14 adds the active singer seat,
manual offset, applied delay, combined receiver adjustment and a flag
for current readings. The host returns the singer offset and group
result to participants. Device IDs, microphone details and process
names stay on this computer.
Discord's separate activity switch keeps its existing behavior.

## Timing

Protocol minor 10 adds a rate-limited, acknowledged `voice` intent. The
sender can only change their own seat. A missing mode updates timing alone
and cannot rejoin a turn. The host sends a `voices` list to compatible
guests. Only the first seat can hold the turn. A seat can appear once.
Older clients can still send Duet. Current hosts treat it as Listen.
A guest receiving a paired turn from an older host waits for a solo. See `crates/protocol/src/voice.rs` and `crates/session/src/voice.rs`.

The listener estimates one-way time from each endpoint to Discord as half
its round trip. The receiver
uses the largest observed audio buffer across streams, or the preferred
one if the observed value is missing. It accepts measured buffers up to
2000 ms and preferred values up to 200 ms. A large measured buffer needs
corroboration. A missed scan holds the last measurement for up to seven
seconds while marking the estimate incomplete. Framing and output get
40 ms. Missing round trips and missing buffers each default to 40 ms.
The final automatic delay is bounded to 25 through 2000 ms.
The client takes the median of up to three recent pings, rounds to 10 ms
and checks that the Pod reflects it. The follower ignores nonzero delay changes below 25 ms.
These are engineering estimates. Ping cannot measure microphone processing,
headphone latency or the exact time a voice reaches a listener.

The listener subtracts the stable lead of the current singer.
See [automatic alignment](discord-alignment.md) for the filter, limits,
sources and measurements.

Only the local follower and lyric position shift. The shared timeline and
local manual offset stay unchanged. Independent playback stays independent.
The singer uses the backing track without extra delay.

Manual offset adds to automatic delay. Positive plays later. The panel
shows a nonzero offset separately once the engine reports it. A preset
keeps the offset. Restore clears it. The native client sends integer
settings and processes edits in order before Resync. Settings apply
to the current Pod.

Sync shows Offset range after two accepted clock exchanges. It is the
highest minus lowest offset in the guest's recent sample window. Unequal
one-way travel times can change it even on steady clocks. The host uses
a monotonic timeline and the guest maps timestamps onto it. Neither side
has a timestamp for the sound reaching the listener.

The graph shows the last minute on a five-second grid. A step marks a
change to local music delay. Signed labels give the adjustment in ms.
Dots mark Discord ping and actual jitter buffer readings. The lines break
at missing readings and after five seconds between samples. A preferred
buffer is never drawn as an observation. Independent playback leaves a
gap in the delay line. While a part is selected, the history continues
with the panel closed. The history stays in memory and clears when
monitoring stops or the Pod changes.

## Clock indicator

The host and guest both choose a part. With compatible versions, the host
shows UTC(NIST) reference after two corroborated time checks. UTC(NIST)
checked on the guest means the two references agree with the Pod clock
within its uncertainty. The guest keeps the direct measurement whenever
it is more precise. Pod clock means no external check is in effect.
See [shared UTC reference](discord-alignment.md#shared-utc-reference).

## What to expect

Selecting Sing from Off keeps your music in place. The listener chooses
Listen and follows the Pod. Their Music delay shows the requested shift,
and Drift shows their reported player position relative to its local
target. A positive value means ahead. Moving from Listen to an active solo
removes the extra delay on your player.

The speaker icon enables a short dial-up cue for this Pod. It starts off.
When enabled, the cue plays locally once during alignment after selecting
a part. It uses the Windows default sound output. Its sound does not
contribute to the estimate. Players synced requires recent timing reports
from all participating players. It says nothing about when a syllable
arrives. Delay estimated appears when the players agree but a required
ping, route, singer mic or listener buffer is missing. Listeners should
keep Discord Call Debug open if the Buffer reading is unavailable.
Both sides need minor 14 for confirmation. A player that publishes only
on changes may leave the result unconfirmed during steady playback.

The panel identifies shared or separate Windows render routes. Engine
shows the processing interval. A tilde marks an estimated Bluetooth
allowance. [Output timing](discord-alignment.md#output-timing) explains
the assumptions and limits.

## Verification

- `cargo test --locked -p orca-engine --test pod discord` runs both ends with
  simultaneous requests, a skip, a legacy choice, Listen, Off and Resync.
- `cargo test --locked -p orca-native manual_offset` covers quick edits,
  preset changes and Resync in the native panel.
- `cargo test --locked -p orca-sync --test sync offset_range` simulates
  fixed offsets of +/-50 ms and reversing asymmetric paths.
- `cargo test --locked -p orca-session --test pod discord_verifies -- --nocapture`
  checks both roles with receiver buffers of 40, 940 and 40 ms and
  drops the listener's telemetry while playback continues.
- `cargo test --locked -p orca-session --test pod discord` checks simulated
  player positions, manual offset, disconnect and a minor 9 guest.
- `cargo test --locked -p orca-interface --test discord_sync` checks the
  controls and layout. The design laboratory state is `discord-sync`.
- `cargo test --locked -p orca-native discord_call:: -- --include-ignored --nocapture`
  includes a read-only check that requires Discord to be in a call. Run with
  Call Debug open and closed. Printed measurements stay local.
- Before claiming live alignment, use two computers and a consenting singer.
  Check a solo, simultaneous choices, a pair, a skip and a disconnect. Compare
  words and music on the receiving side with Listen on and off.

<!-- <wtl> project: orca | file: docs/design/discord-sync.md | author: watchthelight </wtl> -->
# Discord Sync

Join the same Discord call separately. In the Pod, open Discord Sync above
the playback measurements. Choose a part. Press that part again to opt out.
The control shows whose turn it is even with the panel closed. Escape
returns to the control. Discord presence and profile sign-in stay independent.

- Sing takes a solo turn or waits behind the current turn.
- Listen gives up a turn and delays this person's music while someone sings.
- Duet pairs two people who choose it. A single request waits without
  holding up a solo. Singers waiting their turn hear the listener mix.

The host orders requests by arrival. Everyone stays in rotation until they
change parts, opt out or disconnect. Each new track moves the last solo or
pair to the back. A skipped unplayable item costs nobody a turn. A guest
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

No microphone, account token or voice permission is involved. The reader
uses the displayed values and has no access to measurements Discord keeps
internal. It cannot verify that two Pod members joined the same channel.
Private messages, identities, channel names, server addresses and debug
reports are never sent to the Pod. Sharing begins with a part selection.
The Discord data shared with the Pod is the part and rounded ping.
The host can also send an aggregate of existing player drift reports
to listeners on protocol minor 11. Minor 12 adds a confirmation flag
and an estimated output allowance. Device IDs, process names and Windows
timing details stay on this computer.
Discord's separate activity switch keeps its existing behavior.

## Timing

Protocol minor 10 adds a rate-limited, acknowledged `voice` intent. The
sender can only change their own seat. A missing mode updates timing alone
and cannot rejoin a turn. The host sends a `voices` list to compatible
guests. The first zero, one or two entries hold the turn. A seat can
appear once. See `crates/protocol/src/voice.rs` and `crates/session/src/voice.rs`.

The listener estimates one-way time from each endpoint to Discord as half
its round trip. For two singers the estimate uses their mean. The receiver
uses the largest observed audio buffer across streams, or the preferred
one if the observed value is missing. It adds up to 200 ms of buffering
and a 40 ms allowance for framing and output. Missing round trips
and missing buffers each default to 40 ms. The total is capped at 400 ms.
The client takes the median of up to three recent pings, rounds to 10 ms
and limits updates. The follower ignores nonzero delay changes below 25 ms.
These are engineering estimates. Ping cannot measure microphone processing,
headphone latency or the exact time a voice reaches a listener.

The listener subtracts the stable lead of the current singer or pair.
See [automatic alignment](discord-alignment.md) for the filter, limits,
sources and measurements.

Only the local follower and lyric position shift. The shared timeline and
saved manual offset stay unchanged. Independent playback stays independent.
Singers use the common backing track without extra delay. They still hear
each other through Discord with the call's own latency.

The graph shows the last minute on a five-second grid. A step marks a
change to local music delay. Signed labels give the adjustment in ms.
Dots mark Discord ping and actual jitter buffer readings. The lines break
at missing readings and after five seconds between samples. A preferred
buffer is never drawn as an observation. Independent playback leaves a
gap in the delay line. While a part is selected, the history continues
with the panel closed. The history stays in memory and clears when
monitoring stops or the Pod changes.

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
arrives. An older host may leave the result unconfirmed.

The panel identifies shared or separate Windows render routes. Engine
shows the processing interval. A tilde marks an estimated Bluetooth
allowance. [Output timing](discord-alignment.md#output-timing) explains
the assumptions and limits.

## Verification

- `cargo test --locked -p orca-engine --test pod discord` runs both ends with
  simultaneous requests, a skip, a duet, Listen and Off.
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

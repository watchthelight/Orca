<!-- <wtl> project: orca | file: docs/evidence/e2e/host-transfer.md | author: watchthelight </wtl> -->
# Handing a Pod to a guest and back, three copies on one computer

Status: Passed simulation. The players were the simulated one, so nothing was heard and no
real player was touched. The engine, the session and the transport were the real ones: three
copies of the debug program (`cargo build -p orca-desktop`, branch `who-has-fast` at `6aa5a8b`)
with `ORCA_DEV_PLAYER=sim`, each with its own data folder, on the development computer, on
2026-12-16. Decision: docs/decisions/0024-handing-the-pod-to-a-guest.md.

    node scripts/e2e/host-transfer.mjs 127.0.0.1:9380,127.0.0.1:9381,127.0.0.1:9382

The numbers are in `host-transfer-sim.json`, from that script.

| Step | Result |
| --- | --- |
| A Pod of three, two tracks, the first playing on all three, one chat line | ok |
| The host offers, the guest says no | the host stays; its view says "declined" with the guest's name |
| The host offers again, the guest says yes | every copy in the Pod with the new host 3565 ms after the yes |
| Seats | new host in seat 0, old host in seat 1, the third in seat 2, at all three |
| Queue and chat | the same track playing, one upcoming, the track and the chat line still the old host's |
| The new host pauses and plays, the old host adds a track | seen at all three; the new host has a link open |
| And back | every copy with the old host again 3583 ms after the yes |
| The host ends the Pod | over at both guests |

Most of the three and a half seconds is the new host's endpoint waiting until it can be
reached before it tells the host where it is.

The track's place across the change, on each copy's own clock (what its view said the
position was, against the time that had passed there): off by -1, -357 and -1 ms the moment
each copy was in the Pod again (new host, old host, third), and by -2, -2 and -1 ms six seconds
later. On the way back: 0, -355, -1 ms, then 0, 0, -1 ms. The old host's reading of about a
third of a second is its view before it had measured the new host's clock; its player was not
moved by it.

Each copy's follower before and six seconds after, as lock, player state and error: all three
locked and playing before, with errors of -21, -22 and -28 ms; locked and playing after, with
-20, -20 and -27 ms, and -24, -26 and -24 ms after the way back.

The first runs of the same script showed a fault that is fixed in this version: the two copies
that changed clocks said "idle" for their lock afterwards and would not have been corrected
for drift until the next track. The controller is started again now when a running player is
found with nothing holding it (`crates/session/src/follow.rs`).

Not tested: real players (whether Spotify, TIDAL, YouTube Music, Qobuz or Apple Music go on
without a gap), two computers or a path through a relay, a Pod of eight, a guest whose link is
down when the Pod moves, an offer that runs out after 60 seconds in the real program (the
session's rule is covered by the engine test's no and by reading), Windows 10.

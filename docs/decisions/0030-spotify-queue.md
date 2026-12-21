<!-- <wtl> project: orca | file: docs/decisions/0030-spotify-queue.md | author: watchthelight </wtl> -->
# 0030. Manual Spotify queue additions in a Pod

On 2026-12-18 the owner approved reading manual additions through the
Spotify app and removing the matching entry only after the Pod accepts it.

Use the existing local connection and the player service behind the queue.
Only look at upcoming manual entries. Ignore the starting queue, playback
context, radio and recommendations. Never clear the queue or use a position
or song alone to remove an entry. Require a unique entry id and matching
track on a fresh read. Leave ambiguous entries alone.

Use the ordinary Pod add path and permissions. A guest's optimistic view
is insufficient. Wait for the host's queue to contain a new matching item
added by this listener. Stop with the Pod. No credentials, private network
requests, changes to playback or extra uses of the debugging port.

## Status

Off by default. Enable in Settings under Music player with Spotify selected.
Passed live for reading the queue shape through the Spotify control script.
Passed simulation for entry matching and removal (queue-test.mjs in the
private repository), queue baselines, settings and Pod entry identity
(scripts/precommit.py). Live transfer and removal: Not tested.

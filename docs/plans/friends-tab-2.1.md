<!-- <wtl> project: orca | file: docs/plans/friends-tab-2.1.md | author: watchthelight </wtl> -->
# A Friends tab in Settings, with shared stats (plan for 2.1)

Asked for on 2026-12-15. A plan only: nothing here is built or deployed. Every step that
reaches the friends service in production, and every new kind of data it would keep, waits for
Bash's word (see "What needs Bash's OK").

## What exists today

- The friends service is the Worker in `services/reports` (`src/friends.js`) with D1 tables
  `people`, `friend_codes`, `friend_requests`, `friends`, `listed`
  (`migrations/0003_friends.sql`). Requests are signed with the Orca id (Ed25519).
- Endpoints: `PUT/DELETE /v1/me`, `POST /v1/me/here`, `POST /v1/friends/code`,
  `POST /v1/friends/ask`, `POST /v1/friends/answer`, `DELETE /v1/friends/<id>`,
  `GET /v1/friends` (friends, requests in and out), `GET /v1/people/<id>/picture`,
  `GET /v1/listed`, `POST /v1/listed/<id>/ask`.
- Online status is already opt-in (`show_online`, default off) and only friends see it.
- Time together is counted on each computer only (`together.json` in the shell,
  `FriendRow.together`: listened ms, Pods, tracks, first and last). It does not follow a person
  to another PC, and the two friends' counts can differ.
- Settings has a Friends category with the three switches and "Forget my Orca id". The
  Friends screen from Home holds the list, codes and requests.

## What 2.1 adds

The Friends category in Settings becomes the place for all of it, with four parts:

1. Summary header: your Pod hours this month, and the friend you listened with most this
   month (by time together).
2. Friends list: picture, name, online dot only when that friend turned "Show friends when
   I'm online" on, and "Last Pod together" (a date).
3. Friend page (one press on a row; same quick blur as the other Settings pages): hours
   listened together, Pods shared, first time together, top shared artists and top shared
   tracks (five each), and Remove and Block at the bottom.
4. Managing: requests in (Accept, Decline), requests sent and the day's friend code or link
   (with Copy and Take back), Add by code or link, Remove, Block, and the blocked list with
   Unblock.

The Friends screen from Home stays as the quick way in and opens this category (the way
"Open Settings" already does).

## Server: D1 and Worker

New migration `0004_friend_stats.sql`:

```sql
-- One row per Pod per pair of friends; a < b always. Each side reports what its own computer
-- counted, and the row keeps both reports apart.
CREATE TABLE pair_pods (
  a TEXT NOT NULL, b TEXT NOT NULL, pod TEXT NOT NULL,   -- pod: SHA-256 of the Pod id
  ms_a INTEGER NOT NULL DEFAULT 0, ms_b INTEGER NOT NULL DEFAULT 0,
  first_ms INTEGER NOT NULL, last_ms INTEGER NOT NULL,
  PRIMARY KEY (a, b, pod)
);
-- What played while both were in that Pod, per side.
CREATE TABLE pair_tracks (
  a TEXT NOT NULL, b TEXT NOT NULL, pod TEXT NOT NULL, track TEXT NOT NULL, -- track: ISRC or provider id
  title TEXT NOT NULL, artist TEXT NOT NULL,
  ms_a INTEGER NOT NULL DEFAULT 0, ms_b INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (a, b, pod, track)
);
-- Your own Pod time, for the monthly header.
CREATE TABLE person_pods (
  id TEXT NOT NULL, pod TEXT NOT NULL, month TEXT NOT NULL, ms INTEGER NOT NULL,
  PRIMARY KEY (id, pod)
);
CREATE TABLE blocks (
  by_id TEXT NOT NULL, whom TEXT NOT NULL, since_ms INTEGER NOT NULL,
  PRIMARY KEY (by_id, whom)
);
ALTER TABLE people ADD COLUMN share_stats INTEGER NOT NULL DEFAULT 0;
```

New and changed endpoints (all signed, as today):

| Endpoint | What it does |
| --- | --- |
| `POST /v1/together` | A batch of this side's counts, cumulative per Pod: `[{ pod, with: [ids], ms, first_ms, last_ms, tracks: [{ track, title, artist, ms }] }]`, plus `{ pod, ms }` for the person's own time. Upserts `ms_x = MAX(ms_x, sent)`. |
| `GET /v1/friends` | Gains `last_together_ms` per friend, `blocked` and `sent` lists. |
| `GET /v1/friends/<id>/stats` | Hours, Pods, first time, top 5 artists and tracks, for a friend who also shares stats. |
| `GET /v1/me/summary?month=YYYY-MM` | Your Pod hours in that month and the friend with most time together. |
| `PUT /v1/me` | Gains `share_stats`. |
| `POST /v1/blocks`, `DELETE /v1/blocks/<id>` | Block and unblock. |
| `DELETE /v1/friends/<id>` | Also deletes the pair's `pair_pods` and `pair_tracks`. |
| `DELETE /v1/me` | Also deletes every row with that id in the new tables, and blocks by and of it. |

Checks the Worker keeps: a Pod's `ms` is at most its `last_ms - first_ms` plus a minute and at
most 24 hours; at most 8 people and 500 tracks a batch; titles and artists cleaned and cut to
200 characters like names; a pair row is written only while the two are friends and both have
`share_stats` on; nothing is written for a blocked pair.

## Counting without double counting

- Each side counts only what its own computer saw, as the shell does today, and keys it by a
  hash of the Pod id (the same for everyone in that Pod) and the friend's Orca id.
- It sends cumulative values, never deltas, so a retry or a lost answer never adds twice.
- The server keeps each side's report in its own column (`ms_a`, `ms_b`) and shows
  `MAX(ms_a, ms_b)` per Pod, summed over Pods. Two reports of the same Pod are one Pod, never
  two; a side that was offline for part of it does not lower the figure; and the two friends
  read the same number on any PC.
- Pods shared is `COUNT(*)` of pair rows with a non-zero value; first and last time are
  `MIN(first_ms)` and `MAX(last_ms)`.
- Tracks: per Pod and track, `MAX(ms_a, ms_b)`, then summed over Pods; a play counts when it
  reached 30 s. Artists are summed from tracks.
- Moving from 2.0: on turning shared stats on, the shell sends its `together.json` once as one
  Pod keyed `import` per friend. Both sides' imports land in the same row and the `MAX` rule
  keeps the larger, so the history is not doubled. After that the local file is only a cache.

## Remove and block

- Remove: the friendship ends and the pair's stats are deleted on the server for both. The
  friend page warns first ("Your time together with Sam will be deleted for both of you").
  Local caches drop the pair at the next list read. Adding each other again starts at zero.
- Block: as remove, and also: no request, code or `id` ask from that person reaches you, your
  listed Pods are hidden from them, your picture is not served to them, and they see nothing
  of you (they are not told they are blocked; a request to you simply stays sent). Unblock lifts
  that and restores nothing.
- Forget my Orca id: deletes everything above for that id, as today for the rest.

## Opt-ins and defaults

- Online status: unchanged. "Show friends when I'm online" stays off until turned on, and a
  friend's dot shows only when that friend turned it on.
- Shared stats: a new switch "Keep our time together on Orca's service", off by default and
  asked once on the first visit to the Friends tab with the consent line in full. Stats for a
  pair are kept only while both have it on, so nobody's listening is stored because of the
  other's choice. Off: nothing new is sent, and the rows already kept for you are deleted. While
  it is off the tab shows what this computer counted, as today.
- The default is off because it is a new kind of data on the server: the titles and artists of
  what two friends played together, and when.

## Privacy policy

Under "Friends, online status and listed Pods", a new paragraph: with "Keep our time together"
on, and only for friends who also turned it on, the service keeps per friend the time listened
together, the number of Pods, the first and last time, and the titles and artists of tracks
played while both were in a Pod; and for you, your Pod time per month. It is deleted when either
turns the switch off, on Remove, on Block and with "Forget my Orca id". Also: the service keeps
the list of people you blocked. "Your choices" gains the switch and Block.

## What needs Bash's OK

- Storing track titles and artists, and Pod times, on the service: a new kind of data.
- The default of shared stats (planned: off) and the consent line's words.
- The privacy policy change.
- The D1 migration and the Worker deploy to production. Both come before the client release,
  and the Worker must keep answering 2.0 copies unchanged.
- The 2.1 release.

## Size and order

Rough size: Worker and migration 500 to 700 lines with its tests (`test/friends.mjs`); shell
300 to 400 (cumulative counters per Pod and friend, the batch sender, the import); Settings
Friends category 600 to 800 (list, friend page, managing, header); policy and docs 100.
About three working sessions.

1. Migration and Worker endpoints, tested with `wrangler dev` and `test/friends.mjs` locally.
2. Shell: per-Pod cumulative counts, `POST /v1/together` every few minutes and at the Pod's
   end, the one-time import, all off until the switch is on.
3. Settings Friends category, part one: list, managing, block, from data that exists today.
4. Part two: friend page and summary header from the new endpoints.
5. Privacy policy and the consent line; Bash reads them.
6. Deploy the Worker on Bash's word, check it against 2.0 and 2.1 copies.
7. Release 2.1.

Open questions for Bash: whether "Last Pod together" and the header should show for friends
without shared stats (from this computer's count only), and whether blocking should also end a
Pod the blocked person is in.

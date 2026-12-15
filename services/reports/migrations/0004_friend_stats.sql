-- <wtl> project: orca | file: services/reports/migrations/0004_friend_stats.sql | author: watchthelight </wtl>
-- Time together kept on the service, so it follows a person to another computer
-- (docs/plans/friends-tab-2.1.md). Kept only for two friends who both turned "Keep our time
-- together" on (people.share_stats), and deleted when either turns it off, on Remove, and when
-- either forgets their Orca id.
--
-- Each side reports what its own computer counted, as running totals per Pod, and the two
-- reports are kept apart (_a, _b): a retry never adds twice, and the figure shown is the larger
-- of the two, so both friends read the same number. `pod` is the SHA-256 of the Pod's id in hex,
-- or "import" for the counts a computer kept before 2.1.
CREATE TABLE pair_pods (
  a TEXT NOT NULL,
  b TEXT NOT NULL,
  pod TEXT NOT NULL,
  ms_a INTEGER NOT NULL DEFAULT 0,
  ms_b INTEGER NOT NULL DEFAULT 0,
  pods_a INTEGER NOT NULL DEFAULT 0,
  pods_b INTEGER NOT NULL DEFAULT 0,
  first_ms INTEGER NOT NULL,
  last_ms INTEGER NOT NULL,
  PRIMARY KEY (a, b, pod)
);
CREATE INDEX pair_pods_last ON pair_pods (a, b, last_ms);

-- What played while both were in a Pod: title and artist as the player gave them, per side.
CREATE TABLE pair_tracks (
  a TEXT NOT NULL,
  b TEXT NOT NULL,
  pod TEXT NOT NULL,
  track TEXT NOT NULL,
  title TEXT NOT NULL,
  artist TEXT NOT NULL,
  ms_a INTEGER NOT NULL DEFAULT 0,
  ms_b INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (a, b, pod, track)
);

-- Songs two friends both loved in a Pod, by track key only (an ISRC or the title's words, as
-- the shell's track_key makes it): the count is all that shows.
CREATE TABLE pair_loved (
  a TEXT NOT NULL,
  b TEXT NOT NULL,
  track TEXT NOT NULL,
  PRIMARY KEY (a, b, track)
);

-- Days, YYYY-MM-DD in UTC, two friends were in a Pod together while something played: the
-- listening streak.
CREATE TABLE pair_days (
  a TEXT NOT NULL,
  b TEXT NOT NULL,
  day TEXT NOT NULL,
  PRIMARY KEY (a, b, day)
);

-- A person's own time in Pods, for "Your Pod hours this month". `month` is YYYY-MM in UTC.
CREATE TABLE person_pods (
  id TEXT NOT NULL,
  pod TEXT NOT NULL,
  month TEXT NOT NULL,
  ms INTEGER NOT NULL,
  PRIMARY KEY (id, pod)
);

ALTER TABLE people ADD COLUMN share_stats INTEGER NOT NULL DEFAULT 0;

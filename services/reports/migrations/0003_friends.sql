-- <wtl> project: orca | file: services/reports/migrations/0003_friends.sql | author: watchthelight </wtl>
-- Friends, online status and listed Pods (docs/decisions/0014-friends-presence-and-listed-pods.md).
-- A person is an Orca id: the public half of a key pair that never leaves their computer. Rows
-- exist only for people who turned one of the features on, and go when they forget their id.
CREATE TABLE people (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  hue INTEGER NOT NULL,
  picture BLOB,
  show_online INTEGER NOT NULL DEFAULT 0,
  online_until_ms INTEGER NOT NULL DEFAULT 0,
  seen_ms INTEGER NOT NULL
);

CREATE TABLE friend_codes (
  code TEXT PRIMARY KEY,
  id TEXT NOT NULL,
  expires_ms INTEGER NOT NULL
);
CREATE INDEX friend_codes_id ON friend_codes (id);

CREATE TABLE friend_requests (
  from_id TEXT NOT NULL,
  to_id TEXT NOT NULL,
  created_ms INTEGER NOT NULL,
  PRIMARY KEY (from_id, to_id)
);
CREATE INDEX friend_requests_to ON friend_requests (to_id);

-- One row per friendship, the smaller id first.
CREATE TABLE friends (
  a TEXT NOT NULL,
  b TEXT NOT NULL,
  since_ms INTEGER NOT NULL,
  PRIMARY KEY (a, b)
);
CREATE INDEX friends_b ON friends (b);

CREATE TABLE listed (
  id TEXT PRIMARY KEY,
  invitation TEXT NOT NULL,
  provider TEXT NOT NULL,
  people INTEGER NOT NULL,
  seats INTEGER NOT NULL,
  until_ms INTEGER NOT NULL
);
CREATE INDEX listed_until ON listed (until_ms);

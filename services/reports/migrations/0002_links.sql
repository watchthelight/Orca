-- <wtl> project: orca | file: services/reports/migrations/0002_links.sql | author: watchthelight </wtl>
-- Sealed invitations of short links (docs/decisions/0006-invitations-without-a-server.md).
-- The id is a hash of the link's token and the sealed bytes open only with the token, so
-- nothing here can be read or used without the link. A row goes when it is fetched, and at
-- the latest a day after it was made.
CREATE TABLE links (
  id TEXT PRIMARY KEY,
  sealed BLOB NOT NULL,
  expires_ms INTEGER NOT NULL
);
CREATE INDEX links_expires ON links (expires_ms);

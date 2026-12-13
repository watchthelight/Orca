-- <wtl> project: orca | file: services/reports/migrations/0001_usage.sql | author: watchthelight </wtl>
-- The usage counts. One row per report and one per Pod in it. Nothing names a computer or a
-- person: the id is made by the service when the report arrives.
CREATE TABLE reports (
  id TEXT PRIMARY KEY,
  day TEXT NOT NULL,
  version TEXT NOT NULL,
  windows_build TEXT NOT NULL,
  searches INTEGER NOT NULL,
  links_pasted INTEGER NOT NULL,
  compact_player INTEGER NOT NULL,
  crashes INTEGER NOT NULL
);

CREATE TABLE pods (
  report_id TEXT NOT NULL REFERENCES reports (id),
  role TEXT NOT NULL,
  services TEXT NOT NULL,
  minutes INTEGER NOT NULL,
  corrections INTEGER NOT NULL,
  median_drift_ms INTEGER NOT NULL
);

CREATE INDEX reports_day ON reports (day);
CREATE INDEX pods_report ON pods (report_id);

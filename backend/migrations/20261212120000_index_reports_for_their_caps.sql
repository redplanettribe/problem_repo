-- What the caps on Reports count (spec #202): the Reports one client sent in the last hour and
-- day, and every Report the site stored in the last hour and day, counted from the rows as
-- ADR 0015 counts sent Login codes. One index per kind of cap.
-- Plain CREATE INDEX, not CONCURRENTLY, and no timeouts: `reports` is created by the migration
-- before this one, in the same pull request, so it is empty when this runs in production.
-- squawk-ignore require-concurrent-index-creation, require-lock-timeout, require-statement-timeout
CREATE INDEX reports_client_received_at_idx ON reports (client, received_at);
-- squawk-ignore require-concurrent-index-creation, require-lock-timeout, require-statement-timeout
CREATE INDEX reports_received_at_idx ON reports (received_at);

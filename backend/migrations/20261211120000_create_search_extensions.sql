-- The extensions keyword search will need (ADR 0023): `unaccent` to remove accents and `pg_trgm`
-- for the trigram search behind a search that finds nothing. Nothing uses them yet; this
-- migration is the proof that production lets the application create them. If production
-- refuses, the deploy stops before the new version serves (ADR 0007): do not guard or work around
-- it, a maintainer fixes it under the `migration-fix` label.
-- No timeouts needed: creating an extension touches no table, so it waits on and scans nothing.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE EXTENSION IF NOT EXISTS unaccent;
CREATE EXTENSION IF NOT EXISTS pg_trgm;

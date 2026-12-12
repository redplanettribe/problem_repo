-- The extensions keyword search needs (ADR 0023): `unaccent` to remove accents and `pg_trgm` for
-- the trigram search behind a search that finds nothing. They were created ahead of any use, so
-- that production proves it lets the application create them. A refusal stops the deploy before
-- the new version serves (ADR 0007); do not guard against it, a maintainer fixes it under the
-- `migration-fix` label.

-- No timeouts needed, here and below: creating an extension touches no table.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE EXTENSION IF NOT EXISTS unaccent;
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- A Login a maintainer blocked is Blocked (GLOSSARY.md, ADR 0020): its Member may not write
-- until `blocked_until`, the block's review date, for `blocked_reason`, one of the four reasons
-- of a Report by the names the domain crate gives them. Both are null while it is not Blocked;
-- unblocking, and the hourly cleanup once the date has passed, clear them. No note is kept
-- (spec #202). Nullable columns with no default, so the code serving while this runs, which
-- names its columns, keeps working, and no row is rewritten (ADR 0007).
--
-- `logins` is not empty in production: one row per Member. So the lock is bounded rather than
-- assumed free, and each check is added and validated at once, which scans a table of that
-- size in no time while every row it scans holds two nulls.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

ALTER TABLE logins
    ADD COLUMN blocked_until timestamptz,
    ADD COLUMN blocked_reason text CONSTRAINT logins_blocked_reason_is_known
        CHECK (blocked_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other'));

-- One row per Member, both columns just added and null, so the scan blocks writes for no time.
-- squawk-ignore constraint-missing-not-valid
ALTER TABLE logins ADD CONSTRAINT logins_blocked_with_a_reason
    CHECK ((blocked_until IS NULL) = (blocked_reason IS NULL));

-- Where a login returns the person to once they are logged in (spec #202): the code of one
-- of the destinations the domain crate's LoginDestination lists, or null for the home page.
-- A code, never an address, held to the list here so that login cannot be used as an open
-- redirect. Nullable with no default, so the code serving while this runs, which names its
-- columns, keeps working, and no row is rewritten (ADR 0007).
--
-- `login_attempts` holds a row per login under way, each deleted within the hour, so the
-- lock is bounded rather than assumed free, and the check is added and validated at once:
-- every row it scans holds a null just added.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

ALTER TABLE login_attempts
    ADD COLUMN destination text CONSTRAINT login_attempts_destination_is_known
        CHECK (destination IN ('publicar'));

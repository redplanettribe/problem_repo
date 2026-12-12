-- A Problem whose Member is deleted is posted by nobody (ADR 0017), whatever code deletes them.
-- Leaving the site clears `posted_by` itself, but a release older than posting does not know
-- the column: after a rollback (ADR 0007) its leave would fail on this reference once a Member
-- has posted. ON DELETE SET NULL lets that release erase them as before.
--
-- The constraint is re-created under its own name in one statement, so no moment goes without
-- it, and the locks it takes on `problems` and `members` are bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

ALTER TABLE problems
    -- The same guarantee is added back in this statement, with only its ON DELETE action changed.
    -- squawk-ignore ban-drop-constraint
    DROP CONSTRAINT problems_posted_by_fkey,
    -- Validated at once: `problems` is empty or nearly so in production, so the scan takes no time.
    -- squawk-ignore constraint-missing-not-valid, adding-foreign-key-constraint
    ADD CONSTRAINT problems_posted_by_fkey
        FOREIGN KEY (posted_by) REFERENCES members (id) ON DELETE SET NULL;

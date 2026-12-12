-- Who a Problem was posted by and its Place (GLOSSARY.md, spec #202). Nullable columns with no
-- default, so the code serving while this runs, which names its columns and inserts nothing,
-- keeps working, and no row is rewritten (ADR 0007).
--
-- `posted_by` is nullable for good: a Problem whose Member left the site is posted by nobody
-- (ADR 0017). The erase transaction of leaving sets it to null itself, as it deletes the rows
-- of the other references to `members`, so the reference has no ON DELETE action. `place` is
-- free text, or null when the Problem has no Place; its rules live in the domain crate's
-- Problem entity, so it has no length check here.

-- No timeouts or NOT VALID needed: production's `problems` is empty or nearly so.
-- squawk-ignore require-lock-timeout, require-statement-timeout, adding-foreign-key-constraint
ALTER TABLE problems ADD COLUMN posted_by uuid CONSTRAINT problems_posted_by_fkey REFERENCES members (id);

-- No timeouts needed: production's `problems` is empty or nearly so.
-- squawk-ignore require-lock-timeout, require-statement-timeout
ALTER TABLE problems ADD COLUMN place text;

-- The Problems of one Member, which leaving the site clears.
-- Not CONCURRENTLY and no timeouts: production's `problems` is empty or nearly so.
-- squawk-ignore require-concurrent-index-creation, require-lock-timeout, require-statement-timeout
CREATE INDEX problems_posted_by_idx ON problems (posted_by);

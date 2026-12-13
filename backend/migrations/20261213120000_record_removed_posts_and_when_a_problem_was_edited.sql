-- What editing and removing a post need (spec #249, ADR 0022). An expand (ADR 0007): the release
-- before this one names its columns, never deletes a Problem and does not know the new table,
-- so it works on this schema as before.
--
-- Altering `problems` and `reports`, and creating the reference to `members`, lock those tables
-- for a moment, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- When a Problem was last edited, null until the first edit. Only the date: an edit overwrites
-- and keeps no earlier version. Nullable with no default, so no row is rewritten.
ALTER TABLE problems ADD COLUMN edited_at timestamptz;

-- A Removed post leaves this record, and its row is deleted. The record holds no content: no
-- title, no description, no Place and no count of Votes. It exists because the post's number
-- is never reused (ADR 0018) and the posting caps count what a Member posted, removed or not.
--
-- `kind` accepts Solutions already, so they need no second table; a kind and number name at
-- most one record, which the primary key holds. `posted_at` is when the post was posted, which
-- the caps count by.
-- `posted_by` is who posted it, and is what lets a Removed post count toward their caps. The
-- hourly cleanup clears it once the post was posted more than 24 hours ago, and leaving the site
-- clears it itself; ON DELETE SET NULL clears it too when a release older than this one, after a
-- rollback, deletes the Member's row, the lesson of `problems_posted_by_fkey`.
-- `removed_reason` is the reason category of a maintainer's removal, null for the poster's own.
-- `hidden_at` and `hidden_reason` are the date and reason category of the hide when the post was
-- Hidden at the time; the hide's note is never kept. Reasons are the four a hide takes, by the
-- names the domain crate gives them.
-- No timestamp has a default: the API passes in every time.
CREATE TABLE removed_posts (
    kind text NOT NULL CONSTRAINT removed_posts_kind_is_known
        CHECK (kind IN ('problem', 'solution')),
    number bigint NOT NULL,
    posted_at timestamptz NOT NULL,
    removed_at timestamptz NOT NULL,
    posted_by uuid
        CONSTRAINT removed_posts_posted_by_fkey REFERENCES members (id) ON DELETE SET NULL,
    removed_reason text CONSTRAINT removed_posts_removed_reason_is_known
        CHECK (removed_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    hidden_at timestamptz,
    hidden_reason text CONSTRAINT removed_posts_hidden_reason_is_known
        CHECK (hidden_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    CONSTRAINT removed_posts_hidden_with_a_reason
        CHECK ((hidden_at IS NULL) = (hidden_reason IS NULL)),
    CONSTRAINT removed_posts_pkey PRIMARY KEY (kind, number)
);

-- The per-Member counts of the posting caps, by when each post was posted. It also serves the
-- reference to `members`, which leaving the site clears.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX removed_posts_posted_by_posted_at_idx ON removed_posts (posted_by, posted_at);

-- The site-wide count of the posting caps, by when each post was posted.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX removed_posts_posted_at_idx ON removed_posts (posted_at);

-- Removing a Problem deletes its Reports with it: a Report's free text may quote the post, so
-- keeping it would keep part of what was erased. The removal deletes them itself; the cascade
-- is for any other delete of a Problem's row. Re-created under its own name in one statement, as
-- `problems_posted_by_fkey` was, so no moment goes without it.
ALTER TABLE reports
    -- The same guarantee is added back in this statement, with only its ON DELETE action changed.
    -- squawk-ignore ban-drop-constraint
    DROP CONSTRAINT reports_problem_id_fkey,
    -- Validated at once: `reports` holds a handful of rows in production, so the scan is instant.
    -- squawk-ignore constraint-missing-not-valid, adding-foreign-key-constraint
    ADD CONSTRAINT reports_problem_id_fkey
        FOREIGN KEY (problem_id) REFERENCES problems (id) ON DELETE CASCADE;

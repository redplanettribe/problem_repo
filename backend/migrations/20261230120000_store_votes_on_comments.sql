-- The Votes on Comments (spec #516, "The table"; ADR 0027). An expand (ADR 0007): a new table that
-- the release before this one never names. That release removes a Post, and a Comment whose row
-- goes, and erases a Member, knowing nothing of these rows, so both references cascade.
--
-- Creating the references to `comments` and `members` locks those tables, so the wait is bounded
-- rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- A Vote on a Comment, a Reply included: that it deserves to be read. At most one per Member per
-- Comment, which the primary key holds, and counted from these rows, as a Solution's are from
-- `solution_votes`: no counter on `comments` to disagree with them. A table of its own, as that one
-- is: the primary key of `votes` holds `problem_id`.
-- `cast_at` has no default: the API passes in every time.
CREATE TABLE comment_votes (
    comment_id uuid NOT NULL
        CONSTRAINT comment_votes_comment_id_fkey REFERENCES comments (id) ON DELETE CASCADE,
    member_id uuid NOT NULL
        CONSTRAINT comment_votes_member_id_fkey REFERENCES members (id) ON DELETE CASCADE,
    cast_at timestamptz NOT NULL,
    CONSTRAINT comment_votes_pkey PRIMARY KEY (comment_id, member_id)
);

-- The Votes of one Member, for deleting them all, as `solution_votes_member_id_idx` serves. It
-- also serves the reference to `members`.
-- Not CONCURRENTLY: its table is created empty in this file.
CREATE INDEX comment_votes_member_id_idx ON comment_votes (member_id);

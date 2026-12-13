-- A Vote: a single positive mark by one Member on one Problem (GLOSSARY.md, spec #237). A new
-- table no deployed code reads, so it needs no expand/contract split (ADR 0007).
--
-- At most one per Member per Problem: the primary key holds that rule. It leads with the
-- Problem, so it is also the index every count of a Problem's Votes reads. There is no counter
-- column on `problems`: a count is counted from these rows, so nothing that deletes Votes can
-- leave a count that disagrees with them.
-- `cast_at` is when the Vote was cast. Nothing shows it, but it lets a maintainer see that many
-- arrived in a minute when deciding whether the Votes themselves were the abuse. It has no
-- default: the API passes in every time.
--
-- Leaving the site deletes the Member's Votes itself, as it handles every other reference to a
-- Member (ADR 0017). Both references still cascade: a release older than this one, after a
-- rollback, does not know this table, and its leave or any delete of a Problem would otherwise
-- fail on the reference.
--
-- Creating the references locks `problems` and `members` against writes for a moment, so the
-- wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

CREATE TABLE votes (
    problem_id uuid NOT NULL
        CONSTRAINT votes_problem_id_fkey REFERENCES problems (id) ON DELETE CASCADE,
    member_id uuid NOT NULL
        CONSTRAINT votes_member_id_fkey REFERENCES members (id) ON DELETE CASCADE,
    cast_at timestamptz NOT NULL,
    CONSTRAINT votes_pkey PRIMARY KEY (problem_id, member_id)
);

-- The Votes of one Member, which leaving the site and the removal command delete.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX votes_member_id_idx ON votes (member_id);

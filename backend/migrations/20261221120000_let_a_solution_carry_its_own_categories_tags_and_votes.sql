-- What a Solution's own Categories, Tags and Votes need (spec #402, "The tables"; ADR 0027). An
-- expand (ADR 0007): the release before this one names its columns in every read and write and
-- never names these tables or `classification`. It posts a Solution with no Category, so nothing
-- here asks for one: the `domain` crate does, as it holds the other limits of a Problem's. It
-- removes a Solution, erases a Member and deletes a Tag with plain deletes, so every reference
-- below says what its rows do then.
--
-- Creating the references to `solutions`, `members`, `categories` and `tags`, rewriting
-- `solutions` for its search text and altering `login_attempts` lock those tables, so the wait is
-- bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- The Categories a Solution is filed under, as `problem_categories` holds a Problem's.
CREATE TABLE solution_categories (
    solution_id uuid NOT NULL
        CONSTRAINT solution_categories_solution_id_fkey
        REFERENCES solutions (id) ON DELETE CASCADE,
    category_slug text NOT NULL
        CONSTRAINT solution_categories_category_slug_fkey REFERENCES categories (slug),
    PRIMARY KEY (solution_id, category_slug)
);

-- The list of Solutions narrowed by a Category. It also serves the reference to `categories`.
-- Not CONCURRENTLY, here and for each index of a table this file creates: it is empty.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solution_categories_category_slug_solution_id_idx
    ON solution_categories (category_slug, solution_id);

-- The Tags a Solution carries, from the one pool Problems share.
-- Unlike `problem_tags`, a row goes with its Tag. The release before this one deletes a Tag once
-- no Problem carries it, on a removal or an edit of a Problem, hourly, and to refuse or merge
-- one, and does not know a Solution may carry it: refusing that delete would fail the whole
-- write after a rollback. So the database does not stop a Tag a Solution carries from being
-- deleted: the code that deletes one must look here first, and rewrite the `classification` of
-- the Solutions it takes one off.
CREATE TABLE solution_tags (
    solution_id uuid NOT NULL
        CONSTRAINT solution_tags_solution_id_fkey REFERENCES solutions (id) ON DELETE CASCADE,
    tag_id uuid NOT NULL
        CONSTRAINT solution_tags_tag_id_fkey REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (solution_id, tag_id)
);

-- The list of Solutions narrowed by a Tag, and whether any carries one. It also serves the
-- reference to `tags`.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solution_tags_tag_id_solution_id_idx ON solution_tags (tag_id, solution_id);

-- A Vote on a Solution: that it deserves to be used. At most one per Member per Solution, which
-- the primary key holds, and counted from these rows, as a Problem's are from `votes`. A table of
-- its own: the primary key of `votes` holds `problem_id`, and changing it would be a contract step.
-- `cast_at` has no default: the API passes in every time.
CREATE TABLE solution_votes (
    solution_id uuid NOT NULL
        CONSTRAINT solution_votes_solution_id_fkey REFERENCES solutions (id) ON DELETE CASCADE,
    member_id uuid NOT NULL
        CONSTRAINT solution_votes_member_id_fkey REFERENCES members (id) ON DELETE CASCADE,
    cast_at timestamptz NOT NULL,
    CONSTRAINT solution_votes_pkey PRIMARY KEY (solution_id, member_id)
);

-- The Votes of one Member, which leaving the site and the removal command delete. It also serves
-- the reference to `members`.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solution_votes_member_id_idx ON solution_votes (member_id);

-- The words a Solution's Categories and Tags add to its search text, held as those of a Problem
-- are in `problems.classification`: the code writes them beside the rows they mirror, since a
-- generated column reads no other table (ADR 0023). Empty by default, which is right for every
-- Solution until the code writes them, and for one the release before this one posts. A constant
-- default, so no row is rewritten.
ALTER TABLE solutions ADD COLUMN classification text NOT NULL DEFAULT '';

-- The search text of migration 20261216120000, with `classification` at weight B, that of the
-- path here and of the same words of a Problem, lowercased and folded. Changed in place, so the
-- column keeps its place among the columns and its GIN index, which Postgres rebuilds.
-- Rewrites `solutions` and its indexes under a lock: at most a few rows, rewritten before the new
-- version serves, the wait and the run bounded above.
ALTER TABLE solutions ALTER COLUMN search SET EXPRESSION AS (
    setweight(to_tsvector('spanish', lower(name COLLATE pg_unicode_fast)), 'A')
    || setweight(to_tsvector('spanish', search_fold(name)), 'A')
    || setweight(to_tsvector('spanish', lower(path COLLATE pg_unicode_fast)), 'B')
    || setweight(to_tsvector('spanish',
        translate(lower(path COLLATE pg_unicode_fast), '/', ' ')), 'B')
    || setweight(to_tsvector('spanish',
        translate(lower(path COLLATE pg_unicode_fast), '/-_.', '    ')), 'B')
    || setweight(to_tsvector('spanish', lower(classification COLLATE pg_unicode_fast)), 'B')
    || setweight(to_tsvector('spanish', search_fold(classification)), 'B')
    || setweight(to_tsvector('spanish', lower(description COLLATE pg_unicode_fast)), 'C')
    || setweight(to_tsvector('spanish', search_fold(description)), 'C')
);

-- A login on the way to posting a Solution from no Problem's page returns to that form
-- (`publicar-solucion`), and one on the way to a Vote in the list of Solutions ordered by Votes
-- to that list (`soluciones-mas-votadas`). A Vote pressed anywhere else returns to the Solution's
-- page, which the check already accepts. The release before this one reads either code as none.
-- Re-created under its own name in one statement, so no moment goes without it.
ALTER TABLE login_attempts
    -- A wider guarantee is added back under the same name in this statement.
    -- squawk-ignore ban-drop-constraint
    DROP CONSTRAINT login_attempts_destination_is_known,
    -- Validated at once: the table holds at most an hour of logins, so the scan is short.
    -- squawk-ignore constraint-missing-not-valid
    ADD CONSTRAINT login_attempts_destination_is_known
        CHECK (
            destination IN
                ('publicar', 'mas-votados', 'publicar-solucion', 'soluciones-mas-votadas')
            OR destination ~ '^(problema|solucion|solucion-para)-[1-9][0-9]{0,18}$'
        );

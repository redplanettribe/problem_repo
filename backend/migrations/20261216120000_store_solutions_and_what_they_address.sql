-- What posting a Solution needs (GLOSSARY.md; spec #333, "The tables"; ADR 0025). An expand
-- (ADR 0007): the release before this one names its columns in every read and write and never
-- names these tables. It removes a Problem and erases a Member with plain deletes, so every
-- reference below says what its rows do then; its list of Reports joins `problems`, so it skips
-- one about a Solution; and it reads the new login destinations as none.
--
-- The limits of a Solution's text and the shape of its Repository's address are judged in the
-- `domain` crate; the schema repeats only that a name is not blank, as it does for a Problem's
-- title.
--
-- Altering `reports` and `login_attempts`, and creating the references to `problems` and
-- `members`, lock those tables, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- Counts from 1, for Solutions alone (ADR 0018): a number is never given to another Solution,
-- and a Problem may have the same one.
CREATE SEQUENCE solutions_number_seq AS bigint;

-- A Solution: an open-source project that addresses at least one Problem when it is posted.
--
-- `host` is the domain name the domain crate's RepositoryHost gives, and `host_repository_id`
-- the numeric id that host gave the Repository: together they are its identity, which a rename
-- keeps, so no two Solutions share one (ADR 0025). `path` is the canonical path the host
-- answered, and `licence` the SPDX id it reported, or null; neither is checked again.
-- `where_to_use` is an https address, or null.
-- `posted_by` is null once the Member left: the Solution stays, posted by nobody (ADR 0017).
-- `edited_at` is null until the first edit. The three columns of a hide are those of `problems`:
-- `hidden_note` is for maintainers, and the poster never sees it.
-- `created_at` and `updated_at` have no default: the API passes in every time.
CREATE TABLE solutions (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    number bigint NOT NULL DEFAULT nextval('solutions_number_seq')
        CONSTRAINT solutions_number_key UNIQUE,
    host text NOT NULL CONSTRAINT solutions_host_is_known
        CHECK (host IN ('github.com', 'gitlab.com', 'codeberg.org')),
    host_repository_id bigint NOT NULL,
    path text NOT NULL,
    licence text,
    name text NOT NULL CONSTRAINT solutions_name_not_blank CHECK (btrim(name) <> ''),
    description text NOT NULL,
    where_to_use text,
    posted_by uuid
        CONSTRAINT solutions_posted_by_fkey REFERENCES members (id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    edited_at timestamptz,
    hidden_at timestamptz,
    hidden_reason text CONSTRAINT solutions_hidden_reason_is_known
        CHECK (hidden_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    hidden_note text,
    -- The words for search, which the second pull request of spec #333 is the first to read:
    -- created now, since on an empty table it costs nothing and later it would rewrite the rows. The name at
    -- weight A, the path at B, the description at C, the name and the description as written and
    -- folded, as a Problem's words are (ADR 0023).
    -- The path is ASCII, so it needs no folding, but Postgres reads `owner/name` and `node.js`
    -- as one token each, and reads what a person types the same way. So it is held three times:
    -- whole, with its parts apart, and with every separator a space, and is found by all of it,
    -- by its name (`mapa-basura`) and by one word of that (`basura`).
    search tsvector GENERATED ALWAYS AS (
        setweight(to_tsvector('spanish', lower(name COLLATE pg_unicode_fast)), 'A')
        || setweight(to_tsvector('spanish', search_fold(name)), 'A')
        || setweight(to_tsvector('spanish', lower(path COLLATE pg_unicode_fast)), 'B')
        || setweight(to_tsvector('spanish',
            translate(lower(path COLLATE pg_unicode_fast), '/', ' ')), 'B')
        || setweight(to_tsvector('spanish',
            translate(lower(path COLLATE pg_unicode_fast), '/-_.', '    ')), 'B')
        || setweight(to_tsvector('spanish', lower(description COLLATE pg_unicode_fast)), 'C')
        || setweight(to_tsvector('spanish', search_fold(description)), 'C')
    ) STORED,
    CONSTRAINT solutions_host_host_repository_id_key UNIQUE (host, host_repository_id),
    CONSTRAINT solutions_hidden_with_a_reason
        CHECK ((hidden_at IS NULL) = (hidden_reason IS NULL)),
    CONSTRAINT solutions_hidden_note_only_when_hidden
        CHECK (hidden_note IS NULL OR hidden_at IS NOT NULL)
);

-- Dropped with the column, as `problems_number_seq` is.
ALTER SEQUENCE solutions_number_seq OWNED BY solutions.number;

-- Lists are newest first, the id breaking ties. It also serves the site-wide posting caps.
-- Not CONCURRENTLY, here and for each index of a table this file creates: it is empty.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solutions_created_at_id_idx ON solutions (created_at DESC, id DESC);

-- The Solutions of one Member, for the posting caps and their Public page. It also serves the
-- reference to `members`.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solutions_posted_by_created_at_idx ON solutions (posted_by, created_at);

-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solutions_search_idx ON solutions USING gin (search);

-- That a Solution addresses a Problem, said at most once for the two of them. `said_by` is who
-- may undo it, shown to nobody and null once that Member left. Deleted with either post,
-- whatever deletes it: the release before this one removes a Problem without knowing this table.
-- `said_at` has no default: the API passes in every time.
CREATE TABLE solution_addresses_problem (
    solution_id uuid NOT NULL
        CONSTRAINT solution_addresses_problem_solution_id_fkey
        REFERENCES solutions (id) ON DELETE CASCADE,
    problem_id uuid NOT NULL
        CONSTRAINT solution_addresses_problem_problem_id_fkey
        REFERENCES problems (id) ON DELETE CASCADE,
    said_by uuid
        CONSTRAINT solution_addresses_problem_said_by_fkey
        REFERENCES members (id) ON DELETE SET NULL,
    said_at timestamptz NOT NULL,
    CONSTRAINT solution_addresses_problem_pkey PRIMARY KEY (solution_id, problem_id)
);

-- A Problem's Solutions, the oldest statement first. It also serves the reference to `problems`.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solution_addresses_problem_problem_id_said_at_idx
    ON solution_addresses_problem (problem_id, said_at);

-- The statements of one Member, which leaving the site clears.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX solution_addresses_problem_said_by_idx ON solution_addresses_problem (said_by);

-- One row per request sent to a host to check a Repository, whatever it answered, which the cap
-- of checks a day counts. The answer also serves the form's second step for up to an hour, so
-- the form is never trusted for what the host said (spec #333, "The Repository check").
-- `asked_path` is the path as the Member typed it, which a renamed Repository's canonical `path`
-- differs from. `host_repository_id`, `path` and `licence` are the host's answer, null when it
-- found no public Repository or could not answer.
-- Deleted with the Member, by any release. The hourly cleanup deletes rows older than a day.
-- `checked_at` has no default: the API passes in every time.
CREATE TABLE repository_checks (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    member_id uuid NOT NULL
        CONSTRAINT repository_checks_member_id_fkey REFERENCES members (id) ON DELETE CASCADE,
    checked_at timestamptz NOT NULL,
    host text NOT NULL CONSTRAINT repository_checks_host_is_known
        CHECK (host IN ('github.com', 'gitlab.com', 'codeberg.org')),
    asked_path text NOT NULL,
    host_repository_id bigint,
    path text,
    licence text,
    CONSTRAINT repository_checks_answer_is_whole CHECK (
        (host_repository_id IS NULL) = (path IS NULL)
        AND (licence IS NULL OR path IS NOT NULL)
    )
);

-- The cap, by Member and time, and the Member's latest checks. It also serves the reference to
-- `members`.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX repository_checks_member_id_checked_at_idx
    ON repository_checks (member_id, checked_at);

-- The hourly cleanup, by time.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX repository_checks_checked_at_idx ON repository_checks (checked_at);

-- One row per time a Member said that a Solution already on the site addresses a Problem, which
-- the cap on it counts. Its own table because undoing deletes the statement's row, and a loop of
-- saying and undoing must still meet the cap. The Member and the time, nothing else.
-- Deleted with the Member, by any release. The hourly cleanup deletes rows older than a day.
-- `said_at` has no default: the API passes in every time.
CREATE TABLE address_statements (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    member_id uuid NOT NULL
        CONSTRAINT address_statements_member_id_fkey REFERENCES members (id) ON DELETE CASCADE,
    said_at timestamptz NOT NULL
);

-- The cap, by Member and time. It also serves the reference to `members`.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX address_statements_member_id_said_at_idx ON address_statements (member_id, said_at);

-- The hourly cleanup, by time.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX address_statements_said_at_idx ON address_statements (said_at);

-- A Report is about one Problem or one Solution, and is deleted with it: its free text may quote
-- the post (ADR 0022). The release before this one always names a Problem, which the check
-- accepts.
ALTER TABLE reports
    -- The release before this one joins and filters on `problem_id` and never reads it back, so
    -- it skips a row where it is null.
    -- squawk-ignore ban-drop-not-null
    ALTER COLUMN problem_id DROP NOT NULL,
    ADD COLUMN solution_id uuid
        -- Validated at once: every row holds a null just added.
        -- squawk-ignore adding-foreign-key-constraint
        CONSTRAINT reports_solution_id_fkey REFERENCES solutions (id) ON DELETE CASCADE,
    -- Validated at once: `reports` holds a handful of rows in production, so the scan is instant.
    -- squawk-ignore constraint-missing-not-valid
    ADD CONSTRAINT reports_about_one_post CHECK (num_nonnulls(problem_id, solution_id) = 1);

-- Whether a client reported a Solution in the last 24 hours, as the index for a Problem answers.
-- It also serves the reference to `solutions`.
-- Not CONCURRENTLY, which a migration's transaction cannot run: `reports` holds a handful of rows.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX reports_solution_id_client_received_at_idx
    ON reports (solution_id, client, received_at);

-- A login on the way to proposing a Solution returns to the block that asks for one on the
-- Problem's page (`solucion-para-<number>`, the number written as for `problema-<number>`), and one
-- on the way to a Solution's own page returns to it (`solucion-<number>`).
-- Re-created under its own name in one statement, so no moment goes without it.
ALTER TABLE login_attempts
    -- A wider guarantee is added back under the same name in this statement.
    -- squawk-ignore ban-drop-constraint
    DROP CONSTRAINT login_attempts_destination_is_known,
    -- Validated at once: the table holds at most an hour of logins, so the scan is short.
    -- squawk-ignore constraint-missing-not-valid
    ADD CONSTRAINT login_attempts_destination_is_known
        CHECK (
            destination IN ('publicar', 'mas-votados')
            OR destination ~ '^(problema|solucion|solucion-para)-[1-9][0-9]{0,18}$'
        );

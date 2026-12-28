-- What Comments and Replies need (GLOSSARY.md; spec #480, "The tables"; ADRs 0029 and 0022). An
-- expand (ADR 0007): the release before this one names its columns in every read and write and
-- never names these tables. It removes a Problem or a Solution and erases a Member with plain
-- deletes, so every reference below says what its rows do then.
--
-- The limits of a Comment's text and the cap on its Replies are judged in the `domain` crate. So
-- is that a Reply hangs under a Comment of the same Post that is not itself a Reply, which the
-- adapter holds under a lock.
--
-- Altering `reports` and `departures`, and creating the references to `problems`, `solutions` and
-- `members`, lock those tables, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- Counts from 1, for the whole site (ADR 0029): a number is never given to another Comment,
-- whichever kind of Post it is under.
CREATE SEQUENCE comments_number_seq AS bigint;

-- A Comment under one Problem or one Solution, deleted with it, whatever deletes it.
--
-- `replies_to` is the Comment a Reply hangs under, null for one directly under the Post. Deleting
-- a Comment that still has Replies is refused: they are other Members' words, and stay.
-- `posted_by` is null once the Member left: the Comment stays, posted by nobody (ADR 0017).
-- `edited_at` is null until the first edit. The three columns of a hide are those of `problems`:
-- `hidden_note` is for maintainers, and the poster never sees it. `hidden_with_comment` says that
-- a Reply was Hidden together with the Comment above it, so that showing the two again leaves
-- alone a Reply Hidden for its own reason.
--
-- A removed Comment that has Replies leaves a placeholder: its row with no text, poster, date or
-- hide, which keeps its place in the thread by its number (ADR 0022). A row with no text is one.
-- `written_at` has no default: the API passes in every time.
CREATE TABLE comments (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    number bigint NOT NULL DEFAULT nextval('comments_number_seq')
        CONSTRAINT comments_number_key UNIQUE,
    problem_id uuid
        CONSTRAINT comments_problem_id_fkey REFERENCES problems (id) ON DELETE CASCADE,
    solution_id uuid
        CONSTRAINT comments_solution_id_fkey REFERENCES solutions (id) ON DELETE CASCADE,
    replies_to uuid CONSTRAINT comments_replies_to_fkey REFERENCES comments (id),
    text text CONSTRAINT comments_text_not_blank CHECK (btrim(text) <> ''),
    posted_by uuid
        CONSTRAINT comments_posted_by_fkey REFERENCES members (id) ON DELETE SET NULL,
    written_at timestamptz,
    edited_at timestamptz,
    hidden_at timestamptz,
    hidden_reason text CONSTRAINT comments_hidden_reason_is_known
        CHECK (hidden_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    hidden_note text,
    hidden_with_comment boolean NOT NULL DEFAULT false,
    CONSTRAINT comments_under_one_post CHECK (num_nonnulls(problem_id, solution_id) = 1),
    CONSTRAINT comments_written_or_placeholder CHECK (
        CASE WHEN text IS NULL
            THEN num_nonnulls(posted_by, written_at, edited_at, hidden_at) = 0
            ELSE written_at IS NOT NULL
        END
    ),
    CONSTRAINT comments_hidden_with_a_reason
        CHECK ((hidden_at IS NULL) = (hidden_reason IS NULL)),
    CONSTRAINT comments_hidden_note_only_when_hidden
        CHECK (hidden_note IS NULL OR hidden_at IS NOT NULL),
    CONSTRAINT comments_hidden_with_comment_only_a_hidden_reply
        CHECK (NOT hidden_with_comment OR (hidden_at IS NOT NULL AND replies_to IS NOT NULL))
);

-- Dropped with the column, as `problems_number_seq` is.
ALTER SEQUENCE comments_number_seq OWNED BY comments.number;

-- A Post's thread, oldest first, and its count of Comments. They also serve the references to
-- `problems` and `solutions`.
-- Not CONCURRENTLY, here and for each index below: its table is created empty in this file.
CREATE INDEX comments_problem_id_number_idx ON comments (problem_id, number);
CREATE INDEX comments_solution_id_number_idx ON comments (solution_id, number);

-- A Comment's Replies, oldest first. It also serves the reference to the Comment above.
CREATE INDEX comments_replies_to_number_idx ON comments (replies_to, number);

-- The per-Member counts of the caps on commenting, and a Member's own Comments. It also serves
-- the reference to `members`.
CREATE INDEX comments_posted_by_written_at_idx ON comments (posted_by, written_at);

-- The site-wide counts of the caps on commenting.
CREATE INDEX comments_written_at_idx ON comments (written_at);

-- A Removed Comment leaves this record, with no text, as a Removed post does in `removed_posts`
-- (ADR 0022). A table of its own: a Comment is not a Post, and its record names the one it was
-- under, by kind and number.
-- `written_at` is what the caps on commenting count by. `posted_by` is what lets a Removed
-- Comment count toward its Member's caps: the hourly cleanup clears it 24 hours after
-- `written_at`, and leaving the site at once; ON DELETE SET NULL is for a release older than this
-- one, after a rollback.
-- `removed_reason` is the reason category of a maintainer's removal, null for the Member's own.
-- `hidden_at` and `hidden_reason` are those of the hide when it was Hidden at the time.
-- No timestamp has a default: the API passes in every time.
CREATE TABLE removed_comments (
    number bigint CONSTRAINT removed_comments_pkey PRIMARY KEY,
    post_kind text NOT NULL CONSTRAINT removed_comments_post_kind_is_known
        CHECK (post_kind IN ('problem', 'solution')),
    post_number bigint NOT NULL,
    written_at timestamptz NOT NULL,
    removed_at timestamptz NOT NULL,
    posted_by uuid
        CONSTRAINT removed_comments_posted_by_fkey REFERENCES members (id) ON DELETE SET NULL,
    removed_reason text CONSTRAINT removed_comments_removed_reason_is_known
        CHECK (removed_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    hidden_at timestamptz,
    hidden_reason text CONSTRAINT removed_comments_hidden_reason_is_known
        CHECK (hidden_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    CONSTRAINT removed_comments_hidden_with_a_reason
        CHECK ((hidden_at IS NULL) = (hidden_reason IS NULL))
);

-- The per-Member counts of the caps on commenting. It also serves the reference to `members`.
CREATE INDEX removed_comments_posted_by_written_at_idx
    ON removed_comments (posted_by, written_at);

-- The site-wide counts of the caps on commenting, and the hourly cleanup.
CREATE INDEX removed_comments_written_at_idx ON removed_comments (written_at);

-- A Report is about one Problem, one Solution or one Comment, and is deleted with it: its free
-- text may quote it (ADR 0022). The release before this one always names a Post, which the wider
-- check accepts.
-- No index on `comment_id`: `reports` holds a handful of rows, and whether a client reported a
-- Comment in the last 24 hours is answered through `reports_client_received_at_idx`.
ALTER TABLE reports
    ADD COLUMN comment_id uuid,
    -- NOT VALID leaves no gap: every row there now holds the null just added, and every later
    -- write is held to it.
    ADD CONSTRAINT reports_comment_id_fkey
        FOREIGN KEY (comment_id) REFERENCES comments (id) ON DELETE CASCADE NOT VALID,
    -- A wider check replaces it in this statement.
    -- squawk-ignore ban-drop-constraint
    DROP CONSTRAINT reports_about_one_post,
    -- Validated at once: `reports` holds a handful of rows in production, so the scan is instant.
    -- squawk-ignore constraint-missing-not-valid
    ADD CONSTRAINT reports_about_one_subject
        CHECK (num_nonnulls(problem_id, solution_id, comment_id) = 1);

-- Whether the Member who left asked for their Comments to be Removed, so that a leave applied
-- again after a restored backup does the same (ADR 0017). False for every leave recorded before
-- this and by the release before this one. A constant default, so no row is rewritten.
ALTER TABLE departures ADD COLUMN comments_removed boolean NOT NULL DEFAULT false;

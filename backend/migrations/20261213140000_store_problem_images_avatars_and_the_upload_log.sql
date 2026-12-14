-- What Images on a Problem and the Avatar need (spec #281, "The tables"; ADR 0024). An expand
-- (ADR 0007): the release before this one names its columns in every read and write and never
-- names these tables, so it works on this schema as before. It removes a Problem and erases a
-- Member with plain deletes, so every reference below says what its rows do then; the objects
-- the rows pointed at wait in the private bucket for the hourly cleanup.
--
-- A key is 128 random bits from the operating system in lowercase hex, and becomes part of an
-- object's name in the store, so the schema refuses anything else.
--
-- Altering `members` and creating the references to `problems` and `members` lock those tables
-- for a moment, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- An Image on a Problem (GLOSSARY.md). It belongs to the post, not to the Member who added it,
-- so there is no Member column and leaving the site touches nothing here.
-- The row is the truth: its objects are written before it and deleted after it (ADR 0024).
-- `description` is what the poster typed for screen readers, at most 200 characters, or null.
-- `width` and `height` are those of the stored 1600 px version, which the pages put on the
-- `<img>`. `added_at` has no default: the API passes in every time.
-- Deleted with its Problem, whatever deletes it: the release before this one, after a
-- rollback, removes a Problem without knowing this table.
CREATE TABLE problem_images (
    key text PRIMARY KEY
        CONSTRAINT problem_images_key_is_128_bits_in_hex CHECK (key ~ '^[0-9a-f]{32}$'),
    problem_id uuid NOT NULL
        CONSTRAINT problem_images_problem_id_fkey REFERENCES problems (id) ON DELETE CASCADE,
    description text
        CONSTRAINT problem_images_description_at_most_200_characters
        CHECK (char_length(description) <= 200),
    width bigint NOT NULL CONSTRAINT problem_images_width_positive CHECK (width > 0),
    height bigint NOT NULL CONSTRAINT problem_images_height_positive CHECK (height > 0),
    added_at timestamptz NOT NULL
);

-- A Problem's Images in upload order: the time, then the key. It also serves the reference to
-- `problems` and the count of the three-Image limit.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX problem_images_problem_id_added_at_key_idx
    ON problem_images (problem_id, added_at, key);

-- A Member's Avatar, or null. On their own row, so erasing the Member erases it with no new
-- statement. A new Avatar is a new key; the old key's object is deleted after the row changes.
-- Nullable with no default, so no row is rewritten; the check scans `members`, which holds a
-- handful of rows, all null.
ALTER TABLE members ADD COLUMN avatar_key text
    CONSTRAINT members_avatar_key_is_128_bits_in_hex CHECK (avatar_key ~ '^[0-9a-f]{32}$');

-- One row per accepted upload of a picture, which the caps count (spec #281, "Caps"): a deleted
-- Image still counts and a refused file never does. Its own table because an Image's row is
-- gone when it is deleted (#161). Nothing more than the kind, the Member and the time, so it
-- keeps nothing of what was uploaded.
-- The hourly cleanup deletes rows older than a day, the longest window.
-- `member_id` is cleared when the Member's row is deleted, by any release, so their uploads
-- keep counting toward the site-wide caps and name nobody.
-- `uploaded_at` has no default: the API passes in every time.
CREATE TABLE picture_uploads (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    kind text NOT NULL CONSTRAINT picture_uploads_kind_is_known
        CHECK (kind IN ('image', 'avatar')),
    member_id uuid
        CONSTRAINT picture_uploads_member_id_fkey REFERENCES members (id) ON DELETE SET NULL,
    uploaded_at timestamptz NOT NULL
);

-- The per-Member caps, by time. It also serves the reference to `members`.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX picture_uploads_member_id_uploaded_at_idx
    ON picture_uploads (member_id, uploaded_at);

-- The site-wide caps and the hourly cleanup, by time.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX picture_uploads_uploaded_at_idx ON picture_uploads (uploaded_at);

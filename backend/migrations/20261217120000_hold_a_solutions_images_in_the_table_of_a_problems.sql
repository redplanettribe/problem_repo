-- A Solution's Images, in the table of a Problem's (spec #333, "The tables", second pull request;
-- ADR 0024). An expand (ADR 0007): the release before this one names its columns in every read
-- and write of `problem_images`, always names a Problem when it adds an Image, and never reads
-- `problem_id` back, so it works on this schema as before.
--
-- One table, not a second: the hourly cleanup deletes every object in the store that no row it
-- knows of points at. The release before this one reads the keys of this table, so after a
-- rollback it still counts a Solution's Image as pointed at and spares it; from a table it had
-- never heard of, every Image of a Solution would be erased within the hour.
-- The table keeps its name: renaming it would be a contract step for no gain.
--
-- Altering `problem_images` and creating the reference to `solutions` lock those tables for a
-- moment, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- An Image is on one Problem or one Solution, and is deleted with it, whatever deletes it: the
-- release before this one, after a rollback, removes a Solution without knowing it has Images.
-- Their objects then wait in the private bucket for the hourly cleanup.
ALTER TABLE problem_images
    -- The release before this one filters and joins on `problem_id` and never reads it back, so
    -- a row where it is null is on no Problem it shows, serves or erases.
    -- squawk-ignore ban-drop-not-null
    ALTER COLUMN problem_id DROP NOT NULL,
    ADD COLUMN solution_id uuid
        -- Validated at once: every row holds a null just added.
        -- squawk-ignore adding-foreign-key-constraint
        CONSTRAINT problem_images_solution_id_fkey REFERENCES solutions (id) ON DELETE CASCADE,
    -- Validated at once: a Problem holds at most three Images and the site has few Problems, so
    -- the scan is instant.
    -- squawk-ignore constraint-missing-not-valid
    ADD CONSTRAINT problem_images_on_one_post CHECK (num_nonnulls(problem_id, solution_id) = 1);

-- A Solution's Images in upload order: the time, then the key, as the index for a Problem
-- answers. It also serves the reference to `solutions` and the count of the three-Image limit.
-- Not CONCURRENTLY, which a migration's transaction cannot run: the table is small, as above.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX problem_images_solution_id_added_at_key_idx
    ON problem_images (solution_id, added_at, key);

-- A login on the way to voting returns to where the Vote was (spec #237): the destinations the
-- domain crate's LoginDestination lists are now the posting form (`publicar`), the list ordered
-- by Votes (`mas-votados`) and one Problem's page (`problema-<number>`, the number written as
-- the site writes it: digits, no leading zero, at most 19 of them, as a bigint has). Still
-- codes, never addresses, held to the list here so that login cannot be used as an open
-- redirect.
--
-- The release before this one stores only `publicar`, which the new check still accepts, and
-- reads a code it does not know as no destination, so after a rollback (ADR 0007) a login
-- started on the way to vote lands on the home page.
--
-- The check is re-created under its own name in one statement, so no moment goes without it.
-- `login_attempts` holds a row per login under way, each deleted within the hour, so the lock
-- is bounded rather than assumed free, and the scan is short.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

ALTER TABLE login_attempts
    -- A wider guarantee is added back under the same name in this statement.
    -- squawk-ignore ban-drop-constraint
    DROP CONSTRAINT login_attempts_destination_is_known,
    -- Validated at once: the table holds at most an hour of logins, so the scan is short.
    -- squawk-ignore constraint-missing-not-valid
    ADD CONSTRAINT login_attempts_destination_is_known
        CHECK (
            destination IN ('publicar', 'mas-votados')
            OR destination ~ '^problema-[1-9][0-9]{0,18}$'
        );

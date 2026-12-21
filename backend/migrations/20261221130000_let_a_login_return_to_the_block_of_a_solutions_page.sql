-- A login on the way to saying that a Solution addresses another Problem returns to the block of
-- the Solution's page that says it, `otro-problema-<number>` (spec #402, "Saying it addresses
-- another Problem, from the Solution's page"). An expand (ADR 0007): the release before this one
-- reads the code as none, so after a rollback such a login lands on the home page.
--
-- Altering `login_attempts` locks it, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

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
            OR destination ~ '^(problema|solucion|solucion-para|otro-problema)-[1-9][0-9]{0,18}$'
        );

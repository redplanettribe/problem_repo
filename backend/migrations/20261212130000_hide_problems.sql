-- A Problem a maintainer took out of view is Hidden (GLOSSARY.md, spec #202): it records when,
-- why and a note for maintainers, and all three are null while it is shown. Showing it again
-- clears them. Nullable columns with no default, so the code serving while this runs, which
-- names its columns, keeps working, and no row is rewritten (ADR 0007).
--
-- `hidden_reason` is one of the four reasons of a Report, by the names the domain crate gives
-- them. `hidden_note` is free text for maintainers; the poster never sees it. A reason is given
-- exactly when the Problem is Hidden, and a note only then.
--
-- No timeouts needed, and the checks need no NOT VALID: production's `problems` is empty, so
-- each lock is held for no time and each check scans nothing.
-- squawk-ignore require-lock-timeout, require-statement-timeout
ALTER TABLE problems
    ADD COLUMN hidden_at timestamptz,
    ADD COLUMN hidden_reason text CONSTRAINT problems_hidden_reason_is_known
        CHECK (hidden_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    ADD COLUMN hidden_note text;

-- squawk-ignore require-lock-timeout, require-statement-timeout, constraint-missing-not-valid
ALTER TABLE problems ADD CONSTRAINT problems_hidden_with_a_reason
    CHECK ((hidden_at IS NULL) = (hidden_reason IS NULL));

-- squawk-ignore require-lock-timeout, require-statement-timeout, constraint-missing-not-valid
ALTER TABLE problems ADD CONSTRAINT problems_hidden_note_only_when_hidden
    CHECK (hidden_note IS NULL OR hidden_at IS NOT NULL);

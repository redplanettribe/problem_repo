-- Every Problem's public number (ADR 0018): the address shows it, so it is never changed and
-- never given to another Problem; gaps are allowed, since a rolled-back insert burns one. The
-- UUID stays the primary key and the id in foreign keys. The column's default draws the next
-- number, so every insert gets one without naming it, and the code deployed now, which names its
-- columns and inserts nothing, keeps working.
--
-- One migration rather than an expand/contract split (ADR 0007): production's `problems` is
-- empty, so adding, filling and constraining the column in one transaction locks nothing anyone
-- waits on and scans nothing.

-- No timeouts needed, here and below: the table is empty in production.
-- squawk-ignore require-lock-timeout, require-statement-timeout
ALTER TABLE problems ADD COLUMN number bigint;

-- Counts from 1, for Problems alone; dropped with the column.
CREATE SEQUENCE problems_number_seq AS bigint OWNED BY problems.number;

-- Numbers follow the site's history (ADR 0018): oldest first, and the id settles a tie, so the
-- order is the same on every run.
UPDATE problems
SET number = numbered.number
FROM (
    SELECT id, row_number() OVER (ORDER BY created_at, id) AS number
    FROM problems
) AS numbered
WHERE problems.id = numbered.id;

-- Past every number given above, so the first insert never collides with a numbered row.
SELECT setval('problems_number_seq', coalesce(max(number), 0) + 1, false) FROM problems;

ALTER TABLE problems ALTER COLUMN number SET DEFAULT nextval('problems_number_seq');

-- An empty table is scanned at once, so no reader waits.
-- squawk-ignore adding-not-nullable-field
ALTER TABLE problems ALTER COLUMN number SET NOT NULL;

-- Building the index of an empty table holds its lock for no time.
-- squawk-ignore disallowed-unique-constraint
ALTER TABLE problems ADD CONSTRAINT problems_number_key UNIQUE (number);

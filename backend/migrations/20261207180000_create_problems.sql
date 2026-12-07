-- A Problem: a concrete need someone in the community has (GLOSSARY.md).
-- Minimal skeleton schema (spec #31); later changes follow expand/contract (ADR 0007).
CREATE TABLE problems (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    title text NOT NULL CONSTRAINT problems_title_not_blank CHECK (btrim(title) <> ''),
    description text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

-- Lists are newest first, with the id breaking ties between equal timestamps.
-- The table is created empty in this same transaction, so building the index locks nothing
-- anyone else uses and needs no timeouts.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX problems_created_at_id_idx ON problems (created_at DESC, id DESC);

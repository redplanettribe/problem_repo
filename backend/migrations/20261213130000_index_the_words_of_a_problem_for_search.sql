-- What keyword search needs on a Problem (spec #268, ADR 0023): the fold, a search text kept by
-- the database and its index. An expand (ADR 0007): the release before this one names its
-- columns in every read and write, so it never sees the new column, and the database fills it
-- on every write that release makes.
--
-- Adding the column rewrites `problems` under a lock, so the wait is bounded rather than
-- assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- The folding of ADR 0013, the `domain` crate's `fold_all`, letter for letter: lowercased with
-- `pg_unicode_fast` and never the database's locale, which is `C` and lowercases only ASCII,
-- then the accent removed from the Spanish letters and ñ read as n. `translate()` rather than
-- `unaccent()`, which is not immutable and depends on a dictionary file; `unaccent` stays
-- created and unused. A test in `tests/schema.rs` holds the two folds to the same answers.
CREATE FUNCTION search_fold(text) RETURNS text
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    RETURN translate(lower($1 COLLATE pg_unicode_fast), 'áéíóúüñ', 'aeiouun');

-- A Problem's words for search: the title at weight A, the Place at B, the description at C,
-- each twice, stemmed as written and stemmed folded, so `organizaciones` finds "organización"
-- and `nino` finds "niño" (ADR 0023). The text as written is lowercased with `pg_unicode_fast`
-- first, since the parser lowercases by the `C` locale and the stemmer does not recognise
-- `JARDÍN`. Generated, so an edit is found at once and the old text never.
-- The rewrite is safe: the table holds a few hundred rows at most, and it runs before the new
-- version serves.
-- squawk-ignore adding-field-with-default
ALTER TABLE problems ADD COLUMN search tsvector GENERATED ALWAYS AS (
    setweight(to_tsvector('spanish', lower(title COLLATE pg_unicode_fast)), 'A')
    || setweight(to_tsvector('spanish', search_fold(title)), 'A')
    || setweight(to_tsvector('spanish', lower(coalesce(place, '') COLLATE pg_unicode_fast)), 'B')
    || setweight(to_tsvector('spanish', search_fold(coalesce(place, ''))), 'B')
    || setweight(to_tsvector('spanish', lower(description COLLATE pg_unicode_fast)), 'C')
    || setweight(to_tsvector('spanish', search_fold(description)), 'C')
) STORED;

-- Not CONCURRENTLY, which a migration's transaction cannot run: the table holds a few hundred
-- rows at most, and the index is built before the new version serves.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX problems_search_idx ON problems USING gin (search);

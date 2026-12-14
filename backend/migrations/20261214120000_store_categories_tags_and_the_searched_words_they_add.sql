-- What Categories and Tags on a Problem need (spec #311, "The tables" and "Search"; ADR 0026).
-- An expand (ADR 0007): the release before this one names its columns in every read and write
-- and never names these tables or `classification`. It posts a Problem with no Category, which
-- is the state of every Problem from before this migration; it edits one without touching how
-- it is filed; it removes one with plain deletes, and the references below take its links
-- with it, leaving at most a Tag no Problem carries for a later release's cleanup.
--
-- The limits (one to three Categories, "Otro" alone, six Tags) and a Tag's shape are judged in
-- the `domain` crate, with the Problem's row locked on an edit; the schema does not repeat them.
--
-- Creating the references to `problems` and `members`, and rewriting `problems` for its search
-- text below, lock those tables, so the wait is bounded rather than assumed free.
SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- A Category (GLOSSARY.md): one of a fixed list maintainers change by a migration in a pull
-- request. The slug is in every address and never changes; the Spanish name may, and a rename's
-- migration also rewrites the `classification` of the Problems filed under it. `position` is
-- the order of the list. Unique, but checked at commit, so a later migration may renumber.
-- A Category is never deleted while a Problem is filed under it: the reference refuses it.
CREATE TABLE categories (
    slug text PRIMARY KEY
        CONSTRAINT categories_slug_is_lowercase_words CHECK (slug ~ '^[a-z]+(-[a-z]+)*$'),
    name text NOT NULL CONSTRAINT categories_name_not_blank CHECK (btrim(name) <> ''),
    position bigint NOT NULL
        CONSTRAINT categories_position_key UNIQUE DEFERRABLE INITIALLY DEFERRED
);

-- The twelve the site opens with, in the spec's order, "Otro" last.
INSERT INTO categories (slug, name, position) VALUES
    ('movilidad', 'Movilidad y transporte', 1),
    ('seguridad', 'Seguridad', 2),
    ('basura', 'Basura y reciclaje', 3),
    ('servicios-basicos', 'Agua y servicios básicos', 4),
    ('espacio-publico', 'Espacio público', 5),
    ('salud', 'Salud', 6),
    ('educacion', 'Educación', 7),
    ('medio-ambiente', 'Medio ambiente', 8),
    ('tramites', 'Trámites y gobierno', 9),
    ('economia', 'Economía y empleo', 10),
    ('comunidad', 'Comunidad y cultura', 11),
    ('otro', 'Otro', 12);

-- The Categories a Problem is filed under. Deleted with its Problem, whatever deletes it: the
-- release before this one, after a rollback, removes a Problem without knowing this table.
CREATE TABLE problem_categories (
    problem_id uuid NOT NULL
        CONSTRAINT problem_categories_problem_id_fkey REFERENCES problems (id) ON DELETE CASCADE,
    category_slug text NOT NULL
        CONSTRAINT problem_categories_category_slug_fkey REFERENCES categories (slug),
    PRIMARY KEY (problem_id, category_slug)
);

-- A list narrowed by a Category. It also serves the reference to `categories`.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX problem_categories_category_slug_problem_id_idx
    ON problem_categories (category_slug, problem_id);

-- A Tag (GLOSSARY.md): its folded form, by the folding of ADR 0013, is its identity, so of two
-- Members who type the same new Tag at once one creates it and the other reuses it. `display`
-- is the form the site shows. The row is deleted with the last Problem that carries it.
-- SQL never folds a Tag: the `domain` crate does, and queries compare stored folded forms.
CREATE TABLE tags (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    folded text NOT NULL CONSTRAINT tags_folded_key UNIQUE,
    display text NOT NULL
);

-- The Tags a Problem carries. Deleted with its Problem, for the same reason as above. A Tag
-- carried by a Problem cannot be deleted: the code takes it off its Problems first.
CREATE TABLE problem_tags (
    problem_id uuid NOT NULL
        CONSTRAINT problem_tags_problem_id_fkey REFERENCES problems (id) ON DELETE CASCADE,
    tag_id uuid NOT NULL CONSTRAINT problem_tags_tag_id_fkey REFERENCES tags (id),
    PRIMARY KEY (problem_id, tag_id)
);

-- A list narrowed by a Tag, the popular Tags and the cleanup of a Tag no Problem carries. It
-- also serves the reference to `tags`.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX problem_tags_tag_id_problem_id_idx ON problem_tags (tag_id, problem_id);

-- The folded forms a maintainer refused with `tag refuse`: a form that holds one is refused.
CREATE TABLE refused_tags (
    folded text PRIMARY KEY
);

-- What `tag merge` remembers: a Member who types `folded` gets the Tag displayed as `display`,
-- so the next poster does not undo the merge. The target is named by its display form, not its
-- id, since it need not exist yet and its row goes with its last Problem.
CREATE TABLE merged_tags (
    folded text PRIMARY KEY,
    display text NOT NULL
);

-- One row per Tag created, which the cap of new Tags a day counts (spec #311, "The cap"). Its
-- own table because a Tag's row is deleted with its last Problem, and a removed post must stay
-- countable (ADR 0019). The Member and the time, never the text, so it keeps no word of what
-- was typed. Deleted with the Member, by any release: a Member who leaves takes their rows.
-- The hourly cleanup deletes rows older than a day.
-- `created_at` has no default: the API passes in every time.
CREATE TABLE tag_creations (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    member_id uuid NOT NULL
        CONSTRAINT tag_creations_member_id_fkey REFERENCES members (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL
);

-- The cap, by Member and time. It also serves the reference to `members`.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX tag_creations_member_id_created_at_idx ON tag_creations (member_id, created_at);

-- The hourly cleanup, by time.
-- Not CONCURRENTLY: the table is created empty in this same transaction.
-- squawk-ignore require-concurrent-index-creation
CREATE INDEX tag_creations_created_at_idx ON tag_creations (created_at);

-- The words a Problem's Categories and Tags add to its search text: the Category names and
-- the Tags' display forms, separated by spaces. A stored generated column cannot read another
-- table, so the repository writes this one in the same transaction as the rows it mirrors; a
-- trigger, a write the code cannot see, was the other way and is not taken (spec #311
-- "Search"). Empty by default, which is right for every Problem from before this migration and
-- for every Problem the release before this one posts. A constant default, so no row is
-- rewritten.
ALTER TABLE problems ADD COLUMN classification text NOT NULL DEFAULT '';

-- The search text of migration 20261213130000, with `classification` at the weight of the
-- Place, lowercased and folded as the Place is (ADR 0023). Changed in place, so the column keeps
-- its place among the columns and its GIN index, which Postgres rebuilds.
-- Rewrites `problems` and its indexes under a lock: at most a few hundred rows, rewritten
-- before the new version serves, the wait and the run bounded above.
ALTER TABLE problems ALTER COLUMN search SET EXPRESSION AS (
    setweight(to_tsvector('spanish', lower(title COLLATE pg_unicode_fast)), 'A')
    || setweight(to_tsvector('spanish', search_fold(title)), 'A')
    || setweight(to_tsvector('spanish', lower(coalesce(place, '') COLLATE pg_unicode_fast)), 'B')
    || setweight(to_tsvector('spanish', search_fold(coalesce(place, ''))), 'B')
    || setweight(to_tsvector('spanish', lower(classification COLLATE pg_unicode_fast)), 'B')
    || setweight(to_tsvector('spanish', search_fold(classification)), 'B')
    || setweight(to_tsvector('spanish', lower(description COLLATE pg_unicode_fast)), 'C')
    || setweight(to_tsvector('spanish', search_fold(description)), 'C')
);

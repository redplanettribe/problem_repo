# Research: keyword search in Spanish on the production Postgres

Question: [#151](https://github.com/redplanettribe/problem_repo/issues/151), part of the map [#149](https://github.com/redplanettribe/problem_repo/issues/149).
Researched on 2026-12-11 against primary sources: the PostgreSQL 18 documentation and source tree (`REL_18_STABLE`), docs.sevalla.com, the Sevalla OpenAPI spec, the `sevalla/terraform-provider-sevalla` repository, snowballstem.org, the squawk docs, the sqlx 0.9.1 source, the `docker-library/postgres` Dockerfile, and this repository.
Prior Sevalla findings on the managed database are in [sevalla-terraform.md](sevalla-terraform.md), section 4.

Nothing here was run: no query was executed against production, the Compose stack or any other database.
Items marked **Unverified** could not be confirmed from a primary source, or are derived from reading an algorithm or a rule's documentation without running it; each says how to check it.

## 1. What the two databases are

| | Local Compose stack and CI | Production |
|---|---|---|
| Postgres | `postgres:18.7-trixie`, pinned by digest ([compose.yaml](../../compose.yaml), `.github/workflows/ci.yml`) | Sevalla managed PostgreSQL, `version = "18"`, size DB1 ([infra/production/main.tf](../../infra/production/main.tf)) |
| Role the migrations run as | `postgres`, a superuser | The one database user Sevalla creates, which "isn't a superuser" ([overview](https://docs.sevalla.com/databases/overview.md)) |
| Locale | `en_US.utf8` (`ENV LANG` in the [image's Dockerfile](https://github.com/docker-library/postgres/blob/master/18/trixie/Dockerfile)) | **Unverified:** not documented |
| Minor version | 18.7 | **Unverified:** Sevalla publishes only the major version |

- The production database was created by Terraform with no `extensions` block, so none of Sevalla's optional extensions is on ([infra/production/main.tf](../../infra/production/main.tf)).
- Sevalla cannot change a database's version after creation ([overview](https://docs.sevalla.com/databases/overview.md)), and changing `version` or `extensions` in Terraform replaces the database, deleting its data ([provider doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/database.md)).

## 2. Extensions on Sevalla

### What Sevalla documents

- Sevalla offers exactly three PostgreSQL extensions: pgvector and PostGIS as toggles on the create form, and pg_cron through the API's `extensions.enable_cron` ([create](https://docs.sevalla.com/databases/create.md), [OpenAPI](https://api.sevalla.com/v3/openapi.json), `extensions` on database creation).
  The Terraform provider exposes the same three and nothing else ([provider doc](https://github.com/sevalla/terraform-provider-sevalla/blob/main/docs/resources/database.md)).
- "You can turn the extensions on only when you create the database" ([create](https://docs.sevalla.com/databases/create.md)).
- "The database user can't create extensions" ([import and export PostgreSQL](https://docs.sevalla.com/databases/import-export/postgresql.md)).
  Sevalla's own guide shows the failure for pgvector on a database created without the toggle: `permission denied to create extension "vector"`, `HINT: Must be superuser to create this extension.` ([RAG guide](https://docs.sevalla.com/guides/ai/rag-pgvector.md)).
- No Sevalla page, guide or API field mentions `unaccent` or `pg_trgm`; the docs index has no page on extensions ([llms.txt](https://docs.sevalla.com/llms.txt)).
- Sevalla's hybrid search guide uses only built-in full-text search: a stored generated `tsvector` column, a GIN index, `websearch_to_tsquery` and `ts_rank_cd`, and it tells readers to swap `'english'` for another configuration from `pg_ts_config` ([hybrid search guide](https://docs.sevalla.com/guides/ai/hybrid-search.md)).
  So built-in full-text search with a named configuration is a documented, supported use of the managed database.

### What PostgreSQL says about `unaccent` and `pg_trgm`

- Both are "trusted": they "can be installed by non-superusers who have `CREATE` privilege on the current database" ([unaccent](https://www.postgresql.org/docs/18/unaccent.html), [pg_trgm](https://www.postgresql.org/docs/18/pgtrgm.html); `trusted = true` in [unaccent.control](https://github.com/postgres/postgres/blob/REL_18_STABLE/contrib/unaccent/unaccent.control) and [pg_trgm.control](https://github.com/postgres/postgres/blob/REL_18_STABLE/contrib/pg_trgm/pg_trgm.control)).
  pgvector's error above says "Must be superuser", which is what an untrusted extension reports, so it does not settle the question for trusted ones.
- `CREATE EXTENSION` works only if "the extension's supporting files" are installed on the server; `pg_available_extensions` lists what is ([CREATE EXTENSION](https://www.postgresql.org/docs/18/sql-createextension.html)).
  These modules ship outside the core server, "typically made available as a separate subpackage, such as `postgresql-contrib`" ([contrib](https://www.postgresql.org/docs/18/contrib.html)).
- `CREATE EXTENSION` registers the objects "in the current database only" ([contrib](https://www.postgresql.org/docs/18/contrib.html)), so it belongs in a migration, as `CREATE EXTENSION IF NOT EXISTS`.

### Unverified, and how to settle it

- **Unverified:** whether `unaccent` and `pg_trgm` can be created on the production database.
  It needs two things Sevalla does not document: the contrib files in its Postgres build, and `CREATE` privilege on the database for the database user.
  Sevalla's sentence "the database user can't create extensions" reads as a blanket no, but it is written about pgvector and PostGIS dumps.
- Three read-only queries settle it, run in the Database studio or over the external connection:

  ```sql
  SELECT version(), current_setting('lc_ctype'), current_setting('server_encoding');
  SELECT name, default_version, installed_version
  FROM pg_available_extensions WHERE name IN ('unaccent', 'pg_trgm');
  SELECT has_database_privilege(current_user, current_database(), 'CREATE');
  ```

- If either extension is missing, there is no documented way to add it: no toggle, no API field, and recreating the database would not help.
  The only route left would be Sevalla support.
- **Unverified:** that the local image ships the contrib modules.
  The `postgres` role there is a superuser, so privilege is not in question; the same `pg_available_extensions` query against `just dev`'s database confirms the files.
- A migration whose `CREATE EXTENSION` fails in production aborts the deploy while the previous version keeps serving, and turns `main` red ([ADR 0007](../adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)).
  The failure is safe but public, so run the three queries before a spec depends on an extension.

## 3. Built-in full-text search with the `spanish` configuration

Everything in this section is in core PostgreSQL and needs no extension.

### What `spanish` does to a word

- `spanish` uses the default parser and maps both ASCII words and words with other letters to the `spanish_stem` Snowball dictionary; numbers, URLs and email addresses go to `simple` ([snowball.sql.in](https://github.com/postgres/postgres/blob/REL_18_STABLE/src/backend/snowball/snowball.sql.in)).
- The parser's "notion of a 'letter' is determined by the database's locale setting, specifically `lc_ctype`"; its own example of a `word` token is `mañana` ([parsers](https://www.postgresql.org/docs/18/textsearch-parsers.html)).
  **Unverified:** production's `lc_ctype`, hence whether `ñ` and accented vowels are letters there exactly as they are locally; the first query in section 2 answers it, and a migration could assert it.
- PostgreSQL 18 changed full-text search and `pg_trgm` to use the cluster's default collation provider rather than always libc, which can change behaviour on clusters that default to ICU or builtin ([release notes](https://www.postgresql.org/docs/18/release-18.html)).
  That is one more reason to compare the two databases' locale settings.
- `spanish_stem` lowercases the word, drops it if it is in the stop word list, and only then stems it ([dict_snowball.c](https://github.com/postgres/postgres/blob/REL_18_STABLE/src/backend/snowball/dict_snowball.c); "`Snowball` stemmers first check the list of stop words", [dictionaries](https://www.postgresql.org/docs/18/textsearch-dictionaries.html)).
- **Stop words:** 313 words such as `de`, `que`, `el`, `para`, `con`, `no`, `sin`, in their correct spelling, accents included: `más`, `también`, `está`, `qué`, `sí` are in the list, while `mas`, `tambien`, `estan` and `si` are not ([spanish.stop](https://github.com/postgres/postgres/blob/REL_18_STABLE/src/backend/snowball/stopwords/spanish.stop)).
  A stop word leaves a gap in the positions, which changes ranks, and is otherwise absent from the `tsvector` ([dictionaries](https://www.postgresql.org/docs/18/textsearch-dictionaries.html)).
- **Stemming:** the Spanish algorithm strips noun and adjective suffixes (`-ación`, `-aciones`, `-idad`, `-mente`, `-ista`...), verb endings and plurals, so `jardines` and `jardín` share a lexeme ([Snowball Spanish stemmer](https://snowballstem.org/algorithms/spanish/stemmer.html)).
- **Accents:** the stemmer removes acute accents itself, as its last step, after suffixes are matched with their accents in place ([Snowball Spanish stemmer](https://snowballstem.org/algorithms/spanish/stemmer.html)).
  So `jardín` and `jardin` already become the same lexeme with no extension.
- **`ñ` and `ü`:** the stemmer leaves both alone ([Snowball Spanish stemmer](https://snowballstem.org/algorithms/spanish/stemmer.html)), so `año` and `ano` stay different lexemes, the distinction [ADR 0013](../adr/0013-usernames-are-unique-on-a-folded-form-and-never-reused.md) names.
- **The gap:** a word typed without its accent stems differently when the accent sits inside a suffix the stemmer looks for.
  PostgreSQL 18 bundles Snowball 2.2.0, whose Spanish suffix table has `ación`, `aciones` and `uciones` but not the unaccented `acion` and `ucion` that the current algorithm on snowballstem.org lists ([stem_UTF_8_spanish.c](https://github.com/postgres/postgres/blob/REL_18_STABLE/src/backend/snowball/libstemmer/stem_UTF_8_spanish.c)).
  **Unverified** (derived from the algorithm, not run): `organización` and `organizaciones` both give `organiz`, but `organizacion` gives `organizacion`, so someone searching "organizacion" would miss a **Problem** that says "organización".
  Words in `-ción` are common in Spanish and phone keyboards make dropped accents common, so this is the behaviour to test first:

  ```sql
  SELECT to_tsvector('spanish', 'organización organizaciones organizacion año ano jardín jardines');
  ```

### Building and indexing the `tsvector`

- `to_tsvector(regconfig, text)` is immutable; the one-argument form is only stable because it reads `default_text_search_config` ([pg_proc.dat](https://github.com/postgres/postgres/blob/REL_18_STABLE/src/include/catalog/pg_proc.dat)).
  Index expressions and generated columns accept only immutable functions ([CREATE INDEX](https://www.postgresql.org/docs/18/sql-createindex.html), [generated columns](https://www.postgresql.org/docs/18/ddl-generated-columns.html)), so always name the configuration, in the column and in the query.
- Two documented shapes ([tables and indexes](https://www.postgresql.org/docs/18/textsearch-tables.html)):
  - an expression index, `CREATE INDEX ... USING GIN (to_tsvector('spanish', title || ' ' || description))`, which is "simpler to set up" and "requires less disk space", and is used only by queries that repeat the same expression;
  - a stored generated column, `tsvector GENERATED ALWAYS AS (...) STORED`, plus a GIN index on it, where "searches will be faster, since it will not be necessary to redo the `to_tsvector` calls to verify index matches".
- In PostgreSQL 18 a generated column is virtual unless it says `STORED` ([generated columns](https://www.postgresql.org/docs/18/ddl-generated-columns.html)), so the keyword is required here.
- `setweight` labels lexemes `A` to `D`, "typically used to mark entries coming from different parts of a document, such as title versus body"; weighted vectors are joined with `||` ([controlling text search](https://www.postgresql.org/docs/18/textsearch-controls.html)).
  That expression is immutable too, so a title-over-description weighting fits in a generated column.
- "GIN indexes are the preferred text search index type"; they store lexemes without weights, so a query that filters by weight rechecks the row ([index types](https://www.postgresql.org/docs/18/textsearch-indexes.html)).
- Limits are far from a **Problem**'s size: a `tsvector` under 1 MB, positions up to 16,383, at most 256 positions per lexeme ([limitations](https://www.postgresql.org/docs/18/textsearch-limitations.html)).

### Querying and ranking

- `websearch_to_tsquery(config, text)` takes raw input: plain words are ANDed, `"quoted text"` is a phrase, `OR` and `-` work, other punctuation is ignored, and it "will never raise syntax errors, which makes it possible to use raw user-supplied input for search" ([controlling text search](https://www.postgresql.org/docs/18/textsearch-controls.html)).
  It suits a plain form field submitted with `GET`, with no client JavaScript (ADR 0001).
- `plainto_tsquery` ANDs the words and understands no syntax; `to_tsquery` understands operators and prefix matching but raises a syntax error on malformed input ([controlling text search](https://www.postgresql.org/docs/18/textsearch-controls.html)).
- **Unverified** (expected from how stop words are dropped, not found stated in the pages read, not run): a query made only of stop words, such as "para que", becomes an empty `tsquery` and matches nothing, so "no results" needs a case for it.
- `ts_rank` ranks by lexeme frequency and `ts_rank_cd` also by proximity; default weights are `{0.1, 0.2, 0.4, 1.0}` for D, C, B, A, and a normalization flag can divide by document length ([controlling text search](https://www.postgresql.org/docs/18/textsearch-controls.html)).
  "Ranking can be expensive since it requires consulting the `tsvector` of each matching document", which is no concern at this site's size.
- `ts_headline` returns an excerpt with matches wrapped in `<b>` by default, works from the original text and "can be slow", and its output "is not guaranteed to be safe for direct inclusion in web pages" ([controlling text search](https://www.postgresql.org/docs/18/textsearch-controls.html)).
  A server-rendered page that escapes text would have to choose other markers and split on them.

## 4. Accents and `ñ` beyond what the stemmer does

### With the `unaccent` extension

- `unaccent` is a filtering dictionary: placed before a stemmer in a configuration, it strips diacritics and hands the word on ([unaccent](https://www.postgresql.org/docs/18/unaccent.html)).
  The documented recipe copies a configuration and remaps `hword, hword_part, word` to `unaccent, <language>_stem`; here that would be `CREATE TEXT SEARCH CONFIGURATION es (COPY = spanish)` plus the `ALTER MAPPING`.
- Creating a configuration needs no superuser; "the user who defines a text search configuration becomes its owner" ([CREATE TEXT SEARCH CONFIGURATION](https://www.postgresql.org/docs/18/sql-createtsconfig.html)).
  `to_tsvector('es', ...)` stays immutable, so the custom configuration works in a generated column.
- The stock rules fold `ñ` to `n` and `ü` to `u` as well as the accented vowels ([unaccent.rules](https://github.com/postgres/postgres/blob/REL_18_STABLE/contrib/unaccent/unaccent.rules)).
  `año` and `ano` become one lexeme, the same folding ADR 0013 chose for **Usernames**.
  Keeping `ñ` needs a custom rules file on the server's disk, which a managed database does not allow.
- **Unverified** (derived, not run): `unaccent` in front of the bundled stemmer makes "organizacion" and "organización" agree, but hides the accented suffixes from the stemmer, so `organización` (now `organizacion`) and `organizaciones` (`organiz`) stop matching each other.
  It also lets accented stop words through: `más` becomes `mas`, which is not in the stop list.
  It trades one mismatch for another; which is worse for real searches is a question for the prototype.
- The `unaccent()` function is `STABLE`, not immutable ([unaccent--1.1.sql](https://github.com/postgres/postgres/blob/REL_18_STABLE/contrib/unaccent/unaccent--1.1.sql)), so it cannot appear directly in an index expression or a generated column; the dictionary inside a configuration can.

### Without any extension

- `translate(text, from, to)` and `lower` are built in and immutable (no `provolatile` override in [pg_proc.dat](https://github.com/postgres/postgres/blob/REL_18_STABLE/src/include/catalog/pg_proc.dat)), so `translate(lower(x), 'áéíóúü', 'aeiouu')` folds accents in a generated column or an index, and can keep `ñ` or fold it by choice.
- Folding the text before `to_tsvector('spanish', ...)`, on both the stored side and the query side, gives the same result as the `unaccent` configuration, the same suffix trade-off included, with no dependency on Sevalla.
- The `domain` crate already folds **Usernames** in Rust (ADR 0013), but a generated column cannot call Rust, so search folding would live in SQL, or in a column the use case writes.

## 5. Typos and partial words

- Core full-text search matches whole lexemes: a misspelled word "will not be matched directly by the full text search mechanism" ([pg_trgm](https://www.postgresql.org/docs/18/pgtrgm.html)).
- **Partial words, built in:** `to_tsquery` accepts `word:*`, which "will match any word in a `tsvector` that begins with the given string" ([controlling text search](https://www.postgresql.org/docs/18/textsearch-controls.html)).
  `websearch_to_tsquery` and `plainto_tsquery` do not recognise it, so prefix search means building a `to_tsquery` string from sanitised input in the API.
  It matches beginnings only, and **Unverified:** how the stemmer treats the unfinished prefix.
- **Typos, with `pg_trgm`:**
  - `similarity(a, b)` compares whole strings; `word_similarity(a, b)` compares the first against the best-matching stretch of the second, the fit for a short search against a long description; thresholds default to 0.3 and 0.6 ([pg_trgm](https://www.postgresql.org/docs/18/pgtrgm.html)).
  - GIN and GiST operator classes (`gin_trgm_ops`, `gist_trgm_ops`) index those operators and also `LIKE`, `ILIKE` and regular expressions that are not left-anchored, so `ILIKE '%agu%'` becomes indexable; "a pattern with no extractable trigrams will degenerate to a full-index scan" ([pg_trgm](https://www.postgresql.org/docs/18/pgtrgm.html)).
  - Comparisons are case-insensitive, and the page says nothing about accents, so `á` and `a` count as different characters unless the indexed expression folds them, which needs an immutable expression such as the `translate` one above.
  - The documented way to combine it with full-text search is a separate table of the distinct words in the documents, built with `ts_stat` and the `simple` configuration, indexed with trigrams and used to suggest a spelling ("did you mean"); it "will need to be periodically regenerated" ([pg_trgm](https://www.postgresql.org/docs/18/pgtrgm.html)).
- Without `pg_trgm`, core PostgreSQL has no typo tolerance; unindexed `ILIKE '%...%'` over title and description is a sequential scan, which is fast while there are few **Problems** and **Solutions**.

## 6. Migrations: expand/contract and squawk

Local facts: sqlx wraps each migration in a transaction and `backend/.squawk.toml` sets `assume_in_transaction = true` and `pg_version = "18.0"`; squawk 2.75.0 lints only the migrations a branch adds ([justfile](../../justfile), [Dockerfile](../../Dockerfile)).

- **Everything search needs is additive**, so it is an expand step with no contract step: a new column, a new index, a new configuration or a new extension breaks no code already deployed.
  The current query macros name their columns (none uses `SELECT *`), and a generated column cannot be written, so old code neither sees nor fills it.
- **A stored generated column on the existing `problems` table** rewrites "the entire table and its indexes" under an `ACCESS EXCLUSIVE` lock ([ALTER TABLE](https://www.postgresql.org/docs/18/sql-altertable.html)).
  squawk's `adding-field-with-default` flags it: "Adding a stored generated column in Postgres will cause a table rewrite", and suggests a trigger instead ([rule](https://squawkhq.com/docs/adding-field-with-default)).
  With the table as small as it is before the site opens, the rewrite is instant, so the honest answer is `-- squawk-ignore adding-field-with-default` with that justification.
  **Unverified:** that squawk 2.75.0 fires this rule for this statement; `just check-backend` on the branch shows it.
- **A new table** (`solutions` does not exist yet) can carry the column in its `CREATE TABLE`: nothing to rewrite, and `require-concurrent-index-creation` "ignores indexes added to tables created in the same transaction" ([rule](https://squawkhq.com/docs/require-concurrent-index-creation)).
  The existing migrations still silence `require-lock-timeout` and `require-statement-timeout` on such indexes, so expect to do the same.
- **A GIN index on the existing `problems` table:** squawk asks for `CREATE INDEX CONCURRENTLY`, which cannot run in a transaction ([CREATE INDEX](https://www.postgresql.org/docs/18/sql-createindex.html)).
  sqlx skips the transaction for a file that starts with `-- no-transaction` (sqlx-core 0.9.1, `migrate/source.rs`), and ADR 0007 requires such a file to hold one statement and document its manual recovery: a failed concurrent build leaves an invalid index to drop and retry.
  **Unverified:** how squawk treats that file while `assume_in_transaction = true`; `ban-concurrent-index-creation-in-transaction` may need an ignore.
  The alternative is a plain `CREATE INDEX` with `-- squawk-ignore require-concurrent-index-creation`, justified by the table's size; it blocks writes, not reads, for the length of the build.
- **An expression index instead of a column** avoids the rewrite and the squawk rule about columns, at the cost of repeating the exact expression in every query.
- **`CREATE EXTENSION IF NOT EXISTS`** in a migration is additive; squawk has no rule against creating an extension (it has `ban-drop-extension` and `ban-alter-extension`, [rules](https://squawkhq.com/docs/rules)).
- **Changing the search later** is where expand/contract returns.
  `ALTER COLUMN ... SET EXPRESSION` rewrites the stored values ([ALTER TABLE](https://www.postgresql.org/docs/18/sql-altertable.html)) and squawk has `ban-alter-generated-expression`; altering a configuration's mapping in place is not documented to recompute `tsvector`s already stored (**Unverified**, and the reason the docs insist an index must not depend on a changeable setting).
  The safe path for a new configuration or weighting is a new column and index (expand), code that reads it, then dropping the old one (contract).
- A rollback runs older code on the newer schema (ADR 0007); extra columns, indexes, configurations and extensions do not disturb it.

## 7. sqlx offline checking

- `cargo sqlx prepare` describes each query against a live database and saves the result in `.sqlx/`; `--check` fails when that data is stale ([sqlx-cli README](https://github.com/launchbadge/sqlx/blob/main/sqlx-cli/README.md)).
  Here it runs against a scratch database built from the migrations alone ([justfile](../../justfile)), so every object a search query names (column, configuration, extension) must come from a migration, never from the seed or a manual step.
- That scratch database is on the local or CI server, where the role is a superuser, so a `CREATE EXTENSION` migration passes `just check` and `just gen` whatever Sevalla allows.
  Green checks say nothing about production; only section 2's queries do.
- sqlx-postgres 0.9.1 has no Rust type for `tsvector`, `tsquery` or `regconfig` (no mention in its source), so the query macros cannot return those columns.
  Keep the `tsvector` column out of every select list, which the current explicit column lists already do, and use it only in `WHERE` and `ORDER BY`.
- The search text is an ordinary `text` parameter to `websearch_to_tsquery('spanish', $1)`; `ts_rank` returns `real` and `similarity` returns `real`, which map to `f32`.
- After adding the migration and the query, `just gen` rewrites `.sqlx/`.

## Implications for this project

- **What can be relied on today, in both databases:** built-in full-text search with a named configuration (`spanish` or a copy of it), stored generated `tsvector` columns, GIN indexes, `websearch_to_tsquery`, `ts_rank`, and prefix matching through `to_tsquery`.
  Sevalla's own guide uses the same pieces.
- **What cannot be relied on yet:** `unaccent` and `pg_trgm` in production.
  Run the three queries in section 2 against the production database before the search spec chooses them; a maintainer with dashboard access can do it in minutes.
- **Accents do not require `unaccent`:** the Spanish stemmer already drops them, and an immutable `translate` fold covers the rest.
  The open point is the `-ción` family when typed without the accent, on which the bundled stemmer and accent folding fail in different ways; settle it by running a list of real Quito phrasings through both in the prototype.
- **`ñ`:** plain `spanish` keeps `ñ` distinct from `n`; `unaccent`'s stock rules fold it, and a `translate` fold can go either way.
  This is a product decision for the search ticket, with ADR 0013 as the precedent for folding.
- **Typos:** only `pg_trgm` gives typo tolerance.
  If Sevalla lacks it, the site opens with stemmed, accent-tolerant, whole-word search plus optional prefix matching, and typo tolerance waits.
- **Migrations:** search is an expand-only change.
  `solutions` can be born with its search column; `problems` needs either an ignored squawk rule for the rewrite of a tiny table or an expression index.
  Doing it before the site opens keeps both trivially cheap.
- **Size:** DB1 has 0.25 GB of memory and 1 GB of storage ([sevalla-terraform.md](sevalla-terraform.md)); a GIN index over short Spanish texts is small beside that, and resizing DB1 deletes its backups (ADR 0004), so nothing here should prompt a resize.

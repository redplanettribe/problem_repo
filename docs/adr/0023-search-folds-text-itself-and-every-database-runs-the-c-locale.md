# Search folds text itself, and every database runs the C locale

Keyword search over **Problems** and **Solutions** uses Postgres full-text search in the `spanish` configuration, with `pg_trgm` behind it for a search that finds nothing.
The production database on Sevalla has the `C` locale, where lowercasing touches only ASCII: `JARDÍN` is neither lowercased nor stemmed, and `pg_trgm` drops every accented letter.
So search never relies on the database's default locale: it lowercases with the `pg_unicode_fast` collation and removes accents itself, and the local and CI databases are created with the `C` locale so that `just check` sees what production sees.
The design is resolved in [issue #164](https://github.com/redplanettribe/problem_repo/issues/164), on facts from [issue #151](https://github.com/redplanettribe/problem_repo/issues/151) and [issue #168](https://github.com/redplanettribe/problem_repo/issues/168).

## Considered Options

- **Trusting the default locale**: the shortest SQL, and it passes every test on a database created with `en_US.utf8`, as the local and CI ones were, while failing in production on any capital letter with an accent.
- **Changing production's locale**: a database's locale is fixed when it is created, and Sevalla offers no setting for it, so this means a new database and a migration of the data.
- **Stemming the text as typed, accents kept**: `organizacion` typed without its accent does not find "organización", and `nino` does not find "niño"; people typing on a phone drop both.
- **Stemming only the folded text**: finds those, but the Spanish stemmer needs the accent to recognise "-ción", so `organizaciones` stops finding "organización".
- **Keeping ñ distinct from n**: avoids `ano` finding "año", at the cost of `banos` not finding "baños"; [ADR 0013](0013-usernames-are-unique-on-a-folded-form-and-never-reused.md) already reads ñ as n for a **Username**, and one rule for the site is easier to explain.
- **Blending trigram similarity into every search**: tolerates typos everywhere, but `perro` scores 0.50 against "Un niño perdido", so ordinary results would carry false matches.

## Consequences

- The folded form of a text is lowercased with `pg_unicode_fast`, with accents removed and ñ read as n, the rule ADR 0013 uses for a **Username**.
- A post is indexed, and a query is matched, on the stemmed original and the stemmed folded form together, which never does worse than stemming the original alone.
  One known miss remains: `organizacion` without its accent finds "organización" but not "organizaciones".
- Trigram similarity runs on the folded form, and only for a kind of post whose exact search found nothing.
- `unaccent()` is not immutable, so a generated column or an index needs an immutable wrapper around it, or a `translate()` fold.
- The migration that creates `unaccent` and `pg_trgm` is the first proof that production allows it: both are trusted and the database user has `CREATE`, but the statement has not been run there.
  It fails safe under [ADR 0007](0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md), since migrations run before the new version serves.
- The local and CI databases are created with `--locale=C`; a developer's existing volume keeps its old locale until `just db-reset` recreates it, which the search spec must make sure of.
- Sorting text by the default collation is now byte order everywhere, so any query that orders by a text column for people to read names a collation.
- Every call to a text search function names `'spanish'`, because production's default configuration is `english`.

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
- Amended 2026-12-13, by [spec #268](https://github.com/redplanettribe/problem_repo/issues/268), for **Problems**:
  - The fold is `translate()` in an immutable function, `search_fold`, which lowercases with `pg_unicode_fast` and reads the Spanish accented letters and ñ as their bare letters, as the `domain` crate's fold does; a test holds the two to the same answers.
    `unaccent` stays created and unused, since it is not immutable and depends on a dictionary file.
  - A search that matches nothing exactly, and whose words are not all filler, offers similar **Problems**: `word_similarity` of the folded words against the folded title and the folded **Place**, never the description, the better of the two, scanned with no trigram index yet.
  - The threshold is 0.52, `SIMILAR_PROBLEMS_THRESHOLD`, fixed against the sample of titles and typos in `tests/similar_problems.rs`, within the 0.45 to 0.6 the spec allows and below the 0.55 it started from.
    Scores are shares of a word's trigrams, so they fall on fractions: every word in the sample that must find nothing scores at most one half (`perro` against "perdido", `playa` against "Plaga"), and typos of long words score just above it (`medizinas` 0.54, `pavimetnar` 0.545), which 0.55 lost.
    It accepts as misses a typo that keeps half of a word's trigrams or fewer, which a swapped pair or a changed first letter does to most short words, such as `bisicleta`, `fubtol` and `mazcotas`; the comment beside the constant lists every miss the sample holds.
    A word related to a title, not a typo of it, can pass: `futbolista` finds "fútbol" and `electricidad` finds "eléctricos".
    The known miss above, `organizacion` and "organizaciones", stays a miss of the exact search, and comes back as similar when no other **Problem** matches and the word is in a title or a **Place**.
  - `just check-backend` refuses a database server in another locale before the tests run, and `just db-reset` recreates one in the `C` locale, which settles what this record asked of the search spec.
  - A search, its count and its similar **Problems** run in one transaction under a 2-second statement timeout, so a costly search fails like any other read instead of holding a connection.
- Amended 2026-12-14, by [spec #311](https://github.com/redplanettribe/problem_repo/issues/311), for a **Problem's** **Categories** and **Tags** ([ADR 0026](0026-maintainers-define-categories-and-members-create-tags.md)):
  - The searched text now includes a column the application maintains: `problems.classification`, the names of the Problem's Categories in the list's order, then its Tags' display forms, separated by spaces, empty for a Problem with neither.
    The generated `search` column reads it at the weight of the **Place**, lowercased and folded as the Place is; the search query, the trigram fallback, which still reads only the title and the Place, the threshold and the 2-second timeout are unchanged.
  - A stored generated column cannot read another table, so the repository rewrites `classification` from the tables, in the same transaction as every write of them: posting, editing, and `backend tag refuse` and `backend tag merge` for each Problem they touch.
    A migration that renames a Category rewrites it for the Problems filed under that Category; [`docs/maintainers.md`](../maintainers.md#adding-or-renaming-a-category) says how.
  - A trigger was the other way, and is not taken: no table of the site has one, and a write the code cannot see is what [ADR 0010](0010-clean-code-and-a-pragmatic-dependency-rule.md) keeps out.
    The cost is that `classification` is a copy, which goes stale without an error if a new write of a Problem's Categories or Tags forgets it; `tests/schema.rs` rebuilds it for every sample Problem of the seed from the tables and compares, which guards only what the seed exercises.
- Amended 2026-12-17, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333), for **Solutions**:
  - A **Solution's** generated `search` column holds its name at weight A, its **Repository's** path at B and its description at C, the name and the description as written and folded.
    Postgres reads `owner/name` as one token, a file path, so the path is held three times: whole, with each `/` a space, and with every separator a space.
    The owner, the **Repository's** name and one word of that name each find it.
  - Postgres reads what a person types the same way, and `owner/name` typed after another word as a phrase ending in `/name`, which nothing holds.
    So the search of **Solutions** reads the words a second time with every `/` typed made a space, and a path is found by its parts, all of them or some.
    A **Solution** matching either reading is found, since a name or a description may hold a word with a `/` of its own: "CI/CD" is one token.
    One known miss: a name with a hyphen and a dot, `mapa-basura.js`, is found whole and by `mapa` or `basura`, and not by `mapa-basura` alone, which comes back as similar instead.
  - **Where to use it**, who posted it and the titles of its **Problems** are not searched.
  - The fallback compares the folded words with the folded name and the folded last part of the path, the better of the two, never the owner nor the description, at the threshold of **Problems**, 0.52.
    Checked against the dev seed's names in `tests/similar_solutions.rs`: typos of words of five letters or more score above one half (`quaderno` 0.67, `pradas` 0.57, `virtal` 0.57), and a word that only starts alike scores one half or less (`paraditas` 0.50, `vivero` 0.43), so **Solutions** need no threshold of their own.
    The misses are of the kind accepted for **Problems**: a swapped pair in a short word (`cuadreno`, `rustas`, `fial`) and three words typed as one (`busesenvivo`).
  - The two kinds are searched apart, each with its own count of exact matches and its own fallback; the 2-second timeout holds for each, and the words are stored nowhere.
- Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402), for a **Solution's** own **Categories** and **Tags** ([ADR 0027](0027-solutions-carry-their-own-categories-tags-and-votes.md)):
  - A **Solution's** searched words also hold the names of its **Categories** and its **Tags'** display forms, in the column `solutions.classification`, as `problems.classification` holds a **Problem's**.
    Its `search` column reads them at weight B, that of its **Repository's** path, lowercased and folded, so a match on them ranks between one on the name and one on the description, as for a **Problem**.
    The fallback still compares the name and the last part of the path alone.
  - One function of the repository, `classify`, builds the words of both kinds from the tables, and posting and editing a **Solution** call it in their own transaction, as `backend tag refuse` and `backend tag merge` do for each **Solution** they touch.
    A migration that renames a **Category** rewrites them for the **Solutions** filed under it too; [`docs/maintainers.md`](../maintainers.md#adding-or-renaming-a-category) gives the statement for both kinds, and `tests/schema.rs` runs it as written there, and rebuilds the words of the seed's sample **Solutions** as it does those of its **Problems**.

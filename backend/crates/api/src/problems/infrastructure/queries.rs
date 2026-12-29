use std::collections::HashMap;

use domain::images::ImageKey;
use domain::members::MemberId;
use domain::problems::Tag;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::read_models::{
    AddressedOnCardReadModel, AddressedProblemReadModel, CategoryReadModel, FiledCategoryReadModel,
    PostTitleReadModel, PostedByMemberCountReadModel, ProblemReadModel, ProblemSearchReadModel,
    ProblemSitemapEntryReadModel,
};

/// Runs a sqlx macro over the Problems a read shows: the one place that decides which those
/// are, so every read of a Problem agrees on it. Anyone sees every Problem not **Hidden**; the
/// **Member** a **Hidden** one is **posted by** sees it too, and nobody else does, so once they
/// leave the site and `posted_by` is cleared nobody sees it at all. A **Removed** Problem needs
/// no condition here: its row is deleted, and only a record with no content is left (ADR 0022).
///
/// Written `visible_problems!(query_as!(...))`, it is what anyone sees. Written
/// `visible_problems!(to reader, query_as!(...))`, with `reader` the `Option<Uuid>` of the
/// Member asking, it is what that reader sees, and `reader` is bound to `$1`, so the query's own
/// arguments start at `$2`.
///
/// It splices `FROM problems WHERE <visible>` between the query's two literals, so the second
/// one opens with `AND` or with what follows a `WHERE`. A macro, not a function or a constant,
/// because sqlx checks a query at compile time only when it is written as literals.
macro_rules! visible_problems {
    (query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!($out, $select + " FROM problems WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    (query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!($select + " FROM problems WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    // `posted_by = NULL` is never true, so a Hidden Problem posted by nobody, or a reader who is
    // nobody, matches no row.
    (to $reader:expr, query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!(
            $out,
            $select + " FROM problems WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
    };
    (to $reader:expr, query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!(
            $select + " FROM problems WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
    };
}

/// The order of the list of either kind of post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOrder {
    /// Newest first.
    Newest,
    /// Most **Votes** first, equal counts newest first.
    Votes,
}

/// What narrows the list of either kind of post: at most one **Category** and one **Tag**, both
/// when both are given.
#[derive(Debug, Clone, Copy)]
pub struct ListNarrowing<'a> {
    /// The slug of the Category its posts are filed under.
    pub category: Option<&'a str>,
    /// The Tag its posts carry, compared by the folded form the `domain` crate gave it:
    /// SQL compares stored folded forms and never folds a Tag.
    pub tag: Option<&'a Tag>,
}

/// At most `limit` visible Problems `narrowing` keeps, after skipping `offset`, in `order`,
/// each with whether `reader` holds a **Vote** on it. Either order ends newest first, and the
/// id breaks ties between equal timestamps. A Problem filed under no **Category** is in no
/// list narrowed by one.
pub async fn list(
    pool: &PgPool,
    order: ListOrder,
    narrowing: ListNarrowing<'_>,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    // One query for both orders, since sqlx checks only literals: ordered newest first, the
    // first key is null for every row and orders nothing. So with the narrowing: a condition
    // left out is a null parameter, which keeps every row.
    visible_problems!(query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $3, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $3)
                AS "voted_by_me!""#,
        "AND ($5::text IS NULL OR EXISTS (SELECT 1 FROM problem_categories
                WHERE problem_id = problems.id AND category_slug = $5))
         AND ($6::text IS NULL OR EXISTS (SELECT 1 FROM problem_tags JOIN tags ON tags.id = tag_id
                WHERE problem_id = problems.id AND folded = $6))
         ORDER BY CASE WHEN $4 THEN (SELECT count(*) FROM votes WHERE problem_id = problems.id)
            END DESC NULLS LAST, created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        limit,
        offset,
        reader,
        order == ListOrder::Votes,
        narrowing.category,
        narrowing.tag.map(Tag::folded),
    ))
    .fetch_all(pool)
    .await
}

/// The number of visible Problems `narrowing` keeps, across every page.
pub async fn count(pool: &PgPool, narrowing: ListNarrowing<'_>) -> Result<i64, sqlx::Error> {
    // The narrowing repeats `list`'s, since sqlx checks only literals and cannot share one.
    visible_problems!(query_scalar!(
        r#"SELECT count(*) AS "count!""#,
        "AND ($1::text IS NULL OR EXISTS (SELECT 1 FROM problem_categories
                WHERE problem_id = problems.id AND category_slug = $1))
         AND ($2::text IS NULL OR EXISTS (SELECT 1 FROM problem_tags JOIN tags ON tags.id = tag_id
                WHERE problem_id = problems.id AND folded = $2))",
        narrowing.category,
        narrowing.tag.map(Tag::folded),
    ))
    .fetch_one(pool)
    .await
}

/// How long the database may spend on one search, its count included, before it is cancelled
/// and the search fails like any other read: a costly search cannot hold a connection (spec
/// #268, "Limits and logs").
const SEARCH_STATEMENT_TIMEOUT: &str = "2s";

/// How similar the words must be to a Problem's title or **Place**, as `word_similarity` of
/// their folded forms scores it from 0 to 1, for the Problem to be offered when nothing matched
/// exactly (spec #268, "Similar Problems").
///
/// Fixed against the sample in `tests/similar_problems.rs`, within the 0.45 to 0.6 the spec
/// allows. Scores are shares of a word's trigrams, so they fall on fractions: every word there
/// that must find nothing scores at most one half (`perro` against "perdido", `playa` against
/// "Plaga"), and typos of long words score just above it (`medizinas` 0.54 and `pavimetnar`
/// 0.545, which the starting value of 0.55 lost). So the line sits just above one half.
///
/// The misses it accepts: a typo that keeps only half of a word's trigrams, or fewer. A swapped
/// pair or a changed first letter does that to most short words: `bisicleta` (0.46),
/// `arvoles` (0.45), `ranpas` (0.40), `cunbaya` (0.45), `fubtol` (0.29), `trasnporte` (0.47),
/// `ilimunacion` (0.42), and `mazcotas`, `refujio`, `escuala`, `dicoteca` and `cayejeros`
/// (0.50 each). A word related to a title, not a typo of it, can pass: `futbolista` finds
/// "fútbol" (0.545) and `electricidad` finds "eléctricos" (0.62).
pub const SIMILAR_PROBLEMS_THRESHOLD: f32 = 0.52;

/// The most similar Problems a search offers, on one page: a hint, not a list to page through.
pub const SIMILAR_PROBLEMS_MAX: u32 = 20;

/// At most `limit` of the Problems anyone sees that hold every one of `words`, after skipping
/// `offset`, best match first, and how many there are across every page, each with whether
/// `reader` holds a **Vote** on it and posted it, which is all the reader changes.
///
/// `words` are read with `websearch_to_tsquery`, so a quoted phrase and `-palabra` work, twice:
/// lowercased with `pg_unicode_fast` and folded with `search_fold`, the two ways the `search`
/// column holds a Problem's words, and a Problem matching either is found. The better of the
/// two ranks orders them, the title weighing more than the **Place** and the Place more than
/// the description; equal ranks are newest first, then by id, as the list breaks ties. Filler
/// words make both queries empty, and an empty query matches nothing.
///
/// A Problem matching either query is found, so `-palabra` typed with an accent leaves out
/// only the Problems that wrote it with one: `agua -árbol` still finds "arbol" written bare.
///
/// When nothing matches, the search falls back to [`similar`] Problems instead, whatever
/// `limit` and `offset` say, compared with the words left out by a minus removed, since a
/// Problem similar to `-basura` is one the person excluded. When what is left is nothing, or
/// only filler words, it does not fall back.
///
/// Every statement runs in one transaction under [`SEARCH_STATEMENT_TIMEOUT`], set for it
/// alone, the fallback included.
pub async fn search(
    pool: &PgPool,
    words: &str,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<ProblemSearchReadModel, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    let mut transaction = begin_search(pool).await?;
    let problems = visible_problems!(query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $3, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $3)
                AS "voted_by_me!""#,
        "AND (search @@ websearch_to_tsquery('spanish', lower($4::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($4::text)))
         ORDER BY greatest(
                ts_rank(search, websearch_to_tsquery('spanish', lower($4::text COLLATE pg_unicode_fast))),
                ts_rank(search, websearch_to_tsquery('spanish', search_fold($4::text)))
            ) DESC, created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        limit,
        offset,
        reader,
        words,
    ))
    .fetch_all(&mut *transaction)
    .await?;
    let total = visible_problems!(query_scalar!(
        r#"SELECT count(*) AS "count!""#,
        "AND (search @@ websearch_to_tsquery('spanish', lower($1::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($1::text)))",
        words,
    ))
    .fetch_one(&mut *transaction)
    .await?;
    let found = if total > 0 {
        ProblemSearchReadModel::Matched { problems, total }
    } else {
        match words_to_compare(&mut transaction, words).await? {
            Some(kept) => {
                ProblemSearchReadModel::Similar(similar(&mut transaction, &kept, reader).await?)
            }
            None => ProblemSearchReadModel::Matched { problems, total },
        }
    };
    transaction.commit().await?;
    Ok(found)
}

/// A transaction every statement of which is cancelled past [`SEARCH_STATEMENT_TIMEOUT`]: what
/// a search of either kind of post runs in, its count and its fallback included.
pub async fn begin_search(pool: &PgPool) -> Result<sqlx::PgTransaction<'static>, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    // `set_config` with `true` is `SET LOCAL`, which takes no parameter.
    sqlx::query_scalar!(
        r#"SELECT set_config('statement_timeout', $1, true) AS "set!""#,
        SEARCH_STATEMENT_TIMEOUT
    )
    .fetch_one(&mut *transaction)
    .await?;
    Ok(transaction)
}

/// What a search that matched nothing compares for similar posts, of either kind: `words`
/// without those left out by a minus, or `None` when that leaves nothing or only filler words,
/// and the search does not fall back.
pub async fn words_to_compare(
    transaction: &mut sqlx::PgTransaction<'_>,
    words: &str,
) -> Result<Option<String>, sqlx::Error> {
    let kept = without_words_left_out(words);
    if kept.is_empty() || all_filler(transaction, &kept).await? {
        Ok(None)
    } else {
        Ok(Some(kept))
    }
}

/// `words` without those `websearch_to_tsquery` reads as left out: a word or a quoted phrase
/// right after a minus that opens a word, as in `vidrio -plaza` and `-"vidrio roto"`.
fn without_words_left_out(words: &str) -> String {
    let mut kept = String::with_capacity(words.len());
    let mut rest = words;
    while let Some(start) = rest.find(|c: char| !c.is_whitespace()) {
        rest = &rest[start..];
        let end = match rest.strip_prefix("-\"") {
            Some(phrase) => phrase.find('"').map_or(rest.len(), |close| close + 3),
            None => rest.find(char::is_whitespace).unwrap_or(rest.len()),
        };
        let (word, after) = rest.split_at(end);
        if !word.starts_with('-') || word == "-" {
            if !kept.is_empty() {
                kept.push(' ');
            }
            kept.push_str(word);
        }
        rest = after;
    }
    kept
}

/// Whether both of the queries [`search`] builds from `words` are empty, as filler words
/// (`de la`) make them: those words would be similar to nearly every title.
async fn all_filler(
    transaction: &mut sqlx::PgTransaction<'_>,
    words: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT numnode(websearch_to_tsquery('spanish', lower($1::text COLLATE pg_unicode_fast))) = 0
               AND numnode(websearch_to_tsquery('spanish', search_fold($1::text))) = 0
               AS "filler!""#,
        words,
    )
    .fetch_one(&mut **transaction)
    .await
}

/// At most [`SIMILAR_PROBLEMS_MAX`] of the Problems anyone sees whose title or **Place** is at
/// least [`SIMILAR_PROBLEMS_THRESHOLD`] similar to `words`, the most similar first, then the
/// newest, so a typo or part of a word is not a dead end.
///
/// `word_similarity` scores the folded words against the closest stretch of the folded title,
/// and of the folded Place, and the greater counts; against a whole title `similarity` would
/// score a short word near zero. Folded on both sides, since under the `C` locale `pg_trgm`
/// splits a word at an accented letter. Never the description: against 5,000 characters nearly
/// any word is similar to something. Several words are compared whole. No trigram index: this
/// runs only when nothing matched, and scans.
async fn similar(
    transaction: &mut sqlx::PgTransaction<'_>,
    words: &str,
    reader: Option<Uuid>,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    // `greatest` skips the null that a Problem with no Place scores against it.
    visible_problems!(query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $3, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $3)
                AS "voted_by_me!""#,
        "AND greatest(word_similarity(search_fold($4::text), search_fold(title)),
                      word_similarity(search_fold($4::text), search_fold(place))) >= $1
         ORDER BY greatest(word_similarity(search_fold($4::text), search_fold(title)),
                           word_similarity(search_fold($4::text), search_fold(place))) DESC,
            created_at DESC, id DESC
         LIMIT $2",
        SIMILAR_PROBLEMS_THRESHOLD,
        i64::from(SIMILAR_PROBLEMS_MAX),
        reader,
        words,
    ))
    .fetch_all(&mut **transaction)
    .await
}

/// The Problem with the public `number` as `reader` sees it, with whether they hold a **Vote**
/// on it, or `None` when they see no Problem with it. `reader` is the Member asking, or `None`
/// for someone logged out or a write that must only reach what anyone sees.
pub async fn by_number(
    pool: &PgPool,
    number: i64,
    reader: Option<MemberId>,
) -> Result<Option<ProblemReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $1)
                AS "voted_by_me!""#,
        "AND number = $2",
        number,
    ))
    .fetch_optional(pool)
    .await
}

/// The id of the Problem numbered `number`, if anyone can see it, its row locked until
/// `transaction` ends: hiding it and removing it wait, so what is stored about it meanwhile is
/// stored about a Problem people still see.
pub async fn lock_visible_problem(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Option<Uuid>, sqlx::Error> {
    // Shared, so two posts about one Problem do not wait for each other.
    visible_problems!(query_scalar!(
        "SELECT id",
        "AND number = $1 FOR SHARE",
        number
    ))
    .fetch_optional(transaction)
    .await
}

/// The Problems anyone can see that the **Solution** `solution_id` addresses, in the order it
/// was said of each.
pub async fn addressed_by(
    pool: &PgPool,
    solution_id: Uuid,
) -> Result<Vec<AddressedProblemReadModel>, sqlx::Error> {
    visible_problems!(query_as!(
        AddressedProblemReadModel,
        r#"SELECT number, title,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!""#,
        "AND EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = $1 AND problem_id = problems.id)
         ORDER BY (SELECT said_at FROM solution_addresses_problem
                WHERE solution_id = $1 AND problem_id = problems.id), number",
        solution_id,
    ))
    .fetch_all(pool)
    .await
}

/// What the card of each of the **Solutions** `solution_ids` says of the Problems anyone can see
/// that it addresses, by the Solution's id: how many, and the first in the order of
/// [`addressed_by`]. A Solution that addresses none anyone sees is not a key.
pub async fn addressed_by_each(
    pool: &PgPool,
    solution_ids: &[Uuid],
) -> Result<HashMap<Uuid, AddressedOnCardReadModel>, sqlx::Error> {
    // visible_problems! closes the subquery the first literal opens. The count is taken over a
    // Solution's rows before `DISTINCT ON` keeps the first of them.
    let addressed = visible_problems!(query_as!(
        AddressedOnCardReadModel,
        r#"SELECT DISTINCT ON (solution_id) solution_id,
            count(*) OVER (PARTITION BY solution_id) AS "count!",
            visible.number AS first_number, visible.title AS first_title
         FROM solution_addresses_problem JOIN (SELECT id, number, title"#,
        ") AS visible ON visible.id = problem_id
         WHERE solution_id = ANY($1)
         ORDER BY solution_id, said_at, visible.number",
        solution_ids,
    ))
    .fetch_all(pool)
    .await?;
    Ok(addressed
        .into_iter()
        .map(|on_card| (on_card.solution_id, on_card))
        .collect())
}

/// Every **Category** maintainers defined, in the list's order.
pub async fn categories(pool: &PgPool) -> Result<Vec<CategoryReadModel>, sqlx::Error> {
    sqlx::query_as!(
        CategoryReadModel,
        "SELECT slug, name FROM categories ORDER BY position",
    )
    .fetch_all(pool)
    .await
}

/// The **Category** whose slug is `slug`, if the table holds one: the slug as stored, never
/// another spelling of it.
pub async fn category_by_slug(
    pool: &PgPool,
    slug: &str,
) -> Result<Option<CategoryReadModel>, sqlx::Error> {
    sqlx::query_as!(
        CategoryReadModel,
        "SELECT slug, name FROM categories WHERE slug = $1",
        slug,
    )
    .fetch_optional(pool)
    .await
}

/// The display form `tag` is stored under, found by its folded form, if a visible Problem
/// carries it. A **Tag** that only **Hidden** Problems or only **Solutions** carry has a row and is
/// not found, for anyone.
pub async fn visible_tag(pool: &PgPool, tag: &Tag) -> Result<Option<String>, sqlx::Error> {
    // visible_problems! splices the Problems anyone sees into the subquery the first literal
    // opens.
    visible_problems!(query_scalar!(
        "SELECT display FROM tags WHERE folded = $1 AND EXISTS (SELECT 1 FROM problem_tags
            WHERE tag_id = tags.id AND problem_id IN (SELECT id",
        "))",
        tag.folded(),
    ))
    .fetch_optional(pool)
    .await
}

/// The display forms of the at most `limit` **Tags** carried by the most visible posts, a
/// **Problem** and a **Solution** counted alike since the Tags are one pool (ADR 0027), most
/// used first, equal counts alphabetical by folded form. A **Hidden** post counts for none of its
/// Tags, so a Tag only Hidden ones carry is not among them.
pub async fn popular_tags(pool: &PgPool, limit: i64) -> Result<Vec<String>, sqlx::Error> {
    // Two tables, so neither visible_problems! nor visible_solutions! can splice them: each
    // subquery says what those macros say.
    sqlx::query_scalar!(
        r#"SELECT tags.display AS "display!"
           FROM tags
           JOIN (SELECT tag_id FROM problem_tags
                 WHERE problem_id IN (SELECT id FROM problems WHERE hidden_at IS NULL)
                 UNION ALL
                 SELECT tag_id FROM solution_tags
                 WHERE solution_id IN (SELECT id FROM solutions WHERE hidden_at IS NULL))
                AS carried ON tags.id = carried.tag_id
           GROUP BY tags.id
           ORDER BY count(*) DESC, tags.folded
           LIMIT $1"#,
        limit,
    )
    .fetch_all(pool)
    .await
}

/// The **Categories** each of `problems` is filed under, in the list's order, by the Problem's
/// id; a Problem filed under none, as one posted before Categories existed, is not a key. The
/// caller has already read the Problems, so whoever reads them sees them.
pub async fn categories_of(
    pool: &PgPool,
    problems: &[ProblemReadModel],
) -> Result<HashMap<Uuid, Vec<CategoryReadModel>>, sqlx::Error> {
    let problem_ids: Vec<Uuid> = problems.iter().map(|problem| problem.id).collect();
    let filed = sqlx::query_as!(
        FiledCategoryReadModel,
        "SELECT problem_id, slug, name
         FROM problem_categories JOIN categories ON slug = category_slug
         WHERE problem_id = ANY($1)
         ORDER BY problem_id, position",
        &problem_ids,
    )
    .fetch_all(pool)
    .await?;
    let mut by_problem: HashMap<Uuid, Vec<CategoryReadModel>> = HashMap::new();
    for category in filed {
        by_problem
            .entry(category.problem_id)
            .or_default()
            .push(CategoryReadModel {
                slug: category.slug,
                name: category.name,
            });
    }
    Ok(by_problem)
}

/// The display forms of the **Tags** the Problem `problem_id` carries, alphabetical by their
/// folded form, so capitals and accents do not move a Tag. The caller has already read the
/// Problem.
pub async fn tags_of(pool: &PgPool, problem_id: Uuid) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT display FROM problem_tags JOIN tags ON id = tag_id
         WHERE problem_id = $1
         ORDER BY folded",
        problem_id,
    )
    .fetch_all(pool)
    .await
}

/// Whether `reader` may see the **Image** `key`: it hangs from a Problem `reader` sees. Its
/// address answers by this, so an Image of a **Hidden** Problem is seen by its poster alone,
/// and a key with no row, deleted or gone with its **Removed** Problem, by nobody.
pub async fn image_seen_by(
    pool: &PgPool,
    key: &ImageKey,
    reader: Option<MemberId>,
) -> Result<bool, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    let seen = visible_problems!(to reader, query_scalar!(
        r#"SELECT true AS "seen!""#,
        "AND id = (SELECT problem_id FROM problem_images WHERE key = $2)",
        key.as_str(),
    ))
    .fetch_optional(pool)
    .await?;
    Ok(seen.is_some())
}

/// At most `limit` of the Problems `member` posted that `reader` sees, after skipping
/// `offset`, newest first, each with whether `reader` holds a **Vote** on it: the list of their
/// **Public page**. `member`'s own **Hidden** ones are among them only when `reader` is
/// `member`.
pub async fn posted_by_member(
    pool: &PgPool,
    member: MemberId,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<Vec<ProblemReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        ProblemReadModel,
        r#"SELECT id, number, title, description, place,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", created_at, updated_at, edited_at,
            (SELECT count(*) FROM votes WHERE problem_id = problems.id) AS "votes!",
            EXISTS (SELECT 1 FROM votes WHERE problem_id = problems.id AND member_id = $1)
                AS "voted_by_me!""#,
        "AND posted_by = $2 ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4",
        member.as_uuid(),
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await
}

/// How many of the Problems `member` posted `reader` sees, across every page of
/// [`posted_by_member`], and whether any of those is **Hidden**: only when `reader` is `member`
/// can it be, as nobody else sees a **Hidden** one.
pub async fn count_posted_by_member(
    pool: &PgPool,
    member: MemberId,
    reader: Option<MemberId>,
) -> Result<PostedByMemberCountReadModel, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        PostedByMemberCountReadModel,
        r#"SELECT count(*) AS "total!",
            COALESCE(bool_or(hidden_at IS NOT NULL), false) AS "any_hidden!""#,
        "AND posted_by = $2",
        member.as_uuid(),
    ))
    .fetch_one(pool)
    .await
}

/// The titles of the **Problems** with the ids in `ids` that `reader` sees, in no order: one they do not see
/// is left out.
///
/// # Errors
///
/// The database's error.
pub async fn titles_of(
    pool: &PgPool,
    ids: &[Uuid],
    reader: Option<MemberId>,
) -> Result<Vec<PostTitleReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_problems!(to reader, query_as!(
        PostTitleReadModel,
        r#"SELECT id, number, title, hidden_at IS NOT NULL AS "hidden!""#,
        "AND id = ANY($2)",
        ids,
    ))
    .fetch_all(pool)
    .await
}

/// The slugs of the **Categories** at least one visible Problem is filed under, in the list's
/// order.
pub async fn categories_holding_a_problem(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    // As in `visible_tag`, visible_problems! closes the subquery the first literal opens.
    visible_problems!(query_scalar!(
        "SELECT slug FROM categories WHERE EXISTS (SELECT 1 FROM problem_categories
            WHERE category_slug = slug AND problem_id IN (SELECT id",
        ")) ORDER BY position",
    ))
    .fetch_all(pool)
    .await
}

/// Every visible Problem's address and last change, in order of number, all at once.
pub async fn sitemap(pool: &PgPool) -> Result<Vec<ProblemSitemapEntryReadModel>, sqlx::Error> {
    visible_problems!(query_as!(
        ProblemSitemapEntryReadModel,
        "SELECT number, title, updated_at",
        "ORDER BY number",
    ))
    .fetch_all(pool)
    .await
}

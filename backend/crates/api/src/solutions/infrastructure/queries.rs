use std::collections::HashMap;

use domain::images::ImageKey;
use domain::members::MemberId;
use domain::problems::{PostKind, Tag};
use domain::solutions::RepositoryAddress;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::read_models::{
    CheckedRepositoryReadModel, PostedByMemberCountReadModel, ProblemSolutionCountReadModel,
    ProposedSolutionReadModel, SolutionCardsReadModel, SolutionFilingReadModel, SolutionReadModel,
    SolutionSearchReadModel, SolutionSitemapEntryReadModel, SolutionVotesReadModel,
};
use crate::comments;
use crate::problems::{
    self, CategoryReadModel, ListNarrowing, ListOrder, PostTitleReadModel, SIMILAR_PROBLEMS_MAX,
    SIMILAR_PROBLEMS_THRESHOLD, begin_search, words_to_compare,
};

/// Runs a sqlx macro over the **Solutions** a read shows: the one place that decides which those
/// are, as `visible_problems!` does for **Problems**, and by the same rule. Anyone sees every
/// Solution not **Hidden**; written `visible_solutions!(to reader, ...)`, with `reader` the
/// `Option<Uuid>` of the **Member** asking bound to `$1`, it is what that reader sees, a
/// **Hidden** one they posted too.
///
/// It splices `FROM solutions WHERE <visible>` between the query's two literals. A macro,
/// because sqlx checks a query at compile time only when it is written as literals.
macro_rules! visible_solutions {
    (query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!($select + " FROM solutions WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    (query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!($out, $select + " FROM solutions WHERE hidden_at IS NULL " + $rest $(, $arg)*)
    };
    (to $reader:expr, query_scalar!($select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_scalar!(
            $select + " FROM solutions WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
    };
    (to $reader:expr, query_as!($out:path, $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::query_as!(
            $out,
            $select + " FROM solutions WHERE (hidden_at IS NULL OR posted_by = $1) " + $rest,
            $reader
            $(, $arg)*
        )
    };
}

/// The Solution numbered `number`, if `reader` sees it.
pub async fn by_number(
    pool: &PgPool,
    number: i64,
    reader: Option<MemberId>,
) -> Result<Option<SolutionReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_solutions!(to reader, query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND number = $2",
        number,
    ))
    .fetch_optional(pool)
    .await
}

/// What the card of each of `solutions` shows `reader` beside its row. The caller has already
/// read the Solutions, so whoever reads them sees them.
pub async fn on_cards(
    pool: &PgPool,
    solutions: &[SolutionReadModel],
    reader: Option<MemberId>,
) -> Result<SolutionCardsReadModel, sqlx::Error> {
    let ids: Vec<Uuid> = solutions.iter().map(|solution| solution.id).collect();
    Ok(SolutionCardsReadModel {
        addressed: problems::addressed_by_each(pool, &ids).await?,
        filed: filing_of(pool, &ids).await?,
        voted: votes_on(pool, &ids, reader).await?,
        commented: comments::count_of_each_post(pool, PostKind::Solution, &ids).await?,
    })
}

/// The **Votes** on each of the Solutions `solution_ids`, and whether `reader` holds one of them,
/// by the Solution's id. One that holds none is not a key.
async fn votes_on(
    pool: &PgPool,
    solution_ids: &[Uuid],
    reader: Option<MemberId>,
) -> Result<HashMap<Uuid, SolutionVotesReadModel>, sqlx::Error> {
    let voted = sqlx::query!(
        r#"SELECT solution_id, count(*) AS "votes!",
               COALESCE(bool_or(member_id = $2), false) AS "voted_by_me!"
           FROM solution_votes
           WHERE solution_id = ANY($1)
           GROUP BY solution_id"#,
        solution_ids,
        reader.map(|member| member.as_uuid()),
    )
    .fetch_all(pool)
    .await?;
    Ok(voted
        .into_iter()
        .map(|solution| {
            let votes = SolutionVotesReadModel {
                votes: solution.votes,
                voted_by_me: solution.voted_by_me,
            };
            (solution.solution_id, votes)
        })
        .collect())
}

/// The **Categories** each of the Solutions `solution_ids` is filed under and the **Tags** it
/// carries, its own and not its **Problems'**, by the Solution's id. One with neither is not a key.
async fn filing_of(
    pool: &PgPool,
    solution_ids: &[Uuid],
) -> Result<HashMap<Uuid, SolutionFilingReadModel>, sqlx::Error> {
    let mut filed: HashMap<Uuid, SolutionFilingReadModel> = HashMap::new();
    let categories = sqlx::query!(
        "SELECT solution_id, slug, name
         FROM solution_categories JOIN categories ON slug = category_slug
         WHERE solution_id = ANY($1)
         ORDER BY solution_id, position",
        solution_ids,
    )
    .fetch_all(pool)
    .await?;
    for category in categories {
        let filing = filed.entry(category.solution_id).or_default();
        filing.categories.push(CategoryReadModel {
            slug: category.slug,
            name: category.name,
        });
    }
    let tags = sqlx::query!(
        "SELECT solution_id, display FROM solution_tags JOIN tags ON id = tag_id
         WHERE solution_id = ANY($1)
         ORDER BY solution_id, folded",
        solution_ids,
    )
    .fetch_all(pool)
    .await?;
    for tag in tags {
        let filing = filed.entry(tag.solution_id).or_default();
        filing.tags.push(tag.display);
    }
    Ok(filed)
}

/// Whether `reader` may see the **Image** `key`: it hangs from a Solution `reader` sees. Its
/// address answers by this, as by the Problems feature's read of the same name for an Image of a
/// **Problem**, so an Image of a **Hidden** Solution is seen by its poster alone, and a key with
/// no row, deleted or gone with its **Removed** Solution, by nobody.
pub async fn image_seen_by(
    pool: &PgPool,
    key: &ImageKey,
    reader: Option<MemberId>,
) -> Result<bool, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    let seen = visible_solutions!(to reader, query_scalar!(
        r#"SELECT true AS "seen!""#,
        "AND id = (SELECT solution_id FROM problem_images WHERE key = $2)",
        key.as_str(),
    ))
    .fetch_optional(pool)
    .await?;
    Ok(seen.is_some())
}

/// The address and last change of every Solution anyone can see, in order of number, all at once.
pub async fn sitemap(pool: &PgPool) -> Result<Vec<SolutionSitemapEntryReadModel>, sqlx::Error> {
    visible_solutions!(query_as!(
        SolutionSitemapEntryReadModel,
        "SELECT number, name, updated_at",
        "ORDER BY number",
    ))
    .fetch_all(pool)
    .await
}

/// Every Solution anyone can see that addresses the **Problem** `problem_id`, most **Votes**
/// first and, among equal counts, the one it was said of first leading, each with whether `reader`
/// may withdraw that it does: they said it, and it is not the Solution's only statement, as the
/// withdrawal judges again. A **Hidden** one is left out for its poster too.
pub async fn of_problem(
    pool: &PgPool,
    problem_id: Uuid,
    reader: Option<MemberId>,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    visible_solutions!(query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!",
            EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1 AND said_by = $2)
            AND (SELECT count(*) FROM solution_addresses_problem
                WHERE solution_id = solutions.id) > 1 AS "may_withdraw!",
            created_at, updated_at, edited_at"#,
        "AND EXISTS (SELECT 1 FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1)
         ORDER BY (SELECT count(*) FROM solution_votes WHERE solution_id = solutions.id) DESC,
            (SELECT said_at FROM solution_addresses_problem
                WHERE solution_id = solutions.id AND problem_id = $1), number",
        problem_id,
        reader.map(|member| member.as_uuid()),
    ))
    .fetch_all(pool)
    .await
}

/// How many Solutions [`of_problem`] answers for each of the **Problems** `problem_ids`, by the
/// Problem's id. One that anyone sees no Solution of is not a key.
pub async fn count_of_each_problem(
    pool: &PgPool,
    problem_ids: &[Uuid],
) -> Result<HashMap<Uuid, i64>, sqlx::Error> {
    // visible_solutions! closes the subquery the first literal opens.
    let counted = visible_solutions!(query_as!(
        ProblemSolutionCountReadModel,
        r#"SELECT problem_id, count(*) AS "count!" FROM solution_addresses_problem
            WHERE solution_id IN (SELECT id"#,
        ") AND problem_id = ANY($1) GROUP BY problem_id",
        problem_ids,
    ))
    .fetch_all(pool)
    .await?;
    Ok(counted
        .into_iter()
        .map(|problem| (problem.problem_id, problem.count))
        .collect())
}

/// At most `limit` of the Solutions `member` posted that `reader` sees, after skipping `offset`,
/// newest first: the second list of their **Public page**. `member`'s own **Hidden** ones are
/// among them only when `reader` is `member`. One they only said addresses a **Problem** is not.
pub async fn posted_by_member(
    pool: &PgPool,
    member: MemberId,
    limit: i64,
    offset: i64,
    reader: Option<MemberId>,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_solutions!(to reader, query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            COALESCE(posted_by = $1, false) AS "posted_by_me!",
            hidden_at IS NOT NULL AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND posted_by = $2 ORDER BY created_at DESC, id DESC LIMIT $3 OFFSET $4",
        member.as_uuid(),
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await
}

/// How many of the Solutions `member` posted `reader` sees, across every page of
/// [`posted_by_member`], and whether any of those is **Hidden**: only when `reader` is `member`
/// can it be, as nobody else sees a **Hidden** one.
pub async fn count_posted_by_member(
    pool: &PgPool,
    member: MemberId,
    reader: Option<MemberId>,
) -> Result<PostedByMemberCountReadModel, sqlx::Error> {
    let reader = reader.map(|member| member.as_uuid());
    visible_solutions!(to reader, query_as!(
        PostedByMemberCountReadModel,
        r#"SELECT count(*) AS "total!",
            COALESCE(bool_or(hidden_at IS NOT NULL), false) AS "any_hidden!""#,
        "AND posted_by = $2",
        member.as_uuid(),
    ))
    .fetch_one(pool)
    .await
}

/// The titles of the **Solutions** with the ids in `ids` that `reader` sees, in no order: one they do not see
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
    visible_solutions!(to reader, query_as!(
        PostTitleReadModel,
        r#"SELECT id, number, name AS title, hidden_at IS NOT NULL AS "hidden!""#,
        "AND id = ANY($2)",
        ids,
    ))
    .fetch_all(pool)
    .await
}

/// At most `limit` of the Solutions anyone sees that `narrowing` keeps, after skipping `offset`,
/// in `order`: the list of every Solution. Either order ends newest first, and the id breaks ties
/// between equal timestamps, as in the Problems' list. A **Hidden** one is listed for nobody, its
/// poster included, so the rows are the same for every reader.
///
/// It is narrowed by the Solutions' own **Categories** and **Tags** (ADR 0027), never by those of
/// the **Problems** they address, so one that addresses no Problem anyone sees keeps its place. A
/// Solution filed under no Category is in no list narrowed by one.
pub async fn list(
    pool: &PgPool,
    order: ListOrder,
    narrowing: ListNarrowing<'_>,
    limit: i64,
    offset: i64,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    // One query for both orders and every narrowing, as the Problems' list: ordered newest first,
    // the first key is null for every row, and a narrowing left out is a null parameter.
    visible_solutions!(query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND ($3::text IS NULL OR EXISTS (SELECT 1 FROM solution_categories
                WHERE solution_id = solutions.id AND category_slug = $3))
         AND ($4::text IS NULL OR EXISTS (SELECT 1 FROM solution_tags JOIN tags ON tags.id = tag_id
                WHERE solution_id = solutions.id AND folded = $4))
         ORDER BY CASE WHEN $5 THEN (SELECT count(*) FROM solution_votes
                WHERE solution_id = solutions.id) END DESC NULLS LAST, created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        limit,
        offset,
        narrowing.category,
        narrowing.tag.map(Tag::folded),
        order == ListOrder::Votes,
    ))
    .fetch_all(pool)
    .await
}

/// How many Solutions [`list`] answers for `narrowing`, across every page.
pub async fn count(pool: &PgPool, narrowing: ListNarrowing<'_>) -> Result<i64, sqlx::Error> {
    // The narrowing repeats `list`'s, since sqlx checks only literals and cannot share one.
    visible_solutions!(query_scalar!(
        r#"SELECT count(*) AS "count!""#,
        "AND ($1::text IS NULL OR EXISTS (SELECT 1 FROM solution_categories
                WHERE solution_id = solutions.id AND category_slug = $1))
         AND ($2::text IS NULL OR EXISTS (SELECT 1 FROM solution_tags JOIN tags ON tags.id = tag_id
                WHERE solution_id = solutions.id AND folded = $2))",
        narrowing.category,
        narrowing.tag.map(Tag::folded),
    ))
    .fetch_one(pool)
    .await
}

/// The display form `tag` is stored under, found by its folded form, if a Solution anyone sees
/// carries it, as the Problems' read of the same name finds one for theirs. A **Tag** that only
/// **Hidden** Solutions or only **Problems** carry is not found, for anyone.
pub async fn visible_tag(pool: &PgPool, tag: &Tag) -> Result<Option<String>, sqlx::Error> {
    // visible_solutions! closes the subquery the first literal opens.
    visible_solutions!(query_scalar!(
        "SELECT display FROM tags WHERE folded = $1 AND EXISTS (SELECT 1 FROM solution_tags
            WHERE tag_id = tags.id AND solution_id IN (SELECT id",
        "))",
        tag.folded(),
    ))
    .fetch_optional(pool)
    .await
}

/// The **Categories** at least one Solution anyone sees is filed under, in the list of
/// Categories' order: those whose narrowed [`list`] is not empty.
pub async fn categories_holding_a_solution(
    pool: &PgPool,
) -> Result<Vec<CategoryReadModel>, sqlx::Error> {
    // As in `visible_tag`, visible_solutions! closes the subquery the first literal opens.
    visible_solutions!(query_as!(
        CategoryReadModel,
        "SELECT slug, name FROM categories WHERE EXISTS (SELECT 1 FROM solution_categories
            WHERE category_slug = slug AND solution_id IN (SELECT id",
        ")) ORDER BY position",
    ))
    .fetch_all(pool)
    .await
}

/// How similar the words must be to a Solution's name or to the last part of its
/// **Repository's** path for the Solution to be offered when nothing matched exactly: what
/// **Problems** use (spec #333, "Search, in the second pull request").
///
/// Checked against the dev seed's names in `tests/similar_solutions.rs`, which shows first if
/// Solutions come to need a line of their own: names are shorter than titles, yet the scores
/// fall on the same fractions, a typo of a long word just above one half and a word that only
/// starts alike at one half or under.
const SIMILAR_SOLUTIONS_THRESHOLD: f32 = SIMILAR_PROBLEMS_THRESHOLD;

/// The most similar Solutions a search offers, on one page, as many as of **Problems**.
pub const SIMILAR_SOLUTIONS_MAX: u32 = SIMILAR_PROBLEMS_MAX;

/// At most `limit` of the Solutions anyone sees that hold every one of `words` in their name,
/// their **Repository's** path, the names of their **Categories**, their **Tags** or their
/// description, after skipping `offset`, best match first, and how many there are across every page. A **Hidden** one is found by nobody, its poster
/// included, so the rows are the same for every reader.
///
/// `words` are read as the search of **Problems** reads them, twice, lowercased and folded,
/// against the `search` column, which holds the name above the path and the words of the
/// **Categories** and **Tags**, and those above the description (ADR 0023). The path is held whole, with its parts apart and with every separator a space,
/// since Postgres reads `owner/name` as one token: so the owner, the **Repository's** name and
/// one word of it each find the Solution. It reads what a person types the same way, and
/// `owner/name` typed after another word as a phrase that ends in `/name`, which nothing holds:
/// so the words are read a second time with every `/` typed made a space, and the parts of a
/// path are found as words, all of it or some. A Solution matching either reading is found,
/// since a name or a description may hold a word with a `/` of its own, as "CI/CD" is one
/// token. Equal ranks are newest first, then by id.
///
/// When nothing matches, the search falls back to [`similar`] Solutions, whatever `limit` and
/// `offset` say, unless the words a minus does not leave out are nothing or only filler. Every
/// statement runs in one transaction under the time limit of a search.
pub async fn search(
    pool: &PgPool,
    words: &str,
    limit: i64,
    offset: i64,
) -> Result<SolutionSearchReadModel, sqlx::Error> {
    let parts_apart = words.replace('/', " ");
    let mut transaction = begin_search(pool).await?;
    let solutions = visible_solutions!(query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND (search @@ websearch_to_tsquery('spanish', lower($3::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($3::text))
              OR search @@ websearch_to_tsquery('spanish', lower($4::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($4::text)))
         ORDER BY greatest(
                ts_rank(search, websearch_to_tsquery('spanish', lower($3::text COLLATE pg_unicode_fast))),
                ts_rank(search, websearch_to_tsquery('spanish', search_fold($3::text))),
                ts_rank(search, websearch_to_tsquery('spanish', lower($4::text COLLATE pg_unicode_fast))),
                ts_rank(search, websearch_to_tsquery('spanish', search_fold($4::text)))
            ) DESC, created_at DESC, id DESC
         LIMIT $1 OFFSET $2",
        limit,
        offset,
        words,
        parts_apart,
    ))
    .fetch_all(&mut *transaction)
    .await?;
    let total = visible_solutions!(query_scalar!(
        r#"SELECT count(*) AS "count!""#,
        "AND (search @@ websearch_to_tsquery('spanish', lower($1::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($1::text))
              OR search @@ websearch_to_tsquery('spanish', lower($2::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($2::text)))",
        words,
        parts_apart,
    ))
    .fetch_one(&mut *transaction)
    .await?;
    let found = if total > 0 {
        SolutionSearchReadModel::Matched { solutions, total }
    } else {
        match words_to_compare(&mut transaction, words).await? {
            Some(kept) => SolutionSearchReadModel::Similar(similar(&mut transaction, &kept).await?),
            None => SolutionSearchReadModel::Matched { solutions, total },
        }
    };
    transaction.commit().await?;
    Ok(found)
}

/// At most [`SIMILAR_SOLUTIONS_MAX`] of the Solutions anyone sees whose name, or the last part
/// of whose **Repository's** path, is at least [`SIMILAR_SOLUTIONS_THRESHOLD`] similar to
/// `words`, the most similar first, then the newest.
///
/// Scored as similar **Problems** are, by `word_similarity` of the folded forms, the greater of
/// the two counting. Of the path only what follows its last `/`, the **Repository's** own name:
/// an owner with many would make each of them similar to its typo. Never the description. No
/// trigram index: this runs only when nothing matched, and scans.
async fn similar(
    transaction: &mut sqlx::PgTransaction<'_>,
    words: &str,
) -> Result<Vec<SolutionReadModel>, sqlx::Error> {
    visible_solutions!(query_as!(
        SolutionReadModel,
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at"#,
        "AND greatest(word_similarity(search_fold($3::text), search_fold(name)),
                      word_similarity(search_fold($3::text),
                                      search_fold(substring(path FROM '[^/]+$')))) >= $1
         ORDER BY greatest(word_similarity(search_fold($3::text), search_fold(name)),
                           word_similarity(search_fold($3::text),
                                           search_fold(substring(path FROM '[^/]+$')))) DESC,
            created_at DESC, id DESC
         LIMIT $2",
        SIMILAR_SOLUTIONS_THRESHOLD,
        i64::from(SIMILAR_SOLUTIONS_MAX),
        words,
    ))
    .fetch_all(&mut **transaction)
    .await
}

/// Locks the Solution numbered `number` while anyone can see it, until `transaction` ends, and
/// answers its id. A hide or a removal under way is waited for, and so is anything else being
/// said of it, so that its statements may be counted.
pub async fn lock_visible_solution(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Option<Uuid>, sqlx::Error> {
    visible_solutions!(query_scalar!(
        "SELECT id",
        "AND number = $1 FOR NO KEY UPDATE",
        number
    ))
    .fetch_optional(transaction)
    .await
}

/// The Solution the **Repository** of `check` already is, if it is one, beside the **Problem**
/// `problem_id` it is proposed for, or beside none, which it then does not address. It reads `solutions` directly, since a **Hidden** one, which
/// is marked so, may not be proposed either.
pub async fn proposed_solution(
    pool: &PgPool,
    check: &CheckedRepositoryReadModel,
    problem_id: Option<Uuid>,
) -> Result<Option<ProposedSolutionReadModel>, sqlx::Error> {
    sqlx::query_as!(
        ProposedSolutionReadModel,
        r#"SELECT number, name, description, hidden_at IS NOT NULL AS "hidden!",
               EXISTS (SELECT 1 FROM solution_addresses_problem
                   WHERE solution_id = solutions.id AND problem_id = $3) AS "addresses_it!"
           FROM solutions
           WHERE host = $1 AND host_repository_id = $2"#,
        check.host,
        check.host_repository_id,
        problem_id,
    )
    .fetch_optional(pool)
    .await
}

/// What its host answered the **Member** `member_id` about the **Repository** at `address`, in
/// the latest of their checks asked for after `after` that found it public, or `None` when no
/// check of theirs did.
///
/// A renamed **Repository** is found by the path it was asked for by and by the one it has now.
/// Paths are compared without regard to capitals, as the hosts compare them.
pub async fn latest_public_check(
    pool: &PgPool,
    member_id: MemberId,
    address: &RepositoryAddress,
    after: OffsetDateTime,
) -> Result<Option<CheckedRepositoryReadModel>, sqlx::Error> {
    sqlx::query_as!(
        CheckedRepositoryReadModel,
        r#"SELECT host, host_repository_id AS "host_repository_id!", path AS "path!", licence,
               checked_at
           FROM repository_checks
           WHERE member_id = $1 AND checked_at > $2 AND host = $3 AND path IS NOT NULL
             AND lower($4) IN (lower(path), lower(asked_path))
           ORDER BY checked_at DESC, id DESC
           LIMIT 1"#,
        member_id.as_uuid(),
        after,
        address.host().domain_name(),
        address.path(),
    )
    .fetch_optional(pool)
    .await
}

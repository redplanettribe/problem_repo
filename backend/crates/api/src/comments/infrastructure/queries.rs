use std::collections::HashMap;

use domain::comments::ThreadOrder;
use domain::members::MemberId;
use domain::problems::{PostId, PostKind};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::comment_repository::{post_columns, post_numbered};
use super::read_models::{
    CommentReadModel, CommentVotesReadModel, HeldInPlace, OwnCommentReadModel,
    SingleCommentReadModel, ThreadCountReadModel, ThreadPlaceReadModel,
};

/// Runs a sqlx macro over the rows a thread shows a reader: the one place that decides which those
/// are, so its pages, its counts and the read of one **Comment** agree on it (ADR 0022; spec #480,
/// "What each reader sees of a Comment that is not simply there").
///
/// `reader` is the `Option<Uuid>` of the **Member** asking, bound to `$1`, so the query's own
/// arguments start at `$2`. A **Comment** is `seen.readable` when it is not **Hidden**, or is the
/// reader's own; a placeholder never is. A row that is not is one of those a thread shows while a
/// **Reply** under it is in view for the reader, as a line in its place, and nothing of it but its
/// number may be handed on: a query about **Comments** alone also asks for `seen.readable`.
///
/// `seen.votes` counts the **Votes** everyone sees on it, and is null for a **Hidden** one, its own
/// **Member** asking included, and for a placeholder, which may hold some that the release before
/// **Votes** on **Comments** left there after a rollback.
///
/// It splices `FROM comments ... WHERE <visible>` between the query's two literals, so the second
/// one opens with `AND`. A macro, because sqlx checks a query at compile time only when it is written
/// as literals. Whether the reader may see the **Post** is asked apart, of the feature that owns
/// it: before a thread is read, and after a **Member's** own **Comments** are, which they read under any.
macro_rules! visible_comments {
    (to $reader:expr, $query:ident!($($out:path,)? $select:literal, $rest:literal $(+ $more:literal)* $(, $arg:expr)* $(,)?)) => {
        sqlx::$query!(
            $($out,)?
            $select
                + " FROM comments
                    CROSS JOIN LATERAL (
                        SELECT comments.text IS NOT NULL
                               AND (comments.hidden_at IS NULL
                                    OR COALESCE(comments.posted_by = $1, false)) AS readable,
                               CASE WHEN comments.text IS NOT NULL AND comments.hidden_at IS NULL
                                    THEN (SELECT count(*) FROM comment_votes
                                           WHERE comment_id = comments.id) END AS votes
                    ) AS seen
                    WHERE (seen.readable
                           OR EXISTS (SELECT 1 FROM comments AS reply
                                      WHERE reply.replies_to = comments.id
                                        AND (reply.hidden_at IS NULL OR reply.posted_by = $1))) "
                + $rest $(+ $more)*,
            $reader
            $(, $arg)*
        )
    };
}

/// Runs a sqlx macro over the places directly under a **Post** that a thread shows a reader, in an
/// order: the one place that says what each [`ThreadOrder`] is, so a page of a thread and the page of
/// one **Comment** agree on it.
///
/// The query's literal reads `FROM places`, each with its `id`, its `number` and how many come
/// `before` it. Its own arguments start at `$5`.
macro_rules! places_in_order {
    (of $post:expr, to $reader:expr, by $order:expr, $query:ident!($select:literal $(, $arg:expr)* $(,)?)) => {{
        let (problem_id, solution_id) = post_columns($post);
        // One key for both orders, since sqlx checks only literals: a number has no equal, so the
        // second key settles only a tie in Votes.
        visible_comments!(to $reader, $query!(
            "WITH places AS (
                SELECT comments.id, comments.number, row_number() OVER (
                    ORDER BY CASE WHEN $4 THEN comments.number ELSE COALESCE(seen.votes, 0) END DESC,
                             comments.number
                ) - 1 AS before",
            "AND (comments.problem_id = $2 OR comments.solution_id = $3)
             AND comments.replies_to IS NULL) " + $select,
            problem_id,
            solution_id,
            $order == ThreadOrder::Newest
            $(, $arg)*
        ))
    }};
}

/// A row a thread shows: a **Comment**, a **Reply** or a line in the place of one, whose columns but
/// its number are null.
struct ThreadRow {
    id: Uuid,
    number: i64,
    /// The id of the row a **Reply** hangs under; `None` for one directly under its **Post**.
    replies_to: Option<Uuid>,
    posted_by: Option<String>,
    avatar_key: Option<String>,
    posted_by_reader: bool,
    written_at: Option<OffsetDateTime>,
    edited_at: Option<OffsetDateTime>,
    text: Option<String>,
    hidden: bool,
    /// Null too for a **Comment** the reader is told no count of.
    votes: Option<i64>,
    /// Read of every row, and handed on only with a count.
    voted_by_reader: bool,
    stored_replies: i64,
}

impl ThreadRow {
    /// What it holds for the reader: only a placeholder is neither readable nor **Hidden**.
    fn into_held(self) -> HeldInPlace {
        let hidden = self.hidden;
        match self.into_comment() {
            Some(comment) => HeldInPlace::Comment(comment),
            None if hidden => HeldInPlace::Unavailable,
            None => HeldInPlace::Removed,
        }
    }

    /// The **Comment** it holds, or `None` for a line in the place of one.
    fn into_comment(self) -> Option<CommentReadModel> {
        Some(CommentReadModel {
            number: self.number,
            posted_by: self.posted_by,
            avatar_key: self.avatar_key,
            posted_by_reader: self.posted_by_reader,
            written_at: self.written_at?,
            edited_at: self.edited_at,
            text: self.text?,
            hidden: self.hidden,
            votes: self.votes.map(|votes| CommentVotesReadModel {
                votes,
                voted_by_reader: self.voted_by_reader,
            }),
        })
    }
}

/// At most `limit` of the places directly under `post` that `reader` is shown, after skipping
/// `offset`, in `order`, each with every one of its **Replies** they are shown, oldest first, so that a
/// **Comment** takes one place however many it has, and the line in the place of one takes one too.
///
/// None carries its **Votes** when the **Post** is **Hidden**, which `post_hidden` says, since whether
/// it is belongs to the feature that owns it.
pub async fn thread_page(
    pool: &PgPool,
    post: PostId,
    post_hidden: bool,
    reader: Option<MemberId>,
    order: ThreadOrder,
    limit: i64,
    offset: i64,
) -> Result<Vec<ThreadPlaceReadModel>, sqlx::Error> {
    let reader = reader.map(|reader| reader.as_uuid());
    let on_the_page = places_in_order!(of post, to reader, by order, query_scalar!(
        "SELECT id FROM places ORDER BY before LIMIT $5 OFFSET $6",
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await?;
    // Of a Comment the reader may not read, no text, name, Avatar or date leaves the database, nor
    // the count of Votes of one that is not in view for everyone.
    let rows = visible_comments!(to reader, query_as!(
        ThreadRow,
        r#"SELECT comments.id, comments.number, comments.replies_to,
            (SELECT username FROM members
              WHERE members.id = comments.posted_by AND seen.readable) AS "posted_by?",
            (SELECT avatar_key FROM members
              WHERE members.id = comments.posted_by AND seen.readable) AS "avatar_key?",
            COALESCE(comments.posted_by = $1, false) AS "posted_by_reader!",
            CASE WHEN seen.readable THEN comments.written_at END AS written_at,
            CASE WHEN seen.readable THEN comments.edited_at END AS edited_at,
            CASE WHEN seen.readable THEN comments.text END AS text,
            comments.hidden_at IS NOT NULL AS "hidden!",
            CASE WHEN NOT $3 THEN seen.votes END AS votes,
            EXISTS (SELECT 1 FROM comment_votes
                     WHERE comment_id = comments.id AND member_id = $1) AS "voted_by_reader!",
            (SELECT count(*) FROM comments AS reply WHERE reply.replies_to = comments.id)
                AS "stored_replies!""#,
        "AND (comments.id = ANY($2) OR comments.replies_to = ANY($2))
         ORDER BY comments.number",
        &on_the_page,
        post_hidden,
    ))
    .fetch_all(pool)
    .await?;
    Ok(with_replies_under_each(&on_the_page, rows))
}

/// How many places the thread of `post` shows `reader` across every page of [`thread_page`], and how
/// many **Comments** it shows everyone.
pub async fn count_thread(
    pool: &PgPool,
    post: PostId,
    reader: Option<MemberId>,
) -> Result<ThreadCountReadModel, sqlx::Error> {
    let (problem_id, solution_id) = post_columns(post);
    let reader = reader.map(|reader| reader.as_uuid());
    visible_comments!(to reader, query_as!(
        ThreadCountReadModel,
        r#"SELECT count(*) FILTER (WHERE seen.readable AND comments.hidden_at IS NULL)
                AS "comment_count!",
            count(*) FILTER (WHERE comments.replies_to IS NULL) AS "places!""#,
        "AND (comments.problem_id = $2 OR comments.solution_id = $3)",
        problem_id,
        solution_id,
    ))
    .fetch_one(pool)
    .await
}

/// How many **Comments** the thread of each **Post** of `kind` shows everyone, by the Post's id: what
/// [`count_thread`] counts, for a page of cards at once. One with none is not a key.
pub async fn count_of_each_post(
    pool: &PgPool,
    kind: PostKind,
    post_ids: &[Uuid],
) -> Result<HashMap<Uuid, i64>, sqlx::Error> {
    let (problem_ids, solution_ids): (&[Uuid], &[Uuid]) = match kind {
        PostKind::Problem => (post_ids, &[]),
        PostKind::Solution => (&[], post_ids),
    };
    // Read as nobody, to whom no Hidden one is readable.
    let counted = visible_comments!(to None::<Uuid>, query!(
        r#"SELECT COALESCE(comments.problem_id, comments.solution_id) AS "post_id!",
            count(*) AS "comments!""#,
        "AND seen.readable
         AND (comments.problem_id = ANY($2) OR comments.solution_id = ANY($3))
         GROUP BY comments.problem_id, comments.solution_id",
        problem_ids,
        solution_ids,
    ))
    .fetch_all(pool)
    .await?;
    Ok(counted
        .into_iter()
        .map(|post| (post.post_id, post.comments))
        .collect())
}

/// The **Comment** numbered `number`, or `None` when `reader` may not read it: a **Hidden** one that
/// is not theirs, or a number that only a placeholder has, though its line may stand in the thread.
/// Whether the reader may see its **Post** is still to be asked.
pub async fn single_comment(
    pool: &PgPool,
    number: i64,
    reader: Option<MemberId>,
) -> Result<Option<SingleCommentReadModel>, sqlx::Error> {
    let reader = reader.map(|reader| reader.as_uuid());
    let found = visible_comments!(to reader, query!(
        r#"SELECT comments.id, comments.text AS "text!",
            COALESCE((SELECT above.number FROM comments AS above
                       WHERE above.id = comments.replies_to), comments.number)
                AS "directly_under_the_post!",
            (comments.hidden_at IS NOT NULL
                OR EXISTS (SELECT FROM comments AS above
                            WHERE above.id = comments.replies_to AND above.hidden_at IS NOT NULL))
                AS "hidden_or_under_hidden!",
            (SELECT number FROM problems WHERE id = comments.problem_id) AS "problem?",
            (SELECT number FROM solutions WHERE id = comments.solution_id) AS "solution?""#,
        "AND comments.number = $2 AND seen.readable",
        number,
    ))
    .fetch_optional(pool)
    .await?;
    Ok(found.and_then(|row| {
        Some(SingleCommentReadModel {
            id: row.id,
            post: post_numbered(row.problem, row.solution)?,
            directly_under_the_post: row.directly_under_the_post,
            hidden_or_under_hidden: row.hidden_or_under_hidden,
            text: row.text,
        })
    }))
}

/// How many places the thread of `post` shows `reader`, in `order`, before the one numbered `number`;
/// none when that one is not there any more.
pub async fn count_before(
    pool: &PgPool,
    post: PostId,
    number: i64,
    reader: Option<MemberId>,
    order: ThreadOrder,
) -> Result<i64, sqlx::Error> {
    let reader = reader.map(|reader| reader.as_uuid());
    let before = places_in_order!(of post, to reader, by order, query_scalar!(
        r#"SELECT before AS "before!" FROM places WHERE number = $5"#,
        number,
    ))
    .fetch_optional(pool)
    .await?;
    Ok(before.unwrap_or(0))
}

/// At most `limit` of the **Comments** that `member` wrote, **Replies** and **Hidden** ones included,
/// after skipping `offset`, newest first by number.
///
/// Whether they still see the **Post** of each is to be asked of the feature that owns it.
///
/// # Errors
///
/// The database's error.
pub async fn posted_by_member(
    pool: &PgPool,
    member: MemberId,
    limit: i64,
    offset: i64,
) -> Result<Vec<OwnCommentReadModel>, sqlx::Error> {
    own_comments(pool, member, None, limit, offset).await
}

/// The **Comment** numbered `number` as [`posted_by_member`] reads it, or `None` when `member` posted
/// none with it.
///
/// # Errors
///
/// The database's error.
pub async fn own_comment(
    pool: &PgPool,
    member: MemberId,
    number: i64,
) -> Result<Option<OwnCommentReadModel>, sqlx::Error> {
    let mut found = own_comments(pool, member, Some(number), 1, 0).await?;
    Ok(found.pop())
}

/// How many **Votes** are stored on the **Comment** numbered `number`, or `None` when `member` posted
/// none with it: what goes when they remove it.
///
/// Unlike `seen.votes` of `visible_comments!`, it counts those on a **Hidden** one, and says nothing of
/// whether the **Post** is **Hidden**, so it is for the **Comment's** own **Member** alone.
///
/// # Errors
///
/// The database's error.
pub async fn stored_votes_on_own(
    pool: &PgPool,
    member: MemberId,
    number: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT (SELECT count(*) FROM comment_votes WHERE comment_id = comments.id) AS "votes!"
           FROM comments
           WHERE number = $1 AND posted_by = $2 AND text IS NOT NULL"#,
        number,
        member.as_uuid(),
    )
    .fetch_optional(pool)
    .await
}

/// How many **Comments** `member` wrote, across every page of [`posted_by_member`].
///
/// # Errors
///
/// The database's error.
pub async fn count_posted_by_member(pool: &PgPool, member: MemberId) -> Result<i64, sqlx::Error> {
    visible_comments!(to Some(member.as_uuid()), query_scalar!(
        r#"SELECT count(*) AS "total!""#,
        "AND seen.readable AND comments.posted_by = $1",
    ))
    .fetch_one(pool)
    .await
}

/// What [`posted_by_member`] reads, only the one numbered `number` when there is a number.
async fn own_comments(
    pool: &PgPool,
    member: MemberId,
    number: Option<i64>,
    limit: i64,
    offset: i64,
) -> Result<Vec<OwnCommentReadModel>, sqlx::Error> {
    let rows = visible_comments!(to Some(member.as_uuid()), query!(
        r#"SELECT comments.number, comments.problem_id, comments.solution_id,
            comments.written_at AS "written_at!", comments.text AS "text!",
            comments.hidden_at IS NOT NULL AS "hidden!",
            (SELECT count(*) FROM comments AS reply
              WHERE reply.replies_to = comments.id
                AND (reply.hidden_at IS NULL OR reply.posted_by = $1)) AS "reply_count!""#,
        "AND seen.readable AND comments.posted_by = $1
         AND ($2::bigint IS NULL OR comments.number = $2)
         ORDER BY comments.number DESC LIMIT $3 OFFSET $4",
        number,
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let problem = row.problem_id.map(PostId::problem);
            Some(OwnCommentReadModel {
                number: row.number,
                // Exactly one of the two is there, as the table's check asks.
                post: problem.or(row.solution_id.map(PostId::solution))?,
                written_at: row.written_at,
                text: row.text,
                hidden: row.hidden,
                reply_count: row.reply_count,
            })
        })
        .collect())
}

/// The places of `rows` directly under their **Post**, in the order `on_the_page` has their ids, each
/// with its **Replies**, in the order they came in.
fn with_replies_under_each(
    on_the_page: &[Uuid],
    rows: Vec<ThreadRow>,
) -> Vec<ThreadPlaceReadModel> {
    let mut directly_under_the_post = HashMap::new();
    let mut replies: HashMap<Uuid, Vec<CommentReadModel>> = HashMap::new();
    for row in rows {
        match row.replies_to {
            // A Reply is shown only to who may read it, so each of these holds a Comment.
            Some(above) => replies.entry(above).or_default().extend(row.into_comment()),
            None => {
                directly_under_the_post.insert(row.id, row);
            }
        }
    }
    on_the_page
        .iter()
        // One removed since the page was read is left out.
        .filter_map(|id| directly_under_the_post.remove(id))
        .map(|row| ThreadPlaceReadModel {
            number: row.number,
            replies: replies.remove(&row.id).unwrap_or_default(),
            stored_replies: row.stored_replies,
            held: row.into_held(),
        })
        .collect()
}

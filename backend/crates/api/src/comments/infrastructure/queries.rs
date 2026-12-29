use std::collections::HashMap;

use domain::problems::PostId;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::comment_repository::{post_columns, post_numbered};
use super::read_models::{
    CommentReadModel, SingleCommentReadModel, ThreadCountReadModel, ThreadPlaceReadModel,
};

/// Runs a sqlx macro over the rows a thread shows: the one place that decides which those are, so
/// its pages, its counts and the read of one **Comment** agree on it.
///
/// A placeholder is one of them while a **Reply** under it is in view, and takes a place on its
/// page. It is no **Comment**, so a query about **Comments** alone also asks that `comments.text` is
/// not null, which only a placeholder's is.
///
/// A **Hidden** **Comment** and every **Reply** under one are left out, for every reader. That is less
/// than ADR 0022 shows, and stands only until **Comments** can be **Hidden** (#491), so that nothing
/// **Hidden** is shown by mistake meanwhile.
///
/// It splices `FROM comments WHERE <visible>` between the query's two literals, so the second one
/// opens with `AND`. A macro, because sqlx checks a query at compile time only when it is written
/// as literals. Whether the reader may see the **Post** is asked before, of the feature that owns
/// it.
macro_rules! visible_comments {
    ($query:ident!($($out:path,)? $select:literal, $rest:literal $(, $arg:expr)* $(,)?)) => {
        sqlx::$query!(
            $($out,)?
            $select
                + " FROM comments LEFT JOIN comments AS above ON above.id = comments.replies_to
                    WHERE comments.hidden_at IS NULL AND above.hidden_at IS NULL
                      AND (comments.text IS NOT NULL
                           OR EXISTS (SELECT 1 FROM comments AS reply
                                      WHERE reply.replies_to = comments.id
                                        AND reply.hidden_at IS NULL)) "
                + $rest
            $(, $arg)*
        )
    };
}

/// A row a thread shows: a **Comment**, a **Reply** or a placeholder, whose columns but its number
/// are null.
struct ThreadRow {
    id: Uuid,
    number: i64,
    /// The id of the row a **Reply** hangs under; `None` for one directly under its **Post**.
    replies_to: Option<Uuid>,
    posted_by: Option<String>,
    avatar_key: Option<String>,
    written_at: Option<OffsetDateTime>,
    edited_at: Option<OffsetDateTime>,
    text: Option<String>,
    stored_replies: i64,
}

impl ThreadRow {
    /// The **Comment** it holds, or `None` for a placeholder.
    fn into_comment(self) -> Option<CommentReadModel> {
        Some(CommentReadModel {
            number: self.number,
            posted_by: self.posted_by,
            avatar_key: self.avatar_key,
            written_at: self.written_at?,
            edited_at: self.edited_at,
            text: self.text?,
        })
    }
}

/// At most `limit` of the places directly under `post`, after skipping `offset`, oldest first by
/// number, each with every one of its **Replies**, so that a **Comment** takes one place however
/// many it has, and a placeholder one too.
pub async fn thread_page(
    pool: &PgPool,
    post: PostId,
    limit: i64,
    offset: i64,
) -> Result<Vec<ThreadPlaceReadModel>, sqlx::Error> {
    let (problem_id, solution_id) = post_columns(post);
    let on_the_page = visible_comments!(query_scalar!(
        "SELECT comments.id",
        "AND (comments.problem_id = $1 OR comments.solution_id = $2)
         AND comments.replies_to IS NULL
         ORDER BY comments.number LIMIT $3 OFFSET $4",
        problem_id,
        solution_id,
        limit,
        offset,
    ))
    .fetch_all(pool)
    .await?;
    let rows = visible_comments!(query_as!(
        ThreadRow,
        r#"SELECT comments.id, comments.number, comments.replies_to,
            (SELECT username FROM members WHERE members.id = comments.posted_by) AS "posted_by?",
            (SELECT avatar_key FROM members WHERE members.id = comments.posted_by)
                AS "avatar_key?",
            comments.written_at, comments.edited_at, comments.text,
            (SELECT count(*) FROM comments AS reply WHERE reply.replies_to = comments.id)
                AS "stored_replies!""#,
        "AND (comments.id = ANY($1) OR comments.replies_to = ANY($1))
         ORDER BY comments.number",
        &on_the_page,
    ))
    .fetch_all(pool)
    .await?;
    Ok(with_replies_under_each(rows))
}

/// How many places and how many **Comments** the thread of `post` shows across every page of
/// [`thread_page`].
pub async fn count_thread(
    pool: &PgPool,
    post: PostId,
) -> Result<ThreadCountReadModel, sqlx::Error> {
    let (problem_id, solution_id) = post_columns(post);
    visible_comments!(query_as!(
        ThreadCountReadModel,
        r#"SELECT count(*) FILTER (WHERE comments.text IS NOT NULL) AS "comment_count!",
            count(*) FILTER (WHERE comments.replies_to IS NULL) AS "places!""#,
        "AND (comments.problem_id = $1 OR comments.solution_id = $2)",
        problem_id,
        solution_id,
    ))
    .fetch_one(pool)
    .await
}

/// The **Comment** numbered `number`, or `None` when the thread of its **Post** does not show it and
/// when only a placeholder has the number.
/// Whether the reader may see that **Post** is still to be asked.
pub async fn single_comment(
    pool: &PgPool,
    number: i64,
) -> Result<Option<SingleCommentReadModel>, sqlx::Error> {
    let found = visible_comments!(query!(
        r#"SELECT comments.text AS "text!",
            COALESCE(above.number, comments.number) AS "directly_under_the_post!",
            (SELECT number FROM problems WHERE id = comments.problem_id) AS "problem?",
            (SELECT number FROM solutions WHERE id = comments.solution_id) AS "solution?""#,
        "AND comments.number = $1 AND comments.text IS NOT NULL",
        number,
    ))
    .fetch_optional(pool)
    .await?;
    Ok(found.and_then(|row| {
        Some(SingleCommentReadModel {
            post: post_numbered(row.problem, row.solution)?,
            directly_under_the_post: row.directly_under_the_post,
            text: row.text,
        })
    }))
}

/// How many places the thread of `post` shows before the one numbered `number`, in the order of
/// [`thread_page`].
pub async fn count_before(pool: &PgPool, post: PostId, number: i64) -> Result<i64, sqlx::Error> {
    let (problem_id, solution_id) = post_columns(post);
    visible_comments!(query_scalar!(
        r#"SELECT count(*) AS "before!""#,
        "AND (comments.problem_id = $1 OR comments.solution_id = $2)
         AND comments.replies_to IS NULL AND comments.number < $3",
        problem_id,
        solution_id,
        number,
    ))
    .fetch_one(pool)
    .await
}

/// The places of `rows` directly under their **Post**, each with its **Replies**, both in the order
/// they came in.
fn with_replies_under_each(rows: Vec<ThreadRow>) -> Vec<ThreadPlaceReadModel> {
    let mut directly_under_the_post = Vec::new();
    let mut replies: HashMap<Uuid, Vec<CommentReadModel>> = HashMap::new();
    for row in rows {
        match row.replies_to {
            // A Reply leaves no placeholder, so each of these holds a Comment.
            Some(above) => replies.entry(above).or_default().extend(row.into_comment()),
            None => directly_under_the_post.push(row),
        }
    }
    directly_under_the_post
        .into_iter()
        .map(|row| ThreadPlaceReadModel {
            number: row.number,
            replies: replies.remove(&row.id).unwrap_or_default(),
            stored_replies: row.stored_replies,
            comment: row.into_comment(),
        })
        .collect()
}

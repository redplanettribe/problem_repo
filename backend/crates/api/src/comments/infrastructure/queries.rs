use std::collections::HashMap;

use domain::problems::{PostId, PostKind};
use sqlx::PgPool;
use uuid::Uuid;

use super::read_models::{CommentReadModel, ThreadCommentReadModel, ThreadCountReadModel};

/// Runs a sqlx macro over the **Comments** a thread shows: the one place that decides which those
/// are, so its pages and its counts agree on it. A **Hidden** one, a placeholder and every
/// **Reply** under either are left out, for every reader.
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
                    WHERE comments.text IS NOT NULL AND comments.hidden_at IS NULL
                      AND (above.id IS NULL
                           OR (above.text IS NOT NULL AND above.hidden_at IS NULL)) "
                + $rest
            $(, $arg)*
        )
    };
}

/// At most `limit` of the **Comments** directly under `post`, after skipping `offset`, oldest
/// first by number, each with every one of its **Replies**, so that a **Comment** takes one place
/// however many it has.
pub async fn thread_page(
    pool: &PgPool,
    post: PostId,
    limit: i64,
    offset: i64,
) -> Result<Vec<ThreadCommentReadModel>, sqlx::Error> {
    let (problem_id, solution_id) = columns_of(post);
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
    let comments = visible_comments!(query_as!(
        CommentReadModel,
        r#"SELECT comments.id, comments.number, comments.replies_to,
            (SELECT username FROM members WHERE members.id = comments.posted_by) AS "posted_by?",
            (SELECT avatar_key FROM members WHERE members.id = comments.posted_by)
                AS "avatar_key?",
            comments.written_at AS "written_at!", comments.edited_at, comments.text AS "text!",
            (SELECT count(*) FROM comments AS reply WHERE reply.replies_to = comments.id)
                AS "stored_replies!""#,
        "AND (comments.id = ANY($1) OR comments.replies_to = ANY($1))
         ORDER BY comments.number",
        &on_the_page,
    ))
    .fetch_all(pool)
    .await?;
    Ok(with_replies_under_each(comments))
}

/// How many **Comments** the thread of `post` shows across every page of [`thread_page`].
pub async fn count_thread(
    pool: &PgPool,
    post: PostId,
) -> Result<ThreadCountReadModel, sqlx::Error> {
    let (problem_id, solution_id) = columns_of(post);
    visible_comments!(query_as!(
        ThreadCountReadModel,
        r#"SELECT count(*) AS "comments!",
            count(*) FILTER (WHERE comments.replies_to IS NULL) AS "directly_under_the_post!""#,
        "AND (comments.problem_id = $1 OR comments.solution_id = $2)",
        problem_id,
        solution_id,
    ))
    .fetch_one(pool)
    .await
}

/// The values of `problem_id` and `solution_id` in the rows of the **Comments** under `post`.
fn columns_of(post: PostId) -> (Option<Uuid>, Option<Uuid>) {
    match post.kind {
        PostKind::Problem => (Some(post.id), None),
        PostKind::Solution => (None, Some(post.id)),
    }
}

/// The **Comments** of `comments` directly under their **Post**, each with its **Replies**, both
/// in the order they came in.
fn with_replies_under_each(comments: Vec<CommentReadModel>) -> Vec<ThreadCommentReadModel> {
    let mut directly_under_the_post = Vec::new();
    let mut replies: HashMap<Uuid, Vec<CommentReadModel>> = HashMap::new();
    for comment in comments {
        match comment.replies_to {
            Some(above) => replies.entry(above).or_default().push(comment),
            None => directly_under_the_post.push(comment),
        }
    }
    directly_under_the_post
        .into_iter()
        .map(|comment| ThreadCommentReadModel {
            replies: replies.remove(&comment.id).unwrap_or_default(),
            comment,
        })
        .collect()
}

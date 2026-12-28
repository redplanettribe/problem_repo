//! **Comments** and **Replies**, stored by the adapter production writes one with, and what is
//! stored of them. SQL that writes is left only for the states no adapter stores yet: a
//! **Hidden** one, a placeholder, and one that is gone.

use api::{CONSENT_VERSION, PgCommentRepository, PgMemberRepository};
use domain::comments::CommentText;
use domain::comments::application::{
    CommentRepository, NewComment, SentTo, WriteCommentError, WriteCommentRequest, WrittenComment,
    write_comment,
};
use domain::problems::PostNumber;
use sqlx::{PgExecutor, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{LoggedIn, block_list_key};

/// `member` sends the form that writes `text` to `sent_to`, now: the use case, over the adapters
/// production uses, since no route calls it yet.
pub async fn write_comment_as(
    pool: &PgPool,
    member: &LoggedIn,
    sent_to: SentTo,
    text: &str,
) -> Result<WrittenComment, WriteCommentError> {
    let request = WriteCommentRequest {
        member: &member.member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        sent_to,
        text,
    };
    write_comment(
        &PgMemberRepository::new(pool, &block_list_key()),
        &PgCommentRepository::new(pool),
        request,
        OffsetDateTime::now_utc(),
    )
    .await
}

/// Stores `text` as a **Comment** directly under `post`, written by `poster` just now, and answers
/// its number. What the adapter refuses, such as a **Hidden** **Post**, fails the test.
pub async fn with_comment(pool: &PgPool, poster: &LoggedIn, post: PostNumber, text: &str) -> i64 {
    store(pool, poster, SentTo::Post(post), text).await
}

/// Stores `text` as a **Reply** sent to the **Comment** numbered `answered`, written by `poster`
/// just now, and answers its number. What the adapter refuses, such as a **Hidden** **Comment**,
/// fails the test.
pub async fn with_reply(pool: &PgPool, poster: &LoggedIn, answered: i64, text: &str) -> i64 {
    store(pool, poster, SentTo::Comment(answered), text).await
}

async fn store(pool: &PgPool, poster: &LoggedIn, sent_to: SentTo, text: &str) -> i64 {
    let comment = NewComment {
        id: Uuid::now_v7(),
        text: CommentText::new(text).unwrap(),
        written_at: OffsetDateTime::now_utc(),
    };
    PgCommentRepository::new(pool)
        .write(&comment, sent_to, poster.member.id())
        .await
        .unwrap()
        .unwrap_or_else(|refused| panic!("{text:?} was not written: {refused}"))
        .number
}

/// Writes on `executor`, a pool or a transaction, that the **Comment** numbered `number` is
/// **Hidden** as spam.
pub async fn write_comment_hide(executor: impl PgExecutor<'_>, number: i64) {
    let hidden = sqlx::query(
        "UPDATE comments SET hidden_at = now(), hidden_reason = 'spam' WHERE number = $1",
    )
    .bind(number)
    .execute(executor)
    .await
    .unwrap();
    assert_eq!(hidden.rows_affected(), 1, "no Comment {number}");
}

/// Leaves of the **Comment** numbered `number` what a removal leaves of one with **Replies**: a
/// placeholder.
pub async fn leave_a_placeholder(executor: impl PgExecutor<'_>, number: i64) {
    let left = sqlx::query(
        "UPDATE comments
         SET text = NULL, posted_by = NULL, written_at = NULL, edited_at = NULL
         WHERE number = $1",
    )
    .bind(number)
    .execute(executor)
    .await
    .unwrap();
    assert_eq!(left.rows_affected(), 1, "no Comment {number}");
}

/// Deletes the row of the **Comment** or the placeholder numbered `number`.
pub async fn delete_comment_row(executor: impl PgExecutor<'_>, number: i64) {
    let deleted = sqlx::query("DELETE FROM comments WHERE number = $1")
        .bind(number)
        .execute(executor)
        .await
        .unwrap();
    assert_eq!(deleted.rows_affected(), 1, "no Comment {number}");
}

/// What is stored of a **Comment**, a **Reply** or a placeholder.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct CommentRow {
    pub number: i64,
    /// Its **Post**, as `problem 1` or `solution 2`.
    pub post: String,
    /// The number of the **Comment** a **Reply** hangs under.
    pub hangs_under: Option<i64>,
    pub text: Option<String>,
    /// The **Username** of who posted it.
    pub posted_by: Option<String>,
}

/// Every row of `comments`, by number.
pub async fn stored_comments(pool: &PgPool) -> Vec<CommentRow> {
    sqlx::query_as(
        "SELECT c.number,
                coalesce('problem ' || p.number, 'solution ' || s.number) AS post,
                above.number AS hangs_under, c.text, m.username AS posted_by
         FROM comments AS c
         LEFT JOIN problems AS p ON p.id = c.problem_id
         LEFT JOIN solutions AS s ON s.id = c.solution_id
         LEFT JOIN comments AS above ON above.id = c.replies_to
         LEFT JOIN members AS m ON m.id = c.posted_by
         ORDER BY c.number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Makes the database refuse every **Comment** from now on, by a check that no text passes, for a
/// test about what a write that fails says.
pub async fn refuse_comments(pool: &PgPool) {
    sqlx::query("ALTER TABLE comments ADD CONSTRAINT refuse_comments CHECK (false) NOT VALID")
        .execute(pool)
        .await
        .unwrap();
}

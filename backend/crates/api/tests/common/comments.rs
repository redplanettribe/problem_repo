//! **Comments** and **Replies**, stored by the adapter production writes one with, and what is
//! stored of them. SQL that writes is left only for the states no adapter stores yet: a
//! **Hidden** one, a placeholder, and one that is gone.

use api::{
    CONSENT_VERSION, PgCommentRepository, PgMemberRepository, RecordingSender, SenderAdapter,
};
use domain::comments::CommentText;
use domain::comments::application::{
    CommentRepository, CommentWritten, CommentingState, NewComment, SentTo, WriteCommentError,
    WriteCommentRequest, commenting_state, write_comment,
};
use domain::problems::PostNumber;
use sqlx::{PgExecutor, PgPool};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::problems::caps_refusing_nothing;
use super::{
    LoggedIn, NewProblem, NewSolution, block_list_key, logged_in_member, with_problem,
    with_solution,
};

/// The **Problem** and the **Solution** of [`ana_and_two_posts`], of the same number.
pub const PROBLEM: PostNumber = PostNumber::problem(1);
pub const SOLUTION: PostNumber = PostNumber::solution(1);

/// Ana, who posted a **Problem** and a **Solution**, both numbered 1.
pub async fn ana_and_two_posts(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    let problem = with_problem(pool, &ana, NewProblem::titled("Baches en la avenida")).await;
    let solution = with_solution(pool, &ana, NewSolution::named("Mapita"), problem).await;
    assert_eq!((problem, solution), (PROBLEM.number, SOLUTION.number));
    ana
}

/// `member` sends the form that writes `text` to `sent_to`, now: the use case, over the adapters
/// production uses, since no route calls it yet.
pub async fn write_comment_as(
    pool: &PgPool,
    member: &LoggedIn,
    sent_to: SentTo,
    text: &str,
) -> Result<CommentWritten, WriteCommentError> {
    write_comment_telling(pool, &RecordingSender::default(), member, sent_to, text).await
}

/// [`write_comment_as`], with the emails to the **Operator** going to `emails`.
pub async fn write_comment_telling(
    pool: &PgPool,
    emails: &RecordingSender,
    member: &LoggedIn,
    sent_to: SentTo,
    text: &str,
) -> Result<CommentWritten, WriteCommentError> {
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
        &SenderAdapter::Recording(emails.clone()),
        request,
        OffsetDateTime::now_utc(),
    )
    .await
}

/// Whether `member` may write a **Comment** now, as the thread will ask before it shows the form.
pub async fn commenting_state_of(pool: &PgPool, member: &LoggedIn) -> CommentingState {
    commenting_state(
        &PgMemberRepository::new(pool, &block_list_key()),
        &PgCommentRepository::new(pool),
        &member.member,
        OffsetDateTime::now_utc(),
    )
    .await
    .unwrap()
}

/// Stores `text` as a **Comment** directly under `post`, written by `poster` just now, and answers
/// its number. The caps in force refuse nothing, so a test fills one without meeting it; what the
/// adapter refuses besides, such as a **Hidden** **Post** or the same text there twice, fails the
/// test.
pub async fn with_comment(pool: &PgPool, poster: &LoggedIn, post: PostNumber, text: &str) -> i64 {
    store(pool, poster, SentTo::Post(post), text, Duration::ZERO).await
}

/// Stores `count` **Comments** directly under `post`, written by `poster` `ago` before now, as
/// [`with_comment`] does, and answers their numbers. Each one's text is its place in the count.
pub async fn with_comments_ago(
    pool: &PgPool,
    poster: &LoggedIn,
    post: PostNumber,
    count: usize,
    ago: Duration,
) -> Vec<i64> {
    let mut numbers = Vec::with_capacity(count);
    for place in 1..=count {
        let text = format!("Comentario {place}");
        numbers.push(store(pool, poster, SentTo::Post(post), &text, ago).await);
    }
    numbers
}

/// Stores `text` as a **Reply** sent to the **Comment** numbered `answered`, written by `poster`
/// just now, and answers its number, as [`with_comment`] does.
pub async fn with_reply(pool: &PgPool, poster: &LoggedIn, answered: i64, text: &str) -> i64 {
    store(
        pool,
        poster,
        SentTo::Comment(answered),
        text,
        Duration::ZERO,
    )
    .await
}

async fn store(
    pool: &PgPool,
    poster: &LoggedIn,
    sent_to: SentTo,
    text: &str,
    ago: Duration,
) -> i64 {
    let comment = NewComment {
        id: Uuid::now_v7(),
        text: CommentText::new(text).unwrap(),
        written_at: OffsetDateTime::now_utc() - ago,
    };
    PgCommentRepository::new(pool)
        .write(
            &comment,
            sent_to,
            poster.member.id(),
            &caps_refusing_nothing(comment.written_at),
        )
        .await
        .unwrap()
        .unwrap_or_else(|refused| panic!("{text:?} was not written: {refused}"))
        .comment
        .number
}

/// Takes the **Comment** numbered `number`, which has no **Replies**, off the site as its
/// **Member's** removal of it does: its row goes and its record stays.
pub async fn remove_comment_leaving_its_record(pool: &PgPool, number: i64) {
    let removed = sqlx::query(
        "WITH removed AS (DELETE FROM comments WHERE number = $1 RETURNING *)
         INSERT INTO removed_comments
             (number, post_kind, post_number, written_at, removed_at, posted_by)
         SELECT removed.number,
                CASE WHEN p.id IS NULL THEN 'solution' ELSE 'problem' END,
                coalesce(p.number, s.number), removed.written_at, now(), removed.posted_by
         FROM removed
         LEFT JOIN problems AS p ON p.id = removed.problem_id
         LEFT JOIN solutions AS s ON s.id = removed.solution_id",
    )
    .bind(number)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(removed.rows_affected(), 1, "no Comment {number}");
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

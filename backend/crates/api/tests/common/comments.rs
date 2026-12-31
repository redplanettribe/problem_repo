//! **Comments** and **Replies**, stored by the adapter production writes one with, and what is
//! stored of them, of the **Votes** on them and of the removed ones; and a thread as it is read. SQL that writes is left only for a hide under way, which
//! the maintainer's command commits by itself.

use api::{
    CONSENT_VERSION, CommentCommandError, CommentToHide, CommentToRemove, CommentToUnhide,
    PgCommentRepository, PgCommentVoteRepository, PgMemberRepository, RecordingSender,
    SenderAdapter, hide_comment_by_number, remove_comment_by_number, unhide_comment_by_number,
};
use axum::http::StatusCode;
use domain::comments::CommentText;
use domain::comments::application::{
    CommentEditing, CommentRemoved, CommentRepository, CommentWritten, CommentingState, NewComment,
    RemoveCommentError, SentTo, WriteCommentError, WriteCommentRequest, cast_vote,
    commenting_state, remove_comment, withdraw_vote, write_comment,
};
use domain::problems::application::{VoteError, VoteRequest};
use domain::problems::{PostKind, PostNumber, Remover};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::posts::refuse_hides_in;
use super::problems::caps_refusing_nothing;
use super::{
    LoggedIn, NewProblem, NewSolution, OnTheSite, TestResponse, block_list_key, logged_in_member,
    press, read_as, with_problem, with_solution,
};

/// Where the thread of `post` is read.
pub fn thread_uri(post: PostNumber) -> String {
    let posts = match post.kind {
        PostKind::Problem => "problems",
        PostKind::Solution => "solutions",
    };
    format!("/api/v1/{posts}/{}/comments", post.number)
}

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

/// `member` sends the form at the end of the thread of `post`, with the fields of `body`.
pub async fn send_comment_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    post: PostNumber,
    body: &str,
) -> TestResponse {
    press(on, &thread_uri(post), body, Some(&member.cookie)).await
}

/// `member` sends the form under the **Comment** numbered `answered`, with the fields of `body`.
pub async fn send_reply_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    answered: i64,
    body: &str,
) -> TestResponse {
    press(on, &replies_uri(answered), body, Some(&member.cookie)).await
}

/// Where the form under the **Comment** numbered `answered` posts.
pub fn replies_uri(answered: i64) -> String {
    format!("/api/v1/comments/{answered}/replies")
}

/// `member` writes `text` to `sent_to`, now: the use case, over the adapters production uses, for a
/// test about what it answers and not about the page the browser is sent to.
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

/// What the use case of either action is asked when `member` votes on the **Comment** numbered
/// `number`.
const fn vote_request(member: &LoggedIn, number: i64) -> VoteRequest<'_> {
    VoteRequest {
        member: &member.member,
        consent_version: CONSENT_VERSION,
        number,
    }
}

/// `member` casts a **Vote** on the **Comment** numbered `number`, now: the use case, over the
/// adapters production uses, for a test about what it answers or one that arranges a **Vote**.
pub async fn cast_vote_on_comment_as(
    pool: &PgPool,
    member: &LoggedIn,
    number: i64,
) -> Result<(), VoteError> {
    cast_vote(
        &PgMemberRepository::new(pool, &block_list_key()),
        &PgCommentVoteRepository::new(pool),
        vote_request(member, number),
        OffsetDateTime::now_utc(),
    )
    .await
}

/// `member` withdraws their **Vote** on the **Comment** numbered `number`, as
/// [`cast_vote_on_comment_as`] casts one.
pub async fn withdraw_vote_on_comment_as(
    pool: &PgPool,
    member: &LoggedIn,
    number: i64,
) -> Result<(), VoteError> {
    withdraw_vote(
        &PgMemberRepository::new(pool, &block_list_key()),
        &PgCommentVoteRepository::new(pool),
        vote_request(member, number),
        OffsetDateTime::now_utc(),
    )
    .await
}

/// Where the pill of the **Comment** numbered `number` posts to cast a **Vote**.
pub fn comment_vote_uri(number: i64) -> String {
    format!("/api/v1/comments/{number}/vote")
}

/// Where that pill posts to withdraw one.
pub fn comment_vote_withdrawal_uri(number: i64) -> String {
    format!("{}/withdraw", comment_vote_uri(number))
}

/// `member` presses the pill of the **Comment** numbered `number` to cast a **Vote**, with `body` as
/// the form writes it, such as `orden=recientes`.
pub async fn press_vote_on_comment_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    press(on, &comment_vote_uri(number), body, Some(&member.cookie)).await
}

/// `member` presses it again to withdraw their **Vote**, with `body` as [`press_vote_on_comment_as`]
/// takes it.
pub async fn press_withdraw_vote_on_comment_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = comment_vote_withdrawal_uri(number);
    press(on, &uri, body, Some(&member.cookie)).await
}

/// Every **Vote** on a **Comment**: the number of that one and the **Username** of who holds it, in
/// that order.
pub async fn votes_on_comments(pool: &PgPool) -> Vec<(i64, String)> {
    sqlx::query_as(
        "SELECT number, username FROM comment_votes
         JOIN comments ON comments.id = comment_id
         JOIN members ON members.id = member_id
         ORDER BY number, username",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// What `reader` (nobody when `None`) reads of the page `page` of the thread of `post`, in its
/// default order.
pub async fn thread_page_of(
    pool: &PgPool,
    post: PostNumber,
    page: u32,
    reader: Option<&LoggedIn>,
) -> Value {
    let uri = format!("{}?page={page}", thread_uri(post));
    let response = read_as(pool, &uri, reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

/// The number of each **Comment** and **Reply** of `thread`, in the order they are read, with its count
/// of **Votes**, null where none is told, and whether the reader holds one. The line in the place of a
/// **Comment** has neither field, which reads as null and false.
pub fn votes_in(thread: &Value) -> Vec<(i64, Option<i64>, bool)> {
    let told = |comment: &Value| {
        (
            comment["number"].as_i64().unwrap(),
            comment["votes"].as_i64(),
            comment["votedByMe"] == true,
        )
    };
    let places = thread["comments"].as_array().unwrap().iter();
    places
        .flat_map(|place| {
            let replies = place["replies"].as_array().unwrap().iter();
            std::iter::once(told(place)).chain(replies.map(told))
        })
        .collect()
}

/// Each of `voters` casts a **Vote** on each of the **Comments** `numbers`, in that order.
pub async fn with_votes_on_comments(pool: &PgPool, voters: &[&LoggedIn], numbers: &[i64]) {
    for number in numbers {
        for voter in voters {
            cast_vote_on_comment_as(pool, voter, *number)
                .await
                .unwrap_or_else(|refused| panic!("no Vote was cast on {number}: {refused}"));
        }
    }
}

/// The number of each **Comment**, or placeholder, that holds a **Vote**, by number.
pub async fn voted_comments(pool: &PgPool) -> Vec<i64> {
    let votes = votes_on_comments(pool).await.into_iter();
    let mut numbers: Vec<_> = votes.map(|(number, _)| number).collect();
    numbers.dedup();
    numbers
}

/// Locks every **Vote** on the **Comment** numbered `number` on `transaction`, as whatever deletes
/// them does, so that a test decides when what waits for them goes on.
pub async fn lock_votes_on_comment(transaction: &mut PgConnection, number: i64) {
    let locked = sqlx::query(
        "SELECT FROM comment_votes
         WHERE comment_id = (SELECT id FROM comments WHERE number = $1) FOR UPDATE",
    )
    .bind(number)
    .execute(transaction)
    .await
    .unwrap();
    assert_ne!(locked.rows_affected(), 0, "no Vote on {number}");
}

/// Whether `member` may write a **Comment** now, as the thread asks before it shows the form.
pub async fn commenting_state_of(pool: &PgPool, member: &LoggedIn) -> CommentingState {
    commenting_state(
        &PgMemberRepository::new(pool, &block_list_key()),
        &PgCommentRepository::new(pool),
        &member.member,
        CONSENT_VERSION,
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

/// Gives the **Comment** numbered `number` the number `to`, for a test that looks for one nothing else
/// it reads holds by chance.
pub async fn renumber_comment(pool: &PgPool, number: i64, to: i64) {
    let renumbered = sqlx::query("UPDATE comments SET number = $1 WHERE number = $2")
        .bind(to)
        .bind(number)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(renumbered.rows_affected(), 1, "no Comment {number}");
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

/// Where the edit form of the **Comment** numbered `number` posts.
pub fn comment_edit_uri(number: i64) -> String {
    format!("/api/v1/comments/{number}/edit")
}

/// `member` saves the edit form of the **Comment** numbered `number`, with the fields of `body`.
pub async fn send_comment_edit_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    press(on, &comment_edit_uri(number), body, Some(&member.cookie)).await
}

/// Stores `text` over that of the **Comment** numbered `number`, which `poster` posted, edited at
/// `at`: the adapter production uses, for a test that names the date.
pub async fn with_comment_edited_at(
    pool: &PgPool,
    poster: &LoggedIn,
    number: i64,
    text: &str,
    at: OffsetDateTime,
) {
    let text = CommentText::new(text).unwrap();
    let edited = PgCommentRepository::new(pool)
        .edit(number, poster.member.id(), Some(&text), at)
        .await
        .unwrap();
    assert_eq!(edited, CommentEditing::Edited, "the Comment {number}");
}

/// Where the confirmation page of removing the **Comment** numbered `number` posts.
pub fn comment_removal_uri(number: i64) -> String {
    format!("/api/v1/comments/{number}/remove")
}

/// `member` presses "Sí, eliminar" on the **Comment** numbered `number`, on the confirmation page
/// reached from page `page` of the thread of `post`.
pub async fn press_remove_comment_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    post: PostNumber,
    page: i64,
) -> TestResponse {
    let body = format!("post={}-{}&page={page}", post.kind.name(), post.number);
    press(on, &comment_removal_uri(number), body, Some(&member.cookie)).await
}

/// `member` removes the **Comment** numbered `number`, now: the use case, over the adapter production
/// uses, for a test about what it answers and not about the page the browser is sent to.
pub async fn remove_comment_as(
    pool: &PgPool,
    member: &LoggedIn,
    number: i64,
) -> Result<CommentRemoved, RemoveCommentError> {
    remove_comment(
        &PgCommentRepository::new(pool),
        number,
        Remover::Poster(member.member.id()),
        OffsetDateTime::now_utc(),
    )
    .await
}

/// What `backend comment remove --number <number> --reason spam` runs.
pub async fn remove_comment_by_command(
    pool: &PgPool,
    number: i64,
) -> Result<(), CommentCommandError> {
    let comment = CommentToRemove::read(&number.to_string(), "spam").unwrap();
    remove_comment_by_number(pool, &comment).await
}

/// What [`remove_comment_by_command`] runs with `--with-replies`.
pub async fn remove_comment_with_replies_by_command(
    pool: &PgPool,
    number: i64,
) -> Result<(), CommentCommandError> {
    let comment = CommentToRemove::read(&number.to_string(), "spam").unwrap();
    remove_comment_by_number(pool, &comment.with_replies()).await
}

/// What `backend comment hide --number <number> --reason spam` runs.
pub async fn hide_comment_by_command(
    pool: &PgPool,
    number: i64,
) -> Result<(), CommentCommandError> {
    let comment = CommentToHide::read(&number.to_string(), "spam", None).unwrap();
    hide_comment_by_number(pool, &comment).await
}

/// What [`hide_comment_by_command`] runs with `--with-replies`.
pub async fn hide_comment_with_replies_by_command(
    pool: &PgPool,
    number: i64,
) -> Result<(), CommentCommandError> {
    let comment = CommentToHide::read(&number.to_string(), "spam", None).unwrap();
    hide_comment_by_number(pool, &comment.with_replies()).await
}

/// What `backend comment unhide --number <number>` runs.
pub async fn unhide_comment_by_command(
    pool: &PgPool,
    number: i64,
) -> Result<(), CommentCommandError> {
    let comment = CommentToUnhide::read(&number.to_string()).unwrap();
    unhide_comment_by_number(pool, &comment).await
}

/// What [`unhide_comment_by_command`] runs with `--with-replies`.
pub async fn unhide_comment_with_replies_by_command(
    pool: &PgPool,
    number: i64,
) -> Result<(), CommentCommandError> {
    let comment = CommentToUnhide::read(&number.to_string()).unwrap();
    unhide_comment_by_number(pool, &comment.with_replies()).await
}

/// Stores `text` as a **Reply** by `poster` under the **Comment** numbered `above` within
/// `transaction`, which the write adapter cannot do, for a test about a write that waits for it.
/// Answers its number.
pub async fn insert_reply(
    transaction: &mut PgConnection,
    poster: &LoggedIn,
    above: i64,
    text: &str,
) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO comments
             (id, problem_id, solution_id, replies_to, text, posted_by, written_at)
         SELECT gen_random_uuid(), problem_id, solution_id, id, $2, $3, now()
         FROM comments WHERE number = $1 RETURNING number",
    )
    .bind(above)
    .bind(text)
    .bind(poster.member.id().as_uuid())
    .fetch_one(transaction)
    .await
    .unwrap()
}

/// Locks the row of the **Comment** numbered `number` on `transaction`, so that a test decides when
/// what waits for it goes on.
pub async fn lock_comment(transaction: &mut PgConnection, number: i64) {
    sqlx::query("SELECT FROM comments WHERE number = $1 FOR UPDATE")
        .bind(number)
        .execute(transaction)
        .await
        .unwrap();
}

/// Writes on `executor` that the **Comment** numbered `number` is **Hidden** as spam, for a test that
/// holds a hide under way in a transaction of its own.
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

/// What a **Comment** records of a hide.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CommentHideRow {
    pub number: i64,
    pub hidden_at: Option<OffsetDateTime>,
    pub hidden_reason: Option<String>,
    pub hidden_note: Option<String>,
    pub hidden_with_comment: bool,
}

/// What every row of `comments` records of a hide, **Hidden** or not, by number.
pub async fn comment_hides(pool: &PgPool) -> Vec<CommentHideRow> {
    sqlx::query_as(
        "SELECT number, hidden_at, hidden_reason, hidden_note, hidden_with_comment
         FROM comments ORDER BY number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The record of a **Removed** **Comment**.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct CommentRecordRow {
    pub number: i64,
    /// Its **Post**, as `problem 1` or `solution 2`.
    pub post: String,
    pub written_at: OffsetDateTime,
    pub removed_at: OffsetDateTime,
    /// The **Username** of who posted it.
    pub posted_by: Option<String>,
    pub removed_reason: Option<String>,
    pub hidden_at: Option<OffsetDateTime>,
    pub hidden_reason: Option<String>,
}

/// Every row of `removed_comments`, by number.
pub async fn comment_records(pool: &PgPool) -> Vec<CommentRecordRow> {
    sqlx::query_as(
        "SELECT r.number, r.post_kind || ' ' || r.post_number AS post, r.written_at,
                r.removed_at, m.username AS posted_by, r.removed_reason, r.hidden_at,
                r.hidden_reason
         FROM removed_comments AS r
         LEFT JOIN members AS m ON m.id = r.posted_by
         ORDER BY r.number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Makes the database refuse every hide of a **Comment** from now on, for a test about what a write
/// that fails halfway leaves.
pub async fn refuse_comment_hides(pool: &PgPool) {
    refuse_hides_in(pool, "comments").await;
}

/// Makes the database refuse every **Comment** from now on, by a check that no text passes, for a
/// test about what a write that fails says.
pub async fn refuse_comments(pool: &PgPool) {
    sqlx::query("ALTER TABLE comments ADD CONSTRAINT refuse_comments CHECK (false) NOT VALID")
        .execute(pool)
        .await
        .unwrap();
}

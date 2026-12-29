//! Time passing, by rewriting a row's timestamps into the past: production has no clock to
//! move, and nothing sleeps.
//!
//! One function per thing that ages, named for it and for its scope: every row of it, or one
//! **Member's**, one **Post's** or one **Login's** where the name says so. None moves the whole
//! site. Each takes its age as a [`Duration`], which Postgres reads as an interval of that many
//! microseconds; a moment is an [`OffsetDateTime`].
//!
//! - `let_<things>_age(by)` moves each of them `by` into the past.
//! - `date_<thing>(.., ago)` sets when it happened to `ago` before now.
//! - `<thing>_at(.., at)` sets when it happened to the moment `at`.
//! - `let_<blocks>_lapse_in(from_now)` sets when a block ends to `from_now` from now, in the
//!   past when `from_now` is negative.

use domain::problems::PostNumber;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use super::LoggedIn;
use super::posts::table_of;

/// Runs `statement`, whose one parameter is `duration`.
async fn execute(pool: &PgPool, statement: &'static str, duration: Duration) {
    sqlx::query(statement)
        .bind(duration)
        .execute(pool)
        .await
        .unwrap();
}

// Members and their Logins.

/// Lets `by` pass for every login attempt and **Pending login**, by moving when its code
/// expires, when it was verified and when its hold ends.
pub async fn let_login_attempts_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE login_attempts
         SET code_expires_at = code_expires_at - $1,
             verified_at = verified_at - $1,
             hold_expires_at = hold_expires_at - $1",
        by,
    )
    .await;
}

/// Lets `by` of the 10 minutes of every **Login code** pass, by moving when it expires, and
/// nothing else of its login attempt.
pub async fn let_login_codes_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE login_attempts SET code_expires_at = code_expires_at - $1",
        by,
    )
    .await;
}

/// Lets `by` pass for every send of a **Login code** on record, as the caps on asking count
/// them.
pub async fn let_login_code_sends_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE sent_login_codes SET sent_at = sent_at - $1",
        by,
    )
    .await;
}

/// Lets `by` pass for every session, by moving when it started and when it was last seen.
pub async fn let_sessions_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE sessions SET created_at = created_at - $1, last_seen_at = last_seen_at - $1",
        by,
    )
    .await;
}

/// Dates every session of `member`: it started `started_ago` and was last seen `last_seen_ago`
/// before now.
pub async fn date_sessions_of(
    pool: &PgPool,
    member: &LoggedIn,
    started_ago: Duration,
    last_seen_ago: Duration,
) {
    sqlx::query(
        "UPDATE sessions SET created_at = now() - $2, last_seen_at = now() - $3
         WHERE member_id = $1",
    )
    .bind(member.member.id().as_uuid())
    .bind(started_ago)
    .bind(last_seen_ago)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets `by` pass for `member`'s consent to the **Privacy notice**, by moving when they gave
/// it, and so when their first day ends.
pub async fn let_consent_of_age(pool: &PgPool, member: &LoggedIn, by: Duration) {
    sqlx::query("UPDATE members SET consented_at = consented_at - $2 WHERE id = $1")
        .bind(member.member.id().as_uuid())
        .bind(by)
        .execute(pool)
        .await
        .unwrap();
}

/// Ends `member`'s first day, by moving when they consented two days into the past.
pub async fn end_first_day_of(pool: &PgPool, member: &LoggedIn) {
    let_consent_of_age(pool, member, Duration::days(2)).await;
}

/// Lets every block of a **Login** that has one end `from_now` from now: lapsed when `from_now` is
/// negative, though the cleanup has yet to lift it.
pub async fn let_blocks_lapse_in(pool: &PgPool, from_now: Duration) {
    execute(
        pool,
        "UPDATE logins SET blocked_until = now() + $1 WHERE blocked_until IS NOT NULL",
        from_now,
    )
    .await;
}

/// Lets the block of every **Login** of the **Member** `username` end `from_now` from now.
pub async fn let_block_of_lapse_in(pool: &PgPool, username: &str, from_now: Duration) {
    sqlx::query(
        "UPDATE logins SET blocked_until = now() + $2
         WHERE member_id = (SELECT id FROM members WHERE username = $1)",
    )
    .bind(username)
    .bind(from_now)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets every block on the **Block list** end `from_now` from now.
pub async fn let_listed_blocks_lapse_in(pool: &PgPool, from_now: Duration) {
    execute(
        pool,
        "UPDATE block_list SET blocked_until = now() + $1",
        from_now,
    )
    .await;
}

/// Lets the block the **Block list** holds for the **Login** hashed as `login_hash` end `from_now`
/// from now.
pub async fn let_listed_block_of_lapse_in(pool: &PgPool, login_hash: &[u8], from_now: Duration) {
    sqlx::query("UPDATE block_list SET blocked_until = now() + $2 WHERE login_hash = $1")
        .bind(login_hash)
        .bind(from_now)
        .execute(pool)
        .await
        .unwrap();
}

// Problems.

/// Lets `by` pass for every **Problem**, by moving when it was posted and last changed.
pub async fn let_problems_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE problems SET created_at = created_at - $1, updated_at = updated_at - $1",
        by,
    )
    .await;
}

/// Dates the **Problem** titled `title` as posted, and last changed, `ago` before now.
pub async fn date_problem_titled(pool: &PgPool, title: &str, ago: Duration) {
    sqlx::query(
        "UPDATE problems SET created_at = now() - $2, updated_at = now() - $2 WHERE title = $1",
    )
    .bind(title)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets `by` pass for the last edit of every **Problem**, by moving when it was edited and
/// last changed.
pub async fn let_problem_edits_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE problems SET edited_at = edited_at - $1, updated_at = updated_at - $1",
        by,
    )
    .await;
}

/// Sets the last edit of the **Problem** numbered `number`, and its last change, to `at`.
pub async fn problem_edited_at(pool: &PgPool, number: i64, at: OffsetDateTime) {
    sqlx::query("UPDATE problems SET edited_at = $2, updated_at = $2 WHERE number = $1")
        .bind(number)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
}

// Solutions.

/// Lets `by` pass for every **Solution**, by moving when it was posted and last changed.
pub async fn let_solutions_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE solutions SET created_at = created_at - $1, updated_at = updated_at - $1",
        by,
    )
    .await;
}

/// Dates every **Solution** as posted `ago` before now, leaving when it last changed.
pub async fn date_solutions(pool: &PgPool, ago: Duration) {
    execute(pool, "UPDATE solutions SET created_at = now() - $1", ago).await;
}

/// Lets `by` pass for every check of a **Repository**.
pub async fn let_repository_checks_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE repository_checks SET checked_at = checked_at - $1",
        by,
    )
    .await;
}

/// Lets `by` pass for every statement that a **Solution** **Addresses** a **Problem**.
pub async fn let_statements_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE solution_addresses_problem SET said_at = said_at - $1",
        by,
    )
    .await;
}

/// Lets `by` pass for every statement that the **Solution** numbered `number` **Addresses** a
/// **Problem**.
pub async fn let_statements_of_solution_age(pool: &PgPool, number: i64, by: Duration) {
    sqlx::query(
        "UPDATE solution_addresses_problem SET said_at = said_at - $2
         WHERE solution_id = (SELECT id FROM solutions WHERE number = $1)",
    )
    .bind(number)
    .bind(by)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets `by` pass for every statement logged, as the caps on saying one count them.
pub async fn let_logged_statements_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE address_statements SET said_at = said_at - $1",
        by,
    )
    .await;
}

/// Dates every statement logged as said `ago` before now.
pub async fn date_logged_statements(pool: &PgPool, ago: Duration) {
    execute(
        pool,
        "UPDATE address_statements SET said_at = now() - $1",
        ago,
    )
    .await;
}

// Comments.

/// Lets `by` pass for every **Comment**, one still there and the record of a **Removed** one alike, by
/// moving when it was written.
pub async fn let_comments_age(pool: &PgPool, by: Duration) {
    execute(pool, "UPDATE comments SET written_at = written_at - $1", by).await;
    let records = "UPDATE removed_comments SET written_at = written_at - $1";
    execute(pool, records, by).await;
}

/// Sets when the **Comment** numbered `number` was last edited to `at`, as no use case edits one
/// yet.
pub async fn comment_edited_at(pool: &PgPool, number: i64, at: OffsetDateTime) {
    let edited = sqlx::query("UPDATE comments SET edited_at = $2 WHERE number = $1")
        .bind(number)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(edited.rows_affected(), 1, "no Comment {number}");
}

/// Sets when the **Comment** numbered `number` was removed, as its record says, to `at`.
pub async fn comment_record_removed_at(pool: &PgPool, number: i64, at: OffsetDateTime) {
    let moved = sqlx::query("UPDATE removed_comments SET removed_at = $2 WHERE number = $1")
        .bind(number)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(moved.rows_affected(), 1, "no record of a Comment {number}");
}

// Hidden and Removed Posts.

/// Sets when `post`, which must be **Hidden**, was hidden to `at`.
pub async fn hidden_at(pool: &PgPool, post: PostNumber, at: OffsetDateTime) {
    let table = table_of(post.kind);
    let sql =
        format!("UPDATE {table} SET hidden_at = $2 WHERE number = $1 AND hidden_at IS NOT NULL");
    let moved = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(post.number)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(moved.rows_affected(), 1, "{post:?} is not Hidden");
}

/// Lets `by` pass for every record a **Removed** **Post** left, by moving when the Post was
/// posted and removed.
pub async fn let_records_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE removed_posts SET posted_at = posted_at - $1, removed_at = removed_at - $1",
        by,
    )
    .await;
}

/// Dates the record of the **Removed** **Post** numbered `number`, of either kind, as posted
/// `ago` before now.
pub async fn date_record_of(pool: &PgPool, number: i64, ago: Duration) {
    sqlx::query("UPDATE removed_posts SET posted_at = now() - $2 WHERE number = $1")
        .bind(number)
        .bind(ago)
        .execute(pool)
        .await
        .unwrap();
}

/// Sets when the **Post** of `kind` (`problem` or `solution`) numbered `number` was removed, as
/// its record says, to `at`.
pub async fn record_removed_at(pool: &PgPool, kind: &str, number: i64, at: OffsetDateTime) {
    sqlx::query("UPDATE removed_posts SET removed_at = $3 WHERE kind = $1 AND number = $2")
        .bind(kind)
        .bind(number)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
}

// Reports.

/// Lets `by` pass for every **Report**, as if each had been received that much earlier.
pub async fn let_reports_age(pool: &PgPool, by: Duration) {
    execute(
        pool,
        "UPDATE reports SET received_at = received_at - $1",
        by,
    )
    .await;
}

/// Sets when every **Report** given for `reason` was received to `at`.
pub async fn reports_for_reason_received_at(pool: &PgPool, reason: &str, at: OffsetDateTime) {
    sqlx::query("UPDATE reports SET received_at = $2 WHERE reason = $1")
        .bind(reason)
        .bind(at)
        .execute(pool)
        .await
        .unwrap();
}

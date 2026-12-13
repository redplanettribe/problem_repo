//! The **Operator's** two commands around the restore of a database backup, so that it brings
//! no erased **Problem** back (spec #249, ADR 0017): `backend problem removals --since <date>`
//! lists the removals of the database about to be replaced, and
//! `backend problem reapply-removals` applies that list again to the restored one. Both are
//! called through the functions the `api` crate re-exports, on a freshly migrated Postgres per
//! test; the restore copies the rows of the tables a removal touches, and the number sequence,
//! as `leave.rs` restores the tables a leave touches.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ProblemToHide, ProblemToRemove, ReapplyRemovalsError, RemovalsReapplied,
    hide_problem_by_number, list_removals, problem_removals_since, reapply_removals,
    remove_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::Value;
use sqlx::PgPool;

use common::{LoggedIn, NODE_PEER, Site, from_the_site, logged_in_member};

/// Stores the next **Problem**, posted by `poster`, and answers its number.
async fn problem_posted_by(pool: &PgPool, poster: &LoggedIn) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO problems (title, description, posted_by, created_at, updated_at)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $1, now(), now())
         RETURNING number",
    )
    .bind(poster.member.id().as_uuid())
    .fetch_one(pool)
    .await
    .unwrap()
}

/// A **Vote** by `voter` and a **Report** on the **Problem** numbered `number`.
async fn vote_and_report(pool: &PgPool, voter: &LoggedIn, number: i64) {
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at)
         SELECT id, $2, now() FROM problems WHERE number = $1",
    )
    .bind(number)
    .bind(voter.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, received_at)
         SELECT id, 'personal-data', 'Da mi nombre', now() FROM problems WHERE number = $1",
    )
    .bind(number)
    .execute(pool)
    .await
    .unwrap();
}

/// `poster` presses "Sí, eliminar" on the **Problem** numbered `number`.
async fn poster_removes(pool: &PgPool, poster: &LoggedIn, number: i64) {
    let request = from_the_site(Method::POST, &format!("/api/v1/problems/{number}/remove"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &poster.cookie)
        .body(Body::empty())
        .unwrap();
    let response = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response.header(header::LOCATION),
        "/?aviso=problema-eliminado"
    );
}

/// What `backend problem remove --number <number> --reason <reason>` runs.
async fn maintainer_removes(pool: &PgPool, number: i64, reason: &str) {
    let problem = ProblemToRemove::read(&number.to_string(), reason).unwrap();
    remove_problem_by_number(pool, &problem).await.unwrap();
}

/// What `backend problem hide --number <number> --reason spam --note <a note>` runs.
async fn hide(pool: &PgPool, number: i64) {
    let problem = ProblemToHide::read(&number.to_string(), "spam", Some("Vende algo")).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

/// Moves when the **Problem** numbered `number` was removed to `removed_at`.
async fn removed_at(pool: &PgPool, number: i64, removed_at: &str) {
    sqlx::query("UPDATE removed_posts SET removed_at = $2::timestamptz WHERE number = $1")
        .bind(number)
        .bind(removed_at)
        .execute(pool)
        .await
        .unwrap();
}

/// What `backend problem removals --since <since>` prints.
async fn removals(pool: &PgPool, since: &str) -> String {
    list_removals(pool, problem_removals_since(since).unwrap())
        .await
        .unwrap()
}

/// What `backend problem reapply-removals` does with `list` on its standard input.
async fn reapply(pool: &PgPool, list: &str) -> RemovalsReapplied {
    reapply_removals(pool, list).await.unwrap()
}

/// The tables a removal touches, in an order in which a restore can fill them.
const TABLES: [&str; 4] = ["problems", "votes", "reports", "removed_posts"];

/// A backup of the database: every row of each of [`TABLES`], and where the number sequence
/// stood.
struct Backup {
    rows: Vec<String>,
    sequence: (i64, bool),
}

/// Every row of `table` as one JSON array in a fixed order.
async fn rows_of(pool: &PgPool, table: &str) -> String {
    let sql = format!(
        "SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)), '[]')::text FROM {table} t"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn back_up(pool: &PgPool) -> Backup {
    let mut rows = Vec::new();
    for table in TABLES {
        rows.push(rows_of(pool, table).await);
    }
    let sequence = sqlx::query_as("SELECT last_value, is_called FROM problems_number_seq")
        .fetch_one(pool)
        .await
        .unwrap();
    Backup { rows, sequence }
}

/// Restores `backup`: what [`TABLES`] hold and the number sequence are replaced by what they
/// held then.
async fn restore(pool: &PgPool, backup: &Backup) {
    for table in TABLES.iter().rev() {
        let sql = format!("DELETE FROM {table}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(pool)
            .await
            .unwrap();
    }
    for (table, rows) in TABLES.iter().zip(&backup.rows) {
        let sql = format!(
            "INSERT INTO {table} SELECT * FROM jsonb_populate_recordset(null::{table}, $1::jsonb)"
        );
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(rows)
            .execute(pool)
            .await
            .unwrap();
    }
    let (last_value, is_called) = backup.sequence;
    sqlx::query("SELECT setval('problems_number_seq', $1, $2)")
        .bind(last_value)
        .bind(is_called)
        .execute(pool)
        .await
        .unwrap();
}

/// What the database holds: every row of each of [`TABLES`].
async fn state(pool: &PgPool) -> Vec<String> {
    back_up(pool).await.rows
}

/// Every record of a removal, each as one JSON object of its columns, in order of number.
async fn records(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT to_jsonb(removed_posts) FROM removed_posts ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// How many **Problems**, **Votes**, **Reports** and records of removals are stored.
async fn stored(pool: &PgPool) -> [i64; 4] {
    let count = |table: &str| format!("SELECT count(*) FROM {table}");
    let mut stored = [0; 4];
    for (stored, table) in stored.iter_mut().zip(TABLES) {
        *stored = sqlx::query_scalar(sqlx::AssertSqlSafe(count(table)))
            .fetch_one(pool)
            .await
            .unwrap();
    }
    stored
}

/// The day the list is asked from in the tests that apply it again: before any removal.
const LONG_AGO: &str = "2000-01-01";

// The list of removals.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_holds_each_removal_since_the_date_with_a_maintainers_reason_and_none_before(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    for _ in 0..3 {
        problem_posted_by(&pool, &ana).await;
    }
    poster_removes(&pool, &ana, 1).await;
    maintainer_removes(&pool, 2, "spam").await;
    maintainer_removes(&pool, 3, "other").await;
    removed_at(&pool, 1, "2026-12-01 10:00:00Z").await;
    removed_at(&pool, 2, "2026-12-02 11:30:00.25Z").await;
    removed_at(&pool, 3, "2026-11-30 23:59:59Z").await;

    let list = removals(&pool, "2026-12-01").await;

    assert_eq!(
        list,
        "1 2026-12-01T10:00:00Z\n2 2026-12-02T11:30:00.25Z spam\n"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_reaches_as_far_back_as_the_date_asks(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    maintainer_removes(&pool, 1, "personal-data").await;
    removed_at(&pool, 1, "2019-05-04 08:00:00Z").await;

    assert_eq!(
        removals(&pool, "2019-05-04").await,
        "1 2019-05-04T08:00:00Z personal-data\n"
    );
    assert_eq!(removals(&pool, "2019-05-05").await, "");
}

#[test]
fn the_list_refuses_a_date_it_cannot_read() {
    assert!(problem_removals_since("01/12/2026").is_err());
}

// Applying the list again to a restored backup.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_saved_list_to_a_restored_backup_leaves_the_database_as_the_removals_did(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let bea = logged_in_member(&pool, "Bea").await;
    let anas = problem_posted_by(&pool, &ana).await;
    let beas = problem_posted_by(&pool, &bea).await;
    problem_posted_by(&pool, &bea).await;
    vote_and_report(&pool, &bea, anas).await;
    vote_and_report(&pool, &ana, beas).await;
    hide(&pool, beas).await;
    let backup = back_up(&pool).await;
    poster_removes(&pool, &ana, anas).await;
    maintainer_removes(&pool, beas, "personal-data").await;
    let after_the_removals = state(&pool).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;
    assert_eq!(stored(&pool).await, [3, 2, 2, 0]);

    let reapplied = reapply(&pool, &saved).await;

    assert_eq!(
        reapplied,
        RemovalsReapplied {
            listed: 2,
            removed_again: 2,
        }
    );
    assert_eq!(stored(&pool).await, [1, 0, 0, 2]);
    assert_eq!(state(&pool).await, after_the_removals);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_record_written_again_holds_the_listed_date_and_reason(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let backup = back_up(&pool).await;
    maintainer_removes(&pool, 1, "offensive-or-illegal").await;
    removed_at(&pool, 1, "2026-12-02 11:30:00Z").await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    reapply(&pool, &saved).await;

    let record = &records(&pool).await[0];
    assert_eq!(record["removed_at"], "2026-12-02T11:30:00+00:00");
    assert_eq!(record["removed_reason"], "offensive-or-illegal");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_posters_removal_written_again_holds_the_listed_date_no_reason_and_the_poster(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let backup = back_up(&pool).await;
    poster_removes(&pool, &ana, 1).await;
    removed_at(&pool, 1, "2026-12-02 11:30:00Z").await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    reapply(&pool, &saved).await;

    let record = &records(&pool).await[0];
    assert_eq!(record["removed_at"], "2026-12-02T11:30:00+00:00");
    assert_eq!(record["removed_reason"], Value::Null);
    assert_eq!(
        record["posted_by"],
        ana.member.id().as_uuid().to_string().as_str()
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_listed_number_the_backup_already_records_is_skipped(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    problem_posted_by(&pool, &ana).await;
    poster_removes(&pool, &ana, 1).await;
    let backup = back_up(&pool).await;
    maintainer_removes(&pool, 2, "spam").await;
    let after_the_removals = state(&pool).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    let reapplied = reapply(&pool, &saved).await;

    assert_eq!(
        reapplied,
        RemovalsReapplied {
            listed: 2,
            removed_again: 1,
        }
    );
    assert_eq!(state(&pool).await, after_the_removals);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_list_twice_changes_nothing_the_second_time(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let backup = back_up(&pool).await;
    poster_removes(&pool, &ana, 1).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;
    reapply(&pool, &saved).await;
    let after_the_first = back_up(&pool).await;

    let again = reapply(&pool, &saved).await;

    assert_eq!(
        again,
        RemovalsReapplied {
            listed: 1,
            removed_again: 0,
        }
    );
    assert_eq!(state(&pool).await, after_the_first.rows);
    assert_eq!(back_up(&pool).await.sequence, after_the_first.sequence);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_next_problem_posted_takes_a_number_past_the_highest_listed_one(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let backup = back_up(&pool).await;
    problem_posted_by(&pool, &ana).await;
    let third = problem_posted_by(&pool, &ana).await;
    poster_removes(&pool, &ana, third).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    let reapplied = reapply(&pool, &saved).await;

    // The backup never held the third, so nothing is removed again and no record can be
    // written: the list does not say when it was posted. Its number stays taken.
    assert_eq!(reapplied.removed_again, 0);
    assert_eq!(problem_posted_by(&pool, &ana).await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn numbers_handed_out_past_the_listed_ones_stay_as_they_are(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    for _ in 0..3 {
        problem_posted_by(&pool, &ana).await;
    }
    poster_removes(&pool, &ana, 1).await;
    let saved = removals(&pool, LONG_AGO).await;

    reapply(&pool, &saved).await;

    assert_eq!(problem_posted_by(&pool, &ana).await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_list_with_a_line_that_cannot_be_read_changes_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let backup = back_up(&pool).await;
    poster_removes(&pool, &ana, 1).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    for unreadable in [
        "1 yesterday",
        "1",
        "01 2026-12-02T11:30:00Z",
        "1 2026-12-02T11:30:00Z spamming",
        "1 2026-12-02T11:30:00Z spam again",
    ] {
        let list = format!("{saved}\n{unreadable}\n");
        let refused = reapply_removals(&pool, &list).await;

        assert!(
            matches!(refused, Err(ReapplyRemovalsError::UnreadableLine(3))),
            "{unreadable:?}: {refused:?}"
        );
    }
    assert_eq!(state(&pool).await, backup.rows);
    assert_eq!(problem_posted_by(&pool, &ana).await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_empty_list_changes_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let before = back_up(&pool).await;

    let reapplied = reapply(&pool, "\n").await;

    assert_eq!(
        reapplied,
        RemovalsReapplied {
            listed: 0,
            removed_again: 0,
        }
    );
    assert_eq!(state(&pool).await, before.rows);
    assert_eq!(back_up(&pool).await.sequence, before.sequence);
}

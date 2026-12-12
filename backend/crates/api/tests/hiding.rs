//! Hiding a **Problem** and showing it again, on a freshly migrated Postgres per test: the
//! Operator's commands, called as the `backend` binary calls them, what the reads then show,
//! and what the schema holds of a hide.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ProblemCommandError, ProblemToHide, UnreadableProblemCommand, hide_problem_by_number,
    problem_number_given, unhide_problem_by_number,
};
use axum::http::{Method, StatusCode, header};
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;
use time::OffsetDateTime;

use common::send;

/// Stores three **Problems**, numbered 1 to 3, the newest last.
async fn three_problems(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO problems (title, description, created_at)
         SELECT 'Problema ' || n, '', now() - (4 - n) * interval '1 day'
         FROM generate_series(1, 3) AS n",
    )
    .execute(pool)
    .await
    .unwrap();
}

/// What `backend problem hide --number <number> --reason <reason> [--note <note>]` runs.
async fn hide(
    pool: &PgPool,
    number: &str,
    reason: &str,
    note: Option<&str>,
) -> Result<(), ProblemCommandError> {
    let problem = ProblemToHide::read(number, reason, note).unwrap();
    hide_problem_by_number(pool, &problem).await.map(|_| ())
}

/// What `backend problem unhide --number <number>` runs.
async fn unhide(pool: &PgPool, number: &str) -> Result<&'static str, ProblemCommandError> {
    unhide_problem_by_number(pool, problem_number_given(number).unwrap()).await
}

/// What the Problem numbered `number` records of a hide: when, why and the note.
async fn recorded(
    pool: &PgPool,
    number: i64,
) -> (Option<OffsetDateTime>, Option<String>, Option<String>) {
    sqlx::query_as("SELECT hidden_at, hidden_reason, hidden_note FROM problems WHERE number = $1")
        .bind(number)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The numbers the list shows, newest first, and the total it gives.
async fn listed(pool: &PgPool) -> (Vec<i64>, i64) {
    let response = send(pool, Method::GET, "/api/v1/problems", None).await;
    assert_eq!(response.status, StatusCode::OK);
    let numbers = numbers(&response.body["items"]);
    (numbers, response.body["total"].as_i64().unwrap())
}

/// The numbers the sitemap's source gives.
async fn in_the_sitemap(pool: &PgPool) -> Vec<i64> {
    let response = send(pool, Method::GET, "/api/v1/problems/sitemap", None).await;
    assert_eq!(response.status, StatusCode::OK);
    numbers(&response.body)
}

fn numbers(entries: &Value) -> Vec<i64> {
    entries
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["number"].as_i64().unwrap())
        .collect()
}

/// What the read of the Problem numbered `number` answers.
async fn read_status(pool: &PgPool, number: i64) -> StatusCode {
    send(
        pool,
        Method::GET,
        &format!("/api/v1/problems/{number}"),
        None,
    )
    .await
    .status
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_records_when_why_and_the_note_on_that_problem_alone(pool: PgPool) {
    three_problems(&pool).await;
    let before = OffsetDateTime::now_utc();

    hide(&pool, "2", "personal-data", Some("Names a neighbour"))
        .await
        .unwrap();

    let (hidden_at, reason, note) = recorded(&pool, 2).await;
    let hidden_at = hidden_at.unwrap();
    assert!(hidden_at >= before && hidden_at <= OffsetDateTime::now_utc());
    assert_eq!(reason.as_deref(), Some("personal-data"));
    assert_eq!(note.as_deref(), Some("Names a neighbour"));
    assert_eq!(recorded(&pool, 1).await, (None, None, None));
    assert_eq!(recorded(&pool, 3).await, (None, None, None));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_without_a_note_records_none(pool: PgPool) {
    three_problems(&pool).await;

    hide(&pool, "1", "spam", None).await.unwrap();
    hide(&pool, "2", "other", Some("  ")).await.unwrap();

    let (_, reason, note) = recorded(&pool, 1).await;
    assert_eq!((reason.as_deref(), note), (Some("spam"), None));
    assert_eq!(recorded(&pool, 2).await.2, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_takes_each_of_the_four_reasons(pool: PgPool) {
    three_problems(&pool).await;
    for (number, reason) in [
        ("1", "personal-data"),
        ("2", "spam"),
        ("3", "offensive-or-illegal"),
    ] {
        hide(&pool, number, reason, None).await.unwrap();
    }
    unhide(&pool, "1").await.unwrap();

    hide(&pool, "1", "other", None).await.unwrap();

    let reasons: Vec<String> =
        sqlx::query_scalar("SELECT hidden_reason FROM problems ORDER BY number")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(reasons, ["other", "spam", "offensive-or-illegal"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unhiding_clears_when_why_and_the_note_and_says_what_it_had_been_hidden_for(pool: PgPool) {
    three_problems(&pool).await;
    hide(&pool, "2", "offensive-or-illegal", Some("Insults"))
        .await
        .unwrap();

    let shown = unhide(&pool, "2").await;

    assert_eq!(shown, Ok("offensive-or-illegal"));
    assert_eq!(recorded(&pool, 2).await, (None, None, None));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_a_number_no_problem_has_says_so_and_changes_nothing(pool: PgPool) {
    three_problems(&pool).await;

    let hidden = hide(&pool, "7", "spam", None).await;

    assert_eq!(hidden, Err(ProblemCommandError::NoProblem(7)));
    assert_eq!(
        hidden.unwrap_err().to_string(),
        "no Problem has the number 7; nothing changed"
    );
    assert_eq!(listed(&pool).await.1, 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_a_hidden_problem_says_so_and_keeps_what_was_recorded_first(pool: PgPool) {
    three_problems(&pool).await;
    hide(&pool, "2", "spam", Some("An ad")).await.unwrap();
    let first = recorded(&pool, 2).await;

    let again = hide(&pool, "2", "other", Some("Something else")).await;

    assert_eq!(again, Err(ProblemCommandError::AlreadyHidden(2)));
    assert_eq!(
        again.unwrap_err().to_string(),
        "Problem 2 is already Hidden; nothing changed"
    );
    assert_eq!(recorded(&pool, 2).await, first);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unhiding_a_number_no_problem_has_says_so(pool: PgPool) {
    three_problems(&pool).await;

    let shown = unhide(&pool, "7").await;

    assert_eq!(shown, Err(ProblemCommandError::NoProblem(7)));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unhiding_a_problem_that_is_not_hidden_says_so(pool: PgPool) {
    three_problems(&pool).await;

    let shown = unhide(&pool, "2").await;

    assert_eq!(shown, Err(ProblemCommandError::NotHidden(2)));
    assert_eq!(
        shown.unwrap_err().to_string(),
        "Problem 2 is not Hidden; nothing changed"
    );
}

#[test]
fn hiding_for_a_reason_that_is_not_one_of_the_four_is_refused() {
    for reason in ["", "abuse", "Spam", "personal_data", " spam"] {
        let read = ProblemToHide::read("1", reason, None);

        assert_eq!(
            read,
            Err(UnreadableProblemCommand::UnknownReason(reason.to_owned())),
            "{reason:?}"
        );
    }
    assert_eq!(
        UnreadableProblemCommand::UnknownReason("abuse".to_owned()).to_string(),
        "`abuse` is not a reason to hide a Problem; give one of personal-data, spam, \
         offensive-or-illegal or other"
    );
}

#[test]
fn a_number_not_written_as_an_address_writes_it_is_refused() {
    for number in [
        "",
        "0",
        "01",
        "-1",
        "+1",
        "1.5",
        "abc",
        "99999999999999999999",
    ] {
        assert_eq!(
            problem_number_given(number),
            Err(UnreadableProblemCommand::NotANumber(number.to_owned())),
            "{number:?}"
        );
        assert_eq!(
            ProblemToHide::read(number, "spam", None),
            Err(UnreadableProblemCommand::NotANumber(number.to_owned())),
            "{number:?}"
        );
    }
    assert_eq!(
        UnreadableProblemCommand::NotANumber("01".to_owned()).to_string(),
        "`01` is not a Problem's number; write it as its address does, such as 12"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_absent_from_the_list_its_count_and_the_sitemap_and_is_not_found(
    pool: PgPool,
) {
    three_problems(&pool).await;

    hide(&pool, "2", "personal-data", None).await.unwrap();

    assert_eq!(listed(&pool).await, (vec![3, 1], 2));
    assert_eq!(in_the_sitemap(&pool).await, [1, 3]);
    assert_eq!(read_status(&pool, 2).await, StatusCode::NOT_FOUND);
    assert_eq!(read_status(&pool, 1).await, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_answers_the_same_not_found_as_a_number_never_given(pool: PgPool) {
    three_problems(&pool).await;
    hide(&pool, "2", "spam", None).await.unwrap();

    let hidden = send(&pool, Method::GET, "/api/v1/problems/2", None).await;
    let never_given = send(&pool, Method::GET, "/api/v1/problems/9", None).await;

    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
    assert_eq!(
        hidden.header(header::CONTENT_TYPE),
        never_given.header(header::CONTENT_TYPE)
    );
    assert_eq!(hidden.body, never_given.body);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unhiding_brings_the_problem_back_everywhere(pool: PgPool) {
    three_problems(&pool).await;
    hide(&pool, "2", "personal-data", None).await.unwrap();

    unhide(&pool, "2").await.unwrap();

    assert_eq!(listed(&pool).await, (vec![3, 2, 1], 3));
    assert_eq!(in_the_sitemap(&pool).await, [1, 2, 3]);
    assert_eq!(read_status(&pool, 2).await, StatusCode::OK);
}

/// The constraint the database named when it refused `result`'s statement.
fn constraint_broken(result: Result<PgQueryResult, sqlx::Error>) -> Option<String> {
    let error = result.unwrap_err();
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .map(str::to_owned)
}

/// The constraint the database named when it refused `statement`.
async fn refused_by(pool: &PgPool, statement: &'static str) -> Option<String> {
    constraint_broken(sqlx::query(statement).execute(pool).await)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hides_reason_cannot_take_another_value(pool: PgPool) {
    three_problems(&pool).await;

    for reason in ["abuse", "Spam", ""] {
        let updated = sqlx::query(
            "UPDATE problems SET hidden_at = now(), hidden_reason = $1 WHERE number = 1",
        )
        .bind(reason)
        .execute(&pool)
        .await;

        assert_eq!(
            constraint_broken(updated).as_deref(),
            Some("problems_hidden_reason_is_known"),
            "{reason:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_is_hidden_with_a_reason_and_noted_only_when_hidden(pool: PgPool) {
    three_problems(&pool).await;

    for statement in [
        "UPDATE problems SET hidden_at = now() WHERE number = 1",
        "UPDATE problems SET hidden_reason = 'spam' WHERE number = 1",
    ] {
        assert_eq!(
            refused_by(&pool, statement).await.as_deref(),
            Some("problems_hidden_with_a_reason"),
            "{statement}"
        );
    }
    assert_eq!(
        refused_by(
            &pool,
            "UPDATE problems SET hidden_note = 'A note' WHERE number = 1"
        )
        .await
        .as_deref(),
        Some("problems_hidden_note_only_when_hidden")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_says_whether_a_note_was_recorded_for_the_log(pool: PgPool) {
    three_problems(&pool).await;
    let noted = |number, note| ProblemToHide::read(number, "spam", note).unwrap();

    let blank = hide_problem_by_number(&pool, &noted("1", Some("  "))).await;
    let written = hide_problem_by_number(&pool, &noted("2", Some("An ad"))).await;
    let none = hide_problem_by_number(&pool, &noted("3", None)).await;

    assert_eq!((blank, written, none), (Ok(false), Ok(true), Ok(false)));
}

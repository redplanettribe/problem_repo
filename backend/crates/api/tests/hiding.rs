//! Hiding a **Problem** and showing it again, on a freshly migrated Postgres per test: the
//! Operator's commands, called as the `backend` binary calls them, what the reads then show,
//! to its poster and to everyone else, and what the schema holds of a hide.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ProblemCommandError, ProblemToHide, UnreadableProblemCommand, hide_problem_by_number,
    problem_number_given, unhide_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;
use time::OffsetDateTime;

use common::{LoggedIn, NODE_PEER, Site, from_the_site, logged_in_member, post_problem_as, send};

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
    numbers(&response.body["problems"])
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

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_keeps_its_tags_and_carries_them_again_once_unhidden(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    post_problem_as(
        &pool,
        &ana,
        "title=Sin+luz&description=Nada.&category=seguridad&tags=Chillogallo",
    )
    .await;

    hide(&pool, "1", "personal-data", None).await.unwrap();
    let tag_rows: i64 = sqlx::query_scalar("SELECT count(*) FROM tags")
        .fetch_one(&pool)
        .await
        .unwrap();
    unhide(&pool, "1").await.unwrap();

    assert_eq!(tag_rows, 1);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(read.body["tags"], serde_json::json!(["chillogallo"]));
    assert_eq!(read.body["categories"][0]["slug"], "seguridad");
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

/// Stores the **Problem** numbered 1, **posted by** `poster`, and hides it for personal data
/// with a note.
async fn a_hidden_problem_posted_by(pool: &PgPool, poster: &LoggedIn) {
    sqlx::query(
        "INSERT INTO problems (title, description, place, posted_by)
         VALUES ('Sin agua en el barrio', 'Desde el lunes.', 'Quito', $1)",
    )
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
    hide(pool, "1", "personal-data", Some("Names a neighbour"))
        .await
        .unwrap();
}

/// What the read of the Problem numbered 1 answers to the browser whose cookies are `cookie`.
async fn read_as(pool: &PgPool, cookie: Option<&str>) -> common::TestResponse {
    send(pool, Method::GET, "/api/v1/problems/1", cookie).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_poster_reads_a_hidden_problem_marked_hidden(pool: PgPool) {
    let poster = logged_in_member(&pool, "vecina").await;
    a_hidden_problem_posted_by(&pool, &poster).await;

    let response = read_as(&pool, Some(&poster.cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["number"], 1);
    assert_eq!(response.body["title"], "Sin agua en el barrio");
    assert_eq!(response.body["postedBy"]["username"], "vecina");
    assert_eq!(response.body["hidden"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_read_without_its_reason_or_its_note(pool: PgPool) {
    let poster = logged_in_member(&pool, "vecina").await;
    a_hidden_problem_posted_by(&pool, &poster).await;

    let response = read_as(&pool, Some(&poster.cookie)).await;

    let mut fields: Vec<&str> = response
        .body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "categories",
            "createdAt",
            "description",
            "editedAt",
            "excerpt",
            "hidden",
            "id",
            "imageAdding",
            "images",
            "number",
            "place",
            "postedBy",
            "postedByMe",
            "slug",
            "solutionCount",
            "tags",
            "title",
            "updatedAt",
            "votedByMe",
            "votes",
        ]
    );
    let body = response.body.to_string();
    assert!(!body.contains("personal-data"), "{body}");
    assert!(!body.contains("Names a neighbour"), "{body}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_and_a_logged_out_person_get_the_plain_not_found(pool: PgPool) {
    let poster = logged_in_member(&pool, "vecina").await;
    let neighbour = logged_in_member(&pool, "vecino").await;
    a_hidden_problem_posted_by(&pool, &poster).await;
    let never_given = send(&pool, Method::GET, "/api/v1/problems/9", None).await;

    for cookie in [Some(neighbour.cookie.as_str()), None] {
        let response = read_as(&pool, cookie).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{cookie:?}");
        assert_eq!(response.body, never_given.body, "{cookie:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_visible_problem_is_read_as_not_hidden_by_anyone(pool: PgPool) {
    let poster = logged_in_member(&pool, "vecina").await;
    let neighbour = logged_in_member(&pool, "vecino").await;
    a_hidden_problem_posted_by(&pool, &poster).await;
    unhide(&pool, "1").await.unwrap();

    for cookie in [Some(poster.cookie.as_str()), Some(&neighbour.cookie), None] {
        let response = read_as(&pool, cookie).await;

        assert_eq!(response.status, StatusCode::OK, "{cookie:?}");
        assert_eq!(response.body["hidden"], false, "{cookie:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_stays_out_of_the_list_its_count_and_the_sitemap_for_its_poster_too(
    pool: PgPool,
) {
    let poster = logged_in_member(&pool, "vecina").await;
    a_hidden_problem_posted_by(&pool, &poster).await;
    let cookie = Some(poster.cookie.as_str());

    let list = send(&pool, Method::GET, "/api/v1/problems", cookie).await;
    let sitemap = send(&pool, Method::GET, "/api/v1/problems/sitemap", cookie).await;

    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body["items"], serde_json::json!([]));
    assert_eq!(list.body["total"], 0);
    assert_eq!(sitemap.status, StatusCode::OK);
    assert_eq!(sitemap.body["problems"], serde_json::json!([]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_posters_report_of_a_hidden_problem_is_answered_with_its_address_and_stores_nothing(
    pool: PgPool,
) {
    let poster = logged_in_member(&pool, "vecina").await;
    a_hidden_problem_posted_by(&pool, &poster).await;
    let site = Site::new(&pool);
    let request = from_the_site(Method::POST, "/api/v1/problems/1/reports")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("cf-connecting-ip", "203.0.113.7")
        .header(header::COOKIE, &poster.cookie)
        .body(Body::from("reason=spam"))
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/problemas/1");
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM reports")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(reports, 0);
    assert!(site.emails.sent_to_operator().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn once_its_poster_leaves_the_site_a_hidden_problem_stays_hidden_and_nobody_reads_it(
    pool: PgPool,
) {
    let poster = logged_in_member(&pool, "vecina").await;
    let neighbour = logged_in_member(&pool, "vecino").await;
    a_hidden_problem_posted_by(&pool, &poster).await;

    let left = send(
        &pool,
        Method::POST,
        "/api/v1/me/leave",
        Some(&poster.cookie),
    )
    .await;

    assert_eq!(left.status, StatusCode::SEE_OTHER);
    let (posted_by, hidden_at): (Option<uuid::Uuid>, Option<OffsetDateTime>) =
        sqlx::query_as("SELECT posted_by, hidden_at FROM problems WHERE number = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(posted_by, None);
    assert!(hidden_at.is_some());
    for cookie in [Some(poster.cookie.as_str()), Some(&neighbour.cookie), None] {
        assert_eq!(
            read_as(&pool, cookie).await.status,
            StatusCode::NOT_FOUND,
            "{cookie:?}"
        );
    }
}

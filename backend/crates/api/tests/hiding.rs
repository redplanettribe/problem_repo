//! What hiding a **Problem** and showing it again does to the site, on a freshly migrated Postgres
//! per test: what the reads then show, to its poster and to everyone else, its **Tags**, and what
//! the schema holds of a hide. The commands' rules, the same for both kinds, are in
//! `hiding_posts.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use common::{
    LoggedIn, NewProblem, Site, constraint_broken, hide_problem, leave_the_site_as,
    logged_in_member, numbers, post_problem_as, press_from, read, read_the_first,
    set_hide_note_without_a_hide, set_hide_reason, set_hide_reason_without_a_time,
    set_hide_time_without_a_reason, unhide_problem, with_problem, with_problem_by_nobody,
};

/// Stores three **Problems**, numbered 1 to 3, the newest last.
async fn three_problems(pool: &PgPool) {
    for n in 1..=3 {
        let problem =
            NewProblem::titled(&format!("Problema {n}")).posted_ago(Duration::days(4 - n));
        with_problem_by_nobody(pool, problem).await;
    }
}

/// The numbers the list shows, newest first, and the total it gives.
async fn listed(pool: &PgPool) -> (Vec<i64>, i64) {
    let response = read(pool, "/api/v1/problems", None).await;
    assert_eq!(response.status, StatusCode::OK);
    let numbers = numbers(&response.body["items"]);
    (numbers, response.body["total"].as_i64().unwrap())
}

/// The numbers the sitemap's source gives.
async fn in_the_sitemap(pool: &PgPool) -> Vec<i64> {
    let response = read(pool, "/api/v1/problems/sitemap", None).await;
    assert_eq!(response.status, StatusCode::OK);
    numbers(&response.body["problems"])
}

/// What the read of the Problem numbered `number` answers.
async fn read_status(pool: &PgPool, number: i64) -> StatusCode {
    read(pool, &format!("/api/v1/problems/{number}"), None)
        .await
        .status
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_absent_from_the_list_its_count_and_the_sitemap_and_is_not_found(
    pool: PgPool,
) {
    three_problems(&pool).await;

    hide_problem(&pool, 2, "personal-data", None).await;

    assert_eq!(listed(&pool).await, (vec![3, 1], 2));
    assert_eq!(in_the_sitemap(&pool).await, [1, 3]);
    assert_eq!(read_status(&pool, 2).await, StatusCode::NOT_FOUND);
    assert_eq!(read_status(&pool, 1).await, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_answers_the_same_not_found_as_a_number_never_given(pool: PgPool) {
    three_problems(&pool).await;
    hide_problem(&pool, 2, "spam", None).await;

    let hidden = read(&pool, "/api/v1/problems/2", None).await;
    let never_given = read(&pool, "/api/v1/problems/9", None).await;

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
    hide_problem(&pool, 2, "personal-data", None).await;

    unhide_problem(&pool, 2).await;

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

    hide_problem(&pool, 1, "personal-data", None).await;
    let tag_rows: i64 = sqlx::query_scalar("SELECT count(*) FROM tags")
        .fetch_one(&pool)
        .await
        .unwrap();
    unhide_problem(&pool, 1).await;

    assert_eq!(tag_rows, 1);
    let read = read(&pool, "/api/v1/problems/1", None).await;
    assert_eq!(read.body["tags"], serde_json::json!(["chillogallo"]));
    assert_eq!(read.body["categories"][0]["slug"], "seguridad");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hides_reason_cannot_take_another_value(pool: PgPool) {
    three_problems(&pool).await;

    for reason in ["abuse", "Spam", ""] {
        let updated = set_hide_reason(&pool, reason).await;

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

    for (statement, updated) in [
        (
            "a time without a reason",
            set_hide_time_without_a_reason(&pool).await,
        ),
        (
            "a reason without a time",
            set_hide_reason_without_a_time(&pool).await,
        ),
    ] {
        assert_eq!(
            constraint_broken(updated).as_deref(),
            Some("problems_hidden_with_a_reason"),
            "{statement}"
        );
    }
    assert_eq!(
        constraint_broken(set_hide_note_without_a_hide(&pool).await).as_deref(),
        Some("problems_hidden_note_only_when_hidden")
    );
}

/// Stores the **Problem** numbered 1, **posted by** `poster`, and hides it for personal data
/// with a note.
async fn a_hidden_problem_posted_by(pool: &PgPool, poster: &LoggedIn) {
    let problem = NewProblem::titled("Sin agua en el barrio")
        .described("Desde el lunes.")
        .at_place("Quito");
    with_problem(pool, poster, problem).await;
    hide_problem(pool, 1, "personal-data", Some("Names a neighbour")).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_poster_reads_a_hidden_problem_marked_hidden(pool: PgPool) {
    let poster = logged_in_member(&pool, "vecina").await;
    a_hidden_problem_posted_by(&pool, &poster).await;

    let response = read_the_first(&pool, Some(&poster.cookie)).await;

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

    let response = read_the_first(&pool, Some(&poster.cookie)).await;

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
    let never_given = read(&pool, "/api/v1/problems/9", None).await;

    for cookie in [Some(neighbour.cookie.as_str()), None] {
        let response = read_the_first(&pool, cookie).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{cookie:?}");
        assert_eq!(response.body, never_given.body, "{cookie:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_visible_problem_is_read_as_not_hidden_by_anyone(pool: PgPool) {
    let poster = logged_in_member(&pool, "vecina").await;
    let neighbour = logged_in_member(&pool, "vecino").await;
    a_hidden_problem_posted_by(&pool, &poster).await;
    unhide_problem(&pool, 1).await;

    for cookie in [Some(poster.cookie.as_str()), Some(&neighbour.cookie), None] {
        let response = read_the_first(&pool, cookie).await;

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

    let list = read(&pool, "/api/v1/problems", cookie).await;
    let sitemap = read(&pool, "/api/v1/problems/sitemap", cookie).await;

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

    let response = press_from(
        &site,
        "203.0.113.7",
        "/api/v1/problems/1/reports",
        "reason=spam",
        Some(&poster.cookie),
    )
    .await;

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

    let left = leave_the_site_as(&pool, &poster).await;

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
            read_the_first(&pool, cookie).await.status,
            StatusCode::NOT_FOUND,
            "{cookie:?}"
        );
    }
}

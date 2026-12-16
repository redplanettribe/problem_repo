//! Sending a **Report** about a **Solution**, on a freshly migrated Postgres per test: the form
//! route, logged in or not, where it sends the browser and the email to the **Operator**; what
//! **Reports** about the two kinds share, the caps, and what they do not, the repeat; what
//! `backend report list` prints of both, and what a removal of either kind takes from it.
//!
//! `reports.rs` holds what a **Report** is whatever it is about.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{SolutionToHide, hide_solution_by_number};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use sqlx::PgPool;

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member};

const FORM: &str = "application/x-www-form-urlencoded";

/// The visitor's address, as Cloudflare names it to Node, and somebody else's.
const VISITOR: &str = "203.0.113.7";
const ANOTHER: &str = "198.51.100.1";

/// The pages of the **Problem** and of the **Solution** numbered 1, which José posted.
const PROBLEM_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";
const SOLUTION_PAGE: &str = "/soluciones/1-mapa-de-la-basura";

/// A **Report** of spam with a text and a reply address, as a browser writes the form's body.
const SPAM: &str = "reason=spam&text=Es+publicidad+de+una+tienda.&reply_address=Ana%40Correo.com";

/// José, who posted three **Problems** and three **Solutions**, each kind numbered from 1.
async fn joses_posts(pool: &PgPool) -> LoggedIn {
    let jose = logged_in_member(pool, "José").await;
    for statement in [
        "INSERT INTO problems (title, description, posted_by)
         SELECT 'Falta alumbrado en el parque', '', $1 FROM generate_series(1, 3)",
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', i, 'minka-ec/mapa-' || i, 'Mapa de la basura', '', $1, now(), now()
         FROM generate_series(1, 3) AS i",
    ] {
        sqlx::query(statement)
            .bind(jose.member.id().as_uuid())
            .execute(pool)
            .await
            .unwrap();
    }
    jose
}

/// A browser at `client`, logged in as `member` or not, posts the form `body` to `uri`.
async fn post(
    site: &Site,
    uri: &str,
    body: &str,
    client: &str,
    member: Option<&LoggedIn>,
) -> TestResponse {
    let mut request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, FORM)
        .header("cf-connecting-ip", client);
    if let Some(member) = member {
        request = request.header(header::COOKIE, &member.cookie);
    }
    let request = request.body(Body::from(body.to_owned())).unwrap();
    site.send_from(NODE_PEER, request).await
}

/// A logged-out [`VISITOR`] reports the **Solution** numbered `number` with the form `body`.
async fn report_solution(site: &Site, number: &str, body: &str) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/reports");
    post(site, &uri, body, VISITOR, None).await
}

/// A logged-out [`VISITOR`] reports the **Problem** numbered `number` with the form `body`.
async fn report_problem(site: &Site, number: &str, body: &str) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/reports");
    post(site, &uri, body, VISITOR, None).await
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

fn assert_received(response: &TestResponse) {
    assert_sent_to(response, &format!("{SOLUTION_PAGE}?aviso=reporte"));
}

/// What `backend report list` prints of every **Report** there is.
async fn report_list(pool: &PgPool) -> String {
    let since = api::report_list_since("2020-01-01").unwrap();
    api::list_reports(pool, since).await.unwrap()
}

/// Which post each **Report** of the list is about, as its first line says.
async fn listed(pool: &PgPool) -> Vec<String> {
    report_list(pool)
        .await
        .lines()
        .filter(|line| line.starts_with("Received "))
        .map(|line| line.split_once(" about ").unwrap().1.to_owned())
        .collect()
}

/// Moves every stored **Report** `interval` back in time, as if it had been received earlier.
async fn received_earlier(pool: &PgPool, interval: &str) {
    sqlx::query("UPDATE reports SET received_at = received_at - $1::interval")
        .bind(interval)
        .execute(pool)
        .await
        .unwrap();
}

// Sending one.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_logged_out_person_and_a_member_each_report_a_solution_and_are_thanked_on_its_page(
    pool: PgPool,
) {
    joses_posts(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    let site = Site::new(&pool);

    let nobodys = report_solution(&site, "1", SPAM).await;
    let uri = "/api/v1/solutions/1/reports";
    let anas = post(&site, uri, "reason=other", ANOTHER, Some(&ana)).await;

    assert_received(&nobodys);
    assert_received(&anas);
    assert_eq!(listed(&pool).await, ["Solution 1", "Solution 1"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_email_names_the_solution_and_its_address_and_is_answered_to_the_reporter(
    pool: PgPool,
) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);

    report_solution(&site, "1", SPAM).await;

    let sent = site.emails.sent_to_operator();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].subject, "Reporte de la Solución 1");
    assert_eq!(sent[0].reply_to.as_deref(), Some("ana@correo.com"));
    for line in [
        "Alguien reportó la Solución 1 de Problem Repository.\n".to_owned(),
        format!("Solución: http://localhost:3000{SOLUTION_PAGE}\n"),
    ] {
        assert!(sent[0].body.contains(&line), "{}", sent[0].body);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_rule_of_the_text_refuses_it_back_at_the_solutions_form_and_stores_nothing(
    pool: PgPool,
) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);
    let too_long = format!("reason=spam&text={}", "a".repeat(1_001));
    for (body, outcome) in [
        ("text=Es+spam.", "motivo"),
        (too_long.as_str(), "largo"),
        ("reason=spam&reply_address=ana%40correo", "correo"),
    ] {
        let response = report_solution(&site, "1", body).await;

        assert_sent_to(
            &response,
            &format!("{SOLUTION_PAGE}/reportar?error={outcome}"),
        );
    }
    assert!(listed(&pool).await.is_empty());
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_that_fills_the_honeypot_is_answered_as_received_and_discarded(pool: PgPool) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);

    let response = report_solution(&site, "1", &format!("{SPAM}&website=x")).await;

    assert_received(&response);
    assert!(listed(&pool).await.is_empty());
    assert_eq!(site.emails.sent_to_operator(), []);
}

// Which Solutions may be reported.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_or_unknown_solution_is_answered_with_its_numbers_address_even_to_its_poster(
    pool: PgPool,
) {
    let jose = joses_posts(&pool).await;
    let hide = SolutionToHide::read("1", "spam", None).unwrap();
    hide_solution_by_number(&pool, &hide).await.unwrap();
    let site = Site::new(&pool);

    for (number, reporter) in [("1", None), ("1", Some(&jose)), ("99", None)] {
        let uri = format!("/api/v1/solutions/{number}/reports");
        let response = post(&site, &uri, SPAM, VISITOR, reporter).await;

        assert_sent_to(&response, &format!("/soluciones/{number}"));
    }
    assert!(listed(&pool).await.is_empty());
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_cannot_be_a_number_is_not_found_and_what_is_no_form_or_another_sites_is_refused(
    pool: PgPool,
) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);
    let uri = "/api/v1/solutions/1/reports";
    let not_a_form = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let cross_site = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .body(Body::from(SPAM))
        .unwrap();

    for number in ["01", "uno", "-1"] {
        let response = report_solution(&site, number, SPAM).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
        assert_eq!(response.body["detail"], "no Solution has this number");
    }
    let not_a_form = site.send_from(NODE_PEER, not_a_form).await;
    let cross_site = site.send_from(NODE_PEER, cross_site).await;

    assert_eq!(not_a_form.status, StatusCode::BAD_REQUEST);
    assert_eq!(cross_site.status, StatusCode::FORBIDDEN);
    assert!(listed(&pool).await.is_empty());
}

// What the two kinds share, and what they do not.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_one_within_24_hours_is_not_stored_twice_and_the_same_numbers_problem_is_no_repeat(
    pool: PgPool,
) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);
    report_problem(&site, "1", SPAM).await;

    let first = report_solution(&site, "1", SPAM).await;
    let second = report_solution(&site, "1", "reason=other").await;

    assert_received(&first);
    assert_received(&second);
    assert_eq!(listed(&pool).await, ["Problem 1", "Solution 1"]);

    received_earlier(&pool, "24 hours").await;
    assert_received(&report_solution(&site, "1", SPAM).await);
    assert_eq!(listed(&pool).await.len(), 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_clients_reports_about_both_kinds_count_toward_one_cap(pool: PgPool) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);
    report_problem(&site, "1", SPAM).await;
    report_solution(&site, "1", SPAM).await;
    report_problem(&site, "2", SPAM).await;

    let solution = report_solution(&site, "2", SPAM).await;
    let problem = report_problem(&site, "3", SPAM).await;

    assert_sent_to(
        &solution,
        "/soluciones/2-mapa-de-la-basura/reportar?error=limite",
    );
    assert_sent_to(
        &problem,
        "/problemas/3-falta-alumbrado-en-el-parque/reportar?error=limite",
    );
    assert_eq!(listed(&pool).await.len(), 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reports_about_both_kinds_fill_the_sites_one_cap(pool: PgPool) {
    joses_posts(&pool).await;
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, client, received_at)
         SELECT (SELECT id FROM problems WHERE number = 1), 'spam', '', '192.0.2.' || i,
                now() - interval '1 minute'
         FROM generate_series(1, 29) AS i",
    )
    .execute(&pool)
    .await
    .unwrap();
    let site = Site::new(&pool);

    let thirtieth = report_solution(&site, "1", SPAM).await;
    let uri = "/api/v1/solutions/1/reports";
    let thirty_first = post(&site, uri, SPAM, ANOTHER, None).await;

    assert_received(&thirtieth);
    assert_received(&thirty_first);
    assert_eq!(listed(&pool).await.len(), 31);
    let sent = site.emails.sent_to_operator();
    assert_eq!(sent.len(), 1, "the thirty-first is not emailed");
    assert!(
        sent[0].body.starts_with("AVISO: con este reporte"),
        "{}",
        sent[0].body
    );
}

// The Operator's list, and what a removal takes from it.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn report_list_says_which_kind_each_is_about_and_its_address_a_hidden_solutions_too(
    pool: PgPool,
) {
    joses_posts(&pool).await;
    let site = Site::new(&pool);
    report_problem(&site, "1", "reason=other").await;
    report_solution(&site, "1", SPAM).await;
    let hide = SolutionToHide::read("1", "spam", None).unwrap();
    hide_solution_by_number(&pool, &hide).await.unwrap();
    for (reason, at) in [
        ("other", "2026-12-01T10:00:00Z"),
        ("spam", "2026-12-02T11:30:05Z"),
    ] {
        sqlx::query("UPDATE reports SET received_at = $1::timestamptz WHERE reason = $2")
            .bind(at)
            .bind(reason)
            .execute(&pool)
            .await
            .unwrap();
    }

    let list = report_list(&pool).await;

    assert_eq!(
        list,
        format!(
            "Received 2026-12-01 10:00:00 UTC about Problem 1\n\
             Address: {PROBLEM_PAGE}\n\
             Reason: other\n\
             Reply address: none\n\
             Text: none\n\
             \n\
             Received 2026-12-02 11:30:05 UTC about Solution 1\n\
             Address: {SOLUTION_PAGE}\n\
             Reason: spam\n\
             Reply address: ana@correo.com\n\
             Text:\n  Es publicidad de una tienda.\n"
        )
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_post_of_either_kind_takes_its_own_reports_off_the_list_alone(pool: PgPool) {
    let jose = joses_posts(&pool).await;
    let site = Site::new(&pool);
    report_problem(&site, "1", SPAM).await;
    report_solution(&site, "1", SPAM).await;
    report_solution(&site, "2", SPAM).await;

    post(
        &site,
        "/api/v1/solutions/1/remove",
        "",
        VISITOR,
        Some(&jose),
    )
    .await;
    assert_eq!(listed(&pool).await, ["Problem 1", "Solution 2"]);

    let uri = "/api/v1/problems/1/remove";
    post(&site, uri, "", VISITOR, Some(&jose)).await;
    assert_eq!(listed(&pool).await, ["Solution 2"]);
}

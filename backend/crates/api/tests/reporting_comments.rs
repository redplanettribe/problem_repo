//! Sending a **Report** about a **Comment** (spec #480, "Reports"; stories 34, 35 and 36), on a
//! freshly migrated Postgres per test: the form route, logged in or not, where it sends the browser
//! and the email to the **Operator**; the caps it shares with a **Report** about a **Post**, and the
//! repeat, which it does not; and what `backend report list` prints of one.
//!
//! `reports.rs` holds what a **Report** is whatever it is about.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::members::application::RepositoryError;
use sqlx::PgPool;
use time::Duration;
use time::macros::datetime;

use api::EmailToOperator;
use common::{
    LoggedIn, NODE_PEER, NewReport, PROBLEM, SOLUTION, Site, TestResponse, ana_and_two_posts,
    assert_sent_to, comment_id, count, from_the_site, hide_comment_by_command, hide_problem,
    hide_solution, let_reports_age, lock_comment, logged_in_member, press_from,
    press_from_another_site, remove_comment_by_command, reports_for_reason_received_at,
    store_comment_report, until_a_statement_waits, with_comment, with_comments_ago, with_reply,
    with_reports,
};

/// The visitor's address, as Cloudflare names it to Node, and somebody else's.
const VISITOR: &str = "203.0.113.7";
const ANOTHER: &str = "198.51.100.1";

/// The pages of the **Posts** of [`ana_and_two_posts`].
const PROBLEM_PAGE: &str = "/problemas/1-baches-en-la-avenida";
const SOLUTION_PAGE: &str = "/soluciones/1-mapita";

/// A **Report** of spam with a text and a reply address, as a browser writes the form's body.
const SPAM: &str = "reason=spam&text=Es+publicidad+de+una+tienda.&reply_address=Ana%40Correo.com";

fn route(number: impl std::fmt::Display) -> String {
    format!("/api/v1/comments/{number}/reports")
}

/// A logged-out [`VISITOR`] reports the **Comment** numbered `number` with the form `body`.
async fn report(site: &Site, number: i64, body: &str) -> TestResponse {
    press_from(site, VISITOR, &route(number), body, None).await
}

/// The browser is sent to the **Comment** numbered `number`, on the first page of the thread at
/// `post_page`, which thanks the person.
fn assert_received(response: &TestResponse, post_page: &str, number: i64) {
    assert_sent_to(
        response,
        &format!("{post_page}?aviso=reporte#comentario-{number}"),
    );
}

/// What `backend report list` prints of every **Report** there is.
async fn report_list(pool: &PgPool) -> String {
    let since = api::report_list_since("2020-01-01").unwrap();
    api::list_reports(pool, since).await.unwrap()
}

/// What each **Report** of the list is about, as its first line says.
async fn listed(pool: &PgPool) -> Vec<String> {
    report_list(pool)
        .await
        .lines()
        .filter(|line| line.starts_with("Received "))
        .map(|line| line.split_once(" about ").unwrap().1.to_owned())
        .collect()
}

// Sending one.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_and_a_member_each_report_a_comment_and_a_reply_under_both_kinds_of_post(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let site = Site::new(&pool);
    let mut expected = Vec::new();
    for (post, page) in [(PROBLEM, PROBLEM_PAGE), (SOLUTION, SOLUTION_PAGE)] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        for number in [comment, reply] {
            let nobodys = report(&site, number, SPAM).await;
            let uri = route(number);
            let betos = press_from(&site, ANOTHER, &uri, "reason=other", Some(&beto.cookie)).await;

            assert_received(&nobodys, page, number);
            assert_received(&betos, page, number);
            expected.extend([format!("Comment {number}"), format!("Comment {number}")]);
            // Out of the hourly window of each client's cap, still in the daily one.
            let_reports_age(&pool, Duration::hours(1)).await;
        }
    }
    assert_eq!(listed(&pool).await, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_email_says_where_the_comment_is_and_how_to_hide_it_and_never_what_it_says(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Llamen a Marco al 0991234567").await;
    let site = Site::new(&pool);

    report(
        &site,
        number,
        "reason=personal-data&text=Sale+mi+nombre.&reply_address=marco%40correo.com",
    )
    .await;

    let sent = site.emails.sent_to_operator();
    assert_eq!(sent.len(), 1);
    let received = sent[0]
        .body
        .lines()
        .find(|line| line.starts_with("Recibido: "))
        .unwrap();
    assert_eq!(
        sent[0],
        EmailToOperator {
            from: "avisos@login.example.test".to_owned(),
            to: "operador@example.test".to_owned(),
            subject: format!("[Datos personales] Reporte del comentario {number}"),
            body: format!(
                "Alguien reportó el comentario {number}, en el Problema 1, de Problem \
                 Repository.\n\
                 \n\
                 Motivo: Contiene datos personales míos o de otra persona\n\
                 {received}\n\
                 Comentario: http://localhost:3000{PROBLEM_PAGE}/comentarios/{number}\n\
                 Problema: http://localhost:3000{PROBLEM_PAGE}\n\
                 Correo de quien reporta: marco@correo.com. Si respondes a este correo, tu \
                 respuesta le llega a esa dirección.\n\
                 Para ocultarlo: `backend comment hide --number {number} --reason \
                 personal-data`\n\
                 \n\
                 Lo que escribió:\n\
                 Sale mi nombre.\n"
            ),
            reply_to: Some("marco@correo.com".to_owned()),
        }
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_thing_a_report_on_a_post_is_refused_for_sends_back_to_the_comments_form(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let site = Site::new(&pool);
    let too_long = format!("reason=spam&text={}", "a".repeat(1_001));
    let too_long_back = format!("largo&text={}&reason=spam", "a".repeat(1_001));
    for (post, page) in [(PROBLEM, PROBLEM_PAGE), (SOLUTION, SOLUTION_PAGE)] {
        let number = with_comment(&pool, &ana, post, "Uno").await;
        for (body, back) in [
            ("reason=abuse", "motivo&reason=abuse"),
            (too_long.as_str(), too_long_back.as_str()),
            (
                "reason=spam&reply_address=ana%40correo",
                "correo&reply_address=ana%40correo&reason=spam",
            ),
            ("", "motivo"),
        ] {
            let response = report(&site, number, body).await;

            assert_sent_to(
                &response,
                &format!("{page}/comentarios/{number}/reportar?error={back}"),
            );
        }
    }
    assert_eq!(count(&pool, "reports").await, 0);
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_was_typed_travels_back_to_the_form_whole_as_the_values_of_its_own_fields(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;

    let response = report(
        &Site::new(&pool),
        number,
        "text=Dice+mi+tel%C3%A9fono%26m%C3%A1s%0D%0A%23error%3Dlargo&reply_address=ana%40correo.com",
    )
    .await;

    assert_sent_to(
        &response,
        &format!(
            "{PROBLEM_PAGE}/comentarios/{number}/reportar?error=motivo\
             &text=Dice%20mi%20tel%C3%A9fono%26m%C3%A1s%0D%0A%23error%3Dlargo\
             &reply_address=ana%40correo.com"
        ),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_text_too_long_for_an_address_is_left_out_of_it_and_the_address_says_so(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let body = format!(
        "reason=spam&reply_address=ana%40correo.com&text={}",
        "a".repeat(30_000)
    );

    let response = report(&Site::new(&pool), number, &body).await;

    assert_sent_to(
        &response,
        &format!(
            "{PROBLEM_PAGE}/comentarios/{number}/reportar?error=largo\
             &reply_address=ana%40correo.com&reason=spam&incompleto=1"
        ),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_that_fills_the_honeypot_is_answered_as_received_and_discarded(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let site = Site::new(&pool);

    let response = report(&site, number, &format!("{SPAM}&website=x")).await;

    assert_received(&response, PROBLEM_PAGE, number);
    assert_eq!(count(&pool, "reports").await, 0);
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_way_back_is_the_page_that_holds_the_comment_for_who_reports_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let betos = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let numbers = with_comments_ago(&pool, &ana, PROBLEM, 20, Duration::ZERO).await;
    let last = numbers[19];
    let reply = with_reply(&pool, &ana, last, "Dos").await;
    // Out of the thread for everyone but Beto, so the last one is the 20th place for the others.
    hide_comment_by_command(&pool, betos).await.unwrap();
    let site = Site::new(&pool);

    let nobodys = report(&site, last, SPAM).await;
    let his = press_from(&site, ANOTHER, &route(reply), SPAM, Some(&beto.cookie)).await;

    assert_received(&nobodys, PROBLEM_PAGE, last);
    assert_sent_to(
        &his,
        &format!("{PROBLEM_PAGE}?pagina=2&aviso=reporte#comentario-{reply}"),
    );
}

// Which Comments may be reported.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_in_view_under_a_hidden_comment_is_reported(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;
    hide_comment_by_command(&pool, comment).await.unwrap();

    let response = report(&Site::new(&pool), reply, SPAM).await;

    assert_received(&response, PROBLEM_PAGE, reply);
    assert_eq!(listed(&pool).await, [format!("Comment {reply}")]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_nobody_may_see_is_answered_as_a_number_never_given_even_to_its_own_member(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    // Removed with a Reply, so its placeholder stands.
    let removed = with_comment(&pool, &beto, SOLUTION, "Dos").await;
    with_reply(&pool, &beto, removed, "Tres").await;
    remove_comment_by_command(&pool, removed).await.unwrap();
    let under_a_hidden_problem = with_comment(&pool, &beto, PROBLEM, "Cuatro").await;
    let under_a_hidden_solution = with_comment(&pool, &beto, SOLUTION, "Cinco").await;
    hide_problem(&pool, 1, "spam", None).await;
    hide_solution(&pool, 1, "spam", None).await;
    let site = Site::new(&pool);

    for number in [
        hidden,
        removed,
        under_a_hidden_problem,
        under_a_hidden_solution,
        999,
    ] {
        for reporter in [None, Some(&ana), Some(&beto)] {
            let cookie = reporter.map(|member: &LoggedIn| member.cookie.as_str());
            let response = press_from(&site, VISITOR, &route(number), SPAM, cookie).await;

            assert_sent_to(&response, &format!("/comentarios/{number}"));
        }
    }
    assert_eq!(count(&pool, "reports").await, 0);
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_cannot_be_a_number_is_not_found_and_what_is_no_form_or_another_sites_is_refused(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let site = Site::new(&pool);
    let not_a_form = from_the_site(Method::POST, &route(number))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();

    for number in ["01", "uno", "-1"] {
        let response = press_from(&site, VISITOR, &route(number), SPAM, None).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
        assert_eq!(response.body["detail"], "no Comment has this number");
    }
    let not_a_form = site.send_from(NODE_PEER, not_a_form).await;
    let cross_site = press_from_another_site(&site, &route(number), SPAM, None).await;

    assert_eq!(not_a_form.status, StatusCode::BAD_REQUEST);
    assert_eq!(cross_site.status, StatusCode::FORBIDDEN);
    assert_eq!(count(&pool, "reports").await, 0);
}

// What it shares with a Report about a Post, and what it does not.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_one_within_24_hours_is_not_stored_twice_and_one_about_its_post_is_no_repeat(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let site = Site::new(&pool);
    press_from(&site, VISITOR, "/api/v1/problems/1/reports", SPAM, None).await;

    let first = report(&site, number, SPAM).await;
    let_reports_age(&pool, Duration::hours(23)).await;
    let second = report(&site, number, "reason=other").await;

    assert_received(&first, PROBLEM_PAGE, number);
    assert_received(&second, PROBLEM_PAGE, number);
    let about_it = format!("Comment {number}");
    assert_eq!(listed(&pool).await, ["Problem 1", about_it.as_str()]);
    assert_eq!(site.emails.sent_to_operator().len(), 2);

    let_reports_age(&pool, Duration::hours(1)).await;
    report(&site, number, SPAM).await;
    assert_eq!(listed(&pool).await.len(), 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_clients_reports_about_posts_and_comments_count_toward_one_cap(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let first = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let second = with_comment(&pool, &ana, SOLUTION, "Dos").await;
    let third = with_comment(&pool, &ana, SOLUTION, "Tres").await;
    let site = Site::new(&pool);
    press_from(&site, VISITOR, "/api/v1/problems/1/reports", SPAM, None).await;
    report(&site, first, SPAM).await;
    report(&site, second, SPAM).await;

    let comment = report(&site, third, SPAM).await;
    let solution = press_from(&site, VISITOR, "/api/v1/solutions/1/reports", SPAM, None).await;

    assert_sent_to(
        &comment,
        &format!(
            "{SOLUTION_PAGE}/comentarios/{third}/reportar?error=limite\
             &text=Es%20publicidad%20de%20una%20tienda.&reply_address=Ana%40Correo.com&reason=spam"
        ),
    );
    assert_sent_to(&solution, &format!("{SOLUTION_PAGE}/reportar?error=limite"));
    assert_eq!(count(&pool, "reports").await, 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reports_about_posts_and_comments_fill_the_sites_one_cap(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let number = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let from_others = NewReport::for_reason("spam")
        .sent_from("192.0.2.{n}")
        .received_ago(Duration::MINUTE);
    with_reports(&pool, PROBLEM, 29, &from_others).await;
    let site = Site::new(&pool);

    let thirtieth = report(&site, number, SPAM).await;
    let thirty_first = press_from(&site, ANOTHER, &route(number), SPAM, None).await;

    assert_received(&thirtieth, PROBLEM_PAGE, number);
    assert_received(&thirty_first, PROBLEM_PAGE, number);
    assert_eq!(count(&pool, "reports").await, 31);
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
async fn report_list_prints_one_in_the_shape_of_the_others_a_hidden_comments_too(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let on_problem = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let on_solution = with_comment(&pool, &ana, SOLUTION, "Dos").await;
    let site = Site::new(&pool);
    report(&site, on_problem, "reason=other").await;
    report(&site, on_solution, SPAM).await;
    hide_comment_by_command(&pool, on_solution).await.unwrap();
    for (reason, at) in [
        ("other", datetime!(2026-12-01 10:00:00 UTC)),
        ("spam", datetime!(2026-12-02 11:30:05 UTC)),
    ] {
        reports_for_reason_received_at(&pool, reason, at).await;
    }

    let list = report_list(&pool).await;

    assert_eq!(
        list,
        format!(
            "Received 2026-12-01 10:00:00 UTC about Comment {on_problem}\n\
             Address: {PROBLEM_PAGE}/comentarios/{on_problem}\n\
             Reason: other\n\
             Reply address: none\n\
             Text: none\n\
             \n\
             Received 2026-12-02 11:30:05 UTC about Comment {on_solution}\n\
             Address: {SOLUTION_PAGE}/comentarios/{on_solution}\n\
             Reason: spam\n\
             Reply address: ana@correo.com\n\
             Text:\n  Es publicidad de una tienda.\n"
        )
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_comment_takes_its_own_reports_off_the_list_alone(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;
    let site = Site::new(&pool);
    for number in [comment, reply] {
        report(&site, number, SPAM).await;
    }

    remove_comment_by_command(&pool, comment).await.unwrap();

    assert_eq!(listed(&pool).await, [format!("Comment {reply}")]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_sent_while_its_comment_is_removed_never_stays_on_the_placeholder(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, comment, "Dos").await;
    let id = comment_id(&pool, comment).await;
    let mut transaction = pool.begin().await.unwrap();
    lock_comment(&mut transaction, comment).await;
    // The removal waits for the lock first, and the Report behind it, so the removal goes first.
    let removal = tokio::spawn({
        let pool = pool.clone();
        async move { remove_comment_by_command(&pool, comment).await }
    });
    until_a_statement_waits(&pool).await;
    let report = tokio::spawn({
        let pool = pool.clone();
        async move { store_comment_report(&pool, id).await }
    });
    common::until_statements_wait(&pool, 2).await;

    transaction.commit().await.unwrap();

    removal.await.unwrap().unwrap();
    // Whichever of the two went first, nothing is left of the Report.
    let _ = report.await.unwrap();
    assert_eq!(count(&pool, "reports").await, 0);
    assert_eq!(store_comment_report(&pool, id).await, Err(RepositoryError));
    assert_eq!(count(&pool, "reports").await, 0);
}

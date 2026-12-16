//! Sending a **Report** about a **Problem**, on a freshly migrated Postgres per test: the form
//! route, logged in or not, where it sends the browser, and what the `reports` table keeps. What
//! a **Solution's** shares with it and where the two meet is in `reporting_solutions.rs`.
//!
//! Time moves by rewriting when a stored **Report** was received; nothing sleeps. The email to
//! the **Operator** is read from the recording sender.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use sqlx::PgPool;
use time::OffsetDateTime;

use api::EmailToOperator;
use common::{NODE_PEER, Site, TestResponse, from_the_site, logged_in_member};

/// The visitor's address, as Cloudflare names it to Node.
const VISITOR: &str = "203.0.113.7";

/// The title of the **Problem** the tests report, and the page its slug gives.
const TITLE: &str = "Falta alumbrado en el parque";
const PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";
const FORM: &str = "/problemas/1-falta-alumbrado-en-el-parque/reportar";

/// Stores the **Problem** the tests report, which takes the number 1.
async fn a_problem(pool: &PgPool) {
    let number: i64 = sqlx::query_scalar(
        "INSERT INTO problems (title, description) VALUES ($1, '') RETURNING number",
    )
    .bind(TITLE)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(number, 1);
}

/// A browser on the site posting the Report form of the Problem numbered `number`.
struct Post<'a> {
    number: &'a str,
    body: String,
    cookie: Option<&'a str>,
    connecting_ip: &'a str,
}

impl<'a> Post<'a> {
    /// The form of Problem 1, through Cloudflare and Node from [`VISITOR`], with `body` as
    /// the browser writes it.
    fn form(body: &str) -> Self {
        Self {
            number: "1",
            body: body.to_owned(),
            cookie: None,
            connecting_ip: VISITOR,
        }
    }

    fn of_number(self, number: &'a str) -> Self {
        Self { number, ..self }
    }

    fn with_cookie(self, cookie: &'a str) -> Self {
        Self {
            cookie: Some(cookie),
            ..self
        }
    }

    fn through_cloudflare_from(self, connecting_ip: &'a str) -> Self {
        Self {
            connecting_ip,
            ..self
        }
    }

    fn request(&self) -> axum::http::request::Builder {
        let mut request = from_the_site(
            Method::POST,
            &format!("/api/v1/problems/{}/reports", self.number),
        )
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("cf-connecting-ip", self.connecting_ip);
        if let Some(cookie) = self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        request
    }

    async fn send(self, pool: &PgPool) -> TestResponse {
        self.send_to(&Site::new(pool)).await
    }

    /// Sends it to `site`, whose emails the test reads.
    async fn send_to(self, site: &Site) -> TestResponse {
        let request = self.request().body(Body::from(self.body)).unwrap();
        site.send_from(NODE_PEER, request).await
    }
}

/// A Report of spam with a text and a reply address, as a browser writes the form's body.
const SPAM: &str = "reason=spam&text=Es+publicidad+de+una+tienda.&reply_address=Ana%40Correo.com";

/// A stored Report: its reason, text, reply address and client.
type StoredReport = (String, String, Option<String>, Option<String>);

async fn stored_reports(pool: &PgPool) -> Vec<StoredReport> {
    sqlx::query_as(
        "SELECT reason, text, reply_address, client FROM reports ORDER BY received_at, id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn report_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM reports")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The browser is sent to the Problem's page, which thanks the person.
fn assert_received(response: &TestResponse) {
    assert_sent_to(response, &format!("{PAGE}?aviso=reporte"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_is_stored_with_what_was_typed_its_client_and_time_and_answered_with_the_problems_page(
    pool: PgPool,
) {
    a_problem(&pool).await;
    let before = OffsetDateTime::now_utc();

    let response = Post::form(SPAM).send(&pool).await;

    assert_received(&response);
    assert_eq!(
        stored_reports(&pool).await,
        [(
            "spam".to_owned(),
            "Es publicidad de una tienda.".to_owned(),
            Some("ana@correo.com".to_owned()),
            Some(VISITOR.to_owned()),
        )]
    );
    let (problem_number, received_at): (i64, OffsetDateTime) = sqlx::query_as(
        "SELECT p.number, r.received_at FROM reports AS r JOIN problems AS p ON p.id = r.problem_id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(problem_number, 1);
    assert!(before <= received_at && received_at <= OffsetDateTime::now_utc());
}

/// When the only stored Report was received, to the minute, as the email to the Operator
/// writes it.
async fn received_as_the_email_writes_it(pool: &PgPool) -> String {
    sqlx::query_scalar(
        "SELECT to_char(received_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI') FROM reports",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_stored_report_is_emailed_to_the_operator_who_answers_the_reporter(pool: PgPool) {
    a_problem(&pool).await;
    let site = Site::new(&pool);

    let response = Post::form(SPAM).send_to(&site).await;

    assert_received(&response);
    let received = received_as_the_email_writes_it(&pool).await;
    assert_eq!(
        site.emails.sent_to_operator(),
        [EmailToOperator {
            from: "avisos@login.example.test".to_owned(),
            to: "operador@example.test".to_owned(),
            subject: "Reporte del Problema 1".to_owned(),
            body: format!(
                "Alguien reportó el Problema 1 de Problem Repository.\n\
                 \n\
                 Motivo: Es spam o publicidad\n\
                 Recibido: {received} UTC\n\
                 Problema: http://localhost:3000{PAGE}\n\
                 Correo de quien reporta: ana@correo.com. Si respondes a este correo, tu \
                 respuesta le llega a esa dirección.\n\
                 \n\
                 Lo que escribió:\n\
                 Es publicidad de una tienda.\n"
            ),
            reply_to: Some("ana@correo.com".to_owned()),
        }]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_of_personal_data_is_marked_in_the_subject_and_without_an_address_has_no_reply_to(
    pool: PgPool,
) {
    a_problem(&pool).await;
    let site = Site::new(&pool);

    Post::form("reason=personal-data").send_to(&site).await;

    let sent = site.emails.sent_to_operator();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].subject, "[Datos personales] Reporte del Problema 1");
    assert_eq!(sent[0].reply_to, None);
    assert!(
        sent[0]
            .body
            .contains("Correo de quien reporta: no dejó correo"),
        "{}",
        sent[0].body
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_the_operator_cannot_be_emailed_is_answered_as_received_and_kept(pool: PgPool) {
    a_problem(&pool).await;
    let site = Site::new(&pool);
    site.emails.refuse_emails_to_operator();

    let response = Post::form(SPAM).send_to(&site).await;

    assert_received(&response);
    assert_eq!(report_count(&pool).await, 1);
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_with_only_a_reason_is_stored_with_no_text_and_no_reply_address(pool: PgPool) {
    a_problem(&pool).await;

    let response = Post::form("reason=personal-data").send(&pool).await;

    assert_received(&response);
    assert_eq!(
        stored_reports(&pool).await,
        [(
            "personal-data".to_owned(),
            String::new(),
            None,
            Some(VISITOR.to_owned()),
        )]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_from_an_ipv6_client_is_stored_with_its_64(pool: PgPool) {
    a_problem(&pool).await;

    Post::form(SPAM)
        .through_cloudflare_from("2001:db8:1:2:aaaa:bbbb:cccc:dddd")
        .send(&pool)
        .await;

    let (_, _, _, client) = stored_reports(&pool).await.remove(0);
    assert_eq!(client.as_deref(), Some("2001:db8:1:2::/64"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nothing_stored_identifies_a_logged_in_reporter(pool: PgPool) {
    a_problem(&pool).await;
    let ana = logged_in_member(&pool, "ana").await;

    let response = Post::form("reason=other&text=Lo+reporto+yo.")
        .with_cookie(&ana.cookie)
        .send(&pool)
        .await;

    assert_received(&response);
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_name = 'reports' ORDER BY ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        columns,
        [
            "id",
            "problem_id",
            "reason",
            "text",
            "reply_address",
            "client",
            "received_at",
            "solution_id"
        ]
    );
    assert_eq!(
        stored_reports(&pool).await,
        [(
            "other".to_owned(),
            "Lo reporto yo.".to_owned(),
            None,
            Some(VISITOR.to_owned()),
        )]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_refusal_is_answered_with_the_form_and_its_outcome_and_stores_nothing(pool: PgPool) {
    a_problem(&pool).await;
    let site = Site::new(&pool);
    let too_long = "a".repeat(1_001);
    for (body, outcome) in [
        (
            "text=Es+spam.&reply_address=ana%40correo.com".to_owned(),
            "motivo",
        ),
        ("reason=&text=Es+spam.".to_owned(), "motivo"),
        ("reason=abuse&text=Es+spam.".to_owned(), "motivo"),
        (format!("reason=spam&text={too_long}"), "largo"),
        (
            "reason=spam&text=Es+spam.&reply_address=ana%40correo".to_owned(),
            "correo",
        ),
    ] {
        let response = Post::form(&body).send_to(&site).await;

        assert_sent_to(&response, &format!("{FORM}?error={outcome}"));
    }
    assert_eq!(report_count(&pool).await, 0);
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_that_fills_the_honeypot_is_answered_as_received_and_discarded(pool: PgPool) {
    a_problem(&pool).await;
    let site = Site::new(&pool);

    let response = Post::form(&format!("{SPAM}&website=https%3A%2F%2Fexample.test"))
        .send_to(&site)
        .await;

    assert_received(&response);
    assert_eq!(report_count(&pool).await, 0);
    assert_eq!(site.emails.sent_to_operator(), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_report_of_a_problem_from_a_client_within_24_hours_is_answered_as_received_and_not_stored_twice(
    pool: PgPool,
) {
    a_problem(&pool).await;
    let site = Site::new(&pool);
    Post::form(SPAM).send_to(&site).await;
    sqlx::query("UPDATE reports SET received_at = received_at - interval '23 hours 59 minutes'")
        .execute(&pool)
        .await
        .unwrap();

    let response = Post::form("reason=other").send_to(&site).await;

    assert_received(&response);
    assert_eq!(report_count(&pool).await, 1);
    let bodies: Vec<String> = site
        .emails
        .sent_to_operator()
        .into_iter()
        .map(|email| email.body)
        .collect();
    assert_eq!(bodies.len(), 1, "only the first is emailed");
    assert!(
        bodies[0].contains("Motivo: Es spam o publicidad"),
        "{bodies:?}"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_of_a_problem_24_hours_after_the_clients_last_one_is_stored(pool: PgPool) {
    a_problem(&pool).await;
    Post::form(SPAM).send(&pool).await;
    sqlx::query("UPDATE reports SET received_at = received_at - interval '24 hours'")
        .execute(&pool)
        .await
        .unwrap();

    let response = Post::form("reason=other").send(&pool).await;

    assert_received(&response);
    assert_eq!(report_count(&pool).await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_client_reporting_the_same_problem_is_stored(pool: PgPool) {
    a_problem(&pool).await;
    Post::form(SPAM).send(&pool).await;

    let response = Post::form(SPAM)
        .through_cloudflare_from("198.51.100.1")
        .send(&pool)
        .await;

    assert_received(&response);
    assert_eq!(report_count(&pool).await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_of_a_number_no_problem_has_is_answered_with_that_numbers_address(pool: PgPool) {
    a_problem(&pool).await;

    let response = Post::form(SPAM).of_number("99").send(&pool).await;

    assert_sent_to(&response, "/problemas/99");
    assert_eq!(report_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_of_a_hidden_problem_is_answered_with_its_numbers_address_and_stores_nothing(
    pool: PgPool,
) {
    a_problem(&pool).await;
    // What `backend problem hide` runs, as a maintainer would while the form is open.
    let hide = api::ProblemToHide::read("1", "spam", None).unwrap();
    api::hide_problem_by_number(&pool, &hide).await.unwrap();
    let site = Site::new(&pool);

    let response = Post::form(SPAM).send_to(&site).await;

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(report_count(&pool).await, 0);
    assert!(site.emails.sent_to_operator().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_of_what_cannot_be_a_number_is_a_not_found_problem(pool: PgPool) {
    a_problem(&pool).await;

    for number in ["01", "uno", "-1", "99999999999999999999"] {
        let response = Post::form(SPAM).of_number(number).send(&pool).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
        assert_eq!(response.body["status"], 404);
    }
    assert_eq!(report_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_from_another_origin_is_refused_and_stores_nothing(pool: PgPool) {
    a_problem(&pool).await;
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/problems/1/reports")
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(SPAM))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(report_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_form_is_a_bad_request(pool: PgPool) {
    a_problem(&pool).await;
    let request = from_the_site(Method::POST, "/api/v1/problems/1/reports")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reports_reason_cannot_take_another_value_in_the_schema(pool: PgPool) {
    a_problem(&pool).await;
    let insert = |reason: &'static str| {
        sqlx::query(
            "INSERT INTO reports (problem_id, reason, text, received_at)
             SELECT id, $1, '', now() FROM problems",
        )
        .bind(reason)
        .execute(&pool)
    };

    for reason in ["personal-data", "spam", "offensive-or-illegal", "other"] {
        insert(reason).await.unwrap();
    }
    let error = insert("abuse").await.unwrap_err();

    let constraint = error.as_database_error().unwrap().constraint();
    assert_eq!(constraint, Some("reports_reason_is_known"));
}

/// Stores `count` more **Problems** with the same title as [`a_problem`]'s, numbered from 2,
/// so one client can report several without a repeat.
async fn more_problems(pool: &PgPool, count: i64) {
    sqlx::query(
        "INSERT INTO problems (title, description) SELECT $1, '' FROM generate_series(1, $2)",
    )
    .bind(TITLE)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

/// The Report form of the **Problem** numbered `number`, where a refusal sends the browser.
fn form_of(number: i64) -> String {
    format!("/problemas/{number}-falta-alumbrado-en-el-parque/reportar")
}

/// Moves every stored **Report** `interval` back in time, as if it had been received earlier.
async fn received_earlier(pool: &PgPool, interval: &str) {
    sqlx::query("UPDATE reports SET received_at = received_at - $1::interval")
        .bind(interval)
        .execute(pool)
        .await
        .unwrap();
}

/// Stores `count` **Reports** of the **Problem** 1, each from another client and none from
/// [`VISITOR`], received `ago`.
async fn reports_from_other_clients(pool: &PgPool, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, client, received_at)
         SELECT (SELECT id FROM problems WHERE number = 1), 'spam', '',
                '198.51.100.' || i, now() - $2::interval
         FROM generate_series(1, $1) AS i",
    )
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_clients_fourth_report_of_an_hour_is_refused_and_stores_nothing_while_another_client_is_not_affected(
    pool: PgPool,
) {
    a_problem(&pool).await;
    more_problems(&pool, 3).await;
    let site = Site::new(&pool);
    for number in ["1", "2", "3"] {
        let response = Post::form(SPAM).of_number(number).send_to(&site).await;
        assert_eq!(
            response.header(header::LOCATION),
            format!("/problemas/{number}-falta-alumbrado-en-el-parque?aviso=reporte")
        );
    }

    let refused = Post::form(SPAM).of_number("4").send_to(&site).await;

    assert_sent_to(&refused, &format!("{}?error=limite", form_of(4)));
    assert_eq!(report_count(&pool).await, 3);
    assert_eq!(site.emails.sent_to_operator().len(), 3);

    let other = Post::form(SPAM)
        .of_number("4")
        .through_cloudflare_from("198.51.100.1")
        .send_to(&site)
        .await;

    assert_eq!(
        other.header(header::LOCATION),
        "/problemas/4-falta-alumbrado-en-el-parque?aviso=reporte"
    );
    assert_eq!(report_count(&pool).await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_from_a_client_is_stored_once_its_hourly_window_has_rolled_over(pool: PgPool) {
    a_problem(&pool).await;
    more_problems(&pool, 3).await;
    for number in ["1", "2", "3"] {
        Post::form(SPAM).of_number(number).send(&pool).await;
    }
    received_earlier(&pool, "1 hour").await;

    let response = Post::form(SPAM).of_number("4").send(&pool).await;

    assert_eq!(
        response.header(header::LOCATION),
        "/problemas/4-falta-alumbrado-en-el-parque?aviso=reporte"
    );
    assert_eq!(report_count(&pool).await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_clients_eleventh_report_of_a_day_is_refused_and_stores_nothing_while_another_client_is_not_affected(
    pool: PgPool,
) {
    a_problem(&pool).await;
    more_problems(&pool, 10).await;
    for number in 1..=10 {
        let response = Post::form(SPAM)
            .of_number(&number.to_string())
            .send(&pool)
            .await;
        assert!(
            response
                .header(header::LOCATION)
                .ends_with("?aviso=reporte"),
            "{number}"
        );
        // Out of the hourly window, still in the daily one.
        received_earlier(&pool, "2 hours").await;
    }

    let refused = Post::form(SPAM).of_number("11").send(&pool).await;

    assert_sent_to(&refused, &format!("{}?error=limite", form_of(11)));
    assert_eq!(report_count(&pool).await, 10);

    let other = Post::form(SPAM)
        .of_number("11")
        .through_cloudflare_from("198.51.100.1")
        .send(&pool)
        .await;

    assert!(other.header(header::LOCATION).ends_with("?aviso=reporte"));
    assert_eq!(report_count(&pool).await, 11);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_from_a_client_is_stored_once_its_daily_window_has_rolled_over(pool: PgPool) {
    a_problem(&pool).await;
    more_problems(&pool, 10).await;
    for number in 1..=10 {
        Post::form(SPAM)
            .of_number(&number.to_string())
            .send(&pool)
            .await;
        received_earlier(&pool, "2 hours").await;
    }
    // Only the first leaves the daily window, which a Report exactly 24 hours old has left.
    received_earlier(&pool, "4 hours").await;

    let response = Post::form(SPAM).of_number("11").send(&pool).await;

    assert!(
        response
            .header(header::LOCATION)
            .ends_with("?aviso=reporte")
    );
    assert_eq!(report_count(&pool).await, 11);
}

/// The warning that heads the email of the **Report** that fills a site-wide cap.
fn warning(limit: &str, window: &str) -> String {
    format!(
        "AVISO: con este reporte el sitio llegó a su límite de {limit} reportes {window}. Los \
         reportes que lleguen después se guardan, pero no se envían por correo hasta que pase \
         ese plazo. Para leerlos, usa `backend report list --since AAAA-MM-DD`.\n\nAlguien reportó"
    )
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn at_the_sites_hourly_cap_reports_are_stored_the_one_that_fills_it_warns_and_later_ones_are_not_emailed(
    pool: PgPool,
) {
    a_problem(&pool).await;
    reports_from_other_clients(&pool, 28, "1 minute").await;
    let site = Site::new(&pool);

    let twenty_ninth = Post::form(SPAM).send_to(&site).await;
    let thirtieth = Post::form(SPAM)
        .through_cloudflare_from("192.0.2.1")
        .send_to(&site)
        .await;
    let thirty_first = Post::form(SPAM)
        .through_cloudflare_from("192.0.2.2")
        .send_to(&site)
        .await;

    for response in [&twenty_ninth, &thirtieth, &thirty_first] {
        assert_received(response);
    }
    assert_eq!(report_count(&pool).await, 31);
    let bodies: Vec<String> = site
        .emails
        .sent_to_operator()
        .into_iter()
        .map(|email| email.body)
        .collect();
    assert_eq!(bodies.len(), 2, "the thirty-first is not emailed");
    assert!(bodies[0].starts_with("Alguien reportó"), "{}", bodies[0]);
    assert!(
        bodies[1].starts_with(&warning("30", "en una hora")),
        "{}",
        bodies[1]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn emails_resume_once_the_sites_hourly_window_has_rolled_over(pool: PgPool) {
    a_problem(&pool).await;
    reports_from_other_clients(&pool, 30, "1 minute").await;
    let site = Site::new(&pool);
    Post::form(SPAM).send_to(&site).await;
    assert_eq!(site.emails.sent_to_operator(), []);
    received_earlier(&pool, "1 hour").await;

    let response = Post::form(SPAM)
        .through_cloudflare_from("192.0.2.1")
        .send_to(&site)
        .await;

    assert_received(&response);
    let sent = site.emails.sent_to_operator();
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0].body.starts_with("Alguien reportó"),
        "{}",
        sent[0].body
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn at_the_sites_daily_cap_the_report_that_fills_it_warns_and_emails_resume_a_day_later(
    pool: PgPool,
) {
    a_problem(&pool).await;
    reports_from_other_clients(&pool, 99, "2 hours").await;
    let site = Site::new(&pool);

    Post::form(SPAM).send_to(&site).await;
    Post::form(SPAM)
        .through_cloudflare_from("192.0.2.1")
        .send_to(&site)
        .await;
    received_earlier(&pool, "22 hours").await;
    Post::form(SPAM)
        .through_cloudflare_from("192.0.2.2")
        .send_to(&site)
        .await;

    assert_eq!(report_count(&pool).await, 102);
    let bodies: Vec<String> = site
        .emails
        .sent_to_operator()
        .into_iter()
        .map(|email| email.body)
        .collect();
    assert_eq!(bodies.len(), 2, "the hundred-and-first is not emailed");
    assert!(
        bodies[0].starts_with(&warning("100", "en 24 horas")),
        "{}",
        bodies[0]
    );
    assert!(bodies[1].starts_with("Alguien reportó"), "{}", bodies[1]);
}

/// Stores a **Report** of the **Problem** numbered `number`, received at `received_at`, an
/// RFC 3339 time, as if a browser had sent it.
async fn report_received_at(
    pool: &PgPool,
    number: i64,
    received_at: &str,
    (reason, text, reply_address): (&str, &str, Option<&str>),
) {
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, reply_address, client, received_at)
         VALUES ((SELECT id FROM problems WHERE number = $1), $2, $3, $4, $5, $6::timestamptz)",
    )
    .bind(number)
    .bind(reason)
    .bind(text)
    .bind(reply_address)
    .bind(VISITOR)
    .bind(received_at)
    .execute(pool)
    .await
    .unwrap();
}

/// What `backend report list --since <since>` prints, called as the binary calls it.
async fn report_list(pool: &PgPool, since: &str) -> String {
    let since = api::report_list_since(since).unwrap();
    api::list_reports(pool, since).await.unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn report_list_prints_every_report_since_the_date_oldest_first_and_leaves_out_older_ones(
    pool: PgPool,
) {
    a_problem(&pool).await;
    more_problems(&pool, 1).await;
    report_received_at(&pool, 2, "2026-12-03T10:15:42.5Z", ("other", "", None)).await;
    report_received_at(
        &pool,
        1,
        "2026-11-30T23:59:59Z",
        ("spam", "Antes de la fecha.", None),
    )
    .await;
    report_received_at(
        &pool,
        2,
        "2026-12-01T00:00:00Z",
        (
            "personal-data",
            "Sale mi nombre.\r\nY mi teléfono.",
            Some("ana@correo.com"),
        ),
    )
    .await;

    let list = report_list(&pool, "2026-12-01").await;

    assert_eq!(
        list,
        "Received 2026-12-01 00:00:00 UTC about Problem 2\n\
         Address: /problemas/2-falta-alumbrado-en-el-parque\n\
         Reason: personal-data\n\
         Reply address: ana@correo.com\n\
         Text:\n  Sale mi nombre.\n  Y mi teléfono.\n\
         \n\
         Received 2026-12-03 10:15:42 UTC about Problem 2\n\
         Address: /problemas/2-falta-alumbrado-en-el-parque\n\
         Reason: other\n\
         Reply address: none\n\
         Text: none\n"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn report_list_says_so_when_no_report_was_received_since_the_date(pool: PgPool) {
    a_problem(&pool).await;
    report_received_at(&pool, 1, "2026-11-30T23:59:59Z", ("spam", "", None)).await;

    let list = report_list(&pool, "2026-12-01").await;

    assert_eq!(list, "No Report was received since 2026-12-01.\n");
}

#[test]
fn report_list_refuses_a_date_it_cannot_read_with_a_plain_message() {
    for since in [
        "",
        "01/12/2026",
        "2026-13-01",
        "2026-12-01T10:00:00Z",
        "ayer",
    ] {
        let error = api::report_list_since(since).unwrap_err();

        assert_eq!(
            error.to_string(),
            format!("`{since}` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
        );
    }
}

/// Stores a **Report** of the **Problem** 1 from its own client, received `ago`, a Postgres
/// interval, before now.
async fn report_received_ago(pool: &PgPool, client: &str, ago: &str) {
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, client, received_at)
         VALUES ((SELECT id FROM problems WHERE number = 1), 'spam', '', $1,
                 now() - $2::interval)",
    )
    .bind(client)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// The client each stored **Report** still holds, from the latest received to the earliest.
async fn stored_clients(pool: &PgPool) -> Vec<Option<String>> {
    sqlx::query_scalar("SELECT client FROM reports ORDER BY received_at DESC")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_clears_the_client_of_a_report_after_24_hours_and_not_sooner(pool: PgPool) {
    a_problem(&pool).await;
    report_received_ago(&pool, "192.0.2.1", "0 hours").await;
    report_received_ago(&pool, "192.0.2.2", "24 hours -1 minute").await;
    report_received_ago(&pool, "192.0.2.3", "24 hours 1 minute").await;
    report_received_ago(&pool, "192.0.2.4", "200 days").await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(
        stored_clients(&pool).await,
        [
            Some("192.0.2.1".to_owned()),
            Some("192.0.2.2".to_owned()),
            None,
            None
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_a_report_after_a_year_and_not_sooner(pool: PgPool) {
    a_problem(&pool).await;
    report_received_ago(&pool, "192.0.2.1", "24 hours 1 minute").await;
    report_received_ago(&pool, "192.0.2.2", "1 year -1 minute").await;
    report_received_ago(&pool, "192.0.2.3", "1 year 1 minute").await;
    report_received_ago(&pool, "192.0.2.4", "3 years").await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(stored_clients(&pool).await, [None, None]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_the_cleanup_a_report_within_24_hours_of_the_clients_last_is_still_not_stored_twice(
    pool: PgPool,
) {
    a_problem(&pool).await;
    Post::form(SPAM).send(&pool).await;
    received_earlier(&pool, "23 hours").await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();
    let response = Post::form(SPAM).send(&pool).await;

    assert_received(&response);
    assert_eq!(report_count(&pool).await, 1);
}

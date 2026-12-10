//! Asking for a **Login code**, on a freshly migrated Postgres per test: the send route, the
//! caps on it, the read of a browser's login attempt, and the cleanup of what the caps count.
//!
//! A test reads the code its app sent from the `Recording` sender, never from a log. Time
//! moves by rewriting when the codes on record were sent; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::net::SocketAddr;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;

use common::{NODE_PEER, Site, TestResponse, from_the_site, logged_in_member};

const SEND: &str = "/api/v1/login/codes";
const ATTEMPT: &str = "/api/v1/login/attempt";

/// The visitor's address, as Cloudflare names it to Node.
const VISITOR: &str = "203.0.113.7";

/// One browser asking for a code.
struct Ask<'a> {
    email: &'a str,
    /// The `Cookie` header, when the browser already has a login attempt.
    cookie: Option<&'a str>,
    peer: SocketAddr,
    /// The `CF-Connecting-IP` header, when the request carries one.
    connecting_ip: Option<&'a str>,
}

impl<'a> Ask<'a> {
    /// A visitor's browser asking through Cloudflare and Node, as in production.
    fn for_code(email: &'a str) -> Self {
        Self {
            email,
            cookie: None,
            peer: NODE_PEER.into(),
            connecting_ip: Some(VISITOR),
        }
    }

    fn with_cookie(self, cookie: &'a str) -> Self {
        Self {
            cookie: Some(cookie),
            ..self
        }
    }

    fn through_cloudflare_from(self, connecting_ip: &'a str) -> Self {
        Self {
            connecting_ip: Some(connecting_ip),
            ..self
        }
    }

    /// Straight to the API from `peer`, not through Node.
    fn straight_from(self, peer: [u8; 4]) -> Self {
        Self {
            peer: (peer, 50_000).into(),
            ..self
        }
    }

    async fn send(self, site: &Site) -> TestResponse {
        let mut request = from_the_site(Method::POST, SEND)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        if let Some(cookie) = self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        if let Some(connecting_ip) = self.connecting_ip {
            request = request.header("cf-connecting-ip", connecting_ip);
        }
        let body = format!("email={}", form_encoded(self.email));
        site.send_from(self.peer, request.body(Body::from(body)).unwrap())
            .await
    }
}

/// `text` as a browser writes it in a form's body.
fn form_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' => {
                char::from(byte).to_string()
            }
            b' ' => "+".to_owned(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// The `Cookie` header the browser sends after `response` set its login cookie.
fn login_cookie(response: &TestResponse) -> String {
    let set_cookie = response.header(header::SET_COOKIE);
    let pair = set_cookie.split(';').next().unwrap();
    assert!(pair.starts_with("__Host-login="), "{set_cookie}");
    pair.to_owned()
}

fn assert_code_was_sent(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/entrar/codigo");
}

/// The browser is sent back to the form with `outcome` in the query string, and is handed no
/// login cookie.
fn assert_sent_back(response: &TestResponse, outcome: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response.header(header::LOCATION),
        format!("/entrar?{outcome}")
    );
    assert!(response.headers.get(header::SET_COOKIE).is_none());
}

async fn attempt(site: &Site, cookie: Option<&str>) -> TestResponse {
    let mut request = from_the_site(Method::GET, ATTEMPT);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    site.send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

fn assert_no_login_attempt(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(
        response.header(header::CONTENT_TYPE),
        "application/problem+json"
    );
    assert_eq!(
        response.body,
        json!({
            "type": "about:blank",
            "title": "Not Found",
            "status": 404,
            "detail": "this browser has no login attempt",
        })
    );
}

/// Puts `count` codes on record, the latest sent `latest_ago` ago (a Postgres interval) and
/// each one a second before the next. `{n}` in `address` and in `client` is the code's number,
/// so one call can record codes for as many addresses or clients.
async fn record_sends(pool: &PgPool, count: i32, address: &str, client: &str, latest_ago: &str) {
    sqlx::query(
        "INSERT INTO sent_login_codes (address, client, sent_at)
         SELECT replace($1, '{n}', n::text), replace($2, '{n}', n::text),
                now() - $3::interval - n * interval '1 second'
         FROM generate_series(1, $4) AS n",
    )
    .bind(address)
    .bind(client)
    .bind(latest_ago)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets `interval` (Postgres syntax) pass for every code on record. Nothing sleeps.
async fn let_time_pass(pool: &PgPool, interval: &str) {
    sqlx::query("UPDATE sent_login_codes SET sent_at = sent_at - $1::interval")
        .bind(interval)
        .execute(pool)
        .await
        .unwrap();
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_6_digit_code_is_sent_to_the_address_and_the_browser_goes_on_to_the_code_page(
    pool: PgPool,
) {
    let site = Site::new(&pool);

    let response = Ask::for_code("ana@example.test").send(&site).await;

    assert_code_was_sent(&response);
    let code = site
        .login_codes
        .last_code_sent_to("ana@example.test")
        .unwrap();
    assert_eq!(code.len(), 6, "{code}");
    assert!(code.bytes().all(|digit| digit.is_ascii_digit()), "{code}");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_browser_is_handed_a_short_lived_cookie_that_names_its_attempt(pool: PgPool) {
    let site = Site::new(&pool);

    let response = Ask::for_code("ana@example.test").send(&site).await;

    let set_cookie = response.header(header::SET_COOKIE);
    let (pair, attributes) = set_cookie.split_once("; ").unwrap();
    let token = pair.strip_prefix("__Host-login=").unwrap();
    assert_eq!(token.len(), 64, "{set_cookie}");
    assert_eq!(
        attributes,
        "HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=3600"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_code_is_sent_to_the_address_trimmed_and_lowercased(pool: PgPool) {
    let site = Site::new(&pool);

    let response = Ask::for_code("  Ana@Example.TEST ").send(&site).await;

    assert_code_was_sent(&response);
    assert_eq!(site.login_codes.sent()[0].0, "ana@example.test");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_send_answers_the_same_for_a_members_address_and_an_unknown_one(pool: PgPool) {
    let site = Site::new(&pool);
    let member = logged_in_member(&pool, "vecina").await;

    let to_member = Ask::for_code(&member.email).send(&site).await;
    let to_unknown = Ask::for_code("nadie@example.test").send(&site).await;

    for response in [&to_member, &to_unknown] {
        assert_code_was_sent(response);
        let set_cookie = response.header(header::SET_COOKIE);
        assert!(set_cookie.starts_with("__Host-login="), "{set_cookie}");
        assert!(set_cookie.ends_with("; Max-Age=3600"), "{set_cookie}");
    }
    let sent = &site.login_codes;
    assert!(sent.last_code_sent_to(&member.email).is_some());
    assert!(sent.last_code_sent_to("nadie@example.test").is_some());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_cap_answers_the_same_for_a_members_address_and_an_unknown_one(pool: PgPool) {
    let site = Site::new(&pool);
    let member = logged_in_member(&pool, "vecina").await;
    for email in [member.email.as_str(), "nadie@example.test"] {
        Ask::for_code(email).send(&site).await;

        let again = Ask::for_code(email).send(&site).await;

        assert_sent_back(&again, "error=limite&minutos=1");
    }
    assert_eq!(site.login_codes.sent().len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_is_not_an_email_address_sends_the_browser_back_to_the_form(pool: PgPool) {
    let site = Site::new(&pool);

    for typed in ["", "ana", "ana@", "ana@example", "ana perez@example.test"] {
        let response = Ask::for_code(typed).send(&site).await;

        assert_sent_back(&response, "error=correo");
    }
    assert!(site.login_codes.sent().is_empty());
    assert_eq!(
        count(&pool, "SELECT count(*) FROM sent_login_codes").await,
        0
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_without_the_address_is_answered_like_one_that_is_not_valid(pool: PgPool) {
    let site = Site::new(&pool);
    let request = from_the_site(Method::POST, SEND)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::empty())
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_sent_back(&response, "error=correo");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_form_is_a_bad_request(pool: PgPool) {
    let site = Site::new(&pool);
    let request = from_the_site(Method::POST, SEND)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"email":"ana@example.test"}"#))
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        response.header(header::CONTENT_TYPE),
        "application/problem+json"
    );
    assert!(site.login_codes.sent().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn asking_for_a_code_refuses_get(pool: PgPool) {
    let site = Site::new(&pool);
    let request = from_the_site(Method::GET, "/api/v1/login/codes?email=ana%40example.test")
        .body(Body::empty())
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(site.login_codes.sent().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_asked_for_from_another_site_is_not_sent(pool: PgPool) {
    let site = Site::new(&pool);
    let request = axum::http::Request::post(SEND)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("email=ana%40example.test"))
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert!(site.login_codes.sent().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_code_is_stored_only_as_a_hash_and_lasts_10_minutes_with_5_tries(pool: PgPool) {
    let site = Site::new(&pool);

    Ask::for_code("ana@example.test").send(&site).await;

    // Asserted on the row: what is stored is the rule, and no response shows it.
    let code = site
        .login_codes
        .last_code_sent_to("ana@example.test")
        .unwrap();
    let (hash_length, is_plain_hash, tries_left, lasts_10_minutes): (i32, bool, i64, bool) =
        sqlx::query_as(
            "SELECT octet_length(code_hash), code_hash = sha256($1::bytea), tries_left,
                    code_expires_at > now() + interval '9 minutes'
                        AND code_expires_at <= now() + interval '10 minutes'
             FROM login_attempts",
        )
        .bind(code.as_bytes())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(hash_length, 32);
    assert!(!is_plain_hash, "the code's own hash can be searched");
    assert_eq!(tries_left, 5);
    assert!(lasts_10_minutes);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_page_reads_the_address_the_code_went_to_through_the_browsers_cookie(pool: PgPool) {
    let site = Site::new(&pool);
    let sent = Ask::for_code("Ana@example.test").send(&site).await;

    let response = attempt(&site, Some(&login_cookie(&sent))).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({ "email": "ana@example.test", "triesLeft": 5, "codeCanBeTried": true, "pendingLogin": "none" })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_login_cookie_is_read_from_among_the_browsers_other_cookies(pool: PgPool) {
    let site = Site::new(&pool);
    let sent = Ask::for_code("ana@example.test").send(&site).await;
    let cookies = format!("theme=dark; __Host-session=abc; {}", login_cookie(&sent));

    let response = attempt(&site, Some(&cookies)).await;

    assert_eq!(response.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_browser_without_a_login_cookie_has_no_login_attempt(pool: PgPool) {
    let site = Site::new(&pool);
    Ask::for_code("ana@example.test").send(&site).await;

    assert_no_login_attempt(&attempt(&site, None).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_cookie_that_names_no_attempt_reads_none(pool: PgPool) {
    let site = Site::new(&pool);
    Ask::for_code("ana@example.test").send(&site).await;
    let forged = format!("__Host-login={}", "ab".repeat(32));

    assert_no_login_attempt(&attempt(&site, Some(&forged)).await);
    assert_no_login_attempt(&attempt(&site, Some("__Host-login=not-a-token")).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_request_from_the_same_browser_voids_its_earlier_code(pool: PgPool) {
    let site = Site::new(&pool);
    let first = Ask::for_code("ana@example.test").send(&site).await;
    let earlier = login_cookie(&first);
    let_time_pass(&pool, "1 minute").await;

    let second = Ask::for_code("ana@example.test")
        .with_cookie(&earlier)
        .send(&site)
        .await;

    assert_eq!(second.status, StatusCode::SEE_OTHER);
    assert_eq!(
        second.header(header::LOCATION),
        "/entrar/codigo?aviso=reenviado"
    );
    assert_no_login_attempt(&attempt(&site, Some(&earlier)).await);
    let replaced = attempt(&site, Some(&login_cookie(&second))).await;
    assert_eq!(replaced.status, StatusCode::OK);
    assert_eq!(count(&pool, "SELECT count(*) FROM login_attempts").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_request_from_the_same_browser_for_another_address_voids_its_earlier_code(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let first = Ask::for_code("ana@example.test").send(&site).await;
    let earlier = login_cookie(&first);

    let second = Ask::for_code("ana.perez@example.test")
        .with_cookie(&earlier)
        .send(&site)
        .await;

    // Not a resend: the person corrected the address.
    assert_code_was_sent(&second);
    assert_no_login_attempt(&attempt(&site, Some(&earlier)).await);
    let now = attempt(&site, Some(&login_cookie(&second))).await;
    assert_eq!(now.body["email"], "ana.perez@example.test");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_request_from_another_browser_leaves_the_first_browsers_code_alone(pool: PgPool) {
    let site = Site::new(&pool);
    let first = Ask::for_code("ana@example.test").send(&site).await;
    let_time_pass(&pool, "1 minute").await;

    let other_browser = Ask::for_code("ana@example.test").send(&site).await;

    assert_code_was_sent(&other_browser);
    for response in [&first, &other_browser] {
        let read = attempt(&site, Some(&login_cookie(response))).await;
        assert_eq!(read.status, StatusCode::OK);
    }
    assert_ne!(login_cookie(&first), login_cookie(&other_browser));
    assert_eq!(count(&pool, "SELECT count(*) FROM login_attempts").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_address_is_sent_one_code_a_minute(pool: PgPool) {
    let site = Site::new(&pool);
    Ask::for_code("ana@example.test").send(&site).await;

    let too_soon = Ask::for_code("ANA@example.test").send(&site).await;
    let_time_pass(&pool, "1 minute").await;
    let after_a_minute = Ask::for_code("ana@example.test").send(&site).await;

    assert_sent_back(&too_soon, "error=limite&minutos=1");
    assert_code_was_sent(&after_a_minute);
    assert_eq!(site.login_codes.sent().len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_send_over_a_cap_sends_nothing_and_leaves_the_browsers_code_working(pool: PgPool) {
    let site = Site::new(&pool);
    let first = Ask::for_code("ana@example.test").send(&site).await;
    let cookie = login_cookie(&first);

    let capped = Ask::for_code("ana@example.test")
        .with_cookie(&cookie)
        .send(&site)
        .await;

    assert_sent_back(&capped, "error=limite&minutos=1");
    assert_eq!(site.login_codes.sent().len(), 1);
    assert_eq!(attempt(&site, Some(&cookie)).await.status, StatusCode::OK);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM sent_login_codes").await,
        1
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_address_is_sent_5_codes_an_hour(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(&pool, 4, "ana@example.test", "198.51.100.{n}", "10 minutes").await;

    let fifth = Ask::for_code("ana@example.test").send(&site).await;
    let_time_pass(&pool, "1 minute").await;
    let sixth = Ask::for_code("ana@example.test").send(&site).await;

    assert_code_was_sent(&fifth);
    // The oldest of the five was sent a little over 11 minutes ago.
    assert_sent_back(&sixth, "error=limite&minutos=49");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_address_is_sent_10_codes_a_day(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(&pool, 9, "ana@example.test", "198.51.100.{n}", "2 hours").await;

    let tenth = Ask::for_code("ana@example.test").send(&site).await;
    let_time_pass(&pool, "1 hour").await;
    let eleventh = Ask::for_code("ana@example.test").send(&site).await;

    assert_code_was_sent(&tenth);
    // The oldest of the ten was sent a little over 3 hours ago.
    assert_sent_back(&eleventh, "error=limite&minutos=1260");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_client_is_sent_20_codes_an_hour(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(&pool, 19, "otra{n}@example.test", VISITOR, "30 minutes").await;

    let twentieth = Ask::for_code("ana@example.test").send(&site).await;
    let twenty_first = Ask::for_code("bea@example.test").send(&site).await;

    assert_code_was_sent(&twentieth);
    // The oldest of the twenty was sent a little over 30 minutes ago.
    assert_sent_back(&twenty_first, "error=limite&minutos=30");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_client_is_sent_50_codes_a_day(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(&pool, 49, "otra{n}@example.test", VISITOR, "2 hours").await;

    let fiftieth = Ask::for_code("ana@example.test").send(&site).await;
    let fifty_first = Ask::for_code("bea@example.test").send(&site).await;

    assert_code_was_sent(&fiftieth);
    // The oldest of the fifty was sent a little over 2 hours ago.
    assert_sent_back(&fifty_first, "error=limite&minutos=1320");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_caps_on_one_client_do_not_count_the_codes_another_asked_for(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(&pool, 20, "otra{n}@example.test", VISITOR, "30 minutes").await;

    let capped = Ask::for_code("ana@example.test").send(&site).await;
    let other_client = Ask::for_code("ana@example.test")
        .through_cloudflare_from("203.0.113.8")
        .send(&site)
        .await;

    assert_sent_back(&capped, "error=limite&minutos=30");
    assert_code_was_sent(&other_client);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_forged_client_header_from_a_peer_that_is_not_loopback_is_ignored(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(
        &pool,
        20,
        "otra{n}@example.test",
        "198.51.100.9",
        "30 minutes",
    )
    .await;

    // The peer names itself someone else on every request, and is still counted as itself.
    for forged in ["203.0.113.50", "203.0.113.51", "127.0.0.1"] {
        let response = Ask::for_code("ana@example.test")
            .straight_from([198, 51, 100, 9])
            .through_cloudflare_from(forged)
            .send(&site)
            .await;

        assert_sent_back(&response, "error=limite&minutos=30");
    }
    assert!(site.login_codes.sent().is_empty());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_forged_client_header_does_not_put_a_peers_codes_on_someone_else(pool: PgPool) {
    let site = Site::new(&pool);

    let response = Ask::for_code("ana@example.test")
        .straight_from([198, 51, 100, 9])
        .through_cloudflare_from(VISITOR)
        .send(&site)
        .await;

    assert_code_was_sent(&response);
    let clients: Vec<String> = sqlx::query_scalar("SELECT client FROM sent_login_codes")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(clients, ["198.51.100.9"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_address_in_an_ipv6_64_is_one_client(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(
        &pool,
        20,
        "otra{n}@example.test",
        "2001:db8:1:2::/64",
        "30 minutes",
    )
    .await;

    let same_network = Ask::for_code("ana@example.test")
        .through_cloudflare_from("2001:db8:1:2:aaaa:bbbb:cccc:dddd")
        .send(&site)
        .await;
    let next_network = Ask::for_code("ana@example.test")
        .through_cloudflare_from("2001:db8:1:3::1")
        .send(&site)
        .await;

    assert_sent_back(&same_network, "error=limite&minutos=30");
    assert_code_was_sent(&next_network);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_site_sends_300_codes_an_hour(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(
        &pool,
        299,
        "otra{n}@example.test",
        "198.51.{n}.1",
        "30 minutes",
    )
    .await;

    let three_hundredth = Ask::for_code("ana@example.test").send(&site).await;
    let next = Ask::for_code("bea@example.test")
        .through_cloudflare_from("203.0.113.8")
        .send(&site)
        .await;

    assert_code_was_sent(&three_hundredth);
    assert_sent_back(&next, "error=cerrado");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_site_sends_1000_codes_a_day(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(
        &pool,
        999,
        "otra{n}@example.test",
        "198.51.{n}.1",
        "2 hours",
    )
    .await;

    let thousandth = Ask::for_code("ana@example.test").send(&site).await;
    let next = Ask::for_code("bea@example.test")
        .through_cloudflare_from("203.0.113.8")
        .send(&site)
        .await;

    assert_code_was_sent(&thousandth);
    assert_sent_back(&next, "error=cerrado");
    assert_eq!(site.login_codes.sent().len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_site_sends_again_once_its_window_rolls_over(pool: PgPool) {
    let site = Site::new(&pool);
    record_sends(
        &pool,
        1_000,
        "otra{n}@example.test",
        "198.51.{n}.1",
        "2 hours",
    )
    .await;
    let closed = Ask::for_code("ana@example.test").send(&site).await;

    let_time_pass(&pool, "22 hours").await;
    let open = Ask::for_code("ana@example.test").send(&site).await;

    assert_sent_back(&closed, "error=cerrado");
    assert_code_was_sent(&open);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_exactly_the_records_of_codes_sent_more_than_24_hours_ago(
    pool: PgPool,
) {
    for (address, ago) in [
        ("old@example.test", "25 hours"),
        ("a-day@example.test", "24 hours"),
        ("almost@example.test", "24 hours -1 minute"),
        ("fresh@example.test", "0 hours"),
    ] {
        sqlx::query(
            "INSERT INTO sent_login_codes (address, client, sent_at)
             VALUES ($1, '203.0.113.7', now() - $2::interval)",
        )
        .bind(address)
        .bind(ago)
        .execute(&pool)
        .await
        .unwrap();
    }

    api::clean_up(&pool).await.unwrap();

    let left: Vec<String> =
        sqlx::query_scalar("SELECT address FROM sent_login_codes ORDER BY sent_at")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(left, ["almost@example.test", "fresh@example.test"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_leaves_the_login_attempt_whose_code_was_sent(pool: PgPool) {
    let site = Site::new(&pool);
    let sent = Ask::for_code("ana@example.test").send(&site).await;

    api::clean_up(&pool).await.unwrap();

    let read = attempt(&site, Some(&login_cookie(&sent))).await;
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM sent_login_codes").await,
        1
    );
}

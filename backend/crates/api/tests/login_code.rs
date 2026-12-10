//! Logging in with a **Login code**, on a freshly migrated Postgres per test: the route that
//! checks the code a person typed, and what the browser's login attempt reads as meanwhile.
//!
//! A test reads the code its app sent from the `Recording` sender, never from a log. Time
//! moves by rewriting when the code expires; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;

use common::{NODE_PEER, Site, TestResponse, from_the_site, logged_in_member};

const SEND: &str = "/api/v1/login/codes";
const CHECK: &str = "/api/v1/login/attempt/code";
const ATTEMPT: &str = "/api/v1/login/attempt";
const ME: &str = "/api/v1/me";

const FORM: &str = "application/x-www-form-urlencoded";

/// A code nobody was sent: the tests that type it check first that it is not the right one.
const WRONG: &str = "000000";

/// One browser in the middle of logging in: the cookie it was handed and the code it was sent.
struct Asked {
    /// The `Cookie` header the browser sends: its login cookie.
    cookie: String,
    /// The 6 digits that were sent to the address.
    code: String,
}

impl Asked {
    /// A code that is not the one this browser was sent.
    fn wrong_code(&self) -> &'static str {
        if self.code == WRONG { "000001" } else { WRONG }
    }
}

/// A browser with no cookies asks for a code for `email` (lowercase, as it is stored).
async fn ask_for_code(site: &Site, email: &str) -> Asked {
    let request = from_the_site(Method::POST, SEND)
        .header(header::CONTENT_TYPE, FORM)
        .body(Body::from(format!("email={}", email.replace('@', "%40"))))
        .unwrap();
    let response = site.send_from(NODE_PEER, request).await;
    assert_eq!(response.header(header::LOCATION), "/entrar/codigo");
    let set_cookie = response.header(header::SET_COOKIE);
    let pair = set_cookie.split(';').next().unwrap();
    assert!(pair.starts_with("__Host-login="), "{set_cookie}");
    Asked {
        cookie: pair.to_owned(),
        code: site.login_codes.last_code_sent_to(email).unwrap(),
    }
}

/// The browser whose cookies are `cookie` posts the form with `code` typed in it.
async fn type_code(site: &Site, cookie: Option<&str>, code: &str) -> TestResponse {
    let mut request = from_the_site(Method::POST, CHECK).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let body = Body::from(format!("code={code}"));
    site.send_from(NODE_PEER, request.body(body).unwrap()).await
}

async fn get(site: &Site, uri: &str, cookie: &str) -> TestResponse {
    let request = from_the_site(Method::GET, uri)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    site.send_from(NODE_PEER, request).await
}

/// The cookies `response` set, each as `name=value; attributes`.
fn set_cookies(response: &TestResponse) -> Vec<&str> {
    let values = response.headers.get_all(header::SET_COOKIE);
    values.iter().map(|value| value.to_str().unwrap()).collect()
}

/// The browser is sent home with a session cookie and without its login cookie, and answers
/// the `Cookie` header it sends from then on.
fn assert_logged_in(response: &TestResponse) -> String {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
    let cookies = set_cookies(response);
    let [session, login] = cookies.as_slice() else {
        panic!("expected the session cookie and the cleared login cookie: {cookies:?}");
    };
    assert_eq!(
        *login,
        "__Host-login=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0"
    );
    let (pair, attributes) = session.split_once("; ").unwrap();
    assert_eq!(pair.strip_prefix("__Host-session=").unwrap().len(), 64);
    // 90 days.
    assert_eq!(
        attributes,
        "HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=7776000"
    );
    pair.to_owned()
}

/// The browser is sent back to the code page with `outcome`, and is handed no cookie.
fn assert_refused(response: &TestResponse, outcome: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response.header(header::LOCATION),
        format!("/entrar/codigo?error={outcome}")
    );
    assert!(set_cookies(response).is_empty());
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// Lets `interval` (Postgres syntax) pass for every code that was sent. Nothing sleeps.
async fn let_time_pass(pool: &PgPool, interval: &str) {
    sqlx::query("UPDATE login_attempts SET code_expires_at = code_expires_at - $1::interval")
        .bind(interval)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_returning_member_who_types_their_code_is_logged_in_and_lands_on_the_home_page(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    let session = assert_logged_in(&response);
    let me = get(&site, ME, &session).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["username"], "Vecina");
    assert_eq!(me.body["email"], "vecina@example.test");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_returning_member_gets_a_fresh_session_and_no_pending_login(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    let session = assert_logged_in(&response);
    assert_ne!(session, vecina.cookie);
    // The helper's session and this one: logging in on one device leaves the other logged in.
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 2);
    assert_eq!(get(&site, ME, &vecina.cookie).await.status, StatusCode::OK);
    // Asserted on the table: the attempt is deleted, so nothing is left to become a Pending
    // login.
    assert_eq!(count(&pool, "SELECT count(*) FROM login_attempts").await, 0);
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(read.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_typed_with_spaces_around_it_is_accepted(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;

    let typed = format!("+{}+", asked.code);
    let response = type_code(&site, Some(&asked.cookie), &typed).await;

    assert_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_is_accepted_once(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    type_code(&site, Some(&asked.cookie), &asked.code).await;

    let second_use = type_code(&site, Some(&asked.cookie), &asked.code).await;

    // The attempt went with the first use, so this browser no longer has one.
    assert_refused(&second_use, "navegador");
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_wrong_code_is_refused_and_takes_one_of_the_5_tries(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;

    let response = type_code(&site, Some(&asked.cookie), asked.wrong_code()).await;

    assert_refused(&response, "incorrecto");
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(
        read.body,
        json!({ "email": "vecina@example.test", "triesLeft": 4, "codeCanBeTried": true })
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_right_code_is_accepted_after_4_wrong_ones(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    for _ in 0..4 {
        let wrong = type_code(&site, Some(&asked.cookie), asked.wrong_code()).await;
        assert_refused(&wrong, "incorrecto");
    }
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(read.body["triesLeft"], 1);

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    assert_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_sixth_try_is_refused_even_with_the_right_code(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    for _ in 0..4 {
        type_code(&site, Some(&asked.cookie), asked.wrong_code()).await;
    }

    let fifth = type_code(&site, Some(&asked.cookie), asked.wrong_code()).await;
    let sixth = type_code(&site, Some(&asked.cookie), &asked.code).await;

    assert_refused(&fifth, "caducado");
    assert_refused(&sixth, "caducado");
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(
        read.body,
        json!({ "email": "vecina@example.test", "triesLeft": 0, "codeCanBeTried": false })
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_is_accepted_just_before_its_10_minutes_pass(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    let_time_pass(&pool, "9 minutes 50 seconds").await;

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    assert_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_expired_code_is_refused_and_its_attempt_still_says_whose_it_was(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    let_time_pass(&pool, "10 minutes").await;

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    assert_refused(&response, "caducado");
    // The page can still name the address and offer another code.
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(
        read.body,
        json!({ "email": "vecina@example.test", "triesLeft": 5, "codeCanBeTried": false })
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_typed_without_its_browsers_cookie_is_refused_and_takes_no_try(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    let forged = format!("__Host-login={}", "ab".repeat(32));

    let without_cookie = type_code(&site, None, &asked.code).await;
    let with_a_forged_one = type_code(&site, Some(&forged), &asked.code).await;
    let with_the_session = type_code(&site, Some(&vecina.cookie), &asked.code).await;

    for response in [&without_cookie, &with_a_forged_one, &with_the_session] {
        assert_refused(response, "navegador");
    }
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(read.body["triesLeft"], 5);
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_typed_in_another_browser_spends_only_that_browsers_tries(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let first = ask_for_code(&site, &vecina.email).await;
    // The one-a-minute cap on the address: the stranger asks a minute later.
    sqlx::query("UPDATE sent_login_codes SET sent_at = sent_at - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();
    let stranger = ask_for_code(&site, &vecina.email).await;

    // The stranger's own code is another one, except once in a million runs.
    if first.code != stranger.code {
        let response = type_code(&site, Some(&stranger.cookie), &first.code).await;
        assert_refused(&response, "incorrecto");
    }
    for _ in 0..5 {
        type_code(&site, Some(&stranger.cookie), stranger.wrong_code()).await;
    }

    let read = get(&site, ATTEMPT, &first.cookie).await;
    assert_eq!(read.body["triesLeft"], 5);
    let response = type_code(&site, Some(&first.cookie), &first.code).await;
    assert_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_is_not_6_digits_is_refused_and_takes_no_try(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;

    for typed in ["", "12345", "1234567", "12345a", "123+456"] {
        let response = type_code(&site, Some(&asked.cookie), typed).await;

        assert_refused(&response, "formato");
    }
    let read = get(&site, ATTEMPT, &asked.cookie).await;
    assert_eq!(read.body["triesLeft"], 5);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_without_the_code_is_answered_like_one_that_is_not_6_digits(pool: PgPool) {
    let site = Site::new(&pool);
    let asked = ask_for_code(&site, "ana@example.test").await;
    let request = from_the_site(Method::POST, CHECK)
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &asked.cookie)
        .body(Body::empty())
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_refused(&response, "formato");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_right_code_for_an_address_with_no_member_starts_no_session(pool: PgPool) {
    let site = Site::new(&pool);
    let asked = ask_for_code(&site, "nadie@example.test").await;

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/entrar/nombre");
    assert!(set_cookies(&response).is_empty());
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_wrong_code_answers_the_same_for_a_members_address_and_an_unknown_one(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    for email in [vecina.email.as_str(), "nadie@example.test"] {
        let asked = ask_for_code(&site, email).await;

        let response = type_code(&site, Some(&asked.cookie), asked.wrong_code()).await;

        assert_refused(&response, "incorrecto");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_form_is_a_bad_request(pool: PgPool) {
    let site = Site::new(&pool);
    let asked = ask_for_code(&site, "ana@example.test").await;
    let request = from_the_site(Method::POST, CHECK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &asked.cookie)
        .body(Body::from(format!(r#"{{"code":"{}"}}"#, asked.code)))
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        response.header(header::CONTENT_TYPE),
        "application/problem+json"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn typing_a_code_refuses_get(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;

    let uri = format!("{CHECK}?code={}", asked.code);
    let response = get(&site, &uri, &asked.cookie).await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_code_typed_on_another_site_logs_nobody_in(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "vecina").await;
    let asked = ask_for_code(&site, &vecina.email).await;
    let request = Request::post(CHECK)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &asked.cookie)
        .body(Body::from(format!("code={}", asked.code)))
        .unwrap();

    let response = site.send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_seeded_member_vecina_logs_in_with_the_code_sent_to_her_address(pool: PgPool) {
    let site = Site::new(&pool);
    let asked = ask_for_code(&site, "vecina@example.test").await;

    let response = type_code(&site, Some(&asked.cookie), &asked.code).await;

    let session = assert_logged_in(&response);
    let me = get(&site, ME, &session).await;
    assert_eq!(me.body["username"], "vecina");
    assert_eq!(me.body["email"], "vecina@example.test");
    // The seed is SQL, so it writes the consent version as a number: this is what holds it to
    // the version in force.
    assert_eq!(me.body["consentIsCurrent"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn seeding_twice_leaves_one_member_vecina_with_one_login(pool: PgPool) {
    const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let members: Vec<(String, String)> = sqlx::query_as("SELECT id::text, username FROM members")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        members,
        [(
            "019af5a0-6c00-7000-8000-0000000000a1".to_owned(),
            "vecina".to_owned()
        )]
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM logins").await, 1);
}

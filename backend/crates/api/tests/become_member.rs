//! Becoming a **Member** at first login, on a freshly migrated Postgres per test: the route
//! that turns a **Pending login** into a Member, "Cancelar", and the cleanup of the login
//! attempts and Pending logins that expired.
//!
//! A test takes its Pending login from `common::pending_login`, so none walks through asking
//! for a **Login code** and typing it; that step is in `tests/login_code.rs`. Time moves by
//! rewriting the row's timestamps; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::CONSENT_VERSION;
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;

use common::{
    NODE_PEER, Site, TestResponse, from_the_site, let_login_attempts_age, logged_in_member,
    pending_login, send,
};

const BECOME_MEMBER: &str = "/api/v1/members";
const CANCEL: &str = "/api/v1/login/attempt/cancel";
const ATTEMPT: &str = "/api/v1/login/attempt";
const ME: &str = "/api/v1/me";

const FORM: &str = "application/x-www-form-urlencoded";

/// Both boxes ticked, as a browser posts them.
const BOTH_BOXES: &str = "&is_15_or_older=on&accepts_privacy_notice=on";

/// The browser whose cookies are `cookie` posts the form of the **Username** page with
/// `body`.
async fn submit(pool: &PgPool, cookie: Option<&str>, body: String) -> TestResponse {
    let mut request = from_the_site(Method::POST, BECOME_MEMBER).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let request = request.body(Body::from(body)).unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// The browser posts the form with `username` (percent-encoded, as a browser sends it) typed
/// and both boxes ticked.
async fn pick(pool: &PgPool, cookie: &str, username: &str) -> TestResponse {
    submit(
        pool,
        Some(cookie),
        format!("username={username}{BOTH_BOXES}"),
    )
    .await
}

/// The cookies `response` set, each as `name=value; attributes`.
fn set_cookies(response: &TestResponse) -> Vec<&str> {
    let values = response.headers.get_all(header::SET_COOKIE);
    values.iter().map(|value| value.to_str().unwrap()).collect()
}

/// The browser is sent to `location` with a session cookie and without its login cookie, and
/// answers the `Cookie` header it sends from then on.
fn assert_logged_in(response: &TestResponse, location: &str) -> String {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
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

/// The browser is sent to `location` and handed no cookie.
fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
    assert!(set_cookies(response).is_empty());
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// Nobody became a **Member** and the **Pending login** is still held.
async fn assert_nobody_became_a_member(pool: &PgPool) {
    assert_eq!(count(pool, "SELECT count(*) FROM members").await, 0);
    assert_eq!(count(pool, "SELECT count(*) FROM logins").await, 0);
    assert_eq!(count(pool, "SELECT count(*) FROM sessions").await, 0);
    assert_eq!(count(pool, "SELECT count(*) FROM login_attempts").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_with_a_pending_login_has_no_session(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let me = send(&pool, Method::GET, ME, Some(&cookie)).await;
    let attempt = send(&pool, Method::GET, ATTEMPT, Some(&cookie)).await;

    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(attempt.body["email"], "ana@example.test");
    assert_eq!(attempt.body["pendingLogin"], "live");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_who_picks_a_username_and_ticks_both_boxes_becomes_a_member_and_is_logged_in(
    pool: PgPool,
) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "Ana_Mar%C3%ADa").await;

    let session = assert_logged_in(&response, "/?aviso=bienvenida");
    let me = send(&pool, Method::GET, ME, Some(&session)).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["username"], "Ana_María");
    assert_eq!(me.body["email"], "ana@example.test");
    assert_eq!(me.body["consentIsCurrent"], json!(true));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn becoming_a_member_records_the_consent_and_its_version(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    pick(&pool, &cookie, "ana").await;

    let (consent_version, consented_just_now): (i64, bool) = sqlx::query_as(
        "SELECT consent_version, consented_at > now() - interval '1 minute' FROM members",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(consent_version, i64::from(CONSENT_VERSION));
    assert!(consented_just_now);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn becoming_a_member_deletes_the_pending_login_and_no_other(pool: PgPool) {
    let ana = pending_login(&pool, "ana@example.test").await;
    let luis = pending_login(&pool, "luis@example.test").await;

    pick(&pool, &ana, "ana").await;

    let gone = send(&pool, Method::GET, ATTEMPT, Some(&ana)).await;
    let kept = send(&pool, Method::GET, ATTEMPT, Some(&luis)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(kept.body["pendingLogin"], "live");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_pending_login_makes_a_member_once(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;
    pick(&pool, &cookie, "ana").await;

    let again = pick(&pool, &cookie, "otra_ana").await;

    assert_sent_to(&again, "/entrar?error=caducado");
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_becomes_a_member_without_the_box_that_declares_they_are_15_or_older(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let body = "username=ana&accepts_privacy_notice=on".to_owned();
    let response = submit(&pool, Some(&cookie), body).await;

    assert_sent_to(&response, "/entrar/nombre?error=casillas&nombre=ana");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_becomes_a_member_without_the_box_that_accepts_the_privacy_notice(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let body = "username=ana&is_15_or_older=on".to_owned();
    let response = submit(&pool, Some(&cookie), body).await;

    assert_sent_to(&response, "/entrar/nombre?error=casillas&nombre=ana");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_shorter_than_3_characters_is_refused_naming_the_rule(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "an").await;

    assert_sent_to(&response, "/entrar/nombre?error=corto&nombre=an");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_without_the_username_is_answered_like_one_that_is_too_short(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let body = "is_15_or_older=on&accepts_privacy_notice=on".to_owned();
    let response = submit(&pool, Some(&cookie), body).await;

    assert_sent_to(&response, "/entrar/nombre?error=corto&nombre=");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_longer_than_20_characters_is_refused_naming_the_rule(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "ana_de_las_montanas_x").await;

    assert_sent_to(
        &response,
        "/entrar/nombre?error=largo&nombre=ana_de_las_montanas_x",
    );
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_with_a_space_is_refused_naming_the_rule_and_travels_back_encoded(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "Ana+Mar%C3%ADa").await;

    assert_sent_to(
        &response,
        "/entrar/nombre?error=espacios&nombre=Ana%20Mar%C3%ADa",
    );
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_with_a_character_outside_the_alphabet_is_refused_naming_the_rule(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "ana-luisa").await;

    assert_sent_to(
        &response,
        "/entrar/nombre?error=caracteres&nombre=ana-luisa",
    );
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_that_does_not_start_with_a_letter_is_refused_naming_the_rule(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "9ana").await;

    assert_sent_to(&response, "/entrar/nombre?error=inicio&nombre=9ana");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_that_ends_with_an_underscore_is_refused_naming_the_rule(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "ana_").await;

    assert_sent_to(&response, "/entrar/nombre?error=final&nombre=ana_");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_that_differs_from_a_members_only_in_capitals_and_accents_is_not_available(
    pool: PgPool,
) {
    logged_in_member(&pool, "José").await;
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "JOSE").await;

    assert_sent_to(&response, "/entrar/nombre?error=ocupado&nombre=JOSE");
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM login_attempts").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_username_of_a_member_who_left_the_site_is_not_available(pool: PgPool) {
    sqlx::query("INSERT INTO retired_usernames (username_folded) VALUES ('pena')")
        .execute(&pool)
        .await
        .unwrap();
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "Pe%C3%B1a").await;

    assert_sent_to(&response, "/entrar/nombre?error=ocupado&nombre=Pe%C3%B1a");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reserved_username_is_not_available(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "Admin").await;

    assert_sent_to(&response, "/entrar/nombre?error=ocupado&nombre=Admin");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_offensive_username_is_not_available(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let response = pick(&pool, &cookie, "ana_idiota").await;

    assert_sent_to(&response, "/entrar/nombre?error=ocupado&nombre=ana_idiota");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_browser_with_no_login_cookie_cannot_become_a_member(pool: PgPool) {
    let response = submit(&pool, None, format!("username=ana{BOTH_BOXES}")).await;

    assert_sent_to(&response, "/entrar?error=caducado");
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_attempt_whose_code_was_not_verified_cannot_become_a_member(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;
    sqlx::query("UPDATE login_attempts SET verified_at = NULL, hold_expires_at = NULL")
        .execute(&pool)
        .await
        .unwrap();

    let response = pick(&pool, &cookie, "ana").await;

    assert_sent_to(&response, "/entrar?error=caducado");
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_pending_login_still_works_just_before_its_hour_has_passed(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;
    let_login_attempts_age(&pool, "59 minutes").await;

    let response = pick(&pool, &cookie, "ana").await;

    assert_logged_in(&response, "/?aviso=bienvenida");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_pending_login_older_than_an_hour_no_longer_works(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;
    let_login_attempts_age(&pool, "1 hour").await;

    let response = pick(&pool, &cookie, "ana").await;

    assert_sent_to(&response, "/entrar?error=caducado");
    assert_nobody_became_a_member(&pool).await;
    let attempt = send(&pool, Method::GET, ATTEMPT, Some(&cookie)).await;
    assert_eq!(attempt.body["pendingLogin"], "expired");
    assert_eq!(attempt.body["codeCanBeTried"], json!(false));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn of_two_pending_logins_for_one_address_the_second_is_logged_in_as_the_firsts_member(
    pool: PgPool,
) {
    let first = pending_login(&pool, "ana@example.test").await;
    let second = pending_login(&pool, "ana@example.test").await;
    pick(&pool, &first, "Ana").await;

    let response = pick(&pool, &second, "otro_nombre").await;

    let session = assert_logged_in(&response, "/?aviso=existente");
    let me = send(&pool, Method::GET, ME, Some(&session)).await;
    assert_eq!(me.body["username"], "Ana");
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 2);
    assert_eq!(count(&pool, "SELECT count(*) FROM login_attempts").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_second_browser_is_logged_in_whatever_it_typed_and_ticked(pool: PgPool) {
    let first = pending_login(&pool, "ana@example.test").await;
    let second = pending_login(&pool, "ana@example.test").await;
    pick(&pool, &first, "Ana").await;

    let response = submit(&pool, Some(&second), "username=no+vale".to_owned()).await;

    assert_logged_in(&response, "/?aviso=existente");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn cancelar_deletes_the_pending_login_and_makes_the_browser_forget_its_cookie(pool: PgPool) {
    let ana = pending_login(&pool, "ana@example.test").await;
    let luis = pending_login(&pool, "luis@example.test").await;

    let response = send(&pool, Method::POST, CANCEL, Some(&ana)).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
    assert_eq!(
        response.header(header::SET_COOKIE),
        "__Host-login=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0"
    );
    let left: Vec<String> = sqlx::query_scalar("SELECT address FROM login_attempts")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, ["luis@example.test"]);
    let after = pick(&pool, &ana, "ana").await;
    assert_sent_to(&after, "/entrar?error=caducado");
    let kept = send(&pool, Method::GET, ATTEMPT, Some(&luis)).await;
    assert_eq!(kept.body["pendingLogin"], "live");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn cancelar_answers_the_same_for_a_browser_with_no_pending_login(pool: PgPool) {
    let response = send(&pool, Method::POST, CANCEL, None).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn becoming_a_member_and_cancelling_refuse_get(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;

    let becoming = send(&pool, Method::GET, BECOME_MEMBER, Some(&cookie)).await;
    let cancelling = send(&pool, Method::GET, CANCEL, Some(&cookie)).await;

    assert_eq!(becoming.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(cancelling.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_posted_from_another_site_makes_nobody_a_member(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;
    let request = from_the_site(Method::POST, BECOME_MEMBER)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &cookie)
        .body(Body::from(format!("username=ana{BOTH_BOXES}")))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_nobody_became_a_member(&pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_form_is_a_bad_request(pool: PgPool) {
    let cookie = pending_login(&pool, "ana@example.test").await;
    let request = from_the_site(Method::POST, BECOME_MEMBER)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .body(Body::from(r#"{"username":"ana"}"#))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_nobody_became_a_member(&pool).await;
}

/// Stores a login attempt for `address` whose code expires `code_expires_in` from now and,
/// when `hold_expires_in` is given, was verified so that its hold as a **Pending login** ends
/// that long from now (both in Postgres syntax, negative for the past).
async fn insert_attempt(
    pool: &PgPool,
    address: &str,
    code_expires_in: &str,
    hold_expires_in: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO login_attempts
             (token_hash, address, code_hash, tries_left, code_expires_at,
              verified_at, hold_expires_at)
         VALUES (sha256($1::bytea), $1, sha256('code'), 4, now() + $2::interval,
                 now() + $3::interval - interval '1 hour', now() + $3::interval)",
    )
    .bind(address)
    .bind(code_expires_in)
    .bind(hold_expires_in)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_exactly_the_login_attempts_and_pending_logins_that_expired(
    pool: PgPool,
) {
    insert_attempt(&pool, "code-ran-out@example.test", "-1 second", None).await;
    insert_attempt(&pool, "code-still-works@example.test", "1 minute", None).await;
    insert_attempt(
        &pool,
        "held-too-long@example.test",
        "-1 hour",
        Some("-1 second"),
    )
    .await;
    insert_attempt(
        &pool,
        "still-held@example.test",
        "-50 minutes",
        Some("1 minute"),
    )
    .await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    let left: Vec<String> = sqlx::query_scalar("SELECT address FROM login_attempts ORDER BY 1")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        left,
        ["code-still-works@example.test", "still-held@example.test"]
    );
}

//! Accepting a changed **Privacy notice** (ADR 0014), on a freshly migrated Postgres per test:
//! a **Member** whose consent is to an older version is reported as such, and "Aceptar y
//! seguir" records the version in force.
//!
//! No older version exists while `CONSENT_VERSION` is 1, so a test makes a consent an older
//! one by rewriting the row, as the other files move time.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, send};

const ACCEPT: &str = "/api/v1/me/consent";
const ME: &str = "/api/v1/me";

const FORM: &str = "application/x-www-form-urlencoded";

/// What a browser posts when the box is ticked, and when it is not: an unticked checkbox is
/// left out of the form.
const TICKED: &str = "accepts_privacy_notice=on";
const UNTICKED: &str = "";

/// "Aceptar y seguir", pressed in the browser whose cookies are `cookie`, with `body` as what
/// the form holds.
async fn accept(pool: &PgPool, cookie: Option<&str>, body: &'static str) -> TestResponse {
    let mut request = from_the_site(Method::POST, ACCEPT).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let request = request.body(Body::from(body)).unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// The **Member** `username`, logged in, whose consent was given 40 days ago to the version
/// before the one in force: the **Privacy notice** changed since.
async fn member_with_an_older_consent(pool: &PgPool, username: &str) -> LoggedIn {
    let member = logged_in_member(pool, username).await;
    sqlx::query(
        "UPDATE members
         SET consent_version = $2, consented_at = consented_at - interval '40 days'
         WHERE id = $1",
    )
    .bind(member.member.id().as_uuid())
    .bind(i64::from(api::CONSENT_VERSION) - 1)
    .execute(pool)
    .await
    .unwrap();
    member
}

/// The consent stored for the **Member** `username`: its version, and when it was given.
async fn consent(pool: &PgPool, username: &str) -> (i64, OffsetDateTime) {
    sqlx::query_as("SELECT consent_version, consented_at FROM members WHERE username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn consent_is_current(pool: &PgPool, cookie: &str) -> bool {
    let me = send(pool, Method::GET, ME, Some(cookie)).await;
    assert_eq!(me.status, StatusCode::OK);
    me.body["consentIsCurrent"].as_bool().unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_records_the_version_in_force_and_the_member_is_no_longer_asked(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    assert!(!consent_is_current(&pool, &jose.cookie).await);

    let response = accept(&pool, Some(&jose.cookie), TICKED).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
    assert!(response.headers.get(header::SET_COOKIE).is_none());
    assert!(consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_records_the_moment_in_place_of_the_earlier_consent(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    let before = OffsetDateTime::now_utc();

    accept(&pool, Some(&jose.cookie), TICKED).await;

    // Asserted on the row: the Operator shows this record if asked (spec #120, story 58).
    let (version, consented_at) = consent(&pool, "José").await;
    assert_eq!(version, i64::from(api::CONSENT_VERSION));
    // Postgres keeps microseconds, so the stored moment can read a fraction earlier.
    assert!(consented_at >= before - time::Duration::milliseconds(1));
    assert!(consented_at <= OffsetDateTime::now_utc());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_refuses_an_unticked_box(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    let stored = consent(&pool, "José").await;

    let response = accept(&pool, Some(&jose.cookie), UNTICKED).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(
        response.header(header::LOCATION),
        "/privacidad/aceptar?error=casilla"
    );
    assert_eq!(consent(&pool, "José").await, stored);
    assert!(!consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_form_field_other_than_the_box_does_not_accept(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;

    let response = accept(&pool, Some(&jose.cookie), "is_15_or_older=on").await;

    assert_eq!(
        response.header(header::LOCATION),
        "/privacidad/aceptar?error=casilla"
    );
    assert!(!consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_changes_only_the_consent_of_the_member_who_accepts(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    let bea = member_with_an_older_consent(&pool, "bea").await;
    let stored = consent(&pool, "bea").await;

    accept(&pool, Some(&jose.cookie), TICKED).await;

    assert_eq!(consent(&pool, "bea").await, stored);
    assert!(!consent_is_current(&pool, &bea.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_whose_consent_is_current_keeps_the_date_they_consented(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let stored = consent(&pool, "José").await;

    let response = accept(&pool, Some(&jose.cookie), TICKED).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
    assert_eq!(consent(&pool, "José").await, stored);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_with_nobody_logged_in_changes_nothing_and_goes_to_the_login_page(pool: PgPool) {
    member_with_an_older_consent(&pool, "José").await;
    let stored = consent(&pool, "José").await;
    let forged = format!("{}={}", api::SESSION_COOKIE, "ab".repeat(32));

    for cookie in [None, Some(forged.as_str())] {
        let response = accept(&pool, cookie, TICKED).await;

        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(response.header(header::LOCATION), "/entrar");
    }
    assert_eq!(consent(&pool, "José").await, stored);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_refuses_get(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;

    let response = send(&pool, Method::GET, ACCEPT, Some(&jose.cookie)).await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(!consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_from_another_site_is_refused(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    let request = axum::http::Request::builder()
        .method(Method::POST)
        .uri(ACCEPT)
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from(TICKED))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert!(!consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_does_not_accept_can_still_leave_the_site(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;

    let response = send(&pool, Method::POST, "/api/v1/me/leave", Some(&jose.cookie)).await;

    assert_eq!(response.header(header::LOCATION), "/?aviso=despedida");
    let members: i64 = sqlx::query_scalar("SELECT count(*) FROM members")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(members, 0);
}

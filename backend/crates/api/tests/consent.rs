//! Accepting a changed **Privacy notice** (ADR 0014), on a freshly migrated Postgres per test:
//! a **Member** whose consent is to an older version is reported as such, and "Aceptar y
//! seguir" records the version in force.
//!
//! A test makes a consent an older one by rewriting the row, as the other files move time,
//! so the tests hold for whichever version is in force.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use common::{
    LoggedIn, leave_the_site_as, let_consent_of_age, logged_in_member, press,
    press_from_another_site, read,
};

const ACCEPT: &str = "/api/v1/me/consent";
const ME: &str = "/api/v1/me";

/// What a browser posts when the box is ticked, and when it is not: an unticked checkbox is
/// left out of the form.
const TICKED: &str = "accepts_privacy_notice=on";
const UNTICKED: &str = "";

/// The **Member** `username`, logged in, whose consent was given 40 days ago to the version
/// before the one in force: the **Privacy notice** changed since.
async fn member_with_an_older_consent(pool: &PgPool, username: &str) -> LoggedIn {
    let member = logged_in_member(pool, username).await;
    sqlx::query("UPDATE members SET consent_version = $2 WHERE id = $1")
        .bind(member.member.id().as_uuid())
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .execute(pool)
        .await
        .unwrap();
    let_consent_of_age(pool, &member, Duration::days(40)).await;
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
    let me = read(pool, ME, Some(cookie)).await;
    assert_eq!(me.status, StatusCode::OK);
    me.body["consentIsCurrent"].as_bool().unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_records_the_version_in_force_and_the_member_is_no_longer_asked(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    assert!(!consent_is_current(&pool, &jose.cookie).await);

    let response = press(&pool, ACCEPT, TICKED, Some(&jose.cookie)).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
    assert!(response.headers.get(header::SET_COOKIE).is_none());
    assert!(consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_records_the_moment_in_place_of_the_earlier_consent(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;
    let before = OffsetDateTime::now_utc();

    press(&pool, ACCEPT, TICKED, Some(&jose.cookie)).await;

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

    let response = press(&pool, ACCEPT, UNTICKED, Some(&jose.cookie)).await;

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

    let response = press(&pool, ACCEPT, "is_15_or_older=on", Some(&jose.cookie)).await;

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

    press(&pool, ACCEPT, TICKED, Some(&jose.cookie)).await;

    assert_eq!(consent(&pool, "bea").await, stored);
    assert!(!consent_is_current(&pool, &bea.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_whose_consent_is_current_keeps_the_date_they_consented(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let stored = consent(&pool, "José").await;

    let response = press(&pool, ACCEPT, TICKED, Some(&jose.cookie)).await;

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
        let response = press(&pool, ACCEPT, TICKED, cookie).await;

        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(response.header(header::LOCATION), "/entrar");
    }
    assert_eq!(consent(&pool, "José").await, stored);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_refuses_get(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;

    let response = read(&pool, ACCEPT, Some(&jose.cookie)).await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(!consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn accepting_from_another_site_is_refused(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;

    let response = press_from_another_site(&pool, ACCEPT, TICKED, Some(&jose.cookie)).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert!(!consent_is_current(&pool, &jose.cookie).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_does_not_accept_can_still_leave_the_site(pool: PgPool) {
    let jose = member_with_an_older_consent(&pool, "José").await;

    let response = leave_the_site_as(&pool, &jose).await;

    assert_eq!(response.header(header::LOCATION), "/?aviso=despedida");
    let members: i64 = sqlx::query_scalar("SELECT count(*) FROM members")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(members, 0);
}

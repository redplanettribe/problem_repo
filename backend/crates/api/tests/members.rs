//! The Members feature, on a freshly migrated Postgres per test: first the rules the schema
//! itself holds, which speak SQL, then the endpoints and the cleanup, which drive the router
//! with a Member the shared helper has already logged in.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use common::{
    TestResponse, date_sessions_of, let_sessions_age, log_in, logged_in_member, read, send,
};

const ANA: &str = "019af5a0-6c00-7000-8000-00000000000a";
const BEA: &str = "019af5a0-6c00-7000-8000-00000000000b";
const NOBODY: &str = "019af5a0-6c00-7000-8000-0000000000ff";

/// As long as a SHA-256 hash, which is all the schema asks of a token hash.
const TOKEN_HASH: [u8; 32] = [1; 32];

const NOT_NULL_VIOLATION: &str = "23502";

type Outcome = Result<PgQueryResult, sqlx::Error>;

async fn execute(pool: &PgPool, sql: &'static str) -> Outcome {
    sqlx::query(sql).execute(pool).await
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

fn violated(result: Outcome) -> String {
    let error = result.expect_err("the schema accepted the row");
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .unwrap_or_else(|| panic!("not a constraint violation: {error}"))
        .to_owned()
}

async fn insert_member(pool: &PgPool, id: &str, username: &str, folded: &str) -> Outcome {
    sqlx::query(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ($1::uuid, $2, $3, '2026-12-01 10:00:00Z', 1)",
    )
    .bind(id)
    .bind(username)
    .bind(folded)
    .execute(pool)
    .await
}

async fn insert_login(pool: &PgPool, member_id: &str, issuer: &str, subject: &str) -> Outcome {
    sqlx::query("INSERT INTO logins (member_id, issuer, subject) VALUES ($1::uuid, $2, $3)")
        .bind(member_id)
        .bind(issuer)
        .bind(subject)
        .execute(pool)
        .await
}

async fn insert_session(pool: &PgPool, member_id: Option<&str>, token_hash: &[u8]) -> Outcome {
    sqlx::query(
        "INSERT INTO sessions (token_hash, member_id, created_at, last_seen_at)
         VALUES ($1, $2::uuid, '2026-12-01 10:00:00Z', '2026-12-01 10:00:00Z')",
    )
    .bind(token_hash)
    .bind(member_id)
    .execute(pool)
    .await
}

async fn delete_member(pool: &PgPool, id: &str) -> Outcome {
    sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(id)
        .execute(pool)
        .await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_members_whose_usernames_share_a_folded_form_cannot_both_exist(pool: PgPool) {
    insert_member(&pool, ANA, "José", "jose").await.unwrap();

    let second = insert_member(&pool, BEA, "jose", "jose").await;

    assert_eq!(violated(second), "members_username_folded_key");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn members_whose_usernames_fold_differently_can_both_exist(pool: PgPool) {
    insert_member(&pool, ANA, "José", "jose").await.unwrap();
    insert_member(&pool, BEA, "Josefa", "josefa").await.unwrap();

    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_logins_cannot_share_an_issuer_and_subject(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_member(&pool, BEA, "bea", "bea").await.unwrap();
    insert_login(&pool, ANA, "email", "ana@example.test")
        .await
        .unwrap();

    let second = insert_login(&pool, BEA, "email", "ana@example.test").await;

    assert_eq!(violated(second), "logins_pkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_subject_under_another_issuer_is_another_login(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_login(&pool, ANA, "email", "ana@example.test")
        .await
        .unwrap();
    insert_login(
        &pool,
        ANA,
        "https://accounts.google.com",
        "ana@example.test",
    )
    .await
    .unwrap();

    assert_eq!(count(&pool, "SELECT count(*) FROM logins").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_cannot_point_at_a_missing_member(pool: PgPool) {
    let login = insert_login(&pool, NOBODY, "email", "nobody@example.test").await;

    assert_eq!(violated(login), "logins_member_id_fkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_cannot_point_at_a_missing_member(pool: PgPool) {
    let session = insert_session(&pool, Some(NOBODY), &TOKEN_HASH).await;

    assert_eq!(violated(session), "sessions_member_id_fkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_cannot_point_at_no_member(pool: PgPool) {
    let session = insert_session(&pool, None, &TOKEN_HASH).await;

    let error = session.unwrap_err();
    let code = error.as_database_error().and_then(|error| error.code());
    assert_eq!(code.as_deref(), Some(NOT_NULL_VIOLATION), "{error}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_still_has_a_login_cannot_be_deleted(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_login(&pool, ANA, "email", "ana@example.test")
        .await
        .unwrap();

    let deleted = delete_member(&pool, ANA).await;

    assert_eq!(violated(deleted), "logins_member_id_fkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_still_has_a_session_cannot_be_deleted(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_session(&pool, Some(ANA), &TOKEN_HASH).await.unwrap();

    let deleted = delete_member(&pool, ANA).await;

    assert_eq!(violated(deleted), "sessions_member_id_fkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_sessions_cannot_share_a_token_hash(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_session(&pool, Some(ANA), &TOKEN_HASH).await.unwrap();

    let second = insert_session(&pool, Some(ANA), &TOKEN_HASH).await;

    assert_eq!(violated(second), "sessions_pkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_s_token_hash_is_as_long_as_a_sha_256_hash(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();

    let session = insert_session(&pool, Some(ANA), &TOKEN_HASH[..31]).await;

    assert_eq!(violated(session), "sessions_token_hash_is_sha256");
}

const VERIFIED_AT: &str = "2026-12-01 10:01:00Z";
const HOLD_EXPIRES_AT: &str = "2026-12-01 11:01:00Z";

async fn insert_login_attempt(
    pool: &PgPool,
    token: &str,
    tries_left: i64,
    verified_at: Option<&str>,
    hold_expires_at: Option<&str>,
) -> Outcome {
    sqlx::query(
        "INSERT INTO login_attempts
             (token_hash, address, code_hash, tries_left, code_expires_at, verified_at,
              hold_expires_at)
         VALUES (sha256($1::bytea), 'ana@example.test', sha256('123456'), $2,
                 '2026-12-01 10:10:00Z', $3::timestamptz, $4::timestamptz)",
    )
    .bind(token.as_bytes())
    .bind(tries_left)
    .bind(verified_at)
    .bind(hold_expires_at)
    .execute(pool)
    .await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_attempt_is_unverified_or_a_pending_login_verified_and_held(pool: PgPool) {
    insert_login_attempt(&pool, "unverified", 5, None, None)
        .await
        .unwrap();
    insert_login_attempt(
        &pool,
        "pending",
        4,
        Some(VERIFIED_AT),
        Some(HOLD_EXPIRES_AT),
    )
    .await
    .unwrap();

    assert_eq!(count(&pool, "SELECT count(*) FROM login_attempts").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_verified_login_attempt_must_say_until_when_it_is_held(pool: PgPool) {
    let attempt = insert_login_attempt(&pool, "token", 5, Some(VERIFIED_AT), None).await;

    assert_eq!(
        violated(attempt),
        "login_attempts_verified_and_held_together"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_attempt_cannot_be_held_before_it_is_verified(pool: PgPool) {
    let attempt = insert_login_attempt(&pool, "token", 5, None, Some(HOLD_EXPIRES_AT)).await;

    assert_eq!(
        violated(attempt),
        "login_attempts_verified_and_held_together"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_attempt_cannot_have_fewer_than_no_tries_left(pool: PgPool) {
    let attempt = insert_login_attempt(&pool, "token", -1, None, None).await;

    assert_eq!(violated(attempt), "login_attempts_tries_left_not_negative");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_sent_login_code_is_its_own_row(pool: PgPool) {
    execute(
        &pool,
        "INSERT INTO sent_login_codes (address, client, sent_at) VALUES
         ('ana@example.test', '203.0.113.7', '2026-12-01 10:00:00Z'),
         ('ana@example.test', '203.0.113.7', '2026-12-01 10:00:00Z')",
    )
    .await
    .unwrap();

    assert_eq!(
        count(&pool, "SELECT count(*) FROM sent_login_codes").await,
        2
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_is_retired_once(pool: PgPool) {
    execute(
        &pool,
        "INSERT INTO retired_usernames (username_folded) VALUES ('jose')",
    )
    .await
    .unwrap();

    let again = execute(
        &pool,
        "INSERT INTO retired_usernames (username_folded) VALUES ('jose')",
    )
    .await;

    assert_eq!(violated(again), "retired_usernames_pkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_retired_username_is_its_folded_form_and_nothing_else(pool: PgPool) {
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_schema = current_schema() AND table_name = 'retired_usernames'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(columns, ["username_folded"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_departure_names_a_member_who_is_gone_and_can_forget_their_id(pool: PgPool) {
    sqlx::query(
        "INSERT INTO departures (member_id, departed_at) VALUES ($1::uuid, '2026-12-01 10:00:00Z')",
    )
    .bind(NOBODY)
    .execute(&pool)
    .await
    .unwrap();

    execute(&pool, "UPDATE departures SET member_id = NULL")
        .await
        .unwrap();

    let forgotten = count(
        &pool,
        "SELECT count(*) FROM departures WHERE member_id IS NULL",
    )
    .await;
    assert_eq!(forgotten, 1);
}

async fn me(pool: &PgPool, cookie: Option<&str>) -> TestResponse {
    read(pool, "/api/v1/me", cookie).await
}

async fn log_out(pool: &PgPool, cookie: Option<&str>) -> TestResponse {
    send(pool, Method::POST, "/api/v1/session/logout", cookie).await
}

fn assert_nobody_is_logged_in(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        response.header(header::CONTENT_TYPE),
        "application/problem+json"
    );
    assert_eq!(
        response.body,
        json!({
            "type": "about:blank",
            "title": "Unauthorized",
            "status": 401,
            "detail": "nobody is logged in",
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn me_answers_the_member_who_is_logged_in(pool: PgPool) {
    let vecina = logged_in_member(&pool, "Vecina").await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.header(header::CONTENT_TYPE), "application/json");
    // The cookie is set once at login and never renewed (ADR 0011).
    assert!(response.headers.get(header::SET_COOKIE).is_none());
    assert_eq!(
        response.body,
        json!({
            "username": "Vecina",
            "usernameFolded": "vecina",
            "email": "vecina@example.test",
            "consentedAt": vecina.member.consented_at().format(&Rfc3339).unwrap(),
            "consentIsCurrent": true,
            "avatarKey": null,
            "avatarSetting": { "refusal": null, "wait": null },
            "solutionCount": 0,
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn me_answers_each_member_as_themselves(pool: PgPool) {
    let ana = logged_in_member(&pool, "ana").await;
    let bea = logged_in_member(&pool, "bea").await;

    assert_eq!(me(&pool, Some(&ana.cookie)).await.body["username"], "ana");
    assert_eq!(me(&pool, Some(&bea.cookie)).await.body["username"], "bea");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn me_carries_the_username_as_typed_and_folded(pool: PgPool) {
    let jose = logged_in_member(&pool, "José_Peña").await;

    let response = me(&pool, Some(&jose.cookie)).await;

    assert_eq!(response.body["username"], "José_Peña");
    assert_eq!(response.body["usernameFolded"], "jose_pena");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn me_answers_401_without_a_session_cookie(pool: PgPool) {
    logged_in_member(&pool, "vecina").await;

    let response = me(&pool, None).await;

    assert_nobody_is_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn me_answers_401_to_a_token_that_is_no_members_session(pool: PgPool) {
    logged_in_member(&pool, "vecina").await;
    let forged = format!("{}={}", api::SESSION_COOKIE, "ab".repeat(32));

    let response = me(&pool, Some(&forged)).await;

    assert_nobody_is_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn me_answers_401_to_a_session_cookie_that_is_not_a_token(pool: PgPool) {
    let malformed = format!("{}=not-a-token", api::SESSION_COOKIE);

    let response = me(&pool, Some(&malformed)).await;

    assert_nobody_is_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_session_cookie_is_read_from_among_the_browsers_other_cookies(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let cookies = format!("theme=dark; {}; __Host-login=abc", vecina.cookie);

    let response = me(&pool, Some(&cookies)).await;

    assert_eq!(response.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_whose_consent_is_to_an_older_privacy_notice_is_reported_as_such(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    sqlx::query("UPDATE members SET consent_version = $1")
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .execute(&pool)
        .await
        .unwrap();

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["consentIsCurrent"], false);
}

#[test]
fn the_session_cookie_lasts_90_days_and_is_kept_from_scripts_other_sites_and_plain_http() {
    let token = api::SessionToken::generate().unwrap();

    let set_cookie = api::session_cookie(&token);

    assert_eq!(
        set_cookie,
        format!(
            "__Host-session={}; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=7776000",
            token.as_text()
        )
    );
    assert_eq!(90 * 24 * 60 * 60, 7_776_000);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_still_works_just_short_of_30_days_idle(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let_sessions_age(&pool, Duration::days(30) - Duration::MINUTE).await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_ends_after_30_days_idle(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let_sessions_age(&pool, Duration::days(30)).await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_nobody_is_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn any_authenticated_request_is_activity_so_the_30_days_count_from_the_last_one(
    pool: PgPool,
) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let_sessions_age(&pool, Duration::days(29)).await;
    me(&pool, Some(&vecina.cookie)).await;
    let_sessions_age(&pool, Duration::days(29)).await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_request_within_the_hour_of_the_last_recorded_activity_writes_nothing(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let_sessions_age(&pool, Duration::minutes(59)).await;
    let last_seen_before = last_seen_at(&pool).await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    // Asserted on the row: the rule is about what is written, which no response shows.
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(last_seen_at(&pool).await, last_seen_before);
}

async fn last_seen_at(pool: &PgPool) -> OffsetDateTime {
    sqlx::query_scalar("SELECT last_seen_at FROM sessions")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_active_session_still_works_just_short_of_90_days_after_login(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    for _ in 0..3 {
        let_sessions_age(&pool, Duration::days(29)).await;
        me(&pool, Some(&vecina.cookie)).await;
    }
    let_sessions_age(&pool, Duration::days(3) - Duration::MINUTE).await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_ends_90_days_after_login_however_active_the_member_is(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    for _ in 0..3 {
        let_sessions_age(&pool, Duration::days(29)).await;
        me(&pool, Some(&vecina.cookie)).await;
    }
    let_sessions_age(&pool, Duration::days(3)).await;

    let response = me(&pool, Some(&vecina.cookie)).await;

    assert_nobody_is_logged_in(&response);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logging_out_clears_the_cookie_and_sends_the_browser_home(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;

    let response = log_out(&pool, Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), "/");
    assert_eq!(
        response.header(header::SET_COOKIE),
        "__Host-session=; HttpOnly; Secure; Path=/; SameSite=Lax; Max-Age=0"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_no_longer_works_after_logging_out(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;

    log_out(&pool, Some(&vecina.cookie)).await;

    assert_nobody_is_logged_in(&me(&pool, Some(&vecina.cookie)).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logging_out_on_one_device_leaves_the_member_logged_in_on_another(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let other_device = log_in(&pool, &vecina.member).await;

    log_out(&pool, Some(&vecina.cookie)).await;

    let response = me(&pool, Some(&other_device)).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["username"], "vecina");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logging_out_leaves_every_other_member_logged_in(pool: PgPool) {
    let ana = logged_in_member(&pool, "ana").await;
    let bea = logged_in_member(&pool, "bea").await;

    log_out(&pool, Some(&ana.cookie)).await;

    assert_eq!(me(&pool, Some(&bea.cookie)).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logging_out_when_nobody_is_logged_in_still_sends_the_browser_home(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;
    let_sessions_age(&pool, Duration::days(30)).await;

    for cookie in [None, Some(vecina.cookie.as_str())] {
        let response = log_out(&pool, cookie).await;

        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(response.header(header::LOCATION), "/");
        assert!(response.header(header::SET_COOKIE).ends_with("Max-Age=0"));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logging_out_refuses_get(pool: PgPool) {
    let vecina = logged_in_member(&pool, "vecina").await;

    let response = read(&pool, "/api/v1/session/logout", Some(&vecina.cookie)).await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(me(&pool, Some(&vecina.cookie)).await.status, StatusCode::OK);
}

/// Logs in a Member whose session started `started_ago` and was last seen `last_seen_ago`,
/// and answers their id.
async fn member_with_session(
    pool: &PgPool,
    username: &str,
    started_ago: Duration,
    last_seen_ago: Duration,
) -> Uuid {
    let member = logged_in_member(pool, username).await;
    date_sessions_of(pool, &member, started_ago, last_seen_ago).await;
    member.member.id().as_uuid()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_exactly_the_sessions_that_have_ended(pool: PgPool) {
    member_with_session(&pool, "idle", Duration::days(40), Duration::days(30)).await;
    member_with_session(&pool, "old", Duration::days(90), Duration::ZERO).await;
    let almost_old = member_with_session(
        &pool,
        "almost_old",
        Duration::days(90) - Duration::MINUTE,
        Duration::ZERO,
    )
    .await;
    let resting = member_with_session(
        &pool,
        "resting",
        Duration::days(40),
        Duration::days(30) - Duration::MINUTE,
    )
    .await;
    let fresh = member_with_session(&pool, "fresh", Duration::ZERO, Duration::ZERO).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    let left: Vec<Uuid> = sqlx::query_scalar("SELECT member_id FROM sessions ORDER BY created_at")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, [almost_old, resting, fresh]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_leaves_the_members_whose_sessions_ended(pool: PgPool) {
    logged_in_member(&pool, "vecina").await;
    let_sessions_age(&pool, Duration::days(90)).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    assert_eq!(count(&pool, "SELECT count(*) FROM sessions").await, 0);
    assert_eq!(count(&pool, "SELECT count(*) FROM members").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM logins").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn seeding_twice_leaves_the_three_sample_members_each_with_one_login(pool: PgPool) {
    const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let members: Vec<(String, String)> =
        sqlx::query_as("SELECT id::text, username FROM members ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let member = |id: &str, username: &str| (id.to_owned(), username.to_owned());
    assert_eq!(
        members,
        [
            member("019af5a0-6c00-7000-8000-0000000000a1", "vecina"),
            member("019af5a0-6c00-7000-8000-0000000000a2", "tendera"),
            member("019af5a0-6c00-7000-8000-0000000000a3", "ciclista"),
        ]
    );
    assert_eq!(count(&pool, "SELECT count(*) FROM logins").await, 3);
}

//! The rules the schema itself holds for Members, asserted on a freshly migrated Postgres per
//! test. No code reads these tables yet, so the tests speak SQL; the endpoint tests of the
//! `members` feature join them here.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;

const ANA: &str = "019af5a0-6c00-7000-8000-00000000000a";
const BEA: &str = "019af5a0-6c00-7000-8000-00000000000b";
const NOBODY: &str = "019af5a0-6c00-7000-8000-0000000000ff";

async fn execute(pool: &PgPool, sql: &'static str) -> Result<PgQueryResult, sqlx::Error> {
    sqlx::query(sql).execute(pool).await
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

fn violated(result: Result<PgQueryResult, sqlx::Error>) -> String {
    let error = result.expect_err("the schema accepted the row");
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .unwrap_or_else(|| panic!("not a constraint violation: {error}"))
        .to_owned()
}

async fn insert_member(
    pool: &PgPool,
    id: &str,
    username: &str,
    folded: &str,
) -> Result<PgQueryResult, sqlx::Error> {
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

async fn insert_login(
    pool: &PgPool,
    member_id: &str,
    issuer: &str,
    subject: &str,
) -> Result<PgQueryResult, sqlx::Error> {
    sqlx::query("INSERT INTO logins (member_id, issuer, subject) VALUES ($1::uuid, $2, $3)")
        .bind(member_id)
        .bind(issuer)
        .bind(subject)
        .execute(pool)
        .await
}

/// `token` stands in for the 32 bytes of a SHA-256 hash.
async fn insert_session(
    pool: &PgPool,
    member_id: &str,
    token: u8,
) -> Result<PgQueryResult, sqlx::Error> {
    sqlx::query(
        "INSERT INTO sessions (token_hash, member_id, created_at, last_seen_at)
         VALUES ($1, $2::uuid, '2026-12-01 10:00:00Z', '2026-12-01 10:00:00Z')",
    )
    .bind(vec![token; 32])
    .bind(member_id)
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
    let session = insert_session(&pool, NOBODY, 1).await;

    assert_eq!(violated(session), "sessions_member_id_fkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_must_name_a_member(pool: PgPool) {
    let session = execute(
        &pool,
        "INSERT INTO sessions (token_hash, member_id, created_at, last_seen_at)
         VALUES (sha256('token'), NULL, now(), now())",
    )
    .await;

    let error = session.unwrap_err();
    let code = error.as_database_error().and_then(|error| error.code());
    assert_eq!(code.as_deref(), Some("23502"), "{error}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_with_a_login_or_a_session_cannot_be_deleted_from_under_them(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_member(&pool, BEA, "bea", "bea").await.unwrap();
    insert_login(&pool, ANA, "email", "ana@example.test")
        .await
        .unwrap();
    insert_session(&pool, BEA, 1).await.unwrap();

    let with_a_login = sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(ANA)
        .execute(&pool)
        .await;
    let with_a_session = sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(BEA)
        .execute(&pool)
        .await;

    assert_eq!(violated(with_a_login), "logins_member_id_fkey");
    assert_eq!(violated(with_a_session), "sessions_member_id_fkey");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_session_is_keyed_by_a_sha_256_hash(pool: PgPool) {
    insert_member(&pool, ANA, "ana", "ana").await.unwrap();
    insert_session(&pool, ANA, 1).await.unwrap();

    let same_token = insert_session(&pool, ANA, 1).await;
    let not_a_hash = sqlx::query(
        "INSERT INTO sessions (token_hash, member_id, created_at, last_seen_at)
         VALUES ('\\x0102', $1::uuid, now(), now())",
    )
    .bind(ANA)
    .execute(&pool)
    .await;

    assert_eq!(violated(same_token), "sessions_pkey");
    assert_eq!(violated(not_a_hash), "sessions_token_hash_is_sha256");
}

const VERIFIED_AT: &str = "2026-12-01 10:01:00Z";
const HOLD_EXPIRES_AT: &str = "2026-12-01 11:01:00Z";

async fn insert_login_attempt(
    pool: &PgPool,
    token: &str,
    tries_left: i64,
    verified_at: Option<&str>,
    hold_expires_at: Option<&str>,
) -> Result<PgQueryResult, sqlx::Error> {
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
async fn a_login_attempt_becomes_a_pending_login_by_being_verified_and_held_together(pool: PgPool) {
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

    let verified_with_no_hold =
        insert_login_attempt(&pool, "no hold", 5, Some(VERIFIED_AT), None).await;
    let held_but_not_verified =
        insert_login_attempt(&pool, "not verified", 5, None, Some(HOLD_EXPIRES_AT)).await;

    assert_eq!(
        violated(verified_with_no_hold),
        "login_attempts_verified_and_held_together"
    );
    assert_eq!(
        violated(held_but_not_verified),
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
         WHERE table_name = 'retired_usernames'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(columns, ["username_folded"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_departure_outlives_its_member_and_can_forget_their_id(pool: PgPool) {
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

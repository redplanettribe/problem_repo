//! The block list (ADR 0020), on a freshly migrated Postgres per test: a **Blocked** **Member**
//! who leaves the site through the router is listed under the keyed hash of their **Login**,
//! and is Blocked again when they come back through it, so their first post is refused, while
//! one who comes back through another address posts; `backend login unblock --email`,
//! called as the binary calls it; how the cleanup deletes a lapsed entry; and what the schema
//! holds of one.
//!
//! Re-applying a leave after a backup restore is in `tests/leave.rs`, beside the rest of the
//! restore. Time moves by rewriting `blocked_until`; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    LoginToUnblock, MemberCommandError, MemberToBlock, SESSION_COOKIE, UnreadableMemberCommand,
    block_by_username, unblock_login_by_email,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;
use time::OffsetDateTime;
use uuid::Uuid;

use common::{
    NODE_PEER, Site, block_list_key, from_the_site, logged_in_member, pending_login, send,
};

/// What `backend member block --username <username> --reason <reason>` runs.
async fn block(pool: &PgPool, username: &str, reason: &str) {
    let member = MemberToBlock::read(username, reason, None).unwrap();
    block_by_username(pool, &block_list_key(), &member)
        .await
        .unwrap();
}

/// What `backend login unblock --email <email>` runs.
async fn unblock_login(pool: &PgPool, email: &str) -> Result<(), MemberCommandError> {
    let login = LoginToUnblock::read(email).unwrap();
    unblock_login_by_email(pool, &block_list_key(), &login).await
}

/// The **Member** logged in with `cookie` presses "Sí, dejar el sitio".
async fn leave(pool: &PgPool, cookie: &str) {
    let left = send(pool, Method::POST, "/api/v1/me/leave", Some(cookie)).await;
    assert_eq!(left.status, StatusCode::SEE_OTHER);
}

/// Someone who proved just now that they control `email` picks the **Username** `username`
/// and consents, through the router, as anyone becoming a **Member** does. Answers the
/// `Cookie` header their browser sends from then on.
async fn come_back(pool: &PgPool, email: &str, username: &str) -> String {
    let cookie = pending_login(pool, email).await;
    let request = from_the_site(Method::POST, "/api/v1/members")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(format!(
            "username={username}&is_15_or_older=on&accepts_privacy_notice=on"
        )))
        .unwrap();
    let became = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(became.status, StatusCode::SEE_OTHER);
    assert_eq!(became.header(header::LOCATION), "/?aviso=bienvenida");
    became
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap().split(';').next().unwrap())
        .find(|pair| pair.starts_with(&format!("{SESSION_COOKIE}=")))
        .expect("no session cookie")
        .to_owned()
}

/// The **Member** logged in with `cookie` posts a **Problem** from the form at `/publicar`;
/// answers where their browser is sent.
async fn post_a_problem(pool: &PgPool, cookie: &str) -> String {
    let request = from_the_site(Method::POST, "/api/v1/problems")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(
            "title=Falta+alumbrado+en+el+parque&description=Desde+marzo+no+hay+luz.",
        ))
        .unwrap();
    let posted = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(posted.status, StatusCode::SEE_OTHER);
    posted.header(header::LOCATION).to_owned()
}

/// Every stored **Problem**: its title and the **Member** who posted it.
async fn problems(pool: &PgPool) -> Vec<(String, Option<Uuid>)> {
    sqlx::query_as("SELECT title, posted_by FROM problems ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// The **Member** whose **Username** is `username`.
async fn member_called(pool: &PgPool, username: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM members WHERE username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The block on the **Login** `email`: until when, and why; `None` when it carries none.
async fn block_on(pool: &PgPool, email: &str) -> Option<(OffsetDateTime, String)> {
    let block: (Option<OffsetDateTime>, Option<String>) = sqlx::query_as(
        "SELECT blocked_until, blocked_reason FROM logins WHERE issuer = 'email' AND subject = $1",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap();
    block.0.zip(block.1)
}

/// Every entry of the block list, as it is stored, ordered by its hash.
async fn listed(pool: &PgPool) -> Vec<(Vec<u8>, String, OffsetDateTime)> {
    sqlx::query_as(
        "SELECT login_hash, blocked_reason, blocked_until FROM block_list ORDER BY login_hash",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// What the block list keeps of the email **Login** `email`.
fn hash_of(email: &str) -> Vec<u8> {
    block_list_key().login_hash("email", email).to_vec()
}

/// José, **Blocked** for spam, leaves the site; answers his address and the block he left
/// with.
async fn jose_leaves_blocked(pool: &PgPool) -> (String, (OffsetDateTime, String)) {
    let jose = logged_in_member(pool, "José").await;
    block(pool, "José", "spam").await;
    let blocked = block_on(pool, &jose.email).await.unwrap();
    leave(pool, &jose.cookie).await;
    (jose.email, blocked)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_who_leaves_is_listed_under_the_hash_of_their_login_and_nothing_else(
    pool: PgPool,
) {
    let (email, (until, reason)) = jose_leaves_blocked(&pool).await;

    assert_eq!(listed(&pool).await, [(hash_of(&email), reason, until)]);
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_name = 'block_list' ORDER BY ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(columns, ["login_hash", "blocked_reason", "blocked_until"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_leaves_without_a_block_in_force_adds_nothing_to_the_list(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    block(&pool, "Beto", "spam").await;
    // Lapsed, though the cleanup has yet to lift it.
    sqlx::query("UPDATE logins SET blocked_until = now() - interval '1 minute' WHERE blocked_until IS NOT NULL")
        .execute(&pool)
        .await
        .unwrap();

    leave(&pool, &ana.cookie).await;
    leave(&pool, &beto.cookie).await;

    assert_eq!(listed(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn someone_who_leaves_blocked_and_comes_back_through_the_same_login_is_blocked_again(
    pool: PgPool,
) {
    let (email, blocked) = jose_leaves_blocked(&pool).await;

    come_back(&pool, &email, "pepe").await;

    assert_eq!(block_on(&pool, &email).await, Some(blocked));
    assert_eq!(listed(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn someone_who_leaves_blocked_and_comes_back_through_another_address_is_not_blocked(
    pool: PgPool,
) {
    let (email, _) = jose_leaves_blocked(&pool).await;

    come_back(&pool, "jose.otra@example.test", "pepe").await;

    assert_eq!(block_on(&pool, "jose.otra@example.test").await, None);
    assert_eq!(listed(&pool).await.len(), 1);
    assert_eq!(listed(&pool).await[0].0, hash_of(&email));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn someone_who_leaves_blocked_and_becomes_a_member_again_through_the_same_login_is_refused_on_their_first_post(
    pool: PgPool,
) {
    let (email, _) = jose_leaves_blocked(&pool).await;
    let cookie = come_back(&pool, &email, "pepe").await;

    let sent_to = post_a_problem(&pool, &cookie).await;

    assert_eq!(sent_to, "/publicar?error=bloqueado");
    assert_eq!(problems(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn someone_who_leaves_blocked_and_becomes_a_member_again_through_another_address_posts_a_problem(
    pool: PgPool,
) {
    jose_leaves_blocked(&pool).await;
    let cookie = come_back(&pool, "jose.otra@example.test", "pepe").await;

    let sent_to = post_a_problem(&pool, &cookie).await;

    assert_eq!(
        sent_to,
        "/problemas/1-falta-alumbrado-en-el-parque?aviso=publicado"
    );
    assert_eq!(
        problems(&pool).await,
        [(
            "Falta alumbrado en el parque".to_owned(),
            Some(member_called(&pool, "pepe").await)
        )]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn someone_who_comes_back_once_the_date_has_passed_is_not_blocked(pool: PgPool) {
    let (email, _) = jose_leaves_blocked(&pool).await;
    sqlx::query("UPDATE block_list SET blocked_until = now() - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();

    come_back(&pool, &email, "pepe").await;

    assert_eq!(block_on(&pool, &email).await, None);
    assert_eq!(listed(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn login_unblock_takes_that_address_alone_off_the_list(pool: PgPool) {
    let (email, _) = jose_leaves_blocked(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    block(&pool, "Ana", "other").await;
    leave(&pool, &ana.cookie).await;

    // As the maintainer may type it: the address as the person wrote it to them.
    let unblocked = unblock_login(&pool, &format!("  {} ", email.to_uppercase())).await;

    assert_eq!(unblocked, Ok(()));
    let listed = listed(&pool).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].0, hash_of(&ana.email));
    come_back(&pool, &email, "pepe").await;
    assert_eq!(block_on(&pool, &email).await, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn login_unblock_says_so_when_the_list_holds_no_entry_for_the_address(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    block(&pool, "José", "spam").await;

    // A Member who has not left is on no list, Blocked or not.
    let unblocked = unblock_login(&pool, &jose.email).await;
    let unknown = unblock_login(&pool, "nadie@example.test").await;

    for refused in [unblocked, unknown] {
        let error = refused.unwrap_err();
        assert_eq!(error, MemberCommandError::NotListed);
        assert_eq!(
            error.to_string(),
            "the block list holds no entry for that address; nothing changed (a Member who has \
             not left is unblocked with `backend member unblock`)"
        );
    }
    assert!(block_on(&pool, &jose.email).await.is_some());
}

#[test]
fn login_unblock_refuses_what_is_not_an_email_address() {
    for email in ["ana", "ana@correo", "", "ana @correo.com"] {
        let refused = LoginToUnblock::read(email);

        assert_eq!(
            refused,
            Err(UnreadableMemberCommand::NotAnEmailAddress(email.to_owned())),
            "{email:?}"
        );
        assert_eq!(
            refused.unwrap_err().to_string(),
            format!(
                "`{email}` is not an email address; give the address the person logged in with"
            )
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_a_listed_hash_once_its_date_has_passed_and_not_before(pool: PgPool) {
    for username in ["Ana", "Beto"] {
        let member = logged_in_member(&pool, username).await;
        block(&pool, username, "spam").await;
        leave(&pool, &member.cookie).await;
    }
    for (email, interval) in [
        ("ana@example.test", "-1 minute"),
        ("beto@example.test", "1 minute"),
    ] {
        sqlx::query(
            "UPDATE block_list SET blocked_until = now() + $2::interval WHERE login_hash = $1",
        )
        .bind(hash_of(email))
        .bind(interval)
        .execute(&pool)
        .await
        .unwrap();
    }

    api::clean_up(&pool, &block_list_key()).await.unwrap();

    let listed = listed(&pool).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].0, hash_of("beto@example.test"));
}

/// The constraint the database named when it refused `result`'s statement.
fn constraint_broken(result: Result<PgQueryResult, sqlx::Error>) -> Option<String> {
    let error = result.unwrap_err();
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .map(str::to_owned)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_listed_block_holds_a_sha256_and_one_of_the_four_reasons(pool: PgPool) {
    for (hash, reason, constraint) in [
        (
            vec![0_u8; 32],
            "abuse",
            "block_list_blocked_reason_is_known",
        ),
        (vec![0_u8; 20], "spam", "block_list_login_hash_is_sha256"),
    ] {
        let inserted = sqlx::query(
            "INSERT INTO block_list (login_hash, blocked_reason, blocked_until)
             VALUES ($1, $2, now() + interval '1 day')",
        )
        .bind(hash)
        .bind(reason)
        .execute(&pool)
        .await;

        assert_eq!(constraint_broken(inserted).as_deref(), Some(constraint));
    }
}

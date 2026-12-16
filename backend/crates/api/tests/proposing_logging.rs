//! What checking a **Repository** and reading the second step of proposing it leave in the
//! logs, through the router and the same subscriber the `backend` binary installs, writing to a
//! buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, MemberToBlock, block_by_username, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;

use common::{Buffer, LoggedIn, NODE_PEER, Site, from_the_site, logged_in_member, send};

/// `member` gives the sample **Repository** at `path` on GitHub on the page of the **Problem**
/// numbered 1, then opens the second step with it.
async fn propose(pool: &PgPool, member: &LoggedIn, path: &str) {
    let address = format!("https%3A%2F%2Fgithub.com%2F{path}");
    let request = from_the_site(Method::POST, "/api/v1/problems/1/solutions/check")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(format!("repository={address}")))
        .unwrap();
    let checked = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(checked.status, StatusCode::SEE_OTHER);
    let uri = format!("/api/v1/problems/1/solutions/proposal?repository={address}");
    let read = send(pool, Method::GET, &uri, Some(&member.cookie)).await;
    assert_eq!(read.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_line_holds_a_repositorys_path_and_a_cap_or_a_block_that_refuses_names_the_member(
    pool: PgPool,
) {
    sqlx::query(
        "INSERT INTO problems (title, description)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, with sqlx's lines, which name statements and never
    // what is bound to them.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    for path in [
        "minka-ec%2Fmapa-basura",
        "minka-ec%2Fno-existe",
        "minka-ec%2Fsin-respuesta",
    ] {
        propose(&pool, &jose, path).await;
    }
    sqlx::query(
        "INSERT INTO repository_checks (member_id, checked_at, host, asked_path)
         SELECT $1, now(), 'github.com', 'a/b' FROM generate_series(1, 17)",
    )
    .bind(jose.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    propose(&pool, &jose, "minka-ec%2Fmapa-basura").await;
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    propose(&pool, &jose, "minka-ec%2Fmapa-basura").await;
    drop(guard);

    let logged = buffer.text();
    assert_eq!(
        logged.matches("request finished").count(),
        10,
        "every request is logged: {logged}"
    );
    for part in ["minka-ec", "mapa-basura", "no-existe", "sin-respuesta"] {
        assert!(!logged.contains(part), "{part}: {logged}");
    }
    for refusal in [
        "a check of a Repository was refused by its cap",
        "a Blocked Member's check of a Repository was refused",
    ] {
        let line = logged
            .lines()
            .find(|line| line.contains(refusal))
            .unwrap_or_else(|| panic!("{refusal} is not logged: {logged}"));
        assert!(line.contains(&jose_id), "{line}");
    }
}

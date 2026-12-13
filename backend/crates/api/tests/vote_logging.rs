//! What casting and withdrawing a **Vote** leave in the logs, through the router and the same
//! subscriber the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use std::io;
use std::sync::{Arc, Mutex};

use api::{LogFormat, MemberToBlock, block_by_username, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;

use common::{LoggedIn, NODE_PEER, Site, from_the_site, logged_in_member};

/// Every byte the subscriber writes, shared with the test.
#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Buffer {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// `member` presses the pill of the **Problem** numbered 1 on its page, at `path` under it.
async fn press(pool: &PgPool, member: &LoggedIn, path: &str) -> StatusCode {
    let request = from_the_site(Method::POST, &format!("/api/v1/problems/1/{path}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::empty())
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await.status
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_is_logged_without_the_member_and_a_blocked_members_refusal_with_their_id(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.', $1)",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing a Vote logs at any level names him.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    for path in ["vote", "vote", "vote/withdraw", "vote/withdraw"] {
        assert_eq!(press(&pool, &jose, path).await, StatusCode::SEE_OTHER);
    }
    let voting = buffer.text();
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    let before_refusal = buffer.text().len();
    assert_eq!(press(&pool, &jose, "vote").await, StatusCode::SEE_OTHER);
    drop(guard);

    assert_eq!(
        voting.matches("request finished").count(),
        4,
        "every request is logged: {voting}"
    );
    assert!(!voting.contains(&jose_id), "{voting}");
    assert!(!voting.contains("José"), "{voting}");
    let refusal = &buffer.text()[before_refusal..];
    let refused = refusal
        .lines()
        .find(|line| line.contains("a Blocked Member's Vote was refused"))
        .expect("the refusal is logged");
    assert!(refused.contains(&jose_id), "{refused}");
}

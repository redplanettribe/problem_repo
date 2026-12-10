//! What the router tests share: the app, a request as a browser on the site makes it, and a
//! **Member** who is already logged in, so no test walks through the login flow.
//!
//! The Member, their Login and their session are stored by the same functions the API uses,
//! so the session token is hashed in one place.

// Each test file compiles this module for itself and uses a part of it.
#![allow(dead_code)]

use api::{
    AppState, CONSENT_VERSION, PgSessionRepository, SESSION_COOKIE, SessionToken, insert_member,
    router, session_cookie,
};
use axum::body::Body;
use axum::http::header::{self, HeaderMap};
use axum::http::{Method, Request, StatusCode};
use domain::members::application::start_session;
use domain::members::{Member, MemberId, Username};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;
use tower::ServiceExt;
use uuid::Uuid;

/// What the API answered.
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// The body as JSON, or `Null` when there is none.
    pub body: Value,
}

impl TestResponse {
    /// The header `name`, which the test expects exactly once.
    pub fn header(&self, name: header::HeaderName) -> &str {
        let mut values = self.headers.get_all(&name).iter();
        let value = values.next().unwrap_or_else(|| panic!("no {name} header"));
        assert!(values.next().is_none(), "more than one {name} header");
        value.to_str().unwrap()
    }
}

/// Sends a request as a browser on the site's own pages does, with `cookie` as its `Cookie`
/// header when there is one.
pub async fn send(pool: &PgPool, method: Method, uri: &str, cookie: Option<&str>) -> TestResponse {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        // Without it the CSRF check refuses every write (ADR 0011).
        .header("sec-fetch-site", "same-origin");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let response = router(AppState {
        pool: pool.clone(),
        version: "dev",
        public_origin: "http://localhost:3000".parse().unwrap(),
    })
    .oneshot(request.body(Body::empty()).unwrap())
    .await
    .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    TestResponse {
        status,
        headers,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    }
}

/// A **Member** logged in on one device.
pub struct LoggedIn {
    pub member: Member,
    /// The address of the Member's email **Login**.
    pub email: String,
    /// The `Cookie` header the Member's browser sends.
    pub cookie: String,
}

/// Creates a **Member** called `username` who consented to the current **Privacy notice**
/// just now, with the email **Login** `<username>@example.test`, and logs them in.
pub async fn logged_in_member(pool: &PgPool, username: &str) -> LoggedIn {
    let member = Member::new(
        MemberId::new(Uuid::now_v7()),
        Username::new(username).unwrap(),
        CONSENT_VERSION,
        // Whole seconds, so the Member reads back from Postgres, which keeps microseconds,
        // exactly as it was stored.
        OffsetDateTime::now_utc().replace_nanosecond(0).unwrap(),
    );
    let email = format!("{}@example.test", member.username().folded());
    let mut transaction = pool.begin().await.unwrap();
    insert_member(&mut transaction, &member, &email)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let cookie = log_in(pool, &member).await;
    LoggedIn {
        member,
        email,
        cookie,
    }
}

/// Logs `member` in on one more device and answers the `Cookie` header that browser sends.
pub async fn log_in(pool: &PgPool, member: &Member) -> String {
    let token = SessionToken::generate().unwrap();
    let sessions = PgSessionRepository::new(pool);
    start_session(
        &sessions,
        token.hash(),
        member.id(),
        OffsetDateTime::now_utc(),
    )
    .await
    .unwrap();
    cookie_header(&session_cookie(&token))
}

/// The `Cookie` header a browser sends after being answered `set_cookie`: its name and value,
/// without the attributes.
fn cookie_header(set_cookie: &str) -> String {
    let pair = set_cookie.split(';').next().unwrap();
    assert!(pair.starts_with(SESSION_COOKIE), "{set_cookie}");
    pair.to_owned()
}

/// Lets `interval` (Postgres syntax, such as `29 days`) pass for every session, by moving when
/// it started and when it was last seen that far into the past. Nothing sleeps.
pub async fn let_time_pass(pool: &PgPool, interval: &str) {
    sqlx::query(
        "UPDATE sessions
         SET created_at = created_at - $1::interval, last_seen_at = last_seen_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
}

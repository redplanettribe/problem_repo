//! **Members**, their **Logins** and sessions, and the **Pending login** of a person who has yet
//! to become one.
//!
//! The Member, their Login, their session and the Pending login are stored by the same
//! functions the API uses, so each token is hashed in one place.

use api::{
    CONSENT_VERSION, LOGIN_COOKIE, LoginToken, PgLoginAttemptRepository, PgSessionRepository,
    SESSION_COOKIE, SessionToken, insert_member, login_cookie, session_cookie,
};
use axum::http::{Method, header};
use domain::members::application::{LoginAttemptRepository, start_session};
use domain::members::{EmailAddress, LoginAttempt, LoginCode, Member, MemberId, Username};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{OnTheSite, TestResponse, read, send};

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
    cookie_header(&session_cookie(&token), SESSION_COOKIE)
}

/// The dev seed's `vecina` (backend/seeds/dev.sql), logged in on one device.
pub async fn seeded_vecina(pool: &PgPool) -> LoggedIn {
    seeded_member(pool, "vecina").await
}

/// The dev seed's `username`, logged in on one device. Only their id is read back; the seed
/// already stored them.
pub async fn seeded_member(pool: &PgPool, username: &str) -> LoggedIn {
    let id: Uuid = sqlx::query_scalar("SELECT id FROM members WHERE username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap();
    let member = Member::new(
        MemberId::new(id),
        Username::new(username).unwrap(),
        CONSENT_VERSION,
        OffsetDateTime::now_utc(),
    );
    let cookie = log_in(pool, &member).await;
    LoggedIn {
        member,
        email: format!("{username}@example.test"),
        cookie,
    }
}

/// Stands up a **Pending login**: a browser proved just now that it controls `email`
/// (lowercase, as it is stored), which is no **Member**'s **Login**, and has yet to pick a
/// **Username**. Answers the `Cookie` header that browser sends.
pub async fn pending_login(pool: &PgPool, email: &str) -> String {
    let token = LoginToken::generate().unwrap();
    let code_hash = token.code_hash(LoginCode::new(123_456).unwrap());
    let now = OffsetDateTime::now_utc();
    let address = EmailAddress::new(email).unwrap();
    let attempt = LoginAttempt::start(token.hash(), address, code_hash, now);
    let attempts = PgLoginAttemptRepository::new(pool);
    attempts.start(&attempt, "203.0.113.7", now).await.unwrap();
    let held = attempts
        .hold_as_pending_login(token.hash(), now, LoginAttempt::hold_ends(now))
        .await
        .unwrap();
    assert!(held, "the attempt was not held as a Pending login");
    cookie_header(&login_cookie(&token), LOGIN_COOKIE)
}

/// The `Cookie` header of the session `response` started, as the browser sends it from then
/// on.
pub fn session_cookie_from(response: &TestResponse) -> String {
    let set_cookie = response
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap())
        .find(|value| value.starts_with(&format!("{SESSION_COOKIE}=")))
        .expect("no session cookie");
    cookie_header(set_cookie, SESSION_COOKIE)
}

/// The `Cookie` header a browser sends after being answered `set_cookie`, which sets the
/// cookie called `name`: its name and value, without the attributes.
fn cookie_header(set_cookie: &str, name: &str) -> String {
    let pair = set_cookie.split(';').next().unwrap();
    assert!(pair.starts_with(name), "{set_cookie}");
    pair.to_owned()
}

/// `member` leaves the site.
pub async fn leave_the_site_as(on: &impl OnTheSite, member: &LoggedIn) -> TestResponse {
    send(on, Method::POST, "/api/v1/me/leave", Some(&member.cookie)).await
}

/// `reader`'s browser reading `uri`, or nobody's when there is no reader.
pub async fn read_as(on: &impl OnTheSite, uri: &str, reader: Option<&LoggedIn>) -> TestResponse {
    read(on, uri, reader.map(|reader| reader.cookie.as_str())).await
}

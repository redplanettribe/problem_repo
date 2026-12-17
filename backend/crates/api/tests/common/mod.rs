//! What the router tests share: the app, a request as a browser on the site makes it, a
//! **Member** who is already logged in and a person with a **Pending login**, so no test
//! walks through the login flow, the emails the app was asked to send and the store it keeps
//! pictures in.
//!
//! The Member, their Login, their session and the Pending login are stored by the same
//! functions the API uses, so each token is hashed in one place.

// Each test file compiles this module for itself and uses a part of it.
#![allow(dead_code)]

use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use api::{
    AppState, BlockListKey, CONSENT_VERSION, HostsAdapter, JpegCleaner, LOGIN_COOKIE, LoginToken,
    MemoryStore, PgLoginAttemptRepository, PgSessionRepository, ProblemToHide, RecordingSender,
    SESSION_COOKIE, SenderAdapter, SessionToken, StoreAdapter, hide_problem_by_number,
    insert_member, login_cookie, router, session_cookie,
};
use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::header::{self, HeaderMap};
use axum::http::{Method, Request, StatusCode};
use domain::images::application::ObjectStore;
use domain::members::application::{LoginAttemptRepository, start_session};
use domain::members::{EmailAddress, LoginAttempt, LoginCode, Member, MemberId, Username};
use http_body_util::{BodyExt, Channel};
use serde_json::{Map, Value};
use sqlx::PgPool;
use time::OffsetDateTime;
use tower::ServiceExt;
use uuid::Uuid;

/// What the API answered.
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// The body as JSON, or `Null` when there is none or it is not JSON.
    pub body: Value,
    /// The body as it was sent, for one that is not JSON, such as a picture.
    pub bytes: Bytes,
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

/// Asserts that `response` sends the browser to `location`.
pub fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// Node's address as Rust sees it in the production container: every request arrives from
/// loopback, and Cloudflare's header names the visitor (ADR 0015).
pub const NODE_PEER: ([u8; 4], u16) = ([127, 0, 0, 1], 41234);

/// The key the tests' app hashes a departed **Blocked** **Login** under, as Compose's is,
/// plainly not a secret.
pub const BLOCK_LIST_KEY: &str = "not-a-secret-block-list-key-for-the-tests";

/// [`BLOCK_LIST_KEY`] as the app holds it.
pub fn block_list_key() -> BlockListKey {
    BlockListKey::new(BLOCK_LIST_KEY).unwrap()
}

/// A store of pictures that holds nothing, for a command run outside a [`Site`].
pub fn empty_store() -> StoreAdapter {
    StoreAdapter::Memory(MemoryStore::default())
}

/// The site as one test sees it: its database, the emails it was asked to send, **Login
/// codes** and those to the **Operator**, and the store its pictures are kept in.
pub struct Site {
    pub pool: PgPool,
    pub emails: RecordingSender,
    pub images: MemoryStore,
    /// The one cleaner of the site, so that requests sent at once share its line.
    pub cleaner: JpegCleaner,
}

impl Site {
    pub fn new(pool: &PgPool) -> Self {
        Self {
            pool: pool.clone(),
            emails: RecordingSender::default(),
            images: MemoryStore::default(),
            cleaner: JpegCleaner::new(),
        }
    }

    fn state(&self) -> AppState {
        AppState {
            pool: self.pool.clone(),
            version: "dev",
            public_origin: "http://localhost:3000".parse().unwrap(),
            email_sender: SenderAdapter::Recording(self.emails.clone()),
            block_list_key: block_list_key(),
            image_store: StoreAdapter::Memory(self.images.clone()),
            image_cleaner: self.cleaner.clone(),
            repository_hosts: HostsAdapter::Sample,
        }
    }

    /// Sends `request` as it is, from the socket peer `peer`.
    pub async fn send_from(
        &self,
        peer: impl Into<SocketAddr>,
        mut request: Request<Body>,
    ) -> TestResponse {
        // What `backend serve` provides through `into_make_service_with_connect_info`.
        request.extensions_mut().insert(ConnectInfo(peer.into()));
        let response = router(self.state()).oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        TestResponse {
            status,
            headers,
            body: serde_json::from_slice(&body).unwrap_or(Value::Null),
            bytes: body,
        }
    }
}

/// The key of every object `site`'s store holds, in order.
pub async fn stored_keys(site: &Site) -> Vec<String> {
    let store = StoreAdapter::Memory(site.images.clone());
    let mut keys: Vec<String> = store
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|object| object.key)
        .collect();
    keys.sort();
    keys
}

/// `text` as a form or a query string carries it: every byte but a letter or a digit escaped.
pub fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Answers once a statement on this test's database waits for a lock another one holds, so a
/// test can let the other go at that moment.
pub async fn until_a_statement_waits(pool: &PgPool) {
    for _ in 0..100 {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                            WHERE datname = current_database() AND wait_event_type = 'Lock')",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("no statement waited for a lock");
}

/// A request as a browser on the site's own pages makes it, to be finished with a body.
pub fn from_the_site(method: Method, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        // Without it the CSRF check refuses every write (ADR 0011).
        .header("sec-fetch-site", "same-origin")
}

/// Sends a request as a browser on the site's own pages does, with `cookie` as its `Cookie`
/// header when there is one.
pub async fn send(pool: &PgPool, method: Method, uri: &str, cookie: Option<&str>) -> TestResponse {
    let mut request = from_the_site(method, uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    Site::new(pool)
        .send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

/// Sends `body` from Node in pieces of 4 KiB, inside the request `request` builds around it,
/// and answers the response and how many of the body's bytes the route read: an upload's
/// route reads the whole body before it refuses anything, or Node answers its bare 500.
pub async fn upload_in_pieces(
    site: &Site,
    body: Vec<u8>,
    request: impl FnOnce(Body) -> Request<Body>,
) -> (TestResponse, usize) {
    let (mut sender, channel) = Channel::<Bytes, std::convert::Infallible>::new(1);
    let pieces: Vec<Bytes> = body.chunks(4096).map(Bytes::copy_from_slice).collect();
    tokio::spawn(async move {
        for piece in pieces {
            if sender.send_data(piece).await.is_err() {
                break;
            }
        }
    });
    let read = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&read);
    let body = channel.map_frame(move |frame| {
        if let Some(data) = frame.data_ref() {
            counted.fetch_add(data.len(), Ordering::SeqCst);
        }
        frame
    });
    let response = site.send_from(NODE_PEER, request(Body::new(body))).await;
    (response, read.load(Ordering::SeqCst))
}

/// What `backend problem hide --number 1 --reason personal-data` runs.
pub async fn hide_the_first(pool: &PgPool) {
    let problem = ProblemToHide::read("1", "personal-data", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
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

/// Lets `interval` (Postgres syntax, such as `59 minutes`) pass for every login attempt and
/// **Pending login**, by moving when its code expires, when it was verified and when its hold
/// ends that far into the past. Nothing sleeps.
pub async fn let_login_attempts_age(pool: &PgPool, interval: &str) {
    sqlx::query(
        "UPDATE login_attempts
         SET code_expires_at = code_expires_at - $1::interval,
             verified_at = verified_at - $1::interval,
             hold_expires_at = hold_expires_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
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

/// Every byte a log subscriber writes, shared with the test that reads it.
#[derive(Clone, Default)]
pub struct Buffer(Arc<Mutex<Vec<u8>>>);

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
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    /// Each line parsed as one JSON object.
    pub fn lines(&self) -> Vec<Map<String, Value>> {
        self.text()
            .lines()
            .map(|line| match serde_json::from_str(line) {
                Ok(Value::Object(object)) => object,
                _ => panic!("not a JSON object: {line}"),
            })
            .collect()
    }
}

/// Puts back into `table` the rows of `rows`, a JSON array of `to_jsonb` rows, as a restore of a
/// backup does. Generated columns, such as a Problem's `search`, are left for the database to
/// compute, as `pg_restore` leaves them.
pub async fn restore_rows(pool: &PgPool, table: &str, rows: &str) {
    let columns: String = sqlx::query_scalar(
        "SELECT string_agg(quote_ident(attname), ', ' ORDER BY attnum) FROM pg_attribute
         WHERE attrelid = $1::regclass AND attnum > 0 AND NOT attisdropped
           AND attgenerated = ''",
    )
    .bind(table)
    .fetch_one(pool)
    .await
    .unwrap();
    let sql = format!(
        "INSERT INTO {table} ({columns})
         SELECT {columns} FROM jsonb_populate_recordset(null::{table}, $1::jsonb)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(rows)
        .execute(pool)
        .await
        .unwrap();
}

/// The boundary between the parts of the multipart bodies the tests send.
pub const BOUNDARY: &str = "problem-repo-test-boundary";

/// The `Content-Type` of a multipart body the tests send.
pub fn multipart_type() -> String {
    format!("multipart/form-data; boundary={BOUNDARY}")
}

/// The body a browser sends for the form that adds an **Image**: `description`, then `file`
/// as a file called `file_name`, as the form orders them.
pub fn image_form(description: &str, file_name: &str, file: &[u8]) -> Vec<u8> {
    let mut body = image_form_up_to_the_file(description, file_name);
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// What comes before the file's bytes in [`image_form`]; with only part of a file after it, a
/// body Next.js cut short above 10 MiB.
pub fn image_form_up_to_the_file(description: &str, file_name: &str) -> Vec<u8> {
    format!(
        "--{BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"description\"\r\n\r\n\
         {description}\r\n\
         --{BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\n\
         Content-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes()
}

/// The body a browser sends for the form on `/perfil` that sets the **Avatar**: `file` alone,
/// as a file called `file_name`.
pub fn avatar_form(file_name: &str, file: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\n\
         Content-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The file `name` of `tests/pictures/`, described in its README.md.
pub fn picture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/pictures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

/// `member`'s browser on the site posting the form at `/publicar` with `body`, as the browser
/// writes it.
pub async fn post_problem_as(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    let request = from_the_site(Method::POST, "/api/v1/problems")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body.to_owned()))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member`'s browser on the site saving the edit form of the **Problem** numbered `number`
/// with `body`, as the browser writes it.
pub async fn edit_problem_as(
    pool: &PgPool,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let request = from_the_site(Method::POST, &format!("/api/v1/problems/{number}/edit"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body.to_owned()))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// Stores that `member` said at `said_at` that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`, and logs nothing.
pub async fn said(
    pool: &PgPool,
    member: &LoggedIn,
    solution: i64,
    problem: i64,
    said_at: OffsetDateTime,
) {
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1, $4
         FROM solutions, problems WHERE solutions.number = $2 AND problems.number = $3",
    )
    .bind(member.member.id().as_uuid())
    .bind(solution)
    .bind(problem)
    .bind(said_at)
    .execute(pool)
    .await
    .unwrap();
}

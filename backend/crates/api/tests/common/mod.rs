//! What the router tests share: the site, a request as a browser on the site makes it and what
//! the API answered, so no test builds the app or its requests by hand. What a test arranges
//! is in the module of its feature, as the crates split their code, or in `posts.rs` where it is
//! the same for a **Post** of either kind, with time passing, the restore of a backup and the logs
//! a test reads in modules of their own; each is re-exported here, so a test file names any of it
//! as `common::<name>`.

// Each test file compiles this module for itself and uses a part of it.
#![allow(dead_code)]

mod backup;
mod comments;
mod images;
mod logging;
mod member_rows;
mod members;
mod posts;
mod problems;
mod reports;
mod solutions;
mod time;

// A test file that uses nothing of a module leaves its re-export unused.
#[allow(unused_imports)]
pub use backup::*;
#[allow(unused_imports)]
pub use comments::*;
#[allow(unused_imports)]
pub use images::*;
#[allow(unused_imports)]
pub use logging::*;
#[allow(unused_imports)]
pub use member_rows::*;
#[allow(unused_imports)]
pub use members::*;
#[allow(unused_imports)]
pub use posts::*;
#[allow(unused_imports)]
pub use problems::*;
#[allow(unused_imports)]
pub use reports::*;
#[allow(unused_imports)]
pub use solutions::*;
#[allow(unused_imports)]
pub use time::*;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use api::{
    AppState, BlockListKey, HostsAdapter, JpegCleaner, MemoryStore, RecordingSender, SenderAdapter,
    StoreAdapter, router,
};
use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::header::{self, HeaderMap};
use axum::http::{Method, Request, StatusCode};
use http_body_util::{BodyExt, Channel};
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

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
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The cookies `response` set, each as `name=value; attributes`.
pub fn set_cookies(response: &TestResponse) -> Vec<&str> {
    let values = response.headers.get_all(header::SET_COOKIE);
    values.iter().map(|value| value.to_str().unwrap()).collect()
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
/// codes** and those to the **Operator**, and the store its pictures are kept in. A clone is
/// the same site: it shares the emails, the store and the cleaner.
#[derive(Clone)]
pub struct Site {
    pub pool: PgPool,
    pub emails: RecordingSender,
    pub images: MemoryStore,
    /// The one cleaner of the site, so that requests sent at once share its line.
    pub cleaner: JpegCleaner,
    /// The build's version the health probe reports.
    version: &'static str,
    /// The origin the CSRF check compares `Origin` with.
    public_origin: &'static str,
}

impl Site {
    pub fn new(pool: &PgPool) -> Self {
        Self {
            pool: pool.clone(),
            emails: RecordingSender::default(),
            images: MemoryStore::default(),
            cleaner: JpegCleaner::new(),
            version: "dev",
            public_origin: "http://localhost:3000",
        }
    }

    /// A site whose database can never be reached, standing in for a stopped `db`: its pool
    /// connects lazily to a closed port, so a request that never reads the database is
    /// answered, and one that does fails after half a second.
    pub fn without_a_database() -> Self {
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(500))
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:1/problem_repo")
            .unwrap();
        Self::new(&pool)
    }

    /// The site served from `public_origin`, such as `https://soluciones.example`.
    pub fn with_public_origin(self, public_origin: &'static str) -> Self {
        Self {
            public_origin,
            ..self
        }
    }

    /// The site built as `version`, a git SHA or `dev`.
    pub fn with_version(self, version: &'static str) -> Self {
        Self { version, ..self }
    }

    /// The one application state of the tests.
    fn state(&self) -> AppState {
        AppState {
            pool: self.pool.clone(),
            version: self.version,
            public_origin: self.public_origin.parse().unwrap(),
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
    until_statements_wait(pool, 1).await;
}

/// Answers once `count` statements wait, as [`until_a_statement_waits`] does for one.
pub async fn until_statements_wait(pool: &PgPool, count: i64) {
    for _ in 0..100 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting >= count {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("fewer than {count} statements waited for a lock");
}

/// How many rows `table` holds, the whole of it: a count of some of them has a name of its own,
/// or stays in the test that asks it. `table` is always a literal of the tests.
pub async fn count(pool: &PgPool, table: &str) -> i64 {
    let sql = format!("SELECT count(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The constraint the database named when it refused `result`'s statement.
pub fn constraint_broken(result: Outcome) -> Option<String> {
    let error = result.unwrap_err();
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .map(str::to_owned)
}

/// How many of `rows`, a table and what narrows it, no transaction holds a lock on, so a test can
/// tell which rows a write under way took and which it still waits for.
pub async fn unlocked(pool: &PgPool, rows: &str) -> usize {
    let sql = format!("SELECT FROM {rows} FOR UPDATE SKIP LOCKED");
    let free = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await
        .unwrap();
    free.len()
}

/// A request as a browser on the site's own pages makes it, to be finished with a body.
pub fn from_the_site(method: Method, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        // Without it the CSRF check refuses every write (ADR 0011).
        .header("sec-fetch-site", "same-origin")
}

/// Where a test sends a request: its [`Site`], or only its database, for a test that reads no
/// email and no picture.
pub trait OnTheSite {
    /// The site the request reaches.
    fn site(&self) -> Site;
}

impl OnTheSite for PgPool {
    fn site(&self) -> Site {
        Site::new(self)
    }
}

impl OnTheSite for Site {
    fn site(&self) -> Site {
        self.clone()
    }
}

/// The `Content-Type` of the body a browser sends when it presses a form of the site.
pub const FORM: &str = "application/x-www-form-urlencoded";

/// Sends a request with no body as a browser on the site's own pages does, with `cookie` as its
/// `Cookie` header when there is one.
pub async fn send(
    on: &impl OnTheSite,
    method: Method,
    uri: &str,
    cookie: Option<&str>,
) -> TestResponse {
    let mut request = from_the_site(method, uri);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    on.site()
        .send_from(NODE_PEER, request.body(Body::empty()).unwrap())
        .await
}

/// A browser on the site reading `uri`, with `cookie` as its `Cookie` header: a **Member's**
/// session, a **Pending login**, or none for nobody.
pub async fn read(on: &impl OnTheSite, uri: &str, cookie: Option<&str>) -> TestResponse {
    send(on, Method::GET, uri, cookie).await
}

/// A browser on the site pressing a form that posts to `uri`, with `body` as the browser writes
/// it and `cookie` as its `Cookie` header: a **Member's** session, a **Pending login**, or none
/// for nobody.
pub async fn press(
    on: &impl OnTheSite,
    uri: &str,
    body: impl Into<String>,
    cookie: Option<&str>,
) -> TestResponse {
    on.site()
        .send_from(NODE_PEER, pressing(uri, body, cookie))
        .await
}

/// [`press`] by the visitor at `client`, whom Cloudflare names to Node in `cf-connecting-ip`,
/// for a route that counts or keeps who sent it.
pub async fn press_from(
    on: &impl OnTheSite,
    client: &str,
    uri: &str,
    body: impl Into<String>,
    cookie: Option<&str>,
) -> TestResponse {
    let mut request = pressing(uri, body, cookie);
    request
        .headers_mut()
        .insert("cf-connecting-ip", client.parse().unwrap());
    on.site().send_from(NODE_PEER, request).await
}

/// [`press`] from a page of another site, as `sec-fetch-site: cross-site` says, which the CSRF
/// check refuses (ADR 0011).
pub async fn press_from_another_site(
    on: &impl OnTheSite,
    uri: &str,
    body: impl Into<String>,
    cookie: Option<&str>,
) -> TestResponse {
    let mut request = pressing(uri, body, cookie);
    request
        .headers_mut()
        .insert("sec-fetch-site", "cross-site".parse().unwrap());
    on.site().send_from(NODE_PEER, request).await
}

/// The request [`press`] sends, for a test that sends it itself: several at once, from another
/// peer, or with a header of its own.
pub fn pressing(uri: &str, body: impl Into<String>, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, uri).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(body.into())).unwrap()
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

/// The boundary between the parts of the multipart bodies the tests send.
pub const BOUNDARY: &str = "problem-repo-test-boundary";

/// The `Content-Type` of a multipart body the tests send.
pub fn multipart_type() -> String {
    format!("multipart/form-data; boundary={BOUNDARY}")
}

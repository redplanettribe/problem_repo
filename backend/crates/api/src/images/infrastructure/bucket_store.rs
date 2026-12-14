use std::time::Duration;

use axum::body::Bytes;
use axum::http::{Method, Request, StatusCode, Uri, header};
use domain::images::application::{StoreError, StoredObject};
use http_body_util::{BodyExt as _, Full};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use time::OffsetDateTime;

use super::s3_xml::{ListPage, error_code};
use crate::platform::config::BucketConfig;
use crate::sigv4;

/// The name S3 signs requests under, which R2 takes too.
const SERVICE: &str = "s3";

/// R2 has no regions; it signs under this one.
const REGION: &str = "auto";

/// How long the bucket is given to answer one request. A picture is a few hundred kilobytes, and
/// whoever waits on it waits on a page.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The code of the error S3 answers a key that holds nothing with.
const NO_SUCH_KEY: &str = "NoSuchKey";

/// `IMAGE_STORE_ENDPOINT` names no S3 endpoint: it is not an `https://` origin.
#[derive(Debug, thiserror::Error)]
#[error("IMAGE_STORE_ENDPOINT is not an https:// origin with no path: {0}")]
pub struct InvalidBucketSettings(String);

/// Pictures kept in the private R2 bucket, production's (ADR 0024), over S3's HTTP API signed
/// with the handwritten SigV4 signer and the client the SES sender uses (ADR 0016): no AWS SDK.
///
/// The bucket goes in the path, not the host, as the bucket's endpoint names no bucket.
pub struct BucketStore {
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
    /// The scheme and host of the account's S3 endpoint.
    origin: String,
    host: String,
    config: BucketConfig,
}

impl BucketStore {
    /// The store that reaches `config`'s bucket over HTTPS.
    ///
    /// # Errors
    ///
    /// [`InvalidBucketSettings`] when the endpoint is not an `https://` origin.
    pub fn new(config: &BucketConfig) -> Result<Self, InvalidBucketSettings> {
        let host = host_of(&config.endpoint)
            .ok_or_else(|| InvalidBucketSettings(config.endpoint.clone()))?;
        let connector = HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_only()
            .enable_http1()
            .build();
        Ok(Self::reaching(
            format!("https://{host}"),
            host,
            connector,
            config,
        ))
    }

    fn reaching(
        origin: String,
        host: String,
        connector: HttpsConnector<HttpConnector>,
        config: &BucketConfig,
    ) -> Self {
        Self {
            client: Client::builder(TokioExecutor::new()).build(connector),
            origin,
            host,
            config: config.clone(),
        }
    }

    pub(super) async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError> {
        let outcome = self
            .ask(&Method::PUT, Some(key), &[], bytes)
            .await
            .and_then(|answer| {
                if answer.status.is_success() {
                    Ok(())
                } else {
                    Err(answer.refusal())
                }
            });
        outcome.map_err(|failure| failure.logged("put", Some(key)))
    }

    pub(super) async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let outcome = self
            .ask(&Method::GET, Some(key), &[], Vec::new())
            .await
            .and_then(|answer| {
                if answer.status.is_success() {
                    Ok(Some(answer.body.to_vec()))
                } else if answer.holds_no_such_key() {
                    Ok(None)
                } else {
                    Err(answer.refusal())
                }
            });
        outcome.map_err(|failure| failure.logged("get", Some(key)))
    }

    pub(super) async fn delete(&self, key: &str) -> Result<(), StoreError> {
        let outcome = self
            .ask(&Method::DELETE, Some(key), &[], Vec::new())
            .await
            .and_then(|answer| {
                // S3 answers a key that holds nothing with a 204 as well; R2 may say so instead.
                if answer.status.is_success() || answer.holds_no_such_key() {
                    Ok(())
                } else {
                    Err(answer.refusal())
                }
            });
        outcome.map_err(|failure| failure.logged("delete", Some(key)))
    }

    /// Every object, asked for page after page until the bucket says there is no more.
    pub(super) async fn list(&self) -> Result<Vec<StoredObject>, StoreError> {
        let mut objects = Vec::new();
        let mut continuation: Option<String> = None;
        loop {
            let page = self
                .list_page(continuation.as_deref())
                .await
                .map_err(|failure| failure.logged("list", None))?;
            objects.extend(page.objects);
            match page.next {
                None => return Ok(objects),
                // A bucket that answers the same continuation again would be asked forever.
                Some(next) if continuation.as_ref() == Some(&next) => {
                    return Err(Failure::Looping.logged("list", None));
                }
                next => continuation = next,
            }
        }
    }

    async fn list_page(&self, continuation: Option<&str>) -> Result<ListPage, Failure> {
        let mut query = vec![("list-type", "2")];
        if let Some(continuation) = continuation {
            query.push(("continuation-token", continuation));
        }
        let answer = self.ask(&Method::GET, None, &query, Vec::new()).await?;
        if !answer.status.is_success() {
            return Err(answer.refusal());
        }
        ListPage::read(&answer.body).ok_or(Failure::Unreadable)
    }

    /// What the bucket answers `method` on `key`, or on the bucket itself when `key` is `None`.
    async fn ask(
        &self,
        method: &Method,
        key: Option<&str>,
        query: &[(&str, &str)],
        body: Vec<u8>,
    ) -> Result<Answer, Failure> {
        let request = self
            .signed_request(method, key, query, body, OffsetDateTime::now_utc())
            .map_err(Failure::Unbuildable)?;
        match tokio::time::timeout(TIMEOUT, self.answer_to(request)).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(error)) => Err(Failure::Unreachable(error)),
            Err(_) => Err(Failure::TimedOut),
        }
    }

    /// The request for `method` on `key` with `query` and `body`, signed at `now` with the
    /// bucket's key.
    fn signed_request(
        &self,
        method: &Method,
        key: Option<&str>,
        query: &[(&str, &str)],
        body: Vec<u8>,
        now: OffsetDateTime,
    ) -> Result<Request<Full<Bytes>>, BoxedError> {
        let path = self.path_of(key);
        let amz_date = sigv4::amz_date(now);
        let content_sha256 = sigv4::payload_hash(&body);
        let authorization = sigv4::authorization(
            &sigv4::SignedRequest {
                method: method.as_str(),
                path: &path,
                query,
                headers: &[
                    ("host", &self.host),
                    ("x-amz-content-sha256", &content_sha256),
                    ("x-amz-date", &amz_date),
                ],
                body: &body,
                region: REGION,
                service: SERVICE,
            },
            &sigv4::Credentials {
                access_key_id: &self.config.access_key_id,
                secret_access_key: &self.config.secret_access_key,
            },
            now,
        )?;
        let query_string = sigv4::canonical_query_string(query);
        let uri = if query_string.is_empty() {
            format!("{}{path}", self.origin)
        } else {
            format!("{}{path}?{query_string}", self.origin)
        };
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, &self.host)
            .header("x-amz-content-sha256", content_sha256)
            .header("x-amz-date", amz_date)
            .header(header::AUTHORIZATION, authorization)
            .body(Full::new(Bytes::from(body)))?;
        Ok(request)
    }

    /// The path of `key` in the bucket, each part between slashes encoded once, as S3 signs
    /// and reads it; the bucket's own when `key` is `None`.
    fn path_of(&self, key: Option<&str>) -> String {
        let mut path = format!("/{}", sigv4::uri_encode(&self.config.bucket));
        for part in key.into_iter().flat_map(|key| key.split('/')) {
            path.push('/');
            path.push_str(&sigv4::uri_encode(part));
        }
        path
    }

    /// What the bucket answers `request` with, its body read to the end so the connection can
    /// be used again.
    async fn answer_to(&self, request: Request<Full<Bytes>>) -> Result<Answer, BoxedError> {
        let response = self.client.request(request).await?;
        let status = response.status();
        let body = response.into_body().collect().await?.to_bytes();
        Ok(Answer { status, body })
    }
}

/// The host of `endpoint` when it is an `https://` origin, with no path but `/`, no query and
/// no user in it.
fn host_of(endpoint: &str) -> Option<String> {
    let uri: Uri = endpoint.parse().ok()?;
    let authority = uri.authority()?;
    let is_an_origin = uri.scheme_str() == Some("https")
        && !authority.as_str().contains('@')
        && uri.path_and_query().is_none_or(|path| path.as_str() == "/");
    is_an_origin.then(|| authority.as_str().to_owned())
}

type BoxedError = Box<dyn std::error::Error + Send + Sync>;

/// What the bucket answered one request with.
struct Answer {
    status: StatusCode,
    body: Bytes,
}

impl Answer {
    /// Whether the bucket says the key holds nothing. Any other 404, a missing bucket's
    /// among them, is a failure: it would otherwise pass for a missing picture.
    fn holds_no_such_key(&self) -> bool {
        self.status == StatusCode::NOT_FOUND
            && error_code(&self.body).as_deref() == Some(NO_SUCH_KEY)
    }

    /// The answer as a failure: its status and its error's code, never its message.
    fn refusal(&self) -> Failure {
        Failure::Refused {
            status: self.status,
            code: error_code(&self.body),
        }
    }
}

/// Why the bucket did not do what it was asked, as far as the log may know it: nothing here
/// holds the secret, which only the signer reads.
enum Failure {
    Unbuildable(BoxedError),
    Refused {
        status: StatusCode,
        /// `None` when the answer names no code.
        code: Option<String>,
    },
    Unreachable(BoxedError),
    TimedOut,
    /// The list's page could not be read.
    Unreadable,
    /// The list's page named the continuation it was asked with as the next one.
    Looping,
}

impl Failure {
    /// Logs the failure of `operation` on `key` as an error and makes it the store's.
    #[expect(
        clippy::cognitive_complexity,
        reason = "each tracing::error! counts as several branches; the match is six arms"
    )]
    fn logged(self, operation: &'static str, key: Option<&str>) -> StoreError {
        match self {
            Self::Unbuildable(error) => {
                tracing::error!(operation, key, %error, "cannot build the request to the bucket");
            }
            Self::Refused { status, code } => {
                let code = code.as_deref().unwrap_or("unreported");
                tracing::error!(
                    operation,
                    key,
                    status = status.as_u16(),
                    code,
                    "the bucket refused the request"
                );
            }
            Self::Unreachable(error) => {
                tracing::error!(operation, key, %error, "cannot reach the bucket");
            }
            Self::TimedOut => tracing::error!(operation, key, "the bucket did not answer in time"),
            Self::Unreadable => {
                tracing::error!(operation, "cannot read the bucket's list");
            }
            Self::Looping => {
                tracing::error!(operation, "the bucket's list repeated its continuation");
            }
        }
        StoreError
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::http::HeaderMap;
    use time::macros::datetime;
    use tokio::net::TcpListener;

    use super::*;
    use crate::platform::telemetry::{LogFormat, subscriber};

    /// The secret of the key, which no request, log line or error may carry.
    const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    const HOST: &str = "0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com";

    const KEY: &str = "images/0123456789abcdef0123456789abcdef/1600.jpg";

    fn config() -> BucketConfig {
        BucketConfig {
            endpoint: format!("https://{HOST}"),
            bucket: "problem_repo-images-ab12c".to_owned(),
            access_key_id: "0123456789abcdef0123456789abcdef".to_owned(),
            secret_access_key: SECRET.to_owned(),
        }
    }

    /// One request as a stand-in for the bucket received it.
    struct Sent {
        method: Method,
        uri: Uri,
        headers: HeaderMap,
        body: Bytes,
    }

    type Received = Arc<Mutex<Vec<Sent>>>;

    /// Every byte the subscriber writes, shared with the test.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What production's subscriber logs on this thread while it is kept.
    ///
    /// Every test that reaches a stand-in keeps one, not only the test that reads it: tracing
    /// decides once, when a log line is first reached, whether any subscriber wants it, and a
    /// test that reached it with none on another thread could otherwise silence it for all.
    struct CapturedLog {
        log: Log,
        _guard: tracing::subscriber::DefaultGuard,
    }

    impl CapturedLog {
        fn new() -> Self {
            let log = Log::default();
            let writer = log.clone();
            let guard =
                tracing::subscriber::set_default(subscriber(LogFormat::Json, "trace", move || {
                    writer.clone()
                }));
            Self { log, _guard: guard }
        }

        fn text(&self) -> String {
            String::from_utf8(self.log.0.lock().unwrap().clone()).unwrap()
        }
    }

    /// A store that reaches a stand-in for the bucket on this machine, which answers each
    /// request with the next of `answers` and keeps what it was sent; and what is logged on
    /// this thread meanwhile.
    async fn store_reaching_a_stand_in(
        answers: impl IntoIterator<Item = (StatusCode, String)>,
    ) -> (BucketStore, Received, CapturedLog) {
        let log = CapturedLog::new();
        let answers = Arc::new(Mutex::new(answers.into_iter().collect::<VecDeque<_>>()));
        let received = Received::default();
        let keep = received.clone();
        let stand_in = Router::new().fallback(
            move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| async move {
                keep.lock().unwrap().push(Sent {
                    method,
                    uri,
                    headers,
                    body,
                });
                answers.lock().unwrap().pop_front().unwrap()
            },
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, stand_in).await });
        let connector = HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_or_http()
            .enable_http1()
            .build();
        (
            BucketStore::reaching(origin, HOST.to_owned(), connector, &config()),
            received,
            log,
        )
    }

    fn ok(body: &str) -> (StatusCode, String) {
        (StatusCode::OK, body.to_owned())
    }

    fn error(status: StatusCode, code: &str) -> (StatusCode, String) {
        let body = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><Error><Code>{code}</Code><Message>The stand-in's message.</Message></Error>"#
        );
        (status, body)
    }

    fn header<'a>(sent: &'a Sent, name: &str) -> &'a str {
        sent.headers[name].to_str().unwrap()
    }

    /// Asserts `sent` is signed with the bucket's key for S3 in R2's region, over the three
    /// headers S3 wants, and that its body is the one whose hash it carries.
    fn assert_signed_for_the_bucket(sent: &Sent) {
        let authorization = header(sent, "authorization");
        let credential = format!(
            "AWS4-HMAC-SHA256 Credential=0123456789abcdef0123456789abcdef/{}/auto/s3/aws4_request, \
             SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature=",
            &header(sent, "x-amz-date")[..8]
        );
        assert!(authorization.starts_with(&credential), "{authorization}");
        assert_eq!(header(sent, "host"), HOST);
        assert_eq!(
            header(sent, "x-amz-content-sha256"),
            sigv4::payload_hash(&sent.body)
        );
        assert!(!authorization.contains(SECRET), "{authorization}");
    }

    #[tokio::test]
    async fn a_put_sends_the_bytes_to_the_key_in_the_bucket() {
        let (store, received, _log) = store_reaching_a_stand_in([ok("")]).await;

        store.put(KEY, b"the bytes".to_vec()).await.unwrap();

        let received = received.lock().unwrap();
        let sent = &received[0];
        assert_eq!(received.len(), 1);
        assert_eq!(sent.method, Method::PUT);
        assert_eq!(
            sent.uri.path(),
            "/problem_repo-images-ab12c/images/0123456789abcdef0123456789abcdef/1600.jpg"
        );
        assert_eq!(sent.uri.query(), None);
        assert_eq!(&sent.body[..], b"the bytes");
        assert_signed_for_the_bucket(sent);
    }

    #[tokio::test]
    async fn a_put_the_bucket_refuses_is_the_stores_failure() {
        let (store, _, _log) =
            store_reaching_a_stand_in([error(StatusCode::FORBIDDEN, "AccessDenied")]).await;

        assert_eq!(store.put(KEY, b"the bytes".to_vec()).await, Err(StoreError));
    }

    #[tokio::test]
    async fn a_get_reads_the_bytes_the_key_holds() {
        let (store, received, _log) = store_reaching_a_stand_in([ok("the bytes")]).await;

        let got = store.get(KEY).await;

        assert_eq!(got, Ok(Some(b"the bytes".to_vec())));
        let received = received.lock().unwrap();
        let sent = &received[0];
        assert_eq!(sent.method, Method::GET);
        assert_eq!(
            sent.uri.path(),
            "/problem_repo-images-ab12c/images/0123456789abcdef0123456789abcdef/1600.jpg"
        );
        assert_eq!(sent.uri.query(), None);
        assert!(sent.body.is_empty());
        assert_signed_for_the_bucket(sent);
    }

    #[tokio::test]
    async fn a_get_answered_as_no_such_key_is_missing() {
        let (store, _, _log) =
            store_reaching_a_stand_in([error(StatusCode::NOT_FOUND, "NoSuchKey")]).await;

        assert_eq!(store.get(KEY).await, Ok(None));
    }

    #[tokio::test]
    async fn a_get_answered_with_any_other_failure_is_the_stores_failure() {
        for answer in [
            // A wrong IMAGE_STORE_BUCKET must not pass for a store that holds nothing.
            error(StatusCode::NOT_FOUND, "NoSuchBucket"),
            (StatusCode::NOT_FOUND, String::new()),
            error(StatusCode::FORBIDDEN, "AccessDenied"),
            error(StatusCode::INTERNAL_SERVER_ERROR, "InternalError"),
            (
                StatusCode::BAD_GATEWAY,
                "<html>Bad gateway</html>".to_owned(),
            ),
        ] {
            let (store, _, _log) = store_reaching_a_stand_in([answer]).await;

            assert_eq!(store.get(KEY).await, Err(StoreError));
        }
    }

    #[tokio::test]
    async fn a_delete_asks_the_bucket_to_delete_the_key() {
        let (store, received, _log) =
            store_reaching_a_stand_in([(StatusCode::NO_CONTENT, String::new())]).await;

        store.delete(KEY).await.unwrap();

        let received = received.lock().unwrap();
        let sent = &received[0];
        assert_eq!(sent.method, Method::DELETE);
        assert_eq!(
            sent.uri.path(),
            "/problem_repo-images-ab12c/images/0123456789abcdef0123456789abcdef/1600.jpg"
        );
        assert_signed_for_the_bucket(sent);
    }

    #[tokio::test]
    async fn deleting_a_key_the_bucket_says_holds_nothing_is_not_an_error() {
        let (store, _, _log) =
            store_reaching_a_stand_in([error(StatusCode::NOT_FOUND, "NoSuchKey")]).await;

        assert_eq!(store.delete(KEY).await, Ok(()));
    }

    #[tokio::test]
    async fn a_delete_the_bucket_refuses_is_the_stores_failure() {
        let (store, _, _log) =
            store_reaching_a_stand_in([error(StatusCode::FORBIDDEN, "AccessDenied")]).await;

        assert_eq!(store.delete(KEY).await, Err(StoreError));
    }

    #[tokio::test]
    async fn each_part_of_a_key_is_encoded_once_in_the_path() {
        let (store, received, _log) = store_reaching_a_stand_in([ok("")]).await;

        store
            .put("images/a b+c/1600.jpg", Vec::new())
            .await
            .unwrap();

        let received = received.lock().unwrap();
        assert_eq!(
            received[0].uri.path(),
            "/problem_repo-images-ab12c/images/a%20b%2Bc/1600.jpg"
        );
    }

    const FIRST_PAGE: &str = "<ListBucketResult><IsTruncated>true</IsTruncated>\
        <Contents><Key>images/1/1600.jpg</Key><LastModified>2026-12-13T09:00:00.000Z</LastModified></Contents>\
        <Contents><Key>images/1/400.jpg</Key><LastModified>2026-12-13T09:00:01.000Z</LastModified></Contents>\
        <NextContinuationToken>1ueGcxLPRx1Tr/XYExHnhbYLgveDs2J/wm36Hy4vbOwM=</NextContinuationToken>\
        </ListBucketResult>";

    const SECOND_PAGE: &str = "<ListBucketResult><IsTruncated>false</IsTruncated>\
        <Contents><Key>avatars/2.jpg</Key><LastModified>2026-12-13T10:00:00.000Z</LastModified></Contents>\
        </ListBucketResult>";

    #[tokio::test]
    async fn a_list_answered_in_two_pages_holds_the_objects_of_both() {
        let (store, received, _log) =
            store_reaching_a_stand_in([ok(FIRST_PAGE), ok(SECOND_PAGE)]).await;

        let listed = store.list().await.unwrap();

        let object = |key: &str, written_at| StoredObject {
            key: key.to_owned(),
            written_at,
        };
        assert_eq!(
            listed,
            [
                object("images/1/1600.jpg", datetime!(2026-12-13 09:00:00 UTC)),
                object("images/1/400.jpg", datetime!(2026-12-13 09:00:01 UTC)),
                object("avatars/2.jpg", datetime!(2026-12-13 10:00:00 UTC)),
            ]
        );
        let received = received.lock().unwrap();
        assert_eq!(received.len(), 2);
        for sent in received.iter() {
            assert_eq!(sent.method, Method::GET);
            assert_eq!(sent.uri.path(), "/problem_repo-images-ab12c");
            assert_signed_for_the_bucket(sent);
        }
        assert_eq!(received[0].uri.query(), Some("list-type=2"));
        assert_eq!(
            received[1].uri.query(),
            Some(
                "continuation-token=1ueGcxLPRx1Tr%2FXYExHnhbYLgveDs2J%2Fwm36Hy4vbOwM%3D&list-type=2"
            )
        );
    }

    #[tokio::test]
    async fn a_list_whose_page_cannot_be_read_is_the_stores_failure() {
        let (store, _, _log) =
            store_reaching_a_stand_in([ok(FIRST_PAGE), ok("<html>not a page</html>")]).await;

        assert_eq!(store.list().await, Err(StoreError));
    }

    #[tokio::test]
    async fn a_list_that_repeats_its_continuation_is_the_stores_failure() {
        let (store, _, log) = store_reaching_a_stand_in([ok(FIRST_PAGE), ok(FIRST_PAGE)]).await;

        assert_eq!(store.list().await, Err(StoreError));
        let log = log.text();
        assert!(
            log.contains("the bucket's list repeated its continuation"),
            "{log}"
        );
    }

    #[tokio::test]
    async fn a_list_the_bucket_refuses_is_the_stores_failure() {
        let (store, _, _log) =
            store_reaching_a_stand_in([error(StatusCode::FORBIDDEN, "AccessDenied")]).await;

        assert_eq!(store.list().await, Err(StoreError));
    }

    #[tokio::test]
    async fn a_bucket_that_cannot_be_reached_is_the_stores_failure() {
        let (store, _, _log) = store_reaching_a_stand_in([]).await;
        let unreachable = BucketStore {
            // The discard port, which nothing listens on.
            origin: "http://127.0.0.1:9".to_owned(),
            ..store
        };

        assert_eq!(unreachable.get(KEY).await, Err(StoreError));
        assert_eq!(unreachable.list().await, Err(StoreError));
    }

    #[test]
    fn the_request_is_signed_as_an_independent_implementation_signs_it() {
        let store = BucketStore::new(&config()).unwrap();

        let request = store
            .signed_request(
                &Method::GET,
                None,
                &[
                    ("list-type", "2"),
                    (
                        "continuation-token",
                        "1ueGcxLPRx1Tr/XYExHnhbYLgveDs2J/wm36Hy4vbOwM=",
                    ),
                ],
                Vec::new(),
                datetime!(2026-12-13 10:00:00 UTC),
            )
            .unwrap();

        // Computed with Python's hmac, hashlib and urllib.parse.quote(safe="-_.~") from the
        // same request, key and moment.
        assert_eq!(
            request.headers()["authorization"],
            "AWS4-HMAC-SHA256 \
             Credential=0123456789abcdef0123456789abcdef/20261213/auto/s3/aws4_request, \
             SignedHeaders=host;x-amz-content-sha256;x-amz-date, \
             Signature=06f8f85c241236195e1d938e312cc8c11af103eac65576a7f312e2c7f7f74b07"
        );
        assert_eq!(
            request.uri().to_string(),
            format!(
                "https://{HOST}/problem_repo-images-ab12c\
                 ?continuation-token=1ueGcxLPRx1Tr%2FXYExHnhbYLgveDs2J%2Fwm36Hy4vbOwM%3D&list-type=2"
            )
        );
    }

    #[tokio::test]
    async fn no_failure_logs_the_secret() {
        let (store, _, log) = store_reaching_a_stand_in([
            error(StatusCode::FORBIDDEN, "SignatureDoesNotMatch"),
            error(StatusCode::NOT_FOUND, "NoSuchBucket"),
            error(StatusCode::INTERNAL_SERVER_ERROR, "InternalError"),
            ok("not a page"),
        ])
        .await;

        assert_eq!(store.put(KEY, Vec::new()).await, Err(StoreError));
        assert_eq!(store.get(KEY).await, Err(StoreError));
        assert_eq!(store.delete(KEY).await, Err(StoreError));
        assert_eq!(store.list().await, Err(StoreError));
        let unreachable = BucketStore {
            origin: "http://127.0.0.1:9".to_owned(),
            ..store
        };
        assert_eq!(unreachable.get(KEY).await, Err(StoreError));

        let log = log.text();
        assert!(log.contains("the bucket refused the request"), "{log}");
        assert!(log.contains(r#""status":403"#), "{log}");
        assert!(log.contains(r#""code":"SignatureDoesNotMatch""#), "{log}");
        assert!(log.contains(&format!(r#""key":"{KEY}""#)), "{log}");
        assert!(log.contains(r#""code":"NoSuchBucket""#), "{log}");
        assert!(log.contains("cannot read the bucket's list"), "{log}");
        assert!(log.contains("cannot reach the bucket"), "{log}");
        assert!(!log.contains("stand-in's message"), "{log}");
        assert!(!log.contains(SECRET), "{log}");
    }

    #[test]
    fn the_settings_never_print_the_secret() {
        let printed = format!("{:?}", config());

        assert!(
            printed.contains("0123456789abcdef0123456789abcdef"),
            "{printed}"
        );
        assert!(!printed.contains(SECRET), "{printed}");
    }

    #[test]
    fn the_endpoint_is_an_https_origin() {
        for endpoint in [format!("https://{HOST}"), format!("https://{HOST}/")] {
            let store = BucketStore::new(&BucketConfig {
                endpoint,
                ..config()
            })
            .unwrap();

            assert_eq!(store.origin, format!("https://{HOST}"));
            assert_eq!(store.host, HOST);
        }
    }

    #[test]
    fn an_endpoint_that_is_not_an_https_origin_is_refused() {
        for endpoint in [
            "",
            HOST,
            &format!("http://{HOST}"),
            &format!("https://{HOST}/problem_repo-images-ab12c"),
            &format!("https://{HOST}/?x=1"),
            &format!("https://key:secret@{HOST}"),
        ] {
            let refused = BucketStore::new(&BucketConfig {
                endpoint: endpoint.to_owned(),
                ..config()
            });

            assert!(refused.is_err(), "{endpoint:?}");
        }
    }
}

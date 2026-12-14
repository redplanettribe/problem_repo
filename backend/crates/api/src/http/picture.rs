//! The answer to a browser fetching a stored picture, an **Image's** or an **Avatar's**
//! (ADR 0024): the same headers on each, a `304` to a browser that already holds the copy, and
//! the bytes read from the store only when they are sent.

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use domain::images::application::ObjectStore;

use crate::http::error::AppError;

/// The policy a picture is answered with: opened on its own, it runs nothing and loads nothing.
const SANDBOXED: &str = "default-src 'none'; sandbox";

/// A picture may be kept by the browser alone, and only to be asked about again on each use, so
/// that a picture hidden or erased stops showing at once (spec #281, "Serving").
const KEPT_PRIVATELY: &str = "private, no-cache";

/// One version of a stored picture, whose row the route has already found and let its reader
/// see: what is checked before it, on every request, decides who gets a `404`.
pub struct StoredPicture<'a> {
    /// The picture's key, which its log lines carry.
    key: &'a str,
    /// The object the version is kept under.
    object: String,
    /// Made from the key and the size, which is sound because a key's bytes never change.
    etag: String,
}

impl<'a> StoredPicture<'a> {
    /// The version of the picture `key` kept at `side` pixels, under `object`.
    #[must_use]
    pub fn new(key: &'a str, side: u32, object: String) -> Self {
        Self {
            key,
            object,
            etag: format!("\"{key}-{side}\""),
        }
    }

    /// The picture as a `200` with its bytes, or a `304` when `request` says the browser holds
    /// it already, in which case the store is not asked.
    ///
    /// # Errors
    ///
    /// [`AppError::StoreUnavailable`] when the store fails or lacks the object, logged with the
    /// key: the row is the truth, so the object is what is wrong.
    pub async fn answer(
        &self,
        request: &HeaderMap,
        store: &impl ObjectStore,
    ) -> Result<Response, AppError> {
        if self.is_held(request) {
            return Ok(self.with_headers(StatusCode::NOT_MODIFIED, Body::empty()));
        }
        match store.get(&self.object).await {
            Ok(Some(bytes)) => Ok(self.with_headers(StatusCode::OK, Body::from(bytes))),
            Ok(None) => {
                tracing::error!(
                    key = self.key,
                    object = self.object,
                    "the store lacks a picture its row names"
                );
                Err(AppError::StoreUnavailable)
            }
            Err(_) => {
                tracing::error!(
                    key = self.key,
                    object = self.object,
                    "the store failed to give a picture"
                );
                Err(AppError::StoreUnavailable)
            }
        }
    }

    /// Whether an `If-None-Match` of `request` names this version, compared weakly as
    /// RFC 9110 has it for that header, or is `*`.
    fn is_held(&self, request: &HeaderMap) -> bool {
        request
            .get_all(header::IF_NONE_MATCH)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .any(|tag| tag == "*" || tag.strip_prefix("W/").unwrap_or(tag) == self.etag)
    }

    /// `body` with the headers every answer of a picture carries. Told it is a JPEG and not to
    /// guess otherwise, a browser never runs what a picture holds as a page.
    fn with_headers(&self, status: StatusCode, body: Body) -> Response {
        let headers = [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CONTENT_SECURITY_POLICY, SANDBOXED),
            (header::CACHE_CONTROL, KEPT_PRIVATELY),
            (header::ETAG, self.etag.as_str()),
        ];
        (status, headers, body).into_response()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::http::HeaderValue;
    use domain::images::application::{StoreError, StoredObject};

    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    /// A store that counts how often it is asked for an object, and answers each time with
    /// `answer`.
    struct Store {
        answer: Result<Option<Vec<u8>>, StoreError>,
        asked: AtomicUsize,
    }

    impl Store {
        fn answering(answer: Result<Option<Vec<u8>>, StoreError>) -> Self {
            Self {
                answer,
                asked: AtomicUsize::new(0),
            }
        }

        fn asked(&self) -> usize {
            self.asked.load(Ordering::SeqCst)
        }
    }

    impl ObjectStore for Store {
        async fn put(&self, _: &str, _: Vec<u8>) -> Result<(), StoreError> {
            unreachable!("a picture is only read")
        }

        async fn get(&self, _: &str) -> Result<Option<Vec<u8>>, StoreError> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.answer.clone()
        }

        async fn delete(&self, _: &str) -> Result<(), StoreError> {
            unreachable!("a picture is only read")
        }

        async fn list(&self) -> Result<Vec<StoredObject>, StoreError> {
            unreachable!("a picture is only read")
        }
    }

    fn picture() -> StoredPicture<'static> {
        StoredPicture::new(KEY, 256, format!("avatars/{KEY}.jpg"))
    }

    fn holding(etag: &'static str) -> HeaderMap {
        let mut request = HeaderMap::new();
        request.insert(header::IF_NONE_MATCH, HeaderValue::from_static(etag));
        request
    }

    #[tokio::test]
    async fn a_store_that_fails_is_the_sites_failure() {
        let store = Store::answering(Err(StoreError));

        let answer = picture().answer(&HeaderMap::new(), &store).await;

        assert!(matches!(answer, Err(AppError::StoreUnavailable)));
        assert_eq!(store.asked(), 1);
    }

    #[tokio::test]
    async fn the_tag_is_made_of_the_key_and_the_side() {
        let store = Store::answering(Ok(Some(vec![1, 2, 3])));

        let answer = picture().answer(&HeaderMap::new(), &store).await.unwrap();

        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.headers()[header::ETAG], format!("\"{KEY}-256\""));
    }

    #[tokio::test]
    async fn a_held_copy_is_not_modified_and_the_store_is_not_asked() {
        let store = Store::answering(Err(StoreError));
        let etag = "\"0123456789abcdef0123456789abcdef-256\"";

        for held in [
            etag,
            "W/\"0123456789abcdef0123456789abcdef-256\"",
            "\"a\", \"0123456789abcdef0123456789abcdef-256\"",
            "*",
        ] {
            let answer = picture().answer(&holding(held), &store).await.unwrap();
            assert_eq!(answer.status(), StatusCode::NOT_MODIFIED, "{held}");
        }
        assert_eq!(store.asked(), 0);
    }

    #[tokio::test]
    async fn a_copy_of_another_side_is_sent_the_bytes() {
        let store = Store::answering(Ok(Some(vec![1, 2, 3])));

        let answer = picture()
            .answer(
                &holding("\"0123456789abcdef0123456789abcdef-1600\""),
                &store,
            )
            .await
            .unwrap();

        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(store.asked(), 1);
    }
}

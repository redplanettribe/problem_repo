//! What setting an **Avatar** leaves in the logs, through the router and the same subscriber
//! the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::Value;
use sqlx::PgPool;

use common::{
    Buffer, NODE_PEER, Site, avatar_form, from_the_site, logged_in_member, multipart_type, picture,
};

/// A file name that names a person, as a phone's may.
const FILE_NAME: &str = "IMG_ana-maria-perez-en-su-casa.jpg";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_avatar_upload_is_logged_with_its_outcome_sizes_and_decode_time_and_never_its_name(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing an upload logs at any level holds it.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let site = Site::new(&pool);
    let mut statuses = Vec::new();
    for file in ["small.webp", "not-a-picture.jpg"] {
        let request = from_the_site(Method::POST, "/api/v1/me/avatar")
            .header(header::CONTENT_TYPE, multipart_type())
            .header(header::COOKIE, &ana.cookie)
            .body(Body::from(avatar_form(FILE_NAME, &picture(file))))
            .unwrap();
        statuses.push(site.send_from(NODE_PEER, request).await.status);
    }
    drop(guard);

    assert_eq!(statuses, [StatusCode::SEE_OTHER, StatusCode::SEE_OTHER]);
    let logs = buffer.text();
    for text in [FILE_NAME, "ana-maria"] {
        assert!(!logs.contains(text), "the logs hold {text:?}:\n{logs}");
    }
    let uploads: Vec<_> = buffer
        .lines()
        .into_iter()
        .filter(|line| line["message"] == "an Avatar upload was answered")
        .collect();
    assert_eq!(uploads.len(), 2, "{logs}");
    let set = &uploads[0];
    assert_eq!(set["outcome"], "set");
    assert_eq!(set["bytes_in"], Value::from(picture("small.webp").len()));
    assert!(set["bytes_out"].as_u64().unwrap() > 0, "{set:?}");
    assert!(set["decode_ms"].is_u64(), "{set:?}");
    assert_eq!(set["member_id"], ana.member.id().to_string());
    let refused = &uploads[1];
    assert_eq!(refused["outcome"], "unreadable");
    assert_eq!(refused["bytes_out"], 0);
}

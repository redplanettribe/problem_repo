//! What adding an **Image** leaves in the logs, through the router and the same subscriber the
//! `backend` binary installs, writing to a buffer.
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
    Buffer, NODE_PEER, Site, from_the_site, image_form, logged_in_member, multipart_type, picture,
};

/// A file name that names a person, as a phone's may.
const FILE_NAME: &str = "IMG_ana-maria-perez-en-su-casa.jpg";

/// A description no other line holds.
const DESCRIPTION: &str = "La vereda rota frente a la tienda";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_upload_is_logged_with_its_outcome_sizes_and_decode_time_and_never_its_name_or_description(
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
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing an upload logs at any level holds them.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let site = Site::new(&pool);
    let mut statuses = Vec::new();
    for file in ["small.webp", "not-a-picture.jpg"] {
        let request = from_the_site(Method::POST, "/api/v1/problems/1/images")
            .header(header::CONTENT_TYPE, multipart_type())
            .header(header::COOKIE, &ana.cookie)
            .body(Body::from(image_form(
                DESCRIPTION,
                FILE_NAME,
                &picture(file),
            )))
            .unwrap();
        statuses.push(site.send_from(NODE_PEER, request).await.status);
    }
    drop(guard);

    assert_eq!(statuses, [StatusCode::SEE_OTHER, StatusCode::SEE_OTHER]);
    let logs = buffer.text();
    for text in [FILE_NAME, "ana-maria", DESCRIPTION, "vereda"] {
        assert!(!logs.contains(text), "the logs hold {text:?}:\n{logs}");
    }
    let uploads: Vec<_> = buffer
        .lines()
        .into_iter()
        .filter(|line| line["message"] == "an Image upload was answered")
        .collect();
    assert_eq!(uploads.len(), 2, "{logs}");
    let added = &uploads[0];
    assert_eq!(added["outcome"], "added");
    assert_eq!(added["bytes_in"], Value::from(picture("small.webp").len()));
    assert!(added["bytes_out"].as_u64().unwrap() > 0, "{added:?}");
    assert!(added["decode_ms"].is_u64(), "{added:?}");
    assert_eq!(added["number"], 1);
    assert_eq!(added["member_id"], ana.member.id().to_string());
    let refused = &uploads[1];
    assert_eq!(refused["outcome"], "unreadable");
    assert_eq!(refused["bytes_out"], 0);
}

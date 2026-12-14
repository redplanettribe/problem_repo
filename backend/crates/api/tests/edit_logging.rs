//! What editing a **Problem** leaves in the logs, through the router and the same subscriber
//! the `backend` binary installs, writing to a buffer: never its text, **Categories** or
//! **Tags**.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;

use common::{Buffer, NODE_PEER, Site, from_the_site, logged_in_member};

const TITLE: &str = "Falta alumbrado en el parque";
const DESCRIPTION: &str = "Desde marzo no hay luz.";
const PLACE: &str = "Parque de Chillogallo";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_is_logged_with_the_member_and_the_number_and_never_the_text_before_or_after(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO problems (title, description, place, posted_by) VALUES ($1, $2, $3, $4)",
    )
    .bind(TITLE)
    .bind(DESCRIPTION)
    .bind(PLACE)
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, so nothing an edit logs at any level holds text.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));

    let request = from_the_site(Method::POST, "/api/v1/problems/1/edit")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(
            "title=Baches+en+la+calle+Larga&description=Hay+baches+grandes.&place=Quito+Sur\
             &category=medio-ambiente&category=tramites&tags=Ciclov%C3%ADa+Norte%2C+Floresta",
        ))
        .unwrap();
    let status = Site::new(&pool).send_from(NODE_PEER, request).await.status;
    let refused = from_the_site(Method::POST, "/api/v1/problems/1/edit")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(
            "title=Baches&description=Hay+baches.&category=tramites\
             &tags=Rinc%C3%B3n+Sur%2C+%23Mariscal",
        ))
        .unwrap();
    let refused = Site::new(&pool).send_from(NODE_PEER, refused).await;
    drop(guard);

    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(
        refused
            .header(header::LOCATION)
            .ends_with("/editar?error=etiqueta-forma&etiqueta=%23Mariscal"),
        "{}",
        refused.header(header::LOCATION)
    );
    let logs = buffer.text();
    for text in [
        TITLE,
        DESCRIPTION,
        PLACE,
        "alumbrado",
        "Chillogallo",
        "Baches",
        "baches",
        "Quito Sur",
        "medio-ambiente",
        "Medio ambiente",
        "tramites",
        "Trámites",
        "Ciclov",
        "ciclov",
        "Floresta",
        "floresta",
        "Rinc",
        "rinc",
        "Mariscal",
        "mariscal",
    ] {
        assert!(!logs.contains(text), "{text:?} in {logs}");
    }
    let edit = buffer
        .lines()
        .into_iter()
        .find(|line| line["message"] == "a Member edited a Problem")
        .unwrap_or_else(|| panic!("the edit is logged: {logs}"));
    assert_eq!(edit["member_id"], ana.member.id().to_string().as_str());
    assert_eq!(edit["number"], 1);
}

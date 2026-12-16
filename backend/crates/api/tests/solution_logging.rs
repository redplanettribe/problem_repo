//! What posting a **Solution**, reading it, editing it, saying that it addresses another
//! **Problem**, undoing that and removing it leave in the logs, through the router and the same
//! subscriber the `backend` binary installs, writing to a buffer.
//!
//! A binary of its own with one test: the subscriber is the test thread's default, and tracing
//! caches per call site whether anything listens, so tests running beside it on other threads
//! without one could hide its lines.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{LogFormat, MemberToBlock, block_by_username, subscriber};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use sqlx::PgPool;

use common::{Buffer, LoggedIn, NODE_PEER, Site, from_the_site, logged_in_member, send};

const POST: &str = "/api/v1/problems/1/solutions";
const REPOSITORY: &str = "repository=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura";

/// `member` posts `body` to `uri`, a form of the site.
async fn press(pool: &PgPool, member: &LoggedIn, uri: &str, body: String) {
    let request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body))
        .unwrap();
    let response = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_is_posted_or_said_is_logged_by_its_numbers_and_no_line_holds_what_the_solution_is(
    pool: PgPool,
) {
    sqlx::query(
        "INSERT INTO problems (title, description)
         VALUES ('Falta alumbrado en el parque', 'Desde marzo no hay luz.'),
                ('No pasa el bus', 'Desde mayo.'), ('Sin agua', 'Desde ayer.')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let jose = logged_in_member(&pool, "José").await;
    let jose_id = jose.member.id().as_uuid().to_string();
    let buffer = Buffer::default();
    let writer = buffer.clone();
    // At `debug`, below production's `info`, with sqlx's lines, which name statements and never
    // what is bound to them.
    let guard = tracing::subscriber::set_default(subscriber(LogFormat::Json, "debug", move || {
        writer.clone()
    }));
    let filled =
        format!("{REPOSITORY}&name=Mapita&description=Camiones&where_to_use=uso.example.org");

    press(
        &pool,
        &jose,
        &format!("{POST}/check"),
        REPOSITORY.to_owned(),
    )
    .await;
    // Refused for its address, posted, and repeated.
    let refused = filled.replace("uso.", "ftp%3A%2F%2Fuso.");
    for form in [&refused, &filled, &filled] {
        press(&pool, &jose, POST, form.clone()).await;
    }
    for uri in [POST, "/api/v1/solutions/1"] {
        let read = send(&pool, Method::GET, uri, None).await;
        assert_eq!(read.status, StatusCode::OK);
    }
    // Edited, refused for its address, and left as it is.
    let edit = "/api/v1/solutions/1/edit";
    let edited = "name=Plano&description=Volquetas&where_to_use=ahora.example.org";
    for form in [
        edited,
        &edited.replace("ahora.", "ftp%3A%2F%2Fahora."),
        edited,
    ] {
        press(&pool, &jose, edit, form.to_owned()).await;
    }
    // Another Repository within the minute is refused by the cap, at both steps.
    let another = filled
        .replace("github.com", "codeberg.org")
        .replace("mapa-basura", "cortes-de-agua");
    press(&pool, &jose, &format!("{POST}/check"), another.clone()).await;
    press(&pool, &jose, POST, another).await;
    // Said of the second Problem and undone, then refused by the cap within the minute.
    for action in [
        "2/solutions/1/address",
        "2/solutions/1/withdraw",
        "3/solutions/1/address",
    ] {
        let uri = format!("/api/v1/problems/{action}");
        press(&pool, &jose, &uri, String::new()).await;
    }
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    press(&pool, &jose, POST, filled).await;
    let say = "/api/v1/problems/3/solutions/1/address";
    press(&pool, &jose, say, String::new()).await;
    press(&pool, &jose, edit, edited.to_owned()).await;
    // A Blocked Member still removes theirs; the second press finds it removed.
    for _ in 0..2 {
        let remove = "/api/v1/solutions/1/remove";
        press(&pool, &jose, remove, String::new()).await;
    }
    drop(guard);

    let logged = buffer.text();
    assert_eq!(
        logged.matches("request finished").count(),
        19,
        "every request is logged: {logged}"
    );
    for part in [
        "minka-ec",
        "mapa-basura",
        "cortes-de-agua",
        "Mapita",
        "Camiones",
        "uso.",
        "Plano",
        "plano",
        "Volquetas",
        "ahora.",
    ] {
        assert!(!logged.contains(part), "{part}: {logged}");
    }
    for (message, times) in [
        ("a Member posted a Solution", 1),
        ("a Member edited a Solution", 1),
        ("a Blocked Member's edit of a Solution was refused", 1),
        ("a Solution was refused by a posting cap", 2),
        ("a Blocked Member's Solution was refused", 1),
        (
            "a statement that a Solution addresses a Problem was refused by its cap",
            1,
        ),
        ("a Blocked Member's statement was refused", 1),
        ("a Member removed a Solution", 1),
    ] {
        let lines: Vec<_> = logged
            .lines()
            .filter(|line| line.contains(message))
            .collect();
        assert_eq!(lines.len(), times, "{message}: {logged}");
        assert!(lines[0].contains(&jose_id), "{}", lines[0]);
    }
    // Who said it is shown to nobody, so the line does not name them.
    for message in [
        "a Member said that a Solution addresses a Problem",
        "a Solution is no longer said to address a Problem",
    ] {
        let lines: Vec<_> = logged
            .lines()
            .filter(|line| line.contains(message))
            .collect();
        assert_eq!(lines.len(), 1, "{message}: {logged}");
        assert!(!lines[0].contains(&jose_id), "{}", lines[0]);
    }
    let removal = buffer
        .lines()
        .into_iter()
        .find(|line| line["message"] == "a Member removed a Solution")
        .unwrap();
    assert_eq!(removal["number"], 1);
    assert_eq!(removal["statements"], 1);
    assert_eq!(removal["reports"], 0);
}

//! A **Member** editing a **Solution** they posted, on a freshly migrated Postgres per test: the
//! form route, where each outcome sends the browser, and what the read of the **Solution** then
//! shows. Time moves by rewriting the timestamps; nothing sleeps.
//!
//! What an edit leaves in the logs is in `solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, send,
    until_a_statement_waits,
};

/// The page of the **Solution** each test edits, numbered 1, and its edit page.
const PAGE: &str = "/soluciones/1-mapa-de-la-basura";
const EDIT_PAGE: &str = "/soluciones/1-mapa-de-la-basura/editar";

/// The form that renames it, changes its description and moves where to use it.
const REWRITTEN: &str = "name=++Plano+de%09la+basura+&description=Uno.%0D%0A%0D%0A%0D%0ADos.&where_to_use=Plano.example.org";

/// The form as it is stored, but for how it is spaced.
const AS_STORED: &str =
    "name=+Mapa++de+la+basura&description=As%C3%AD.%0D%0A&where_to_use=mapa.example.org";

/// José, logged in, and the **Solution** numbered 1, posted by him an hour ago.
async fn jose_and_his_solution(pool: &PgPool) -> LoggedIn {
    let jose = logged_in_member(pool, "José").await;
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, licence, name, description,
                                where_to_use, posted_by, created_at, updated_at)
         VALUES ('github.com', 42, 'minka-ec/mapa-basura', 'MIT', 'Mapa de la basura', 'Así.',
                 'https://mapa.example.org', $1, now() - interval '1 hour',
                 now() - interval '1 hour')",
    )
    .bind(jose.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
    jose
}

/// A browser on the site saving the edit form of the **Solution** at `number` with `body`, as
/// `cookie`'s Member, or as nobody.
fn saving(number: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, &format!("/api/v1/solutions/{number}/edit"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(body.to_owned())).unwrap()
}

/// `member` saves the edit form of the **Solution** numbered 1 with `body`.
async fn edit(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    let request = saving("1", body, Some(&member.cookie));
    Site::new(pool).send_from(NODE_PEER, request).await
}

async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement).execute(pool).await.unwrap();
}

async fn hide_it(pool: &PgPool) {
    run(
        pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'",
    )
    .await;
}

async fn block(pool: &PgPool, username: &str) {
    let block = MemberToBlock::read(username, "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The whole row of the **Solution**, so a test sees any column that moved.
async fn stored(pool: &PgPool) -> Value {
    sqlx::query_scalar("SELECT to_jsonb(solutions) FROM solutions WHERE number = 1")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// What `member` reads of the **Solution**.
async fn read(pool: &PgPool, member: &LoggedIn) -> Value {
    let uri = "/api/v1/solutions/1";
    let read = send(pool, Method::GET, uri, Some(&member.cookie)).await;
    assert_eq!(read.status, StatusCode::OK);
    read.body
}

/// What the sitemap lists of the **Solution**, the only one there is.
async fn in_the_sitemap(pool: &PgPool) -> Value {
    let sitemap = send(pool, Method::GET, "/api/v1/solutions/sitemap", None).await;
    assert_eq!(sitemap.status, StatusCode::OK);
    sitemap.body["solutions"][0].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_saves_and_the_read_shows_the_new_text_and_when_it_was_edited(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    let before = read(&pool, &jose).await;

    let response = edit(&pool, &jose, REWRITTEN).await;

    assert_sent_to(&response, "/soluciones/1-plano-de-la-basura?aviso=editado");
    let after = read(&pool, &jose).await;
    assert_eq!(after["name"], "Plano de la basura");
    assert_eq!(after["slug"], "plano-de-la-basura");
    assert_eq!(after["description"], "Uno.\n\nDos.");
    assert_eq!(after["whereToUse"], "https://plano.example.org");
    assert_eq!(before["editedAt"], Value::Null);
    let edited_just_now: bool = sqlx::query_scalar(
        "SELECT edited_at > now() - interval '1 minute' AND updated_at = edited_at FROM solutions",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(edited_just_now, "{}", stored(&pool).await);
    assert!(after["editedAt"].is_string(), "{after}");
    assert_eq!(after["createdAt"], before["createdAt"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_saved_edit_moves_the_sitemaps_entry_to_the_new_address_and_last_change(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    let before = in_the_sitemap(&pool).await;

    edit(&pool, &jose, REWRITTEN).await;

    let after = in_the_sitemap(&pool).await;
    assert_eq!(before["slug"], "mapa-de-la-basura");
    assert_eq!(after["slug"], "plano-de-la-basura");
    assert_ne!(after["updatedAt"], before["updatedAt"]);
    assert_eq!(after["updatedAt"], read(&pool, &jose).await["editedAt"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn where_to_use_it_is_cleared_added_and_changed(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;

    for (field, stored) in [
        ("", Value::Null),
        (
            "&where_to_use=uno.example.org",
            json!("https://uno.example.org"),
        ),
        (
            "&where_to_use=dos.example.org",
            json!("https://dos.example.org"),
        ),
        ("&where_to_use=+", Value::Null),
    ] {
        let body = format!("name=Mapa+de+la+basura&description=As%C3%AD.{field}");

        let response = edit(&pool, &jose, &body).await;

        assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
        assert_eq!(read(&pool, &jose).await["whereToUse"], stored, "{field}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_save_that_changes_nothing_once_cleaned_is_answered_as_saved_and_writes_nothing(
    pool: PgPool,
) {
    let jose = jose_and_his_solution(&pool).await;
    let before = stored(&pool).await;

    let response = edit(&pool, &jose, AS_STORED).await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    assert_eq!(stored(&pool).await, before);
    assert_eq!(read(&pool, &jose).await["editedAt"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_repository_is_the_same_after_any_edit_even_one_that_sends_another(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    let before = stored(&pool).await;
    let forged = "&repository=https%3A%2F%2Fcodeberg.org%2Fminka-ec%2Fcortes-de-agua\
                  &host=codeberg.org&host_repository_id=7&path=otra%2Fcosa&licence=GPL-3.0-only";

    let unchanged = edit(&pool, &jose, &format!("{AS_STORED}{forged}")).await;
    let untouched = stored(&pool).await;
    let saved = edit(&pool, &jose, &format!("{REWRITTEN}{forged}")).await;

    assert_sent_to(&unchanged, &format!("{PAGE}?aviso=editado"));
    assert_eq!(untouched, before);
    assert_sent_to(&saved, "/soluciones/1-plano-de-la-basura?aviso=editado");
    let after = stored(&pool).await;
    assert_eq!(after["name"], "Plano de la basura");
    for column in ["host", "host_repository_id", "path", "licence"] {
        assert_eq!(after[column], before[column], "{column}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_text_rule_refused_returns_to_the_edit_with_its_code_and_changes_nothing(
    pool: PgPool,
) {
    let jose = jose_and_his_solution(&pool).await;
    let before = stored(&pool).await;
    let long_name = format!("name={}&description=Algo.", "a".repeat(121));
    let long_description = format!("name=Algo&description={}", "a".repeat(5_001));
    let long_address = format!("example.org%2F{}", "a".repeat(200));
    let used_at = |address: &str| format!("name=Algo&description=Algo.&where_to_use={address}");
    for (body, code) in [
        ("name=+&description=Algo.".to_owned(), "nombre"),
        ("description=Algo.".to_owned(), "nombre"),
        (long_name, "nombre-largo"),
        ("name=Algo&description=%0A+%0A".to_owned(), "descripcion"),
        (long_description, "descripcion-larga"),
        (used_at("example.org%2Fun+mapa"), "uso-espacios"),
        (used_at("http%3A%2F%2Fexample.org"), "uso-https"),
        (
            used_at("https%3A%2F%2Fana%40example.org"),
            "uso-credenciales",
        ),
        (used_at("192.0.2.1"), "uso-ip"),
        (used_at("localhost"), "uso-dominio"),
        (used_at(&long_address), "uso-largo"),
    ] {
        let response = edit(&pool, &jose, &body).await;

        assert_sent_to(&response, &format!("{EDIT_PAGE}?error={code}"));
        assert_eq!(stored(&pool).await, before, "{code}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_nothing_changes(pool: PgPool) {
    jose_and_his_solution(&pool).await;
    let before = stored(&pool).await;

    let request = saving("1", REWRITTEN, None);
    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_sent_to(&response, "/entrar?destino=solucion-1");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_is_sent_to_accept_it_and_nothing_changes(
    pool: PgPool,
) {
    let jose = jose_and_his_solution(&pool).await;
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version - 1",
    )
    .await;
    let before = stored(&pool).await;

    let response = edit(&pool, &jose, REWRITTEN).await;

    assert_sent_to(&response, "/privacidad/aceptar");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_sent_to_the_edit_page_whoever_posted_it_and_nothing_changes(
    pool: PgPool,
) {
    let jose = jose_and_his_solution(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    block(&pool, "José").await;
    block(&pool, "Ana").await;
    let before = stored(&pool).await;

    for member in [&jose, &ana] {
        let response = edit(&pool, member, REWRITTEN).await;

        assert_sent_to(&response, &format!("{EDIT_PAGE}?error=bloqueado"));
        assert_eq!(stored(&pool).await, before);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_sent_to_the_bare_address_and_nothing_changes(pool: PgPool) {
    jose_and_his_solution(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    let before = stored(&pool).await;

    // A blank name too: that it is not hers answers first.
    for body in [REWRITTEN, "name="] {
        let response = edit(&pool, &ana, body).await;

        assert_sent_to(&response, "/soluciones/1");
        assert_eq!(stored(&pool).await, before);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_posted_by_nobody_and_a_number_none_has_are_no_solution(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    run(&pool, "UPDATE solutions SET posted_by = NULL").await;
    let before = stored(&pool).await;

    for number in ["1", "2"] {
        let request = saving(number, REWRITTEN, Some(&jose.cookie));
        let response = Site::new(&pool).send_from(NODE_PEER, request).await;

        assert_sent_to(&response, &format!("/soluciones/{number}"));
    }
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_of_a_hidden_solution_is_sent_to_its_page_and_nothing_changes(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    hide_it(&pool).await;
    let before = stored(&pool).await;

    // A blank name too: that it is Hidden answers first.
    for body in [REWRITTEN, "name="] {
        let response = edit(&pool, &jose, body).await;

        assert_sent_to(&response, &format!("{PAGE}?error=edicion-oculto"));
        assert_eq!(stored(&pool).await, before);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_hidden_while_it_is_edited_stays_as_it_was(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    let mut hide = pool.begin().await.unwrap();
    sqlx::query("UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'")
        .execute(&mut *hide)
        .await
        .unwrap();

    let (response, ()) = tokio::join!(edit(&pool, &jose, REWRITTEN), async {
        until_a_statement_waits(&pool).await;
        hide.commit().await.unwrap();
    });

    assert_sent_to(&response, &format!("{PAGE}?error=edicion-oculto"));
    assert_eq!(stored(&pool).await["name"], "Mapa de la basura");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn of_two_edits_at_once_the_last_one_wins_whole(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    let mut first = pool.begin().await.unwrap();
    sqlx::query("UPDATE solutions SET name = 'Otro', where_to_use = NULL, edited_at = now()")
        .execute(&mut *first)
        .await
        .unwrap();

    // As it was before the first one: judged against what that one leaves, it is a change.
    let (response, ()) = tokio::join!(edit(&pool, &jose, AS_STORED), async {
        until_a_statement_waits(&pool).await;
        first.commit().await.unwrap();
    });

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    let solution = read(&pool, &jose).await;
    assert_eq!(solution["name"], "Mapa de la basura");
    assert_eq!(solution["whereToUse"], "https://mapa.example.org");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_counts_toward_no_cap(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    run(
        &pool,
        "INSERT INTO problems (title, description) VALUES ('No pasa el bus', 'Desde mayo.')",
    )
    .await;
    edit(&pool, &jose, REWRITTEN).await;
    edit(&pool, &jose, AS_STORED).await;

    let repository = "repository=https%3A%2F%2Fcodeberg.org%2Fminka-ec%2Fcortes-de-agua";
    let form = format!("{repository}&name=Cortes&description=Avisa.");
    let mut posted = None;
    for step in ["solutions/check", "solutions"] {
        let request = from_the_site(Method::POST, &format!("/api/v1/problems/1/{step}"))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::COOKIE, &jose.cookie)
            .body(Body::from(form.clone()))
            .unwrap();
        posted = Some(Site::new(&pool).send_from(NODE_PEER, request).await);
    }

    // One Solution in his first day, posted an hour ago: one more fits, and the minute is free.
    assert_sent_to(
        &posted.unwrap(),
        "/problemas/1-no-pasa-el-bus?aviso=solucion-publicada",
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_from_another_origin_is_refused_and_nothing_changes(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;
    let before = stored(&pool).await;
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/solutions/1/edit")
        .header("sec-fetch-site", "cross-site")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from(REWRITTEN))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_not_a_number_is_a_plain_404(pool: PgPool) {
    let jose = jose_and_his_solution(&pool).await;

    for number in ["uno", "01", "-1", "1-mapa-de-la-basura"] {
        let request = saving(number, REWRITTEN, Some(&jose.cookie));
        let response = Site::new(&pool).send_from(NODE_PEER, request).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
    }
}

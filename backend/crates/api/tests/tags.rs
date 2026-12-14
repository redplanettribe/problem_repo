//! The **Tags** a **Member** types when posting a **Problem**, on a freshly migrated Postgres
//! per test: the ones created and the ones reused, the form's refusals, the read that carries
//! them, and the order the form's checks come in.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode, header};
use serde_json::json;
use sqlx::PgPool;

use common::{TestResponse, logged_in_member, post_problem_as, send};

/// A Problem's text and Category, which every post here adds its Tags to.
const FILED: &str = "title=Falta+alumbrado+en+el+parque\
                     &description=Desde+marzo+no+hay+luz.\
                     &category=seguridad";

/// The page of the first Problem posted, which says it was posted.
const FIRST_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque?aviso=publicado";

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    // `table` is one of this file's own literals.
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Every **Tag's** row, as its folded and display forms, by folded form.
async fn stored_tags(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as("SELECT folded, display FROM tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problems_tags_are_stored_and_read_in_lowercase_alphabetical_by_folded_form(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    // "árbol" sorts before "buses" once folded, though its first byte sorts after.
    let body = format!("{FILED}&tags=Buses%2C+%C3%81rbol+ca%C3%ADdo%2C+la++Floresta%2C+");

    let response = post_problem_as(&pool, &ana, &body).await;

    assert_sent_to(&response, FIRST_PAGE);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(
        read.body["tags"],
        json!(["árbol caído", "buses", "la floresta"])
    );
    assert_eq!(
        stored_tags(&pool).await,
        [
            ("arbol caido".to_owned(), "árbol caído".to_owned()),
            ("buses".to_owned(), "buses".to_owned()),
            ("la floresta".to_owned(), "la floresta".to_owned()),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_with_no_tags_is_posted_and_read_with_none(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;

    let without_field = post_problem_as(&pool, &ana, FILED).await;

    assert_sent_to(&without_field, FIRST_PAGE);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(read.body["tags"], json!([]));
    assert_eq!(count(&pool, "tags").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_typed_in_another_spelling_of_one_that_exists_reuses_it_and_its_first_display_form(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    post_problem_as(&pool, &ana, &format!("{FILED}&tags=Ciclov%C3%ADa")).await;
    let betos = "title=Sin+ciclov%C3%ADa+en+la+Shyris&description=Nada.&category=movilidad\
                 &tags=CICLOVIA%2C+ciclov%C3%ADa";

    let response = post_problem_as(&pool, &beto, betos).await;

    assert_sent_to(
        &response,
        "/problemas/2-sin-ciclovia-en-la-shyris?aviso=publicado",
    );
    assert_eq!(
        stored_tags(&pool).await,
        [("ciclovia".to_owned(), "ciclovía".to_owned())]
    );
    let read = send(&pool, Method::GET, "/api/v1/problems/2", None).await;
    assert_eq!(read.body["tags"], json!(["ciclovía"]));
    assert_eq!(count(&pool, "problem_tags").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn seven_tags_land_on_the_form_with_their_code_and_store_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let body = format!("{FILED}&tags=uno%2Cdos%2Ctres%2Ccuatro%2Ccinco%2Cseis%2Csiete");

    let response = post_problem_as(&pool, &ana, &body).await;

    assert_sent_to(&response, "/publicar?error=etiquetas-demasiadas");
    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(count(&pool, "tags").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_out_of_shape_lands_on_the_form_naming_the_first_and_stores_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let body = format!("{FILED}&tags=buses%2C+%23Quito+Sur%2C+x");

    let response = post_problem_as(&pool, &ana, &body).await;

    assert_sent_to(
        &response,
        "/publicar?error=etiqueta-forma&etiqueta=%23Quito%20Sur",
    );
    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(count(&pool, "tags").await, 0);
    assert_eq!(count(&pool, "problem_categories").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_checks_come_in_the_order_title_description_place_categories_tags(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let long_place = "a".repeat(81);
    let bad_tags = "tags=%23uno";
    let cases = [
        (
            format!("title=&description=&place={long_place}&{bad_tags}"),
            "titulo",
        ),
        (
            format!("title=Uno&description=&place={long_place}&{bad_tags}"),
            "descripcion",
        ),
        (
            format!("title=Uno&description=Uno.&place={long_place}&{bad_tags}"),
            "lugar-largo",
        ),
        (
            format!("title=Uno&description=Uno.&{bad_tags}"),
            "categoria",
        ),
        (
            format!("title=Uno&description=Uno.&category=salud&{bad_tags}"),
            "etiqueta-forma&etiqueta=%23uno",
        ),
    ];

    for (body, code) in cases {
        let response = post_problem_as(&pool, &ana, &body).await;

        assert_sent_to(&response, &format!("/publicar?error={code}"));
    }
    assert_eq!(count(&pool, "problems").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_posts_at_once_with_the_same_new_tags_leave_one_row_each_and_both_carry_them(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let beto = logged_in_member(&pool, "Beto").await;
    // The same two new Tags, typed in opposite orders.
    let anas = format!("{FILED}&tags=Ciclov%C3%ADa%2C+Buses");
    let betos = "title=Sin+buses+de+noche&description=Nada.&category=movilidad\
                 &tags=buses%2C+ciclovia";

    let (first, second) = tokio::join!(
        post_problem_as(&pool, &ana, &anas),
        post_problem_as(&pool, &beto, betos),
    );

    assert_eq!(first.status, StatusCode::SEE_OTHER);
    assert_eq!(second.status, StatusCode::SEE_OTHER);
    assert_eq!(count(&pool, "problems").await, 2);
    assert_eq!(count(&pool, "tags").await, 2);
    assert_eq!(count(&pool, "problem_tags").await, 4);
}

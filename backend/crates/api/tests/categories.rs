//! The **Categories** a **Problem** is filed under when a **Member** posts it, on a freshly
//! migrated Postgres per test: the list of them, the form's refusals, and the reads that carry
//! them.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{TestResponse, logged_in_member, post_problem_as, send};

/// A Problem's text, which every post here adds its Categories to.
const TEXT: &str = "title=Falta+alumbrado+en+el+parque&description=Desde+marzo+no+hay+luz.";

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

/// The slugs of the **Categories** in `categories`, a read's field, in its order.
fn slugs(categories: &Value) -> Vec<&str> {
    categories
        .as_array()
        .unwrap()
        .iter()
        .map(|category| category["slug"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_twelve_categories_are_read_by_anyone_in_the_lists_order_with_slug_and_name(
    pool: PgPool,
) {
    let response = send(&pool, Method::GET, "/api/v1/problems/categories", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!([
            { "slug": "movilidad", "name": "Movilidad y transporte" },
            { "slug": "seguridad", "name": "Seguridad" },
            { "slug": "basura", "name": "Basura y reciclaje" },
            { "slug": "servicios-basicos", "name": "Agua y servicios básicos" },
            { "slug": "espacio-publico", "name": "Espacio público" },
            { "slug": "salud", "name": "Salud" },
            { "slug": "educacion", "name": "Educación" },
            { "slug": "medio-ambiente", "name": "Medio ambiente" },
            { "slug": "tramites", "name": "Trámites y gobierno" },
            { "slug": "economia", "name": "Economía y empleo" },
            { "slug": "comunidad", "name": "Comunidad y cultura" },
            { "slug": "otro", "name": "Otro" },
        ])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_filed_under_one_category_is_answered_with_its_page_and_read_with_it(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;

    let response = post_problem_as(&pool, &ana, &format!("{TEXT}&category=salud")).await;

    assert_sent_to(&response, FIRST_PAGE);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(
        read.body["categories"],
        json!([{ "slug": "salud", "name": "Salud" }])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_filed_under_three_is_read_with_them_in_the_lists_order_whatever_order_ticked(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let body = format!("{TEXT}&category=educacion&category=movilidad&category=salud");

    let response = post_problem_as(&pool, &ana, &body).await;

    assert_sent_to(&response, FIRST_PAGE);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(
        slugs(&read.body["categories"]),
        ["movilidad", "salud", "educacion"]
    );
    assert_eq!(read.body["categories"][2]["name"], "Educación");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_broken_rule_of_the_categories_lands_on_the_form_with_its_code_and_stores_nothing(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let cases = [
        ("", "categoria"),
        ("&category=", "categoria"),
        ("&category=inventada", "categoria"),
        (
            "&category=movilidad&category=seguridad&category=basura&category=salud",
            "categorias-demasiadas",
        ),
        ("&category=otro&category=salud", "categoria-otro"),
    ];

    for (categories, code) in cases {
        let response = post_problem_as(&pool, &ana, &format!("{TEXT}{categories}")).await;

        assert_sent_to(&response, &format!("/publicar?error={code}"));
    }
    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(count(&pool, "problem_categories").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_slug_the_list_does_not_hold_counts_as_not_ticked(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let body = format!("{TEXT}&category=otro&category=inventada");

    let response = post_problem_as(&pool, &ana, &body).await;

    assert_sent_to(&response, FIRST_PAGE);
    let read = send(&pool, Method::GET, "/api/v1/problems/1", None).await;
    assert_eq!(slugs(&read.body["categories"]), ["otro"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_and_the_search_carry_each_problems_categories_and_the_public_page_neither_field(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let body = format!("{TEXT}&category=seguridad&category=movilidad&tags=parque");
    post_problem_as(&pool, &ana, &body).await;
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Sin agua', 'Desde ayer.')")
        .execute(&pool)
        .await
        .unwrap();

    let list = send(&pool, Method::GET, "/api/v1/problems", None).await;
    let search = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=alumbrado",
        None,
    )
    .await;
    let public_page = send(&pool, Method::GET, "/api/v1/members/ana/problems", None).await;

    let items = list.body["items"].as_array().unwrap();
    assert_eq!(items[0]["title"], "Sin agua");
    assert_eq!(items[0]["categories"], json!([]));
    assert_eq!(slugs(&items[1]["categories"]), ["movilidad", "seguridad"]);
    assert_eq!(
        slugs(&search.body["items"][0]["categories"]),
        ["movilidad", "seguridad"]
    );
    for item in items.iter().chain(search.body["items"].as_array().unwrap()) {
        assert!(item.get("tags").is_none(), "{item}");
    }
    let posted = &public_page.body["problems"]["items"][0];
    assert_eq!(posted["title"], "Falta alumbrado en el parque");
    assert!(posted.get("categories").is_none(), "{posted}");
    assert!(posted.get("tags").is_none(), "{posted}");
}

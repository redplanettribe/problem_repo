//! The list of **Problems** narrowed by a **Category** and a **Tag**, and the reads beside it:
//! the popular Tags the forms hint and the Categories the sitemap lists, on a freshly migrated
//! Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{ProblemToHide, hide_problem_by_number, problem_number_given, unhide_problem_by_number};
use axum::http::{Method, StatusCode};
use domain::problems::Tag;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use common::{TestResponse, logged_in_member, post_problem_as, send};

/// Stores a Problem titled `title`, posted `day` days into 2026 by nobody, filed under
/// `categories` and carrying `tags` as typed, the way posting stores them: a Tag that folds
/// like one stored is that one. Problems are numbered in the order stored, from 1.
async fn store_problem(pool: &PgPool, title: &str, day: i32, categories: &[&str], tags: &[&str]) {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO problems (title, description, created_at, updated_at)
         VALUES ($1, 'Lo cuenta un vecino.',
                 timestamptz '2026-01-01 00:00:00Z' + $2 * interval '1 day',
                 timestamptz '2026-01-01 00:00:00Z' + $2 * interval '1 day')
         RETURNING id",
    )
    .bind(title)
    .bind(day)
    .fetch_one(pool)
    .await
    .unwrap();
    for slug in categories {
        sqlx::query("INSERT INTO problem_categories (problem_id, category_slug) VALUES ($1, $2)")
            .bind(id)
            .bind(slug)
            .execute(pool)
            .await
            .unwrap();
    }
    for typed in tags {
        let tag = Tag::new(typed).unwrap();
        let tag_id: Uuid = sqlx::query_scalar(
            "INSERT INTO tags (id, folded, display) VALUES ($1, $2, $3)
             ON CONFLICT (folded) DO UPDATE SET folded = EXCLUDED.folded
             RETURNING id",
        )
        .bind(Uuid::now_v7())
        .bind(tag.folded())
        .bind(tag.display())
        .fetch_one(pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO problem_tags (problem_id, tag_id) VALUES ($1, $2)")
            .bind(id)
            .bind(tag_id)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// What `backend problem hide --number <number> --reason spam` runs.
async fn hide(pool: &PgPool, number: &str) {
    let problem = ProblemToHide::read(number, "spam", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

/// What `backend problem unhide --number <number>` runs.
async fn unhide(pool: &PgPool, number: &str) {
    unhide_problem_by_number(pool, problem_number_given(number).unwrap())
        .await
        .unwrap();
}

/// A **Vote** from a new Member on the Problem numbered `number`, `count` times over.
async fn vote_for(pool: &PgPool, number: i64, count: usize) {
    for voter in 0..count {
        let member = logged_in_member(pool, &format!("votante{number}x{voter}")).await;
        sqlx::query(
            "INSERT INTO votes (problem_id, member_id, cast_at)
             SELECT id, $2, now() FROM problems WHERE number = $1",
        )
        .bind(number)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
    }
}

/// The list with `query`, read by whoever `cookie` logs in, or by nobody.
async fn list_as(pool: &PgPool, query: &str, cookie: Option<&str>) -> TestResponse {
    send(
        pool,
        Method::GET,
        &format!("/api/v1/problems?{query}"),
        cookie,
    )
    .await
}

async fn list(pool: &PgPool, query: &str) -> TestResponse {
    list_as(pool, query, None).await
}

fn titles(body: &Value) -> Vec<&str> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

/// Three Problems under `movilidad`, one of them under `salud` too, one under `salud` alone and
/// one under none, as from before Categories existed: oldest first, numbered 1 to 5.
async fn store_a_catalogue(pool: &PgPool) {
    store_problem(
        pool,
        "Buses llenos",
        1,
        &["movilidad"],
        &["Buses", "La Floresta"],
    )
    .await;
    store_problem(
        pool,
        "Ciclovía rota",
        2,
        &["movilidad", "salud"],
        &["ciclovía"],
    )
    .await;
    store_problem(
        pool,
        "Semáforo apagado",
        3,
        &["movilidad"],
        &["la floresta"],
    )
    .await;
    store_problem(pool, "Centro de salud cerrado", 4, &["salud"], &["buses"]).await;
    store_problem(pool, "Bache de antes", 5, &[], &["buses"]).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_narrowed_by_a_category_holds_only_its_problems_and_names_it(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "category=movilidad").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        titles(&response.body),
        ["Semáforo apagado", "Ciclovía rota", "Buses llenos"]
    );
    assert_eq!(response.body["total"], 3);
    assert_eq!(
        response.body["category"],
        json!({ "slug": "movilidad", "name": "Movilidad y transporte" })
    );
    assert_eq!(response.body["tag"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_narrowed_by_a_tag_in_any_spelling_holds_its_problems_and_names_its_display_form(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    for spelling in ["ciclov%C3%ADa", "CICLOVIA", "Ciclovia", "%20ciclovia%20"] {
        let response = list(&pool, &format!("tag={spelling}")).await;

        assert_eq!(response.status, StatusCode::OK, "{spelling}");
        assert_eq!(titles(&response.body), ["Ciclovía rota"], "{spelling}");
        assert_eq!(response.body["tag"], "ciclovía", "{spelling}");
        assert_eq!(response.body["category"], Value::Null, "{spelling}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_and_a_tag_narrow_the_list_together_and_both_are_named(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "category=movilidad&tag=LA+FLORESTA").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(titles(&response.body), ["Semáforo apagado", "Buses llenos"]);
    assert_eq!(response.body["category"]["slug"], "movilidad");
    assert_eq!(response.body["tag"], "la floresta");
    let response = list(&pool, "category=salud&tag=buses").await;
    assert_eq!(titles(&response.body), ["Centro de salud cerrado"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_narrowed_list_by_votes_puts_the_most_voted_first(pool: PgPool) {
    store_a_catalogue(&pool).await;
    vote_for(&pool, 1, 2).await;
    vote_for(&pool, 3, 1).await;
    vote_for(&pool, 4, 3).await;

    let by_category = list(&pool, "category=movilidad&order=votes").await;
    let by_tag = list(&pool, "tag=buses&order=votes").await;
    let by_both = list(&pool, "category=movilidad&tag=buses&order=votes").await;

    assert_eq!(
        titles(&by_category.body),
        ["Buses llenos", "Semáforo apagado", "Ciclovía rota"]
    );
    assert_eq!(
        titles(&by_tag.body),
        ["Centro de salud cerrado", "Buses llenos", "Bache de antes"]
    );
    assert_eq!(titles(&by_both.body), ["Buses llenos"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_narrowed_list_is_paged_and_its_total_counts_only_its_problems(pool: PgPool) {
    for day in 1..=5 {
        store_problem(
            &pool,
            &format!("Basura {day}"),
            day,
            &["basura"],
            &["Esquinas"],
        )
        .await;
    }
    store_problem(&pool, "Otra cosa", 6, &["salud"], &[]).await;

    let first = list(&pool, "category=basura&perPage=2").await;
    let last = list(&pool, "category=basura&tag=esquinas&perPage=2&page=3").await;
    let by_votes = list(&pool, "tag=esquinas&order=votes&perPage=2&page=2").await;

    assert_eq!(titles(&first.body), ["Basura 5", "Basura 4"]);
    assert_eq!(first.body["total"], 5);
    assert_eq!(first.body["page"], 1);
    assert_eq!(titles(&last.body), ["Basura 1"]);
    assert_eq!(last.body["total"], 5);
    assert_eq!(titles(&by_votes.body), ["Basura 3", "Basura 2"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_whole_list_names_no_category_and_no_tag(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "").await;

    assert_eq!(response.body["total"], 5);
    assert_eq!(response.body["category"], Value::Null);
    assert_eq!(response.body["tag"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_the_table_does_not_hold_is_a_404(pool: PgPool) {
    store_a_catalogue(&pool).await;

    for slug in ["inventada", "Movilidad", "", "movilidad%20"] {
        let response = list(&pool, &format!("category={slug}")).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{slug}");
        assert_eq!(
            response.body["detail"], "no Category has this slug",
            "{slug}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_with_no_problems_is_an_empty_page_of_results(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "category=economia").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["items"], json!([]));
    assert_eq!(response.body["total"], 0);
    assert_eq!(
        response.body["category"],
        json!({ "slug": "economia", "name": "Economía y empleo" })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_no_problem_carries_or_that_could_not_be_one_is_a_404(pool: PgPool) {
    store_a_catalogue(&pool).await;

    // "la-floresta" is not "la floresta": a hyphen and a space are two Tags.
    for typed in [
        "nunca-usada",
        "la-floresta",
        "%23buses",
        "b",
        "",
        "buses,salud",
    ] {
        let response = list(&pool, &format!("tag={typed}")).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{typed}");
        assert_eq!(
            response.body["detail"], "no Problem carries this Tag",
            "{typed}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_with_no_category_is_in_no_narrowed_list_but_in_its_tags(pool: PgPool) {
    store_a_catalogue(&pool).await;

    for slug in [
        "movilidad",
        "seguridad",
        "basura",
        "servicios-basicos",
        "espacio-publico",
        "salud",
        "educacion",
        "medio-ambiente",
        "tramites",
        "economia",
        "comunidad",
        "otro",
    ] {
        let response = list(&pool, &format!("category={slug}&perPage=100")).await;

        assert!(
            !titles(&response.body).contains(&"Bache de antes"),
            "{slug}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_only_a_hidden_problem_carries_is_a_404_to_its_poster_too_until_it_is_unhidden(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let posted = post_problem_as(
        &pool,
        &ana,
        "title=Perros+sueltos&description=Muerden.&category=seguridad&tags=Perros+Bravos",
    )
    .await;
    assert_eq!(posted.status, StatusCode::SEE_OTHER);
    let as_ana = Some(ana.cookie.as_str());

    hide(&pool, "1").await;

    assert_eq!(
        list(&pool, "tag=perros-bravos").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        list(&pool, "tag=perros+bravos").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        list_as(&pool, "tag=perros+bravos", as_ana).await.status,
        StatusCode::NOT_FOUND
    );
    let category = list_as(&pool, "category=seguridad", as_ana).await;
    assert_eq!(category.status, StatusCode::OK);
    assert_eq!(category.body["total"], 0);

    unhide(&pool, "1").await;

    let response = list_as(&pool, "tag=perros+bravos", as_ana).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(titles(&response.body), ["Perros sueltos"]);
    assert_eq!(response.body["tag"], "perros bravos");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_in_no_narrowed_list_though_its_tag_is_carried_by_another(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    hide(&pool, "1").await;

    let by_tag = list(&pool, "tag=buses").await;
    let by_category = list(&pool, "category=movilidad").await;
    assert_eq!(
        titles(&by_tag.body),
        ["Bache de antes", "Centro de salud cerrado"]
    );
    assert_eq!(by_tag.body["total"], 2);
    assert_eq!(by_category.body["total"], 2);
}

async fn popular(pool: &PgPool) -> Vec<String> {
    let response = send(pool, Method::GET, "/api/v1/problems/tags/popular", None).await;
    assert_eq!(response.status, StatusCode::OK);
    serde_json::from_value(response.body).unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_popular_tags_come_most_used_first_ties_by_folded_name(pool: PgPool) {
    store_a_catalogue(&pool).await;
    store_problem(
        &pool,
        "Árboles secos",
        6,
        &["medio-ambiente"],
        &["Árboles", "zanjas"],
    )
    .await;

    assert_eq!(
        popular(&pool).await,
        ["buses", "la floresta", "árboles", "ciclovía", "zanjas"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_popular_tags_are_twenty_at_most(pool: PgPool) {
    let tags: Vec<String> = (10..35).map(|n| format!("barrio {n}")).collect();
    let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
    for (day, chunk) in (1..).zip(tags.chunks(5)) {
        store_problem(&pool, &format!("Problema {day}"), day, &["otro"], chunk).await;
    }
    store_problem(&pool, "Otro más", 9, &["otro"], &["barrio 34"]).await;

    let popular = popular(&pool).await;

    assert_eq!(popular.len(), 20);
    assert_eq!(popular[0], "barrio 34");
    assert_eq!(popular[1..4], ["barrio 10", "barrio 11", "barrio 12"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_a_problem_lowers_its_tags_counts_and_unhiding_restores_them(pool: PgPool) {
    store_problem(&pool, "Uno", 1, &["otro"], &["agua", "luz", "propia"]).await;
    store_problem(&pool, "Dos", 2, &["otro"], &["agua", "luz"]).await;
    store_problem(&pool, "Tres", 3, &["otro"], &["luz"]).await;

    assert_eq!(popular(&pool).await, ["luz", "agua", "propia"]);

    hide(&pool, "3").await;
    hide(&pool, "1").await;
    assert_eq!(popular(&pool).await, ["agua", "luz"]);

    unhide(&pool, "1").await;
    unhide(&pool, "3").await;
    assert_eq!(popular(&pool).await, ["luz", "agua", "propia"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_no_tags_on_the_site_there_are_no_popular_ones(pool: PgPool) {
    store_problem(&pool, "Sin etiquetas", 1, &["otro"], &[]).await;

    assert_eq!(popular(&pool).await, Vec::<String>::new());
}

async fn sitemap_categories(pool: &PgPool) -> Value {
    let response = send(pool, Method::GET, "/api/v1/problems/sitemap", None).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body["categories"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_sitemap_lists_the_slugs_of_the_categories_holding_a_visible_problem_in_the_lists_order(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;
    store_problem(&pool, "Solo oculto", 6, &["educacion"], &[]).await;
    hide(&pool, "6").await;

    assert_eq!(
        sitemap_categories(&pool).await,
        json!(["movilidad", "salud"])
    );

    unhide(&pool, "6").await;
    assert_eq!(
        sitemap_categories(&pool).await,
        json!(["movilidad", "salud", "educacion"])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_no_problems_the_sitemap_lists_no_category(pool: PgPool) {
    assert_eq!(sitemap_categories(&pool).await, json!([]));
}

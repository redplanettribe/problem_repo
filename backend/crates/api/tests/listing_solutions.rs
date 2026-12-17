//! The list of every **Solution** through `GET /api/v1/solutions`, whole and narrowed by a
//! **Category** of the **Problems** a Solution addresses, and the Categories the sitemap lists
//! for it (spec #333, "The list of every Solution, in the second pull request"), on a freshly
//! migrated Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    ProblemToHide, ProblemToRemove, SolutionToHide, SolutionToRemove, hide_problem_by_number,
    hide_solution_by_number, problem_number_given, remove_problem_by_number,
    remove_solution_by_number, solution_number_given, unhide_problem_by_number,
    unhide_solution_by_number,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{TestResponse, empty_store, logged_in_member, send};

/// Stores a Problem titled `title`, posted by nobody and filed under `categories`. Problems are
/// numbered in the order stored, from 1.
async fn store_problem(pool: &PgPool, title: &str, categories: &[&str]) {
    sqlx::query("INSERT INTO problems (title, description) VALUES ($1, 'Lo cuenta un vecino.')")
        .bind(title)
        .execute(pool)
        .await
        .unwrap();
    for slug in categories {
        sqlx::query(
            "INSERT INTO problem_categories (problem_id, category_slug)
             SELECT id, $2 FROM problems WHERE title = $1",
        )
        .bind(title)
        .bind(slug)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Stores a Solution named `name`, posted `day` days into 2026 by nobody, in a **Repository** of
/// its own, that addresses the Problems numbered `problems`. Solutions are numbered in the order
/// stored, from 1.
async fn store_solution(pool: &PgPool, name: &str, day: i32, problems: &[i64]) {
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, created_at,
                                updated_at)
         VALUES ('github.com', (SELECT count(*) + 1 FROM solutions),
                 'minka-ec/r' || (SELECT count(*) + 1 FROM solutions), $1, 'Así.',
                 timestamptz '2026-01-01 00:00:00Z' + $2 * interval '1 day',
                 timestamptz '2026-01-01 00:00:00Z' + $2 * interval '1 day')",
    )
    .bind(name)
    .bind(day)
    .execute(pool)
    .await
    .unwrap();
    for problem in problems {
        sqlx::query(
            "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_at)
             SELECT solutions.id, problems.id, now()
             FROM solutions, problems WHERE solutions.name = $1 AND problems.number = $2",
        )
        .bind(name)
        .bind(problem)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Four Problems, numbered 1 to 4: one under `movilidad`, one under `movilidad` and `salud`, one
/// under `salud` and one under no **Category**. Five Solutions, oldest first: one for each of the
/// first two Problems, one for the first three, one for the fourth and one for none.
async fn store_a_catalogue(pool: &PgPool) {
    store_problem(pool, "Buses llenos", &["movilidad"]).await;
    store_problem(pool, "Ciclovía rota", &["movilidad", "salud"]).await;
    store_problem(pool, "Centro de salud cerrado", &["salud"]).await;
    store_problem(pool, "Bache de antes", &[]).await;
    store_solution(pool, "Buses en vivo", 1, &[1]).await;
    store_solution(pool, "Mapa de ciclovías", 2, &[2]).await;
    store_solution(pool, "Quito a pie", 3, &[1, 2, 3]).await;
    store_solution(pool, "Baches", 4, &[4]).await;
    store_solution(pool, "Sin Problema", 5, &[]).await;
}

/// The list with `query`, read by whoever `cookie` logs in, or by nobody.
async fn list_as(pool: &PgPool, query: &str, cookie: Option<&str>) -> TestResponse {
    send(
        pool,
        Method::GET,
        &format!("/api/v1/solutions?{query}"),
        cookie,
    )
    .await
}

async fn list(pool: &PgPool, query: &str) -> TestResponse {
    list_as(pool, query, None).await
}

fn names(response: &TestResponse) -> Vec<&str> {
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect()
}

/// The slugs the sitemap read lists for the Solutions' lists.
async fn categories_in_the_sitemap(pool: &PgPool) -> Value {
    let response = send(pool, Method::GET, "/api/v1/solutions/sitemap", None).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body["categories"].clone()
}

/// What `backend problem hide --number <number> --reason spam` runs.
async fn hide_problem(pool: &PgPool, number: &str) {
    let problem = ProblemToHide::read(number, "spam", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

/// What `backend solution hide --number <number> --reason spam` runs.
async fn hide_solution(pool: &PgPool, number: &str) {
    let solution = SolutionToHide::read(number, "spam", None).unwrap();
    hide_solution_by_number(pool, &solution).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_no_solutions_the_list_is_an_empty_first_page(pool: PgPool) {
    let response = list(&pool, "").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({ "items": [], "page": 1, "perPage": 20, "total": 0, "category": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_holds_every_solution_newest_first_whether_or_not_it_addresses_a_problem(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "").await;

    assert_eq!(
        names(&response),
        [
            "Sin Problema",
            "Baches",
            "Quito a pie",
            "Mapa de ciclovías",
            "Buses en vivo"
        ]
    );
    assert_eq!(response.body["total"], 5);
    assert_eq!(response.body["category"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_solution_listed_is_the_card_of_a_public_page_without_whether_it_is_hidden(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, licence, name, description,
                                where_to_use, posted_by, created_at, updated_at)
         VALUES ('gitlab.com', 7, 'minka-ec/buses', 'AGPL-3.0-only', 'Buses en vivo',
                 E'Dónde viene\nel bus.', 'https://buses.example', $1,
                 '2026-12-02 08:30:00-05', '2026-12-03 09:00:00-05')",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();

    let response = list(&pool, "").await;

    let item = &response.body["items"][0];
    let id = item["id"].as_str().unwrap();
    assert_eq!(
        *item,
        json!({
            "id": id,
            "number": 1,
            "name": "Buses en vivo",
            "slug": "buses-en-vivo",
            "excerpt": "Dónde viene el bus.",
            "repository": {
                "host": "gitlab.com",
                "path": "minka-ec/buses",
                "licence": "AGPL-3.0-only",
            },
            "whereToUse": "https://buses.example",
            "postedBy": { "username": "Ana", "usernameFolded": "ana" },
            "createdAt": "2026-12-02T13:30:00Z",
            "updatedAt": "2026-12-03T14:00:00Z",
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_is_paged_as_the_list_of_problems_is(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let second = list(&pool, "page=2&perPage=2").await;
    let past_the_end = list(&pool, "page=4&perPage=2").await;
    let narrowed = list(&pool, "category=movilidad&page=2&perPage=2").await;

    assert_eq!(names(&second), ["Quito a pie", "Mapa de ciclovías"]);
    assert_eq!(second.body["page"], 2);
    assert_eq!(second.body["perPage"], 2);
    assert_eq!(second.body["total"], 5);
    assert_eq!(names(&past_the_end), [] as [&str; 0]);
    assert_eq!(past_the_end.body["total"], 5);
    assert_eq!(names(&narrowed), ["Buses en vivo"]);
    assert_eq!(narrowed.body["total"], 3);
    for query in ["page=0", "perPage=0", "page=x"] {
        let response = list(&pool, query).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_solutions_posted_at_the_same_instant_are_ordered_by_id_on_every_page(pool: PgPool) {
    // The one stored first has the lesser id, so the order of storing cannot pass for the
    // order by id, greatest first.
    for (id, name, repository) in [
        ("00000000-0000-7000-8000-000000000001", "Otra", 1_i64),
        ("ffffffff-ffff-7fff-bfff-ffffffffffff", "Una", 2),
    ] {
        sqlx::query(
            "INSERT INTO solutions (id, host, host_repository_id, path, name, description,
                                    created_at, updated_at)
             VALUES ($1::uuid, 'github.com', $3, 'minka-ec/r' || $3, $2, 'Así.',
                     '2026-01-02Z', '2026-01-02Z')",
        )
        .bind(id)
        .bind(name)
        .bind(repository)
        .execute(&pool)
        .await
        .unwrap();
    }

    let whole = list(&pool, "").await;
    let first = list(&pool, "perPage=1").await;
    let second = list(&pool, "page=2&perPage=1").await;

    assert_eq!(names(&whole), ["Una", "Otra"]);
    assert_eq!(names(&first), ["Una"]);
    assert_eq!(names(&second), ["Otra"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_narrowed_by_a_category_holds_the_solutions_of_its_problems_and_names_it(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    let movilidad = list(&pool, "category=movilidad").await;
    let salud = list(&pool, "category=salud").await;

    assert_eq!(
        names(&movilidad),
        ["Quito a pie", "Mapa de ciclovías", "Buses en vivo"]
    );
    assert_eq!(movilidad.body["total"], 3);
    assert_eq!(
        movilidad.body["category"],
        json!({ "slug": "movilidad", "name": "Movilidad y transporte" })
    );
    assert_eq!(names(&salud), ["Quito a pie", "Mapa de ciclovías"]);
    assert_eq!(salud.body["total"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_whose_problems_are_in_two_categories_is_listed_once_in_each(pool: PgPool) {
    // "Quito a pie" addresses two Problems under `movilidad`, one of them under `salud` too, and
    // a third under `salud`: two of its Problems in each Category.
    store_a_catalogue(&pool).await;

    for category in ["movilidad", "salud"] {
        let response = list(&pool, &format!("category={category}")).await;

        let times = names(&response)
            .into_iter()
            .filter(|name| *name == "Quito a pie")
            .count();
        assert_eq!(times, 1, "{category}");
    }
    assert_eq!(list(&pool, "category=movilidad").await.body["total"], 3);
    assert_eq!(list(&pool, "category=salud").await.body["total"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_that_addresses_no_problem_under_a_category_is_in_the_full_list_only(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    let whole = list(&pool, "").await;
    assert!(names(&whole).contains(&"Sin Problema"));
    assert!(names(&whole).contains(&"Baches"));
    let categories: Vec<String> =
        sqlx::query_scalar("SELECT slug FROM categories ORDER BY position")
            .fetch_all(&pool)
            .await
            .unwrap();
    for category in categories {
        let narrowed = list(&pool, &format!("category={category}")).await;

        // "Baches" addresses only a Problem filed under no Category.
        assert!(!names(&narrowed).contains(&"Sin Problema"), "{category}");
        assert!(!names(&narrowed).contains(&"Baches"), "{category}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_that_holds_no_solution_is_an_empty_page_that_names_it(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "category=educacion").await;

    assert_eq!(
        response.body,
        json!({
            "items": [],
            "page": 1,
            "perPage": 20,
            "total": 0,
            "category": { "slug": "educacion", "name": "Educación" },
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_slug_no_category_has_answers_404_in_any_other_spelling_too(pool: PgPool) {
    store_a_catalogue(&pool).await;

    for slug in ["inventada", "Movilidad", "movilidad%20", ""] {
        let response = list(&pool, &format!("category={slug}")).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{slug:?}");
        assert_eq!(
            response.header(axum::http::header::CONTENT_TYPE),
            "application/problem+json"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_is_not_narrowed_by_a_tag_nor_put_in_another_order(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let response = list(&pool, "tag=buses&order=votes").await;

    assert_eq!(names(&response).len(), 5);
    assert_eq!(names(&response)[0], "Sin Problema");
    assert!(response.body.get("tag").is_none());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_in_no_list_for_its_poster_either_until_it_is_shown_again(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    store_a_catalogue(&pool).await;
    sqlx::query("UPDATE solutions SET posted_by = $1 WHERE number = 3")
        .bind(ana.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();

    hide_solution(&pool, "3").await;

    for cookie in [None, Some(ana.cookie.as_str())] {
        let whole = list_as(&pool, "", cookie).await;
        let narrowed = list_as(&pool, "category=salud", cookie).await;
        assert!(!names(&whole).contains(&"Quito a pie"), "{cookie:?}");
        assert_eq!(whole.body["total"], 4, "{cookie:?}");
        assert_eq!(names(&narrowed), ["Mapa de ciclovías"], "{cookie:?}");
        assert_eq!(narrowed.body["total"], 1, "{cookie:?}");
    }

    unhide_solution_by_number(&pool, solution_number_given("3").unwrap())
        .await
        .unwrap();

    assert_eq!(list(&pool, "").await.body["total"], 5);
    assert_eq!(
        names(&list(&pool, "category=salud").await),
        ["Quito a pie", "Mapa de ciclovías"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_solution_is_in_no_list(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let solution = SolutionToRemove::read("3", "spam").unwrap();
    remove_solution_by_number(&pool, &common::empty_store(), &solution)
        .await
        .unwrap();

    let whole = list(&pool, "").await;
    assert!(!names(&whole).contains(&"Quito a pie"));
    assert_eq!(whole.body["total"], 4);
    assert_eq!(
        names(&list(&pool, "category=movilidad").await),
        ["Mapa de ciclovías", "Buses en vivo"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_whose_only_problem_under_a_category_is_hidden_leaves_that_list_and_stays_in_the_full_one(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    store_a_catalogue(&pool).await;
    // Ana posted both the Problem and its Solution: she sees her Hidden Problem elsewhere, and
    // the list is narrowed for her as for anyone.
    sqlx::query("UPDATE problems SET posted_by = $1 WHERE number = 1")
        .bind(ana.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE solutions SET posted_by = $1 WHERE number = 1")
        .bind(ana.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();

    hide_problem(&pool, "1").await;

    for cookie in [None, Some(ana.cookie.as_str())] {
        let narrowed = list_as(&pool, "category=movilidad", cookie).await;
        // "Quito a pie" addresses another Problem under `movilidad`, which anyone still sees.
        assert_eq!(
            names(&narrowed),
            ["Quito a pie", "Mapa de ciclovías"],
            "{cookie:?}"
        );
        assert_eq!(narrowed.body["total"], 2, "{cookie:?}");
        let whole = list_as(&pool, "", cookie).await;
        assert!(names(&whole).contains(&"Buses en vivo"), "{cookie:?}");
        assert_eq!(whole.body["total"], 5, "{cookie:?}");
    }

    unhide_problem_by_number(&pool, problem_number_given("1").unwrap())
        .await
        .unwrap();

    assert_eq!(
        names(&list(&pool, "category=movilidad").await),
        ["Quito a pie", "Mapa de ciclovías", "Buses en vivo"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_whose_only_problem_under_a_category_is_removed_leaves_that_list(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let problem = ProblemToRemove::read("3", "spam").unwrap();
    remove_problem_by_number(&pool, &empty_store(), &problem)
        .await
        .unwrap();

    assert_eq!(
        names(&list(&pool, "category=salud").await),
        ["Quito a pie", "Mapa de ciclovías"]
    );
    let problem = ProblemToRemove::read("2", "spam").unwrap();
    remove_problem_by_number(&pool, &empty_store(), &problem)
        .await
        .unwrap();
    assert_eq!(names(&list(&pool, "category=salud").await), [] as [&str; 0]);
    assert_eq!(list(&pool, "").await.body["total"], 5);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_is_the_same_for_a_member_and_for_nobody(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    store_a_catalogue(&pool).await;

    for query in ["", "category=movilidad"] {
        let logged_out = list(&pool, query).await;
        let logged_in = list_as(&pool, query, Some(&ana.cookie)).await;

        assert_eq!(logged_out.status, StatusCode::OK);
        assert_eq!(logged_in.body, logged_out.body, "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_sitemap_lists_the_slugs_of_the_categories_holding_a_solution_in_the_lists_order(
    pool: PgPool,
) {
    assert_eq!(categories_in_the_sitemap(&pool).await, json!([]));

    store_a_catalogue(&pool).await;
    // A Problem with no Solution gives its Category none.
    store_problem(&pool, "Sin escuela", &["educacion"]).await;

    // `movilidad` is before `salud` in the list of Categories, whichever was filed first.
    assert_eq!(
        categories_in_the_sitemap(&pool).await,
        json!(["movilidad", "salud"])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_whose_only_solutions_or_problems_are_hidden_is_not_in_the_sitemap(
    pool: PgPool,
) {
    store_problem(&pool, "Buses llenos", &["movilidad"]).await;
    store_problem(&pool, "Centro de salud cerrado", &["salud"]).await;
    store_solution(&pool, "Buses en vivo", 1, &[1]).await;
    store_solution(&pool, "Turnos", 2, &[2]).await;

    hide_solution(&pool, "1").await;
    assert_eq!(categories_in_the_sitemap(&pool).await, json!(["salud"]));

    hide_problem(&pool, "2").await;
    assert_eq!(categories_in_the_sitemap(&pool).await, json!([]));
    // What the sitemap leaves out is the list that is empty.
    for category in ["movilidad", "salud"] {
        let narrowed = list(&pool, &format!("category={category}")).await;
        assert_eq!(narrowed.body["total"], 0, "{category}");
    }

    unhide_solution_by_number(&pool, solution_number_given("1").unwrap())
        .await
        .unwrap();
    unhide_problem_by_number(&pool, problem_number_given("2").unwrap())
        .await
        .unwrap();
    assert_eq!(
        categories_in_the_sitemap(&pool).await,
        json!(["movilidad", "salud"])
    );
}

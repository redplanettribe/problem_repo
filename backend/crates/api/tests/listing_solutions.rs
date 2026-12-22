//! The list of every **Solution** through `GET /api/v1/solutions`, whole and narrowed by the
//! Solutions' own **Categories** and **Tags**, and the Categories that hold one, which the row
//! above the list and the sitemap name (spec #402, "Lists, cards and search"; ADR 0027), on a
//! freshly migrated Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    SolutionToRemove, remove_solution_by_number, solution_number_given, unhide_solution_by_number,
};
use axum::http::StatusCode;
use domain::solutions::RepositoryHost;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::uuid;

use common::{
    LoggedIn, NewProblem, NewSolution, SolutionRow, TestResponse, edit_problem_as, hide_problem,
    hide_solution, insert_solution_row, logged_in_member, read, reassign_problem_to,
    reassign_solution_to, remove_problem, said_by_nobody, vote_on_solution_as, with_problem,
    with_problem_by_nobody, with_solution, with_solution_by_nobody,
};

/// Stores a Problem titled `title`, posted by nobody and filed under `categories`. Problems are
/// numbered in the order stored, from 1.
async fn store_problem(pool: &PgPool, title: &str, categories: &[&str]) {
    with_problem_by_nobody(pool, NewProblem::titled(title).under(categories)).await;
}

/// A Solution named `name`, posted `day` days into 2026 and filed under `categories`.
fn solution_of_day(name: &str, day: i64, categories: &[&str]) -> NewSolution {
    NewSolution::named(name)
        .posted_at(datetime!(2026-01-01 00:00 UTC) + Duration::days(day))
        .under(categories)
}

/// Three Problems, numbered 1 to 3, all under `educacion`, which no Solution is filed under. Five
/// Solutions, oldest first and numbered 1 to 5, in Categories and with **Tags** of their own: the
/// first three, posted by Vecina, address one Problem, one and all three; the fourth is under no
/// **Category**, as from before Solutions had any, and the fifth addresses no Problem. Vecina is
/// answered.
async fn store_a_catalogue(pool: &PgPool) -> LoggedIn {
    let vecina = logged_in_member(pool, "Vecina").await;
    for title in ["Buses llenos", "Ciclovía rota", "Centro de salud cerrado"] {
        store_problem(pool, title, &["educacion"]).await;
    }
    let buses = solution_of_day("Buses en vivo", 1, &["movilidad"]).tagged(&["Buses", "Mapas"]);
    with_solution(pool, &vecina, buses, 1).await;
    let map = solution_of_day("Mapa de ciclovías", 2, &["movilidad", "salud"])
        .tagged(&["ciclovía", "mapas"]);
    with_solution(pool, &vecina, map, 2).await;
    let on_foot =
        solution_of_day("Quito a pie", 3, &["salud", "movilidad"]).tagged(&["La Floresta"]);
    let on_foot = with_solution(pool, &vecina, on_foot, 1).await;
    for problem in [2, 3] {
        said_by_nobody(pool, on_foot, problem, OffsetDateTime::now_utc()).await;
    }
    let potholes = with_solution_by_nobody(pool, solution_of_day("Baches", 4, &[])).await;
    said_by_nobody(pool, potholes, 3, OffsetDateTime::now_utc()).await;
    with_solution_by_nobody(pool, solution_of_day("Sin Problema", 5, &["salud"])).await;
    vecina
}

/// The Solutions of [`store_a_catalogue`] with 2, 1, 1, 2 and 0 **Votes**, from the oldest on, so
/// that two pairs tie and no list by Votes is in the order of the one newest first.
async fn store_a_catalogue_with_votes(pool: &PgPool) {
    store_a_catalogue(pool).await;
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    for (member, solution) in [
        (&ana, 1),
        (&jose, 1),
        (&ana, 2),
        (&jose, 3),
        (&ana, 4),
        (&jose, 4),
    ] {
        let cast = vote_on_solution_as(pool, member, solution, "").await;
        assert_eq!(cast.status, StatusCode::SEE_OTHER);
    }
}

/// The list with `query`, read by whoever `cookie` logs in, or by nobody.
async fn list_as(pool: &PgPool, query: &str, cookie: Option<&str>) -> TestResponse {
    read(pool, &format!("/api/v1/solutions?{query}"), cookie).await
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
    let response = read(pool, "/api/v1/solutions/sitemap", None).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body["categories"].clone()
}

/// The **Categories** that hold a Solution, read by whoever `cookie` logs in, or by nobody.
async fn categories_holding_one(pool: &PgPool, cookie: Option<&str>) -> Value {
    let response = read(pool, "/api/v1/solutions/categories", cookie).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_no_solutions_the_list_is_an_empty_first_page(pool: PgPool) {
    let response = list(&pool, "").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({ "items": [], "page": 1, "perPage": 20, "total": 0, "category": null, "tag": null })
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
    assert_eq!(response.body["tag"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_solution_listed_is_the_card_of_a_public_page_without_whether_it_is_hidden(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let buses = NewSolution::named("Buses en vivo")
        .described("Dónde viene\nel bus.")
        .in_repository(RepositoryHost::GitLab, 7, "minka-ec/buses")
        .licensed("AGPL-3.0-only")
        .used_at("https://buses.example")
        .posted_at(datetime!(2026-12-02 08:30 -5));
    let row = SolutionRow {
        posted_by: Some(&ana),
        updated_at: Some(datetime!(2026-12-03 09:00 -5)),
        ..SolutionRow::of(buses)
    };
    insert_solution_row(&pool, &row).await;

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
            "votes": 0,
            "votedByMe": false,
            "problemCount": 0,
            "firstProblem": null,
            "categories": [{ "slug": "otro", "name": "Otro" }],
            "tags": [],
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
    for (id, name) in [
        (uuid!("00000000-0000-7000-8000-000000000001"), "Otra"),
        (uuid!("ffffffff-ffff-7fff-bfff-ffffffffffff"), "Una"),
    ] {
        let solution = NewSolution::named(name)
            .with_id(id)
            .posted_at(datetime!(2026-01-02 00:00 UTC));
        with_solution_by_nobody(&pool, solution).await;
    }

    let whole = list(&pool, "").await;
    let first = list(&pool, "perPage=1").await;
    let second = list(&pool, "page=2&perPage=1").await;

    assert_eq!(names(&whole), ["Una", "Otra"]);
    assert_eq!(names(&first), ["Una"]);
    assert_eq!(names(&second), ["Otra"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_narrowed_by_a_category_holds_the_solutions_filed_under_it_and_names_it(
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
    assert_eq!(movilidad.body["tag"], Value::Null);
    // The newest addresses no Problem, which keeps it in no fewer lists.
    assert_eq!(
        names(&salud),
        ["Sin Problema", "Quito a pie", "Mapa de ciclovías"]
    );
    assert_eq!(salud.body["total"], 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_narrowed_by_a_tag_in_any_spelling_holds_its_solutions_and_names_its_display_form(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    for spelling in ["ciclov%C3%ADa", "CICLOVIA", "%20ciclovia%20"] {
        let response = list(&pool, &format!("tag={spelling}")).await;

        assert_eq!(names(&response), ["Mapa de ciclovías"], "{spelling}");
        assert_eq!(response.body["total"], 1, "{spelling}");
        assert_eq!(response.body["tag"], "ciclovía", "{spelling}");
        assert_eq!(response.body["category"], Value::Null, "{spelling}");
    }
    let maps = list(&pool, "tag=mapas").await;
    assert_eq!(names(&maps), ["Mapa de ciclovías", "Buses en vivo"]);
    assert_eq!(maps.body["total"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_and_a_tag_narrow_the_list_together_and_both_are_named(pool: PgPool) {
    store_a_catalogue(&pool).await;

    let both = list(&pool, "category=salud&tag=MAPAS").await;
    let second = list(&pool, "category=movilidad&tag=mapas&page=2&perPage=1").await;
    let neither_together = list(&pool, "category=salud&tag=buses").await;

    assert_eq!(names(&both), ["Mapa de ciclovías"]);
    assert_eq!(both.body["total"], 1);
    assert_eq!(both.body["category"]["slug"], "salud");
    assert_eq!(both.body["tag"], "mapas");
    assert_eq!(names(&second), ["Buses en vivo"]);
    assert_eq!(second.body["total"], 2);
    // Each holds a Solution, and no Solution is in both: an empty page, not a `404`.
    assert_eq!(names(&neither_together), [] as [&str; 0]);
    assert_eq!(neither_together.body["total"], 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_filed_under_no_category_is_in_no_list_narrowed_by_one(pool: PgPool) {
    store_a_catalogue(&pool).await;

    assert!(names(&list(&pool, "").await).contains(&"Baches"));
    let categories = read(&pool, "/api/v1/problems/categories", None).await;
    let categories = categories.body.as_array().unwrap();
    assert_eq!(categories.len(), 12);
    for category in categories {
        let slug = category["slug"].as_str().unwrap();
        let narrowed = list(&pool, &format!("category={slug}")).await;

        assert!(!names(&narrowed).contains(&"Baches"), "{slug}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn editing_the_categories_of_a_problem_changes_no_narrowed_list_of_solutions(pool: PgPool) {
    let vecina = store_a_catalogue(&pool).await;
    reassign_problem_to(&pool, 1, &vecina).await;
    let mut before = Vec::new();
    for category in ["educacion", "salud", "movilidad", "basura"] {
        let query = format!("category={category}");
        before.push((query.clone(), list(&pool, &query).await.body));
    }

    // The Problem of "Buses en vivo" and of "Quito a pie".
    let edited = edit_problem_as(
        &pool,
        &vecina,
        1,
        "title=Buses+llenos&description=Van+llenos.&category=basura&category=salud",
    )
    .await;
    assert_eq!(edited.status, StatusCode::SEE_OTHER);
    let problem = read(&pool, "/api/v1/problems/1", None).await;
    assert_eq!(problem.body["categories"].as_array().unwrap().len(), 2);

    for (query, body) in before {
        assert_eq!(list(&pool, &query).await.body, body, "{query}");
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
            "tag": null,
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
async fn a_tag_no_solution_carries_or_that_could_not_be_one_is_a_404(pool: PgPool) {
    let vecina = store_a_catalogue(&pool).await;
    // A Tag of the one pool, carried by a Problem alone.
    let problem = NewProblem::titled("Veredas rotas").tagged(&["veredas"]);
    with_problem(&pool, &vecina, problem).await;

    for typed in [
        "veredas",
        "nunca-usada",
        "la-floresta",
        "%23buses",
        "b",
        "",
        "buses,mapas",
    ] {
        let response = list(&pool, &format!("tag={typed}")).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{typed:?}");
        assert_eq!(
            response.body["detail"], "no Solution carries this Tag",
            "{typed:?}"
        );
    }
    // With a Category that holds Solutions too.
    let response = list(&pool, "category=movilidad&tag=veredas").await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_only_a_hidden_solution_carries_is_a_404_to_its_poster_too_until_it_is_shown_again(
    pool: PgPool,
) {
    let vecina = store_a_catalogue(&pool).await;

    hide_solution(&pool, 2, "spam", None).await;

    for cookie in [None, Some(vecina.cookie.as_str())] {
        let only_its = list_as(&pool, "tag=ciclovia", cookie).await;
        assert_eq!(only_its.status, StatusCode::NOT_FOUND, "{cookie:?}");
        // Another Solution carries this one, so the list is there without the Hidden one.
        let shared = list_as(&pool, "tag=mapas", cookie).await;
        assert_eq!(names(&shared), ["Buses en vivo"], "{cookie:?}");
        assert_eq!(shared.body["total"], 1, "{cookie:?}");
    }

    unhide_solution_by_number(&pool, solution_number_given("2").unwrap())
        .await
        .unwrap();

    assert_eq!(
        names(&list(&pool, "tag=ciclovia").await),
        ["Mapa de ciclovías"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn ordered_by_votes_the_list_puts_more_votes_first_and_ties_newest_first(pool: PgPool) {
    store_a_catalogue_with_votes(&pool).await;

    let by_votes = list(&pool, "order=votes").await;

    assert_eq!(
        names(&by_votes),
        [
            "Baches",
            "Buses en vivo",
            "Quito a pie",
            "Mapa de ciclovías",
            "Sin Problema"
        ]
    );
    assert_eq!(by_votes.body["total"], 5);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn votes_change_nothing_in_the_list_newest_first_by_default_and_when_asked(pool: PgPool) {
    store_a_catalogue_with_votes(&pool).await;

    for query in ["", "order=newest"] {
        assert_eq!(
            names(&list(&pool, query).await),
            [
                "Sin Problema",
                "Baches",
                "Quito a pie",
                "Mapa de ciclovías",
                "Buses en vivo"
            ],
            "{query:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_narrowed_list_ordered_by_votes_keeps_that_order_across_its_pages(pool: PgPool) {
    store_a_catalogue_with_votes(&pool).await;
    // Its Tag is that of two others and its Category is not, so each narrowing keeps other ones.
    let waste = solution_of_day("Mapa de la basura", 6, &["basura"]).tagged(&["mapas"]);
    let bea = logged_in_member(&pool, "bea").await;
    with_solution(&pool, &bea, waste, 1).await;

    for (narrowing, in_order) in [
        (
            "category=movilidad",
            &["Buses en vivo", "Quito a pie", "Mapa de ciclovías"][..],
        ),
        (
            "tag=mapas",
            &["Buses en vivo", "Mapa de ciclovías", "Mapa de la basura"],
        ),
        (
            "category=movilidad&tag=mapas",
            &["Buses en vivo", "Mapa de ciclovías"],
        ),
    ] {
        let whole = list(&pool, &format!("{narrowing}&order=votes")).await;
        assert_eq!(names(&whole), in_order, "{narrowing}");

        for (name, page) in in_order.iter().zip(1..) {
            let query = format!("{narrowing}&order=votes&perPage=1&page={page}");
            let one = list(&pool, &query).await;

            assert_eq!(names(&one), [*name], "{query}");
            assert_eq!(one.body["total"], in_order.len(), "{query}");
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_unknown_order_is_a_bad_request_as_in_the_list_of_problems(pool: PgPool) {
    store_a_catalogue(&pool).await;

    for order in ["", "Votes", "oldest", "votos"] {
        let of_solutions = list(&pool, &format!("order={order}")).await;
        let of_problems = read(&pool, &format!("/api/v1/problems?order={order}"), None).await;

        assert_eq!(of_solutions.status, StatusCode::BAD_REQUEST, "{order:?}");
        assert_eq!(
            of_solutions.header(axum::http::header::CONTENT_TYPE),
            "application/problem+json",
            "{order:?}"
        );
        assert_eq!(of_solutions.status, of_problems.status, "{order:?}");
        assert_eq!(of_solutions.body, of_problems.body, "{order:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_in_no_list_for_its_poster_either_until_it_is_shown_again(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    store_a_catalogue(&pool).await;
    reassign_solution_to(&pool, 3, &ana).await;

    hide_solution(&pool, 3, "spam", None).await;

    for cookie in [None, Some(ana.cookie.as_str())] {
        let whole = list_as(&pool, "", cookie).await;
        let narrowed = list_as(&pool, "category=salud", cookie).await;
        assert!(!names(&whole).contains(&"Quito a pie"), "{cookie:?}");
        assert_eq!(whole.body["total"], 4, "{cookie:?}");
        assert_eq!(
            names(&narrowed),
            ["Sin Problema", "Mapa de ciclovías"],
            "{cookie:?}"
        );
        assert_eq!(narrowed.body["total"], 2, "{cookie:?}");
    }

    unhide_solution_by_number(&pool, solution_number_given("3").unwrap())
        .await
        .unwrap();

    assert_eq!(list(&pool, "").await.body["total"], 5);
    assert_eq!(
        names(&list(&pool, "category=salud").await),
        ["Sin Problema", "Quito a pie", "Mapa de ciclovías"]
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
async fn a_solution_whose_problems_are_all_hidden_or_removed_keeps_its_place_in_every_list(
    pool: PgPool,
) {
    store_a_catalogue(&pool).await;

    // "Quito a pie" addresses all three, and "Buses en vivo" and "Mapa de ciclovías" one each.
    hide_problem(&pool, 1, "spam", None).await;
    remove_problem(&pool, 2, "spam").await.unwrap();
    hide_problem(&pool, 3, "spam", None).await;

    let movilidad = list(&pool, "category=movilidad").await;
    assert_eq!(
        names(&movilidad),
        ["Quito a pie", "Mapa de ciclovías", "Buses en vivo"]
    );
    assert_eq!(movilidad.body["total"], 3);
    for item in movilidad.body["items"].as_array().unwrap() {
        assert_eq!(item["problemCount"], 0, "{item}");
    }
    assert_eq!(
        names(&list(&pool, "tag=la+floresta").await),
        ["Quito a pie"]
    );
    assert_eq!(
        names(&list(&pool, "category=salud&tag=ciclovia").await),
        ["Mapa de ciclovías"]
    );
    assert_eq!(list(&pool, "").await.body["total"], 5);
    assert_eq!(
        categories_in_the_sitemap(&pool).await,
        json!(["movilidad", "salud"])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_is_the_same_for_a_member_and_for_nobody(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    store_a_catalogue(&pool).await;

    for query in ["", "category=movilidad", "tag=mapas"] {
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

    // The Problems they address are all under `educacion`, which gives that Category none.
    // `movilidad` is before `salud` in the list of Categories, whichever was filed first.
    assert_eq!(
        categories_in_the_sitemap(&pool).await,
        json!(["movilidad", "salud"])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_whose_only_solutions_are_hidden_is_not_in_the_sitemap(pool: PgPool) {
    with_solution_by_nobody(&pool, solution_of_day("Buses en vivo", 1, &["movilidad"])).await;
    with_solution_by_nobody(&pool, solution_of_day("Turnos", 2, &["salud"])).await;

    hide_solution(&pool, 1, "spam", None).await;

    assert_eq!(categories_in_the_sitemap(&pool).await, json!(["salud"]));
    // What the sitemap leaves out is the list that is empty.
    let narrowed = list(&pool, "category=movilidad").await;
    assert_eq!(narrowed.body["total"], 0);

    unhide_solution_by_number(&pool, solution_number_given("1").unwrap())
        .await
        .unwrap();
    assert_eq!(
        categories_in_the_sitemap(&pool).await,
        json!(["movilidad", "salud"])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_categories_holding_a_solution_are_read_with_their_names_in_the_lists_order(
    pool: PgPool,
) {
    assert_eq!(categories_holding_one(&pool, None).await, json!([]));

    store_a_catalogue(&pool).await;

    // `educacion` holds only the Problems they address.
    assert_eq!(
        categories_holding_one(&pool, None).await,
        json!([
            { "slug": "movilidad", "name": "Movilidad y transporte" },
            { "slug": "salud", "name": "Salud" },
        ])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_category_whose_only_solution_is_hidden_is_not_among_those_holding_one_for_its_poster_too(
    pool: PgPool,
) {
    let vecina = logged_in_member(&pool, "Vecina").await;
    store_problem(&pool, "Buses llenos", &["educacion"]).await;
    let buses = solution_of_day("Buses en vivo", 1, &["movilidad"]);
    with_solution(&pool, &vecina, buses, 1).await;

    hide_solution(&pool, 1, "spam", None).await;

    for cookie in [None, Some(vecina.cookie.as_str())] {
        assert_eq!(categories_holding_one(&pool, cookie).await, json!([]));
    }
}

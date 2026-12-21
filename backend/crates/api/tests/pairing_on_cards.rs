//! What a card says of the posts of the other kind (spec #402, "Lists, cards and search"): a
//! **Solution's** names the first **Problem** it addresses that anyone sees and counts them, and a
//! **Problem's** counts its **Solutions** anyone sees, in every read that lists either, on a
//! freshly migrated Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    SolutionToRemove, remove_solution_by_number, solution_number_given, unhide_solution_by_number,
};
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::macros::datetime;

use common::{
    LoggedIn, NewProblem, NewSolution, hide_problem, hide_solution, logged_in_member, read_as,
    remove_problem, said, unhide_problem, with_problem, with_solution,
    with_solution_addressing_no_problem,
};

const FIRST: OffsetDateTime = datetime!(2026-12-01 08:00 -5);
const SECOND: OffsetDateTime = datetime!(2026-12-02 08:00 -5);
const THIRD: OffsetDateTime = datetime!(2026-12-03 08:00 -5);

/// Ana's three Problems, numbered 1 to 3, and her Solution 1, "Buses en vivo", said to address
/// the 2 first, then the 3 and last the 1.
async fn a_solution_for_three_problems(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Buses llenos", "Paradas sin techo", "Rutas confusas"] {
        with_problem(pool, &ana, NewProblem::titled(title)).await;
    }
    let buses = NewSolution::named("Buses en vivo");
    let solution = with_solution_addressing_no_problem(pool, &ana, buses).await;
    said(pool, &ana, solution, 1, THIRD).await;
    said(pool, &ana, solution, 2, FIRST).await;
    said(pool, &ana, solution, 3, SECOND).await;
    ana
}

/// The items of the page of a list `uri` answers `reader`, which hangs from `field` when the
/// answer is more than the page.
async fn items(pool: &PgPool, uri: &str, field: Option<&str>, reader: Option<&LoggedIn>) -> Value {
    let answer = read_as(pool, uri, reader).await;
    assert_eq!(answer.status, StatusCode::OK, "{uri}: {}", answer.body);
    let page = field.map_or(&answer.body, |field| &answer.body[field]);
    page["items"].clone()
}

/// What the only Solution listed says of its Problems, as `reader` is answered: the count and
/// the first one. The list, a search that matches it, one that finds it similar and Ana's
/// **Public page** must all say the same.
async fn problems_on_the_card(pool: &PgPool, reader: Option<&LoggedIn>) -> (i64, Value) {
    let mut said = Vec::new();
    for (uri, field) in [
        ("/api/v1/solutions", None),
        ("/api/v1/solutions/search?q=buses", None),
        ("/api/v1/solutions/search?q=busez", None),
        ("/api/v1/members/ana/solutions", Some("solutions")),
    ] {
        let cards = items(pool, uri, field, reader).await;
        assert_eq!(cards.as_array().unwrap().len(), 1, "{uri}: {cards}");
        let count = cards[0]["problemCount"].as_i64().expect(uri);
        said.push((count, cards[0]["firstProblem"].clone()));
    }
    let first = said.remove(0);
    for other in said {
        assert_eq!(other, first);
    }
    first
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solutions_card_counts_its_problems_and_names_the_one_it_was_said_to_address_first(
    pool: PgPool,
) {
    a_solution_for_three_problems(&pool).await;

    assert_eq!(
        problems_on_the_card(&pool, None).await,
        (
            3,
            json!({ "number": 2, "title": "Paradas sin techo", "slug": "paradas-sin-techo" })
        )
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_neither_named_nor_counted_on_a_solutions_card_for_its_poster_either(
    pool: PgPool,
) {
    let ana = a_solution_for_three_problems(&pool).await;

    hide_problem(&pool, 2, "spam", None).await;

    for reader in [None, Some(&ana)] {
        let (count, first) = problems_on_the_card(&pool, reader).await;
        assert_eq!((count, &first["number"]), (2, &json!(3)));
    }

    unhide_problem(&pool, 2).await.unwrap();

    let (count, first) = problems_on_the_card(&pool, None).await;
    assert_eq!((count, &first["number"]), (3, &json!(2)));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_whose_problems_are_all_gone_is_still_listed_and_names_none(pool: PgPool) {
    a_solution_for_three_problems(&pool).await;

    hide_problem(&pool, 1, "spam", None).await;
    for number in [2, 3] {
        remove_problem(&pool, number, "spam").await.unwrap();
    }

    assert_eq!(problems_on_the_card(&pool, None).await, (0, Value::Null));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_solution_of_a_page_names_its_own_first_problem(pool: PgPool) {
    let ana = a_solution_for_three_problems(&pool).await;
    let maps = NewSolution::named("Mapa de paradas");
    let maps = with_solution_addressing_no_problem(&pool, &ana, maps).await;
    said(&pool, &ana, maps, 3, FIRST).await;

    let cards = items(&pool, "/api/v1/solutions", None, None).await;

    let named: Vec<(&Value, &Value, &Value)> = cards
        .as_array()
        .unwrap()
        .iter()
        .map(|card| {
            (
                &card["name"],
                &card["problemCount"],
                &card["firstProblem"]["title"],
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            (
                &json!("Mapa de paradas"),
                &json!(1),
                &json!("Rutas confusas")
            ),
            (
                &json!("Buses en vivo"),
                &json!(3),
                &json!("Paradas sin techo")
            ),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solutions_own_page_and_its_problems_pages_name_and_count_as_its_card_does(pool: PgPool) {
    a_solution_for_three_problems(&pool).await;
    hide_problem(&pool, 2, "spam", None).await;

    let (count, first) = problems_on_the_card(&pool, None).await;

    let own = read_as(&pool, "/api/v1/solutions/1", None).await;
    let on_a_problem = read_as(&pool, "/api/v1/problems/1/solutions", None).await;
    for solution in [&own.body, &on_a_problem.body["solutions"][0]] {
        assert_eq!(solution["problemCount"], count);
        assert_eq!(solution["firstProblem"], first);
    }
}

/// How many Solutions the only Problem listed counts, as `reader` is answered. The list in either
/// order, a search that matches it, one that finds it similar, Ana's **Public page** and the
/// Problem's own page must all say the same.
async fn solutions_on_the_card(pool: &PgPool, reader: Option<&LoggedIn>) -> i64 {
    let own = read_as(pool, "/api/v1/problems/1", reader).await;
    let count = own.body["solutionCount"].as_i64().unwrap();
    for (uri, field) in [
        ("/api/v1/problems", None),
        ("/api/v1/problems?order=votes", None),
        ("/api/v1/problems/search?q=pavimentar", None),
        ("/api/v1/problems/search?q=pavimetnar", None),
        ("/api/v1/members/ana/problems", Some("problems")),
    ] {
        let cards = items(pool, uri, field, reader).await;
        assert_eq!(cards.as_array().unwrap().len(), 1, "{uri}: {cards}");
        assert_eq!(cards[0]["solutionCount"], count, "{uri}");
    }
    count
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problems_card_counts_its_solutions_but_a_hidden_or_a_removed_one(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let problem = with_problem(&pool, &ana, NewProblem::titled("Calles sin pavimentar")).await;
    assert_eq!(solutions_on_the_card(&pool, None).await, 0);
    for name in ["Baches", "Calles", "Rutas"] {
        with_solution(&pool, &ana, NewSolution::named(name), problem).await;
    }
    assert_eq!(solutions_on_the_card(&pool, None).await, 3);

    hide_solution(&pool, 1, "spam", None).await;
    // Ana sees her Hidden Solution on its own page, and in no count.
    for reader in [None, Some(&ana)] {
        assert_eq!(solutions_on_the_card(&pool, reader).await, 2);
    }

    let calles = SolutionToRemove::read("2", "spam").unwrap();
    remove_solution_by_number(&pool, &common::empty_store(), &calles)
        .await
        .unwrap();
    assert_eq!(solutions_on_the_card(&pool, None).await, 1);

    let baches = solution_number_given("1").unwrap();
    unhide_solution_by_number(&pool, baches).await.unwrap();
    assert_eq!(solutions_on_the_card(&pool, None).await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_problem_of_a_page_counts_its_own_solutions(pool: PgPool) {
    let ana = a_solution_for_three_problems(&pool).await;
    with_solution(&pool, &ana, NewSolution::named("Mapa de rutas"), 3).await;
    with_problem(&pool, &ana, NewProblem::titled("Veredas rotas")).await;

    let cards = items(&pool, "/api/v1/problems", None, None).await;

    let counted: Vec<(&Value, &Value)> = cards
        .as_array()
        .unwrap()
        .iter()
        .map(|card| (&card["title"], &card["solutionCount"]))
        .collect();
    assert_eq!(
        counted,
        [
            (&json!("Veredas rotas"), &json!(0)),
            (&json!("Rutas confusas"), &json!(2)),
            (&json!("Paradas sin techo"), &json!(1)),
            (&json!("Buses llenos"), &json!(1)),
        ]
    );
}

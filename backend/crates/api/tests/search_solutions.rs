//! Searching **Solutions** by keyword through `GET /api/v1/solutions/search` (spec #333,
//! "Search, in the second pull request"), calling the axum `Router` directly against a freshly
//! migrated Postgres per test, in production's `C` locale.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    SolutionToHide, SolutionToRemove, hide_solution_by_number, remove_solution_by_number,
    solution_number_given, unhide_solution_by_number,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use common::{TestResponse, logged_in_member, percent_encoded, send};

/// A Solution as a test stores it; `days_ago` orders the Solutions by when they were posted.
struct Stored<'a> {
    name: &'a str,
    path: &'a str,
    description: &'a str,
    where_to_use: Option<&'a str>,
    days_ago: i32,
    posted_by: Option<Uuid>,
}

impl<'a> Stored<'a> {
    /// In a **Repository** whose path holds no word a test searches.
    fn named(name: &'a str) -> Self {
        Self {
            name,
            path: "zzz/yyy",
            description: "",
            where_to_use: None,
            days_ago: 0,
            posted_by: None,
        }
    }

    fn at(self, path: &'a str) -> Self {
        Self { path, ..self }
    }

    fn described(self, description: &'a str) -> Self {
        Self {
            description,
            ..self
        }
    }

    fn used_at(self, where_to_use: &'a str) -> Self {
        Self {
            where_to_use: Some(where_to_use),
            ..self
        }
    }

    fn posted_days_ago(self, days_ago: i32) -> Self {
        Self { days_ago, ..self }
    }

    fn posted_by(self, member: Uuid) -> Self {
        Self {
            posted_by: Some(member),
            ..self
        }
    }

    /// Stores it, numbered after those stored before it, each in a **Repository** of its own.
    async fn store(self, pool: &PgPool) {
        sqlx::query(
            "INSERT INTO solutions (host, host_repository_id, path, name, description,
                                    where_to_use, posted_by, created_at, updated_at)
             VALUES ('github.com', (SELECT count(*) + 1 FROM solutions), $1, $2, $3, $4, $5,
                     now() - $6 * interval '1 day', now() - $6 * interval '1 day')",
        )
        .bind(self.path)
        .bind(self.name)
        .bind(self.description)
        .bind(self.where_to_use)
        .bind(self.posted_by)
        .bind(self.days_ago)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// Searches `words` as `cookie`'s browser, or logged out.
async fn search_as(pool: &PgPool, words: &str, cookie: Option<&str>) -> TestResponse {
    let uri = format!("/api/v1/solutions/search?q={}", percent_encoded(words));
    send(pool, Method::GET, &uri, cookie).await
}

/// Searches `words` logged out.
async fn search(pool: &PgPool, words: &str) -> TestResponse {
    search_as(pool, words, None).await
}

/// The names of the Solutions an answer found, in its order.
fn names(response: &TestResponse) -> Vec<&str> {
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect()
}

/// The names `words` matches exactly, logged out.
async fn found(pool: &PgPool, words: &str) -> Vec<String> {
    let response = search(pool, words).await;
    assert_eq!(response.body["similar"], false, "{words:?}");
    names(&response).into_iter().map(str::to_owned).collect()
}

/// The names of the Solutions offered as similar to `words`, which match none exactly.
async fn similar(pool: &PgPool, words: &str) -> Vec<String> {
    let response = search(pool, words).await;
    let names: Vec<String> = names(&response).into_iter().map(str::to_owned).collect();
    assert_eq!(response.body["similar"], !names.is_empty(), "{words:?}");
    names
}

/// What an answer that found nothing is, with `query` the words it searched.
fn nothing_found(query: &str) -> Value {
    json!({
        "items": [],
        "page": 1,
        "perPage": 20,
        "total": 0,
        "query": query,
        "similar": false,
    })
}

// What is matched.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_name_finds_the_solution_with_and_without_its_accent(pool: PgPool) {
    Stored::named("Camión a la vista").store(&pool).await;
    Stored::named("Fila virtual").store(&pool).await;

    for words in ["camión", "camion", "CAMIONES", "vista camion"] {
        assert_eq!(found(&pool, words).await, ["Camión a la vista"], "{words}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_owner_the_repositorys_name_alone_and_part_of_the_path_find_the_solution(pool: PgPool) {
    Stored::named("Recolección al día")
        .at("Minka-EC/movilidad/mapa-basura.js")
        .store(&pool)
        .await;
    Stored::named("Turnos")
        .at("otra-gente/fila_virtual")
        .store(&pool)
        .await;

    // Postgres reads `owner/name` as one token, a file path, and `mapa-basura.js` as another:
    // the name alone, or a word of it, finds the Solution only because the path is indexed
    // with its separators made spaces too, and a part of the path typed with its `/` only
    // because the search makes that a space.
    for words in [
        "minka-ec",
        "minka",
        "movilidad",
        "mapa-basura.js",
        "basura",
        "MAPA",
        "minka-ec/movilidad",
        "movilidad/mapa-basura.js",
        "minka-ec/movilidad/mapa-basura.js",
        "minka basura",
    ] {
        assert_eq!(found(&pool, words).await, ["Recolección al día"], "{words}");
    }
    for words in [
        "fila_virtual",
        "otra-gente/fila_virtual",
        "gente",
        "virtual",
    ] {
        assert_eq!(found(&pool, words).await, ["Turnos"], "{words}");
    }
    // The host is no part of the path.
    assert_eq!(search(&pool, "github").await.body, nothing_found("github"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_description_finds_the_solution_with_and_without_its_accent(pool: PgPool) {
    Stored::named("Fila virtual")
        .described("Reparte los cupos por mensaje de texto.\n\nAsí nadie madruga por el teléfono.")
        .store(&pool)
        .await;
    Stored::named("Rutas a pie").store(&pool).await;

    for words in ["cupos", "teléfono", "telefono", "mensajes"] {
        assert_eq!(found(&pool, words).await, ["Fila virtual"], "{words}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn where_to_use_it_the_posters_username_and_a_problems_title_find_nothing(pool: PgPool) {
    let ana = logged_in_member(&pool, "Anastasia").await;
    Stored::named("Fila virtual")
        .used_at("https://turnos.example.org/quito")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;
    sqlx::query(
        "WITH problem AS (
             INSERT INTO problems (title, description) VALUES ('Madrugar por un cupo', '')
             RETURNING id
         )
         INSERT INTO solution_addresses_problem (solution_id, problem_id, said_at)
         SELECT solutions.id, problem.id, now() FROM solutions, problem",
    )
    .execute(&pool)
    .await
    .unwrap();

    for words in ["turnos", "quito", "anastasia", "madrugar", "cupo"] {
        assert_eq!(search(&pool, words).await.body, nothing_found(words));
    }
    assert_eq!(found(&pool, "fila").await, ["Fila virtual"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_words_find_only_the_solutions_that_hold_both_and_a_minus_leaves_one_out(pool: PgPool) {
    Stored::named("Mapa de la basura").store(&pool).await;
    Stored::named("Mapa de los buses").store(&pool).await;

    assert_eq!(found(&pool, "mapa basura").await, ["Mapa de la basura"]);
    assert_eq!(found(&pool, "mapa -basura").await, ["Mapa de los buses"]);
    assert_eq!(
        found(&pool, "\"mapa de los buses\"").await,
        ["Mapa de los buses"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_with_a_slash_of_its_own_is_found_as_typed_and_a_minus_leaves_out_a_whole_path(
    pool: PgPool,
) {
    Stored::named("Tubería CI/CD")
        .at("minka-ec/movilidad/tuberia")
        .store(&pool)
        .await;
    Stored::named("Tubería de agua")
        .at("minka-ec/agua")
        .store(&pool)
        .await;

    // Postgres holds "CI/CD" as one token, which the words with their `/` a space would miss.
    assert_eq!(found(&pool, "ci/cd").await, ["Tubería CI/CD"]);
    // A path after a minus is left out whole: its last part is not asked for instead.
    assert_eq!(
        found(&pool, "tuberia -minka-ec/movilidad/tuberia").await,
        ["Tubería de agua"]
    );
}

// The order.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_name_match_is_above_a_path_match_above_a_description_match(pool: PgPool) {
    // The newest holds the word lowest, so the order is the weights' and not the dates'.
    Stored::named("Rutas a pie")
        .described("Avisa dónde hay basura.")
        .store(&pool)
        .await;
    Stored::named("Recolección al día")
        .at("minka-ec/mapa-basura")
        .posted_days_ago(1)
        .store(&pool)
        .await;
    Stored::named("Basura a la vista")
        .posted_days_ago(2)
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "basura").await,
        ["Basura a la vista", "Recolección al día", "Rutas a pie"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn equal_matches_are_newest_first(pool: PgPool) {
    Stored::named("Mapa viejo")
        .posted_days_ago(3)
        .store(&pool)
        .await;
    Stored::named("Mapa nuevo").store(&pool).await;
    Stored::named("Mapa medio")
        .posted_days_ago(1)
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "mapa").await,
        ["Mapa nuevo", "Mapa medio", "Mapa viejo"]
    );
}

// The count of exact matches, and the pages.

/// Twenty-five Solutions named "Mapa <n>", the first stored the oldest.
async fn twenty_five_maps(pool: &PgPool) {
    for n in 1..=25 {
        Stored::named(&format!("Mapa {n}"))
            .posted_days_ago(25 - n)
            .store(pool)
            .await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn twenty_are_found_to_a_page_with_the_count_of_exact_matches_across_pages(pool: PgPool) {
    twenty_five_maps(&pool).await;
    Stored::named("Fila virtual").store(&pool).await;

    let first = search(&pool, "mapa").await;

    assert_eq!(names(&first).len(), 20);
    assert_eq!(names(&first)[0], "Mapa 25");
    assert_eq!(first.body["page"], 1);
    assert_eq!(first.body["perPage"], 20);
    assert_eq!(first.body["total"], 25);
    assert_eq!(first.body["similar"], false);

    let second = send(
        &pool,
        Method::GET,
        "/api/v1/solutions/search?q=mapa&page=2",
        None,
    )
    .await;
    assert_eq!(
        names(&second),
        ["Mapa 5", "Mapa 4", "Mapa 3", "Mapa 2", "Mapa 1"]
    );
    assert_eq!(second.body["page"], 2);
    assert_eq!(second.body["total"], 25);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn per_page_sets_the_size_of_a_page_and_a_page_past_the_last_keeps_the_count(pool: PgPool) {
    twenty_five_maps(&pool).await;

    let small = send(
        &pool,
        Method::GET,
        "/api/v1/solutions/search?q=mapa&perPage=2&page=2",
        None,
    )
    .await;
    assert_eq!(names(&small), ["Mapa 23", "Mapa 22"]);
    assert_eq!(small.body["perPage"], 2);

    let past = send(
        &pool,
        Method::GET,
        "/api/v1/solutions/search?q=mapa&page=9",
        None,
    )
    .await;
    assert_eq!(names(&past), Vec::<&str>::new());
    assert_eq!(past.body["total"], 25);
    assert_eq!(past.body["similar"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn page_zero_is_a_bad_request(pool: PgPool) {
    let response = send(
        &pool,
        Method::GET,
        "/api/v1/solutions/search?q=mapa&page=0",
        None,
    )
    .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

// Who finds what.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_found_by_nobody_its_poster_included_and_found_again_once_unhidden(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    Stored::named("Mapa de la basura")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;
    Stored::named("Mapa de los buses").store(&pool).await;

    let solution = SolutionToHide::read("1", "spam", None).unwrap();
    hide_solution_by_number(&pool, &solution).await.unwrap();

    for cookie in [None, Some(ana.cookie.as_str()), Some(jose.cookie.as_str())] {
        let response = search_as(&pool, "mapa", cookie).await;
        assert_eq!(names(&response), ["Mapa de los buses"], "{cookie:?}");
        assert_eq!(response.body["total"], 1, "{cookie:?}");
        // Its typo is similar to nothing either.
        let response = search_as(&pool, "basurra", cookie).await;
        assert_eq!(response.body, nothing_found("basurra"), "{cookie:?}");
    }

    unhide_solution_by_number(&pool, solution_number_given("1").unwrap())
        .await
        .unwrap();

    assert_eq!(found(&pool, "basura").await, ["Mapa de la basura"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_solution_is_found_by_nobody(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    Stored::named("Mapa de la basura")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;

    let solution = SolutionToRemove::read("1", "spam").unwrap();
    remove_solution_by_number(&pool, &common::empty_store(), &solution)
        .await
        .unwrap();

    for cookie in [None, Some(ana.cookie.as_str())] {
        for words in ["basura", "basurra"] {
            let response = search_as(&pool, words, cookie).await;
            assert_eq!(response.body, nothing_found(words), "{cookie:?}");
        }
    }
}

// What an answer holds.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_item_is_the_card_a_public_page_shows(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    Stored::named("Mapa de la basura")
        .at("minka-ec/mapa-basura")
        .described("Muestra\nel camino.")
        .used_at("https://basura.example.org")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;

    let response = search(&pool, "mapa").await;
    let on_her_page = send(&pool, Method::GET, "/api/v1/members/ana/solutions", None).await;

    let mut card = on_her_page.body["solutions"]["items"][0].clone();
    // A search never answers a Hidden one, so it does not say that it is not.
    card.as_object_mut().unwrap().remove("hidden").unwrap();
    assert_eq!(response.body["items"], json!([card]));
    assert_eq!(card["slug"], "mapa-de-la-basura");
    assert_eq!(card["excerpt"], "Muestra el camino.");
    assert_eq!(card["repository"]["path"], "minka-ec/mapa-basura");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_answer_holds_the_cleaned_words_cut_to_a_hundred_characters(pool: PgPool) {
    Stored::named("Mapa de la basura").store(&pool).await;

    let response = search(&pool, "  mapa \n\t basura  ").await;
    assert_eq!(response.body["query"], "mapa basura");
    assert_eq!(names(&response), ["Mapa de la basura"]);

    // 100 characters of words the Solution holds, the last `mapa`; the 101st makes it `mapax`,
    // which it does not hold, so only the cut finds it.
    let hundred = format!("{}mapa", "basura ".repeat(13) + "mapa ");
    assert_eq!(hundred.chars().count(), 100);
    let response = search(&pool, &format!("{hundred}x")).await;
    assert_eq!(response.body["query"], hundred.as_str());
    assert_eq!(names(&response), ["Mapa de la basura"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn missing_empty_and_filler_words_find_nothing(pool: PgPool) {
    Stored::named("Mapa de la basura").store(&pool).await;

    let missing = send(&pool, Method::GET, "/api/v1/solutions/search", None).await;
    assert_eq!(missing.body, nothing_found(""));
    assert_eq!(search(&pool, "").await.body, nothing_found(""));
    assert_eq!(search(&pool, " \n ").await.body, nothing_found(""));
    assert_eq!(search(&pool, "de la").await.body, nothing_found("de la"));
    assert_eq!(
        search(&pool, "xilofonista").await.body,
        nothing_found("xilofonista")
    );
}

// Similar Solutions.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_mistyped_name_answers_similar_solutions_with_the_right_one_first(pool: PgPool) {
    Stored::named("Cuaderno de la feria").store(&pool).await;
    Stored::named("Cuadernos escolares")
        .posted_days_ago(1)
        .store(&pool)
        .await;
    Stored::named("Fila virtual").store(&pool).await;

    let response = search(&pool, "quaderno").await;

    assert_eq!(
        names(&response),
        ["Cuaderno de la feria", "Cuadernos escolares"]
    );
    assert_eq!(response.body["similar"], true);
    assert_eq!(response.body["total"], 2);
    assert_eq!(response.body["page"], 1);
    assert_eq!(response.body["query"], "quaderno");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_mistyped_last_part_of_the_path_is_similar_and_the_rest_of_the_path_is_not(pool: PgPool) {
    Stored::named("Recolección al día")
        .at("vecindario/movilidad/Basurero")
        .store(&pool)
        .await;

    assert_eq!(similar(&pool, "basurrero").await, ["Recolección al día"]);
    assert_eq!(
        similar(&pool, "recoleccion al dya").await,
        ["Recolección al día"]
    );
    for words in ["vecindaryo", "mobilidad"] {
        assert_eq!(similar(&pool, words).await, Vec::<String>::new(), "{words}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_description_is_similar_to_nothing(pool: PgPool) {
    Stored::named("Fila virtual")
        .described("Reparte los cupos por mensaje de texto.")
        .store(&pool)
        .await;

    assert_eq!(
        search(&pool, "mensage").await.body,
        nothing_found("mensage")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_exact_match_never_carries_similar_solutions(pool: PgPool) {
    Stored::named("Mapa de la basura").store(&pool).await;
    Stored::named("Mapas de las basuras").store(&pool).await;
    Stored::named("Basurero").store(&pool).await;

    // "Basurero" is similar to the word and matches it in no way.
    assert_eq!(
        found(&pool, "basura").await,
        ["Mapas de las basuras", "Mapa de la basura"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn words_left_out_with_a_minus_and_filler_words_are_similar_to_nothing(pool: PgPool) {
    Stored::named("Mapa de la basura").store(&pool).await;

    for words in ["-basura", "de la", "-\"mapa de la basura\""] {
        assert_eq!(search(&pool, words).await.body, nothing_found(words));
    }
    // A typo beside a word left out is compared without it.
    assert_eq!(
        similar(&pool, "basurra -buses").await,
        ["Mapa de la basura"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn at_most_twenty_similar_solutions_come_back_on_one_page_whatever_page_and_per_page_say(
    pool: PgPool,
) {
    twenty_five_maps(&pool).await;

    let response = send(
        &pool,
        Method::GET,
        "/api/v1/solutions/search?q=mappa&page=3&perPage=5",
        None,
    )
    .await;

    assert_eq!(names(&response).len(), 20);
    assert_eq!(names(&response)[0], "Mapa 25");
    assert_eq!(response.body["similar"], true);
    assert_eq!(response.body["total"], 20);
    assert_eq!(response.body["page"], 1);
    assert_eq!(response.body["perPage"], 20);
}

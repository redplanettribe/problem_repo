//! The threshold of similar **Solutions** checked against the dev seed's names (spec #333,
//! "Search, in the second pull request"): it is the one **Problems** use, and this sample is
//! what says that Solutions need none of their own. Typos and parts of the seed's names that
//! must find their Solution, words that must find nothing, and the misses the threshold
//! accepts, searched through `GET /api/v1/solutions/search` against a freshly migrated and
//! seeded Postgres in production's `C` locale.
//!
//! Each typo has no exact match, so it reaches the fallback. A change to the threshold, to the
//! fold, to what the fallback compares or to the seed's names shows here first.
//!
//! What the sample showed: a name is a few words, as a title is, so the scores fall on the same
//! fractions. A typo of a word of five letters or more keeps more than half of its trigrams
//! (`quaderno` 0.67, `pradas` 0.57, `virtal` 0.57), and a word that only starts like a name
//! scores one half or less (`paraditas` 0.50 against "Paradas", `vivero` 0.43 against "vivo"). A word related to a name can pass, as for Problems: `feriado` finds
//! "feria" (0.625) and `virtud` finds "virtual" (0.71).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{Method, StatusCode};
use sqlx::PgPool;

use common::{TestResponse, percent_encoded, send};

/// Typos and parts of words, each with the seed's Solution it must find.
const FOUND: [(&str, &str); 14] = [
    ("quaderno", "Cuaderno de la feria"),
    ("cuader", "Cuaderno de la feria"),
    ("ferria", "Cuaderno de la feria"),
    ("busses", "Buses en vivo"),
    ("paradaz", "Paradas de Quito"),
    ("pradas", "Paradas de Quito"),
    ("quitto", "Paradas de Quito"),
    ("rutass", "Rutas a pie"),
    ("rutaz", "Rutas a pie"),
    ("filla", "Fila virtual"),
    ("virtal", "Fila virtual"),
    ("birtual", "Fila virtual"),
    // Typed as the Repository is named, without its hyphen.
    ("filavirtual", "Fila virtual"),
    ("fila-virtua", "Fila virtual"),
];

/// Words that are no typo of a name, and typos of the **Hidden** "Baches a la vista".
const NOTHING: [&str; 8] = [
    "xilofonista",
    "perro",
    "ruido",
    "vida",
    "paraditas",
    "vivero",
    "bachez",
    "vaches",
];

/// The misses the threshold accepts: a swapped pair or a dropped letter in a short word leaves
/// half of its trigrams or fewer (`cuadreno` 0.44, `rustas` 0.44, `fial` 0.40, `qito` 0.40), and
/// so do three words typed as one (`busesenvivo` 0.44).
const MISSED: [(&str, &str); 5] = [
    ("cuadreno", "Cuaderno de la feria"),
    ("rustas", "Rutas a pie"),
    ("fial", "Fila virtual"),
    ("qito", "Paradas de Quito"),
    ("busesenvivo", "Buses en vivo"),
];

/// Searches `word` logged out.
async fn search(pool: &PgPool, word: &str) -> TestResponse {
    let uri = format!("/api/v1/solutions/search?q={}", percent_encoded(word));
    let response = send(pool, Method::GET, &uri, None).await;
    assert_eq!(response.status, StatusCode::OK, "{word}: {}", response.body);
    response
}

fn names(response: &TestResponse) -> Vec<&str> {
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_typo_of_a_seeded_name_finds_its_solution_among_similar_ones(pool: PgPool) {
    let mut wrong = Vec::new();
    for (word, name) in FOUND {
        let response = search(&pool, word).await;
        if response.body["similar"] != true || !names(&response).contains(&name) {
            wrong.push(format!("{word} -> {}", response.body));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_word_that_must_find_nothing_finds_nothing(pool: PgPool) {
    let mut wrong = Vec::new();
    for word in NOTHING {
        let response = search(&pool, word).await;
        if response.body["total"] != 0 || response.body["similar"] != false {
            wrong.push(format!("{word} -> {}", response.body));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_accepted_misses_do_not_find_their_solution(pool: PgPool) {
    let mut wrong = Vec::new();
    for (word, name) in MISSED {
        let response = search(&pool, word).await;
        if names(&response).contains(&name) {
            wrong.push(format!("{word} -> {}", response.body));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

//! Searching **Problems** by keyword through `GET /api/v1/problems/search` (spec #268), their
//! **Tags** and the names of their **Categories** included (spec #311), calling
//! the axum `Router` directly against a freshly migrated Postgres per test, in production's `C`
//! locale.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    MemoryStore, ProblemToHide, ProblemToRemove, StoreAdapter, TagToMerge, hide_problem_by_number,
    merge_tag_by_name, problem_number_given, refuse_tag_by_name, remove_problem_by_number,
    tag_given, unhide_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, edit_problem_as, from_the_site, logged_in_member,
    post_problem_as, seeded_vecina, send,
};

/// A Problem as a test stores it; `days_ago` orders the Problems by when they were posted.
struct Stored<'a> {
    title: &'a str,
    place: Option<&'a str>,
    description: &'a str,
    days_ago: i32,
    posted_by: Option<Uuid>,
}

impl<'a> Stored<'a> {
    fn titled(title: &'a str) -> Self {
        Self {
            title,
            place: None,
            description: "",
            days_ago: 0,
            posted_by: None,
        }
    }

    fn at(self, place: &'a str) -> Self {
        Self {
            place: Some(place),
            ..self
        }
    }

    fn described(self, description: &'a str) -> Self {
        Self {
            description,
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

    /// Stores it, numbered after those stored before it.
    async fn store(self, pool: &PgPool) {
        sqlx::query(
            "INSERT INTO problems (title, place, description, posted_by, created_at, updated_at)
             VALUES ($1, $2, $3, $4, now() - $5 * interval '1 day', now() - $5 * interval '1 day')",
        )
        .bind(self.title)
        .bind(self.place)
        .bind(self.description)
        .bind(self.posted_by)
        .bind(self.days_ago)
        .execute(pool)
        .await
        .unwrap();
    }
}

/// `words` as a query string carries them: every byte but a letter or a digit escaped.
fn encoded(words: &str) -> String {
    words
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Searches `words` as `cookie`'s browser, or logged out.
async fn search_as(pool: &PgPool, words: &str, cookie: Option<&str>) -> TestResponse {
    let uri = format!("/api/v1/problems/search?q={}", encoded(words));
    send(pool, Method::GET, &uri, cookie).await
}

/// Searches `words` logged out.
async fn search(pool: &PgPool, words: &str) -> TestResponse {
    search_as(pool, words, None).await
}

/// The titles of the Problems an answer found, in its order.
fn titles(response: &TestResponse) -> Vec<&str> {
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

/// The titles `words` finds, logged out.
async fn found(pool: &PgPool, words: &str) -> Vec<String> {
    titles(&search(pool, words).await)
        .into_iter()
        .map(str::to_owned)
        .collect()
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
async fn a_word_of_the_title_finds_the_problem(pool: PgPool) {
    Stored::titled("Falta un contenedor de vidrio")
        .store(&pool)
        .await;
    Stored::titled("Baches en la calle Larga")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "vidrio").await,
        ["Falta un contenedor de vidrio"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_place_finds_the_problem(pool: PgPool) {
    Stored::titled("Baches en la calle")
        .at("Chillogallo")
        .store(&pool)
        .await;
    Stored::titled("Falta alumbrado")
        .at("Cumbayá")
        .store(&pool)
        .await;

    assert_eq!(found(&pool, "chillogallo").await, ["Baches en la calle"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_description_finds_the_problem(pool: PgPool) {
    Stored::titled("Baches en la calle")
        .described("Los buses esquivan los huecos.")
        .store(&pool)
        .await;
    Stored::titled("Falta alumbrado")
        .described("No hay luz.")
        .store(&pool)
        .await;

    assert_eq!(found(&pool, "huecos").await, ["Baches en la calle"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_posters_username_does_not_find_the_problem(pool: PgPool) {
    let gaviota = logged_in_member(&pool, "Gaviota").await;
    Stored::titled("Baches en la calle")
        .posted_by(gaviota.member.id().as_uuid())
        .store(&pool)
        .await;

    let response = search(&pool, "Gaviota").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found("Gaviota"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_words_find_only_the_problems_that_hold_both(pool: PgPool) {
    Stored::titled("Agua turbia en el barrio")
        .store(&pool)
        .await;
    Stored::titled("Agua cortada sin aviso").store(&pool).await;
    Stored::titled("Basura en el barrio").store(&pool).await;

    assert_eq!(
        found(&pool, "agua barrio").await,
        ["Agua turbia en el barrio"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_quoted_phrase_finds_only_the_problems_that_hold_its_words_together(pool: PgPool) {
    Stored::titled("No hay agua potable").store(&pool).await;
    Stored::titled("El agua del pozo no es potable")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "\"agua potable\"").await,
        ["No hay agua potable"]
    );
    assert_eq!(found(&pool, "agua potable").await.len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_after_a_minus_leaves_out_the_problems_that_hold_it(pool: PgPool) {
    Stored::titled("No hay agua potable").store(&pool).await;
    Stored::titled("Agua turbia en el barrio")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "agua -potable").await,
        ["Agua turbia en el barrio"]
    );
}

// Folding and stemming, each a named case (spec #268, Testing Decisions 2).

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn organizacion_finds_organizacion_with_its_accent(pool: PgPool) {
    Stored::titled("Organización de la feria")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "organizacion").await,
        ["Organización de la feria"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nino_finds_nino_with_its_n_tilde(pool: PgPool) {
    Stored::titled("Un niño perdido en el parque")
        .store(&pool)
        .await;

    assert_eq!(found(&pool, "nino").await, ["Un niño perdido en el parque"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn jardin_in_capitals_finds_jardines(pool: PgPool) {
    Stored::titled("Los jardines del barrio están secos")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "JARDÍN").await,
        ["Los jardines del barrio están secos"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn arboles_in_capitals_finds_arbol(pool: PgPool) {
    Stored::titled("Un árbol caído en la vereda")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "ÁRBOLES").await,
        ["Un árbol caído en la vereda"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn organizaciones_finds_organizacion(pool: PgPool) {
    Stored::titled("Organización de la feria")
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "organizaciones").await,
        ["Organización de la feria"]
    );
}

/// A known miss, accepted in #164 (spec #268, "Known misses"): a test so that a change that
/// fixes or worsens it is seen. The exact search misses it, so it comes back only as similar.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn organizacion_finds_organizaciones_only_as_similar(pool: PgPool) {
    Stored::titled("Organizaciones del barrio")
        .store(&pool)
        .await;

    let response = search(&pool, "organizacion").await;

    assert_eq!(titles(&response), ["Organizaciones del barrio"]);
    assert_eq!(response.body["similar"], true);
}

// The order.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_title_match_is_above_a_place_match_above_a_description_match(pool: PgPool) {
    // The oldest holds the word in its title and the newest in its description, so the order
    // by date alone would be the reverse.
    Stored::titled("Falta un contenedor de vidrio")
        .posted_days_ago(3)
        .store(&pool)
        .await;
    Stored::titled("Basura acumulada")
        .at("Junto al vidrio de la esquina")
        .posted_days_ago(2)
        .store(&pool)
        .await;
    Stored::titled("Botellas en la calle")
        .described("Nadie recoge el vidrio.")
        .posted_days_ago(1)
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "vidrio").await,
        [
            "Falta un contenedor de vidrio",
            "Basura acumulada",
            "Botellas en la calle",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn equal_matches_are_newest_first(pool: PgPool) {
    Stored::titled("Vidrio roto en el parque")
        .posted_days_ago(2)
        .store(&pool)
        .await;
    Stored::titled("Vidrio roto en la plaza")
        .posted_days_ago(1)
        .store(&pool)
        .await;
    Stored::titled("Vidrio roto en la acera")
        .posted_days_ago(3)
        .store(&pool)
        .await;

    assert_eq!(
        found(&pool, "vidrio").await,
        [
            "Vidrio roto en la plaza",
            "Vidrio roto en el parque",
            "Vidrio roto en la acera",
        ]
    );
}

// Paging.

/// Stores 25 Problems that hold `vidrio`, `Vidrio 1` the oldest and `Vidrio 25` the newest, and
/// one that does not.
async fn twenty_five_with_vidrio(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO problems (title, description, created_at, updated_at)
         SELECT 'Vidrio ' || n, '', now() - (30 - n) * interval '1 day',
                now() - (30 - n) * interval '1 day'
         FROM generate_series(1, 25) AS n",
    )
    .execute(pool)
    .await
    .unwrap();
    Stored::titled("Baches en la calle").store(pool).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn twenty_are_found_to_a_page_with_the_total_across_pages(pool: PgPool) {
    twenty_five_with_vidrio(&pool).await;

    let response = search(&pool, "vidrio").await;

    let expected: Vec<String> = (6..=25).rev().map(|n| format!("Vidrio {n}")).collect();
    assert_eq!(titles(&response), expected);
    assert_eq!(response.body["page"], 1);
    assert_eq!(response.body["perPage"], 20);
    assert_eq!(response.body["total"], 25);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_second_page_holds_the_rest(pool: PgPool) {
    twenty_five_with_vidrio(&pool).await;

    let response = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=vidrio&page=2",
        None,
    )
    .await;

    let expected: Vec<String> = (1..=5).rev().map(|n| format!("Vidrio {n}")).collect();
    assert_eq!(titles(&response), expected);
    assert_eq!(response.body["page"], 2);
    assert_eq!(response.body["total"], 25);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_page_past_the_last_finds_nothing_with_the_true_total(pool: PgPool) {
    twenty_five_with_vidrio(&pool).await;

    let response = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=vidrio&page=3",
        None,
    )
    .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({
            "items": [],
            "page": 3,
            "perPage": 20,
            "total": 25,
            "query": "vidrio",
            "similar": false,
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn page_zero_is_a_bad_request(pool: PgPool) {
    twenty_five_with_vidrio(&pool).await;

    let response = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=vidrio&page=0",
        None,
    )
    .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn per_page_sets_the_size_of_a_page(pool: PgPool) {
    twenty_five_with_vidrio(&pool).await;

    let response = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=vidrio&page=2&perPage=10",
        None,
    )
    .await;

    let expected: Vec<String> = (6..=15).rev().map(|n| format!("Vidrio {n}")).collect();
    assert_eq!(titles(&response), expected);
    assert_eq!(response.body["perPage"], 10);
    assert_eq!(response.body["total"], 25);
}

// Who finds what.

/// What `backend problem hide --number <number> --reason spam` runs.
async fn hide(pool: &PgPool, number: &str) {
    let problem = ProblemToHide::read(number, "spam", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_found_by_nobody_its_poster_included_and_found_again_once_unhidden(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    Stored::titled("Vidrio roto en la plaza")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;
    Stored::titled("Vidrio roto en el parque")
        .store(&pool)
        .await;

    hide(&pool, "1").await;

    for cookie in [None, Some(ana.cookie.as_str()), Some(jose.cookie.as_str())] {
        let response = search_as(&pool, "vidrio", cookie).await;
        assert_eq!(
            titles(&response),
            ["Vidrio roto en el parque"],
            "{cookie:?}"
        );
        assert_eq!(response.body["total"], 1, "{cookie:?}");
    }

    unhide_problem_by_number(&pool, problem_number_given("1").unwrap())
        .await
        .unwrap();

    assert_eq!(found(&pool, "plaza").await, ["Vidrio roto en la plaza"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_problem_is_not_found(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let problem = ProblemToRemove::read("1", "spam").unwrap();
    remove_problem_by_number(
        &pool,
        &StoreAdapter::Memory(MemoryStore::default()),
        &problem,
    )
    .await
    .unwrap();

    assert_eq!(search(&pool, "vidrio").await.body, nothing_found("vidrio"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edited_problem_is_found_by_its_new_title_and_not_by_its_old(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    Stored::titled("Falta alumbrado en el parque")
        .described("Desde marzo no hay luz.")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;
    let edit = from_the_site(Method::POST, "/api/v1/problems/1/edit")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &ana.cookie)
        .body(Body::from(
            "title=Baches+en+la+calle+Larga&description=Desde+marzo+no+hay+luz.&category=salud",
        ))
        .unwrap();
    let edited = Site::new(&pool).send_from(NODE_PEER, edit).await;
    assert_eq!(edited.status, StatusCode::SEE_OTHER);

    assert_eq!(found(&pool, "baches").await, ["Baches en la calle Larga"]);
    assert!(found(&pool, "alumbrado").await.is_empty());
}

/// The list's item carries `votedByMe` and no `postedByMe`, and a search's item is the list's,
/// so `votedByMe` is the one thing in the answer that follows the session.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn voted_by_me_follows_the_session_and_nothing_else_does(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    Stored::titled("Vidrio roto en la plaza")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;
    Stored::titled("Vidrio roto en el parque")
        .posted_days_ago(1)
        .store(&pool)
        .await;
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at)
         SELECT id, $1, now() FROM problems WHERE number = 2",
    )
    .bind(ana.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();

    let logged_out = search(&pool, "vidrio").await;
    let as_ana = search_as(&pool, "vidrio", Some(&ana.cookie)).await;
    let as_jose = search_as(&pool, "vidrio", Some(&jose.cookie)).await;

    let voted = |response: &TestResponse| -> Vec<bool> {
        response.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["votedByMe"].as_bool().unwrap())
            .collect()
    };
    assert_eq!(voted(&logged_out), [false, false]);
    assert_eq!(voted(&as_ana), [false, true]);
    assert_eq!(voted(&as_jose), [false, false]);
    let without_voted = |response: &TestResponse| {
        let mut body = response.body.clone();
        for item in body["items"].as_array_mut().unwrap() {
            let item = item.as_object_mut().unwrap();
            assert!(!item.contains_key("postedByMe"), "{item:?}");
            item.remove("votedByMe");
        }
        body
    };
    assert_eq!(without_voted(&as_ana), without_voted(&logged_out));
    assert_eq!(without_voted(&as_jose), without_voted(&logged_out));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_item_is_what_the_list_sends_of_it(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza")
        .at("Quito")
        .described("Hay vidrio por todo el suelo.")
        .store(&pool)
        .await;

    let searched = search(&pool, "vidrio").await;
    let listed = send(&pool, Method::GET, "/api/v1/problems", None).await;

    assert_eq!(searched.body["items"], listed.body["items"]);
}

// The words.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_answer_holds_the_cleaned_words(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = search(&pool, "  vidrio \n\t roto ").await;

    assert_eq!(titles(&response), ["Vidrio roto en la plaza"]);
    assert_eq!(response.body["query"], "vidrio roto");
    assert_eq!(response.body["similar"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hundred_and_one_characters_are_searched_as_the_first_hundred(pool: PgPool) {
    // 100 characters of words the Problem holds, the last `roto`; the 101st makes it `rotox`,
    // which it does not hold, so only the cut finds it.
    let hundred = format!("{}{}roto", "vidrio ".repeat(12), "plaza ".repeat(2));
    assert_eq!(hundred.chars().count(), 100);
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = search(&pool, &format!("{hundred}x")).await;

    assert_eq!(response.body["query"], hundred.as_str());
    assert_eq!(titles(&response), ["Vidrio roto en la plaza"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_empty_search_finds_nothing(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = send(&pool, Method::GET, "/api/v1/problems/search?q=", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found(""));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_search_with_no_words_finds_nothing(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = send(&pool, Method::GET, "/api/v1/problems/search", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found(""));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn words_that_clean_to_nothing_find_nothing(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = search(&pool, " \n\t ").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found(""));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn filler_words_find_nothing(pool: PgPool) {
    Stored::titled("La calle de la plaza")
        .described("De la esquina a la plaza.")
        .store(&pool)
        .await;

    let response = search(&pool, "de la").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found("de la"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn words_nothing_holds_find_nothing(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = search(&pool, "xilófono").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found("xilófono"));
}

// Similar Problems.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_typo_with_no_exact_match_answers_similar_problems_with_the_right_one_first(
    pool: PgPool,
) {
    Stored::titled("Semáforo dañado en la esquina")
        .posted_days_ago(1)
        .store(&pool)
        .await;
    Stored::titled("Basura en la plaza").store(&pool).await;

    let response = search(&pool, "semafaro").await;

    assert_eq!(titles(&response), ["Semáforo dañado en la esquina"]);
    assert_eq!(response.body["similar"], true);
    assert_eq!(response.body["total"], 1);
    assert_eq!(response.body["query"], "semafaro");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn part_of_a_word_answers_the_problem_it_belongs_to(pool: PgPool) {
    Stored::titled("Contenedores de reciclaje llenos")
        .store(&pool)
        .await;
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;

    let response = search(&pool, "recicl").await;

    assert_eq!(titles(&response), ["Contenedores de reciclaje llenos"]);
    assert_eq!(response.body["similar"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_place_is_similar_too(pool: PgPool) {
    Stored::titled("Parada de bus sin techo")
        .at("La Floresta")
        .store(&pool)
        .await;

    assert_eq!(found(&pool, "floreta").await, ["Parada de bus sin techo"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_the_description_is_similar_to_nothing(pool: PgPool) {
    Stored::titled("Parada de bus sin techo")
        .described("Cuando llueve la gente espera bajo el semáforo.")
        .store(&pool)
        .await;

    let response = search(&pool, "semafaro").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found("semafaro"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_most_similar_come_first_then_the_newest(pool: PgPool) {
    Stored::titled("Semafarito roto")
        .posted_days_ago(3)
        .store(&pool)
        .await;
    Stored::titled("Semáforo apagado")
        .posted_days_ago(2)
        .store(&pool)
        .await;
    Stored::titled("Un semáforo").store(&pool).await;
    Stored::titled("Semana sin agua").store(&pool).await;

    assert_eq!(
        found(&pool, "semafaro").await,
        ["Semafarito roto", "Un semáforo", "Semáforo apagado"]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_search_with_an_exact_match_never_carries_similar_problems(pool: PgPool) {
    Stored::titled("Vidrio roto en la plaza").store(&pool).await;
    // As similar to `plaza` as a typo is to its word, but not an exact match.
    Stored::titled("Plazoleta sin bancas").store(&pool).await;

    let response = search(&pool, "plaza").await;

    assert_eq!(titles(&response), ["Vidrio roto en la plaza"]);
    assert_eq!(response.body["similar"], false);
    assert_eq!(response.body["total"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn filler_words_are_similar_to_nothing(pool: PgPool) {
    // `de la` is a whole extent of this title, so a fallback would find it.
    Stored::titled("La calle de la plaza").store(&pool).await;

    let response = search(&pool, "de la").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, nothing_found("de la"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn at_most_twenty_similar_problems_come_back_on_one_page_whatever_page_and_per_page_say(
    pool: PgPool,
) {
    sqlx::query(
        "INSERT INTO problems (title, description, created_at, updated_at)
         SELECT 'Semáforo ' || n, '', now() - (30 - n) * interval '1 day',
                now() - (30 - n) * interval '1 day'
         FROM generate_series(1, 25) AS n",
    )
    .execute(&pool)
    .await
    .unwrap();
    let newest: Vec<String> = (6..=25).rev().map(|n| format!("Semáforo {n}")).collect();

    for query in ["", "&page=2", "&perPage=5", "&page=3&perPage=100"] {
        let response = send(
            &pool,
            Method::GET,
            &format!("/api/v1/problems/search?q=semafaro{query}"),
            None,
        )
        .await;

        assert_eq!(titles(&response), newest, "{query}");
        assert_eq!(response.body["similar"], true, "{query}");
        assert_eq!(response.body["total"], 20, "{query}");
        assert_eq!(response.body["page"], 1, "{query}");
        assert_eq!(response.body["perPage"], 20, "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_similar_to_nothing_for_its_poster_either(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    Stored::titled("Semáforo dañado en la esquina")
        .posted_by(ana.member.id().as_uuid())
        .store(&pool)
        .await;
    Stored::titled("Semáforo apagado").store(&pool).await;

    hide(&pool, "1").await;

    for cookie in [None, Some(ana.cookie.as_str())] {
        let response = search_as(&pool, "semafaro", cookie).await;
        assert_eq!(titles(&response), ["Semáforo apagado"], "{cookie:?}");
        assert_eq!(response.body["total"], 1, "{cookie:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_similar_problem_is_what_the_list_sends_of_it(pool: PgPool) {
    Stored::titled("Semáforo dañado en la esquina")
        .at("Quito")
        .described("Lleva una semana apagado.")
        .store(&pool)
        .await;

    let similar = search(&pool, "semafaro").await;
    let list = send(&pool, Method::GET, "/api/v1/problems", None).await;

    assert_eq!(similar.body["items"], list.body["items"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn words_left_out_with_a_minus_are_similar_to_nothing(pool: PgPool) {
    Stored::titled("Basura en la esquina").store(&pool).await;

    for words in ["-basura", "-\"basura en la esquina\""] {
        let response = search(&pool, words).await;

        assert_eq!(response.status, StatusCode::OK, "{words}");
        assert_eq!(response.body, nothing_found(words), "{words}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_typo_beside_a_word_left_out_is_compared_without_it(pool: PgPool) {
    Stored::titled("Semáforo dañado").store(&pool).await;

    let response = search(&pool, "semafaro -xilofono").await;

    assert_eq!(titles(&response), ["Semáforo dañado"]);
    assert_eq!(response.body["similar"], true);
}

// Tags and the names of Categories (spec #311, "Search").

/// Asserts the form was saved: sent on with no `error=`.
fn assert_saved(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    let location = response.header(header::LOCATION);
    assert!(!location.contains("error="), "{location}");
}

/// A new **Member** named `username` posts the form `body`; each post here is its own
/// Member's, so no posting cap is reached.
async fn posted(pool: &PgPool, username: &str, body: &str) -> LoggedIn {
    let member = logged_in_member(pool, username).await;
    assert_saved(&post_problem_as(pool, &member, body).await);
    member
}

/// Backdates the **Problem** titled `title` to `days_ago` days back, to order the matches as
/// `Stored::posted_days_ago` does.
async fn backdate(pool: &PgPool, title: &str, days_ago: i32) {
    sqlx::query(
        "UPDATE problems
         SET created_at = now() - $2 * interval '1 day', updated_at = now() - $2 * interval '1 day'
         WHERE title = $1",
    )
    .bind(title)
    .bind(days_ago)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_a_tag_finds_the_problem_with_and_without_its_accent(pool: PgPool) {
    posted(
        &pool,
        "Ana",
        "title=Falta+una+rampa&description=No+hay+acceso.&category=salud\
         &tags=Ciclov%C3%ADa+rota%2C+norte",
    )
    .await;
    Stored::titled("Basura en la plaza").store(&pool).await;

    for typed in ["ciclovía", "ciclovia", "CICLOVIA", "Ciclovía rota"] {
        assert_eq!(found(&pool, typed).await, ["Falta una rampa"], "{typed:?}");
    }
    assert_eq!(found(&pool, "norte").await, ["Falta una rampa"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_a_categorys_name_finds_the_problem(pool: PgPool) {
    posted(
        &pool,
        "Ana",
        "title=Falta+una+rampa&description=No+hay+acceso.\
         &category=movilidad&category=servicios-basicos",
    )
    .await;
    Stored::titled("Basura en la plaza").store(&pool).await;

    for typed in ["transporte", "movilidad", "servicios", "basicos", "básicos"] {
        assert_eq!(found(&pool, typed).await, ["Falta una rampa"], "{typed:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_takes_the_words_of_the_tags_and_categories_it_took_off_and_adds_the_new_ones(
    pool: PgPool,
) {
    let ana = posted(
        &pool,
        "Ana",
        "title=Falta+una+rampa&description=No+hay+acceso.&category=movilidad\
         &tags=ciclov%C3%ADa",
    )
    .await;
    assert_eq!(found(&pool, "ciclovia").await, ["Falta una rampa"]);
    assert_eq!(found(&pool, "transporte").await, ["Falta una rampa"]);

    let edited = edit_problem_as(
        &pool,
        &ana,
        1,
        "title=Falta+una+rampa&description=No+hay+acceso.&category=salud\
         &tags=sem%C3%A1foro",
    )
    .await;
    assert_saved(&edited);

    for gone in ["ciclovia", "transporte", "movilidad"] {
        assert_eq!(
            search(&pool, gone).await.body,
            nothing_found(gone),
            "{gone:?}"
        );
    }
    for added in ["semaforo", "semáforo", "salud"] {
        assert_eq!(found(&pool, added).await, ["Falta una rampa"], "{added:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_tag_match_ranks_as_a_place_match_between_a_title_and_a_description_match(pool: PgPool) {
    Stored::titled("Falta un contenedor de vidrio")
        .posted_days_ago(5)
        .store(&pool)
        .await;
    Stored::titled("Basura en la esquina")
        .at("Junto al vidrio")
        .posted_days_ago(4)
        .store(&pool)
        .await;
    posted(
        &pool,
        "Ana",
        "title=Botellas+rotas&description=Nadie+recoge.&category=otro&tags=vidrio",
    )
    .await;
    backdate(&pool, "Botellas rotas", 3).await;
    Stored::titled("Basura en el parque")
        .at("Al lado del vidrio")
        .posted_days_ago(2)
        .store(&pool)
        .await;
    posted(
        &pool,
        "Bea",
        "title=Cristales+en+la+acera&description=Nadie+recoge.&category=otro&tags=vidrio",
    )
    .await;
    backdate(&pool, "Cristales en la acera", 1).await;
    Stored::titled("Botellas en la calle")
        .described("Nadie recoge el vidrio.")
        .store(&pool)
        .await;

    // The Place and Tag matches interleave by date alone, so they rank the same.
    assert_eq!(
        found(&pool, "vidrio").await,
        [
            "Falta un contenedor de vidrio",
            "Cristales en la acera",
            "Basura en el parque",
            "Botellas rotas",
            "Basura en la esquina",
            "Botellas en la calle",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_a_tag_or_a_categorys_name_is_similar_to_nothing(pool: PgPool) {
    posted(
        &pool,
        "Ana",
        "title=Falta+una+rampa&description=No+hay+acceso.&category=movilidad\
         &tags=ciclov%C3%ADa",
    )
    .await;

    // The similar Problems are read from the title and the Place only.
    for typo in ["ciclovya", "transprte"] {
        assert_eq!(
            search(&pool, typo).await.body,
            nothing_found(typo),
            "{typo:?}"
        );
    }
}

// The dev seed (spec #268, "The dev seed").

/// How many of the seed's Problems hold `word` in their title, their description and their
/// Place, each folded as search folds it, Hidden ones included.
async fn seeded_holding(pool: &PgPool, word: &str) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE search_fold(title) LIKE '%' || search_fold($1) || '%'),
                count(*) FILTER (WHERE search_fold(description) LIKE '%' || search_fold($1) || '%'),
                count(*) FILTER (WHERE search_fold(place) LIKE '%' || search_fold($1) || '%')
         FROM problems",
    )
    .bind(word)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_dev_seed_shows_every_state_of_search(pool: PgPool) {
    // An accented capital and an ñ, searched without them.
    assert_eq!(
        found(&pool, "arboles").await,
        ["Árboles caídos que nadie retira"]
    );
    assert_eq!(
        found(&pool, "banos").await,
        ["Baños públicos cerrados en el mercado"]
    );

    // A singular and its plural, in different Problems, each finding both.
    for word in ["parque", "parques"] {
        let mut titles = found(&pool, word).await;
        titles.sort();
        assert_eq!(
            titles,
            [
                "Parque sin bancas ni sombra",
                "Parques cerrados los fines de semana"
            ],
            "{word}"
        );
    }

    // A word only in a Place, and one only in a description.
    assert_eq!(
        found(&pool, "cuenca").await,
        ["Cuidado de niños entre vecinos"]
    );
    assert_eq!(seeded_holding(&pool, "cuenca").await, (0, 0, 1));
    assert_eq!(
        found(&pool, "madrugada").await,
        ["Turnos en centros de salud del barrio"]
    );
    assert_eq!(seeded_holding(&pool, "madrugada").await, (0, 1, 0));

    // The Hidden Problem's word: held by it alone, found by nobody, its poster included, and
    // similar to nothing.
    assert_eq!(seeded_holding(&pool, "inventario").await, (1, 0, 0));
    let vecina = seeded_vecina(&pool).await;
    for cookie in [None, Some(vecina.cookie.as_str())] {
        let response = search_as(&pool, "inventario", cookie).await;
        assert_eq!(response.body, nothing_found("inventario"), "{cookie:?}");
    }

    // A word only in a Tag, typed without its ñ, and one only in a Category's name (spec
    // #311, "Search"): found by the Problems that carry the Tag and those filed under the
    // Category, and held by no title, description or Place.
    let mut titles = found(&pool, "ninez").await;
    titles.sort();
    assert_eq!(
        titles,
        [
            "Clases de refuerzo escolar gratuitas",
            "Cuidado de niños entre vecinos",
            "Internet lento en la escuela pública",
            "Transporte escolar inseguro",
        ]
    );
    assert_eq!(seeded_holding(&pool, "ninez").await, (0, 0, 0));
    let mut titles = found(&pool, "gobierno").await;
    titles.sort();
    assert_eq!(
        titles,
        [
            "Calles sin nombre ni numeración",
            "Turnos en centros de salud del barrio",
        ]
    );
    assert_eq!(seeded_holding(&pool, "gobierno").await, (0, 0, 0));

    // A word more than 20 Problems that are not Hidden share, so the page links show.
    let first = search(&pool, "barrio").await;
    assert_eq!(first.body["total"], 22, "{}", first.body);
    assert_eq!(first.body["items"].as_array().unwrap().len(), 20);
    let second = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=barrio&page=2",
        None,
    )
    .await;
    assert_eq!(second.body["items"].as_array().unwrap().len(), 2);
}

// After a maintainer's command on a Tag (spec #311, "Refusing, allowing and merging").

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refused_tag_no_longer_finds_the_problems_it_was_on_hidden_ones_included(pool: PgPool) {
    posted(
        &pool,
        "Ana",
        "title=Falta+una+rampa&description=No+hay+acceso.&category=salud&tags=groseria%2C+norte",
    )
    .await;
    posted(
        &pool,
        "Beto",
        "title=Basura+en+la+plaza&description=Nada.&category=salud&tags=Groser%C3%ADa",
    )
    .await;
    hide(&pool, "2").await;
    assert_eq!(found(&pool, "groseria").await, ["Falta una rampa"]);

    refuse_tag_by_name(&pool, &tag_given("groseria").unwrap())
        .await
        .unwrap();

    assert_eq!(
        search(&pool, "groseria").await.body,
        nothing_found("groseria")
    );
    assert_eq!(found(&pool, "norte").await, ["Falta una rampa"]);
    unhide_problem_by_number(&pool, 2).await.unwrap();
    assert_eq!(
        search(&pool, "groseria").await.body,
        nothing_found("groseria")
    );
    assert_eq!(found(&pool, "salud").await.len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merged_away_tag_no_longer_finds_the_problem_and_the_target_does(pool: PgPool) {
    posted(
        &pool,
        "Ana",
        "title=Falta+una+rampa&description=No+hay+acceso.&category=salud&tags=basuras",
    )
    .await;
    Stored::titled("Hay escombros").store(&pool).await;

    merge_tag_by_name(&pool, &TagToMerge::read("basuras", "residuos").unwrap())
        .await
        .unwrap();

    assert_eq!(
        search(&pool, "basuras").await.body,
        nothing_found("basuras")
    );
    assert_eq!(found(&pool, "residuos").await, ["Falta una rampa"]);
}

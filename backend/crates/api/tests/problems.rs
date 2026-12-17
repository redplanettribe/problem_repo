//! In-process tests of `GET /api/v1/problems`, calling the axum `Router` directly against a
//! freshly migrated Postgres per test.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use api::{AppState, router};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

struct TestResponse {
    status: StatusCode,
    content_type: String,
    body: Value,
}

async fn request(pool: PgPool, method: Method, uri: &str) -> TestResponse {
    let response = router(AppState {
        pool,
        version: "dev",
        public_origin: "http://localhost:3000".parse().unwrap(),
        email_sender: api::SenderAdapter::Recording(api::RecordingSender::default()),
        block_list_key: api::BlockListKey::new("not-a-secret").unwrap(),
        image_store: api::StoreAdapter::Memory(api::MemoryStore::default()),
        image_cleaner: api::JpegCleaner::new(),
        repository_hosts: api::HostsAdapter::Sample,
    })
    .oneshot(
        Request::builder()
            .method(method)
            .uri(uri)
            // What a browser sends from the site's own pages; the CSRF check refuses a write
            // without it (ADR 0011).
            .header("sec-fetch-site", "same-origin")
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    TestResponse {
        status,
        content_type,
        body: serde_json::from_slice(&body).unwrap(),
    }
}

async fn get(pool: PgPool, uri: &str) -> TestResponse {
    request(pool, Method::GET, uri).await
}

/// Inserts `count` Problems titled `Problem 1` (oldest) to `Problem <count>` (newest), one day apart.
async fn insert_problems(pool: &PgPool, count: i32) {
    sqlx::query(
        "INSERT INTO problems (title, description, created_at, updated_at)
         SELECT 'Problem ' || n, 'Description ' || n,
                timestamptz '2026-01-01 00:00:00Z' + n * interval '1 day',
                timestamptz '2026-01-01 00:00:00Z' + n * interval '1 day'
         FROM generate_series(1, $1) AS n",
    )
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

fn titles(body: &Value) -> Vec<&str> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_empty_table_lists_no_problems(pool: PgPool) {
    let response = get(pool, "/api/v1/problems").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.content_type, "application/json");
    assert_eq!(
        response.body,
        json!({
            "items": [], "page": 1, "perPage": 20, "total": 0, "category": null, "tag": null,
        })
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_seeded_problems_are_listed_newest_first(pool: PgPool) {
    // 7 to 26, the sample search needs (spec #268), fill the first page, so 1 to 6 are on the
    // second: four of vecina's and tendera's one; vecina's Hidden 3 is not listed.
    let response = get(pool, "/api/v1/problems?page=2").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        titles(&response.body),
        [
            "Agua potable cortada sin aviso",
            "Cuidado de niños entre vecinos",
            "Reportar baches y luminarias dañadas",
            "Turnos en centros de salud del barrio",
            "Horarios de buses en tiempo real",
        ]
    );
    assert_eq!(response.body["total"], 25);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_seeded_problems_are_listed_by_votes_with_the_newer_of_the_tie_first(pool: PgPool) {
    let response = get(pool, "/api/v1/problems?order=votes").await;

    assert_eq!(response.status, StatusCode::OK);
    let listed: Vec<(i64, i64)> = response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["number"].as_i64().unwrap(),
                item["votes"].as_i64().unwrap(),
            )
        })
        .collect();
    // The newest of the Problems with no Vote fill the page, so 6 falls off it: search needs
    // 7 to 26 in the sample (spec #268).
    let no_vote_26_down_to_11: Vec<(i64, i64)> =
        (11..=26).rev().map(|number| (number, 0)).collect();
    assert_eq!(listed[..4], [(1, 3), (4, 2), (2, 2), (5, 1)]);
    assert_eq!(listed[4..], no_vote_26_down_to_11);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_listed_problem_has_its_number_slug_and_excerpt_and_no_description(pool: PgPool) {
    sqlx::query(
        "INSERT INTO problems (id, title, description, created_at, updated_at)
         VALUES ('019af5a0-6c00-7000-8000-0000000000aa', 'Niños sin agua, otra vez',
                 'Primer párrafo,\ncon un salto.\n\nSegundo párrafo.',
                 '2026-11-02 08:30:00-05', '2026-11-03 09:00:00.5-05')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = get(pool, "/api/v1/problems").await;

    assert_eq!(
        response.body["items"][0],
        json!({
            "id": "019af5a0-6c00-7000-8000-0000000000aa",
            "number": 1,
            "title": "Niños sin agua, otra vez",
            "slug": "ninos-sin-agua-otra-vez",
            "excerpt": "Primer párrafo, con un salto. Segundo párrafo.",
            "place": null,
            "postedBy": null,
            "createdAt": "2026-11-02T13:30:00Z",
            "updatedAt": "2026-11-03T14:00:00.5Z",
            "votes": 0,
            "votedByMe": false,
            "categories": [],
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn new_problems_get_a_uuid_v7_id_and_timestamps_by_default(pool: PgPool) {
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Title', '')")
        .execute(&pool)
        .await
        .unwrap();

    let response = get(pool, "/api/v1/problems").await;

    let item = &response.body["items"][0];
    let id = item["id"].as_str().unwrap();
    assert_eq!(&id[14..15], "7", "{id} is not a UUIDv7");
    assert!(item["createdAt"].is_string());
    assert_eq!(item["createdAt"], item["updatedAt"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blank_title_is_rejected_by_the_schema(pool: PgPool) {
    let result = sqlx::query("INSERT INTO problems (title, description) VALUES ('  ', '')")
        .execute(&pool)
        .await;

    let error = result.unwrap_err();
    let constraint = error
        .as_database_error()
        .and_then(|error| error.constraint());
    assert_eq!(constraint, Some("problems_title_not_blank"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn pages_split_the_list_newest_first(pool: PgPool) {
    insert_problems(&pool, 5).await;

    let first = get(pool.clone(), "/api/v1/problems?page=1&perPage=2").await;
    let last = get(pool.clone(), "/api/v1/problems?page=3&perPage=2").await;
    let past_the_end = get(pool, "/api/v1/problems?page=4&perPage=2").await;

    assert_eq!(titles(&first.body), ["Problem 5", "Problem 4"]);
    assert_eq!(
        (
            &first.body["page"],
            &first.body["perPage"],
            &first.body["total"]
        ),
        (&json!(1), &json!(2), &json!(5))
    );
    assert_eq!(titles(&last.body), ["Problem 1"]);
    assert_eq!(past_the_end.status, StatusCode::OK);
    assert_eq!(
        past_the_end.body,
        json!({
            "items": [], "page": 4, "perPage": 2, "total": 5, "category": null, "tag": null,
        })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn equal_timestamps_are_ordered_by_id_newest_first(pool: PgPool) {
    sqlx::query(
        "INSERT INTO problems (id, title, description, created_at, updated_at)
         VALUES ('019af5a0-6c00-7000-8000-000000000001', 'Older', '', '2026-01-01Z', '2026-01-01Z'),
                ('019af5a0-6c00-7000-8000-000000000002', 'Newer', '', '2026-01-01Z', '2026-01-01Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = get(pool, "/api/v1/problems").await;

    assert_eq!(titles(&response.body), ["Newer", "Older"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn per_page_is_capped_at_100(pool: PgPool) {
    insert_problems(&pool, 101).await;

    let response = get(pool, "/api/v1/problems?perPage=1000").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["perPage"], 100);
    assert_eq!(response.body["items"].as_array().unwrap().len(), 100);
    assert_eq!(response.body["total"], 101);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn invalid_query_params_are_problem_details(pool: PgPool) {
    for query in [
        "page=0",
        "perPage=0",
        "page=-1",
        "page=abc",
        "perPage=1.5",
        "page=99999999999",
    ] {
        let response = get(pool.clone(), &format!("/api/v1/problems?{query}")).await;

        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(response.content_type, "application/problem+json", "{query}");
        assert_eq!(response.body["type"], "about:blank", "{query}");
        assert_eq!(response.body["title"], "Bad Request", "{query}");
        assert_eq!(response.body["status"], 400, "{query}");
        assert!(response.body["detail"].is_string(), "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_unknown_route_is_a_not_found_problem(pool: PgPool) {
    let response = get(pool, "/api/v1/nothing-here").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.content_type, "application/problem+json");
    assert_eq!(response.body["title"], "Not Found");
    assert_eq!(response.body["status"], 404);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_unsupported_method_is_a_method_not_allowed_problem(pool: PgPool) {
    let response = request(pool, Method::DELETE, "/api/v1/problems").await;

    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.content_type, "application/problem+json");
    assert_eq!(response.body["status"], 405);
}

/// Every Problem's number and title, in order of number.
async fn numbered(pool: &PgPool) -> Vec<(i64, String)> {
    sqlx::query_as("SELECT number, title FROM problems ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn new_problems_are_numbered_in_the_order_they_are_inserted(pool: PgPool) {
    for title in ["First", "Second", "Third"] {
        sqlx::query("INSERT INTO problems (title, description) VALUES ($1, '')")
            .bind(title)
            .execute(&pool)
            .await
            .unwrap();
    }

    assert_eq!(
        numbered(&pool).await,
        [
            (1, "First".to_owned()),
            (2, "Second".to_owned()),
            (3, "Third".to_owned()),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_problems_with_the_same_number_are_rejected_by_the_schema(pool: PgPool) {
    sqlx::query("INSERT INTO problems (number, title, description) VALUES (7, 'First', '')")
        .execute(&pool)
        .await
        .unwrap();

    let result =
        sqlx::query("INSERT INTO problems (number, title, description) VALUES (7, 'Second', '')")
            .execute(&pool)
            .await;

    let error = result.unwrap_err();
    let constraint = error
        .as_database_error()
        .and_then(|error| error.constraint());
    assert_eq!(constraint, Some("problems_number_key"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_dev_seed_is_idempotent(pool: PgPool) {
    async fn snapshot(pool: &PgPool) -> Vec<(String, i64, String, String)> {
        sqlx::query_as(
            "SELECT id::text, number, title,
                    concat_ws(' ', created_at, updated_at, edited_at, posted_by, place,
                              hidden_at, hidden_reason, hidden_note)
             FROM problems ORDER BY id",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    }

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    let once = snapshot(&pool).await;
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    let twice = snapshot(&pool).await;

    assert_eq!(once.len(), 26);
    assert_eq!(once, twice);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_dev_seed_gives_the_sample_problems_counts_of_0_to_3_with_a_tie(pool: PgPool) {
    // Both orders of the list and the tiebreak show something locally, and vecina holds some
    // Votes and not others (spec #237).
    async fn counts_and_voters(pool: &PgPool) -> Vec<(i64, i64, Vec<String>)> {
        sqlx::query_as(
            "SELECT p.number, count(v.member_id),
                    coalesce(array_agg(m.username ORDER BY m.username)
                             FILTER (WHERE m.username IS NOT NULL), '{}')
             FROM problems AS p
             LEFT JOIN votes AS v ON v.problem_id = p.id
             LEFT JOIN members AS m ON m.id = v.member_id
             GROUP BY p.number ORDER BY p.number",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    }

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    let once = counts_and_voters(&pool).await;
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    let twice = counts_and_voters(&pool).await;

    let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(
        once[..6],
        [
            (1, 3, names(&["ciclista", "tendera", "vecina"])),
            (2, 2, names(&["ciclista", "tendera"])),
            (3, 0, names(&[])),
            (4, 2, names(&["tendera", "vecina"])),
            (5, 1, names(&["ciclista"])),
            (6, 0, names(&[])),
        ]
    );
    // The Problems search needs (spec #268) leave every count above unchanged.
    assert!(
        once[6..]
            .iter()
            .zip(7..)
            .all(|(row, number)| *row == (number, 0, names(&[]))),
        "{once:?}"
    );
    assert_eq!(once, twice);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_seeded_problems_are_numbered_from_1_in_order_of_creation(pool: PgPool) {
    assert_eq!(
        numbered(&pool).await,
        [
            (1, "Horarios de buses en tiempo real".to_owned()),
            (2, "Turnos en centros de salud del barrio".to_owned()),
            (3, "Inventario compartido de la feria".to_owned()),
            (4, "Reportar baches y luminarias dañadas".to_owned()),
            (5, "Cuidado de niños entre vecinos".to_owned()),
            (6, "Agua potable cortada sin aviso".to_owned()),
            (7, "Árboles caídos que nadie retira".to_owned()),
            (8, "Baños públicos cerrados en el mercado".to_owned()),
            (9, "Parque sin bancas ni sombra".to_owned()),
            (10, "Parques cerrados los fines de semana".to_owned()),
            (11, "Recolección de basura irregular".to_owned()),
            (12, "Perros callejeros sin atención".to_owned()),
            (13, "Semáforo apagado en la avenida principal".to_owned()),
            (14, "Clases de refuerzo escolar gratuitas".to_owned()),
            (15, "Fugas de agua en la calle".to_owned()),
            (16, "Música alta hasta muy tarde".to_owned()),
            (17, "Calles sin nombre ni numeración".to_owned()),
            (18, "Transporte escolar inseguro".to_owned()),
            (19, "Huertos comunitarios sin agua para regar".to_owned()),
            (20, "Adultos mayores que viven solos".to_owned()),
            (21, "Internet lento en la escuela pública".to_owned()),
            (
                22,
                "Veredas rotas que impiden pasar sillas de ruedas".to_owned()
            ),
            (23, "Mascotas perdidas sin forma de avisar".to_owned()),
            (24, "Reciclaje sin punto de acopio".to_owned()),
            (25, "Inundaciones cada vez que llueve".to_owned()),
            (26, "Canchas deportivas sin iluminación".to_owned()),
        ]
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_seeded_problems_are_posted_by_vecina_and_tendera_some_with_a_place(pool: PgPool) {
    let seeded: Vec<(i64, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT p.number, m.username, p.place
         FROM problems AS p LEFT JOIN members AS m ON m.id = p.posted_by
         ORDER BY p.number",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let vecina = || Some("vecina".to_owned());
    assert_eq!(
        seeded[..6],
        [
            (1, vecina(), Some("Quito".to_owned())),
            (2, vecina(), Some("Chillogallo, Quito".to_owned())),
            (3, vecina(), None),
            (4, vecina(), None),
            (5, vecina(), Some("Cuenca".to_owned())),
            (6, Some("tendera".to_owned()), Some("Guayaquil".to_owned())),
        ]
    );
    // The Problems search needs (spec #268) are tendera's, so vecina's Public page keeps its states.
    assert_eq!(seeded.len(), 26);
    assert!(
        seeded[6..]
            .iter()
            .all(|(_, username, _)| username.as_deref() == Some("tendera")),
        "{seeded:?}"
    );
}

/// **Posted by** of a dev seed's Problem: `vecina` (1 to 5) or `tendera` (6 to 26), whose Usernames
/// fold to themselves.
fn posted_by(username: &str) -> Value {
    json!({ "username": username, "usernameFolded": username })
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_listed_problem_carries_its_place_and_the_username_it_was_posted_by(pool: PgPool) {
    // The first page holds 26 to 7, the sample search needs; 1 to 6 are on the second.
    let response = get(pool, "/api/v1/problems?page=2").await;
    let (vecina, tendera) = (posted_by("vecina"), posted_by("tendera"));

    let shown: Vec<(&Value, &Value, &Value)> = response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (&item["number"], &item["place"], &item["postedBy"]))
        .collect();
    assert_eq!(
        shown,
        [
            (&json!(6), &json!("Guayaquil"), &tendera),
            (&json!(5), &json!("Cuenca"), &vecina),
            (&json!(4), &Value::Null, &vecina),
            (&json!(2), &json!("Chillogallo, Quito"), &vecina),
            (&json!(1), &json!("Quito"), &vecina),
        ]
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_problem_is_read_with_its_place_and_the_username_it_was_posted_by(pool: PgPool) {
    let with_a_place = get(pool.clone(), "/api/v1/problems/1").await;
    let without_one = get(pool, "/api/v1/problems/4").await;

    assert_eq!(with_a_place.body["place"], "Quito");
    assert_eq!(with_a_place.body["postedBy"], posted_by("vecina"));
    assert_eq!(without_one.body["place"], Value::Null);
    assert_eq!(without_one.body["postedBy"], posted_by("vecina"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_dev_seed_loads_onto_a_database_where_problem_7_was_posted_locally(pool: PgPool) {
    sqlx::query(
        "INSERT INTO problems (number, title, description) VALUES (7, 'Posted locally', '')",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let numbered = numbered(&pool).await;
    assert_eq!(numbered[6], (7, "Posted locally".to_owned()));
    assert_eq!(numbered.len(), 26);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_running_the_dev_seed_twice_a_new_problem_takes_the_next_number(pool: PgPool) {
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    sqlx::query("INSERT INTO problems (title, description) VALUES ('After the seed', '')")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        numbered(&pool).await.last().unwrap(),
        &(27, "After the seed".to_owned())
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_is_read_by_its_number_in_full(pool: PgPool) {
    sqlx::query(
        "INSERT INTO problems (id, number, title, description, created_at, updated_at)
         VALUES ('019af5a0-6c00-7000-8000-0000000000bb', 7, 'Niños sin agua, otra vez',
                 'Primer párrafo,\ncon un salto.\n\nSegundo párrafo.',
                 '2026-11-02 08:30:00-05', '2026-11-03 09:00:00.5-05')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = get(pool, "/api/v1/problems/7").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.content_type, "application/json");
    assert_eq!(
        response.body,
        json!({
            "id": "019af5a0-6c00-7000-8000-0000000000bb",
            "number": 7,
            "title": "Niños sin agua, otra vez",
            "slug": "ninos-sin-agua-otra-vez",
            "description": "Primer párrafo,\ncon un salto.\n\nSegundo párrafo.",
            "excerpt": "Primer párrafo, con un salto. Segundo párrafo.",
            "place": null,
            "postedBy": null,
            "postedByMe": false,
            "hidden": false,
            "createdAt": "2026-11-02T13:30:00Z",
            "updatedAt": "2026-11-03T14:00:00.5Z",
            "editedAt": null,
            "votes": 0,
            "votedByMe": false,
            "solutionCount": 0,
            "categories": [],
            "tags": [],
            "images": [],
            "imageAdding": null,
        })
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn anything_but_an_assigned_number_is_a_not_found_problem(pool: PgPool) {
    for number in [
        "27",
        "0",
        "-1",
        "+1",
        "%2B1",
        "001",
        "abc",
        "1.5",
        "99999999999999999999",
        "9223372036854775807",
    ] {
        let response = get(pool.clone(), &format!("/api/v1/problems/{number}")).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
        assert_eq!(
            response.content_type, "application/problem+json",
            "{number}"
        );
        assert_eq!(response.body["type"], "about:blank", "{number}");
        assert_eq!(response.body["title"], "Not Found", "{number}");
        assert_eq!(response.body["status"], 404, "{number}");
        assert!(response.body["detail"].is_string(), "{number}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_sitemap_read_of_an_empty_table_lists_no_problem_and_no_category(pool: PgPool) {
    let response = get(pool, "/api/v1/problems/sitemap").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.content_type, "application/json");
    assert_eq!(response.body, json!({ "problems": [], "categories": [] }));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_sitemap_read_has_every_problems_number_slug_and_last_change_in_order_of_number(
    pool: PgPool,
) {
    // Inserted out of order, and more than a page of the list, so neither the order of
    // insertion nor paging can pass for the order of number.
    sqlx::query(
        "INSERT INTO problems (number, title, description, created_at, updated_at)
         VALUES (3, 'Niños sin agua, otra vez', '', '2026-11-02 08:30:00-05',
                 '2026-11-03 09:00:00.5-05'),
                (1, '¿¿??', '', '2026-01-01Z', '2026-01-01Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO problems (number, title, description)
         SELECT n, 'Problem ' || n, '' FROM generate_series(4, 103) AS n",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = get(pool, "/api/v1/problems/sitemap").await;

    assert_eq!(response.status, StatusCode::OK);
    let entries = response.body["problems"].as_array().unwrap();
    assert_eq!(entries.len(), 102);
    assert_eq!(
        entries[..2],
        [
            json!({ "number": 1, "slug": "", "updatedAt": "2026-01-01T00:00:00Z" }),
            json!({
                "number": 3,
                "slug": "ninos-sin-agua-otra-vez",
                "updatedAt": "2026-11-03T14:00:00.5Z",
            }),
        ]
    );
    let numbers: Vec<i64> = entries
        .iter()
        .map(|entry| entry["number"].as_i64().unwrap())
        .collect();
    let in_order: Vec<i64> = [1, 3].into_iter().chain(4..=103).collect();
    assert_eq!(numbers, in_order);
}

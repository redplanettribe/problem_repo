//! The second list of a **Public page**, on a freshly migrated Postgres per test: the
//! **Solutions** a **Member** posted, newest first, their **Hidden** ones only to themselves,
//! paging and the `404`s as the list of their **Problems** has them; and the counts of them that
//! the read of those **Problems** and the **Member's** own read carry (spec #333 "The API",
//! ADR 0021).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    SolutionToHide, hide_solution_by_number, solution_number_given, unhide_solution_by_number,
};
use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{LoggedIn, TestResponse, hide_the_first, logged_in_member, read, send};

/// `poster` posts the next **Problem**, long ago.
async fn posts_a_problem(pool: &PgPool, poster: &LoggedIn) {
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by, created_at)
         VALUES ('Sin luz', 'Así.', $1, now() - interval '9 days')",
    )
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// `poster` posts the next **Solution**, named `name`, with no licence.
async fn posts(pool: &PgPool, poster: &LoggedIn, name: &str) {
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', n, 'otra/' || n, $1, 'Así.', $2, now(), now()
         FROM (SELECT count(*) + 1 AS n FROM solutions)",
    )
    .bind(name)
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// What `backend solution hide --number <number> --reason spam` runs.
async fn hide(pool: &PgPool, number: &str) {
    let solution = SolutionToHide::read(number, "spam", None).unwrap();
    hide_solution_by_number(pool, &solution).await.unwrap();
}

/// `reader`'s browser reading `uri`, or nobody's.
async fn read_by(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> TestResponse {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    read(pool, uri, cookie).await
}

/// The read at `path`, after `/api/v1/members/`, as `reader` asks it, which must be found.
async fn page_at(pool: &PgPool, path: &str, reader: Option<&LoggedIn>) -> Value {
    let response = read_by(pool, &format!("/api/v1/members/{path}"), reader).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body
}

/// The names of the listed **Solutions**, in order.
fn names(page: &Value) -> Vec<&str> {
    page["solutions"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect()
}

/// Asserts that `reader` finds the **Solutions** `expected` in Ana's list, in order, and as many
/// in its total and in the count the read of her **Problems** carries.
async fn assert_listed_and_counted(pool: &PgPool, reader: Option<&LoggedIn>, expected: &[&str]) {
    let list = page_at(pool, "ana/solutions", reader).await;
    let problems = page_at(pool, "ana/problems", reader).await;

    assert_eq!(names(&list), expected);
    assert_eq!(list["solutions"]["total"], expected.len());
    assert_eq!(problems["solutionCount"], expected.len());
}

/// How many **Solutions** the **Member's** own read says they posted.
async fn own_count(pool: &PgPool, member: &LoggedIn) -> Value {
    let me = read_by(pool, "/api/v1/me", Some(member)).await;
    assert_eq!(me.status, StatusCode::OK, "{}", me.body);
    me.body["solutionCount"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_members_solutions_come_newest_first_with_what_a_card_shows(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &ana, "Mapa de la basura").await;
    posts(&pool, &jose, "Cortes de agua").await;
    posts(&pool, &ana, "Buses").await;
    sqlx::query("UPDATE solutions SET licence = 'MIT' WHERE number = 3")
        .execute(&pool)
        .await
        .unwrap();

    let page = page_at(&pool, "ana/solutions", None).await;

    assert_listed_and_counted(&pool, None, &["Buses", "Mapa de la basura"]).await;
    assert_eq!(page["solutions"]["page"], 1);
    assert_eq!(page["solutions"]["perPage"], 20);
    let newest = &page["solutions"]["items"][0];
    assert_eq!(newest["number"], 3);
    assert_eq!(newest["slug"], "buses");
    assert_eq!(newest["excerpt"], "Así.");
    assert_eq!(
        newest["repository"],
        json!({ "host": "github.com", "path": "otra/3", "licence": "MIT" })
    );
    assert_eq!(
        newest["postedBy"],
        json!({ "username": "Ana", "usernameFolded": "ana" })
    );
    assert!(newest["createdAt"].is_string());
    assert_eq!(newest["hidden"], false);
    assert!(newest.get("description").is_none());
    assert_eq!(
        page["solutions"]["items"][1]["repository"]["licence"],
        Value::Null
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_a_member_only_said_addresses_a_problem_is_not_theirs(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts_a_problem(&pool, &jose).await;
    posts(&pool, &jose, "Mapa de la basura").await;
    let said = send(
        &pool,
        Method::POST,
        "/api/v1/problems/1/solutions/1/address",
        Some(&ana.cookie),
    )
    .await;
    assert!(
        said.header(header::LOCATION)
            .ends_with("?aviso=solucion-enlazada")
    );

    for reader in [None, Some(&ana), Some(&jose)] {
        assert_listed_and_counted(&pool, reader, &[]).await;
    }
    assert_eq!(own_count(&pool, &ana).await, 0);
    assert_eq!(own_count(&pool, &jose).await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_listed_marked_and_counted_to_its_poster_alone(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &ana, "Mapa").await;
    posts(&pool, &ana, "Buses").await;
    hide(&pool, "1").await;

    assert_listed_and_counted(&pool, Some(&ana), &["Buses", "Mapa"]).await;
    assert_eq!(own_count(&pool, &ana).await, 2);
    let to_ana = page_at(&pool, "ana/solutions", Some(&ana)).await;
    assert_eq!(to_ana["solutions"]["items"][0]["hidden"], false);
    assert_eq!(to_ana["solutions"]["items"][1]["hidden"], true);
    assert_eq!(to_ana["isMe"], true);
    for reader in [None, Some(&jose)] {
        assert_listed_and_counted(&pool, reader, &["Buses"]).await;
        let page = page_at(&pool, "ana/solutions", reader).await;
        assert_eq!(page["solutions"]["items"][0]["hidden"], false);
        assert_eq!(page["isMe"], false);
    }

    let shown_again = solution_number_given("1").unwrap();
    unhide_solution_by_number(&pool, shown_again).await.unwrap();

    assert_listed_and_counted(&pool, None, &["Buses", "Mapa"]).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_is_told_one_is_hidden_on_every_page_and_nobody_else_is(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    for name in ["Mapa", "Buses"] {
        posts(&pool, &ana, name).await;
    }
    // The only Problem she posted is Hidden too, which is no news of her Solutions.
    posts_a_problem(&pool, &ana).await;
    hide_the_first(&pool).await;

    let before = page_at(&pool, "ana/solutions", Some(&ana)).await;
    hide(&pool, "1").await;

    assert_eq!(before["anyHidden"], false);
    for path in ["ana/solutions?perPage=1", "ana/solutions?perPage=1&page=2"] {
        assert_eq!(page_at(&pool, path, Some(&ana)).await["anyHidden"], true);
        assert_eq!(page_at(&pool, path, None).await["anyHidden"], false);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_solution_is_in_nobodys_list_and_no_count(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    posts(&pool, &ana, "Mapa").await;
    posts(&pool, &ana, "Buses").await;
    let removed = send(
        &pool,
        Method::POST,
        "/api/v1/solutions/2/remove",
        Some(&ana.cookie),
    )
    .await;
    assert_eq!(
        removed.header(header::LOCATION),
        "/?aviso=solucion-eliminada"
    );

    for reader in [None, Some(&ana)] {
        assert_listed_and_counted(&pool, reader, &["Mapa"]).await;
    }
    assert_eq!(own_count(&pool, &ana).await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_counts_the_members_problems_as_their_own_list_does(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    posts_a_problem(&pool, &ana).await;
    posts_a_problem(&pool, &ana).await;
    hide_the_first(&pool).await;

    for (reader, count) in [(None, 1), (Some(&ana), 2)] {
        let solutions = page_at(&pool, "ana/solutions", reader).await;
        let problems = page_at(&pool, "ana/problems", reader).await;

        assert_eq!(solutions["problemCount"], count);
        assert_eq!(problems["problems"]["total"], count);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn any_spelling_of_the_username_finds_the_member_and_nothing_else_is_said_of_them(
    pool: PgPool,
) {
    logged_in_member(&pool, "José_Peña").await;

    for spelling in ["jose_pena", "JOSE_PENA", "Jos%C3%A9_Pe%C3%B1a"] {
        let page = page_at(&pool, &format!("{spelling}/solutions"), None).await;

        assert_eq!(
            page,
            json!({
                "username": "José_Peña",
                "usernameFolded": "jose_pena",
                "avatarKey": null,
                "isMe": false,
                "anyHidden": false,
                "problemCount": 0,
                "solutions": { "items": [], "page": 1, "perPage": 20, "total": 0 },
            }),
            "{spelling}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_page_holds_the_21st_solution(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    for n in 1..=21 {
        posts(&pool, &ana, &format!("Mapa {n}")).await;
    }

    let first = page_at(&pool, "ana/solutions", None).await;
    let second = page_at(&pool, "ana/solutions?page=2", None).await;

    assert_eq!(names(&first).len(), 20);
    assert_eq!(names(&first)[0], "Mapa 21");
    assert_eq!(first["solutions"]["total"], 21);
    assert_eq!(names(&second), ["Mapa 1"]);
    assert_eq!(second["solutions"]["page"], 2);
    assert_eq!(second["solutions"]["total"], 21);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_the_list_of_problems_refuses_this_one_refuses_alike(pool: PgPool) {
    logged_in_member(&pool, "Ana").await;
    let carla = logged_in_member(&pool, "Carla").await;
    posts(&pool, &carla, "Mapa").await;
    api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "Carla",
    )
    .await
    .unwrap();

    for (username, query, status) in [
        ("carla", "", StatusCode::NOT_FOUND),
        ("josefa", "", StatusCode::NOT_FOUND),
        ("ana!", "", StatusCode::NOT_FOUND),
        ("%FF", "", StatusCode::NOT_FOUND),
        ("ana", "?page=0", StatusCode::BAD_REQUEST),
        ("ana", "?perPage=abc", StatusCode::BAD_REQUEST),
    ] {
        let uri = |list: &str| format!("/api/v1/members/{username}/{list}{query}");
        let solutions = read_by(&pool, &uri("solutions"), None).await;
        let problems = read_by(&pool, &uri("problems"), None).await;

        assert_eq!(solutions.status, status, "{username}{query}");
        assert_eq!(solutions.status, problems.status, "{username}{query}");
        assert_eq!(solutions.body, problems.body, "{username}{query}");
        assert_eq!(
            solutions.header(header::CONTENT_TYPE),
            "application/problem+json"
        );
    }
}

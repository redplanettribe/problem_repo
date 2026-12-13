//! The **Public page's** read, on a freshly migrated Postgres per test: a **Member's**
//! **Username** in any spelling, their **Problems** newest first with the total, their **Hidden**
//! ones only to themselves, paging as the list's, and the `404`s (spec #249 "The API", ADR 0021);
//! and the dev seed's sample Members, who show each state of the page locally.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{CONSENT_VERSION, MemberToBlock, block_by_username};
use axum::http::{Method, StatusCode, header};
use domain::members::{Member, MemberId, Username};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use common::{LoggedIn, TestResponse, log_in, logged_in_member, send};

/// `poster` posts the next **Problem**, titled `title`.
async fn posts(pool: &PgPool, poster: &LoggedIn, title: &str) {
    sqlx::query("INSERT INTO problems (title, description, posted_by) VALUES ($1, '', $2)")
        .bind(title)
        .bind(poster.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// What `backend problem hide --number <number>` leaves behind.
async fn hide(pool: &PgPool, number: i64) {
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = 'spam' WHERE number = $1")
        .bind(number)
        .execute(pool)
        .await
        .unwrap();
}

/// `voter` holds a **Vote** on the **Problem** numbered `number`.
async fn votes_for(pool: &PgPool, voter: &LoggedIn, number: i64) {
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at)
         SELECT id, $2, now() FROM problems WHERE number = $1",
    )
    .bind(number)
    .bind(voter.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// The **Public page's** read at `path`, after `/api/v1/members/`, as `reader` asks it, or as
/// nobody when `None`.
async fn public_page_at(pool: &PgPool, path: &str, reader: Option<&LoggedIn>) -> TestResponse {
    let uri = format!("/api/v1/members/{path}");
    send(
        pool,
        Method::GET,
        &uri,
        reader.map(|reader| reader.cookie.as_str()),
    )
    .await
}

/// The **Public page** of `username` as `reader` reads it, which must be found.
async fn public_page(pool: &PgPool, username: &str, reader: Option<&LoggedIn>) -> Value {
    let response = public_page_at(pool, &format!("{username}/problems"), reader).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body
}

/// The titles of the listed **Problems**, in order.
fn titles(page: &Value) -> Vec<&str> {
    page["problems"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

fn assert_not_found(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::NOT_FOUND, "{}", response.body);
    assert_eq!(
        response.header(header::CONTENT_TYPE),
        "application/problem+json"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_members_problems_come_newest_first_with_the_total(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &ana, "Sin luz").await;
    posts(&pool, &jose, "Sin agua").await;
    posts(&pool, &ana, "Sin gas").await;

    let page = public_page(&pool, "ana", None).await;

    assert_eq!(titles(&page), ["Sin gas", "Sin luz"]);
    assert_eq!(page["problems"]["total"], 2);
    assert_eq!(page["problems"]["page"], 1);
    assert_eq!(page["problems"]["perPage"], 20);
    let first = &page["problems"]["items"][0];
    assert_eq!(first["number"], 3);
    assert_eq!(first["slug"], "sin-gas");
    assert_eq!(
        first["postedBy"],
        json!({ "username": "Ana", "usernameFolded": "ana" })
    );
    assert_eq!(first["hidden"], false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn any_spelling_of_the_username_finds_the_member_and_answers_the_folded_form(pool: PgPool) {
    let jose = logged_in_member(&pool, "José_Peña").await;
    posts(&pool, &jose, "Sin luz").await;

    for spelling in ["jose_pena", "JOSÉ_PEÑA", "José_Peña", "Jose_Pena"] {
        let page = public_page(&pool, spelling, None).await;

        assert_eq!(page["username"], "José_Peña", "{spelling}");
        assert_eq!(page["usernameFolded"], "jose_pena", "{spelling}");
        assert_eq!(titles(&page), ["Sin luz"], "{spelling}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_percent_encoded_username_finds_the_member(pool: PgPool) {
    logged_in_member(&pool, "Peña").await;

    let response = public_page_at(&pool, "Pe%C3%B1a/problems", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["username"], "Peña");
    assert_eq!(response.body["usernameFolded"], "pena");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_and_nobody_see_neither_the_hidden_problems_nor_their_count(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &ana, "Sin luz").await;
    posts(&pool, &ana, "Sin agua").await;
    hide(&pool, 2).await;

    for reader in [Some(&jose), None] {
        let page = public_page(&pool, "ana", reader).await;

        assert_eq!(titles(&page), ["Sin luz"]);
        assert_eq!(page["problems"]["total"], 1);
        assert_eq!(page["problems"]["items"][0]["hidden"], false);
        assert_eq!(page["isMe"], false);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_owner_sees_their_hidden_problems_marked_and_counted_and_is_told_the_page_is_theirs(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    posts(&pool, &ana, "Sin luz").await;
    posts(&pool, &ana, "Sin agua").await;
    hide(&pool, 2).await;

    let page = public_page(&pool, "ana", Some(&ana)).await;

    assert_eq!(titles(&page), ["Sin agua", "Sin luz"]);
    assert_eq!(page["problems"]["total"], 2);
    assert_eq!(page["problems"]["items"][0]["hidden"], true);
    assert_eq!(page["problems"]["items"][1]["hidden"], false);
    assert_eq!(page["isMe"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_owner_is_told_something_is_hidden_on_every_page_and_nobody_else_is(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    for n in 1..=21 {
        posts(&pool, &ana, &format!("Problema {n}")).await;
    }
    // The oldest, so the only Hidden one is on page 2 and not on page 1.
    hide(&pool, 1).await;

    for path in ["ana/problems", "ana/problems?page=2"] {
        let to_ana = public_page_at(&pool, path, Some(&ana)).await;
        assert_eq!(to_ana.status, StatusCode::OK);
        assert_eq!(to_ana.body["anyHidden"], true, "{path}");
    }
    let first = public_page(&pool, "ana", Some(&ana)).await;
    assert!(
        first["problems"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["hidden"] == false)
    );
    for reader in [Some(&jose), None] {
        let page = public_page(&pool, "ana", reader).await;
        assert_eq!(page["anyHidden"], false);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_owner_is_told_nothing_is_hidden_when_nothing_is(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    for n in 1..=21 {
        posts(&pool, &ana, &format!("Problema {n}")).await;
    }

    for path in ["ana/problems", "ana/problems?page=2"] {
        let to_ana = public_page_at(&pool, path, Some(&ana)).await;
        assert_eq!(to_ana.status, StatusCode::OK);
        assert_eq!(to_ana.body["anyHidden"], false, "{path}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_problem_carries_its_votes_and_whether_the_member_asking_holds_one(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    let carla = logged_in_member(&pool, "Carla").await;
    posts(&pool, &ana, "Sin luz").await;
    posts(&pool, &ana, "Sin agua").await;
    votes_for(&pool, &jose, 1).await;
    votes_for(&pool, &carla, 1).await;

    let to_jose = public_page(&pool, "ana", Some(&jose)).await;
    let to_nobody = public_page(&pool, "ana", None).await;

    let votes = |page: &Value| {
        page["problems"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| (item["votes"].clone(), item["votedByMe"].clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        votes(&to_jose),
        [(json!(0), json!(false)), (json!(2), json!(true))]
    );
    assert_eq!(
        votes(&to_nobody),
        [(json!(0), json!(false)), (json!(2), json!(false))]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_problem_is_in_nobodys_list(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &ana, "Sin luz").await;
    posts(&pool, &ana, "Sin agua").await;
    let removed = send(
        &pool,
        Method::POST,
        "/api/v1/problems/2/remove",
        Some(&ana.cookie),
    )
    .await;
    assert_eq!(
        removed.header(header::LOCATION),
        "/?aviso=problema-eliminado"
    );

    for reader in [Some(&ana), Some(&jose), None] {
        let page = public_page(&pool, "ana", reader).await;

        assert_eq!(titles(&page), ["Sin luz"]);
        assert_eq!(page["problems"]["total"], 1);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_posted_nothing_answers_an_empty_page(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;

    for reader in [Some(&ana), None] {
        let page = public_page(&pool, "ana", reader).await;

        assert_eq!(page["problems"]["items"], json!([]));
        assert_eq!(page["problems"]["total"], 0);
        assert_eq!(page["username"], "Ana");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_username_nobody_has_answers_not_found(pool: PgPool) {
    logged_in_member(&pool, "Ana").await;

    assert_not_found(&public_page_at(&pool, "josefa/problems", None).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_text_that_could_not_be_a_username_answers_not_found(pool: PgPool) {
    logged_in_member(&pool, "Ana").await;

    for text in ["a", "ana%20maria", "_ana", "9ana", "ana!", &"a".repeat(300)] {
        assert_not_found(&public_page_at(&pool, &format!("{text}/problems"), None).await);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_left_the_site_answers_not_found(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    posts(&pool, &ana, "Sin luz").await;

    api::leave_by_username(&pool, &common::block_list_key(), "Ana")
        .await
        .unwrap();

    assert_not_found(&public_page_at(&pool, "ana/problems", None).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_page_holds_the_21st_problem(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    for n in 1..=21 {
        posts(&pool, &ana, &format!("Problema {n}")).await;
    }

    let first = public_page(&pool, "ana", None).await;
    let second = public_page_at(&pool, "ana/problems?page=2", None).await;

    assert_eq!(titles(&first).len(), 20);
    assert_eq!(titles(&first)[0], "Problema 21");
    assert_eq!(first["problems"]["total"], 21);
    assert_eq!(second.status, StatusCode::OK);
    assert_eq!(titles(&second.body), ["Problema 1"]);
    assert_eq!(second.body["problems"]["page"], 2);
    assert_eq!(second.body["problems"]["total"], 21);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_bad_page_answers_as_the_lists_does(pool: PgPool) {
    logged_in_member(&pool, "Ana").await;

    for query in [
        "page=0",
        "perPage=0",
        "page=-1",
        "page=abc",
        "perPage=1.5",
        "page=99999999999",
    ] {
        let page = public_page_at(&pool, &format!("ana/problems?{query}"), None).await;
        let list = send(
            &pool,
            Method::GET,
            &format!("/api/v1/problems?{query}"),
            None,
        )
        .await;

        assert_eq!(page.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(page.status, list.status, "{query}");
        assert_eq!(page.body, list.body, "{query}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_blocked_hiding_their_posts_has_an_empty_page_to_others(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &ana, "Sin luz").await;
    posts(&pool, &ana, "Sin agua").await;
    let block = MemberToBlock::read("ana", "spam", None)
        .unwrap()
        .hiding_posts();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();

    for reader in [Some(&jose), None] {
        let page = public_page(&pool, "ana", reader).await;

        assert_eq!(page["problems"]["items"], json!([]));
        assert_eq!(page["problems"]["total"], 0);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_read_says_nothing_else_about_the_member(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    posts(&pool, &jose, "Sin luz").await;
    votes_for(&pool, &ana, 1).await;

    let page = public_page(&pool, "ana", None).await;

    let mut fields: Vec<&str> = page
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "anyHidden",
            "isMe",
            "problems",
            "username",
            "usernameFolded"
        ]
    );
}

/// The dev seed's `vecina` (backend/seeds/dev.sql), logged in on one device. Only her id is
/// read back; the seed already stored her.
async fn seeded_vecina(pool: &PgPool) -> LoggedIn {
    let member = Member::new(
        MemberId::new(Uuid::parse_str("019af5a0-6c00-7000-8000-0000000000a1").unwrap()),
        Username::new("vecina").unwrap(),
        CONSENT_VERSION,
        OffsetDateTime::now_utc(),
    );
    let cookie = log_in(pool, &member).await;
    LoggedIn {
        member,
        email: "vecina@example.test".to_owned(),
        cookie,
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_dev_seed_shows_every_state_of_the_public_page(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let to_vecina = public_page(&pool, "vecina", Some(&vecina)).await;
    let to_nobody = public_page(&pool, "vecina", None).await;
    let tendera = public_page(&pool, "tendera", None).await;
    let ciclista = public_page(&pool, "ciclista", None).await;

    // isMe and a Hidden Problem of hers are what the page needs for the owner's notice with
    // its second line and an "Oculto" badge.
    assert_eq!(to_vecina["isMe"], true);
    let hidden: Vec<(&Value, &Value)> = to_vecina["problems"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (&item["number"], &item["hidden"]))
        .collect();
    assert_eq!(
        hidden,
        [
            (&json!(5), &json!(false)),
            (&json!(4), &json!(false)),
            (&json!(3), &json!(true)),
            (&json!(2), &json!(false)),
            (&json!(1), &json!(false)),
        ]
    );
    assert_eq!(to_vecina["problems"]["total"], 5);
    assert_eq!(
        titles(&to_nobody),
        [
            "Cuidado de niños entre vecinos",
            "Reportar baches y luminarias dañadas",
            "Turnos en centros de salud del barrio",
            "Horarios de buses en tiempo real",
        ]
    );
    assert_eq!(to_nobody["problems"]["total"], 4);
    // tendera's 6, then 7 to 26, the sample search needs (spec #268), so her page has a second.
    assert_eq!(tendera["problems"]["total"], 21);
    assert_eq!(titles(&tendera).len(), 20);
    assert_eq!(titles(&tendera)[0], "Canchas deportivas sin iluminación");
    let tendera_second = public_page_at(&pool, "tendera/problems?page=2", None).await;
    assert_eq!(
        tendera_second.status,
        StatusCode::OK,
        "{}",
        tendera_second.body
    );
    assert_eq!(
        titles(&tendera_second.body),
        ["Agua potable cortada sin aviso"]
    );
    assert_eq!(ciclista["problems"]["items"], json!([]));
    assert_eq!(ciclista["problems"]["total"], 0);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_dev_seeds_hidden_problem_is_read_by_vecina_alone(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let other = logged_in_member(&pool, "Otra").await;

    let to_vecina = send(
        &pool,
        Method::GET,
        "/api/v1/problems/3",
        Some(&vecina.cookie),
    )
    .await;

    assert_eq!(to_vecina.status, StatusCode::OK, "{}", to_vecina.body);
    assert_eq!(to_vecina.body["hidden"], true);
    assert_eq!(to_vecina.body["postedByMe"], true);
    for reader in [Some(other.cookie.as_str()), None] {
        let response = send(&pool, Method::GET, "/api/v1/problems/3", reader).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND);
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn one_of_vecinas_shown_problems_in_the_dev_seed_was_edited_after_it_was_posted(
    pool: PgPool,
) {
    let response = send(&pool, Method::GET, "/api/v1/problems/2", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["hidden"], false);
    assert_eq!(response.body["postedBy"]["username"], "vecina");
    let date = |field: &str| {
        OffsetDateTime::parse(response.body[field].as_str().unwrap(), &Rfc3339).unwrap()
    };
    assert!(date("editedAt") > date("createdAt"), "{}", response.body);
    assert_eq!(date("editedAt"), date("updatedAt"));
}

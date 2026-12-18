//! A **Member** posting a **Solution** for a **Problem**, the second step of proposing it, and
//! the two reads that show it, on its own and on its **Problem**, on a freshly migrated Postgres
//! per test with the sample **Repositories** in the hosts' place; the posting caps at both steps;
//! and what the block that proposes one is told.
//!
//! The first step is in `proposing.rs`. Time moves by rewriting rows; nothing sleeps. What a post
//! leaves in the logs is in `solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberToBlock, block_by_username};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, assert_sent_to, from_the_site, hide_the_first,
    logged_in_member, percent_encoded, post_problem_as, send, until_a_statement_waits,
};

const POST: &str = "/api/v1/problems/1/solutions";

/// The page of the **Problem** numbered 1.
const ITS_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";

/// Sample **Repositories** (CONTRIBUTING.md): with a licence, without one, and one renamed, by
/// its old path.
const PUBLIC: &str = "https://github.com/minka-ec/mapa-basura";
const UNLICENSED: &str = "https://codeberg.org/minka-ec/cortes-de-agua";
const RENAMED: &str = "https://github.com/minka-ec/lluvia-quito";

/// Where the second step of proposing [`PUBLIC`] for the **Problem** numbered 1 is.
const SECOND_STEP: &str = "/problemas/1-falta-alumbrado-en-el-parque/proponer?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura";

/// José, logged in, and two **Problems**, numbered 1 and 2, posted by Ana.
async fn jose_and_anas_problems(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Falta alumbrado en el parque", "No pasa el bus"] {
        sqlx::query("INSERT INTO problems (title, description, posted_by) VALUES ($1, 'Así.', $2)")
            .bind(title)
            .bind(ana.member.id().as_uuid())
            .execute(pool)
            .await
            .unwrap();
    }
    logged_in_member(pool, "José").await
}

/// `fields` as a browser encodes a form.
fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{name}={}", percent_encoded(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn posting(uri: &str, fields: &[(&str, &str)], cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(form(fields))).unwrap()
}

async fn press(
    pool: &PgPool,
    member: &LoggedIn,
    uri: &str,
    fields: &[(&str, &str)],
) -> TestResponse {
    Site::new(pool)
        .send_from(NODE_PEER, posting(uri, fields, Some(&member.cookie)))
        .await
}

/// `member` takes the first step with `repository` on the **Problem** numbered 1.
async fn check(pool: &PgPool, member: &LoggedIn, repository: &str) {
    let uri = format!("{POST}/check");
    let checked = press(pool, member, &uri, &[("repository", repository)]).await;
    assert!(checked.header(header::LOCATION).contains("/proponer?"));
}

/// The whole form of the second step for `repository`, every rule kept.
fn filled(repository: &str) -> [(&str, &str); 4] {
    [
        ("repository", repository),
        ("name", "Mapa de la basura"),
        ("description", "Muestra cuándo pasa el camión."),
        ("where_to_use", "mapa.example.org"),
    ]
}

/// `member` posts the **Solution** `repository` for the **Problem** numbered 1.
async fn post(pool: &PgPool, member: &LoggedIn, repository: &str) -> TestResponse {
    press(pool, member, POST, &filled(repository)).await
}

/// How many **Solutions** are stored, and how many statements that one addresses a **Problem**.
async fn stored(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM solutions),
                (SELECT count(*) FROM solution_addresses_problem)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement).execute(pool).await.unwrap();
}

async fn read(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> TestResponse {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    send(pool, Method::GET, uri, cookie).await
}

/// The numbers of the **Solutions** the page of the **Problem** numbered 1 lists, in order.
async fn listed(pool: &PgPool, reader: Option<&LoggedIn>) -> Vec<i64> {
    let list = read(pool, POST, reader).await;
    assert_eq!(list.status, StatusCode::OK);
    list.body["solutions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|solution| solution["number"].as_i64().unwrap())
        .collect()
}

fn assert_posted(response: &TestResponse) {
    assert_sent_to(response, &format!("{ITS_PAGE}?aviso=solucion-publicada"));
}

/// The browser is back at the block of the **Problem's** page with `error`.
fn assert_back_at_the_block(response: &TestResponse, error: &str) {
    assert_sent_to(response, &format!("{ITS_PAGE}?error={error}#proponer"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_posted_is_read_on_its_own_and_on_its_problem(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let response = post(&pool, &jose, PUBLIC).await;

    assert_posted(&response);
    assert_eq!(stored(&pool).await, (1, 1));
    let one = read(&pool, "/api/v1/solutions/1", None).await;
    let list = read(&pool, POST, None).await;
    assert_eq!(one.status, StatusCode::OK);
    // The times and the id are the post's own, so they are read back.
    let mut expected = json!({
        "id": one.body["id"],
        "number": 1,
        "name": "Mapa de la basura",
        "slug": "mapa-de-la-basura",
        "excerpt": "Muestra cuándo pasa el camión.",
        "repository": {
            "host": "github.com",
            "path": "minka-ec/mapa-basura",
            "licence": "AGPL-3.0",
        },
        "whereToUse": "https://mapa.example.org",
        "postedBy": { "username": "José", "usernameFolded": "jose" },
        "createdAt": one.body["createdAt"],
        "updatedAt": one.body["createdAt"],
    });
    let mut listed = expected.clone();
    listed["mayWithdraw"] = json!(false);
    assert_eq!(
        list.body,
        json!({ "solutions": [listed], "proposing": null })
    );
    let whole = expected.as_object_mut().unwrap();
    whole.insert(
        "description".to_owned(),
        json!("Muestra cuándo pasa el camión."),
    );
    whole.insert("postedByMe".to_owned(), json!(false));
    whole.insert("hidden".to_owned(), json!(false));
    whole.insert("editedAt".to_owned(), Value::Null);
    whole.insert("problemCount".to_owned(), json!(1));
    whole.insert("images".to_owned(), json!([]));
    // Nobody logged in reads it, so nothing is said about adding an Image.
    whole.insert("imageAdding".to_owned(), Value::Null);
    whole.insert(
        "problems".to_owned(),
        json!([{
            "number": 1,
            "title": "Falta alumbrado en el parque",
            "slug": "falta-alumbrado-en-el-parque",
            "votes": 0,
        }]),
    );
    assert_eq!(one.body, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_takes_a_number_of_its_own_and_may_have_no_licence_nor_place_to_use_it(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, UNLICENSED).await;
    let to_the_second = press(
        &pool,
        &jose,
        "/api/v1/problems/2/solutions",
        &[
            ("repository", UNLICENSED),
            ("name", "Cortes"),
            ("description", "Avisa."),
        ],
    )
    .await;

    assert_sent_to(
        &to_the_second,
        "/problemas/2-no-pasa-el-bus?aviso=solucion-publicada",
    );
    let one = read(&pool, "/api/v1/solutions/1", None).await;
    assert_eq!(one.body["number"], 1);
    assert_eq!(one.body["problems"][0]["number"], 2);
    assert_eq!(one.body["repository"]["licence"], Value::Null);
    assert_eq!(one.body["whereToUse"], Value::Null);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_is_stored_of_the_repository_is_the_checks_whatever_the_form_sent(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, RENAMED).await;
    let mut fields = filled(RENAMED).to_vec();
    fields.extend([
        ("licence", "WTFPL"),
        ("path", "otra/cosa"),
        ("host", "gitlab.com"),
        ("host_repository_id", "7"),
    ]);

    let response = press(&pool, &jose, POST, &fields).await;

    assert_posted(&response);
    let repository: (String, i64, String, Option<String>) =
        sqlx::query_as("SELECT host, host_repository_id, path, licence FROM solutions")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        repository,
        (
            "github.com".to_owned(),
            900_000_003,
            "minka-ec/alertas-de-lluvia".to_owned(),
            Some("MIT".to_owned()),
        )
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_may_post_a_solution_for_a_problem_they_posted(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    sqlx::query("UPDATE problems SET posted_by = $1")
        .bind(jose.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    check(&pool, &jose, PUBLIC).await;

    assert_posted(&post(&pool, &jose, PUBLIC).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_the_members_own_check_of_the_last_hour_it_is_back_to_step_one(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;

    let unchecked = post(&pool, &jose, PUBLIC).await;
    check(&pool, &vecina, PUBLIC).await;
    let checked_by_another = post(&pool, &jose, PUBLIC).await;
    let no_address = post(&pool, &jose, "no").await;
    run(
        &pool,
        "UPDATE repository_checks SET checked_at = checked_at - interval '1 hour'",
    )
    .await;
    let lapsed = post(&pool, &vecina, PUBLIC).await;

    for response in [unchecked, checked_by_another, no_address, lapsed] {
        assert_back_at_the_block(&response, "repositorio-vencido");
    }
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_text_rule_refused_returns_to_step_two_with_its_code_and_the_repository(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let long_name = "a".repeat(121);
    let long_description = "a".repeat(5_001);
    let long_address = format!("https://example.org/{}", "a".repeat(200));

    for (field, typed, error) in [
        ("name", " ", "nombre"),
        ("name", &long_name, "nombre-largo"),
        ("description", "", "descripcion"),
        ("description", &long_description, "descripcion-larga"),
        ("where_to_use", "example.org/a b", "uso-espacios"),
        ("where_to_use", "http://example.org", "uso-https"),
        ("where_to_use", "ana:clave@example.org", "uso-credenciales"),
        ("where_to_use", "https://127.0.0.1", "uso-ip"),
        ("where_to_use", "localhost", "uso-dominio"),
        ("where_to_use", &long_address, "uso-largo"),
    ] {
        let fields = filled(PUBLIC).map(|(name, value)| {
            let value = if name == field { typed } else { value };
            (name, value)
        });

        let response = press(&pool, &jose, POST, &fields).await;

        assert_sent_to(&response, &format!("{SECOND_STEP}&error={error}"));
    }
    let nothing_typed = press(&pool, &jose, POST, &[("repository", PUBLIC)]).await;
    assert_sent_to(&nothing_typed, &format!("{SECOND_STEP}&error=nombre"));
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repeat_within_10_minutes_answers_as_the_first_did_and_leaves_one_solution(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let first = post(&pool, &jose, PUBLIC).await;
    run(
        &pool,
        "UPDATE solution_addresses_problem SET said_at = said_at - interval '9 minutes'",
    )
    .await;
    let repeat = post(&pool, &jose, PUBLIC).await;
    run(
        &pool,
        "UPDATE solution_addresses_problem SET said_at = said_at - interval '1 minute'",
    )
    .await;
    let later = post(&pool, &jose, PUBLIC).await;

    assert_posted(&first);
    assert_posted(&repeat);
    assert_back_at_the_block(&later, "ya-atiende&solucion=1");
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_form_sent_twice_at_once_leaves_one_solution_and_two_successes(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let (one, other) = tokio::join!(post(&pool, &jose, PUBLIC), post(&pool, &jose, PUBLIC));

    assert_posted(&one);
    assert_posted(&other);
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_members_posting_one_repository_at_once_leave_one_solution(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &jose, PUBLIC).await;
    check(&pool, &vecina, PUBLIC).await;

    let (one, other) = tokio::join!(post(&pool, &jose, PUBLIC), post(&pool, &vecina, PUBLIC));

    assert_eq!(stored(&pool).await, (1, 1));
    let number = listed(&pool, None).await[0];
    let mut sent_to = [one, other].map(|response| {
        assert_eq!(response.status, StatusCode::SEE_OTHER);
        response.header(header::LOCATION).to_owned()
    });
    sent_to.sort();
    assert_eq!(
        sent_to,
        [
            format!("{ITS_PAGE}?aviso=solucion-publicada"),
            format!("{ITS_PAGE}?error=ya-atiende&solucion={number}#proponer"),
        ]
    );
}

/// A **Repository** whose post is not stored yet when a second one arrives: the second waits for
/// it, and answers with it.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_waits_for_another_of_the_same_repository_under_way(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let mut under_way = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, created_at,
                                updated_at)
         VALUES ('github.com', 900000001, 'minka-ec/mapa-basura', 'Otra', 'Así.', now(), now())",
    )
    .execute(&mut *under_way)
    .await
    .unwrap();

    let (response, ()) = tokio::join!(post(&pool, &jose, PUBLIC), async {
        until_a_statement_waits(&pool).await;
        under_way.commit().await.unwrap();
    });

    // That one addresses no Problem, so the second step is where this is left.
    assert_sent_to(&response, SECOND_STEP);
    assert_eq!(stored(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_hidden_while_the_solution_is_posted_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let mut hiding = pool.begin().await.unwrap();
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = 'spam' WHERE number = 1")
        .execute(&mut *hiding)
        .await
        .unwrap();

    let (response, ()) = tokio::join!(post(&pool, &jose, PUBLIC), async {
        until_a_statement_waits(&pool).await;
        hiding.commit().await.unwrap();
    });

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(stored(&pool).await, (0, 0));
}

/// A maintainer's removal locks the **Problem**, then its poster's row, through the record's
/// reference to it; a post locks its **Member**, then the **Problem**.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_removed_while_its_own_poster_posts_a_solution_for_it_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let mut removal = pool.begin().await.unwrap();
    sqlx::query("DELETE FROM problems WHERE number = 1")
        .execute(&mut *removal)
        .await
        .unwrap();

    let (response, ()) = tokio::join!(post(&pool, &jose, PUBLIC), async {
        until_a_statement_waits(&pool).await;
        sqlx::query(
            "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
             VALUES ('problem', 1, now(), now(), $1)",
        )
        .bind(jose.member.id().as_uuid())
        .execute(&mut *removal)
        .await
        .unwrap();
        removal.commit().await.unwrap();
    });

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repository_that_is_a_solution_already_is_not_posted_again(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &jose, RENAMED).await;
    check(
        &pool,
        &vecina,
        "https://github.com/minka-ec/alertas-de-lluvia",
    )
    .await;
    post(&pool, &jose, RENAMED).await;
    let renamed = "https://github.com/minka-ec/alertas-de-lluvia";

    let on_the_same_problem = post(&pool, &vecina, renamed).await;
    let on_another = press(
        &pool,
        &vecina,
        "/api/v1/problems/2/solutions",
        &filled(renamed),
    )
    .await;
    run(
        &pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'",
    )
    .await;
    let hidden = post(&pool, &vecina, renamed).await;
    let hidden_from_its_poster = post(&pool, &jose, RENAMED).await;

    assert_back_at_the_block(&on_the_same_problem, "ya-atiende&solucion=1");
    assert_sent_to(
        &on_another,
        "/problemas/2-no-pasa-el-bus/proponer?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Falertas-de-lluvia",
    );
    assert_back_at_the_block(&hidden, "solucion-no-disponible");
    assert_back_at_the_block(&hidden_from_its_poster, "solucion-no-disponible");
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_checks_of_step_one_come_first(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let site = Site::new(&pool);

    let logged_out = site
        .send_from(NODE_PEER, posting(POST, &filled(PUBLIC), None))
        .await;
    let no_number = press(&pool, &jose, "/api/v1/problems/uno/solutions", &[]).await;
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version - 1",
    )
    .await;
    let on_an_older_notice = post(&pool, &jose, PUBLIC).await;
    run(
        &pool,
        "UPDATE members SET consent_version = consent_version + 1",
    )
    .await;
    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    let while_blocked = post(&pool, &jose, PUBLIC).await;

    assert_sent_to(&logged_out, "/entrar?destino=solucion-para-1");
    assert_eq!(no_number.status, StatusCode::NOT_FOUND);
    assert_sent_to(&on_an_older_notice, "/privacidad/aceptar");
    assert_back_at_the_block(&while_blocked, "bloqueado");
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_hidden_or_removed_between_the_steps_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    hide_the_first(&pool).await;

    let hidden = post(&pool, &jose, PUBLIC).await;
    run(&pool, "DELETE FROM problems WHERE number = 1").await;
    let removed = post(&pool, &jose, PUBLIC).await;

    assert_sent_to(&hidden, "/problemas/1");
    assert_sent_to(&removed, "/problemas/1");
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_lists_the_problems_it_addresses_in_the_order_said_with_their_votes(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;
    run(
        &pool,
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_at)
         SELECT solutions.id, problems.id, now() - interval '1 day'
         FROM solutions, problems WHERE problems.number = 2",
    )
    .await;
    run(
        &pool,
        "INSERT INTO votes (problem_id, member_id, cast_at)
         SELECT problems.id, members.id, now() FROM problems, members WHERE problems.number = 1",
    )
    .await;

    let both = read(&pool, "/api/v1/solutions/1", None).await;
    hide_the_first(&pool).await;
    let one_hidden = read(&pool, "/api/v1/solutions/1", None).await;
    run(&pool, "DELETE FROM problems WHERE number = 2").await;
    let none_visible = read(&pool, "/api/v1/solutions/1", None).await;

    let numbers_and_votes = |read: &TestResponse| {
        read.body["problems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|problem| {
                (
                    problem["number"].as_i64().unwrap(),
                    problem["votes"].as_i64().unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(numbers_and_votes(&both), [(2, 0), (1, 2)]);
    assert_eq!(numbers_and_votes(&one_hidden), [(2, 0)]);
    assert_eq!(none_visible.status, StatusCode::OK);
    assert_eq!(numbers_and_votes(&none_visible), []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_lists_its_solutions_oldest_statement_first(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    assert_eq!(listed(&pool, None).await, [0; 0]);
    for repository in [PUBLIC, UNLICENSED, RENAMED] {
        check(&pool, &jose, repository).await;
        assert_posted(&post(&pool, &jose, repository).await);
        // Out of reach of the posting caps.
        run(
            &pool,
            "UPDATE solutions SET created_at = created_at - interval '1 day'",
        )
        .await;
    }
    // The second Solution was the first one said to address the Problem.
    run(
        &pool,
        "UPDATE solution_addresses_problem SET said_at = said_at - interval '1 day'
         WHERE solution_id = (SELECT id FROM solutions WHERE number = 2)",
    )
    .await;

    assert_eq!(listed(&pool, None).await, [2, 1, 3]);
    let on_another = read(&pool, "/api/v1/problems/2/solutions", None).await;
    assert_eq!(
        on_another.body,
        json!({ "solutions": [], "proposing": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_read_by_its_poster_alone_and_is_in_no_list(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;
    run(
        &pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'",
    )
    .await;

    let its_poster = read(&pool, "/api/v1/solutions/1", Some(&jose)).await;
    let another = read(&pool, "/api/v1/solutions/1", Some(&vecina)).await;
    let nobody = read(&pool, "/api/v1/solutions/1", None).await;

    assert_eq!(its_poster.status, StatusCode::OK);
    assert_eq!(its_poster.body["hidden"], true);
    assert_eq!(its_poster.body["postedByMe"], true);
    assert_eq!(another.status, StatusCode::NOT_FOUND);
    assert_eq!(nobody.status, StatusCode::NOT_FOUND);
    assert_eq!(listed(&pool, Some(&jose)).await, [0; 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problems_solutions_are_listed_to_its_poster_alone(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    sqlx::query("UPDATE problems SET posted_by = $1")
        .bind(jose.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;
    hide_the_first(&pool).await;

    assert_eq!(listed(&pool, Some(&jose)).await, [1]);
    let nobody = read(&pool, POST, None).await;
    assert_eq!(nobody.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_solution_has_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;

    for number in ["2", "0", "01", "uno", "1-mapa-de-la-basura"] {
        let read = read(&pool, &format!("/api/v1/solutions/{number}"), None).await;
        assert_eq!(read.status, StatusCode::NOT_FOUND, "{number}");
        assert_eq!(read.body["detail"], "no Solution has this number");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_stays_posted_by_nobody_once_its_member_left(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;

    let leave = from_the_site(Method::POST, "/api/v1/me/leave")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::empty())
        .unwrap();
    Site::new(&pool).send_from(NODE_PEER, leave).await;

    let one = read(&pool, "/api/v1/solutions/1", None).await;
    assert_eq!(one.body["postedBy"], Value::Null);
    assert_eq!(listed(&pool, None).await, [1]);
}

// The posting caps (ADR 0019), which both steps ask.

/// Stores `count` **Solutions** posted `ago` (Postgres syntax) by `member`, or by nobody, as
/// other Members' posts the site-wide caps count.
async fn with_solutions(pool: &PgPool, member: Option<&LoggedIn>, count: i32, ago: &str) {
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', (SELECT count(*) FROM solutions) + n, 'otra/' || n, 'Otra', 'Así.',
                $1, now() - $3::interval, now() - $3::interval
         FROM generate_series(1, $2) AS n",
    )
    .bind(member.map(|member| member.member.id().as_uuid()))
    .bind(count)
    .bind(ago)
    .execute(pool)
    .await
    .unwrap();
}

/// Makes every **Solution** a record of a **Removed** one, as its removal leaves it.
async fn remove_every_solution(pool: &PgPool) {
    run(
        pool,
        "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
         SELECT 'solution', number, created_at, now(), posted_by FROM solutions",
    )
    .await;
    run(pool, "DELETE FROM solutions").await;
}

/// Ends every **Member's** first day, by moving when they consented two days into the past.
async fn end_the_first_day(pool: &PgPool) {
    run(
        pool,
        "UPDATE members SET consented_at = consented_at - interval '2 days'",
    )
    .await;
}

/// Lets `interval` (Postgres syntax) pass for every **Solution**, as the caps count them.
async fn let_solutions_age(pool: &PgPool, interval: &str) {
    sqlx::query("UPDATE solutions SET created_at = created_at - $1::interval")
        .bind(interval)
        .execute(pool)
        .await
        .unwrap();
}

async fn checks_kept(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM repository_checks WHERE path IS NOT NULL")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// `member` proposes [`UNLICENSED`], new to the site: each step refuses it with `error`, and
/// nothing is stored but the check of the first.
async fn assert_both_steps_refuse(pool: &PgPool, member: &LoggedIn, error: &str) {
    let (solutions, checks) = (stored(pool).await, checks_kept(pool).await);

    let uri = format!("{POST}/check");
    let first_step = press(pool, member, &uri, &[("repository", UNLICENSED)]).await;
    let second_step = post(pool, member, UNLICENSED).await;

    assert_back_at_the_block(&first_step, error);
    assert_back_at_the_block(&second_step, error);
    assert_eq!(stored(pool).await, solutions);
    assert_eq!(checks_kept(pool).await, checks + 1);
}

/// `member` proposes [`PUBLIC`], new to the site, and both steps let them.
async fn assert_both_steps_allow(pool: &PgPool, member: &LoggedIn) {
    check(pool, member, PUBLIC).await;
    assert_posted(&post(pool, member, PUBLIC).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_posts_a_solution_a_minute(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    with_solutions(&pool, Some(&jose), 1, "61 seconds").await;

    assert_both_steps_allow(&pool, &jose).await;
    let_solutions_age(&pool, "30 seconds").await;
    end_the_first_day(&pool).await;

    assert_both_steps_refuse(&pool, &jose, "limite-minuto&minutos=1").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_second_solution_of_a_first_day_is_posted_and_the_third_refused(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    with_solutions(&pool, Some(&jose), 1, "3 hours 30 minutes").await;

    assert_both_steps_allow(&pool, &jose).await;
    let_solutions_age(&pool, "2 minutes").await;

    assert_both_steps_refuse(&pool, &jose, "limite-primer-dia&horas=21").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_fifth_solution_of_a_day_is_posted_and_the_sixth_refused(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    end_the_first_day(&pool).await;
    with_solutions(&pool, Some(&jose), 4, "3 hours 30 minutes").await;

    assert_both_steps_allow(&pool, &jose).await;
    let_solutions_age(&pool, "2 minutes").await;

    assert_both_steps_refuse(&pool, &jose, "limite-diario&horas=21").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_solution_that_fills_a_site_wide_cap_is_posted_tells_the_operator_and_closes_posting(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    let site = Site::new(&pool);
    for (count, ago, limit, refusal) in [
        (
            59,
            "20 minutes 30 seconds",
            "60 soluciones en una hora",
            "limite-sitio&minutos=40",
        ),
        (
            199,
            "3 hours 30 minutes",
            "200 soluciones en 24 horas",
            "limite-sitio&horas=21",
        ),
    ] {
        run(&pool, "DELETE FROM solutions").await;
        with_solutions(&pool, None, count, ago).await;
        check(&pool, &jose, PUBLIC).await;

        let filling = site
            .send_from(
                NODE_PEER,
                posting(POST, &filled(PUBLIC), Some(&jose.cookie)),
            )
            .await;

        assert_posted(&filling);
        let told = site.emails.sent_to_operator();
        let email = told.last().unwrap();
        assert_eq!(email.subject, "El sitio llegó a su límite de soluciones");
        assert!(email.body.contains(limit), "{}", email.body);
        assert_both_steps_refuse(&pool, &vecina, refusal).await;
    }
    assert_eq!(site.emails.sent_to_operator().len(), 2, "one for each cap");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_and_the_record_of_a_removed_one_still_count(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    with_solutions(&pool, Some(&jose), 2, "3 hours 30 minutes").await;

    run(
        &pool,
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam'",
    )
    .await;
    assert_both_steps_refuse(&pool, &jose, "limite-primer-dia&horas=21").await;

    remove_every_solution(&pool).await;
    assert_both_steps_refuse(&pool, &jose, "limite-primer-dia&horas=21").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn problems_count_toward_no_cap_on_solutions_nor_solutions_toward_one_on_problems(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    // As many of each kind as close it, half of them Removed.
    with_solutions(&pool, Some(&jose), 100, "30 seconds").await;
    remove_every_solution(&pool).await;
    with_solutions(&pool, Some(&jose), 100, "30 seconds").await;

    let problem = post_problem_as(
        &pool,
        &jose,
        "title=Sin+agua&description=Desde+ayer.&category=salud",
    )
    .await;
    run(&pool, "DELETE FROM solutions").await;
    run(&pool, "DELETE FROM removed_posts").await;
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by)
         SELECT 'Otro ' || n, 'Así.', $1 FROM generate_series(1, 100) AS n",
    )
    .bind(jose.member.id().as_uuid())
    .execute(&pool)
    .await
    .unwrap();
    run(
        &pool,
        "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
         SELECT 'problem', 1000 + number, now(), now(), posted_by FROM problems",
    )
    .await;

    assert_sent_to(&problem, "/problemas/3-sin-agua?aviso=publicado");
    assert_both_steps_allow(&pool, &jose).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_posts_at_once_do_not_both_take_a_members_last_place(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    check(&pool, &jose, UNLICENSED).await;

    // Held as a post holds it, so both arrive before either is judged.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM members WHERE id = $1 FOR NO KEY UPDATE")
        .bind(jose.member.id().as_uuid())
        .execute(&mut *held)
        .await
        .unwrap();

    let (one, other, ()) = tokio::join!(
        post(&pool, &jose, PUBLIC),
        post(&pool, &jose, UNLICENSED),
        async {
            until_a_statement_waits(&pool).await;
            held.commit().await.unwrap();
        }
    );

    let refused = [one, other]
        .iter()
        .filter(|response| response.header(header::LOCATION).contains("limite-minuto"))
        .count();
    assert_eq!(refused, 1);
    assert_eq!(stored(&pool).await, (1, 1));
}

// What the block that proposes a Solution is told, with the Problem's Solutions.

/// What the block on the **Problem** numbered 1 is told of `reader`.
async fn proposing(pool: &PgPool, reader: Option<&LoggedIn>) -> Value {
    let list = read(pool, POST, reader).await;
    assert_eq!(list.status, StatusCode::OK);
    list.body["proposing"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_block_is_open_closed_with_the_wait_or_blocked_for_the_member_asking(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let open = json!({ "refusal": null, "wait": null });
    assert_eq!(proposing(&pool, Some(&jose)).await, open);

    // A posting cap closes nothing: the Repository may be a Solution already.
    with_solutions(&pool, Some(&jose), 5, "30 seconds").await;
    let checks = |count: i32| {
        sqlx::query(
            "INSERT INTO repository_checks (member_id, checked_at, host, asked_path)
             SELECT $1, now() - interval '3 hours 30 minutes', 'github.com', 'minka-ec/no-existe'
             FROM generate_series(1, $2)",
        )
        .bind(jose.member.id().as_uuid())
        .bind(count)
        .execute(&pool)
    };
    checks(19).await.unwrap();
    assert_eq!(proposing(&pool, Some(&jose)).await, open);

    checks(1).await.unwrap();
    assert_eq!(
        proposing(&pool, Some(&jose)).await,
        json!({ "refusal": "checksUsedUp", "wait": { "hours": 21 } })
    );

    let block = MemberToBlock::read("jose", "spam", None).unwrap();
    block_by_username(&pool, &common::block_list_key(), &block)
        .await
        .unwrap();
    assert_eq!(
        proposing(&pool, Some(&jose)).await,
        json!({ "refusal": "blocked", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn there_is_no_block_for_nobody_logged_in_nor_on_a_hidden_problem(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    sqlx::query("UPDATE problems SET posted_by = $1")
        .bind(jose.member.id().as_uuid())
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(proposing(&pool, None).await, Value::Null);
    hide_the_first(&pool).await;
    assert_eq!(proposing(&pool, Some(&jose)).await, Value::Null);
}

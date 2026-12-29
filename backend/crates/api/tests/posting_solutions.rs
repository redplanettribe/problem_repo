//! A **Member** posting a **Solution** for a **Problem**, the second step of proposing it, and
//! the two reads that show it, on its own and on its **Problem**, on a freshly migrated Postgres
//! per test with the sample **Repositories** in the hosts' place; the posting caps at both steps;
//! and what the block that proposes one is told.
//!
//! The first step is in `proposing.rs`. Time moves by rewriting rows; nothing sleeps. What a post
//! leaves in the logs is in `solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{SolutionToRemove, remove_solution_by_number};
use axum::http::{StatusCode, header};
use domain::problems::PostNumber;
use domain::solutions::RepositoryHost;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use common::{
    LoggedIn, NewProblem, NewSolution, Site, SolutionRow, TestResponse, assert_sent_to, block,
    check_repository_as, consent_to_the_notice_in_force, consent_to_the_older_notice,
    delete_problem_row, delete_record_rows, delete_solution_rows, empty_store, end_first_day_of,
    hide_solution, hide_the_first, insert_solution_row, leave_the_site_as,
    let_repository_checks_age, let_solutions_age, let_statements_age,
    let_statements_of_solution_age, logged_in_member, percent_encoded, post_problem_as,
    post_solution_as, press, read_as, reassign_problems_to, said, seeded_member,
    until_a_statement_waits, with_checks, with_problem, with_problems, with_record, with_solutions,
    with_solutions_by_nobody, with_vote, write_hide,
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

/// How long ago the posts and statements that fill a day's cap were made: 20 and a half hours
/// before they leave it.
const EARLIER_TODAY: Duration = Duration::minutes(3 * 60 + 30);

/// José, logged in, and two **Problems**, numbered 1 and 2, posted by Ana.
async fn jose_and_anas_problems(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Falta alumbrado en el parque", "No pasa el bus"] {
        with_problem(pool, &ana, NewProblem::titled(title).described("Así.")).await;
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

/// `member` takes the first step with `repository` on the **Problem** numbered 1.
async fn check(pool: &PgPool, member: &LoggedIn, repository: &str) {
    let checked = check_repository_as(pool, member, 1, &form(&[("repository", repository)])).await;
    assert!(checked.header(header::LOCATION).contains("/proponer?"));
}

/// The whole form of the second step for `repository`, every rule kept.
fn filled(repository: &str) -> [(&str, &str); 5] {
    [
        ("repository", repository),
        ("name", "Mapa de la basura"),
        ("description", "Muestra cuándo pasa el camión."),
        ("where_to_use", "mapa.example.org"),
        ("category", "otro"),
    ]
}

/// `member` posts the **Solution** `repository` for the **Problem** numbered 1.
async fn post(pool: &PgPool, member: &LoggedIn, repository: &str) -> TestResponse {
    post_solution_as(pool, member, 1, &form(&filled(repository))).await
}

/// How many **Solutions** are stored, and how many statements that one addresses a **Problem**.
async fn solutions_and_statements(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM solutions),
                (SELECT count(*) FROM solution_addresses_problem)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

/// The numbers of the **Solutions** the page of the **Problem** numbered 1 lists, in order.
async fn listed(pool: &PgPool, reader: Option<&LoggedIn>) -> Vec<i64> {
    let list = read_as(pool, POST, reader).await;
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
    assert_eq!(solutions_and_statements(&pool).await, (1, 1));
    let one = read_as(&pool, "/api/v1/solutions/1", None).await;
    let list = read_as(&pool, POST, None).await;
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
        "votes": 0,
        "votedByMe": false,
        "problemCount": 1,
        "commentCount": 0,
        "firstProblem": {
            "number": 1,
            "title": "Falta alumbrado en el parque",
            "slug": "falta-alumbrado-en-el-parque",
        },
        "categories": [{ "slug": "otro", "name": "Otro" }],
        "tags": [],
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
    whole.insert("addressing".to_owned(), json!(null));
    whole.insert("postedByMe".to_owned(), json!(false));
    whole.insert("hidden".to_owned(), json!(false));
    whole.insert("editedAt".to_owned(), Value::Null);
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
    let to_the_second = post_solution_as(
        &pool,
        &jose,
        2,
        &form(&[
            ("repository", UNLICENSED),
            ("name", "Cortes"),
            ("description", "Avisa."),
            ("category", "servicios-basicos"),
        ]),
    )
    .await;

    assert_sent_to(
        &to_the_second,
        "/problemas/2-no-pasa-el-bus?aviso=solucion-publicada",
    );
    let one = read_as(&pool, "/api/v1/solutions/1", None).await;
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

    let response = post_solution_as(&pool, &jose, 1, &form(&fields)).await;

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
    reassign_problems_to(&pool, &jose).await;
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
    let_repository_checks_age(&pool, Duration::HOUR).await;
    let lapsed = post(&pool, &vecina, PUBLIC).await;

    for response in [unchecked, checked_by_another, no_address, lapsed] {
        assert_back_at_the_block(&response, "repositorio-vencido");
    }
    assert_eq!(solutions_and_statements(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_text_rule_refused_returns_to_step_two_with_its_code_and_what_was_typed(pool: PgPool) {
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

        let response = post_solution_as(&pool, &jose, 1, &form(&fields)).await;

        let back: String = fields
            .iter()
            .filter(|(name, value)| *name != "repository" && !value.is_empty())
            .map(|(name, value)| format!("&{name}={}", percent_encoded(value).replace("%2E", ".")))
            .collect();
        assert_sent_to(&response, &format!("{SECOND_STEP}&error={error}{back}"));
    }
    let nothing_typed = post_solution_as(&pool, &jose, 1, &form(&[("repository", PUBLIC)])).await;
    assert_sent_to(&nothing_typed, &format!("{SECOND_STEP}&error=nombre"));
    assert_eq!(solutions_and_statements(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repeat_within_10_minutes_answers_as_the_first_did_and_leaves_one_solution(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let first = post(&pool, &jose, PUBLIC).await;
    let_statements_age(&pool, Duration::minutes(9)).await;
    let repeat = post(&pool, &jose, PUBLIC).await;
    let_statements_age(&pool, Duration::MINUTE).await;
    let later = post(&pool, &jose, PUBLIC).await;

    assert_posted(&first);
    assert_posted(&repeat);
    assert_back_at_the_block(&later, "ya-atiende&solucion=1");
    assert_eq!(solutions_and_statements(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_form_sent_twice_at_once_leaves_one_solution_and_two_successes(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let (one, other) = tokio::join!(post(&pool, &jose, PUBLIC), post(&pool, &jose, PUBLIC));

    assert_posted(&one);
    assert_posted(&other);
    assert_eq!(solutions_and_statements(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_members_posting_one_repository_at_once_leave_one_solution(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &jose, PUBLIC).await;
    check(&pool, &vecina, PUBLIC).await;

    let (one, other) = tokio::join!(post(&pool, &jose, PUBLIC), post(&pool, &vecina, PUBLIC));

    assert_eq!(solutions_and_statements(&pool).await, (1, 1));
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
    let otra = NewSolution::named("Otra").in_repository(
        RepositoryHost::GitHub,
        900_000_001,
        "minka-ec/mapa-basura",
    );
    insert_solution_row(&mut *under_way, &SolutionRow::of(otra)).await;

    let (response, ()) = tokio::join!(post(&pool, &jose, PUBLIC), async {
        until_a_statement_waits(&pool).await;
        under_way.commit().await.unwrap();
    });

    // That one addresses no Problem, so the second step is where this is left.
    assert_sent_to(&response, SECOND_STEP);
    assert_eq!(solutions_and_statements(&pool).await, (1, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_hidden_while_the_solution_is_posted_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let mut hiding = pool.begin().await.unwrap();
    write_hide(&mut *hiding, PostNumber::problem(1)).await;

    let (response, ()) = tokio::join!(post(&pool, &jose, PUBLIC), async {
        until_a_statement_waits(&pool).await;
        hiding.commit().await.unwrap();
    });

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(solutions_and_statements(&pool).await, (0, 0));
}

/// A maintainer's removal locks the **Problem**, then its poster's row, through the record's
/// reference to it; a post locks its **Member**, then the **Problem**.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_removed_while_its_own_poster_posts_a_solution_for_it_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let mut removal = pool.begin().await.unwrap();
    delete_problem_row(&mut *removal, 1).await;

    let (response, ()) = tokio::join!(post(&pool, &jose, PUBLIC), async {
        until_a_statement_waits(&pool).await;
        with_record(
            &mut *removal,
            PostNumber::problem(1),
            Some(&jose),
            Duration::ZERO,
        )
        .await;
        removal.commit().await.unwrap();
    });

    assert_sent_to(&response, "/problemas/1");
    assert_eq!(solutions_and_statements(&pool).await, (0, 0));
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
    let on_another = post_solution_as(&pool, &vecina, 2, &form(&filled(renamed))).await;
    hide_solution(&pool, 1, "spam", None).await;
    let hidden = post(&pool, &vecina, renamed).await;
    let hidden_from_its_poster = post(&pool, &jose, RENAMED).await;

    assert_back_at_the_block(&on_the_same_problem, "ya-atiende&solucion=1");
    assert_sent_to(
        &on_another,
        "/problemas/2-no-pasa-el-bus/proponer?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Falertas-de-lluvia",
    );
    assert_back_at_the_block(&hidden, "solucion-no-disponible");
    assert_back_at_the_block(&hidden_from_its_poster, "solucion-no-disponible");
    assert_eq!(solutions_and_statements(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_checks_of_step_one_come_first(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let logged_out = press(&pool, POST, form(&filled(PUBLIC)), None).await;
    let no_number = press(
        &pool,
        "/api/v1/problems/uno/solutions",
        "",
        Some(&jose.cookie),
    )
    .await;
    consent_to_the_older_notice(&pool, &jose).await;
    let on_an_older_notice = post(&pool, &jose, PUBLIC).await;
    consent_to_the_notice_in_force(&pool, &jose).await;
    block(&pool, &jose, "spam").await;
    let while_blocked = post(&pool, &jose, PUBLIC).await;

    assert_sent_to(&logged_out, "/entrar?destino=solucion-para-1");
    assert_eq!(no_number.status, StatusCode::NOT_FOUND);
    assert_sent_to(&on_an_older_notice, "/privacidad/aceptar");
    assert_back_at_the_block(&while_blocked, "bloqueado");
    assert_eq!(solutions_and_statements(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_hidden_or_removed_between_the_steps_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    hide_the_first(&pool).await;

    let hidden = post(&pool, &jose, PUBLIC).await;
    delete_problem_row(&pool, 1).await;
    let removed = post(&pool, &jose, PUBLIC).await;

    assert_sent_to(&hidden, "/problemas/1");
    assert_sent_to(&removed, "/problemas/1");
    assert_eq!(solutions_and_statements(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_lists_the_problems_it_addresses_in_the_order_said_with_their_votes(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;
    said(
        &pool,
        &jose,
        1,
        2,
        OffsetDateTime::now_utc() - Duration::DAY,
    )
    .await;
    // Every Member votes for the first: Ana and José.
    with_vote(&pool, &seeded_member(&pool, "Ana").await, 1).await;
    with_vote(&pool, &jose, 1).await;

    let both = read_as(&pool, "/api/v1/solutions/1", None).await;
    hide_the_first(&pool).await;
    let one_hidden = read_as(&pool, "/api/v1/solutions/1", None).await;
    delete_problem_row(&pool, 2).await;
    let none_visible = read_as(&pool, "/api/v1/solutions/1", None).await;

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
async fn a_problem_lists_its_solutions_with_no_votes_oldest_statement_first(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    assert_eq!(listed(&pool, None).await, [0; 0]);
    for repository in [PUBLIC, UNLICENSED, RENAMED] {
        check(&pool, &jose, repository).await;
        assert_posted(&post(&pool, &jose, repository).await);
        // Out of reach of the posting caps.
        let_solutions_age(&pool, Duration::DAY).await;
    }
    // The second Solution was the first one said to address the Problem.
    let_statements_of_solution_age(&pool, 2, Duration::DAY).await;

    assert_eq!(listed(&pool, None).await, [2, 1, 3]);
    let on_another = read_as(&pool, "/api/v1/problems/2/solutions", None).await;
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
    hide_solution(&pool, 1, "spam", None).await;

    let its_poster = read_as(&pool, "/api/v1/solutions/1", Some(&jose)).await;
    let another = read_as(&pool, "/api/v1/solutions/1", Some(&vecina)).await;
    let nobody = read_as(&pool, "/api/v1/solutions/1", None).await;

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
    reassign_problems_to(&pool, &jose).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;
    hide_the_first(&pool).await;

    assert_eq!(listed(&pool, Some(&jose)).await, [1]);
    let nobody = read_as(&pool, POST, None).await;
    assert_eq!(nobody.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_solution_has_is_not_found(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;

    for number in ["2", "0", "01", "uno", "1-mapa-de-la-basura"] {
        let read = read_as(&pool, &format!("/api/v1/solutions/{number}"), None).await;
        assert_eq!(read.status, StatusCode::NOT_FOUND, "{number}");
        assert_eq!(read.body["detail"], "no Solution has this number");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_stays_posted_by_nobody_once_its_member_left(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, PUBLIC).await;

    leave_the_site_as(&pool, &jose).await;

    let one = read_as(&pool, "/api/v1/solutions/1", None).await;
    assert_eq!(one.body["postedBy"], Value::Null);
    assert_eq!(listed(&pool, None).await, [1]);
}

// The posting caps (ADR 0019), which both steps ask.

/// A **Solution** posted `ago` before now, as the ones a cap counts.
fn otra(ago: Duration) -> NewSolution {
    NewSolution::named("Otra").posted_ago(ago)
}

/// What `backend solution remove --number <n> --reason other` runs on every **Solution**, which
/// leaves the record of each, naming its poster.
async fn remove_every_solution(pool: &PgPool) {
    let numbers: Vec<i64> = sqlx::query_scalar("SELECT number FROM solutions")
        .fetch_all(pool)
        .await
        .unwrap();
    for number in numbers {
        let solution = SolutionToRemove::read(&number.to_string(), "other").unwrap();
        remove_solution_by_number(pool, &empty_store(), &solution)
            .await
            .unwrap();
    }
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
    let (solutions, checks) = (
        solutions_and_statements(pool).await,
        checks_kept(pool).await,
    );

    let first_step =
        check_repository_as(pool, member, 1, &form(&[("repository", UNLICENSED)])).await;
    let second_step = post(pool, member, UNLICENSED).await;

    assert_back_at_the_block(&first_step, error);
    assert_back_at_the_block(&second_step, error);
    assert_eq!(solutions_and_statements(pool).await, solutions);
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
    with_solutions(&pool, &jose, 1, &otra(Duration::seconds(61)), 1).await;

    assert_both_steps_allow(&pool, &jose).await;
    let_solutions_age(&pool, Duration::seconds(30)).await;
    end_first_day_of(&pool, &jose).await;

    assert_both_steps_refuse(&pool, &jose, "limite-minuto&minutos=1").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_second_solution_of_a_first_day_is_posted_and_the_third_refused(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    with_solutions(&pool, &jose, 1, &otra(EARLIER_TODAY), 1).await;

    assert_both_steps_allow(&pool, &jose).await;
    let_solutions_age(&pool, Duration::minutes(2)).await;

    assert_both_steps_refuse(&pool, &jose, "limite-primer-dia&horas=21").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_fifth_solution_of_a_day_is_posted_and_the_sixth_refused(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    end_first_day_of(&pool, &jose).await;
    with_solutions(&pool, &jose, 4, &otra(EARLIER_TODAY), 1).await;

    assert_both_steps_allow(&pool, &jose).await;
    let_solutions_age(&pool, Duration::minutes(2)).await;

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
            Duration::minutes(20) + Duration::seconds(30),
            "60 soluciones en una hora",
            "limite-sitio&minutos=40",
        ),
        (
            199,
            EARLIER_TODAY,
            "200 soluciones en 24 horas",
            "limite-sitio&horas=21",
        ),
    ] {
        delete_solution_rows(&pool).await;
        with_solutions_by_nobody(&pool, count, &otra(ago)).await;
        check(&pool, &jose, PUBLIC).await;

        let filling = post_solution_as(&site, &jose, 1, &form(&filled(PUBLIC))).await;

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
    let numbers = with_solutions(&pool, &jose, 2, &otra(EARLIER_TODAY), 1).await;

    for number in numbers {
        hide_solution(&pool, number, "spam", None).await;
    }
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
    with_solutions(&pool, &jose, 100, &otra(Duration::seconds(30)), 1).await;
    remove_every_solution(&pool).await;
    with_solutions(&pool, &jose, 100, &otra(Duration::seconds(30)), 1).await;

    let problem = post_problem_as(
        &pool,
        &jose,
        "title=Sin+agua&description=Desde+ayer.&category=salud",
    )
    .await;
    delete_solution_rows(&pool).await;
    delete_record_rows(&pool).await;
    let problems = with_problems(
        &pool,
        &jose,
        100,
        &NewProblem::titled("Otro").described("Así."),
    )
    .await;
    for number in problems {
        let removed = PostNumber::problem(1000 + number);
        with_record(&pool, removed, Some(&jose), Duration::ZERO).await;
    }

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
    assert_eq!(solutions_and_statements(&pool).await, (1, 1));
}

// What the block that proposes a Solution is told, with the Problem's Solutions.

/// What the block on the **Problem** numbered 1 is told of `reader`.
async fn proposing(pool: &PgPool, reader: Option<&LoggedIn>) -> Value {
    let list = read_as(pool, POST, reader).await;
    assert_eq!(list.status, StatusCode::OK);
    list.body["proposing"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_block_is_open_closed_with_the_wait_or_blocked_for_the_member_asking(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let open = json!({ "refusal": null, "wait": null });
    assert_eq!(proposing(&pool, Some(&jose)).await, open);

    // A posting cap closes nothing: the Repository may be a Solution already.
    with_solutions(&pool, &jose, 5, &otra(Duration::seconds(30)), 1).await;
    with_checks(&pool, &jose, 19, EARLIER_TODAY).await;
    assert_eq!(proposing(&pool, Some(&jose)).await, open);

    with_checks(&pool, &jose, 1, EARLIER_TODAY).await;
    assert_eq!(
        proposing(&pool, Some(&jose)).await,
        json!({ "refusal": "checksUsedUp", "wait": { "hours": 21 } })
    );

    block(&pool, &jose, "spam").await;
    assert_eq!(
        proposing(&pool, Some(&jose)).await,
        json!({ "refusal": "blocked", "wait": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn there_is_no_block_for_nobody_logged_in_nor_on_a_hidden_problem(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    reassign_problems_to(&pool, &jose).await;

    assert_eq!(proposing(&pool, None).await, Value::Null);
    hide_the_first(&pool).await;
    assert_eq!(proposing(&pool, Some(&jose)).await, Value::Null);
}

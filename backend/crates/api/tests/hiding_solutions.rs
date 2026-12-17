//! Hiding a **Solution** and showing it again, on a freshly migrated Postgres per test: the
//! Operator's commands, called as the `backend` binary calls them, what its poster and everyone
//! else are answered meanwhile, and what a hide of either kind does to the other's page.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    SolutionCommandError, SolutionToHide, UnreadableSolutionCommand, hide_solution_by_number,
    solution_number_given, unhide_solution_by_number,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, hide_the_first, logged_in_member,
    percent_encoded, send,
};

/// The **Repository** of the **Solution** numbered 1, a sample one (CONTRIBUTING.md).
const REPOSITORY: &str = "https://github.com/minka-ec/mapa-basura";

/// The page of the **Solution** numbered 1.
const PAGE: &str = "/soluciones/1-mapa-de-la-basura";

/// The note the maintainer leaves in [`hide`].
const NOTE: &str = "Vende algo";

/// Ana, who posted the **Problems** numbered 1 to 3; José, who posted the **Solution** numbered 1
/// for the first and said that it addresses the second; and Vecina, who posted the **Solution**
/// numbered 2 for the first after him.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
    vecina: LoggedIn,
}

impl People {
    /// A stranger, the **Problems'** poster, the first **Solution's** poster and another
    /// **Member**.
    fn every_reader(&self) -> [Option<&LoggedIn>; 4] {
        [None, Some(&self.ana), Some(&self.jose), Some(&self.vecina)]
    }
}

async fn two_solutions(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Falta alumbrado en el parque", "No pasa el bus", "Sin agua"] {
        sqlx::query(
            "INSERT INTO problems (title, description, posted_by, created_at)
             VALUES ($1, 'Así.', $2, now() - interval '9 days')",
        )
        .bind(title)
        .bind(ana.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
    }
    let jose = logged_in_member(pool, "José").await;
    let vecina = logged_in_member(pool, "Vecina").await;
    for (member, repository, name) in [
        (&jose, REPOSITORY, "Mapa+de+la+basura"),
        (
            &vecina,
            "https://codeberg.org/minka-ec/cortes-de-agua",
            "Cortes",
        ),
    ] {
        let form = format!(
            "repository={}&name={name}&description=Muestra+el+camino.",
            percent_encoded(repository)
        );
        press(
            pool,
            member,
            "/api/v1/problems/1/solutions/check",
            form.clone(),
        )
        .await;
        let posted = press(pool, member, "/api/v1/problems/1/solutions", form).await;
        assert!(
            posted
                .header(header::LOCATION)
                .ends_with("?aviso=solucion-publicada")
        );
    }
    let said = say(pool, &jose, 2).await;
    assert!(
        said.header(header::LOCATION)
            .ends_with("?aviso=solucion-enlazada")
    );
    People { ana, jose, vecina }
}

/// `member` posts the form `body` to `uri`.
async fn press(pool: &PgPool, member: &LoggedIn, uri: &str, body: String) -> TestResponse {
    let request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member` says that the **Solution** numbered 1 addresses the **Problem** numbered `problem`.
async fn say(pool: &PgPool, member: &LoggedIn, problem: i64) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/1/address");
    press(pool, member, &uri, String::new()).await
}

/// `member` takes the first step of proposing [`REPOSITORY`] for the **Problem** numbered
/// `problem`.
async fn check(pool: &PgPool, member: &LoggedIn, problem: i64) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/check");
    let body = format!("repository={}", percent_encoded(REPOSITORY));
    press(pool, member, &uri, body).await
}

/// What `backend solution hide --number <number> --reason <reason> [--note <note>]` runs.
async fn hide_with(
    pool: &PgPool,
    number: &str,
    reason: &str,
    note: Option<&str>,
) -> Result<(), SolutionCommandError> {
    let solution = SolutionToHide::read(number, reason, note).unwrap();
    hide_solution_by_number(pool, &solution).await
}

/// Hides the **Solution** numbered 1 as spam, with [`NOTE`].
async fn hide(pool: &PgPool) {
    hide_with(pool, "1", "spam", Some(NOTE)).await.unwrap();
}

/// What `backend solution unhide --number <number>` runs.
async fn unhide(pool: &PgPool, number: &str) -> Result<(), SolutionCommandError> {
    unhide_solution_by_number(pool, solution_number_given(number).unwrap()).await
}

/// What the **Solution** numbered `number` records of a hide: when, why and the note.
async fn recorded(
    pool: &PgPool,
    number: i64,
) -> (Option<OffsetDateTime>, Option<String>, Option<String>) {
    sqlx::query_as("SELECT hidden_at, hidden_reason, hidden_note FROM solutions WHERE number = $1")
        .bind(number)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn read(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> TestResponse {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    send(pool, Method::GET, uri, cookie).await
}

fn numbers(posts: &Value) -> Vec<i64> {
    posts
        .as_array()
        .unwrap()
        .iter()
        .map(|post| post["number"].as_i64().unwrap())
        .collect()
}

/// The numbers of the **Solutions** the **Problem** numbered `problem` lists, and how many its own
/// read counts, as `reader` is answered.
async fn solutions_of(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> (Vec<i64>, i64) {
    let uri = format!("/api/v1/problems/{problem}");
    let list = read(pool, &format!("{uri}/solutions"), reader).await;
    let problem = read(pool, &uri, reader).await;
    (
        numbers(&list.body["solutions"]),
        problem.body["solutionCount"].as_i64().unwrap(),
    )
}

/// The numbers of the **Problems** the **Solution** numbered 1 addresses, and how many its read
/// counts, as `reader` is answered.
async fn problems_of(pool: &PgPool, reader: Option<&LoggedIn>) -> (Vec<i64>, i64) {
    let solution = read(pool, "/api/v1/solutions/1", reader).await;
    assert_eq!(solution.status, StatusCode::OK);
    (
        numbers(&solution.body["problems"]),
        solution.body["problemCount"].as_i64().unwrap(),
    )
}

/// The numbers the **Solutions'** sitemap read gives `reader`, in order.
async fn in_the_sitemap(pool: &PgPool, reader: Option<&LoggedIn>) -> Vec<i64> {
    let sitemap = read(pool, "/api/v1/solutions/sitemap", reader).await;
    assert_eq!(sitemap.status, StatusCode::OK);
    numbers(&sitemap.body["solutions"])
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

// The commands.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_records_when_why_and_the_note_on_that_solution_alone(pool: PgPool) {
    two_solutions(&pool).await;
    let before = OffsetDateTime::now_utc();

    hide_with(&pool, "1", "personal-data", Some(" Names a neighbour "))
        .await
        .unwrap();

    let (hidden_at, reason, note) = recorded(&pool, 1).await;
    let hidden_at = hidden_at.unwrap();
    assert!(hidden_at >= before && hidden_at <= OffsetDateTime::now_utc());
    assert_eq!(reason.as_deref(), Some("personal-data"));
    assert_eq!(note.as_deref(), Some("Names a neighbour"));
    assert_eq!(recorded(&pool, 2).await, (None, None, None));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_takes_each_of_the_four_reasons_and_unhiding_clears_what_was_recorded(pool: PgPool) {
    two_solutions(&pool).await;

    for reason in ["personal-data", "spam", "offensive-or-illegal", "other"] {
        hide_with(&pool, "1", reason, Some("  ")).await.unwrap();

        let (_, recorded_reason, note) = recorded(&pool, 1).await;
        assert_eq!((recorded_reason.as_deref(), note), (Some(reason), None));

        unhide(&pool, "1").await.unwrap();

        assert_eq!(recorded(&pool, 1).await, (None, None, None));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_solution_has_is_said_by_both_commands_and_changes_nothing(pool: PgPool) {
    two_solutions(&pool).await;

    // A Problem has the number 3, and no Solution does.
    let hidden = hide_with(&pool, "3", "spam", None).await;
    let shown = unhide(&pool, "3").await;

    assert_eq!(hidden, Err(SolutionCommandError::NoSolution(3)));
    assert_eq!(shown, Err(SolutionCommandError::NoSolution(3)));
    assert_eq!(
        hidden.unwrap_err().to_string(),
        "no Solution has the number 3; nothing changed"
    );
    assert_eq!(solutions_of(&pool, 1, None).await, (vec![1, 2], 2));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_already_in_that_state_is_said_and_keeps_what_was_recorded(pool: PgPool) {
    two_solutions(&pool).await;
    let not_hidden = unhide(&pool, "1").await;
    hide(&pool).await;
    let first = recorded(&pool, 1).await;

    let again = hide_with(&pool, "1", "other", Some("Something else")).await;

    assert_eq!(again, Err(SolutionCommandError::AlreadyHidden(1)));
    assert_eq!(
        again.unwrap_err().to_string(),
        "Solution 1 is already Hidden; nothing changed"
    );
    assert_eq!(recorded(&pool, 1).await, first);
    assert_eq!(not_hidden, Err(SolutionCommandError::NotHidden(1)));
    assert_eq!(
        not_hidden.unwrap_err().to_string(),
        "Solution 1 is not Hidden; nothing changed"
    );
}

#[test]
fn a_reason_or_a_number_the_commands_cannot_read_is_refused() {
    for reason in ["", "abuse", "Spam", "personal_data", " spam"] {
        assert_eq!(
            SolutionToHide::read("1", reason, None),
            Err(UnreadableSolutionCommand::UnknownReason(reason.to_owned())),
            "{reason:?}"
        );
    }
    for number in [
        "",
        "0",
        "01",
        "-1",
        "+1",
        "1.5",
        "abc",
        "99999999999999999999",
    ] {
        let not_a_number = UnreadableSolutionCommand::NotANumber(number.to_owned());
        assert_eq!(
            solution_number_given(number),
            Err(not_a_number.clone()),
            "{number:?}"
        );
        assert_eq!(
            SolutionToHide::read(number, "spam", None),
            Err(not_a_number),
            "{number:?}"
        );
    }
}

// Its page.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_a_number_never_given_to_everyone_but_its_poster(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;
    let never_given = read(&pool, "/api/v1/solutions/9", None).await;

    for reader in [None, Some(&people.ana), Some(&people.vecina)] {
        let answered = read(&pool, "/api/v1/solutions/1", reader).await;

        assert_eq!(answered.status, StatusCode::NOT_FOUND);
        assert_eq!(answered.body, never_given.body);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_poster_reads_it_marked_hidden_and_never_why(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;

    let hidden = read(&pool, "/api/v1/solutions/1", Some(&people.jose)).await;
    unhide(&pool, "1").await.unwrap();

    assert_eq!(hidden.status, StatusCode::OK);
    assert_eq!(hidden.body["name"], "Mapa de la basura");
    assert_eq!(hidden.body["hidden"], true);
    let body = hidden.body.to_string();
    assert!(!body.contains("spam"), "{body}");
    assert!(!body.contains(NOTE), "{body}");
    for reader in people.every_reader() {
        let shown = read(&pool, "/api/v1/solutions/1", reader).await;
        assert_eq!(shown.status, StatusCode::OK);
        assert_eq!(shown.body["hidden"], false);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_poster_is_refused_an_edit_and_removes_it(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;

    let edited = press(
        &pool,
        &people.jose,
        "/api/v1/solutions/1/edit",
        "name=Otro&description=Otra".to_owned(),
    )
    .await;
    let after_the_edit = read(&pool, "/api/v1/solutions/1", Some(&people.jose)).await;
    let removed = press(
        &pool,
        &people.jose,
        "/api/v1/solutions/1/remove",
        String::new(),
    )
    .await;

    assert_sent_to(&edited, &format!("{PAGE}?error=edicion-oculto"));
    assert_eq!(after_the_edit.body["name"], "Mapa de la basura");
    assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    let gone = read(&pool, "/api/v1/solutions/1", Some(&people.jose)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(
        unhide(&pool, "1").await,
        Err(SolutionCommandError::NoSolution(1))
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_leaves_the_sitemap_for_its_poster_too_and_comes_back(pool: PgPool) {
    let people = two_solutions(&pool).await;

    hide(&pool).await;

    for reader in people.every_reader() {
        assert_eq!(in_the_sitemap(&pool, reader).await, [2]);
    }

    unhide(&pool, "1").await.unwrap();

    assert_eq!(in_the_sitemap(&pool, None).await, [1, 2]);
}

// Across the kinds.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_leaves_every_problem_it_addresses_for_everybody_and_comes_back(
    pool: PgPool,
) {
    let people = two_solutions(&pool).await;

    hide(&pool).await;

    for reader in people.every_reader() {
        assert_eq!(solutions_of(&pool, 1, reader).await, (vec![2], 1));
        assert_eq!(solutions_of(&pool, 2, reader).await, (vec![], 0));
    }

    unhide(&pool, "1").await.unwrap();

    for reader in people.every_reader() {
        assert_eq!(solutions_of(&pool, 1, reader).await, (vec![1, 2], 2));
        assert_eq!(solutions_of(&pool, 2, reader).await, (vec![1], 1));
        assert_eq!(problems_of(&pool, reader).await, (vec![1, 2], 2));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_leaves_every_solution_that_addresses_it_for_everybody_and_comes_back(
    pool: PgPool,
) {
    let people = two_solutions(&pool).await;

    hide_the_first(&pool).await;

    for reader in people.every_reader() {
        assert_eq!(problems_of(&pool, reader).await, (vec![2], 1));
        // The only one it addresses: the Solution stays, and reads as addressing none.
        let second = read(&pool, "/api/v1/solutions/2", reader).await;
        assert_eq!(second.status, StatusCode::OK);
        assert_eq!(second.body["hidden"], false);
        assert_eq!(second.body["problems"], json!([]));
        assert_eq!(second.body["problemCount"], 0);
    }

    api::unhide_problem_by_number(&pool, 1).await.unwrap();

    for reader in people.every_reader() {
        assert_eq!(problems_of(&pool, reader).await, (vec![1, 2], 2));
        assert_eq!(solutions_of(&pool, 1, reader).await, (vec![1, 2], 2));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solutions_repository_is_not_available_and_nobody_says_it_addresses_more(
    pool: PgPool,
) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;
    // On a Problem it does not address, and on one it does.
    let (third, first) = (
        "/problemas/3-sin-agua",
        "/problemas/1-falta-alumbrado-en-el-parque",
    );
    let not_available = |page: &str| format!("{page}?error=solucion-no-disponible#proponer");

    for member in [&people.ana, &people.jose] {
        assert_sent_to(&check(&pool, member, 3).await, &not_available(third));
        assert_sent_to(&check(&pool, member, 1).await, &not_available(first));
        assert_sent_to(&say(&pool, member, 3).await, &not_available(third));
    }

    unhide(&pool, "1").await.unwrap();

    assert_eq!(problems_of(&pool, None).await, (vec![1, 2], 2));
    assert_sent_to(
        &check(&pool, &people.ana, 1).await,
        &format!("{first}?error=ya-atiende&solucion=1#proponer"),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_proposes_on_a_hidden_problem_not_even_its_poster(pool: PgPool) {
    let people = two_solutions(&pool).await;
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = 'spam' WHERE number = 3")
        .execute(&pool)
        .await
        .unwrap();

    for member in [&people.ana, &people.jose] {
        assert_sent_to(&check(&pool, member, 3).await, "/problemas/3");
        assert_sent_to(&say(&pool, member, 3).await, "/problemas/3");
    }

    let checks: i64 = sqlx::query_scalar("SELECT count(*) FROM repository_checks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(checks, 2, "only those the two Solutions were posted with");
}

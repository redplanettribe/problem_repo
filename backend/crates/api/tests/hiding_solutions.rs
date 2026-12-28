//! What hiding a **Solution** and showing it again does to the site, on a freshly migrated Postgres
//! per test: what its poster and everyone else are answered meanwhile, and what a hide of either
//! kind does to the other's page. The commands' rules, the same for both kinds, are in
//! `hiding_posts.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{PostCommandError, unhide_post_by_number};
use axum::http::{StatusCode, header};
use domain::problems::PostNumber;
use serde_json::json;
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, TestResponse, assert_sent_to, check_repository_as, edit_solution_as,
    hide_problem, hide_solution, hide_the_first, logged_in_member, numbers, percent_encoded,
    post_solution_as, problems_and_count_of, read_as, remove_solution_as, say_addresses_as,
    solutions_and_count_of, unhide_problem, unhide_solution, with_problem,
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
        let problem = NewProblem::titled(title)
            .described("Así.")
            .posted_ago(Duration::days(9));
        with_problem(pool, &ana, problem).await;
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
            "repository={}&name={name}&description=Muestra+el+camino.&category=otro",
            percent_encoded(repository)
        );
        check_repository_as(pool, member, 1, &form).await;
        let posted = post_solution_as(pool, member, 1, &form).await;
        assert!(
            posted
                .header(header::LOCATION)
                .ends_with("?aviso=solucion-publicada")
        );
    }
    let said = say_addresses_as(pool, &jose, 2, 1).await;
    assert!(
        said.header(header::LOCATION)
            .ends_with("?aviso=solucion-enlazada")
    );
    People { ana, jose, vecina }
}

/// `member` takes the first step of proposing [`REPOSITORY`] for the **Problem** numbered
/// `problem`.
async fn check(pool: &PgPool, member: &LoggedIn, problem: i64) -> TestResponse {
    let body = format!("repository={}", percent_encoded(REPOSITORY));
    check_repository_as(pool, member, problem, &body).await
}

/// Hides the **Solution** numbered 1 as spam, with [`NOTE`].
async fn hide(pool: &PgPool) {
    hide_solution(pool, 1, "spam", Some(NOTE)).await;
}

/// The numbers the **Solutions'** sitemap read gives `reader`, in order.
async fn in_the_sitemap(pool: &PgPool, reader: Option<&LoggedIn>) -> Vec<i64> {
    let sitemap = read_as(pool, "/api/v1/solutions/sitemap", reader).await;
    assert_eq!(sitemap.status, StatusCode::OK);
    numbers(&sitemap.body["solutions"])
}

// Its page.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_a_number_never_given_to_everyone_but_its_poster(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;
    let never_given = read_as(&pool, "/api/v1/solutions/9", None).await;

    for reader in [None, Some(&people.ana), Some(&people.vecina)] {
        let answered = read_as(&pool, "/api/v1/solutions/1", reader).await;

        assert_eq!(answered.status, StatusCode::NOT_FOUND);
        assert_eq!(answered.body, never_given.body);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_poster_reads_it_marked_hidden_and_never_why(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;

    let hidden = read_as(&pool, "/api/v1/solutions/1", Some(&people.jose)).await;
    unhide_solution(&pool, 1).await;

    assert_eq!(hidden.status, StatusCode::OK);
    assert_eq!(hidden.body["name"], "Mapa de la basura");
    assert_eq!(hidden.body["hidden"], true);
    let body = hidden.body.to_string();
    assert!(!body.contains("spam"), "{body}");
    assert!(!body.contains(NOTE), "{body}");
    for reader in people.every_reader() {
        let shown = read_as(&pool, "/api/v1/solutions/1", reader).await;
        assert_eq!(shown.status, StatusCode::OK);
        assert_eq!(shown.body["hidden"], false);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_poster_is_refused_an_edit_and_removes_it(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide(&pool).await;

    let edited = edit_solution_as(
        &pool,
        &people.jose,
        1,
        "name=Otro&description=Otra&category=otro",
    )
    .await;
    let after_the_edit = read_as(&pool, "/api/v1/solutions/1", Some(&people.jose)).await;
    let removed = remove_solution_as(&pool, &people.jose, 1).await;

    assert_sent_to(&edited, &format!("{PAGE}?error=edicion-oculto"));
    assert_eq!(after_the_edit.body["name"], "Mapa de la basura");
    assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    let gone = read_as(&pool, "/api/v1/solutions/1", Some(&people.jose)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(
        unhide_post_by_number(&pool, PostNumber::solution(1)).await,
        Err(PostCommandError::NoPost(PostNumber::solution(1)))
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_leaves_the_sitemap_for_its_poster_too_and_comes_back(pool: PgPool) {
    let people = two_solutions(&pool).await;

    hide(&pool).await;

    for reader in people.every_reader() {
        assert_eq!(in_the_sitemap(&pool, reader).await, [2]);
    }

    unhide_solution(&pool, 1).await;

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
        assert_eq!(solutions_and_count_of(&pool, 1, reader).await, (vec![2], 1));
        assert_eq!(solutions_and_count_of(&pool, 2, reader).await, (vec![], 0));
    }

    unhide_solution(&pool, 1).await;

    for reader in people.every_reader() {
        assert_eq!(
            solutions_and_count_of(&pool, 1, reader).await,
            (vec![1, 2], 2)
        );
        assert_eq!(solutions_and_count_of(&pool, 2, reader).await, (vec![1], 1));
        assert_eq!(
            problems_and_count_of(&pool, 1, reader).await,
            (vec![1, 2], 2)
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_leaves_every_solution_that_addresses_it_for_everybody_and_comes_back(
    pool: PgPool,
) {
    let people = two_solutions(&pool).await;

    hide_the_first(&pool).await;

    for reader in people.every_reader() {
        assert_eq!(problems_and_count_of(&pool, 1, reader).await, (vec![2], 1));
        // The only one it addresses: the Solution stays, and reads as addressing none.
        let second = read_as(&pool, "/api/v1/solutions/2", reader).await;
        assert_eq!(second.status, StatusCode::OK);
        assert_eq!(second.body["hidden"], false);
        assert_eq!(second.body["problems"], json!([]));
        assert_eq!(second.body["problemCount"], 0);
    }

    unhide_problem(&pool, 1).await;

    for reader in people.every_reader() {
        assert_eq!(
            problems_and_count_of(&pool, 1, reader).await,
            (vec![1, 2], 2)
        );
        assert_eq!(
            solutions_and_count_of(&pool, 1, reader).await,
            (vec![1, 2], 2)
        );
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
        assert_sent_to(
            &say_addresses_as(&pool, member, 3, 1).await,
            &not_available(third),
        );
    }

    unhide_solution(&pool, 1).await;

    assert_eq!(problems_and_count_of(&pool, 1, None).await, (vec![1, 2], 2));
    assert_sent_to(
        &check(&pool, &people.ana, 1).await,
        &format!("{first}?error=ya-atiende&solucion=1#proponer"),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_proposes_on_a_hidden_problem_not_even_its_poster(pool: PgPool) {
    let people = two_solutions(&pool).await;
    hide_problem(&pool, 3, "spam", None).await;

    for member in [&people.ana, &people.jose] {
        assert_sent_to(&check(&pool, member, 3).await, "/problemas/3");
        assert_sent_to(&say_addresses_as(&pool, member, 3, 1).await, "/problemas/3");
    }

    let checks: i64 = sqlx::query_scalar("SELECT count(*) FROM repository_checks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(checks, 2, "only those the two Solutions were posted with");
}

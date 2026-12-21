//! What **Leaving the site** does to **Solutions** (ADR 0017), on a freshly migrated Postgres per
//! test with the sample **Repositories** in the hosts' place: the ones a **Member** posted stay,
//! posted by nobody, and so does what they said a **Solution** addresses, which nobody may undo
//! any more, not even them once they come back as a new **Member**.
//!
//! The tables are read only for what shows nowhere else: that no row names who left, and the order
//! in which a leave and a removal lock the **Votes** and the statements. The leave itself is in
//! `leave.rs`, with how it is applied again after a restore.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    LoggedIn, NewProblem, NewSolution, assert_sent_to, check_repository_as, come_back, count,
    leave_by_the_form, logged_in_member, post_solution_as, press, read, remove_problem_as,
    remove_solution_as, said_unlogged, say_addresses_as, unlocked, until_a_statement_waits,
    vote_on_solution_as, with_problem, with_solution, with_solution_addressing_no_problem,
};

/// The form of both steps of proposing a sample **Repository** (CONTRIBUTING.md) new to the site.
const PROPOSED: &str = "repository=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura\
                        &name=Mapa&description=Muestra.&category=otro";

/// Where a **Member** who may not undo a statement about the **Problem** numbered 2 is sent.
const NOT_THEIRS: &str = "/problemas/2-sin-agua?error=desenlazar-ajena";

/// Ana, who posted the **Problems** numbered 1, 2 and 3 and the **Solution** numbered 1,
/// "Alertas", for the first, and said that José's addresses the third; and José, who posted the
/// **Solution** numbered 2, "Mapa", for the first **Problem** too, and said that Ana's addresses
/// the second. Each checked a **Repository** and has a row in the log of statements.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn ana_and_jose_posted(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    for title in ["Falta alumbrado", "Sin agua", "Calle rota"] {
        with_problem(pool, &ana, NewProblem::titled(title).described("Así.")).await;
    }
    let alertas = NewSolution::named("Alertas").described("Así.");
    with_solution(pool, &ana, alertas, 1).await;
    check_repository_as(pool, &jose, 1, PROPOSED).await;
    post_solution_as(pool, &jose, 1, PROPOSED).await;
    check_repository_as(pool, &ana, 3, PROPOSED).await;
    for (member, problem, solution) in [(&ana, 3, 2), (&jose, 2, 1)] {
        let said = say_addresses_as(pool, member, problem, solution).await;
        let location = said.header(header::LOCATION);
        assert!(location.ends_with("?aviso=solucion-enlazada"), "{location}");
    }
    People { ana, jose }
}

/// What the read at `path` under the API answers the browser whose cookies are `cookie`.
async fn the_read_at(pool: &PgPool, path: &str, cookie: Option<&str>) -> Value {
    let read = read(pool, &format!("/api/v1/{path}"), cookie).await;
    assert_eq!(read.status, StatusCode::OK, "{path}");
    read.body
}

/// Whether the browser whose cookies are `cookie` is offered to undo that Ana's **Solution**
/// addresses the **Problem** numbered 2.
async fn may_withdraw(pool: &PgPool, cookie: Option<&str>) -> Value {
    let list = the_read_at(pool, "problems/2/solutions", cookie).await;
    assert_eq!(list["solutions"].as_array().unwrap().len(), 1);
    assert_eq!(list["solutions"][0]["number"], 1);
    list["solutions"][0]["mayWithdraw"].clone()
}

/// How many rows name `member`: **Solutions**, statements, checks of **Repositories** and rows of
/// the log of statements.
async fn rows_naming(pool: &PgPool, member: &LoggedIn) -> (i64, i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM solutions WHERE posted_by = $1),
                (SELECT count(*) FROM solution_addresses_problem WHERE said_by = $1),
                (SELECT count(*) FROM repository_checks WHERE member_id = $1),
                (SELECT count(*) FROM address_statements WHERE member_id = $1)",
    )
    .bind(member.member.id().as_uuid())
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_stays_as_it_was_with_nobody_as_its_poster(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    let mut page = the_read_at(&pool, "solutions/2", None).await;
    let mut listed = the_read_at(&pool, "problems/1/solutions", None).await;
    assert_eq!(page["postedBy"]["username"], "José");
    assert_eq!(page["problemCount"], 2);
    assert_eq!(listed["solutions"][1]["postedBy"]["username"], "José");

    leave_by_the_form(&pool, &people.jose).await;

    page["postedBy"] = Value::Null;
    listed["solutions"][1]["postedBy"] = Value::Null;
    assert_eq!(the_read_at(&pool, "solutions/2", None).await, page);
    assert_eq!(
        the_read_at(&pool, "problems/1/solutions", None).await,
        listed
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_row_names_who_left_and_those_of_another_member_stay(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    assert_eq!(rows_naming(&pool, &people.jose).await, (1, 2, 1, 1));
    assert_eq!(rows_naming(&pool, &people.ana).await, (1, 2, 1, 1));

    leave_by_the_form(&pool, &people.jose).await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
    assert_eq!(rows_naming(&pool, &people.ana).await, (1, 2, 1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_they_said_stands_and_no_member_may_undo_it(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    assert_eq!(may_withdraw(&pool, Some(&people.jose.cookie)).await, true);

    leave_by_the_form(&pool, &people.jose).await;

    // Ana posted both the Solution and the Problem; José is back through the same address.
    let pepe = come_back(&pool, &people.jose.email, "pepe").await;
    assert_eq!(may_withdraw(&pool, None).await, false);
    for cookie in [&people.ana.cookie, &pepe] {
        assert_eq!(may_withdraw(&pool, Some(cookie)).await, false);
        let undone = press(
            &pool,
            "/api/v1/problems/2/solutions/1/withdraw",
            "",
            Some(cookie),
        )
        .await;
        assert_sent_to(&undone, NOT_THEIRS);
    }
    assert_eq!(may_withdraw(&pool, None).await, false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_who_comes_back_is_not_the_poster_and_neither_edits_nor_removes_it(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    let before = the_read_at(&pool, "solutions/2", Some(&people.jose.cookie)).await;
    assert_eq!(before["postedByMe"], true);
    leave_by_the_form(&pool, &people.jose).await;
    let nobodys = the_read_at(&pool, "solutions/2", None).await;

    let pepe = come_back(&pool, &people.jose.email, "pepe").await;

    assert_eq!(nobodys["postedByMe"], json!(false));
    let mut pepes = the_read_at(&pool, "solutions/2", Some(&pepe)).await;
    // As any Member, and nobody logged out, he is told whether he may say it addresses another.
    let addressing = pepes["addressing"].take();
    assert_eq!(addressing, json!({ "refusal": null, "wait": null }));
    assert_eq!(pepes, nobodys);
    let edited = press(&pool, "/api/v1/solutions/2/edit", PROPOSED, Some(&pepe)).await;
    let removed = press(&pool, "/api/v1/solutions/2/remove", "", Some(&pepe)).await;
    assert_sent_to(&edited, "/soluciones/2");
    assert_sent_to(&removed, "/soluciones/2");
    assert_eq!(the_read_at(&pool, "solutions/2", None).await, nobodys);
}

// Every write that takes several statements takes them in one order, so that a leave and a removal
// that meet over the same ones wait for each other and Postgres ends neither as a deadlock.

/// Runs `write`, which takes the three statements stored, while another transaction holds the
/// first of them in the order of their key, and asserts that it waits for that one before it
/// holds either of the others.
async fn assert_takes_statements_in_order(pool: &PgPool, write: impl Future<Output = ()>) {
    let mut holder = pool.begin().await.unwrap();
    sqlx::query(
        "SELECT FROM solution_addresses_problem ORDER BY solution_id, problem_id LIMIT 1
         FOR UPDATE",
    )
    .execute(&mut *holder)
    .await
    .unwrap();
    let ((), free) = tokio::join!(write, async {
        until_a_statement_waits(pool).await;
        let free = unlocked(pool, "solution_addresses_problem").await;
        holder.rollback().await.unwrap();
        free
    });
    assert_eq!(free, 2);
}

/// Ana, who posted three **Problems** and three **Solutions**, and José, who said that the
/// **Solution** addresses the **Problem** of each of `statements`, by number, stored in that
/// order: the only statements there are, and none in the log.
async fn jose_said(pool: &PgPool, statements: [(i64, i64); 3]) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    for name in ["Uno", "Dos", "Tres"] {
        with_problem(pool, &ana, NewProblem::titled(name).described("Así.")).await;
        let solution = NewSolution::named(name).described("Así.");
        with_solution_addressing_no_problem(pool, &ana, solution).await;
    }
    for (solution, problem) in statements {
        said_unlogged(pool, &jose, solution, problem, OffsetDateTime::now_utc()).await;
    }
    People { ana, jose }
}

/// Runs `write` while another transaction holds the one **Vote** on a **Solution** stored, and
/// asserts that it waits for the Vote before it holds any of the three statements.
async fn assert_takes_the_vote_before_the_statements(
    pool: &PgPool,
    write: impl Future<Output = ()>,
) {
    let mut holder = pool.begin().await.unwrap();
    sqlx::query("SELECT FROM solution_votes FOR UPDATE")
        .execute(&mut *holder)
        .await
        .unwrap();
    let ((), free) = tokio::join!(write, async {
        until_a_statement_waits(pool).await;
        let free = unlocked(pool, "solution_addresses_problem").await;
        holder.rollback().await.unwrap();
        free
    });
    assert_eq!(free, 3);
    assert_eq!(count(pool, "solution_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_takes_the_votes_on_solutions_before_the_statements(pool: PgPool) {
    let people = jose_said(&pool, [(1, 1), (1, 2), (1, 3)]).await;
    vote_on_solution_as(&pool, &people.jose, 1, "").await;

    let leave = leave_by_the_form(&pool, &people.jose);
    assert_takes_the_vote_before_the_statements(&pool, leave).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_solution_takes_its_votes_before_its_statements(pool: PgPool) {
    let people = jose_said(&pool, [(1, 1), (1, 2), (1, 3)]).await;
    vote_on_solution_as(&pool, &people.jose, 1, "").await;

    assert_takes_the_vote_before_the_statements(&pool, async {
        let removed = remove_solution_as(&pool, &people.ana, 1).await;
        assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    })
    .await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_takes_the_statements_in_the_order_of_their_key(pool: PgPool) {
    let people = jose_said(&pool, [(3, 1), (1, 2), (1, 1)]).await;

    assert_takes_statements_in_order(&pool, leave_by_the_form(&pool, &people.jose)).await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_solution_takes_its_statements_in_the_order_of_their_key(pool: PgPool) {
    let people = jose_said(&pool, [(1, 3), (1, 2), (1, 1)]).await;

    assert_takes_statements_in_order(&pool, async {
        let removed = remove_solution_as(&pool, &people.ana, 1).await;
        assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    })
    .await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_problem_takes_its_statements_in_the_order_of_their_key(pool: PgPool) {
    let people = jose_said(&pool, [(3, 1), (2, 1), (1, 1)]).await;

    assert_takes_statements_in_order(&pool, async {
        let removed = remove_problem_as(&pool, &people.ana, 1).await;
        assert_sent_to(&removed, "/?aviso=problema-eliminado");
    })
    .await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
}

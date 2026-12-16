//! What **Leaving the site** does to **Solutions** (ADR 0017), on a freshly migrated Postgres per
//! test with the sample **Repositories** in the hosts' place: the ones a **Member** posted stay,
//! posted by nobody, and so does what they said a **Solution** addresses, which nobody may undo
//! any more, not even them once they come back as a new **Member**.
//!
//! The tables are read only for what shows nowhere else: that no row names who left, and the order
//! in which a leave and a removal lock the statements. The leave itself is in `leave.rs`, with how
//! it is applied again after a restore.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, pending_login, send,
    session_cookie_from, until_a_statement_waits,
};

/// The form of both steps of proposing a sample **Repository** (CONTRIBUTING.md) new to the site.
const PROPOSED: &str = "repository=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura\
                        &name=Mapa&description=Muestra.";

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
        sqlx::query("INSERT INTO problems (title, description, posted_by) VALUES ($1, 'Así.', $2)")
            .bind(title)
            .bind(ana.member.id().as_uuid())
            .execute(pool)
            .await
            .unwrap();
    }
    a_solution_by(pool, &ana, "Alertas").await;
    said(pool, &ana, 1, 1).await;
    for step in ["problems/1/solutions/check", "problems/1/solutions"] {
        press(pool, &jose.cookie, step, PROPOSED).await;
    }
    press(pool, &ana.cookie, "problems/3/solutions/check", PROPOSED).await;
    for (member, path) in [
        (&ana, "problems/3/solutions/2/address"),
        (&jose, "problems/2/solutions/1/address"),
    ] {
        let said = press(pool, &member.cookie, path, "").await;
        let location = said.header(header::LOCATION);
        assert!(location.ends_with("?aviso=solucion-enlazada"), "{location}");
    }
    People { ana, jose }
}

/// Stores the next **Solution**, posted by `poster` and said to address nothing yet.
async fn a_solution_by(pool: &PgPool, poster: &LoggedIn, name: &str) {
    sqlx::query(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', count(*) + 1, 'otra/' || $1, $1, 'Así.', $2, now(), now()
         FROM solutions",
    )
    .bind(name)
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

/// Stores that `member` said that the **Solution** numbered `solution` addresses the **Problem**
/// numbered `problem`, and logs nothing.
async fn said(pool: &PgPool, member: &LoggedIn, solution: i64, problem: i64) {
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1, now()
         FROM solutions, problems WHERE solutions.number = $2 AND problems.number = $3",
    )
    .bind(member.member.id().as_uuid())
    .bind(solution)
    .bind(problem)
    .execute(pool)
    .await
    .unwrap();
}

/// The browser whose cookies are `cookie` posts the form `body` to `path` under the API.
async fn press(pool: &PgPool, cookie: &str, path: &str, body: &'static str) -> TestResponse {
    let request = from_the_site(Method::POST, &format!("/api/v1/{path}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, cookie)
        .body(Body::from(body))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member` presses "Sí, dejar el sitio".
async fn leave(pool: &PgPool, member: &LoggedIn) {
    let left = press(pool, &member.cookie, "me/leave", "").await;
    assert_sent_to(&left, "/?aviso=despedida");
}

/// `member`, who left, becomes the **Member** "pepe" through the same address, and is answered
/// the cookie of their new session.
async fn come_back(pool: &PgPool, member: &LoggedIn) -> String {
    let pending = pending_login(pool, &member.email).await;
    let form = "username=pepe&is_15_or_older=on&accepts_privacy_notice=on";
    let back = press(pool, &pending, "members", form).await;
    assert_sent_to(&back, "/?aviso=bienvenida");
    session_cookie_from(&back)
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// What the read at `path` under the API answers the browser whose cookies are `cookie`.
async fn read(pool: &PgPool, path: &str, cookie: Option<&str>) -> Value {
    let read = send(pool, Method::GET, &format!("/api/v1/{path}"), cookie).await;
    assert_eq!(read.status, StatusCode::OK, "{path}");
    read.body
}

/// Whether the browser whose cookies are `cookie` is offered to undo that Ana's **Solution**
/// addresses the **Problem** numbered 2.
async fn may_withdraw(pool: &PgPool, cookie: Option<&str>) -> Value {
    let list = read(pool, "problems/2/solutions", cookie).await;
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
    let mut page = read(&pool, "solutions/2", None).await;
    let mut listed = read(&pool, "problems/1/solutions", None).await;
    assert_eq!(page["postedBy"]["username"], "José");
    assert_eq!(page["problemCount"], 2);
    assert_eq!(listed["solutions"][1]["postedBy"]["username"], "José");

    leave(&pool, &people.jose).await;

    page["postedBy"] = Value::Null;
    listed["solutions"][1]["postedBy"] = Value::Null;
    assert_eq!(read(&pool, "solutions/2", None).await, page);
    assert_eq!(read(&pool, "problems/1/solutions", None).await, listed);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_row_names_who_left_and_those_of_another_member_stay(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    assert_eq!(rows_naming(&pool, &people.jose).await, (1, 2, 1, 1));
    assert_eq!(rows_naming(&pool, &people.ana).await, (1, 2, 1, 1));

    leave(&pool, &people.jose).await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
    assert_eq!(rows_naming(&pool, &people.ana).await, (1, 2, 1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_they_said_stands_and_no_member_may_undo_it(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    assert_eq!(may_withdraw(&pool, Some(&people.jose.cookie)).await, true);

    leave(&pool, &people.jose).await;

    // Ana posted both the Solution and the Problem; José is back through the same address.
    let pepe = come_back(&pool, &people.jose).await;
    assert_eq!(may_withdraw(&pool, None).await, false);
    for cookie in [&people.ana.cookie, &pepe] {
        assert_eq!(may_withdraw(&pool, Some(cookie)).await, false);
        let undone = press(&pool, cookie, "problems/2/solutions/1/withdraw", "").await;
        assert_sent_to(&undone, NOT_THEIRS);
    }
    assert_eq!(may_withdraw(&pool, None).await, false);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_who_comes_back_is_not_the_poster_and_neither_edits_nor_removes_it(pool: PgPool) {
    let people = ana_and_jose_posted(&pool).await;
    let before = read(&pool, "solutions/2", Some(&people.jose.cookie)).await;
    assert_eq!(before["postedByMe"], true);
    leave(&pool, &people.jose).await;
    let nobodys = read(&pool, "solutions/2", None).await;

    let pepe = come_back(&pool, &people.jose).await;

    assert_eq!(nobodys["postedByMe"], json!(false));
    assert_eq!(read(&pool, "solutions/2", Some(&pepe)).await, nobodys);
    let edited = press(&pool, &pepe, "solutions/2/edit", PROPOSED).await;
    let removed = press(&pool, &pepe, "solutions/2/remove", "").await;
    assert_sent_to(&edited, "/soluciones/2");
    assert_sent_to(&removed, "/soluciones/2");
    assert_eq!(read(&pool, "solutions/2", None).await, nobodys);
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
        let free = sqlx::query("SELECT FROM solution_addresses_problem FOR UPDATE SKIP LOCKED")
            .fetch_all(pool)
            .await
            .unwrap();
        holder.rollback().await.unwrap();
        free.len()
    });
    assert_eq!(free, 2);
}

/// Ana, who posted three **Problems** and three **Solutions**, and José, who said that the
/// **Solution** addresses the **Problem** of each of `statements`, by number, stored in that
/// order.
async fn jose_said(pool: &PgPool, statements: [(i64, i64); 3]) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    for name in ["Uno", "Dos", "Tres"] {
        sqlx::query("INSERT INTO problems (title, description, posted_by) VALUES ($1, 'Así.', $2)")
            .bind(name)
            .bind(ana.member.id().as_uuid())
            .execute(pool)
            .await
            .unwrap();
        a_solution_by(pool, &ana, name).await;
    }
    for (solution, problem) in statements {
        said(pool, &jose, solution, problem).await;
    }
    People { ana, jose }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_takes_the_statements_in_the_order_of_their_key(pool: PgPool) {
    let people = jose_said(&pool, [(3, 1), (1, 2), (1, 1)]).await;

    assert_takes_statements_in_order(&pool, leave(&pool, &people.jose)).await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_solution_takes_its_statements_in_the_order_of_their_key(pool: PgPool) {
    let people = jose_said(&pool, [(1, 3), (1, 2), (1, 1)]).await;

    assert_takes_statements_in_order(&pool, async {
        let removed = press(&pool, &people.ana.cookie, "solutions/1/remove", "").await;
        assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    })
    .await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_problem_takes_its_statements_in_the_order_of_their_key(pool: PgPool) {
    let people = jose_said(&pool, [(3, 1), (2, 1), (1, 1)]).await;

    assert_takes_statements_in_order(&pool, async {
        let removed = press(&pool, &people.ana.cookie, "problems/1/remove", "").await;
        assert_sent_to(&removed, "/?aviso=problema-eliminado");
    })
    .await;

    assert_eq!(rows_naming(&pool, &people.jose).await, (0, 0, 0, 0));
}

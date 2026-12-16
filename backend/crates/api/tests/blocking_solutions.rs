//! What a block does to **Solutions** (ADR 0020), on a freshly migrated Postgres per test with the
//! sample **Repositories** in the hosts' place: what a **Blocked** **Member** may no longer do with
//! one and what they still may, and what `backend member block`, called as the `backend` binary
//! calls it, hides with `--hide-posts` and leaves without it.
//!
//! The block itself, and what it does to **Problems**, is in `blocking.rs`; what the command logs
//! is in `blocking_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MemberCommandError, MemberToBlock, block_by_username, unblock_by_username};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::members::application::PostsHidden;
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, send};

/// The page of the **Problem** numbered 1.
const PROBLEM_PAGE: &str = "/problemas/1-falta-alumbrado";

/// The form of both steps of proposing a sample **Repository** (CONTRIBUTING.md) new to the site.
const PROPOSED: &str = "repository=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura\
                        &name=Mapa&description=Muestra.";

/// Ana, who posted the **Problems** numbered 1 and 2 and the **Solution** numbered 1, "Alertas",
/// for the first; and José, who posted the **Problem** numbered 3 and the **Solutions** numbered
/// 2 and 3, "Cortes" and "Rutas", for the first **Problem** too, and said that Ana's addresses the
/// second. All of it long ago.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn ana_and_jose_posted(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    for (poster, title) in [
        (&ana, "Falta alumbrado"),
        (&ana, "Sin agua"),
        (&jose, "Calle rota"),
    ] {
        sqlx::query(
            "INSERT INTO problems (title, description, posted_by, created_at)
             VALUES ($1, 'Así.', $2, now() - interval '9 days')",
        )
        .bind(title)
        .bind(poster.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
    }
    for (number, poster, name) in [
        (1, &ana, "Alertas"),
        (2, &jose, "Cortes"),
        (3, &jose, "Rutas"),
    ] {
        sqlx::query(
            "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                    created_at, updated_at)
             VALUES ('github.com', $1, 'otra/' || $2, $2, 'Así.', $3,
                     now() - interval '9 days', now() - interval '9 days')",
        )
        .bind(number)
        .bind(name)
        .bind(poster.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
        said(pool, poster, number, 1).await;
    }
    said(pool, &jose, 1, 2).await;
    People { ana, jose }
}

/// Stores that `member` said long ago that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`.
async fn said(pool: &PgPool, member: &LoggedIn, solution: i64, problem: i64) {
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1,
                now() - interval '9 days' + solutions.number * interval '1 minute'
         FROM solutions, problems WHERE solutions.number = $2 AND problems.number = $3",
    )
    .bind(member.member.id().as_uuid())
    .bind(solution)
    .bind(problem)
    .execute(pool)
    .await
    .unwrap();
}

/// What `backend member block --username jose --reason spam [--hide-posts]` runs; answers how
/// many **Problems** and how many **Solutions** it hid, when it was asked to.
async fn block_jose(
    pool: &PgPool,
    hide_posts: bool,
) -> Result<Option<PostsHidden>, MemberCommandError> {
    let mut member = MemberToBlock::read("jose", "spam", None).unwrap();
    if hide_posts {
        member = member.hiding_posts();
    }
    block_by_username(pool, &common::block_list_key(), &member).await
}

/// `member` posts the form `body` to `path` under the API.
async fn press(pool: &PgPool, member: &LoggedIn, path: &str, body: &'static str) -> TestResponse {
    let request = from_the_site(Method::POST, &format!("/api/v1/{path}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The numbers of the **Solutions** the **Problem** numbered `problem` lists for `reader`.
async fn listed(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> Vec<i64> {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    let cookie = reader.map(|reader| reader.cookie.as_str());
    let list = send(pool, Method::GET, &uri, cookie).await;
    assert_eq!(list.status, StatusCode::OK);
    let solutions = list.body["solutions"].as_array().unwrap().iter();
    solutions
        .map(|solution| solution["number"].as_i64().unwrap())
        .collect()
}

/// Every row a write about a **Solution** could store or change.
async fn stored(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT to_jsonb(solutions) FROM solutions
         UNION ALL SELECT to_jsonb(said) FROM solution_addresses_problem AS said
         UNION ALL SELECT to_jsonb(logged) FROM address_statements AS logged
         UNION ALL SELECT to_jsonb(checks) FROM repository_checks AS checks
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// What a post records of a hide: its number, when, why and the note.
type Hide = (i64, Option<OffsetDateTime>, Option<String>, Option<String>);

/// What each **Problem**, then each **Solution**, records of a hide.
async fn hides(pool: &PgPool) -> [Vec<Hide>; 2] {
    let problems = sqlx::query_as(
        "SELECT number, hidden_at, hidden_reason, hidden_note FROM problems ORDER BY number",
    );
    let solutions = sqlx::query_as(
        "SELECT number, hidden_at, hidden_reason, hidden_note FROM solutions ORDER BY number",
    );
    [
        problems.fetch_all(pool).await.unwrap(),
        solutions.fetch_all(pool).await.unwrap(),
    ]
}

/// The numbers of the posts `hides` says are **Hidden**.
fn hidden(hides: &[Hide]) -> Vec<i64> {
    let hidden = hides.iter().filter(|hide| hide.1.is_some());
    hidden.map(|hide| hide.0).collect()
}

async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement).execute(pool).await.unwrap();
}

// What a Blocked Member may do.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_refused_at_each_of_the_four_writes_and_nothing_is_stored(
    pool: PgPool,
) {
    let People { jose, .. } = ana_and_jose_posted(&pool).await;
    // Checked before the block, so that only the block stands between them and posting.
    let checked = press(&pool, &jose, "problems/1/solutions/check", PROPOSED).await;
    assert!(checked.header(header::LOCATION).contains("/proponer?"));
    assert_eq!(block_jose(&pool, false).await, Ok(None));
    let before = stored(&pool).await;
    let at_the_block = format!("{PROBLEM_PAGE}?error=bloqueado#proponer");

    for (path, form, sent_to) in [
        ("problems/1/solutions/check", PROPOSED, &*at_the_block),
        ("problems/1/solutions", PROPOSED, &at_the_block),
        (
            "problems/3/solutions/1/address",
            "",
            "/problemas/3-calle-rota?error=bloqueado#proponer",
        ),
        (
            "solutions/2/edit",
            "name=Otro&description=Otra.",
            "/soluciones/2-cortes/editar?error=bloqueado",
        ),
    ] {
        let refused = press(&pool, &jose, path, form).await;

        assert_sent_to(&refused, sent_to);
        assert_eq!(stored(&pool).await, before, "{path}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_undoes_their_statement_and_removes_their_solution_hidden_or_not(
    pool: PgPool,
) {
    let People { jose, .. } = ana_and_jose_posted(&pool).await;
    block_jose(&pool, false).await.unwrap();

    let undone = press(&pool, &jose, "problems/2/solutions/1/withdraw", "").await;
    let removed = press(&pool, &jose, "solutions/2/remove", "").await;

    assert_sent_to(&undone, "/problemas/2-sin-agua?aviso=solucion-desenlazada");
    assert_eq!(listed(&pool, 2, None).await, Vec::<i64>::new());
    assert_sent_to(&removed, "/?aviso=solucion-eliminada");
    assert_eq!(listed(&pool, 1, None).await, [1, 3]);

    block_jose(&pool, true).await.unwrap();
    let removed_while_hidden = press(&pool, &jose, "solutions/3/remove", "").await;

    assert_sent_to(&removed_while_hidden, "/?aviso=solucion-eliminada");
    let [_, solutions] = hides(&pool).await;
    assert_eq!(solutions, [(1, None, None, None)]);
}

// What the command hides.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_the_posts_hides_every_post_of_either_kind_and_says_how_many_of_each(pool: PgPool) {
    let People { ana, .. } = ana_and_jose_posted(&pool).await;

    let blocked = block_jose(&pool, true).await;

    assert_eq!(
        blocked,
        Ok(Some(PostsHidden {
            problems: 1,
            solutions: 2
        }))
    );
    let [problems, solutions] = hides(&pool).await;
    assert_eq!(hidden(&problems), [3]);
    assert_eq!(hidden(&solutions), [2, 3]);
    let hidden_at = problems[2].1;
    for (number, at, reason, note) in &solutions[1..] {
        assert_eq!(*at, hidden_at, "{number}");
        assert_eq!(reason.as_deref(), Some("spam"), "{number}");
        assert_eq!(*note, None, "{number}");
    }
    for reader in [None, Some(&ana)] {
        assert_eq!(listed(&pool, 1, reader).await, [1]);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_the_member_said_of_other_peoples_solutions_is_still_there(pool: PgPool) {
    ana_and_jose_posted(&pool).await;

    block_jose(&pool, true).await.unwrap();

    assert_eq!(listed(&pool, 2, None).await, [1]);
    let statements: i64 = sqlx::query_scalar("SELECT count(*) FROM solution_addresses_problem")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(statements, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_already_hidden_keeps_its_own_hide_and_is_not_counted(pool: PgPool) {
    ana_and_jose_posted(&pool).await;
    run(
        &pool,
        "UPDATE solutions SET hidden_at = '2026-01-05T10:00:00Z', hidden_reason = 'personal-data',
                              hidden_note = 'Names a neighbour' WHERE number = 2",
    )
    .await;
    let [_, before] = hides(&pool).await;

    let blocked = block_jose(&pool, true).await;

    assert_eq!(
        blocked,
        Ok(Some(PostsHidden {
            problems: 1,
            solutions: 1
        }))
    );
    let [_, after] = hides(&pool).await;
    assert_eq!(after[1], before[1]);
    assert_eq!(hidden(&after), [2, 3]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_hide_posts_their_solutions_stay_visible(pool: PgPool) {
    ana_and_jose_posted(&pool).await;

    let blocked = block_jose(&pool, false).await;

    assert_eq!(blocked, Ok(None));
    assert_eq!(listed(&pool, 1, None).await, [1, 2, 3]);
    let page = send(&pool, Method::GET, "/api/v1/solutions/2", None).await;
    assert_eq!(page.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_failure_while_hiding_the_solutions_hides_no_post_and_blocks_nobody(pool: PgPool) {
    ana_and_jose_posted(&pool).await;
    // The Solutions are the last write of the transaction, so their failing proves the block and
    // the Problems' hide are rolled back with it.
    run(
        &pool,
        "CREATE FUNCTION refuse_a_hide() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN RAISE EXCEPTION 'refused'; END $$",
    )
    .await;
    run(
        &pool,
        "CREATE TRIGGER refuse_a_hide BEFORE UPDATE OF hidden_at ON solutions
         FOR EACH ROW EXECUTE FUNCTION refuse_a_hide()",
    )
    .await;

    let blocked = block_jose(&pool, true).await;

    assert_eq!(blocked, Err(MemberCommandError::Failed));
    for hides in hides(&pool).await {
        assert_eq!(hidden(&hides), Vec::<i64>::new());
    }
    let unblocked = unblock_by_username(&pool, &common::block_list_key(), "jose").await;
    assert_eq!(unblocked, Err(MemberCommandError::NotBlocked));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unblocking_shows_no_solution_the_block_hid(pool: PgPool) {
    ana_and_jose_posted(&pool).await;
    block_jose(&pool, true).await.unwrap();

    unblock_by_username(&pool, &common::block_list_key(), "jose")
        .await
        .unwrap();

    assert_eq!(listed(&pool, 1, None).await, [1]);
}

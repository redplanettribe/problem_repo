//! What a maintainer does to a **Solution** for good, on a freshly migrated Postgres per test,
//! through the functions the `backend solution` commands call: `remove`, which erases any one;
//! `removals` and `reapply-removals`, so that the restore of a database backup brings none back
//! (ADR 0017, ADR 0022); and `stop-addressing`, which deletes one statement that a **Solution**
//! addresses a **Problem**. Hiding one is in `hiding_solutions.rs`.
//!
//! The tables are read only for what shows nowhere else: the record of a removal, and the order
//! in which a removal and a leave lock their rows. The restore copies the rows of the tables a
//! removal touches, and the number sequence, as `removals_after_a_restore.rs` does.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    AddressingToStop, MemoryStore, ProblemToRemove, ReapplyRemovalsError,
    ReapplySolutionRemovalsError, RemovalsReapplied, SolutionCommandError, SolutionToHide,
    SolutionToRemove, StoreAdapter, UnreadableSolutionCommand, hide_solution_by_number,
    list_removals, list_solution_removals, problem_removals_since, reapply_removals,
    reapply_solution_removals, remove_problem_by_number, remove_solution_by_number,
    solution_removals_since, stop_addressing,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, from_the_site, logged_in_member, send, until_a_statement_waits,
};

/// The day a list is asked from in the tests that apply it again: before any removal.
const LONG_AGO: &str = "2000-01-01";

/// Ana, who posted the **Problems** numbered 1 to 3, and José, who posted the **Solutions**
/// numbered 1 to 3 and said that each addresses the first **Problem**; Ana said that the first
/// Solution addresses the second Problem too.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn three_of_each(pool: &PgPool) -> People {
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
    for _ in 1..=3 {
        let number = next_solution(pool, &jose).await;
        said(pool, &jose, number, 1).await;
    }
    said(pool, &ana, 1, 2).await;
    People { ana, jose }
}

/// Stores the next **Solution**, posted by `poster`, and answers its number.
async fn next_solution(pool: &PgPool, poster: &LoggedIn) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO solutions (host, host_repository_id, path, name, description, posted_by,
                                created_at, updated_at)
         SELECT 'github.com', coalesce(max(host_repository_id), 0) + 1, 'minka-ec/mapa', 'Mapa',
                'Muestra.', $1, now(), now()
         FROM solutions
         RETURNING number",
    )
    .bind(poster.member.id().as_uuid())
    .fetch_one(pool)
    .await
    .unwrap()
}

/// Stores that `member` said that the **Solution** numbered `solution` addresses the **Problem**
/// numbered `problem`.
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

async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement).execute(pool).await.unwrap();
}

/// `member` presses the button that posts to `path` under the API, and is sent to `location`.
async fn press(pool: &PgPool, member: &LoggedIn, path: &str, location: &str) {
    let request = from_the_site(Method::POST, &format!("/api/v1/{path}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::empty())
        .unwrap();
    let response = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// The poster presses "Sí, eliminar" on the **Solution** numbered `number`.
async fn poster_removes(pool: &PgPool, poster: &LoggedIn, number: i64) {
    let path = format!("solutions/{number}/remove");
    press(pool, poster, &path, "/?aviso=solucion-eliminada").await;
}

async fn leave(pool: &PgPool, member: &LoggedIn) {
    press(pool, member, "me/leave", "/?aviso=despedida").await;
}

/// What `backend solution remove --number <number> --reason <reason>` runs.
async fn remove(pool: &PgPool, number: i64, reason: &str) -> Result<(), SolutionCommandError> {
    let solution = SolutionToRemove::read(&number.to_string(), reason).unwrap();
    remove_solution_by_number(pool, &solution).await
}

/// What `backend solution stop-addressing --number <number> --problem <problem>` runs.
async fn stop(pool: &PgPool, number: i64, problem: i64) -> Result<(), SolutionCommandError> {
    let addressing = AddressingToStop::read(&number.to_string(), &problem.to_string()).unwrap();
    stop_addressing(pool, &addressing).await
}

/// What `backend solution hide --number <number> --reason spam --note <a note>` runs.
async fn hide(pool: &PgPool, number: i64) {
    let solution = SolutionToHide::read(&number.to_string(), "spam", Some("Vende algo")).unwrap();
    hide_solution_by_number(pool, &solution).await.unwrap();
}

/// What `backend solution removals --since <since>` prints.
async fn removals(pool: &PgPool, since: &str) -> String {
    list_solution_removals(pool, solution_removals_since(since).unwrap())
        .await
        .unwrap()
}

/// What `backend solution reapply-removals` does with `list` on its standard input: how many
/// were listed, and how many **Solutions** were erased again.
async fn reapply(pool: &PgPool, list: &str) -> (usize, usize) {
    let RemovalsReapplied {
        listed,
        removed_again,
    } = reapply_solution_removals(pool, list).await.unwrap();
    (listed, removed_again)
}

/// What `backend problem remove --number <number> --reason other` runs.
async fn remove_the_problem(pool: &PgPool, number: i64) {
    let problem = ProblemToRemove::read(&number.to_string(), "other").unwrap();
    let store = StoreAdapter::Memory(MemoryStore::default());
    remove_problem_by_number(pool, &store, &problem)
        .await
        .unwrap();
}

/// The numbers of the `posts` that the read at `path` under the API answers a stranger.
async fn read(pool: &PgPool, path: &str, posts: &str) -> Vec<i64> {
    let read = send(pool, Method::GET, &format!("/api/v1/{path}"), None).await;
    assert_eq!(read.status, StatusCode::OK, "{path}");
    let posts = read.body[posts].as_array().unwrap();
    posts
        .iter()
        .map(|post| post["number"].as_i64().unwrap())
        .collect()
}

/// The numbers of the **Problems** the **Solution** numbered `number` says it addresses.
async fn addressed_by(pool: &PgPool, number: i64) -> Vec<i64> {
    read(pool, &format!("solutions/{number}"), "problems").await
}

/// The numbers of the **Solutions** the **Problem** numbered `number` lists.
async fn solutions_of(pool: &PgPool, number: i64) -> Vec<i64> {
    read(pool, &format!("problems/{number}/solutions"), "solutions").await
}

async fn status_of(pool: &PgPool, number: i64) -> StatusCode {
    let uri = format!("/api/v1/solutions/{number}");
    send(pool, Method::GET, &uri, None).await.status
}

/// The record of the **Removed** **Solution** numbered `number`, as a JSON object of its
/// columns.
async fn record(pool: &PgPool, number: i64) -> Value {
    sqlx::query_scalar(
        "SELECT to_jsonb(removed_posts) FROM removed_posts
         WHERE kind = 'solution' AND number = $1",
    )
    .bind(number)
    .fetch_one(pool)
    .await
    .unwrap()
}

// Removing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_maintainer_removes_a_solution_with_its_statements_and_reports_and_the_others_stay(
    pool: PgPool,
) {
    three_of_each(&pool).await;
    run(
        &pool,
        "INSERT INTO reports (solution_id, reason, text, received_at)
         SELECT id, 'spam', 'Vende', now() FROM solutions",
    )
    .await;

    assert_eq!(remove(&pool, 1, "spam").await, Ok(()));

    assert_eq!(status_of(&pool, 1).await, StatusCode::NOT_FOUND);
    assert_eq!(solutions_of(&pool, 1).await, [2, 3]);
    assert_eq!(solutions_of(&pool, 2).await, Vec::<i64>::new());
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM reports")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(reports, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_leaves_the_record_the_posters_removal_leaves_with_the_reason(pool: PgPool) {
    let people = three_of_each(&pool).await;
    // One moment for all, so that the records differ only in what the remover decides.
    run(&pool, "UPDATE solutions SET created_at = now()").await;

    poster_removes(&pool, &people.jose, 1).await;
    remove(&pool, 2, "personal-data").await.unwrap();

    let mut by_the_poster = record(&pool, 1).await;
    let mut by_a_maintainer = record(&pool, 2).await;
    assert_eq!(by_a_maintainer["removed_reason"], "personal-data");
    assert_eq!(
        by_a_maintainer["posted_by"],
        json!(people.jose.member.id().as_uuid())
    );
    for record in [&mut by_the_poster, &mut by_a_maintainer] {
        assert!(record["removed_at"].is_string());
        for differs in ["number", "removed_at", "removed_reason"] {
            record[differs] = Value::Null;
        }
    }
    assert_eq!(by_a_maintainer, by_the_poster);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_by_nobody_and_a_hidden_one_are_removed_too(pool: PgPool) {
    let people = three_of_each(&pool).await;
    hide(&pool, 2).await;
    leave(&pool, &people.jose).await;

    for number in [1, 2] {
        assert_eq!(remove(&pool, number, "other").await, Ok(()));
        assert_eq!(record(&pool, number).await["posted_by"], Value::Null);
    }

    assert_eq!(record(&pool, 1).await["hidden_at"], Value::Null);
    let hidden = record(&pool, 2).await;
    assert!(hidden["hidden_at"].is_string());
    assert_eq!(hidden["hidden_reason"], "spam");
    assert_eq!(solutions_of(&pool, 1).await, [3]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_solution_has_and_one_already_removed_are_told_apart(pool: PgPool) {
    three_of_each(&pool).await;
    // A Problem was Removed with a number no Solution ever had.
    run(
        &pool,
        "INSERT INTO removed_posts (kind, number, posted_at, removed_at)
         VALUES ('problem', 9, now(), now())",
    )
    .await;
    remove(&pool, 1, "spam").await.unwrap();
    let recorded = record(&pool, 1).await;

    assert_eq!(
        remove(&pool, 1, "other").await,
        Err(SolutionCommandError::AlreadyRemoved(1))
    );
    assert_eq!(
        remove(&pool, 9, "other").await,
        Err(SolutionCommandError::NoSolution(9))
    );
    assert_eq!(record(&pool, 1).await, recorded);
}

#[test]
fn a_removal_names_what_it_cannot_read() {
    assert_eq!(
        SolutionToRemove::read("01", "spam"),
        Err(UnreadableSolutionCommand::NotANumber("01".to_owned()))
    );
    assert_eq!(
        SolutionToRemove::read("1", "abuse"),
        Err(UnreadableSolutionCommand::UnknownReasonToRemove(
            "abuse".to_owned()
        ))
    );
}

/// Runs `write`, which removes the **Solution** numbered 1, while its poster's row is held, as
/// their leaving the site holds it first, and asserts that it waits for that row before it holds
/// the Solution, which the leave takes next.
async fn assert_takes_the_poster_first(
    pool: &PgPool,
    poster: &LoggedIn,
    write: impl Future<Output = ()>,
) {
    let mut leaving = pool.begin().await.unwrap();
    sqlx::query("SELECT FROM members WHERE id = $1 FOR UPDATE")
        .bind(poster.member.id().as_uuid())
        .execute(&mut *leaving)
        .await
        .unwrap();
    let ((), free) = tokio::join!(write, async {
        until_a_statement_waits(pool).await;
        let free = sqlx::query("SELECT FROM solutions WHERE number = 1 FOR UPDATE SKIP LOCKED")
            .fetch_all(pool)
            .await
            .unwrap();
        leaving.rollback().await.unwrap();
        free.len()
    });
    assert_eq!(free, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_and_its_posters_leave_at_once_never_wait_for_each_other(pool: PgPool) {
    let people = three_of_each(&pool).await;

    assert_takes_the_poster_first(&pool, &people.jose, async {
        remove(&pool, 1, "spam").await.unwrap();
    })
    .await;

    assert_eq!(status_of(&pool, 1).await, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_applied_again_and_its_posters_leave_never_wait_for_each_other(pool: PgPool) {
    let people = three_of_each(&pool).await;

    assert_takes_the_poster_first(&pool, &people.jose, async {
        let list = "solution 1 2026-12-02T11:30:00Z\n";
        assert_eq!(reapply(&pool, list).await, (1, 1));
    })
    .await;
}

// The list of removals, and applying it again to a restored backup.

/// The tables a removal touches, in an order in which a restore can fill them.
const TABLES: [&str; 5] = [
    "problems",
    "solutions",
    "solution_addresses_problem",
    "reports",
    "removed_posts",
];

/// Every row of each of [`TABLES`], each table as one JSON array in a fixed order.
async fn rows(pool: &PgPool) -> Vec<String> {
    let mut rows = Vec::new();
    for table in TABLES {
        let sql = format!(
            "SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)), '[]')::text
             FROM {table} t"
        );
        let held = sqlx::query_scalar(sqlx::AssertSqlSafe(sql));
        rows.push(held.fetch_one(pool).await.unwrap());
    }
    rows
}

/// A backup of the database: its [`rows`] and where the **Solutions'** number sequence stood.
struct Backup {
    rows: Vec<String>,
    sequence: (i64, bool),
}

async fn back_up(pool: &PgPool) -> Backup {
    let sequence = sqlx::query_as("SELECT last_value, is_called FROM solutions_number_seq");
    Backup {
        rows: rows(pool).await,
        sequence: sequence.fetch_one(pool).await.unwrap(),
    }
}

async fn restore(pool: &PgPool, backup: &Backup) {
    for table in TABLES.iter().rev() {
        let sql = format!("DELETE FROM {table}");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(pool)
            .await
            .unwrap();
    }
    for (table, rows) in TABLES.iter().zip(&backup.rows) {
        common::restore_rows(pool, table, rows).await;
    }
    sqlx::query("SELECT setval('solutions_number_seq', $1, $2)")
        .bind(backup.sequence.0)
        .bind(backup.sequence.1)
        .execute(pool)
        .await
        .unwrap();
}

/// Moves when the post of `kind` numbered `number` was removed to `removed_at`.
async fn removed_at(pool: &PgPool, kind: &str, number: i64, removed_at: &str) {
    sqlx::query(
        "UPDATE removed_posts SET removed_at = $3::timestamptz WHERE kind = $1 AND number = $2",
    )
    .bind(kind)
    .bind(number)
    .bind(removed_at)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_kinds_list_holds_its_own_removals_since_the_date(pool: PgPool) {
    let people = three_of_each(&pool).await;
    poster_removes(&pool, &people.jose, 1).await;
    remove(&pool, 2, "spam").await.unwrap();
    remove(&pool, 3, "other").await.unwrap();
    remove_the_problem(&pool, 1).await;
    removed_at(&pool, "solution", 1, "2026-12-01 10:00:00Z").await;
    removed_at(&pool, "solution", 2, "2026-12-02 11:30:00.25Z").await;
    removed_at(&pool, "solution", 3, "2026-11-30 23:59:59Z").await;
    removed_at(&pool, "problem", 1, "2026-12-03 09:00:00Z").await;

    assert_eq!(
        removals(&pool, "2026-12-01").await,
        "solution 1 2026-12-01T10:00:00Z\nsolution 2 2026-12-02T11:30:00.25Z spam\n"
    );
    let since = problem_removals_since("2026-12-01").unwrap();
    assert_eq!(
        list_removals(&pool, since).await.unwrap(),
        "1 2026-12-03T09:00:00Z other\n"
    );
    assert_eq!(removals(&pool, "2026-12-03").await, "");
    assert!(solution_removals_since("01/12/2026").is_err());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reapplying_the_list_to_a_restored_backup_leaves_the_database_as_the_removals_did(
    pool: PgPool,
) {
    let people = three_of_each(&pool).await;
    run(
        &pool,
        "INSERT INTO reports (solution_id, reason, text, received_at)
         SELECT id, 'spam', 'Vende', now() FROM solutions",
    )
    .await;
    hide(&pool, 2).await;
    let backup = back_up(&pool).await;
    poster_removes(&pool, &people.jose, 1).await;
    remove(&pool, 2, "personal-data").await.unwrap();
    let after_the_removals = rows(&pool).await;
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;
    assert_eq!(status_of(&pool, 1).await, StatusCode::OK);

    assert_eq!(reapply(&pool, &saved).await, (2, 2));
    assert_eq!(rows(&pool).await, after_the_removals);
    assert_eq!(status_of(&pool, 3).await, StatusCode::OK);

    assert_eq!(reapply(&pool, &saved).await, (2, 0));
    assert_eq!(rows(&pool).await, after_the_removals);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_the_backup_never_held_stays_taken_and_those_of_problems_do_not_move(
    pool: PgPool,
) {
    let people = three_of_each(&pool).await;
    let backup = back_up(&pool).await;
    for _ in 4..=6 {
        next_solution(&pool, &people.jose).await;
    }
    remove(&pool, 6, "spam").await.unwrap();
    let saved = removals(&pool, LONG_AGO).await;
    restore(&pool, &backup).await;

    assert_eq!(reapply(&pool, &saved).await, (1, 0));

    assert_eq!(next_solution(&pool, &people.jose).await, 7);
    let problem: i64 = sqlx::query_scalar(
        "INSERT INTO problems (title, description) VALUES ('Otro', 'Así.') RETURNING number",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(problem, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn neither_command_reads_the_others_list_and_nothing_changes(pool: PgPool) {
    three_of_each(&pool).await;
    let before = rows(&pool).await;
    let problems = "1 2026-12-01T10:00:00Z\n2 2026-12-02T11:30:00Z spam\n";
    let solutions = "solution 1 2026-12-01T10:00:00Z\nsolution 2 2026-12-02T11:30:00Z spam\n";

    assert!(matches!(
        reapply_solution_removals(&pool, problems).await,
        Err(ReapplySolutionRemovalsError::UnreadableLine(1))
    ));
    assert!(matches!(
        reapply_removals(&pool, solutions).await,
        Err(ReapplyRemovalsError::UnreadableLine(1))
    ));
    assert_eq!(rows(&pool).await, before);

    // Each is applied by its own, the Problems' as the release before this one wrote it.
    let reapplied = reapply_removals(&pool, problems).await.unwrap();
    assert_eq!((reapplied.listed, reapplied.removed_again), (2, 2));
    assert_eq!(addressed_by(&pool, 1).await, Vec::<i64>::new());
    assert_eq!(reapply(&pool, solutions).await, (2, 2));
    assert_eq!(status_of(&pool, 3).await, StatusCode::OK);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_list_with_a_line_that_cannot_be_read_changes_nothing(pool: PgPool) {
    three_of_each(&pool).await;
    let before = rows(&pool).await;

    for unreadable in [
        "solution",
        "solution 1",
        "solution 1 yesterday",
        "solution 01 2026-12-02T11:30:00Z",
        "solution 1 2026-12-02T11:30:00Z spamming",
        "solution 1 2026-12-02T11:30:00Z spam again",
        "problem 1 2026-12-02T11:30:00Z",
    ] {
        let list = format!("solution 2 2026-12-02T11:30:00Z\n\n{unreadable}\n");
        let refused = reapply_solution_removals(&pool, &list).await;

        assert!(
            matches!(
                refused,
                Err(ReapplySolutionRemovalsError::UnreadableLine(3))
            ),
            "{unreadable:?}: {refused:?}"
        );
    }
    assert_eq!(rows(&pool).await, before);
    assert_eq!(reapply(&pool, "\n").await, (0, 0));
}

// Taking a pairing apart.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_statement_is_taken_apart_a_departed_members_and_the_last_one_included(pool: PgPool) {
    let people = three_of_each(&pool).await;
    leave(&pool, &people.ana).await;
    assert_eq!(addressed_by(&pool, 1).await, [1, 2]);

    assert_eq!(stop(&pool, 1, 2).await, Ok(()));
    assert_eq!(addressed_by(&pool, 1).await, [1]);
    assert_eq!(solutions_of(&pool, 2).await, Vec::<i64>::new());

    assert_eq!(stop(&pool, 1, 1).await, Ok(()));
    let solution = send(&pool, Method::GET, "/api/v1/solutions/1", None).await;
    assert_eq!(solution.status, StatusCode::OK);
    assert_eq!(solution.body["problems"], json!([]));
    assert_eq!(solution.body["problemCount"], 0);
    assert_eq!(solutions_of(&pool, 1).await, [2, 3]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn it_reaches_a_hidden_solution_and_a_hidden_problem(pool: PgPool) {
    three_of_each(&pool).await;
    hide(&pool, 1).await;
    common::hide_the_first(&pool).await;

    assert_eq!(stop(&pool, 1, 1).await, Ok(()));

    run(
        &pool,
        "UPDATE solutions SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL",
    )
    .await;
    run(
        &pool,
        "UPDATE problems SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL",
    )
    .await;
    assert_eq!(addressed_by(&pool, 1).await, [2]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_pairing_that_does_not_exist_is_refused_and_nothing_changes(pool: PgPool) {
    three_of_each(&pool).await;
    let before = rows(&pool).await;

    for problem in [3, 9] {
        let solution = 1;
        assert_eq!(
            stop(&pool, solution, problem).await,
            Err(SolutionCommandError::DoesNotAddress { solution, problem })
        );
    }
    assert_eq!(
        stop(&pool, 9, 1).await,
        Err(SolutionCommandError::NoSolution(9))
    );
    assert_eq!(rows(&pool).await, before);
}

#[test]
fn stopping_names_the_number_it_cannot_read() {
    assert_eq!(
        AddressingToStop::read("01", "2"),
        Err(UnreadableSolutionCommand::NotANumber("01".to_owned()))
    );
    assert_eq!(
        AddressingToStop::read("1", "dos"),
        Err(UnreadableSolutionCommand::NotAProblemsNumber(
            "dos".to_owned()
        ))
    );
}

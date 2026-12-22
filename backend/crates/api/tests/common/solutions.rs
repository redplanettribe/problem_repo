//! **Solutions**, the statements that one addresses a **Problem** and the checks of
//! **Repositories**: arranging each; and posting, editing and removing a Solution, and saying or
//! withdrawing that it addresses a Problem, as a **Member**; and reading the second step of
//! proposing one.
//!
//! What a Member posts, says or checks is stored by the adapter production stores it with. SQL
//! is left only for the rows no adapter stores, each behind a function named for what it is.

use api::{PgRepositoryCheckRepository, PgSolutionRepository};
use axum::http::StatusCode;
use domain::problems::{CategoryChoice, NewTagCap, OTHER_CATEGORY, Tag, Tags};
use domain::solutions::application::{
    self, Addressing, CheckBeginning, NewAddressStatement, NewRepositoryCheck, PublicRepository,
    RepositoryCheckRepository, SolutionContent, SolutionPosting, SolutionRepository, Withdrawal,
};
use domain::solutions::{RepositoryAddress, RepositoryHost, SolutionText, WhereToUse};
use serde_json::Value;
use sqlx::{PgExecutor, PgPool};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::problems::{NO_TAG_CREATION_COUNTS, caps_refusing_nothing};
use super::{LoggedIn, OnTheSite, TestResponse, percent_encoded, press, read};

/// `member` gives a **Repository** on the page of the **Problem** numbered `problem`, the first
/// step of posting a **Solution**, with `body` as the form writes it (`repository=...`, and the
/// rest of the form when the browser kept it).
pub async fn check_repository_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/check");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` reads the second step of proposing `repository` for the **Problem** numbered
/// `problem`, whatever the read answers.
pub async fn proposal_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    repository: &str,
) -> TestResponse {
    let uri = format!(
        "/api/v1/problems/{problem}/solutions/proposal?repository={}",
        percent_encoded(repository)
    );
    read(on, &uri, Some(&member.cookie)).await
}

/// What [`proposal_as`] shows `member`, which must be found.
pub async fn proposal_shown_to(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    repository: &str,
) -> Value {
    let read = proposal_as(on, member, problem, repository).await;
    assert_eq!(read.status, StatusCode::OK, "{repository}: {}", read.body);
    read.body
}

/// `member` posts the **Solution** in `body`, the second step's form as the browser writes it,
/// for the **Problem** numbered `problem`.
pub async fn post_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` gives a **Repository** on the page that starts from it, on no **Problem's** page, with
/// `body` as the form writes it.
pub async fn check_standalone_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    body: &str,
) -> TestResponse {
    press(on, "/api/v1/solutions/check", body, Some(&member.cookie)).await
}

/// `member` reads what the form that starts from `repository` shows, whatever the read answers.
pub async fn standalone_proposal_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    repository: &str,
) -> TestResponse {
    let uri = format!(
        "/api/v1/solutions/proposal?repository={}",
        percent_encoded(repository)
    );
    read(on, &uri, Some(&member.cookie)).await
}

/// `member` posts the **Solution** in `body`, the form that starts from the **Repository** as the
/// browser writes it, which names the **Problem** itself.
pub async fn post_standalone_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    body: &str,
) -> TestResponse {
    press(on, "/api/v1/solutions", body, Some(&member.cookie)).await
}

/// `member` saves the edit form of the **Solution** numbered `number` with `body`, as the
/// browser writes it.
pub async fn edit_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/edit");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses "Sí, eliminar" on the **Solution** numbered `number`.
pub async fn remove_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/remove");
    press(on, &uri, "", Some(&member.cookie)).await
}

/// `member` presses the **Vote** pill of the **Solution** numbered `number`, with `body` as the
/// form writes it, such as `desde=lista` from the list or nothing from its page.
pub async fn vote_on_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/vote");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses the pill again to withdraw their **Vote** on the **Solution** numbered
/// `number`, with `body` as [`vote_on_solution_as`] takes it.
pub async fn withdraw_vote_on_solution_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{number}/vote/withdraw");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` says through the site that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`.
pub async fn say_addresses_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    solution: i64,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/{solution}/address");
    press(on, &uri, "", Some(&member.cookie)).await
}

/// `member` says on the page of the **Solution** numbered `solution` that it addresses the
/// **Problem** `body` names, as the browser writes its block's form.
pub async fn say_addresses_another_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    solution: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/solutions/{solution}/address");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` undoes through the site that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`.
pub async fn withdraw_addresses_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    problem: i64,
    solution: i64,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{problem}/solutions/{solution}/withdraw");
    press(on, &uri, "", Some(&member.cookie)).await
}

// Arranging Solutions.

/// A **Solution** a test arranges: its **Repository**, what its **Member** typed, the
/// **Categories** it is filed under, its **Tags** and when it was posted. In a Repository of its
/// own on GitHub with no licence, with a description of its own, nowhere to use it, filed under the
/// catch-all **Category**, with no Tag and posted just now unless the test says otherwise, so a
/// test states only what differs.
#[derive(Debug, Clone)]
pub struct NewSolution {
    id: Uuid,
    host: RepositoryHost,
    host_repository_id: Option<i64>,
    path: Option<String>,
    licence: Option<String>,
    name: String,
    description: String,
    where_to_use: Option<String>,
    categories: Vec<String>,
    tags: Vec<String>,
    posted_at: OffsetDateTime,
}

impl NewSolution {
    /// A **Solution** named `name`.
    pub fn named(name: &str) -> Self {
        Self {
            id: Uuid::now_v7(),
            host: RepositoryHost::GitHub,
            host_repository_id: None,
            path: None,
            licence: None,
            name: name.to_owned(),
            description: "Sirve a los vecinos.".to_owned(),
            where_to_use: None,
            categories: vec![OTHER_CATEGORY.to_owned()],
            tags: Vec::new(),
            posted_at: OffsetDateTime::now_utc(),
        }
    }

    /// Stored under `id`, for a test about the order of ids.
    pub const fn with_id(mut self, id: Uuid) -> Self {
        self.id = id;
        self
    }

    /// Described as `description`.
    pub fn described(mut self, description: &str) -> Self {
        description.clone_into(&mut self.description);
        self
    }

    /// Used at the address `where_to_use`.
    pub fn used_at(mut self, where_to_use: &str) -> Self {
        self.where_to_use = Some(where_to_use.to_owned());
        self
    }

    /// Filed under the **Categories** of `slugs` in place of the catch-all one. Under none, as the
    /// release before Categories posted one, only its row can be stored.
    pub fn under(mut self, slugs: &[&str]) -> Self {
        self.categories = slugs.iter().map(|&slug| slug.to_owned()).collect();
        self
    }

    /// Carrying `tags`, each as a **Member** types it.
    pub fn tagged(mut self, tags: &[&str]) -> Self {
        self.tags = tags.iter().map(|&tag| tag.to_owned()).collect();
        self
    }

    /// In the very **Repository** `host` numbers `host_repository_id`, at `path`.
    pub fn in_repository(
        mut self,
        host: RepositoryHost,
        host_repository_id: i64,
        path: &str,
    ) -> Self {
        self.host = host;
        self.host_repository_id = Some(host_repository_id);
        self.at_path(path)
    }

    /// In a **Repository** of its own whose path is `path`.
    pub fn at_path(mut self, path: &str) -> Self {
        self.path = Some(path.to_owned());
        self
    }

    /// In a **Repository** under the licence `licence`, an SPDX id.
    pub fn licensed(mut self, licence: &str) -> Self {
        self.licence = Some(licence.to_owned());
        self
    }

    /// Posted `ago` before now.
    pub fn posted_ago(mut self, ago: Duration) -> Self {
        self.posted_at = OffsetDateTime::now_utc() - ago;
        self
    }

    /// Posted at the moment `at`.
    pub const fn posted_at(mut self, at: OffsetDateTime) -> Self {
        self.posted_at = at;
        self
    }

    /// The **Repository** as its host would have answered. The host's own id for it, when the
    /// test chose none, is the random part of the **Solution's**, so no two share one.
    fn repository(&self) -> PublicRepository {
        let host_repository_id = self.host_repository_id.unwrap_or_else(|| {
            let (_, random) = self.id.as_u64_pair();
            i64::try_from(random & (u64::MAX >> 2)).unwrap()
        });
        PublicRepository {
            host: self.host,
            host_repository_id,
            path: self
                .path
                .clone()
                .unwrap_or_else(|| format!("otra/{host_repository_id}")),
            licence: self.licence.clone(),
        }
    }

    /// The text, cleaned and held to its rules as posting holds what a **Member** typed.
    fn text(&self) -> SolutionText {
        SolutionText::new(&self.name, &self.description, self.where_to_use.as_deref())
            .unwrap_or_else(|error| panic!("{:?} is no Solution: {error}", self.name))
    }
}

/// Posts `solution` as posted by `poster` for the **Problem** numbered `problem`, which they say
/// it addresses at that moment, through the adapter production posts with, and answers its
/// number. The caps in force refuse nothing, so a test fills one without meeting it; what the
/// adapter refuses besides, such as a **Hidden** Problem or a **Repository** that is a
/// **Solution** already, fails the test.
pub async fn with_solution(
    pool: &PgPool,
    poster: &LoggedIn,
    solution: NewSolution,
    problem: i64,
) -> i64 {
    let solutions = PgSolutionRepository::new(pool);
    let known = solutions.category_slugs().await.unwrap();
    let categories = CategoryChoice::new(&solution.categories, &known)
        .unwrap_or_else(|error| panic!("{:?} is no choice: {error}", solution.categories));
    let tags = Tags::new(solution.tags.iter().map(|typed| Tag::new(typed).unwrap())).unwrap();
    let new = application::NewSolution {
        id: solution.id,
        repository: solution.repository(),
        content: SolutionContent {
            text: solution.text(),
            categories,
            tags,
        },
        posted_by: poster.member.id(),
        posted_at: solution.posted_at,
    };
    let posting = solutions
        .post(
            &new,
            problem,
            &caps_refusing_nothing(solution.posted_at),
            &NewTagCap::at(NO_TAG_CREATION_COUNTS),
        )
        .await
        .unwrap();
    match posting {
        SolutionPosting::Posted { number, .. } => number,
        refused => panic!("{:?} was not posted: {refused:?}", solution.name),
    }
}

/// Posts `count` copies of `solution`, each in a **Repository** of its own, as posted by
/// `poster` for the **Problem** numbered `problem`, as [`with_solution`] does, the newest last,
/// and answers their numbers. One put [`NewSolution::in_repository`] has no copies, since no two
/// **Solutions** share a Repository.
pub async fn with_solutions(
    pool: &PgPool,
    poster: &LoggedIn,
    count: usize,
    solution: &NewSolution,
    problem: i64,
) -> Vec<i64> {
    let mut numbers = Vec::with_capacity(count);
    for _ in 0..count {
        let copy = solution.clone().with_id(Uuid::now_v7());
        numbers.push(with_solution(pool, poster, copy, problem).await);
    }
    numbers
}

/// Stores `solution` posted by `poster` and addressing no **Problem**, as the removal of the
/// ones it addressed leaves it, without any removed: posting always names one. Answers its
/// number.
pub async fn with_solution_addressing_no_problem(
    pool: &PgPool,
    poster: &LoggedIn,
    solution: NewSolution,
) -> i64 {
    let row = SolutionRow {
        posted_by: Some(poster),
        ..SolutionRow::of(solution)
    };
    insert_solution_row(pool, &row).await
}

/// Stores `solution` posted by nobody, as a **Member** leaving the site leaves it, without
/// anyone leaving: a state no adapter stores. It addresses no **Problem** until
/// [`said_by_nobody`] or [`said`] stores that it does. Answers its number.
pub async fn with_solution_by_nobody(pool: &PgPool, solution: NewSolution) -> i64 {
    insert_solution_row(pool, &SolutionRow::of(solution)).await
}

/// Stores `count` copies of `solution` posted by nobody, each in a **Repository** of its own, as
/// [`with_solution_by_nobody`] does, the newest last.
pub async fn with_solutions_by_nobody(pool: &PgPool, count: usize, solution: &NewSolution) {
    for _ in 0..count {
        with_solution_by_nobody(pool, solution.clone().with_id(Uuid::now_v7())).await;
    }
}

/// A **Solution's** row as a test writes it, its text held to the rules posting holds it to,
/// filed under its **Categories** with their names in its searched words, carrying no **Tag**
/// and addressing no **Problem**: for a test whose read shows one row posting would not store, such
/// as a chosen number or a last change apart from the posting, or that holds a post under way in a
/// transaction of its own.
pub struct SolutionRow<'a> {
    pub solution: NewSolution,
    /// The next one when `None`.
    pub number: Option<i64>,
    /// Nobody when `None`.
    pub posted_by: Option<&'a LoggedIn>,
    /// When it was posted when `None`.
    pub updated_at: Option<OffsetDateTime>,
}

impl SolutionRow<'_> {
    /// The row of `solution`, posted by nobody, with the next number and never changed since.
    pub const fn of(solution: NewSolution) -> Self {
        Self {
            solution,
            number: None,
            posted_by: None,
            updated_at: None,
        }
    }
}

/// Inserts `row` on `executor`, a pool or a transaction, and answers its number.
pub async fn insert_solution_row(executor: impl PgExecutor<'_>, row: &SolutionRow<'_>) -> i64 {
    let solution = &row.solution;
    assert!(
        solution.tags.is_empty(),
        "only posting puts Tags on a Solution"
    );
    let repository = solution.repository();
    let text = solution.text();
    sqlx::query_scalar(
        "WITH stored AS (
             INSERT INTO solutions (id, number, host, host_repository_id, path, licence, name,
                                    description, where_to_use, posted_by, created_at, updated_at,
                                    classification)
             VALUES ($1, coalesce($2, nextval('solutions_number_seq')), $3, $4, $5, $6, $7, $8,
                     $9, $10, $11, $12,
                     (SELECT coalesce(string_agg(categories.name, ' ' ORDER BY position), '')
                      FROM categories WHERE slug = ANY($13)))
             RETURNING number
         ), filed AS (
             INSERT INTO solution_categories (solution_id, category_slug)
             SELECT $1, unnest($13::text[])
         )
         SELECT number FROM stored",
    )
    .bind(solution.id)
    .bind(row.number)
    .bind(repository.host.domain_name())
    .bind(repository.host_repository_id)
    .bind(repository.path)
    .bind(repository.licence)
    .bind(text.name())
    .bind(text.description())
    .bind(text.where_to_use().map(WhereToUse::as_str))
    .bind(row.posted_by.map(|poster| poster.member.id().as_uuid()))
    .bind(solution.posted_at)
    .bind(row.updated_at.unwrap_or(solution.posted_at))
    .bind(&solution.categories)
    .fetch_one(executor)
    .await
    .unwrap()
}

/// Sets the path of the **Repository** of the **Solution** numbered `number` to `path`, which
/// nothing changes once it is posted.
pub async fn set_solution_path(pool: &PgPool, number: i64, path: &str) {
    sqlx::query("UPDATE solutions SET path = $2 WHERE number = $1")
        .bind(number)
        .bind(path)
        .execute(pool)
        .await
        .unwrap();
}

/// Writes on `executor` a new `name` and **Where to use it** of the **Solution** numbered `number`
/// and its edit mark, and nothing else of an edit, for a test that holds one under way in a
/// transaction of its own: the adapter commits the one it makes.
pub async fn write_solution_edit(
    executor: impl PgExecutor<'_>,
    number: i64,
    name: &str,
    where_to_use: Option<&str>,
) {
    sqlx::query(
        "UPDATE solutions SET name = $2, where_to_use = $3, edited_at = now() WHERE number = $1",
    )
    .bind(number)
    .bind(name)
    .bind(where_to_use)
    .execute(executor)
    .await
    .unwrap();
}

/// Makes `member` the one the **Solution** numbered `number` was posted by, which posting never
/// changes.
pub async fn reassign_solution_to(pool: &PgPool, number: i64, member: &LoggedIn) {
    sqlx::query("UPDATE solutions SET posted_by = $2 WHERE number = $1")
        .bind(number)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// Leaves every **Solution** posted by nobody, as a **Member** leaving the site leaves theirs,
/// without anyone leaving.
pub async fn leave_solutions_posted_by_nobody(pool: &PgPool) {
    sqlx::query("UPDATE solutions SET posted_by = NULL")
        .execute(pool)
        .await
        .unwrap();
}

/// Leaves every **Solution** never edited, its edit mark cleared, whatever was done to it since
/// it was posted.
pub async fn leave_solutions_never_edited(pool: &PgPool) {
    sqlx::query("UPDATE solutions SET edited_at = NULL")
        .execute(pool)
        .await
        .unwrap();
}

/// Deletes the row of the **Solution** numbered `number` on `executor`, a pool or a
/// transaction, with the statements that it addresses a **Problem**, and leaves no record of a
/// removal. A test that needs the record writes it itself.
pub async fn delete_solution_row(executor: impl PgExecutor<'_>, number: i64) {
    sqlx::query("DELETE FROM solutions WHERE number = $1")
        .bind(number)
        .execute(executor)
        .await
        .unwrap();
}

/// Deletes the row of every **Solution**, as [`delete_solution_row`] deletes one.
pub async fn delete_solution_rows(pool: &PgPool) {
    sqlx::query("DELETE FROM solutions")
        .execute(pool)
        .await
        .unwrap();
}

// Arranging the statements that a Solution addresses a Problem, and their log.

/// Stores that `member` said at `said_at` that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`, through the adapter a **Member's** press goes through, which
/// logs it for the cap on statements too. The caps in force refuse nothing; a **Hidden** post or
/// a statement already made fails the test.
pub async fn said(
    pool: &PgPool,
    member: &LoggedIn,
    solution: i64,
    problem: i64,
    said_at: OffsetDateTime,
) {
    let statement = NewAddressStatement {
        solution,
        problem,
        said_by: member.member.id(),
        said_at,
    };
    let addressing = PgSolutionRepository::new(pool)
        .say_it_addresses(&statement, &caps_refusing_nothing(said_at))
        .await
        .unwrap();
    assert!(
        matches!(addressing, Addressing::Said),
        "that {solution} addresses {problem} was not said: {addressing:?}"
    );
}

/// Stores what [`said`] does and logs nothing, as once the hourly cleanup deleted the log's row:
/// for a test that counts the log, or the rows naming a **Member**.
pub async fn said_unlogged(
    pool: &PgPool,
    member: &LoggedIn,
    solution: i64,
    problem: i64,
    said_at: OffsetDateTime,
) {
    insert_statement(pool, Some(member), solution, problem, said_at).await;
}

/// Stores that somebody who left the site since said at `said_at` that the **Solution** numbered
/// `solution` addresses the **Problem** numbered `problem`, without anyone leaving.
pub async fn said_by_nobody(pool: &PgPool, solution: i64, problem: i64, said_at: OffsetDateTime) {
    insert_statement(pool, None, solution, problem, said_at).await;
}

/// Inserts the row of a statement by `said_by`, or by nobody, and no row of the log.
async fn insert_statement(
    pool: &PgPool,
    said_by: Option<&LoggedIn>,
    solution: i64,
    problem: i64,
    said_at: OffsetDateTime,
) {
    let stored = sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         SELECT solutions.id, problems.id, $1, $4
         FROM solutions, problems WHERE solutions.number = $2 AND problems.number = $3",
    )
    .bind(said_by.map(|member| member.member.id().as_uuid()))
    .bind(solution)
    .bind(problem)
    .bind(said_at)
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(stored.rows_affected(), 1, "no such Solution or Problem");
}

/// Deletes the statement of `member` that the **Solution** numbered `solution` addresses the
/// **Problem** numbered `problem`, through the adapter a **Member's** undo goes through, without
/// the Member asking. One they may not undo fails the test.
pub async fn without_statement(pool: &PgPool, member: &LoggedIn, solution: i64, problem: i64) {
    let withdrawal = PgSolutionRepository::new(pool)
        .withdraw_statement(member.member.id(), solution, problem)
        .await
        .unwrap();
    assert!(
        matches!(withdrawal, Withdrawal::Withdrawn),
        "that {solution} addresses {problem} was not withdrawn: {withdrawal:?}"
    );
}

/// Logs `count` statements `member` made `ago` before now, each withdrawn since: a log no
/// adapter writes by itself.
pub async fn with_logged_statements(pool: &PgPool, member: &LoggedIn, count: i32, ago: Duration) {
    sqlx::query(
        "INSERT INTO address_statements (member_id, said_at)
         SELECT $1, now() - $2 FROM generate_series(1, $3)",
    )
    .bind(member.member.id().as_uuid())
    .bind(ago)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

// Arranging the checks of Repositories with their hosts.

/// Keeps `count` checks `member` asked a host for `ago` before now, each of which found no public
/// **Repository**, through the adapter that stores one before its host is asked. The caps in
/// force refuse nothing, so a test fills the limit of checks without meeting it.
pub async fn with_checks(pool: &PgPool, member: &LoggedIn, count: usize, ago: Duration) {
    let checked_at = OffsetDateTime::now_utc() - ago;
    let checks = PgRepositoryCheckRepository::new(pool);
    for _ in 0..count {
        let check = NewRepositoryCheck {
            id: Uuid::now_v7(),
            member_id: member.member.id(),
            address: RepositoryAddress::new("https://github.com/minka-ec/no-existe").unwrap(),
            checked_at,
        };
        let beginning = checks
            .begin(&check, &caps_refusing_nothing(checked_at))
            .await
            .unwrap();
        assert!(
            matches!(beginning, CheckBeginning::Begun),
            "the check was not stored: {beginning:?}"
        );
    }
}

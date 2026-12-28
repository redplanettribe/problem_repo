//! **Problems**: arranging one, filed under its **Categories** and carrying its **Tags**, and a
//! **Vote** on one; posting, editing, removing and voting on one as a **Member**; removing one as a
//! maintainer; and reading the first, or the **Tags** stored.
//!
//! A Problem and a Vote are stored by the adapters production stores them with, so an arranged
//! Problem is filed under a Category as posting files it. SQL that writes is left only for the
//! rows no adapter stores, each behind a function named for what it is.

use api::{
    PgProblemRepository, PgVoteRepository, ProblemCommandError, ProblemToRemove, StoreAdapter,
    remove_problem_by_number,
};
use axum::http::StatusCode;
use domain::problems::application::{Posting, ProblemRepository, VoteRepository, Voting};
use domain::problems::{
    CapsInForce, CategoryChoice, NewTagCap, OTHER_CATEGORY, PostingCaps, Problem, Tag, Tags,
};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, QueryBuilder};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{LoggedIn, OnTheSite, TestResponse, press, read};

/// `member`'s browser on the site posting the form at `/publicar` with `body`, as the browser
/// writes it.
pub async fn post_problem_as(on: &impl OnTheSite, member: &LoggedIn, body: &str) -> TestResponse {
    press(on, "/api/v1/problems", body, Some(&member.cookie)).await
}

/// `member`'s browser on the site saving the edit form of the **Problem** numbered `number`
/// with `body`, as the browser writes it.
pub async fn edit_problem_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/edit");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses "Sí, eliminar" on the **Problem** numbered `number`.
pub async fn remove_problem_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/remove");
    press(on, &uri, "", Some(&member.cookie)).await
}

/// What `backend problem remove --number <number> --reason <reason>` runs, with the store of the
/// site `on` is: how many **Votes** and **Reports** went with the **Problem**, or the command's
/// refusal.
pub async fn remove_problem(
    on: &impl OnTheSite,
    number: i64,
    reason: &str,
) -> Result<(u64, u64), ProblemCommandError> {
    let site = on.site();
    let problem = ProblemToRemove::read(&number.to_string(), reason).unwrap();
    remove_problem_by_number(&site.pool, &StoreAdapter::Memory(site.images), &problem)
        .await
        .map(|removed| (removed.votes, removed.reports))
}

/// The read of the **Problem** numbered 1, by whoever's `cookie` it is.
pub async fn read_the_first(on: &impl OnTheSite, cookie: Option<&str>) -> TestResponse {
    read(on, "/api/v1/problems/1", cookie).await
}

/// `member` presses the **Vote** pill of the **Problem** numbered `number`, with `body` as the
/// form writes it, such as `desde=lista` from the list or nothing from its page.
pub async fn vote_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/vote");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses the pill again to withdraw their **Vote** on the **Problem** numbered
/// `number`, with `body` as [`vote_as`] takes it.
pub async fn withdraw_vote_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/vote/withdraw");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// The **Problem** numbered `number` as `cookie`'s browser reads it, a **Member's** or nobody's,
/// which finds it.
pub async fn found_problem(on: &impl OnTheSite, number: i64, cookie: Option<&str>) -> Value {
    let response = read(on, &format!("/api/v1/problems/{number}"), cookie).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}

// Arranging Problems, their Categories and Tags, and Votes.

/// A **Problem** a test arranges: what its **Member** typed, the **Categories** it is filed
/// under, its **Tags** and when it was posted. Filed under the catch-all **Category**, with no
/// Tag, a description of its own and posted just now unless the test says otherwise, so a test
/// states only what differs.
#[derive(Debug, Clone)]
pub struct NewProblem {
    id: Uuid,
    title: String,
    description: String,
    place: Option<String>,
    categories: Vec<String>,
    tags: Vec<String>,
    posted_at: OffsetDateTime,
}

impl NewProblem {
    /// A **Problem** titled `title`.
    pub fn titled(title: &str) -> Self {
        Self {
            id: Uuid::now_v7(),
            title: title.to_owned(),
            description: "Lo cuenta un vecino.".to_owned(),
            place: None,
            categories: vec![OTHER_CATEGORY.to_owned()],
            tags: Vec::new(),
            posted_at: OffsetDateTime::now_utc(),
        }
    }

    /// Described as `description`.
    pub fn described(mut self, description: &str) -> Self {
        description.clone_into(&mut self.description);
        self
    }

    /// Occurring at the **Place** `place`, or at none: a literal or what a test's table holds.
    pub fn at_place<'p>(mut self, place: impl Into<Option<&'p str>>) -> Self {
        self.place = place.into().map(str::to_owned);
        self
    }

    /// Filed under the **Categories** of `slugs` in place of the catch-all one.
    pub fn under(mut self, slugs: &[&str]) -> Self {
        self.categories = slugs.iter().map(|&slug| slug.to_owned()).collect();
        self
    }

    /// Carrying `tags`, each as a **Member** types it.
    pub fn tagged(mut self, tags: &[&str]) -> Self {
        self.tags = tags.iter().map(|&tag| tag.to_owned()).collect();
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

    /// The id the **Problem** is stored under.
    pub const fn id(&self) -> Uuid {
        self.id
    }

    /// The **Problem** entity, cleaned and held to its rules as posting holds what a
    /// **Member** typed.
    fn entity(&self) -> Problem {
        Problem::new(
            self.id,
            &self.title,
            &self.description,
            self.place.as_deref(),
            self.posted_at,
        )
        .unwrap_or_else(|error| panic!("{:?} is no Problem: {error}", self.title))
    }
}

/// Posts `problem` as posted by `poster`, through the adapter production posts with, and
/// answers its number. The caps in force refuse nothing, so a test fills one without meeting
/// it; what the adapter refuses besides, such as the same Problem posted twice by one
/// **Member**, fails the test.
pub async fn with_problem(pool: &PgPool, poster: &LoggedIn, problem: NewProblem) -> i64 {
    let problems = PgProblemRepository::new(pool);
    let known = problems.category_slugs().await.unwrap();
    let categories = CategoryChoice::new(&problem.categories, &known)
        .unwrap_or_else(|error| panic!("{:?} is no choice: {error}", problem.categories));
    let tags = Tags::new(problem.tags.iter().map(|typed| Tag::new(typed).unwrap())).unwrap();
    let posting = problems
        .post(
            &problem.entity(),
            &categories,
            &tags,
            poster.member.id(),
            &caps_refusing_nothing(problem.posted_at),
            &NewTagCap::at(NO_TAG_CREATION_COUNTS),
        )
        .await
        .unwrap();
    match posting {
        Posting::Posted { number, .. } => number,
        refused => panic!("{:?} was not posted: {refused:?}", problem.title),
    }
}

/// Stores the next **Problem**, titled "Falta alumbrado en el parque" and posted by `poster` an
/// hour ago, for a test whose subject is its pictures and not the Problem, and answers its number.
pub async fn with_problem_an_hour_old(pool: &PgPool, poster: &LoggedIn) -> i64 {
    let problem = NewProblem::titled("Falta alumbrado en el parque")
        .described("Desde marzo no hay luz.")
        .posted_ago(Duration::hours(1));
    with_problem(pool, poster, problem).await
}

/// Posts `count` copies of `problem` as posted by `poster`, as [`with_problem`] does, the
/// newest last, and answers their numbers. Each copy's description ends with its place in the
/// count, `(1)` and on, since a **Member** cannot post the same **Problem** twice.
pub async fn with_problems(
    pool: &PgPool,
    poster: &LoggedIn,
    count: usize,
    problem: &NewProblem,
) -> Vec<i64> {
    let mut numbers = Vec::with_capacity(count);
    for place in 1..=count {
        let copy = NewProblem {
            id: Uuid::now_v7(),
            description: format!("{} ({place})", problem.description),
            ..problem.clone()
        };
        numbers.push(with_problem(pool, poster, copy).await);
    }
    numbers
}

/// The caps in force at `now` with every limit at its most, so they refuse nothing: what posting a
/// **Problem** or a **Solution**, a statement that one addresses the other, a check of a
/// **Repository**, an **Image**, an **Avatar** and a **Comment** take through their adapters, built from the
/// per-**Member** numbers, and none across the site.
pub(super) fn caps_refusing_nothing(now: OffsetDateTime) -> CapsInForce {
    PostingCaps::per_member(u32::MAX, u32::MAX, u32::MAX).in_force(now, now)
}

/// A moment after every arranged **Tag** was created, by days: the cap on new Tags at it counts
/// none of them, so it refuses nothing.
pub(super) const NO_TAG_CREATION_COUNTS: OffsetDateTime = datetime!(9999-12-31 00:00 UTC);

/// Stores `problem` posted by nobody, as a **Member** leaving the site leaves it, without
/// anyone leaving: a state no adapter stores. Filed under its **Categories** as posting files
/// it, with their names in its searched words; it carries no **Tag**. Answers its number.
pub async fn with_problem_by_nobody(pool: &PgPool, problem: NewProblem) -> i64 {
    assert!(
        !problem.categories.is_empty(),
        "a Problem under no Category is with_problem_under_no_category"
    );
    insert_row_by_nobody(pool, &problem).await
}

/// Stores `count` copies of `problem` posted by nobody, as [`with_problem_by_nobody`] does, the
/// newest last.
pub async fn with_problems_by_nobody(pool: &PgPool, count: usize, problem: &NewProblem) {
    for _ in 0..count {
        let copy = NewProblem {
            id: Uuid::now_v7(),
            ..problem.clone()
        };
        with_problem_by_nobody(pool, copy).await;
    }
}

/// Stores `problem` filed under no **Category**, as from before Categories existed, which
/// posting no longer does: posted by `poster` as [`with_problem`] posts it and then taken out of
/// its Categories, whichever `problem` names, or stored posted by nobody, carrying no **Tag**.
/// Answers its number.
pub async fn with_problem_under_no_category(
    pool: &PgPool,
    poster: Option<&LoggedIn>,
    problem: NewProblem,
) -> i64 {
    let Some(poster) = poster else {
        let problem = NewProblem {
            categories: Vec::new(),
            ..problem
        };
        return insert_row_by_nobody(pool, &problem).await;
    };
    let id = problem.id;
    let problem = NewProblem {
        categories: vec![OTHER_CATEGORY.to_owned()],
        ..problem
    };
    let number = with_problem(pool, poster, problem).await;
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("DELETE FROM problem_categories WHERE problem_id = $1")
        .bind(id)
        .execute(&mut *transaction)
        .await
        .unwrap();
    write_searched_words(&mut transaction, id).await;
    transaction.commit().await.unwrap();
    number
}

/// Stores `problem` as its row, posted by nobody and filed under its **Categories**, and
/// answers its number.
async fn insert_row_by_nobody(pool: &PgPool, problem: &NewProblem) -> i64 {
    assert!(
        problem.tags.is_empty(),
        "only posting puts Tags on a Problem"
    );
    let entity = problem.entity();
    let mut transaction = pool.begin().await.unwrap();
    let number = sqlx::query_scalar(
        "INSERT INTO problems (id, title, description, place, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)
         RETURNING number",
    )
    .bind(entity.id())
    .bind(entity.title())
    .bind(entity.description())
    .bind(entity.place())
    .bind(entity.created_at())
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO problem_categories (problem_id, category_slug)
         SELECT $1, unnest($2::text[])",
    )
    .bind(entity.id())
    .bind(&problem.categories)
    .execute(&mut *transaction)
    .await
    .unwrap();
    write_searched_words(&mut transaction, entity.id()).await;
    transaction.commit().await.unwrap();
    number
}

/// Writes the searched words of the **Problem** `id` from its **Categories** and **Tags**, as
/// posting writes them.
async fn write_searched_words(connection: &mut PgConnection, id: Uuid) {
    sqlx::query(
        "UPDATE problems
         SET classification = concat_ws(' ',
             (SELECT string_agg(name, ' ' ORDER BY position)
              FROM problem_categories JOIN categories ON slug = category_slug
              WHERE problem_id = $1),
             (SELECT string_agg(display, ' ' ORDER BY folded)
              FROM problem_tags JOIN tags ON id = tag_id
              WHERE problem_id = $1))
         WHERE id = $1",
    )
    .bind(id)
    .execute(connection)
    .await
    .unwrap();
}

/// A **Problem's** row exactly as a test writes it, posted by nobody and filed under no
/// **Category**, each column it leaves out at the schema's default: for a test whose subject is
/// the row the schema holds, or whose read shows one row posting would not store, such as a
/// blank description, a chosen id or number, or a last change apart from the posting.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProblemRow<'a> {
    pub id: Option<Uuid>,
    pub number: Option<i64>,
    pub title: &'a str,
    pub description: &'a str,
    pub created_at: Option<OffsetDateTime>,
    pub updated_at: Option<OffsetDateTime>,
}

/// Inserts exactly `row`, and answers what the schema said of it.
pub async fn insert_problem_row(pool: &PgPool, row: &ProblemRow<'_>) -> Result<(), sqlx::Error> {
    let mut statement = QueryBuilder::<Postgres>::new("INSERT INTO problems (title, description");
    for (column, given) in [
        (", id", row.id.is_some()),
        (", number", row.number.is_some()),
        (", created_at", row.created_at.is_some()),
        (", updated_at", row.updated_at.is_some()),
    ] {
        if given {
            statement.push(column);
        }
    }
    statement.push(") VALUES (");
    let mut values = statement.separated(", ");
    values.push_bind(row.title);
    values.push_bind(row.description);
    if let Some(id) = row.id {
        values.push_bind(id);
    }
    if let Some(number) = row.number {
        values.push_bind(number);
    }
    if let Some(created_at) = row.created_at {
        values.push_bind(created_at);
    }
    if let Some(updated_at) = row.updated_at {
        values.push_bind(updated_at);
    }
    statement.push(")");
    statement.build().execute(pool).await.map(drop)
}

/// Makes `member` the one the **Problem** numbered `number` was posted by, which posting never
/// changes.
pub async fn reassign_problem_to(pool: &PgPool, number: i64, member: &LoggedIn) {
    sqlx::query("UPDATE problems SET posted_by = $2 WHERE number = $1")
        .bind(number)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// Makes `member` the one every **Problem** was posted by.
pub async fn reassign_problems_to(pool: &PgPool, member: &LoggedIn) {
    sqlx::query("UPDATE problems SET posted_by = $1")
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// Leaves every **Problem** posted by nobody, as a **Member** leaving the site leaves theirs,
/// without anyone leaving.
pub async fn leave_problems_posted_by_nobody(pool: &PgPool) {
    sqlx::query("UPDATE problems SET posted_by = NULL")
        .execute(pool)
        .await
        .unwrap();
}

/// Leaves every **Problem** never edited, its edit mark cleared, whatever was done to it since
/// it was posted.
pub async fn leave_problems_never_edited(pool: &PgPool) {
    sqlx::query("UPDATE problems SET edited_at = NULL")
        .execute(pool)
        .await
        .unwrap();
}

/// Deletes the row of the **Problem** numbered `number` on `executor`, a pool or a
/// transaction, and nothing else: what a removal deletes, without the record it leaves, as in a
/// database the record never reached. A test that needs the record writes it itself.
pub async fn delete_problem_row(executor: impl PgExecutor<'_>, number: i64) {
    sqlx::query("DELETE FROM problems WHERE number = $1")
        .bind(number)
        .execute(executor)
        .await
        .unwrap();
}

/// Casts a **Vote** by `voter` on the **Problem** numbered `number` just now, through the
/// adapter a **Member's** pill casts with. A **Hidden** Problem takes none, and fails the test.
pub async fn with_vote(pool: &PgPool, voter: &LoggedIn, number: i64) {
    let voting = PgVoteRepository::new(pool)
        .cast(number, voter.member.id(), OffsetDateTime::now_utc())
        .await
        .unwrap();
    assert!(
        matches!(voting, Voting::Done(_)),
        "the Vote on {number} was not cast: {voting:?}"
    );
}

/// Deletes the **Vote** of `voter` on the **Problem** numbered `number`, through the adapter a
/// **Member's** withdraw goes through, without the Member asking.
pub async fn without_vote(pool: &PgPool, voter: &LoggedIn, number: i64) {
    PgVoteRepository::new(pool)
        .withdraw(number, voter.member.id())
        .await
        .unwrap();
}

/// Logs `count` **Tags** created by `member` `ago` before now, as earlier forms would have: a
/// backdated log no adapter writes.
pub async fn with_tags_created(pool: &PgPool, member: &LoggedIn, count: i32, ago: Duration) {
    sqlx::query(
        "INSERT INTO tag_creations (id, member_id, created_at)
         SELECT gen_random_uuid(), $1, now() - $2 FROM generate_series(1, $3)",
    )
    .bind(member.member.id().as_uuid())
    .bind(ago)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

/// Stores the **Tag** spelled `display`, folded as `folded`, carried by no **Problem**, as a
/// release rolled back to leaves one: a Problem's removal deletes its links and not the row.
pub async fn with_tag_no_problem_carries(pool: &PgPool, folded: &str, display: &str) {
    sqlx::query("INSERT INTO tags (id, folded, display) VALUES ($1, $2, $3)")
        .bind(Uuid::now_v7())
        .bind(folded)
        .bind(display)
        .execute(pool)
        .await
        .unwrap();
}

/// Every **Tag's** row, as its folded and display forms, by folded form.
pub async fn stored_tags(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as("SELECT folded, display FROM tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap()
}

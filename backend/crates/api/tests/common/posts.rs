//! What a test arranges the same way for a **Post** of either kind: a **Hidden** one, a hide
//! under way, and the record a **Removed** one leaves; showing one again; the reads of
//! what a hide and a removal leave stored; and the reads of the site that are the same for either
//! kind, or list the Posts of one kind that a Post of the other has.
//!
//! A Post is hidden by the maintainer's commands, and a record is stored by the adapter a removal
//! stores it with. SQL that writes is left only for what neither does, each behind a function
//! named for what it is, and for the writes of the tests whose subject is a rule the schema holds.

use api::{PostToHide, hide_post_by_number, store_removal, unhide_post_by_number};
use axum::body::Body;
use axum::http::{Method, StatusCode};
use domain::problems::{PostKind, PostNumber, RemovalRecord, Remover};
use domain::reports::ReportReason;
use serde_json::Value;
use sqlx::{Acquire, PgConnection, PgExecutor, PgPool, Postgres};
use time::{Duration, OffsetDateTime};

use super::{LoggedIn, NODE_PEER, OnTheSite, Outcome, TestResponse, count, from_the_site, read_as};

/// The table the **Posts** of `kind` are kept in.
pub(super) const fn table_of(kind: PostKind) -> &'static str {
    match kind {
        PostKind::Problem => "problems",
        PostKind::Solution => "solutions",
    }
}

// Hidden Posts.

/// What `hide --number <number> --reason <reason> [--note <note>]` of the kind's command runs.
async fn hide(pool: &PgPool, post: PostNumber, reason: &str, note: Option<&str>) {
    let to_hide = PostToHide::read(post.kind, &post.number.to_string(), reason, note).unwrap();
    hide_post_by_number(pool, &to_hide).await.unwrap();
}

/// Hides the **Problem** numbered `number` as `backend problem hide` does.
pub async fn hide_problem(pool: &PgPool, number: i64, reason: &str, note: Option<&str>) {
    hide(pool, PostNumber::problem(number), reason, note).await;
}

/// Hides the **Solution** numbered `number` as `backend solution hide` does.
pub async fn hide_solution(pool: &PgPool, number: i64, reason: &str, note: Option<&str>) {
    hide(pool, PostNumber::solution(number), reason, note).await;
}

/// What `backend problem hide --number 1 --reason personal-data` runs.
pub async fn hide_the_first(pool: &PgPool) {
    hide_problem(pool, 1, "personal-data", None).await;
}

/// Shows the **Problem** numbered `number` again as `backend problem unhide` does.
pub async fn unhide_problem(pool: &PgPool, number: i64) {
    let problem = PostNumber::problem(number);
    unhide_post_by_number(pool, problem).await.unwrap();
}

/// Shows the **Solution** numbered `number` again as `backend solution unhide` does.
pub async fn unhide_solution(pool: &PgPool, number: i64) {
    let solution = PostNumber::solution(number);
    unhide_post_by_number(pool, solution).await.unwrap();
}

/// Writes on `executor` that `post` is **Hidden** as spam, for a test that holds a hide under way
/// in a transaction of its own: the maintainer's command commits the one it makes.
pub async fn write_hide(executor: impl PgExecutor<'_>, post: PostNumber) {
    let table = table_of(post.kind);
    let sql =
        format!("UPDATE {table} SET hidden_at = now(), hidden_reason = 'spam' WHERE number = $1");
    let hidden = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(post.number)
        .execute(executor)
        .await
        .unwrap();
    assert_eq!(hidden.rows_affected(), 1, "no such post: {post:?}");
}

/// What a **Post** records of a hide: its number, when, why and the note.
pub type Hide = (i64, Option<OffsetDateTime>, Option<String>, Option<String>);

/// What each **Post** of `kind` records of a hide, **Hidden** or not, in order of number.
pub async fn hides(pool: &PgPool, kind: PostKind) -> Vec<Hide> {
    let table = table_of(kind);
    let sql = format!(
        "SELECT number, hidden_at, hidden_reason, hidden_note FROM {table} ORDER BY number"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await
        .unwrap()
}

/// What `post` records of a hide: when, why and the note, each `None` when it is not **Hidden**.
pub async fn hide_of(
    pool: &PgPool,
    post: PostNumber,
) -> (Option<OffsetDateTime>, Option<String>, Option<String>) {
    let table = table_of(post.kind);
    let sql =
        format!("SELECT hidden_at, hidden_reason, hidden_note FROM {table} WHERE number = $1");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(post.number)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Locks the row of `post` on `transaction`, as its removal does, so that a test decides when what
/// waits for it goes on.
pub async fn lock_post(transaction: &mut PgConnection, post: PostNumber) {
    let table = table_of(post.kind);
    let sql = format!("SELECT FROM {table} WHERE number = $1 FOR UPDATE");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(post.number)
        .execute(transaction)
        .await
        .unwrap();
}

/// Makes the database refuse every hide of a **Post** of `kind` from now on, for a test about what
/// a write that fails halfway leaves.
pub async fn refuse_hides(pool: &PgPool, kind: PostKind) {
    refuse_hides_in(pool, table_of(kind)).await;
}

/// Makes the database refuse every hide written to `table` from now on.
pub(super) async fn refuse_hides_in(pool: &PgPool, table: &str) {
    let trigger = format!(
        "CREATE TRIGGER refuse_a_hide BEFORE UPDATE OF hidden_at ON {table}
         FOR EACH ROW EXECUTE FUNCTION refuse_a_hide()"
    );
    sqlx::query(
        "CREATE FUNCTION refuse_a_hide() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN RAISE EXCEPTION 'refused'; END $$",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(trigger))
        .execute(pool)
        .await
        .unwrap();
}

// The schema's rules about a hide, each tried on the Problem numbered 1, so each answers what the
// database said, a refusal included.

/// Records a hide for `reason`, whether or not it is one of the four, which the maintainer's
/// command refuses to read.
pub async fn set_hide_reason(pool: &PgPool, reason: &str) -> Outcome {
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = $1 WHERE number = 1")
        .bind(reason)
        .execute(pool)
        .await
}

/// Records when it was hidden and no reason for it.
pub async fn set_hide_time_without_a_reason(pool: &PgPool) -> Outcome {
    sqlx::query("UPDATE problems SET hidden_at = now() WHERE number = 1")
        .execute(pool)
        .await
}

/// Records why it is hidden and not since when.
pub async fn set_hide_reason_without_a_time(pool: &PgPool) -> Outcome {
    sqlx::query("UPDATE problems SET hidden_reason = 'spam' WHERE number = 1")
        .execute(pool)
        .await
}

/// Records the note of a hide and no hide.
pub async fn set_hide_note_without_a_hide(pool: &PgPool) -> Outcome {
    sqlx::query("UPDATE problems SET hidden_note = 'A note' WHERE number = 1")
        .execute(pool)
        .await
}

// The records Removed Posts leave.

/// Stores on `on`, a pool or a transaction, the record `post` leaves when it was posted
/// `posted_ago` before now and **Removed** just now, through the adapter a removal stores it with,
/// and removes nothing. It is the record of a maintainer's removal for the reason `other`, of a Post
/// of nobody's when `poster` is `None`. As in any record, the poster is kept only for a Post recent
/// enough for a cap to count.
pub async fn with_record(
    on: impl Acquire<'_, Database = Postgres>,
    post: PostNumber,
    poster: Option<&LoggedIn>,
    posted_ago: Duration,
) {
    let now = OffsetDateTime::now_utc();
    let record = RemovalRecord::new(
        post.kind,
        post.number,
        now - posted_ago,
        poster.map(|poster| poster.member.id()),
        None,
        Remover::Maintainer(ReportReason::Other),
        now,
    );
    let mut connection = on.acquire().await.unwrap();
    store_removal(&mut connection, &record).await.unwrap();
}

/// Deletes every record a **Removed** **Post** left, which nothing does on the site, so that what
/// counts from then on is what the test arranges next.
pub async fn delete_record_rows(pool: &PgPool) {
    sqlx::query("DELETE FROM removed_posts")
        .execute(pool)
        .await
        .unwrap();
}

/// Makes the database refuse to clear who posted a **Removed** **Post** of `kind` from now on, for
/// a test about what a step of the cleanup that fails leaves to the others.
pub async fn refuse_to_forget_posters(pool: &PgPool, kind: PostKind) {
    let kind = kind.name();
    let constraint = format!(
        "ALTER TABLE removed_posts ADD CONSTRAINT refuse_to_forget_posters
         CHECK (kind <> '{kind}' OR posted_by IS NOT NULL)"
    );
    sqlx::query(sqlx::AssertSqlSafe(constraint))
        .execute(pool)
        .await
        .unwrap();
}

/// Every record of a removal, each as one JSON object of its columns, in order of number.
pub async fn records(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT to_jsonb(removed_posts) FROM removed_posts ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// How many **Problems**, **Votes**, **Reports** and records of removals are stored, in that
/// order, which the removal of a Problem changes.
pub async fn counts_a_removal_changes(pool: &PgPool) -> [i64; 4] {
    [
        count(pool, "problems").await,
        count(pool, "votes").await,
        count(pool, "reports").await,
        count(pool, "removed_posts").await,
    ]
}

// Reading Posts.

/// The numbers of `posts`, a list of them as a read gives it, in order.
pub fn numbers(posts: &Value) -> Vec<i64> {
    posts
        .as_array()
        .unwrap()
        .iter()
        .map(|post| post["number"].as_i64().unwrap())
        .collect()
}

/// The numbers of the **Solutions** the **Problem** numbered `problem` lists, and how many its own
/// read counts, as `reader` is answered.
pub async fn solutions_and_count_of(
    on: &impl OnTheSite,
    problem: i64,
    reader: Option<&LoggedIn>,
) -> (Vec<i64>, i64) {
    let uri = format!("/api/v1/problems/{problem}");
    let list = read_as(on, &format!("{uri}/solutions"), reader).await;
    let problem = read_as(on, &uri, reader).await;
    (
        numbers(&list.body["solutions"]),
        problem.body["solutionCount"].as_i64().unwrap(),
    )
}

/// The numbers of the **Problems** the **Solution** numbered `solution` addresses, and how many its
/// read counts, as `reader` is answered.
pub async fn problems_and_count_of(
    on: &impl OnTheSite,
    solution: i64,
    reader: Option<&LoggedIn>,
) -> (Vec<i64>, i64) {
    let uri = format!("/api/v1/solutions/{solution}");
    let solution = read_as(on, &uri, reader).await;
    assert_eq!(solution.status, StatusCode::OK);
    (
        numbers(&solution.body["problems"]),
        solution.body["problemCount"].as_i64().unwrap(),
    )
}

/// Searches the **Posts** of `kind` with `query`, a query string, in a request whose
/// `x-request-id` is `a-search`, for a test that finds the request's lines in the logs by it.
pub async fn search_with_request_id(
    on: &impl OnTheSite,
    kind: PostKind,
    query: &str,
) -> TestResponse {
    let posts = match kind {
        PostKind::Problem => "problems",
        PostKind::Solution => "solutions",
    };
    let request = from_the_site(Method::GET, &format!("/api/v1/{posts}/search?{query}"))
        .header("x-request-id", "a-search")
        .body(Body::empty())
        .unwrap();
    on.site().send_from(NODE_PEER, request).await
}

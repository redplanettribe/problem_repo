//! A **Member** casting and withdrawing a **Vote**, on a freshly migrated Postgres per test: the
//! two form routes, where they send the browser, and what the `votes` table keeps; then what
//! the reads say of **Votes**, and the list ordered by them; then the Operator's command that
//! removes a **Blocked** **Member's** **Votes**.
//!
//! The casting tests read the table itself, for who holds each **Vote**, which no read shows.
//! What a **Vote** leaves in the logs is in `vote_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    MemberCommandError, MemberToBlock, ProblemToHide, block_by_username, hide_problem_by_number,
    problem_number_given, remove_votes_by_username, unhide_problem_by_number,
};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member};

const FORM: &str = "application/x-www-form-urlencoded";

/// The title of the **Problem** each test votes on, numbered 1.
const TITLE: &str = "Falta alumbrado en el parque";

/// Its page.
const ITS_PAGE: &str = "/problemas/1-falta-alumbrado-en-el-parque";

/// Stores the **Problem** numbered 1, titled [`TITLE`], posted by `poster`, last changed a day
/// ago.
async fn problem_posted_by(pool: &PgPool, poster: &LoggedIn) {
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by, created_at, updated_at)
         VALUES ($1, 'Desde marzo no hay luz.', $2, now() - interval '1 day', now() - interval '1 day')",
    )
    .bind(TITLE)
    .bind(poster.member.id().as_uuid())
    .execute(pool)
    .await
    .unwrap();
}

async fn hide_the_problem(pool: &PgPool) {
    sqlx::query("UPDATE problems SET hidden_at = now(), hidden_reason = 'spam' WHERE number = 1")
        .execute(pool)
        .await
        .unwrap();
}

async fn block(pool: &PgPool, username: &str) {
    let block = MemberToBlock::read(username, "spam", None).unwrap();
    block_by_username(pool, &common::block_list_key(), &block)
        .await
        .unwrap();
}

/// A browser on the site posting `body` to `uri`, as `cookie`'s Member.
fn pressing(uri: &str, body: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = from_the_site(Method::POST, uri).header(header::CONTENT_TYPE, FORM);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(body.to_owned())).unwrap()
}

fn cast_path(number: &str) -> String {
    format!("/api/v1/problems/{number}/vote")
}

fn withdraw_path(number: &str) -> String {
    format!("/api/v1/problems/{number}/vote/withdraw")
}

/// `member` presses the pill of the **Problem** numbered 1 to cast a **Vote**, from the place
/// `body` names.
async fn cast_from(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    let request = pressing(&cast_path("1"), body, Some(&member.cookie));
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member` presses the pill of the **Problem** numbered 1 on its page, to cast a **Vote**.
async fn cast(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    cast_from(pool, member, "").await
}

/// `member` presses the filled pill of the **Problem** numbered 1 on its page, to withdraw
/// their **Vote**.
async fn withdraw(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    let request = pressing(&withdraw_path("1"), "", Some(&member.cookie));
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// Who holds a **Vote** on the **Problem** numbered 1, in no particular order.
async fn voters(pool: &PgPool) -> Vec<Uuid> {
    sqlx::query_scalar(
        "SELECT member_id FROM votes JOIN problems ON problems.id = problem_id
         WHERE number = 1 ORDER BY member_id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn vote_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM votes")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn assert_sent_to(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
}

/// José, logged in, and a **Problem** posted by Ana for him to vote on.
async fn jose_and_anas_problem(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    problem_posted_by(pool, &ana).await;
    logged_in_member(pool, "José").await
}

fn id_of(member: &LoggedIn) -> Uuid {
    member.member.id().as_uuid()
}

// Casting.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_casts_a_vote_and_is_sent_back_to_the_problems_page(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let before = OffsetDateTime::now_utc();

    let response = cast(&pool, &jose).await;

    assert_sent_to(&response, ITS_PAGE);
    assert_eq!(voters(&pool).await, [id_of(&jose)]);
    let cast_at: OffsetDateTime = sqlx::query_scalar("SELECT cast_at FROM votes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(cast_at >= before - time::Duration::milliseconds(1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn casting_again_changes_nothing_and_is_sent_back_the_same(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;
    let first_cast_at: OffsetDateTime = sqlx::query_scalar("SELECT cast_at FROM votes")
        .fetch_one(&pool)
        .await
        .unwrap();

    let response = cast(&pool, &jose).await;

    assert_sent_to(&response, ITS_PAGE);
    assert_eq!(voters(&pool).await, [id_of(&jose)]);
    let cast_at: OffsetDateTime = sqlx::query_scalar("SELECT cast_at FROM votes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cast_at, first_cast_at);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_may_vote_for_a_problem_they_posted(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;

    let response = cast(&pool, &ana).await;

    assert_sent_to(&response, ITS_PAGE);
    assert_eq!(voters(&pool).await, [id_of(&ana)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn from_the_list_the_member_is_sent_back_to_the_problems_card_in_that_order(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    let newest_first = cast_from(&pool, &jose, "desde=lista").await;
    let most_voted = cast_from(&pool, &jose, "desde=mas-votados").await;

    assert_sent_to(&newest_first, "/#problema-1");
    assert_sent_to(&most_voted, "/?orden=votos#problema-1");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn any_other_desde_sends_the_member_back_to_the_problems_page(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    for body in [
        "desde=",
        "desde=problema",
        "desde=Lista",
        "desde=https%3A%2F%2Fotro.example%2F",
        "desde=%2Fperfil",
        "otro=lista",
    ] {
        let response = cast_from(&pool, &jose, body).await;

        assert_sent_to(&response, ITS_PAGE);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_leaves_the_problems_last_change_as_it_was(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let last_change = || async {
        sqlx::query_scalar::<_, OffsetDateTime>("SELECT updated_at FROM problems")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = last_change().await;

    cast(&pool, &jose).await;
    let after_cast = last_change().await;
    withdraw(&pool, &jose).await;
    let after_withdraw = last_change().await;

    assert_eq!((after_cast, after_withdraw), (before, before));
}

// Withdrawing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_withdraws_their_vote_and_is_sent_back_to_the_problems_page(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;

    let response = withdraw(&pool, &jose).await;

    assert_sent_to(&response, ITS_PAGE);
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn withdrawing_again_changes_nothing_and_is_sent_back_the_same(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;
    withdraw(&pool, &jose).await;

    let response = withdraw(&pool, &jose).await;

    assert_sent_to(&response, ITS_PAGE);
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn withdrawing_never_removes_another_members_vote(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let jose = logged_in_member(&pool, "José").await;
    cast(&pool, &ana).await;

    let without_a_vote = withdraw(&pool, &jose).await;
    cast(&pool, &jose).await;
    let with_a_vote = withdraw(&pool, &jose).await;

    assert_sent_to(&without_a_vote, ITS_PAGE);
    assert_sent_to(&with_a_vote, ITS_PAGE);
    assert_eq!(voters(&pool).await, [id_of(&ana)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_withdraw_from_the_list_is_sent_back_to_the_problems_card(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let from = |body: &str| pressing(&withdraw_path("1"), body, Some(&jose.cookie));

    let newest_first = Site::new(&pool)
        .send_from(NODE_PEER, from("desde=lista"))
        .await;
    let most_voted = Site::new(&pool)
        .send_from(NODE_PEER, from("desde=mas-votados"))
        .await;

    assert_sent_to(&newest_first, "/#problema-1");
    assert_sent_to(&most_voted, "/?orden=votos#problema-1");
}

// Refusals.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_is_sent_to_log_in_and_back_to_the_problem_and_stores_nothing(
    pool: PgPool,
) {
    jose_and_anas_problem(&pool).await;

    for path in [cast_path("1"), withdraw_path("1")] {
        let response = Site::new(&pool)
            .send_from(NODE_PEER, pressing(&path, "desde=lista", None))
            .await;

        assert_sent_to(&response, "/entrar?destino=problema-1");
    }
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_left_the_site_is_sent_to_log_in(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    api::leave_by_username(
        &pool,
        &common::empty_store(),
        &common::block_list_key(),
        "jose",
    )
    .await
    .unwrap()
    .unwrap();

    let response = cast(&pool, &jose).await;

    assert_sent_to(&response, "/entrar?destino=problema-1");
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_is_sent_to_accept_it_and_stores_nothing(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;
    sqlx::query("UPDATE members SET consent_version = consent_version - 1")
        .execute(&pool)
        .await
        .unwrap();

    let withdrawn = withdraw(&pool, &jose).await;
    sqlx::query("DELETE FROM votes")
        .execute(&pool)
        .await
        .unwrap();
    let cast = cast(&pool, &jose).await;

    assert_sent_to(&withdrawn, "/privacidad/aceptar");
    assert_sent_to(&cast, "/privacidad/aceptar");
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_members_cast_is_refused_back_where_the_form_was(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    block(&pool, "jose").await;

    let on_its_page = cast(&pool, &jose).await;
    let newest_first = cast_from(&pool, &jose, "desde=lista").await;
    let most_voted = cast_from(&pool, &jose, "desde=mas-votados").await;

    assert_sent_to(&on_its_page, &format!("{ITS_PAGE}?error=voto-bloqueado"));
    assert_sent_to(&newest_first, "/?error=voto-bloqueado#problema-1");
    assert_sent_to(&most_voted, "/?orden=votos&error=voto-bloqueado#problema-1");
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_members_withdraw_is_refused_and_their_earlier_vote_stays(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;
    block(&pool, "jose").await;

    let response = withdraw(&pool, &jose).await;

    assert_sent_to(&response, &format!("{ITS_PAGE}?error=voto-bloqueado"));
    assert_eq!(voters(&pool).await, [id_of(&jose)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_voting_on_a_problem_nobody_sees_is_sent_to_its_bare_number(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    block(&pool, "jose").await;

    let response = Site::new(&pool)
        .send_from(NODE_PEER, pressing(&cast_path("7"), "", Some(&jose.cookie)))
        .await;

    assert_sent_to(&response, "/problemas/7");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_answers_its_bare_number_to_its_poster_too_and_keeps_its_votes(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    problem_posted_by(&pool, &ana).await;
    let jose = logged_in_member(&pool, "José").await;
    cast(&pool, &jose).await;
    hide_the_problem(&pool).await;

    for member in [&jose, &ana] {
        let cast = cast_from(&pool, member, "desde=lista").await;
        let withdrawn = withdraw(&pool, member).await;

        assert_sent_to(&cast, "/problemas/1");
        assert_sent_to(&withdrawn, "/problemas/1");
    }
    assert_eq!(voters(&pool).await, [id_of(&jose)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_nobody_has_answers_its_bare_number(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    for path in [cast_path("2"), withdraw_path("2")] {
        let response = Site::new(&pool)
            .send_from(NODE_PEER, pressing(&path, "", Some(&jose.cookie)))
            .await;

        assert_sent_to(&response, "/problemas/2");
    }
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_not_a_number_is_a_plain_not_found(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    for number in ["uno", "01", "-1", "1-falta-alumbrado-en-el-parque"] {
        for path in [cast_path(number), withdraw_path(number)] {
            let response = Site::new(&pool)
                .send_from(NODE_PEER, pressing(&path, "", Some(&jose.cookie)))
                .await;

            assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
        }
    }
    assert_eq!(vote_count(&pool).await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_from_another_origin_is_refused_and_changes_nothing(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;

    for path in [cast_path("1"), withdraw_path("1")] {
        let request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header("sec-fetch-site", "cross-site")
            .header(header::CONTENT_TYPE, FORM)
            .header(header::COOKIE, &jose.cookie)
            .body(Body::empty())
            .unwrap();

        let response = Site::new(&pool).send_from(NODE_PEER, request).await;

        assert_eq!(response.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(voters(&pool).await, [id_of(&jose)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_that_is_not_a_form_is_a_bad_request(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let request = from_the_site(Method::POST, &cast_path("1"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &jose.cookie)
        .body(Body::from("{}"))
        .unwrap();

    let response = Site::new(&pool).send_from(NODE_PEER, request).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(vote_count(&pool).await, 0);
}

// Reading **Votes**: the count and whether the **Member** asking holds one, in the read of one
// **Problem** and in the list, and the list ordered by **Votes**.

/// Stores `count` more **Problems** posted by `poster`, titled `Problema <number>`, the newest
/// last, a day apart and all older than a day.
async fn problems_posted_by(pool: &PgPool, poster: &LoggedIn, count: i32) {
    sqlx::query(
        "INSERT INTO problems (title, description, posted_by, created_at, updated_at)
         SELECT 'Problema', '', $1, now() - ($2 + 2 - n) * interval '1 day',
                now() - ($2 + 2 - n) * interval '1 day'
         FROM generate_series(1, $2) AS n",
    )
    .bind(poster.member.id().as_uuid())
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

/// `member` casts a **Vote** on the **Problem** numbered `number`, from its page.
async fn cast_on(pool: &PgPool, member: &LoggedIn, number: i64) {
    let request = pressing(&cast_path(&number.to_string()), "", Some(&member.cookie));
    let response = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);
}

/// The read of the **Problem** numbered 1, by whoever's `cookie` it is.
async fn read_as(pool: &PgPool, cookie: Option<&str>) -> TestResponse {
    common::send(pool, Method::GET, "/api/v1/problems/1", cookie).await
}

/// `votes` and `votedByMe` of a **Problem** as a read answers it.
fn votes_of(problem: &Value) -> (i64, bool) {
    (
        problem["votes"].as_i64().unwrap(),
        problem["votedByMe"].as_bool().unwrap(),
    )
}

/// The list at `query`, by whoever's `cookie` it is.
async fn list_as(pool: &PgPool, query: &str, cookie: Option<&str>) -> TestResponse {
    let uri = format!("/api/v1/problems{query}");
    common::send(pool, Method::GET, &uri, cookie).await
}

/// Each listed **Problem's** number, `votes` and `votedByMe`, in the list's order.
fn listed(response: &TestResponse) -> Vec<(i64, i64, bool)> {
    assert_eq!(response.status, StatusCode::OK);
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let (votes, voted_by_me) = votes_of(item);
            (item["number"].as_i64().unwrap(), votes, voted_by_me)
        })
        .collect()
}

/// The numbers the list at `query` shows to nobody, in its order.
async fn numbers_listed(pool: &PgPool, query: &str) -> Vec<i64> {
    let response = list_as(pool, query, None).await;
    listed(&response)
        .into_iter()
        .map(|(number, ..)| number)
        .collect()
}

/// Four **Problems** posted by Ana, numbered 1 (oldest) to 4, with 2, 0, 2 and 1 **Votes**:
/// the two with 2 tie. Answers the three voters, Ana among them.
async fn four_problems_with_votes(pool: &PgPool) -> [LoggedIn; 3] {
    let ana = logged_in_member(pool, "Ana").await;
    let jose = logged_in_member(pool, "José").await;
    let bea = logged_in_member(pool, "bea").await;
    problems_posted_by(pool, &ana, 4).await;
    for (member, number) in [(&jose, 1), (&bea, 1), (&ana, 3), (&jose, 3), (&bea, 4)] {
        cast_on(pool, member, number).await;
    }
    [ana, jose, bea]
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_with_one_vote_reads_voted_by_me_only_to_the_member_who_holds_it(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    let bea = logged_in_member(&pool, "bea").await;
    cast(&pool, &jose).await;

    let to_the_voter = read_as(&pool, Some(&jose.cookie)).await;
    let to_another_member = read_as(&pool, Some(&bea.cookie)).await;
    let to_nobody = read_as(&pool, None).await;

    assert_eq!(votes_of(&to_the_voter.body), (1, true));
    assert_eq!(votes_of(&to_another_member.body), (1, false));
    assert_eq!(votes_of(&to_nobody.body), (1, false));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_with_no_votes_reads_none_to_anyone(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;

    let to_a_member = read_as(&pool, Some(&jose.cookie)).await;
    let to_nobody = read_as(&pool, None).await;
    let listed_to_nobody = list_as(&pool, "", None).await;

    assert_eq!(votes_of(&to_a_member.body), (0, false));
    assert_eq!(votes_of(&to_nobody.body), (0, false));
    assert_eq!(listed(&listed_to_nobody), [(1, 0, false)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_withdrawn_vote_no_longer_counts(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;

    withdraw(&pool, &jose).await;

    assert_eq!(
        votes_of(&read_as(&pool, Some(&jose.cookie)).await.body),
        (0, false)
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_members_vote_still_counts(pool: PgPool) {
    let jose = jose_and_anas_problem(&pool).await;
    cast(&pool, &jose).await;

    block(&pool, "José").await;

    assert_eq!(votes_of(&read_as(&pool, None).await.body), (1, false));
    assert_eq!(listed(&list_as(&pool, "", None).await), [(1, 1, false)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_item_of_the_list_carries_votes_and_voted_by_me_for_whoever_asks(pool: PgPool) {
    let [ana, jose, _] = four_problems_with_votes(&pool).await;

    let to_ana = list_as(&pool, "", Some(&ana.cookie)).await;
    let to_jose = list_as(&pool, "", Some(&jose.cookie)).await;
    let to_nobody = list_as(&pool, "", None).await;

    assert_eq!(
        listed(&to_ana),
        [(4, 1, false), (3, 2, true), (2, 0, false), (1, 2, false)]
    );
    assert_eq!(
        listed(&to_jose),
        [(4, 1, false), (3, 2, true), (2, 0, false), (1, 2, true)]
    );
    assert_eq!(
        listed(&to_nobody),
        [(4, 1, false), (3, 2, false), (2, 0, false), (1, 2, false)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn ordered_by_votes_the_list_puts_more_votes_first_and_ties_newest_first(pool: PgPool) {
    four_problems_with_votes(&pool).await;

    assert_eq!(numbers_listed(&pool, "?order=votes").await, [3, 1, 4, 2]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_stays_newest_first_by_default_and_when_asked(pool: PgPool) {
    four_problems_with_votes(&pool).await;

    assert_eq!(numbers_listed(&pool, "").await, [4, 3, 2, 1]);
    assert_eq!(numbers_listed(&pool, "?order=newest").await, [4, 3, 2, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_unknown_order_is_a_bad_request(pool: PgPool) {
    four_problems_with_votes(&pool).await;

    for query in ["?order=", "?order=Votes", "?order=oldest", "?order=votos"] {
        let response = list_as(&pool, query, None).await;

        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(
            response.header(header::CONTENT_TYPE),
            "application/problem+json",
            "{query}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_total_and_the_paging_are_the_same_in_either_order(pool: PgPool) {
    four_problems_with_votes(&pool).await;

    let by_votes = list_as(&pool, "?order=votes&page=2&perPage=3", None).await;
    let newest = list_as(&pool, "?page=2&perPage=3", None).await;

    assert_eq!(listed(&by_votes), [(2, 0, false)]);
    assert_eq!(listed(&newest), [(1, 2, false)]);
    for response in [&by_votes, &newest] {
        assert_eq!(response.body["total"], 4);
        assert_eq!(response.body["page"], 2);
        assert_eq!(response.body["perPage"], 3);
    }
    assert_eq!(
        numbers_listed(&pool, "?order=votes&perPage=3").await,
        [3, 1, 4]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_is_in_neither_order_and_comes_back_with_its_votes(pool: PgPool) {
    four_problems_with_votes(&pool).await;
    let hide = ProblemToHide::read("3", "spam", None).unwrap();
    hide_problem_by_number(&pool, &hide).await.unwrap();

    let hidden_by_votes = numbers_listed(&pool, "?order=votes").await;
    let hidden_newest = numbers_listed(&pool, "").await;
    unhide_problem_by_number(&pool, problem_number_given("3").unwrap())
        .await
        .unwrap();

    assert_eq!(hidden_by_votes, [1, 4, 2]);
    assert_eq!(hidden_newest, [4, 2, 1]);
    assert_eq!(
        listed(&list_as(&pool, "?order=votes", None).await),
        [(3, 2, false), (1, 2, false), (4, 1, false), (2, 0, false)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_a_member_who_voted_leaves_the_site_the_counts_drop(pool: PgPool) {
    let [ana, jose, _] = four_problems_with_votes(&pool).await;

    let left = common::send(&pool, Method::POST, "/api/v1/me/leave", Some(&jose.cookie)).await;

    assert_eq!(left.status, StatusCode::SEE_OTHER);
    assert_eq!(
        listed(&list_as(&pool, "?order=votes", Some(&ana.cookie)).await),
        [(4, 1, false), (3, 1, true), (1, 1, false), (2, 0, false)]
    );
    assert_eq!(votes_of(&read_as(&pool, None).await.body), (1, false));
}

// Removing a **Blocked** **Member's** **Votes**: the Operator's command, called through the
// function the `backend` binary calls.

/// Every **Vote**, as the number of its **Problem** and who holds it, in that order.
async fn every_vote(pool: &PgPool) -> Vec<(i64, Uuid)> {
    sqlx::query_as(
        "SELECT number, member_id FROM votes JOIN problems ON problems.id = problem_id
         ORDER BY number, member_id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn remove_votes_of(pool: &PgPool, username: &str) -> Result<u64, MemberCommandError> {
    remove_votes_by_username(pool, &common::block_list_key(), username).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_blocked_members_votes_removes_all_of_theirs_hidden_problems_included(
    pool: PgPool,
) {
    let [ana, jose, bea] = four_problems_with_votes(&pool).await;
    let problem = ProblemToHide::read("3", "spam", None).unwrap();
    hide_problem_by_number(&pool, &problem).await.unwrap();
    block(&pool, "jose").await;

    let removed = remove_votes_of(&pool, "JOSÉ").await;

    assert_eq!(removed, Ok(2));
    let mut expected = vec![(1, id_of(&bea)), (3, id_of(&ana)), (4, id_of(&bea))];
    expected.sort_unstable();
    assert_eq!(every_vote(&pool).await, expected);
    unhide_problem_by_number(&pool, 3).await.unwrap();
    assert_eq!(
        listed(&list_as(&pool, "?order=votes", Some(&jose.cookie)).await),
        [(4, 1, false), (3, 1, false), (1, 1, false), (2, 0, false)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_with_no_votes_has_none_removed_and_nothing_changes(pool: PgPool) {
    four_problems_with_votes(&pool).await;
    logged_in_member(&pool, "Carla").await;
    block(&pool, "carla").await;
    let before = every_vote(&pool).await;

    let removed = remove_votes_of(&pool, "carla").await;

    assert_eq!(removed, Ok(0));
    assert_eq!(every_vote(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_the_votes_of_a_member_who_is_not_blocked_says_so_and_changes_nothing(
    pool: PgPool,
) {
    four_problems_with_votes(&pool).await;
    let before = every_vote(&pool).await;

    let removed = remove_votes_of(&pool, "jose").await;

    assert_eq!(removed, Err(MemberCommandError::MayWrite));
    let said = MemberCommandError::MayWrite.to_string();
    assert!(
        said.contains("not Blocked") && said.ends_with("nothing changed"),
        "{said}"
    );
    assert_eq!(every_vote(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_the_votes_of_a_member_whose_block_has_lapsed_but_is_not_lifted_changes_nothing(
    pool: PgPool,
) {
    four_problems_with_votes(&pool).await;
    block(&pool, "jose").await;
    sqlx::query(
        "UPDATE logins SET blocked_until = now() - interval '1 minute'
         WHERE blocked_until IS NOT NULL",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = every_vote(&pool).await;

    let removed = remove_votes_of(&pool, "jose").await;

    assert_eq!(removed, Err(MemberCommandError::MayWrite));
    assert_eq!(every_vote(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_the_votes_of_a_username_nobody_has_says_so_and_changes_nothing(pool: PgPool) {
    four_problems_with_votes(&pool).await;
    let before = every_vote(&pool).await;

    let removed = remove_votes_of(&pool, "nadie").await;

    assert_eq!(removed, Err(MemberCommandError::NoMember));
    assert_eq!(
        MemberCommandError::NoMember.to_string(),
        "no Member has that Username; nothing changed"
    );
    assert_eq!(every_vote(&pool).await, before);
}

//! A **Member** casting and withdrawing a **Vote** on a **Solution** (spec #402; ADR 0027), on a
//! freshly migrated Postgres per test: the two form routes, where they send the browser, what is
//! stored, and what the reads say of the **Votes**. The rules are a **Problem's**, whose tests are
//! in `votes.rs`. What a **Vote** leaves in the logs is in `solution_vote_logging.rs`, and where a
//! login that follows one lands in `login_destination.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{solution_number_given, unhide_solution_by_number};
use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use common::{
    LoggedIn, NewProblem, NewSolution, assert_sent_to, block, consent_to_the_older_notice, count,
    found_problem, hide_problem, hide_solution, leave_by_command, leave_the_site_as,
    logged_in_member, numbers, press, press_from_another_site, read_as, said_by_nobody, vote_as,
    vote_on_solution_as, with_problem, with_solution, with_solution_by_nobody,
    withdraw_vote_on_solution_as,
};

/// The page of the **Solution** each test votes on, numbered 1.
const ITS_PAGE: &str = "/soluciones/1-mapa-de-la-basura";

const CAST: &str = "/api/v1/solutions/1/vote";
const WITHDRAW: &str = "/api/v1/solutions/1/vote/withdraw";

/// José, logged in, and Ana, who posted the **Solution** he votes on, last changed a day ago, for
/// a **Problem** of hers.
async fn jose_and_anas_solution(pool: &PgPool) -> (LoggedIn, LoggedIn) {
    let ana = logged_in_member(pool, "Ana").await;
    with_problem(pool, &ana, NewProblem::titled("Calles sucias")).await;
    let solution = NewSolution::named("Mapa de la basura").posted_ago(Duration::days(1));
    with_solution(pool, &ana, solution, 1).await;
    (logged_in_member(pool, "José").await, ana)
}

fn id_of(member: &LoggedIn) -> Uuid {
    member.member.id().as_uuid()
}

/// Who holds a **Vote** on a **Solution**, and when they cast it.
async fn votes(pool: &PgPool) -> Vec<(Uuid, OffsetDateTime)> {
    sqlx::query_as("SELECT member_id, cast_at FROM solution_votes ORDER BY member_id")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// `votes` and `votedByMe` of a post as a read answers it.
fn votes_of(post: &Value) -> (i64, bool) {
    (
        post["votes"].as_i64().unwrap(),
        post["votedByMe"].as_bool().unwrap(),
    )
}

/// What every read that shows the **Solution** numbered 1 says of its **Votes** to `reader`.
async fn every_read(pool: &PgPool, reader: Option<&LoggedIn>) -> Vec<(i64, bool)> {
    let its_page = read_as(pool, "/api/v1/solutions/1", reader).await;
    assert_eq!(its_page.status, StatusCode::OK);
    let mut shown = vec![votes_of(&its_page.body)];
    for (uri, items) in [
        ("/api/v1/solutions", "/items/0"),
        ("/api/v1/solutions/search?q=basura", "/items/0"),
        ("/api/v1/solutions/search?q=vasura", "/items/0"),
        ("/api/v1/problems/1/solutions", "/solutions/0"),
        ("/api/v1/members/ana/solutions", "/solutions/items/0"),
    ] {
        let response = read_as(pool, uri, reader).await;
        assert_eq!(response.status, StatusCode::OK, "{uri}");
        let solution = response.body.pointer(items);
        shown.push(votes_of(solution.unwrap_or_else(|| panic!("{uri}"))));
    }
    shown
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_shows_in_every_read_as_the_members_own_and_withdrawing_takes_it_back(pool: PgPool) {
    let (jose, ana) = jose_and_anas_solution(&pool).await;
    assert_eq!(every_read(&pool, Some(&jose)).await, [(0, false); 6]);

    let cast = vote_on_solution_as(&pool, &jose, 1, "").await;

    assert_sent_to(&cast, ITS_PAGE);
    assert_eq!(every_read(&pool, Some(&jose)).await, [(1, true); 6]);
    assert_eq!(every_read(&pool, Some(&ana)).await, [(1, false); 6]);
    assert_eq!(every_read(&pool, None).await, [(1, false); 6]);

    // Her own Solution, which she may vote for.
    vote_on_solution_as(&pool, &ana, 1, "").await;
    assert_eq!(every_read(&pool, Some(&jose)).await, [(2, true); 6]);

    let withdrawn = withdraw_vote_on_solution_as(&pool, &jose, 1, "").await;

    assert_sent_to(&withdrawn, ITS_PAGE);
    assert_eq!(every_read(&pool, Some(&jose)).await, [(1, false); 6]);
    assert_eq!(every_read(&pool, Some(&ana)).await, [(1, true); 6]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn casting_or_withdrawing_again_changes_nothing_and_is_answered_as_done(pool: PgPool) {
    let (jose, _) = jose_and_anas_solution(&pool).await;
    vote_on_solution_as(&pool, &jose, 1, "").await;
    let first = votes(&pool).await;

    let cast_again = vote_on_solution_as(&pool, &jose, 1, "").await;

    assert_sent_to(&cast_again, ITS_PAGE);
    assert_eq!(first.len(), 1);
    assert_eq!(votes(&pool).await, first);

    withdraw_vote_on_solution_as(&pool, &jose, 1, "").await;
    let withdrawn_again = withdraw_vote_on_solution_as(&pool, &jose, 1, "").await;

    assert_sent_to(&withdrawn_again, ITS_PAGE);
    assert_eq!(count(&pool, "solution_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_member_is_sent_back_to_the_card_in_the_list_they_voted_in(pool: PgPool) {
    let (jose, _) = jose_and_anas_solution(&pool).await;

    for (desde, place) in [
        ("desde=lista", "/soluciones#solucion-1"),
        ("desde=mas-votados", "/soluciones?orden=votos#solucion-1"),
        ("desde=inicio", "/#solucion-1"),
        ("desde=https%3A%2F%2Fotro.example%2F", ITS_PAGE),
    ] {
        let cast = vote_on_solution_as(&pool, &jose, 1, desde).await;
        let withdrawn = withdraw_vote_on_solution_as(&pool, &jose, 1, desde).await;

        assert_sent_to(&cast, place);
        assert_sent_to(&withdrawn, place);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_narrowed_list_or_a_later_page_is_what_the_member_is_sent_back_to(pool: PgPool) {
    let (jose, _) = jose_and_anas_solution(&pool).await;

    for (form, place) in [
        (
            "desde=mas-votados&categoria=movilidad&etiqueta=datos+abiertos&pagina=2",
            "/soluciones?categoria=movilidad&etiqueta=datos%20abiertos&orden=votos&pagina=2#solucion-1",
        ),
        (
            "desde=lista&categoria=movilidad",
            "/soluciones?categoria=movilidad#solucion-1",
        ),
        ("desde=lista&pagina=1", "/soluciones#solucion-1"),
        ("desde=lista&pagina=dos", "/soluciones#solucion-1"),
        // What is no Category or Tag stays the value of its own parameter.
        (
            "desde=lista&categoria=%26error%3Dx%23y&etiqueta=%0D%0Ahttps%3A%2F%2Fotro.example",
            "/soluciones?categoria=%26error%3Dx%23y&etiqueta=%0D%0Ahttps%3A%2F%2Fotro.example#solucion-1",
        ),
        // No list is named, so nothing narrows it.
        ("categoria=movilidad&pagina=2", ITS_PAGE),
    ] {
        let cast = vote_on_solution_as(&pool, &jose, 1, form).await;
        let withdrawn = withdraw_vote_on_solution_as(&pool, &jose, 1, form).await;

        assert_sent_to(&cast, place);
        assert_sent_to(&withdrawn, place);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_on_a_solution_changes_no_count_of_a_problem_nor_when_the_solution_changed(
    pool: PgPool,
) {
    let (jose, ana) = jose_and_anas_solution(&pool).await;
    vote_as(&pool, &ana, 1, "").await;
    let uri = "/api/v1/solutions/1";
    let changed = read_as(&pool, uri, None).await.body["updatedAt"].clone();

    vote_on_solution_as(&pool, &jose, 1, "").await;

    let problem = found_problem(&pool, 1, Some(&jose.cookie)).await;
    assert_eq!(votes_of(&problem), (1, false));
    let solution = read_as(&pool, uri, Some(&jose)).await.body;
    assert_eq!(votes_of(&solution), (1, true));
    assert_eq!(solution["problems"][0]["votes"], 1);
    assert_eq!(solution["updatedAt"], changed);

    withdraw_vote_on_solution_as(&pool, &ana, 1, "").await;

    let problem = found_problem(&pool, 1, Some(&ana.cookie)).await;
    assert_eq!(votes_of(&problem), (1, true));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_lists_its_solutions_most_voted_first_and_ties_by_the_oldest_statement(
    pool: PgPool,
) {
    let ana = logged_in_member(&pool, "Ana").await;
    let jose = logged_in_member(&pool, "José").await;
    with_problem(&pool, &ana, NewProblem::titled("Calles sucias")).await;
    // Among equals, the one said to address it first has the greater number.
    for (days_since_said, voters) in [
        (1, &[][..]),
        (2, &[&jose]),
        (3, &[&ana]),
        (0, &[&ana, &jose]),
        (4, &[]),
    ] {
        let solution = with_solution_by_nobody(&pool, NewSolution::named("Mapa")).await;
        let said_at = OffsetDateTime::now_utc() - Duration::days(days_since_said);
        said_by_nobody(&pool, solution, 1, said_at).await;
        for voter in voters {
            vote_on_solution_as(&pool, voter, solution, "").await;
        }
    }

    let its_solutions = read_as(&pool, "/api/v1/problems/1/solutions", None).await;

    assert_eq!(numbers(&its_solutions.body["solutions"]), [4, 3, 2, 5, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn on_the_page_of_their_hidden_problem_its_poster_still_sees_their_vote(pool: PgPool) {
    let (_, ana) = jose_and_anas_solution(&pool).await;
    vote_on_solution_as(&pool, &ana, 1, "").await;
    hide_problem(&pool, 1, "spam", None).await;

    let listed = read_as(&pool, "/api/v1/problems/1/solutions", Some(&ana)).await;

    assert_eq!(votes_of(&listed.body["solutions"][0]), (1, true));
}

// What erases a **Vote** besides withdrawing it.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn after_a_member_who_voted_leaves_the_site_none_of_theirs_is_left_and_the_count_drops(
    pool: PgPool,
) {
    let (jose, ana) = jose_and_anas_solution(&pool).await;
    for member in [&jose, &ana] {
        vote_on_solution_as(&pool, member, 1, "").await;
    }
    assert_eq!(every_read(&pool, None).await, [(2, false); 6]);

    leave_the_site_as(&pool, &jose).await;

    assert_eq!(every_read(&pool, Some(&ana)).await, [(1, true); 6]);
    let left = votes(&pool).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, id_of(&ana));
}

// Refusals.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_or_a_member_who_left_is_sent_to_log_in_and_back_to_the_solution(
    pool: PgPool,
) {
    let (jose, _) = jose_and_anas_solution(&pool).await;
    leave_by_command(&pool, &jose).await;

    for path in [CAST, WITHDRAW] {
        for cookie in [None, Some(jose.cookie.as_str())] {
            let response = press(&pool, path, "desde=lista", cookie).await;

            assert_sent_to(&response, "/entrar?destino=solucion-1");
        }
    }
    assert_eq!(count(&pool, "solution_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_on_an_older_privacy_notice_is_sent_to_accept_it_and_nothing_changes(
    pool: PgPool,
) {
    let (jose, ana) = jose_and_anas_solution(&pool).await;
    vote_on_solution_as(&pool, &jose, 1, "").await;
    for member in [&jose, &ana] {
        consent_to_the_older_notice(&pool, member).await;
    }

    let withdrawn = withdraw_vote_on_solution_as(&pool, &jose, 1, "").await;
    let cast = vote_on_solution_as(&pool, &ana, 1, "").await;

    assert_sent_to(&withdrawn, "/privacidad/aceptar");
    assert_sent_to(&cast, "/privacidad/aceptar");
    assert_eq!(votes(&pool).await[0].0, id_of(&jose));
    assert_eq!(count(&pool, "solution_votes").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_refused_back_where_the_pill_was_and_their_vote_stays(pool: PgPool) {
    let (jose, _) = jose_and_anas_solution(&pool).await;
    vote_on_solution_as(&pool, &jose, 1, "").await;
    block(&pool, &jose, "spam").await;

    for (desde, place) in [
        ("", format!("{ITS_PAGE}?error=voto-bloqueado")),
        (
            "desde=lista",
            "/soluciones?error=voto-bloqueado#solucion-1".to_owned(),
        ),
        (
            "desde=mas-votados",
            "/soluciones?orden=votos&error=voto-bloqueado#solucion-1".to_owned(),
        ),
        (
            "desde=lista&categoria=movilidad&pagina=2",
            "/soluciones?categoria=movilidad&pagina=2&error=voto-bloqueado#solucion-1".to_owned(),
        ),
        (
            "desde=inicio",
            "/?error=voto-bloqueado#solucion-1".to_owned(),
        ),
    ] {
        let cast = vote_on_solution_as(&pool, &jose, 1, desde).await;
        let withdrawn = withdraw_vote_on_solution_as(&pool, &jose, 1, desde).await;

        assert_sent_to(&cast, &place);
        assert_sent_to(&withdrawn, &place);
    }
    let of_no_solution = vote_on_solution_as(&pool, &jose, 7, "").await;

    assert_sent_to(&of_no_solution, "/soluciones/7");
    assert_eq!(every_read(&pool, None).await, [(1, false); 6]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_takes_no_vote_from_its_poster_either_and_keeps_those_it_has(
    pool: PgPool,
) {
    let (jose, ana) = jose_and_anas_solution(&pool).await;
    vote_on_solution_as(&pool, &jose, 1, "").await;
    hide_solution(&pool, 1, "spam", None).await;

    for member in [&jose, &ana] {
        let cast = vote_on_solution_as(&pool, member, 1, "desde=lista").await;
        let withdrawn = withdraw_vote_on_solution_as(&pool, member, 1, "").await;

        assert_sent_to(&cast, "/soluciones/1");
        assert_sent_to(&withdrawn, "/soluciones/1");
    }
    let to_its_poster = read_as(&pool, "/api/v1/solutions/1", Some(&ana)).await;
    assert_eq!(votes_of(&to_its_poster.body), (1, false));

    unhide_solution_by_number(&pool, solution_number_given("1").unwrap())
        .await
        .unwrap();

    assert_eq!(every_read(&pool, Some(&jose)).await, [(1, true); 6]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_solution_has_or_could_have_and_another_site_change_nothing(pool: PgPool) {
    let (jose, _) = jose_and_anas_solution(&pool).await;
    let cookie = Some(jose.cookie.as_str());

    for action in ["vote", "vote/withdraw"] {
        let of_nobody = format!("/api/v1/solutions/2/{action}");
        let response = press(&pool, &of_nobody, "", cookie).await;
        assert_sent_to(&response, "/soluciones/2");

        let no_number = format!("/api/v1/solutions/1-mapa-de-la-basura/{action}");
        let response = press(&pool, &no_number, "", cookie).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND);
        assert_eq!(response.body["detail"], "no Solution has this number");

        let its_own = format!("/api/v1/solutions/1/{action}");
        let response = press_from_another_site(&pool, &its_own, "", cookie).await;
        assert_eq!(response.status, StatusCode::FORBIDDEN);
    }
    assert_eq!(count(&pool, "solution_votes").await, 0);
}

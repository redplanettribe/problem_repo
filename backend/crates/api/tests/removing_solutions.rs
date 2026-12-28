//! A **Member** removing a **Solution** they posted, on a freshly migrated Postgres per test with
//! the sample **Repositories** in the hosts' place: the form route, where it sends the browser,
//! that the reads no longer have the **Solution**, that its **Repository** is free again, and the
//! record that only the table shows. Then what the record is for, the posting caps and the hourly
//! cleanup; and what removing a **Problem** does to its **Solutions**, with the counts each kind's
//! confirmation page shows, and that the cleanup of one kind's records leaves the other's alone.
//!
//! Time moves by rewriting the timestamps; nothing sleeps. What a removal leaves in the logs is in
//! `solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use domain::problems::{PostKind, PostNumber};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, NewReport, TestResponse, assert_sent_to, block, check_repository_as,
    consent_to_the_older_notice, count, date_record_of, delete_solution_row, hide_solution,
    hide_the_first, leave_solutions_posted_by_nobody, let_solutions_age, logged_in_member,
    percent_encoded, post_solution_as, press, press_from_another_site, problems_and_count_of,
    read_as, records, refuse_to_forget_posters, remove_problem_as, remove_solution_as,
    say_addresses_as, solutions_and_count_of, until_a_statement_waits, vote_on_solution_as,
    with_problem, with_record, with_report,
};

/// Where the browser is sent once the **Solution** is removed.
const REMOVED: &str = "/?aviso=solucion-eliminada";

/// Two sample **Repositories** (CONTRIBUTING.md).
const MAP: &str = "https://github.com/minka-ec/mapa-basura";
const CUTS: &str = "https://codeberg.org/minka-ec/cortes-de-agua";

/// The **Problems** numbered 1, 2 and 3, posted by Ana long ago.
const TITLES: [&str; 3] = ["Falta alumbrado en el parque", "No pasa el bus", "Sin agua"];

/// Ana, who posted the [`TITLES`], and José, who posted [`MAP`] for the first of them an hour ago,
/// the **Solution** numbered 1.
struct People {
    ana: LoggedIn,
    jose: LoggedIn,
}

async fn joses_solution_of_anas_problem(pool: &PgPool) -> People {
    let ana = logged_in_member(pool, "Ana").await;
    for title in TITLES {
        let problem = NewProblem::titled(title)
            .described("Así.")
            .posted_ago(Duration::days(9));
        with_problem(pool, &ana, problem).await;
    }
    let jose = logged_in_member(pool, "José").await;
    let posted = propose(pool, &jose, 1, MAP).await;
    assert!(
        posted
            .header(header::LOCATION)
            .ends_with("?aviso=solucion-publicada")
    );
    let_solutions_age(pool, Duration::HOUR).await;
    People { ana, jose }
}

/// `member` takes both steps of proposing `repository` for the **Problem** numbered `problem`,
/// and is answered by the second.
async fn propose(pool: &PgPool, member: &LoggedIn, problem: i64, repository: &str) -> TestResponse {
    let form = format!(
        "repository={}&name=Mapa+de+la+basura&description=Muestra+el+camino.&category=otro",
        percent_encoded(repository)
    );
    check_repository_as(pool, member, problem, &form).await;
    post_solution_as(pool, member, problem, &form).await
}

/// `member` says that the **Solution** numbered `solution` addresses the **Problem** numbered
/// `problem`.
async fn say(pool: &PgPool, member: &LoggedIn, solution: i64, problem: i64) {
    let said = say_addresses_as(pool, member, problem, solution).await;
    assert!(
        said.header(header::LOCATION)
            .ends_with("?aviso=solucion-enlazada")
    );
}

/// `member` presses "Sí, eliminar" on the **Problem** numbered 1.
async fn remove_the_problem(pool: &PgPool, member: &LoggedIn) {
    let removed = remove_problem_as(pool, member, 1).await;
    assert_sent_to(&removed, "/?aviso=problema-eliminado");
}

// The poster removes.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_removes_it_and_it_is_gone_from_its_page_and_every_problem_it_addressed(
    pool: PgPool,
) {
    let people = joses_solution_of_anas_problem(&pool).await;
    // One said by somebody else, which goes too.
    say(&pool, &people.ana, 1, 2).await;
    say(&pool, &people.jose, 1, 3).await;
    assert_eq!(
        problems_and_count_of(&pool, 1, Some(&people.jose)).await,
        (vec![1, 2, 3], 3)
    );

    let response = remove_solution_as(&pool, &people.jose, 1).await;

    assert_sent_to(&response, REMOVED);
    for reader in [None, Some(&people.jose)] {
        let page = read_as(&pool, "/api/v1/solutions/1", reader).await;
        assert_eq!(page.status, StatusCode::NOT_FOUND);
        for problem in 1..=3 {
            assert_eq!(
                solutions_and_count_of(&pool, problem, reader).await,
                (vec![], 0)
            );
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_leaves_a_record_with_no_content_and_takes_its_reports(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let report = NewReport::for_reason("other").saying("Dice «Mapa de la basura»");
    with_report(&pool, PostNumber::solution(1), report).await;

    remove_solution_as(&pool, &people.jose, 1).await;

    let records = records(&pool).await;
    assert_eq!(records.len(), 1);
    // Every column there is, so one that held the Repository would show.
    let mut record = records[0].as_object().unwrap().clone();
    for date in ["posted_at", "removed_at"] {
        assert!(record.remove(date).unwrap().is_string(), "{date}");
    }
    assert_eq!(
        Value::Object(record),
        json!({
            "kind": "solution",
            "number": 1,
            "posted_by": people.jose.member.id().as_uuid().to_string(),
            "removed_reason": null,
            "hidden_at": null,
            "hidden_reason": null,
        })
    );
    let reports: i64 = sqlx::query_scalar("SELECT count(*) FROM reports")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(reports, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_takes_its_votes_and_leaves_those_of_another_solution(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 1, CUTS).await;
    for (member, solution) in [(&people.ana, 1), (&people.jose, 1), (&people.jose, 2)] {
        vote_on_solution_as(&pool, member, solution, "").await;
    }
    assert_eq!(count(&pool, "solution_votes").await, 3);

    remove_solution_as(&pool, &people.jose, 1).await;

    assert_eq!(count(&pool, "solution_votes").await, 1);
    let other = read_as(&pool, "/api/v1/solutions/2", None).await;
    assert_eq!(other.body["votes"], 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_repository_is_posted_again_right_after_and_takes_a_new_number(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    remove_solution_as(&pool, &people.jose, 1).await;

    let again = propose(&pool, &people.jose, 1, MAP).await;

    assert_sent_to(
        &again,
        "/problemas/1-falta-alumbrado-en-el-parque?aviso=solucion-publicada",
    );
    assert_eq!(solutions_and_count_of(&pool, 1, None).await, (vec![2], 1));
    let first = read_as(&pool, "/api/v1/solutions/1", None).await;
    assert_eq!(first.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_solution_and_its_statements_stay(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 1, CUTS).await;

    remove_solution_as(&pool, &people.jose, 1).await;

    assert_eq!(solutions_and_count_of(&pool, 1, None).await, (vec![2], 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_is_removed_and_its_record_keeps_the_hide_without_its_note(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    hide_solution(&pool, 1, "spam", Some("Vende")).await;

    let response = remove_solution_as(&pool, &people.jose, 1).await;

    assert_sent_to(&response, REMOVED);
    let record = records(&pool).await.remove(0);
    assert_eq!(record["hidden_reason"], "spam");
    assert!(record["hidden_at"].is_string());
    assert!(!record.to_string().contains("Vende"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_poster_and_one_on_an_older_consent_remove_theirs(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    block(&pool, &people.jose, "spam").await;
    consent_to_the_older_notice(&pool, &people.jose).await;

    let response = remove_solution_as(&pool, &people.jose, 1).await;

    assert_sent_to(&response, REMOVED);
    assert_eq!(solutions_and_count_of(&pool, 1, None).await, (vec![], 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn pressing_twice_is_the_same_success_and_leaves_one_record(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;

    remove_solution_as(&pool, &people.jose, 1).await;
    let again = remove_solution_as(&pool, &people.jose, 1).await;

    assert_sent_to(&again, REMOVED);
    assert_eq!(records(&pool).await.len(), 1);
}

// Who may not.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_refused_even_one_who_said_what_it_addresses(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    say(&pool, &people.ana, 1, 2).await;

    let response = remove_solution_as(&pool, &people.ana, 1).await;

    assert_sent_to(&response, "/soluciones/1");
    assert_eq!(problems_and_count_of(&pool, 1, None).await, (vec![1, 2], 2));
    assert_eq!(records(&pool).await, Vec::<Value>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_by_nobody_and_a_number_none_has_are_no_solution(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    // The Problem with the same number does not stand in for a Solution.
    let none = remove_solution_as(&pool, &people.ana, 2).await;
    leave_solutions_posted_by_nobody(&pool).await;

    let nobodys = remove_solution_as(&pool, &people.jose, 1).await;

    assert_sent_to(&none, "/soluciones/2");
    assert_sent_to(&nobodys, "/soluciones/1");
    assert_eq!(problems_and_count_of(&pool, 1, None).await, (vec![1], 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn logged_out_it_leads_to_the_login_and_from_another_origin_it_is_refused(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let uri = "/api/v1/solutions/1/remove";

    let logged_out = press(&pool, uri, "", None).await;
    let cross_site = press_from_another_site(&pool, uri, "", Some(&people.jose.cookie)).await;

    assert_sent_to(&logged_out, "/entrar?destino=solucion-1");
    assert_eq!(cross_site.status, StatusCode::FORBIDDEN);
    assert_eq!(problems_and_count_of(&pool, 1, None).await, (vec![1], 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_that_is_not_a_number_is_a_plain_404(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;

    for number in ["uno", "01", "-1", "1-mapa-de-la-basura"] {
        let uri = format!("/api/v1/solutions/{number}/remove");
        let response = press(&pool, &uri, "", Some(&people.jose.cookie)).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{number}");
    }
}

// At the same time as something else.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn of_two_presses_at_once_one_removes_it_and_both_are_told_so(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let mut other = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM solutions FOR UPDATE")
        .execute(&mut *other)
        .await
        .unwrap();

    let (first, second, ()) = tokio::join!(
        remove_solution_as(&pool, &people.jose, 1),
        remove_solution_as(&pool, &people.jose, 1),
        async {
            until_a_statement_waits(&pool).await;
            other.commit().await.unwrap();
        }
    );

    assert_sent_to(&first, REMOVED);
    assert_sent_to(&second, REMOVED);
    assert_eq!(records(&pool).await.len(), 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_removed_while_a_member_says_what_it_addresses_is_not_available(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    let mut removal = pool.begin().await.unwrap();
    delete_solution_row(&mut *removal, 1).await;

    let (said, ()) = tokio::join!(say_addresses_as(&pool, &people.ana, 2, 1), async {
        until_a_statement_waits(&pool).await;
        removal.commit().await.unwrap();
    });

    assert!(
        said.header(header::LOCATION)
            .contains("error=solucion-no-disponible"),
        "{}",
        said.header(header::LOCATION)
    );
    assert_eq!(solutions_and_count_of(&pool, 2, None).await, (vec![], 0));
}

// What the record is for.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_and_removed_still_counts_toward_the_daily_cap(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    remove_solution_as(&pool, &people.jose, 1).await;
    // The second of his first day, posted an hour ago and removed too.
    propose(&pool, &people.jose, 1, CUTS).await;
    let_solutions_age(&pool, Duration::HOUR).await;
    remove_solution_as(&pool, &people.jose, 2).await;

    let third = propose(&pool, &people.jose, 1, MAP).await;

    let location = third.header(header::LOCATION);
    assert!(
        location.contains("error=limite-primer-dia&horas="),
        "{location}"
    );
    assert_eq!(solutions_and_count_of(&pool, 1, None).await, (vec![], 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_forgets_the_poster_once_the_solution_was_posted_more_than_a_day_ago(
    pool: PgPool,
) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 1, CUTS).await;
    remove_solution_as(&pool, &people.jose, 1).await;
    remove_solution_as(&pool, &people.ana, 2).await;
    date_record_of(&pool, 1, Duration::hours(24) + Duration::MINUTE).await;
    date_record_of(&pool, 2, Duration::hours(23) + Duration::minutes(59)).await;
    let mut expected = records(&pool).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    expected[0]["posted_by"] = Value::Null;
    assert_eq!(records(&pool).await, expected);
    assert!(expected[1]["posted_by"].is_string());
    // Nothing says any more that it was his.
    assert_sent_to(
        &remove_solution_as(&pool, &people.jose, 1).await,
        "/soluciones/1",
    );
}

// Across the two kinds.

/// The cleanup of the records of `refused` fails, while a **Post** of each kind, both numbered 1,
/// left one old enough to forget its poster.
async fn assert_only_the_other_kind_is_forgotten(pool: &PgPool, refused: PostKind) {
    let ana = logged_in_member(pool, "Ana").await;
    for post in [PostNumber::problem(1), PostNumber::solution(1)] {
        with_record(pool, post, Some(&ana), Duration::HOUR).await;
    }
    date_record_of(pool, 1, Duration::hours(24) + Duration::MINUTE).await;
    refuse_to_forget_posters(pool, refused).await;

    let outcome = api::clean_up(pool, &common::empty_store(), &common::block_list_key()).await;

    assert!(outcome.is_err());
    let records = records(pool).await;
    assert_eq!(records.len(), 2);
    for record in records {
        let kept = record["kind"] == refused.name();
        assert_eq!(record["posted_by"].is_string(), kept, "{record}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_solutions_records_forget_their_posters_when_the_problems_cannot(pool: PgPool) {
    assert_only_the_other_kind_is_forgotten(&pool, PostKind::Problem).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_problems_records_forget_their_posters_when_the_solutions_cannot(pool: PgPool) {
    assert_only_the_other_kind_is_forgotten(&pool, PostKind::Solution).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_a_problem_takes_the_statements_about_it_and_leaves_its_solutions(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    propose(&pool, &people.ana, 2, CUTS).await;
    // The second Solution addresses the first Problem too.
    say(&pool, &people.jose, 2, 1).await;
    assert_eq!(
        solutions_and_count_of(&pool, 1, None).await,
        (vec![1, 2], 2)
    );

    remove_the_problem(&pool, &people.ana).await;

    assert_eq!(problems_and_count_of(&pool, 1, None).await, (vec![], 0));
    let second = read_as(&pool, "/api/v1/solutions/2", None).await;
    assert_eq!(second.body["problemCount"], 1);
    assert_eq!(second.body["problems"][0]["number"], 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_kind_leaves_the_others_count_while_hidden_for_its_poster_too(pool: PgPool) {
    let people = joses_solution_of_anas_problem(&pool).await;
    say(&pool, &people.ana, 1, 2).await;

    hide_the_first(&pool).await;

    for reader in [None, Some(&people.ana), Some(&people.jose)] {
        assert_eq!(problems_and_count_of(&pool, 1, reader).await, (vec![2], 1));
    }
    // Their own page still shows to its poster, with its Solutions.
    assert_eq!(
        solutions_and_count_of(&pool, 1, Some(&people.ana)).await,
        (vec![1], 1)
    );

    hide_solution(&pool, 1, "spam", Some("Vende")).await;

    for reader in [None, Some(&people.ana), Some(&people.jose)] {
        assert_eq!(solutions_and_count_of(&pool, 2, reader).await, (vec![], 0));
    }
    assert_eq!(
        problems_and_count_of(&pool, 1, Some(&people.jose)).await,
        (vec![2], 1)
    );
}

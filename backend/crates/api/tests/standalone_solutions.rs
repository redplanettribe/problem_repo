//! A **Member** posting a **Solution** that starts from its **Repository** and not from a
//! **Problem's** page, on a freshly migrated Postgres per test with the sample **Repositories** in
//! the hosts' place: the check with no **Problem**, the two reads its pages ask, and the post for
//! the **Problem** chosen.
//!
//! What both ways in share is tested in full in `proposing.rs` and `posting_solutions.rs`. Time
//! moves by rewriting rows; nothing sleeps. What is left in the logs is in
//! `standalone_solution_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use domain::problems::PostNumber;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, NewSolution, TestResponse, assert_sent_to, block, check_repository_as,
    check_standalone_as, consent_to_the_notice_in_force, consent_to_the_older_notice, count,
    delete_problem_row, end_first_day_of, hide_problem, hide_solution, let_repository_checks_age,
    let_solutions_age, let_statements_age, logged_in_member, percent_encoded,
    post_standalone_solution_as, press, proposal_as, read, read_as, standalone_proposal_as,
    until_a_statement_waits, with_checks, with_problem, with_solutions, with_solutions_by_nobody,
    write_hide,
};

const CHECK: &str = "/api/v1/solutions/check";
const POST: &str = "/api/v1/solutions";
const POSTING: &str = "/api/v1/solutions/posting";

/// Sample **Repositories** (CONTRIBUTING.md): one with a licence, one without, one that is
/// missing and one whose host never answers.
const PUBLIC: &str = "https://github.com/minka-ec/mapa-basura";
const UNLICENSED: &str = "https://codeberg.org/minka-ec/cortes-de-agua";
const MISSING: &str = "https://github.com/minka-ec/no-existe";
const UNANSWERED: &str = "https://github.com/minka-ec/sin-respuesta";

/// Where the form for [`PUBLIC`] is.
const FORM: &str =
    "/publicar/solucion/formulario?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura";

/// What [`filled`] types, as a refusal carries it back to the form, but the **Problem**.
const TYPED: &str =
    "name=Mapa%20de%20la%20basura&description=Muestra%20el%20cami%C3%B3n.&category=otro";

/// The page of the **Solution** numbered 1, once [`filled`] is posted.
const ITS_PAGE: &str = "/soluciones/1-mapa-de-la-basura";

/// How long ago the posts that fill a day's cap were made: 20 and a half hours before they leave
/// it.
const EARLIER_TODAY: Duration = Duration::minutes(3 * 60 + 30);

/// José, logged in, and two **Problems**, numbered 1 and 2, posted by Ana.
async fn jose_and_anas_problems(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    for title in ["Falta alumbrado en el parque", "No pasa el bus"] {
        with_problem(pool, &ana, NewProblem::titled(title).described("Así.")).await;
    }
    logged_in_member(pool, "José").await
}

/// `member` gives `repository` in the first step.
async fn check(pool: &PgPool, member: &LoggedIn, repository: &str) -> TestResponse {
    let body = format!("repository={}", percent_encoded(repository));
    check_standalone_as(pool, member, &body).await
}

/// The whole form for `repository`, every rule of the text kept, with `problem` chosen.
fn filled(repository: &str, problem: &str) -> String {
    form(repository, problem, "Mapa de la basura")
}

/// The same with `name` for its name.
fn form(repository: &str, problem: &str, name: &str) -> String {
    format!(
        "repository={}&name={}&description=Muestra+el+cami%C3%B3n.&where_to_use=&category=otro&problem={problem}",
        percent_encoded(repository),
        percent_encoded(name),
    )
}

/// `member` posts [`PUBLIC`] for the **Problem** `problem`.
async fn post(pool: &PgPool, member: &LoggedIn, problem: &str) -> TestResponse {
    post_standalone_solution_as(pool, member, &filled(PUBLIC, problem)).await
}

/// The browser is back at the first step with `error`.
fn assert_at_step_one(response: &TestResponse, error: &str) {
    assert_sent_to(response, &format!("/publicar/solucion?error={error}"));
}

/// The browser is back at the **Problem** of the form with what [`filled`] types, `number` being
/// one nobody can see.
fn assert_problem_unavailable(response: &TestResponse, number: &str) {
    let form = format!("{FORM}&error=problema-no-disponible&{TYPED}&problem={number}#problema");
    assert_sent_to(response, &form);
}

fn assert_posted(response: &TestResponse) {
    assert_sent_to(response, &format!("{ITS_PAGE}?aviso=solucion-publicada"));
}

/// How many **Solutions** are stored, and how many statements that one addresses a **Problem**.
async fn stored(pool: &PgPool) -> (i64, i64) {
    (
        count(pool, "solutions").await,
        count(pool, "solution_addresses_problem").await,
    )
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_public_repository_new_to_the_site_leads_to_the_form_with_its_own_address(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;

    let response = check(&pool, &jose, "github.com/Minka-EC/mapa-basura.git").await;

    assert_sent_to(&response, FORM);
    assert_eq!(count(&pool, "repository_checks").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_refusal_of_a_repository_returns_to_step_one_with_the_code_of_a_problems_page(
    pool: PgPool,
) {
    let jose = logged_in_member(&pool, "José").await;

    for typed in ["https://bitbucket.org/minka-ec/mapa-basura", "un mapa", ""] {
        assert_at_step_one(&check(&pool, &jose, typed).await, "repositorio-otro-sitio");
    }
    let no_field = check_standalone_as(&pool, &jose, "").await;
    assert_at_step_one(&no_field, "repositorio-otro-sitio");
    assert_eq!(count(&pool, "repository_checks").await, 0);

    let missing = check(&pool, &jose, MISSING).await;
    let unanswered = check(&pool, &jose, UNANSWERED).await;

    assert_at_step_one(&missing, "repositorio-no-encontrado");
    assert_at_step_one(&unanswered, "repositorio-sin-respuesta");
    assert_eq!(count(&pool, "repository_checks").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repository_that_is_a_solution_leads_to_its_page_and_a_hidden_one_is_refused(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, "1").await;

    // José is at the cap of one a minute, which refuses no Repository that is one already.
    for member in [&vecina, &jose] {
        let already = check(&pool, member, PUBLIC).await;
        assert_sent_to(&already, &format!("{ITS_PAGE}#otro-problema"));
    }
    hide_solution(&pool, 1, "spam", None).await;
    for member in [&vecina, &jose] {
        let hidden = check(&pool, member, PUBLIC).await;
        assert_at_step_one(&hidden, "solucion-no-disponible");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn checks_with_a_problem_and_without_one_count_toward_the_same_20_a_day(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    with_checks(&pool, &jose, 18, EARLIER_TODAY).await;
    let body = format!("repository={}", percent_encoded(PUBLIC));

    let nineteenth = check_repository_as(&pool, &jose, 1, &body).await;
    let twentieth = check(&pool, &jose, PUBLIC).await;
    let next = check(&pool, &jose, PUBLIC).await;
    let next_on_a_problem = check_repository_as(&pool, &jose, 1, &body).await;

    assert_eq!(nineteenth.status, StatusCode::SEE_OTHER);
    assert_sent_to(&twentieth, FORM);
    assert_at_step_one(&next, "limite-comprobaciones&horas=21");
    assert_sent_to(
        &next_on_a_problem,
        "/problemas/1-falta-alumbrado-en-el-parque?error=limite-comprobaciones&horas=21#proponer",
    );
    assert_eq!(count(&pool, "repository_checks").await, 20);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_form_reads_the_members_own_check_of_the_last_hour_whichever_page_it_was_made_on(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    let lapsed = json!({ "refusal": "repositorio-vencido", "repository": null, "solution": null });
    let shown = json!({
        "refusal": null,
        "repository": {
            "host": "github.com",
            "path": "minka-ec/mapa-basura",
            "licence": "AGPL-3.0",
        },
        "solution": null,
    });
    check(&pool, &jose, PUBLIC).await;

    assert_eq!(
        standalone_proposal_as(&pool, &jose, PUBLIC).await.body,
        shown
    );
    assert_eq!(proposal_as(&pool, &jose, 1, PUBLIC).await.body, shown);
    assert_eq!(
        standalone_proposal_as(&pool, &vecina, PUBLIC).await.body,
        lapsed
    );
    assert_eq!(
        standalone_proposal_as(&pool, &jose, "no").await.body,
        lapsed
    );
    let_repository_checks_age(&pool, Duration::HOUR).await;
    assert_eq!(
        standalone_proposal_as(&pool, &jose, PUBLIC).await.body,
        lapsed
    );
    let logged_out = read(&pool, "/api/v1/solutions/proposal?repository=", None).await;
    assert_eq!(logged_out.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_form_names_the_solution_the_repository_became_since_unless_it_is_hidden(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, "1").await;

    let seen = standalone_proposal_as(&pool, &jose, PUBLIC).await.body;
    hide_solution(&pool, 1, "spam", None).await;
    let hidden = standalone_proposal_as(&pool, &jose, PUBLIC).await.body;

    assert_eq!(seen["refusal"], Value::Null);
    assert_eq!(seen["solution"]["number"], 1);
    assert_eq!(
        hidden,
        json!({ "refusal": "solucion-no-disponible", "repository": null, "solution": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_is_posted_for_the_problem_chosen_and_both_reads_show_it(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let response = post(&pool, &jose, "2").await;

    assert_posted(&response);
    assert_eq!(stored(&pool).await, (1, 1));
    let one = read_as(&pool, "/api/v1/solutions/1", None).await.body;
    assert_eq!(one["name"], "Mapa de la basura");
    assert_eq!(one["repository"]["path"], "minka-ec/mapa-basura");
    assert_eq!(one["problems"].as_array().unwrap().len(), 1);
    assert_eq!(one["problems"][0]["number"], 2);
    let of_problem = |number| format!("/api/v1/problems/{number}/solutions");
    let chosen = read_as(&pool, &of_problem(2), None).await.body;
    let other = read_as(&pool, &of_problem(1), None).await.body;
    assert_eq!(chosen["solutions"][0]["number"], 1);
    assert_eq!(other["solutions"], json!([]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_no_problem_or_one_nobody_sees_nothing_is_stored_and_the_form_is_back_with_its_code(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    hide_problem(&pool, 1, "spam", None).await;
    delete_problem_row(&pool, 2).await;

    for (none, back) in [
        ("", ""),
        ("+", ""),
        ("uno", "&problem=uno"),
        ("0", "&problem=0"),
    ] {
        let response = post(&pool, &jose, none).await;
        let form = format!("{FORM}&error=problema&{TYPED}{back}#problema");
        assert_sent_to(&response, &form);
    }
    let no_field = format!("repository={}&name=Mapa", percent_encoded(PUBLIC));
    let no_field = post_standalone_solution_as(&pool, &jose, &no_field).await;
    assert_sent_to(
        &no_field,
        &format!("{FORM}&error=problema&name=Mapa#problema"),
    );
    for (what, number) in [("Hidden", "1"), ("Removed", "2"), ("unknown", "99")] {
        let response = post(&pool, &jose, number).await;
        assert_problem_unavailable(&response, number);
        assert_eq!(stored(&pool).await, (0, 0), "{what}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_hidden_while_the_solution_is_posted_leaves_nothing_stored(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let mut hiding = pool.begin().await.unwrap();
    write_hide(&mut *hiding, PostNumber::problem(1)).await;

    let (response, ()) = tokio::join!(post(&pool, &jose, "1"), async {
        until_a_statement_waits(&pool).await;
        hiding.commit().await.unwrap();
    });

    assert_problem_unavailable(&response, "1");
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_the_members_own_check_of_the_last_hour_it_is_back_to_step_one(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;

    // With a Problem and with none: there is no form to go back to without a check.
    for problem in ["1", "", "99"] {
        let unchecked = post(&pool, &jose, problem).await;
        assert_at_step_one(&unchecked, "repositorio-vencido");
    }
    check(&pool, &vecina, PUBLIC).await;
    let checked_by_another = post(&pool, &jose, "1").await;
    let_repository_checks_age(&pool, Duration::HOUR).await;
    let lapsed = post(&pool, &vecina, "1").await;
    let no_address = post_standalone_solution_as(&pool, &vecina, &filled("no", "1")).await;

    for response in [checked_by_another, lapsed, no_address] {
        assert_at_step_one(&response, "repositorio-vencido");
    }
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_text_that_breaks_a_rule_returns_to_the_form_with_its_code_and_every_field_typed(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let typed = "name=+&description=Uno%0D%0ADos+%26+tres&where_to_use=mapa.example.org\
                 &category=salud&category=otro&tags=agua%2C+luz&q=bus&problem=2&filled_from=1";
    let body = format!("repository={}&{typed}", percent_encoded(PUBLIC));
    let response = post_standalone_solution_as(&pool, &jose, &body).await;

    let back = "name=%20&description=Uno%0D%0ADos%20%26%20tres&where_to_use=mapa.example.org\
                &tags=agua%2C%20luz&q=bus&category=salud&category=otro&problem=2&filled_from=1";
    assert_sent_to(&response, &format!("{FORM}&error=nombre&{back}"));
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refusal_carries_the_longest_description_back_and_no_text_that_an_address_cannot_hold(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    let post = async |description: &str| {
        let form = format!(
            "repository={}&description={}&category=otro&problem=2",
            percent_encoded(PUBLIC),
            percent_encoded(description),
        );
        post_standalone_solution_as(&pool, &jose, &form).await
    };

    let longest = "El camión no pasó y ".repeat(250);
    let kept = post(&longest).await;
    let too_long = post(&"🚌".repeat(5000)).await;

    let description = percent_encoded(&longest);
    assert_sent_to(
        &kept,
        &format!("{FORM}&error=nombre&description={description}&category=otro&problem=2"),
    );
    assert_sent_to(
        &too_long,
        &format!("{FORM}&error=nombre&category=otro&problem=2&incompleto=1"),
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repeat_within_10_minutes_answers_as_the_first_did_and_leaves_one_solution(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let first = post(&pool, &jose, "1").await;
    let_statements_age(&pool, Duration::minutes(9)).await;
    // The page is the stored Solution's, whatever name was typed the second time.
    let renamed = form(PUBLIC, "1", "Otro nombre");
    let repeat = post_standalone_solution_as(&pool, &jose, &renamed).await;
    let_statements_age(&pool, Duration::MINUTE).await;
    let later = post(&pool, &jose, "1").await;
    let for_another = post(&pool, &jose, "2").await;

    assert_posted(&first);
    assert_posted(&repeat);
    for already in [later, for_another] {
        assert_sent_to(&already, &format!("{ITS_PAGE}#otro-problema"));
    }
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_form_sent_twice_at_once_leaves_one_solution_and_two_successes(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    let (one, other) = tokio::join!(post(&pool, &jose, "1"), post(&pool, &jose, "1"));

    assert_posted(&one);
    assert_posted(&other);
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repository_hidden_as_a_solution_between_the_steps_is_refused(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;
    post(&pool, &jose, "1").await;
    hide_solution(&pool, 1, "spam", None).await;

    let hidden = post(&pool, &jose, "1").await;

    assert_at_step_one(&hidden, "solucion-no-disponible");
}

/// What the pages are told of `member`: whether they may post, and the wait of their checks.
async fn told(pool: &PgPool, member: &LoggedIn) -> (Value, Value) {
    let read = read_as(pool, POSTING, Some(member)).await;
    assert_eq!(read.status, StatusCode::OK);
    (
        read.body["posting"].clone(),
        read.body["checksWait"].clone(),
    )
}

/// `member`, at the cap `refusal`, is refused at both steps with `error` for [`UNLICENSED`], new
/// to the site and checked before, and told of the cap.
async fn assert_closed(pool: &PgPool, member: &LoggedIn, error: &str, refusal: &str, wait: &Value) {
    let before = stored(pool).await;

    let first_step = check(pool, member, UNLICENSED).await;
    let second_step = post_standalone_solution_as(pool, member, &filled(UNLICENSED, "1")).await;

    assert_at_step_one(&first_step, error);
    assert_at_step_one(&second_step, error);
    assert_eq!(stored(pool).await, before);
    let (posting, _) = told(pool, member).await;
    assert_eq!(posting, json!({ "refusal": refusal, "wait": wait }));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_posting_cap_refuses_both_steps_and_the_read_says_which_and_the_wait(pool: PgPool) {
    let jose = jose_and_anas_problems(&pool).await;
    let otra = |ago| NewSolution::named("Otra").posted_ago(ago);
    check(&pool, &jose, PUBLIC).await;

    // Posted here, it counts as one posted on a Problem's page does.
    assert_posted(&post(&pool, &jose, "1").await);
    assert_closed(
        &pool,
        &jose,
        "limite-minuto&minutos=1",
        "perMinute",
        &json!({ "minutes": 1 }),
    )
    .await;

    let_solutions_age(&pool, EARLIER_TODAY).await;
    with_solutions(&pool, &jose, 1, &otra(EARLIER_TODAY), 1).await;
    let hours = json!({ "hours": 21 });
    assert_closed(
        &pool,
        &jose,
        "limite-primer-dia&horas=21",
        "firstDay",
        &hours,
    )
    .await;

    end_first_day_of(&pool, &jose).await;
    with_solutions(&pool, &jose, 3, &otra(EARLIER_TODAY), 1).await;
    assert_closed(&pool, &jose, "limite-diario&horas=21", "perDay", &hours).await;

    let vecina = logged_in_member(&pool, "Vecina").await;
    with_solutions_by_nobody(&pool, 195, &otra(EARLIER_TODAY)).await;
    assert_closed(&pool, &vecina, "limite-sitio&horas=21", "siteWide", &hours).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_read_is_open_with_every_category_and_tells_the_checks_used_up_apart(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let open = json!({ "refusal": null, "wait": null });

    let read_first = read_as(&pool, POSTING, Some(&jose)).await.body;
    let categories = read(&pool, "/api/v1/problems/categories", None).await.body;
    assert!(!categories.as_array().unwrap().is_empty());
    assert_eq!(
        read_first,
        json!({ "posting": open, "checksWait": null, "categories": categories })
    );

    with_checks(&pool, &jose, 20, EARLIER_TODAY).await;
    assert_eq!(told(&pool, &jose).await, (open, json!({ "hours": 21 })));

    block(&pool, &jose, "spam").await;
    let blocked = json!({ "refusal": "blocked", "wait": null });
    assert_eq!(told(&pool, &jose).await, (blocked, Value::Null));

    let logged_out = read(&pool, POSTING, None).await;
    assert_eq!(logged_out.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nobody_logged_in_an_older_consent_and_a_block_are_answered_first_at_both_steps(
    pool: PgPool,
) {
    let jose = jose_and_anas_problems(&pool).await;
    check(&pool, &jose, PUBLIC).await;

    for uri in [CHECK, POST] {
        let logged_out = press(&pool, uri, filled(PUBLIC, "1"), None).await;
        assert_sent_to(&logged_out, "/entrar?destino=publicar-solucion");
    }
    consent_to_the_older_notice(&pool, &jose).await;
    for response in [
        check(&pool, &jose, PUBLIC).await,
        post(&pool, &jose, "1").await,
    ] {
        assert_sent_to(&response, "/privacidad/aceptar");
    }
    consent_to_the_notice_in_force(&pool, &jose).await;
    block(&pool, &jose, "spam").await;
    for response in [
        check(&pool, &jose, PUBLIC).await,
        post(&pool, &jose, "1").await,
    ] {
        assert_at_step_one(&response, "bloqueado");
    }
    assert_eq!(stored(&pool).await, (0, 0));
    assert_eq!(count(&pool, "repository_checks").await, 1);
}

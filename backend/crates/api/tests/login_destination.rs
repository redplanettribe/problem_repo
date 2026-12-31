//! A login on the way somewhere, on a freshly migrated Postgres per test: the login form passes
//! on a destination's code, the login attempt keeps it only when it is on the fixed list, and
//! the person lands on it once logged in, through the **Login code**, the **Username** and
//! consent steps. The posting form (spec #202), and the list ordered by **Votes** and one
//! **Problem's** page, where a person logs in on the way to voting (spec #237); and the
//! block on that page that proposes a **Solution**, and a **Solution's** own page (spec #333);
//! and the form that posts a **Solution** from no **Problem's** page, and the list of
//! **Solutions** ordered by **Votes**, and the block on a **Solution's** page that says it
//! addresses another **Problem** (spec #402); and the form for a **Comment** and one **Comment**,
//! under a **Post** of either kind (spec #480).
//!
//! A test walks every step through the router and reads the code its app sent from the
//! `Recording` sender, never from a log. Time moves by rewriting rows; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::{StatusCode, header};
use sqlx::PgPool;
use time::Duration;

use common::{
    NewProblem, PROBLEM, SOLUTION, Site, TestResponse, ana_and_two_posts, comment_vote_uri,
    constraint_broken, count, let_login_code_sends_age, logged_in_member, press,
    set_login_destination, with_comment, with_login_destination_of_a_newer_version,
    with_problem_by_nobody, with_reply,
};

const SEND: &str = "/api/v1/login/codes";
const CHECK: &str = "/api/v1/login/attempt/code";
const BECOME_MEMBER: &str = "/api/v1/members";

/// Both boxes ticked, as a browser posts them.
const BOTH_BOXES: &str = "&is_15_or_older=on&accepts_privacy_notice=on";

/// A browser with no cookies asks for a code for `email` with `fields` after the address, as
/// the login form posts them, and answers the `Cookie` header it sends from then on.
async fn ask_for_code(site: &Site, email: &str, fields: &str) -> String {
    let body = format!("email={}{fields}", email.replace('@', "%40"));
    let response = press(site, SEND, body, None).await;
    assert_eq!(response.header(header::LOCATION), "/entrar/codigo");
    let pair = response
        .header(header::SET_COOKIE)
        .split(';')
        .next()
        .unwrap();
    pair.to_owned()
}

/// The browser whose login cookie is `cookie` types the code that was sent to `email`.
async fn type_the_code(site: &Site, cookie: &str, email: &str) -> TestResponse {
    let code = site.emails.last_code_sent_to(email).unwrap();
    press(site, CHECK, format!("code={code}"), Some(cookie)).await
}

/// The browser whose login cookie is `cookie` picks `username` and ticks both boxes.
async fn pick(site: &Site, cookie: &str, username: &str) -> TestResponse {
    let body = format!("username={username}{BOTH_BOXES}");
    press(site, BECOME_MEMBER, body, Some(cookie)).await
}

/// The browser is logged in and sent to `location`.
fn assert_logged_in_at(response: &TestResponse, location: &str) {
    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header(header::LOCATION), location);
    let cookies = response.headers.get_all(header::SET_COOKIE);
    assert!(
        cookies
            .iter()
            .any(|cookie| cookie.to_str().unwrap().starts_with("__Host-session=")),
        "no session cookie"
    );
}

/// The destination every stored login attempt keeps, in no particular order.
async fn stored_destinations(pool: &PgPool) -> Vec<Option<String>> {
    sqlx::query_scalar("SELECT destination FROM login_attempts")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Long enough for the minute to pass in which an address may be sent only one code.
const PAST_THE_ADDRESS_CAP: Duration = Duration::minutes(2);

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_returning_member_on_the_way_to_post_lands_on_the_posting_form(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let cookie = ask_for_code(&site, &vecina.email, "&destination=publicar").await;

    let response = type_the_code(&site, &cookie, &vecina.email).await;

    assert_logged_in_at(&response, "/publicar");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_member_on_the_way_to_post_lands_on_the_posting_form_once_they_consent(pool: PgPool) {
    let site = Site::new(&pool);
    let cookie = ask_for_code(&site, "ana@example.test", "&destination=publicar").await;
    let checked = type_the_code(&site, &cookie, "ana@example.test").await;
    assert_eq!(checked.header(header::LOCATION), "/entrar/nombre");

    let response = pick(&site, &cookie, "Ana").await;

    assert_logged_in_at(&response, "/publicar");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_person_another_browser_made_a_member_first_lands_on_the_posting_form(pool: PgPool) {
    let site = Site::new(&pool);
    let first = ask_for_code(&site, "ana@example.test", "").await;
    type_the_code(&site, &first, "ana@example.test").await;
    let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    let second = ask_for_code(&site, "ana@example.test", "&destination=publicar").await;
    type_the_code(&site, &second, "ana@example.test").await;
    let became = pick(&site, &first, "Ana").await;
    assert_logged_in_at(&became, "/?aviso=bienvenida");

    let response = pick(&site, &second, "otro_nombre").await;

    assert_logged_in_at(&response, "/publicar");
}

/// The destinations of a login on the way to voting, each with the page it lands on.
const ON_THE_WAY_TO_VOTE: [(&str, &str); 3] = [
    ("problema-12", "/problemas/12"),
    ("solucion-12", "/soluciones/12"),
    ("mas-votados", "/problemas?orden=votos"),
];

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_returning_member_on_the_way_to_vote_lands_where_the_vote_was(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;

    for (code, page) in ON_THE_WAY_TO_VOTE {
        let cookie = ask_for_code(&site, &vecina.email, &format!("&destination={code}")).await;

        let response = type_the_code(&site, &cookie, &vecina.email).await;

        assert_logged_in_at(&response, page);
        let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_member_on_the_way_to_vote_lands_where_the_vote_was_once_they_consent(pool: PgPool) {
    let site = Site::new(&pool);

    for (index, (code, page)) in ON_THE_WAY_TO_VOTE.into_iter().enumerate() {
        let email = format!("ana{index}@example.test");
        let cookie = ask_for_code(&site, &email, &format!("&destination={code}")).await;
        type_the_code(&site, &cookie, &email).await;

        let response = pick(&site, &cookie, &format!("Ana{index}")).await;

        assert_logged_in_at(&response, page);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_on_the_way_to_propose_a_solution_lands_on_the_block_of_the_problems_page(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let returning = ask_for_code(&site, &vecina.email, "&destination=solucion-para-12").await;
    let new = ask_for_code(&site, "ana@example.test", "&destination=solucion-para-12").await;
    type_the_code(&site, &new, "ana@example.test").await;

    let returned = type_the_code(&site, &returning, &vecina.email).await;
    let consented = pick(&site, &new, "Ana").await;

    assert_logged_in_at(&returned, "/problemas/12#proponer");
    assert_logged_in_at(&consented, "/problemas/12#proponer");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_on_the_way_to_edit_a_solution_lands_on_its_page(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let cookie = ask_for_code(&site, &vecina.email, "&destination=solucion-12").await;

    let returned = type_the_code(&site, &cookie, &vecina.email).await;

    assert_logged_in_at(&returned, "/soluciones/12");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_on_the_way_to_say_a_solution_addresses_another_problem_lands_on_its_block(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let returning = ask_for_code(&site, &vecina.email, "&destination=otro-problema-12").await;
    let new = ask_for_code(&site, "ana@example.test", "&destination=otro-problema-12").await;
    type_the_code(&site, &new, "ana@example.test").await;

    let returned = type_the_code(&site, &returning, &vecina.email).await;
    let consented = pick(&site, &new, "Ana").await;

    assert_logged_in_at(&returned, "/soluciones/12#otro-problema");
    assert_logged_in_at(&consented, "/soluciones/12#otro-problema");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_on_the_way_to_post_a_solution_lands_on_its_form(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let cookie = ask_for_code(&site, &vecina.email, "&destination=publicar-solucion").await;

    let returned = type_the_code(&site, &cookie, &vecina.email).await;

    assert_logged_in_at(&returned, "/publicar/solucion");
}

/// The destinations of a login on the way to commenting, each with the address it lands on. No
/// test here stores a **Post** or a **Comment**: the address is built from the code alone.
const ON_THE_WAY_TO_COMMENT: [(&str, &str); 4] = [
    ("problema-12-comentar", "/problemas/12#comentar"),
    ("solucion-12-comentar", "/soluciones/12#comentar"),
    ("problema-12-comentario-57", "/problemas/12/comentarios/57"),
    ("solucion-12-comentario-57", "/soluciones/12/comentarios/57"),
];

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_returning_member_on_the_way_to_comment_lands_on_the_form_or_the_comment(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;

    for (code, page) in ON_THE_WAY_TO_COMMENT {
        let cookie = ask_for_code(&site, &vecina.email, &format!("&destination={code}")).await;

        let response = type_the_code(&site, &cookie, &vecina.email).await;

        assert_logged_in_at(&response, page);
        let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_new_member_on_the_way_to_comment_lands_on_the_form_or_the_comment_once_they_consent(
    pool: PgPool,
) {
    let site = Site::new(&pool);

    for (index, (code, page)) in ON_THE_WAY_TO_COMMENT.into_iter().enumerate() {
        let email = format!("ana{index}@example.test");
        let cookie = ask_for_code(&site, &email, &format!("&destination={code}")).await;
        type_the_code(&site, &cookie, &email).await;

        let response = pick(&site, &cookie, &format!("Ana{index}")).await;

        assert_logged_in_at(&response, page);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_on_the_way_to_vote_casts_nothing(pool: PgPool) {
    let site = Site::new(&pool);
    with_problem_by_nobody(
        &pool,
        NewProblem::titled("Falta alumbrado").described("Sin luz."),
    )
    .await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    let pressed = press(&site, "/api/v1/problems/1/vote", "", None).await;
    assert_eq!(
        pressed.header(header::LOCATION),
        "/entrar?destino=problema-1"
    );
    let cookie = ask_for_code(&site, &vecina.email, "&destination=problema-1").await;

    let response = type_the_code(&site, &cookie, &vecina.email).await;

    assert_logged_in_at(&response, "/problemas/1");
    let votes: i64 = sqlx::query_scalar("SELECT count(*) FROM votes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(votes, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_on_the_way_to_vote_on_a_comment_lands_at_it_and_casts_nothing(pool: PgPool) {
    let site = Site::new(&pool);
    let ana = ana_and_two_posts(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    for (post, name, page) in [
        (PROBLEM, "problema-1", "/problemas/1"),
        (SOLUTION, "solucion-1", "/soluciones/1"),
    ] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        for number in [comment, reply] {
            let destination = format!("{name}-comentario-{number}");
            let uri = comment_vote_uri(number);
            let pressed = press(&site, &uri, "orden=recientes", None).await;
            assert_eq!(
                pressed.header(header::LOCATION),
                format!("/entrar?destino={destination}")
            );
            let fields = format!("&destination={destination}");
            let cookie = ask_for_code(&site, &vecina.email, &fields).await;

            let response = type_the_code(&site, &cookie, &vecina.email).await;

            // The address that leads to the page that holds it in the default order.
            assert_logged_in_at(&response, &format!("{page}/comentarios/{number}"));
            let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
        }
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn asking_for_the_code_again_from_the_same_browser_keeps_the_destination(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let first = ask_for_code(&site, &vecina.email, "&destination=publicar").await;
    let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    // The code page's "send it again" posts the address alone, with the browser's cookie.
    let body = format!("email={}", vecina.email.replace('@', "%40"));
    let again = press(&site, SEND, body, Some(&first)).await;
    let second = again.header(header::SET_COOKIE).split(';').next().unwrap();

    let response = type_the_code(&site, second, &vecina.email).await;

    assert_logged_in_at(&response, "/publicar");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_stored_destination_this_version_does_not_know_lands_home(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let cookie = ask_for_code(&site, &vecina.email, "&destination=publicar").await;
    with_login_destination_of_a_newer_version(&pool, "perfil").await;

    let response = type_the_code(&site, &cookie, &vecina.email).await;

    assert_logged_in_at(&response, "/");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_with_no_destination_lands_on_the_home_page_as_before(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let returning = ask_for_code(&site, &vecina.email, "").await;
    let new = ask_for_code(&site, "ana@example.test", "").await;
    type_the_code(&site, &new, "ana@example.test").await;

    let logged_in = type_the_code(&site, &returning, &vecina.email).await;
    let became = pick(&site, &new, "Ana").await;

    assert_logged_in_at(&logged_in, "/");
    assert_logged_in_at(&became, "/?aviso=bienvenida");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_destination_off_the_list_is_ignored_not_refused_and_the_login_lands_home(pool: PgPool) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let off_the_list = [
        "perfil",
        "Publicar",
        "%2Fpublicar",
        "https%3A%2F%2Fotro.example%2F",
        "",
    ];

    for destination in off_the_list {
        let cookie =
            ask_for_code(&site, &vecina.email, &format!("&destination={destination}")).await;
        assert_eq!(stored_destinations(&pool).await, [None], "{destination:?}");

        let response = type_the_code(&site, &cookie, &vecina.email).await;

        assert_logged_in_at(&response, "/");
        let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problems_page_with_no_number_as_the_site_writes_it_is_ignored_and_the_login_lands_home(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let off_the_list = [
        "problema-",
        "problema-0",
        "problema-abc",
        "problema-12%2F..%2Fx",
        "problema-9223372036854775808",
    ];

    for destination in off_the_list {
        let cookie =
            ask_for_code(&site, &vecina.email, &format!("&destination={destination}")).await;
        assert_eq!(stored_destinations(&pool).await, [None], "{destination:?}");

        let response = type_the_code(&site, &cookie, &vecina.email).await;

        assert_logged_in_at(&response, "/");
        let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_with_no_number_as_the_site_writes_it_is_ignored_and_the_login_lands_home(
    pool: PgPool,
) {
    let site = Site::new(&pool);
    let vecina = logged_in_member(&pool, "Vecina").await;
    let off_the_list = [
        "problema-0-comentar",
        "problema-12-comentario-",
        "problema-12-comentario-0",
        "solucion-12-comentario-9223372036854775808",
    ];

    for destination in off_the_list {
        let cookie =
            ask_for_code(&site, &vecina.email, &format!("&destination={destination}")).await;
        assert_eq!(stored_destinations(&pool).await, [None], "{destination:?}");

        let response = type_the_code(&site, &cookie, &vecina.email).await;

        assert_logged_in_at(&response, "/");
        let_login_code_sends_age(&pool, PAST_THE_ADDRESS_CAP).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_destination_on_the_list_is_stored_as_its_code(pool: PgPool) {
    let site = Site::new(&pool);

    for (index, code) in [
        "publicar",
        "mas-votados",
        "problema-12",
        "solucion-para-12",
        "solucion-12",
        "publicar-solucion",
        "problema-12-comentar",
        "solucion-12-comentar",
        "problema-12-comentario-57",
        "solucion-12-comentario-57",
    ]
    .into_iter()
    .enumerate()
    {
        let email = format!("ana{index}@example.test");
        ask_for_code(&site, &email, &format!("&destination={code}")).await;

        let stored: Option<String> =
            sqlx::query_scalar("SELECT destination FROM login_attempts WHERE address = $1")
                .bind(&email)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(stored.as_deref(), Some(code));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_login_page_is_given_the_destination_back_when_no_code_is_sent(pool: PgPool) {
    let site = Site::new(&pool);

    for code in [
        "publicar",
        "mas-votados",
        "problema-12",
        "solucion-para-12",
        "solucion-12",
        "publicar-solucion",
        "problema-12-comentar",
        "solucion-12-comentar",
        "problema-12-comentario-57",
        "solucion-12-comentario-57",
    ] {
        let on_the_list = press(&site, SEND, format!("email=no&destination={code}"), None).await;

        assert_eq!(
            on_the_list.header(header::LOCATION),
            format!("/entrar?error=correo&destino={code}")
        );
    }
    let off_the_list = press(&site, SEND, "email=no&destination=perfil", None).await;

    assert_eq!(
        off_the_list.header(header::LOCATION),
        "/entrar?error=correo"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_attempts_destination_cannot_take_a_value_off_the_list(pool: PgPool) {
    let site = Site::new(&pool);
    ask_for_code(&site, "ana@example.test", "").await;

    for destination in [
        "perfil",
        "Publicar",
        "/publicar",
        "https://otro.example/",
        "",
        "mas-votados/",
        "problema",
        "problema-",
        "problema-0",
        "problema-012",
        "problema--12",
        "problema-abc",
        "problema-12/../x",
        "problema-12 ",
        "problema-99999999999999999999",
        "/problemas/12",
    ] {
        let updated = set_login_destination(&pool, destination).await;

        assert_eq!(
            constraint_broken(updated).as_deref(),
            Some("login_attempts_destination_is_known"),
            "{destination:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_attempts_destination_takes_every_shape_on_the_list(pool: PgPool) {
    let site = Site::new(&pool);
    ask_for_code(&site, "ana@example.test", "").await;

    for destination in [
        "publicar",
        "mas-votados",
        "problema-1",
        "problema-12",
        "problema-9223372036854775807",
    ] {
        let updated = set_login_destination(&pool, destination).await;

        assert!(updated.is_ok(), "{destination:?}: {updated:?}");
    }
}

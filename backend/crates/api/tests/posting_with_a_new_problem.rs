//! A **Member** posting a **Solution** with the new **Problem** it addresses, in one request (spec
//! #402, "Posting, step by step", step 3), on a freshly migrated Postgres per test with the sample
//! **Repositories** in the hosts' place: both or neither.
//!
//! The rules of each kind of post are tested in full in `posting.rs` and `standalone_solutions.rs`,
//! and in what order they answer in the `domain` crate. Time moves by rewriting rows; nothing
//! sleeps. What is left in the logs is in `posting_with_a_new_problem_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, NewSolution, TestResponse, assert_sent_to, block, check_standalone_as,
    consent_to_the_notice_in_force, consent_to_the_older_notice, count, edit_problem_as,
    end_first_day_of, found_problem, hide_problem, let_problems_age, let_repository_checks_age,
    let_solutions_age, let_statements_age, logged_in_member, numbers, percent_encoded,
    post_problem_as, post_standalone_solution_as, press, read, read_as, stored_tags, with_problem,
    with_problems, with_problems_by_nobody, with_solution, with_solutions, with_tags_created,
};

/// Two sample **Repositories** (CONTRIBUTING.md).
const MAP: &str = "https://github.com/minka-ec/mapa-basura";
const CUTS: &str = "https://codeberg.org/minka-ec/cortes-de-agua";

/// Where the form for [`MAP`] is.
const FORM: &str =
    "/publicar/solucion/formulario?repositorio=https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura";

/// The fields of the **Solution**, as the browser writes them, and how both are filed.
const SOLUTION: &str = "name=Mapa+de+la+basura&description=Muestra+el+camino.&where_to_use=\
                        &category=basura&category=movilidad&tags=Reciclaje%2C+rutas";

/// The fields of the **Problem**.
const PROBLEM: &str = "problem_title=No+pasa+el+cami%C3%B3n&problem_description=Hace+un+mes.\
                       &problem_place=Guaman%C3%AD";

/// The two as a refusal carries them back to the form.
const SOLUTION_BACK: &str =
    "name=Mapa%20de%20la%20basura&description=Muestra%20el%20camino.&tags=Reciclaje%2C%20rutas";
const PROBLEM_BACK: &str = "problem_title=No%20pasa%20el%20cami%C3%B3n\
                            &problem_description=Hace%20un%20mes.&problem_place=Guaman%C3%AD";
const FILED_BACK: &str = "category=basura&category=movilidad";

/// Where both posted land.
const POSTED: &str = "/soluciones/1-mapa-de-la-basura?aviso=solucion-y-problema-publicados";

/// How long ago the posts that fill a day's cap were made: 20 and a half hours before they leave
/// it.
const EARLIER_TODAY: Duration = Duration::minutes(3 * 60 + 30);

/// José, logged in, who checked [`MAP`].
async fn jose_who_checked(pool: &PgPool) -> LoggedIn {
    let jose = logged_in_member(pool, "José").await;
    check(pool, &jose, MAP).await;
    jose
}

async fn check(pool: &PgPool, member: &LoggedIn, repository: &str) {
    let body = format!("repository={}", percent_encoded(repository));
    check_standalone_as(pool, member, &body).await;
}

/// The whole form of `repository`, with `solution` and `problem` for the fields of each.
fn form(repository: &str, solution: &str, problem: &str) -> String {
    format!(
        "repository={}&{solution}&{problem}",
        percent_encoded(repository)
    )
}

/// `member` posts [`MAP`] with `solution` and `problem` for the fields of each.
async fn post_with(
    pool: &PgPool,
    member: &LoggedIn,
    solution: &str,
    problem: &str,
) -> TestResponse {
    post_standalone_solution_as(pool, member, &form(MAP, solution, problem)).await
}

/// `member` posts [`MAP`] and the **Problem** of [`PROBLEM`].
async fn post(pool: &PgPool, member: &LoggedIn) -> TestResponse {
    post_with(pool, member, SOLUTION, PROBLEM).await
}

/// The browser is back at the **Problem** of the form with `error`, and everything [`post`] typed.
fn assert_problem_refused(response: &TestResponse, error: &str) {
    let typed = format!("{SOLUTION_BACK}&{PROBLEM_BACK}&{FILED_BACK}");
    assert_sent_to(response, &format!("{FORM}&error={error}&{typed}#problema"));
}

/// How many rows are stored of everything a post with a new **Problem** writes.
async fn stored(pool: &PgPool) -> Vec<(&'static str, i64)> {
    let mut rows = Vec::new();
    for table in [
        "solutions",
        "solution_categories",
        "solution_tags",
        "problems",
        "problem_categories",
        "problem_tags",
        "solution_addresses_problem",
        "tags",
        "tag_creations",
        "address_statements",
    ] {
        rows.push((table, count(pool, table).await));
    }
    rows
}

/// What [`stored`] counts once [`post`] stored both on an empty site.
const BOTH: [(&str, i64); 10] = [
    ("solutions", 1),
    ("solution_categories", 2),
    ("solution_tags", 2),
    ("problems", 1),
    ("problem_categories", 2),
    ("problem_tags", 2),
    ("solution_addresses_problem", 1),
    ("tags", 2),
    ("tag_creations", 2),
    ("address_statements", 0),
];

/// The `field` of a post, such as its **Tags**, as text.
fn texts<'a>(post: &'a Value, field: &str, of_each: Option<&str>) -> Vec<&'a str> {
    let values = post[field].as_array().unwrap();
    let text = |value: &'a Value| of_each.map_or(value, |key| &value[key]).as_str().unwrap();
    values.iter().map(text).collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn both_are_posted_the_solution_addressing_the_problem_and_filed_alike(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;

    let response = post(&pool, &jose).await;

    assert_sent_to(&response, POSTED);
    assert_eq!(stored(&pool).await, BOTH);
    let solution = read_as(&pool, "/api/v1/solutions/1", None).await.body;
    assert_eq!(solution["name"], "Mapa de la basura");
    assert_eq!(solution["problems"].as_array().unwrap().len(), 1);
    assert_eq!(solution["problems"][0]["number"], 1);
    assert_eq!(solution["problems"][0]["title"], "No pasa el camión");
    let problem = found_problem(&pool, 1, None).await;
    assert_eq!(problem["description"], "Hace un mes.");
    assert_eq!(problem["place"], "Guamaní");
    for post in [&solution, &problem] {
        assert_eq!(texts(post, "categories", Some("slug")).len(), 2, "{post}");
        assert_eq!(post["categories"], solution["categories"]);
        assert_eq!(post["tags"], solution["tags"]);
        assert_eq!(texts(post, "tags", None), ["reciclaje", "rutas"]);
    }
}

/// Nothing stored or shown tells it from one posted alone.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_problem_is_read_listed_searched_and_edited_as_one_posted_alone(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    post(&pool, &jose).await;
    let alone = "title=No+pasa+el+cami%C3%B3n&description=Hace+un+mes.&place=Guaman%C3%AD\
                 &category=basura&category=movilidad&tags=Reciclaje%2C+rutas";
    post_problem_as(&pool, &ana, alone).await;

    let shape = |mut problem: Value| {
        let read = problem.as_object_mut().unwrap();
        for own in ["id", "number", "createdAt", "updatedAt", "postedBy"] {
            read.remove(own);
        }
        problem
    };
    let mut with_a_solution = shape(found_problem(&pool, 1, Some(&jose.cookie)).await);
    let mut posted_alone = shape(found_problem(&pool, 2, Some(&ana.cookie)).await);
    // One has a Solution, as any Problem may come to have.
    for problem in [&mut with_a_solution, &mut posted_alone] {
        problem.as_object_mut().unwrap().remove("solutionCount");
    }
    assert_eq!(with_a_solution, posted_alone);

    for uri in [
        "/api/v1/problems",
        "/api/v1/problems?category=basura&tag=rutas",
        "/api/v1/problems/search?q=camion",
        "/api/v1/problems/search?q=reciclaje",
    ] {
        let list = read(&pool, uri, None).await;
        assert_eq!(list.status, StatusCode::OK, "{uri}");
        let mut listed = numbers(&list.body["items"]);
        listed.sort_unstable();
        assert_eq!(listed, [1, 2], "{uri}");
    }

    let edit = "title=Sin+cami%C3%B3n&description=Dos+meses.&category=basura";
    let edited = edit_problem_as(&pool, &jose, 1, edit).await;
    assert_sent_to(&edited, "/problemas/1-sin-camion?aviso=editado");
    // The Solution keeps what it was filed under.
    let solution = read_as(&pool, "/api/v1/solutions/1", None).await.body;
    assert_eq!(texts(&solution, "tags", None), ["reciclaje", "rutas"]);
    assert_eq!(solution["problems"][0]["title"], "Sin camión");
}

/// José, once settled, has one place left under each cap: the pair takes both.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_post_counts_toward_the_members_limit_on_its_own_kind(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    check(&pool, &jose, CUTS).await;
    end_first_day_of(&pool, &jose).await;
    let otro = NewProblem::titled("Otro").posted_ago(EARLIER_TODAY);
    with_problems(&pool, &jose, 4, &otro).await;
    let otra = NewSolution::named("Otra").posted_ago(EARLIER_TODAY);
    with_solutions(&pool, &jose, 4, &otra, 1).await;

    let both = post(&pool, &jose).await;
    let_problems_age(&pool, Duration::minutes(2)).await;
    let_solutions_age(&pool, Duration::minutes(2)).await;
    let problem = post_problem_as(&pool, &jose, "title=A&description=B&category=otro").await;
    let solution = form(
        CUTS,
        "name=Cortes&description=Avisa.&category=otro",
        "problem=1",
    );
    let solution = post_standalone_solution_as(&pool, &jose, &solution).await;

    assert_eq!(both.status, StatusCode::SEE_OTHER);
    assert_eq!(count(&pool, "problems").await, 5);
    assert_eq!(count(&pool, "solutions").await, 5);
    assert_sent_to(&problem, "/publicar?error=limite-diario&horas=21");
    assert_sent_to(&solution, "/publicar/solucion?error=limite-diario&horas=21");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_rule_either_breaks_leaves_nothing_and_spends_no_cap(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let nothing = stored(&pool).await;
    assert!(nothing.iter().all(|(_, rows)| *rows == 0));

    // Every rule of the Problem, with the codes of its own form.
    let long = "a".repeat(121);
    for (problem, error) in [
        ("problem_description=B".to_owned(), "titulo"),
        ("problem_place=Quito".to_owned(), "titulo"),
        (
            format!("problem_title={long}&problem_description=B"),
            "titulo-largo",
        ),
        ("problem_title=A".to_owned(), "descripcion"),
        (
            format!(
                "problem_title=A&problem_description=B&problem_place={}",
                &long[..81]
            ),
            "lugar-largo",
        ),
    ] {
        let refused = post_with(&pool, &jose, SOLUTION, &problem).await;
        let typed = format!("{SOLUTION_BACK}&{problem}&{FILED_BACK}");
        let form = format!("{FORM}&error=problema-{error}&{typed}#problema");
        assert_sent_to(&refused, &form);
    }
    // A description over its limit, the Problem's, comes back too.
    let description = "a".repeat(5_001);
    let longer = format!("problem_title=A&problem_description={description}");
    let refused = post_with(&pool, &jose, SOLUTION, &longer).await;
    let typed = format!("{SOLUTION_BACK}&{longer}&{FILED_BACK}");
    assert_sent_to(
        &refused,
        &format!("{FORM}&error=problema-descripcion-larga&{typed}#problema"),
    );
    // A rule of the Solution, where its own refusals lead.
    for (filing, error, back) in [
        ("tags=nuevo", "categoria", "tags=nuevo".to_owned()),
        (
            "category=otro&tags=nuevo%2C+%23mal",
            "etiqueta-forma&etiqueta=%23mal",
            "tags=nuevo%2C%20%23mal".to_owned(),
        ),
    ] {
        let solution = format!("name=Mapa&description=Muestra.&{filing}");
        let refused = post_with(&pool, &jose, &solution, PROBLEM).await;
        let category = if error == "categoria" {
            ""
        } else {
            "&category=otro"
        };
        let typed = format!("name=Mapa&description=Muestra.&{back}&{PROBLEM_BACK}{category}");
        assert_sent_to(&refused, &format!("{FORM}&error={error}&{typed}"));
    }
    assert_eq!(stored(&pool).await, nothing);

    assert_sent_to(&post(&pool, &jose).await, POSTED);
    assert_eq!(stored(&pool).await, BOTH);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_body_with_a_number_and_a_new_problem_or_with_neither_is_refused(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    with_problem(&pool, &ana, NewProblem::titled("No pasa el bus")).await;
    let before = stored(&pool).await;

    let both = post_with(&pool, &jose, SOLUTION, &format!("{PROBLEM}&problem=1")).await;
    let neither = post_with(
        &pool,
        &jose,
        SOLUTION,
        "problem=&problem_title=+&problem_description=&problem_place=",
    )
    .await;

    let typed = format!("{SOLUTION_BACK}&{PROBLEM_BACK}&{FILED_BACK}");
    assert_sent_to(
        &both,
        &format!("{FORM}&error=problema-doble&{typed}&problem=1#problema"),
    );
    assert_sent_to(
        &neither,
        &format!("{FORM}&error=problema&{SOLUTION_BACK}&problem_title=%20&{FILED_BACK}#problema"),
    );
    assert_eq!(stored(&pool).await, before);

    // Blank fields beside a number are no new Problem.
    let blank = "problem=1&problem_title=+&problem_description=&problem_place=";
    let posted = post_with(&pool, &jose, SOLUTION, blank).await;
    assert_sent_to(
        &posted,
        "/soluciones/1-mapa-de-la-basura?aviso=solucion-publicada",
    );
    assert_eq!(count(&pool, "problems").await, 1);
}

/// `problem_section` says which the form asked for: the other is kept in it, comes back with what was
/// typed, and is never posted.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_section_the_form_shows_decides_between_a_new_problem_and_one_on_the_site(
    pool: PgPool,
) {
    let jose = jose_who_checked(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    with_problem(&pool, &ana, NewProblem::titled("No pasa el bus")).await;
    let before = stored(&pool).await;
    let typed = format!("{SOLUTION_BACK}&{PROBLEM_BACK}&{FILED_BACK}");

    // The search is shown and none is picked: the text of the fields closed is no new Problem.
    let search = format!("{PROBLEM}&problem_section=search");
    let none_picked = post_with(&pool, &jose, SOLUTION, &search).await;
    assert_sent_to(
        &none_picked,
        &format!("{FORM}&error=problema&{typed}&problem_section=search#problema"),
    );
    // The fields are shown blank: the Problem picked before is not posted for.
    let blank = post_with(&pool, &jose, SOLUTION, "problem=1&problem_section=new").await;
    assert_sent_to(
        &blank,
        &format!(
            "{FORM}&error=problema-titulo&{SOLUTION_BACK}&{FILED_BACK}&problem=1\
             &problem_section=new#problema"
        ),
    );
    assert_eq!(stored(&pool).await, before);

    let picked = post_with(&pool, &jose, SOLUTION, &format!("{search}&problem=1")).await;
    assert_sent_to(
        &picked,
        "/soluciones/1-mapa-de-la-basura?aviso=solucion-publicada",
    );
    assert_eq!(count(&pool, "problems").await, 1);

    check(&pool, &ana, CUTS).await;
    let_problems_age(&pool, Duration::minutes(2)).await;
    let written = format!("{PROBLEM}&problem=1&problem_section=new");
    let written = post_standalone_solution_as(&pool, &ana, &form(CUTS, SOLUTION, &written)).await;
    assert_sent_to(
        &written,
        "/soluciones/2-mapa-de-la-basura?aviso=solucion-y-problema-publicados",
    );
    assert_eq!(count(&pool, "problems").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_cap_reached_on_either_kind_refuses_both_with_its_wait(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    with_problem(&pool, &ana, NewProblem::titled("No pasa el bus")).await;

    // The caps of Problems: José may still post the Solution for another, so the form is back.
    with_problem(&pool, &jose, NewProblem::titled("Uno")).await;
    let before = stored(&pool).await;
    let minute = post(&pool, &jose).await;
    assert_problem_refused(&minute, "problema-limite-minuto&minutos=1");
    let_problems_age(&pool, EARLIER_TODAY).await;
    let dos = NewProblem::titled("Dos").posted_ago(EARLIER_TODAY);
    with_problem(&pool, &jose, dos).await;
    let first_day = post(&pool, &jose).await;
    assert_problem_refused(&first_day, "problema-limite-primer-dia&horas=21");
    end_first_day_of(&pool, &jose).await;
    for title in ["Tres", "Cuatro", "Cinco"] {
        let another = NewProblem::titled(title).posted_ago(EARLIER_TODAY);
        with_problem(&pool, &jose, another).await;
    }
    let daily = post(&pool, &jose).await;
    assert_problem_refused(&daily, "problema-limite-diario&horas=21");
    let of_nobody = NewProblem::titled("De nadie").posted_ago(EARLIER_TODAY);
    with_problems_by_nobody(&pool, 194, &of_nobody).await;
    let site_wide = post(&pool, &jose).await;
    assert_problem_refused(&site_wide, "problema-limite-sitio&horas=21");
    for (table, rows) in &before {
        if !table.starts_with("problem") {
            assert_eq!(count(&pool, table).await, *rows, "{table}");
        }
    }

    // The caps of Solutions close posting one, whatever the Problem.
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &vecina, MAP).await;
    with_solution(&pool, &vecina, NewSolution::named("Una"), 1).await;
    let before = stored(&pool).await;
    let refused = post(&pool, &vecina).await;
    assert_sent_to(&refused, "/publicar/solucion?error=limite-minuto&minutos=1");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn new_tags_past_the_members_cap_refuse_both_and_one_on_both_posts_counts_once(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    with_tags_created(&pool, &jose, 19, EARLIER_TODAY).await;

    let refused = post(&pool, &jose).await;

    let typed = format!("{SOLUTION_BACK}&{PROBLEM_BACK}&{FILED_BACK}");
    assert_sent_to(
        &refused,
        &format!("{FORM}&error=limite-etiquetas&horas=21&{typed}"),
    );
    for table in ["problems", "solutions", "tags"] {
        assert_eq!(count(&pool, table).await, 0, "{table}");
    }
    let one_new = SOLUTION.replace("Reciclaje%2C+rutas", "rutas");
    post_with(&pool, &jose, &one_new, PROBLEM).await;
    for table in ["problems", "solutions"] {
        assert_eq!(count(&pool, table).await, 1, "{table}");
    }
    assert_eq!(count(&pool, "tag_creations").await, 20);
    assert_eq!(
        stored_tags(&pool).await,
        [("rutas".to_owned(), "rutas".to_owned())]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_the_member_already_posted_is_named_and_may_be_addressed_in_its_place(
    pool: PgPool,
) {
    let jose = jose_who_checked(&pool).await;
    let ana = logged_in_member(&pool, "Ana").await;
    let same = || NewProblem::titled("No pasa el camión").described("Hace un mes.");
    // Ana's is no duplicate of José's.
    with_problem(&pool, &ana, same()).await;
    // Moments ago or days ago, and whatever its Place.
    let his = with_problem(&pool, &jose, same().posted_ago(Duration::minutes(2))).await;
    let before = stored(&pool).await;

    let recent = post(&pool, &jose).await;
    let_problems_age(&pool, Duration::days(3)).await;
    let old = post(&pool, &jose).await;

    for refused in [recent, old] {
        assert_problem_refused(&refused, &format!("problema-duplicado&numero={his}"));
    }
    assert_eq!(stored(&pool).await, before);
    let taken = post_with(&pool, &jose, SOLUTION, &format!("problem={his}")).await;
    assert_sent_to(
        &taken,
        "/soluciones/1-mapa-de-la-basura?aviso=solucion-publicada",
    );
    assert_eq!(count(&pool, "problems").await, 2);
}

/// A text of `characters` as people write one here: short lines, with accents, which take the most
/// room in an address. The browser sends each line break as two bytes.
fn long_text(line: &str, characters: usize) -> String {
    let text: String = format!("{line}\n")
        .chars()
        .cycle()
        .take(characters - 1)
        .collect();
    format!("{text}.").replace('\n', "\r\n")
}

/// The whole form of [`MAP`] with those two descriptions and `tags`, as the browser writes it and as a refusal
/// carries it back, without the fields `left_out`.
fn long_form(solution: &str, problem: &str, tags: &str, left_out: &[&str]) -> (String, String) {
    let fields = [
        ("name", "Mapa de la basura"),
        ("description", solution),
        ("where_to_use", "https://mapa.example.org/quito"),
        ("tags", tags),
        ("problem_title", "No pasa el camión"),
        ("problem_description", problem),
        ("problem_place", "Guamaní"),
        ("q", "camión de la basura"),
        ("category", "basura"),
        ("category", "movilidad"),
        ("problem_section", "new"),
    ]
    .map(|(name, value)| (name, format!("{name}={}", percent_encoded(value))));
    let sent = fields.clone().map(|(_, field)| field).join("&");
    let back: Vec<String> = fields
        .into_iter()
        .filter(|(name, _)| !left_out.contains(name))
        // The API leaves a full stop as it is, which the tests' encoder does not.
        .map(|(_, field)| field.replace("%2E", "."))
        .collect();
    let sent = format!("repository={}&{sent}", percent_encoded(MAP));
    (sent, back.join("&"))
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_duplicate_with_two_descriptions_of_full_length_comes_back_with_every_field(
    pool: PgPool,
) {
    let jose = jose_who_checked(&pool).await;
    let solution = long_text("Muestra a qué hora pasará el camión.", 5_000);
    let problem = long_text("La basura se quedó aquí: ¿quién avisó?", 5_000);
    let same = NewProblem::titled("No pasa el camión")
        .described(&problem.replace("\r\n", "\n"))
        .posted_ago(Duration::minutes(2));
    let his = with_problem(&pool, &jose, same).await;

    let (sent, back) = long_form(&solution, &problem, "Reciclaje, niñez", &[]);
    let refused = post_standalone_solution_as(&pool, &jose, &sent).await;

    assert_sent_to(
        &refused,
        &format!("{FORM}&error=problema-duplicado&numero={his}&{back}#problema"),
    );
}

/// The longest go first, and no more of them than needed; `incompleto` tells the page.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refusal_leaves_out_only_the_text_an_address_cannot_hold(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let ordinary = long_text("Muestra a qué hora pasará el camión.", 5_000);
    // Each letter takes twelve bytes of an address.
    let endless = "🚌".repeat(5_000);

    for (solution, problem, left_out) in [
        (&ordinary, &endless, &["problem_description"][..]),
        (&endless, &ordinary, &["description"]),
        (&endless, &endless, &["description", "problem_description"]),
    ] {
        // Refused for its Tags, whatever the texts.
        let (sent, back) = long_form(solution, problem, "#mal, niñez", left_out);
        let refused = post_standalone_solution_as(&pool, &jose, &sent).await;
        let error = "etiqueta-forma&etiqueta=%23mal";
        assert_sent_to(
            &refused,
            &format!("{FORM}&error={error}&{back}&incompleto=1"),
        );
    }
}

/// As at `/publicar`, a **Hidden** one is a duplicate too, though no **Solution** may address it.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_problem_the_member_already_posted_refuses_both_too(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let same = NewProblem::titled("No pasa el camión").described("Hace un mes.");
    with_problem(&pool, &jose, same.posted_ago(Duration::minutes(2))).await;
    hide_problem(&pool, 1, "spam", None).await;
    let before = stored(&pool).await;

    let refused = post(&pool, &jose).await;

    assert_problem_refused(&refused, "problema-duplicado&numero=1");
    assert_eq!(stored(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_repeat_within_10_minutes_answers_as_the_first_did_and_stores_nothing_more(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;

    let first = post(&pool, &jose).await;
    let_statements_age(&pool, Duration::minutes(9)).await;
    let_problems_age(&pool, Duration::minutes(9)).await;
    // The first post's check lapsed since.
    let_repository_checks_age(&pool, Duration::HOUR).await;
    let repeat = post(&pool, &jose).await;
    check(&pool, &jose, MAP).await;
    let another = PROBLEM.replace("Hace+un+mes", "Hace+dos");
    let with_another = post_with(&pool, &jose, SOLUTION, &another).await;
    let_statements_age(&pool, Duration::MINUTE).await;
    let later = post(&pool, &jose).await;

    assert_sent_to(&first, POSTED);
    assert_sent_to(&repeat, POSTED);
    for already in [with_another, later] {
        assert_sent_to(&already, "/soluciones/1-mapa-de-la-basura#otro-problema");
    }
    assert_eq!(stored(&pool).await, BOTH);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn once_the_problem_is_hidden_the_same_form_is_no_repeat(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    post(&pool, &jose).await;
    hide_problem(&pool, 1, "spam", None).await;

    let again = post(&pool, &jose).await;

    assert_sent_to(&again, "/soluciones/1-mapa-de-la-basura#otro-problema");
    assert_eq!(stored(&pool).await, BOTH);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_form_sent_twice_at_once_leaves_one_of_each_and_two_successes(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;

    let (one, other) = tokio::join!(post(&pool, &jose), post(&pool, &jose));

    assert_sent_to(&one, POSTED);
    assert_sent_to(&other, POSTED);
    assert_eq!(stored(&pool).await, BOTH);
}

/// Two **Members** race for one **Repository**: the one who loses leaves no **Problem** behind.
#[sqlx::test(migrator = "api::MIGRATOR")]
async fn of_two_members_posting_one_repository_at_once_only_one_posts_a_problem(pool: PgPool) {
    let jose = jose_who_checked(&pool).await;
    let vecina = logged_in_member(&pool, "Vecina").await;
    check(&pool, &vecina, MAP).await;

    let (one, other) = tokio::join!(post(&pool, &jose), post(&pool, &vecina));

    let mut locations =
        [&one, &other].map(|response| response.headers["location"].to_str().unwrap());
    locations.sort_unstable();
    // Each takes a number before the database decides, so the one who wins may hold either.
    let both_to = |number: i64| {
        let page = format!("/soluciones/{number}-mapa-de-la-basura");
        [
            format!("{page}#otro-problema"),
            format!("{page}?aviso=solucion-y-problema-publicados"),
        ]
    };
    assert!(
        locations == both_to(1) || locations == both_to(2),
        "{locations:?}"
    );
    assert_eq!(stored(&pool).await, BOTH);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn who_may_not_post_a_solution_posts_no_problem_with_one(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    let whole = form(MAP, SOLUTION, PROBLEM);

    let logged_out = press(&pool, "/api/v1/solutions", whole, None).await;
    assert_sent_to(&logged_out, "/entrar?destino=publicar-solucion");
    let unchecked = post(&pool, &jose).await;
    assert_sent_to(&unchecked, "/publicar/solucion?error=repositorio-vencido");
    check(&pool, &jose, MAP).await;
    consent_to_the_older_notice(&pool, &jose).await;
    assert_sent_to(&post(&pool, &jose).await, "/privacidad/aceptar");
    consent_to_the_notice_in_force(&pool, &jose).await;
    block(&pool, &jose, "spam").await;
    let blocked = post(&pool, &jose).await;
    assert_sent_to(&blocked, "/publicar/solucion?error=bloqueado");
    assert_eq!(count(&pool, "problems").await, 0);
}

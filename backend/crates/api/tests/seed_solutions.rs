//! The dev seed's sample **Solutions** (spec #333, "Locally"; story 56), on a freshly migrated
//! Postgres per test with the sample **Repositories** in the hosts' place: each state of a
//! **Solution** as the reads answer it, the seeded **Repositories** held to the ones the sample
//! adapter knows, what proposing each sample leads to, what the lists and the words named in the
//! seed's comments find, and that seeding again changes nothing.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::HostsAdapter;
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::solutions::application::{HostAnswer, PublicRepository, RepositoryHosts};
use domain::solutions::{RepositoryAddress, SolutionText};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NODE_PEER, Site, from_the_site, percent_encoded, seeded_member, seeded_vecina, send,
};

/// The dev seed, run again below to show that it is idempotent.
const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

/// The page of the sample **Problem** numbered 5, which has no **Solution**.
const PAGE_OF_5: &str = "/problemas/5-cuidado-de-ninos-entre-vecinos";

/// What `uri` answers `reader`, which must be found.
async fn read(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> Value {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    let response = send(pool, Method::GET, uri, cookie).await;
    assert_eq!(response.status, StatusCode::OK, "{uri}: {}", response.body);
    response.body
}

/// The **Solution** numbered `number`, as `reader` is answered.
async fn solution(pool: &PgPool, number: i64, reader: Option<&LoggedIn>) -> Value {
    read(pool, &format!("/api/v1/solutions/{number}"), reader).await
}

/// The number of each **Solution** of the **Problem** numbered `problem` and whether `reader` may
/// undo that it addresses it, in order.
async fn solutions_of(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> Vec<(i64, bool)> {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    read(pool, &uri, reader).await["solutions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["number"].as_i64().unwrap(),
                item["mayWithdraw"].as_bool().unwrap(),
            )
        })
        .collect()
}

/// The numbers of the **Problems** the read of a **Solution** lists, in order.
fn problems_of(solution: &Value) -> Vec<i64> {
    solution["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["number"].as_i64().unwrap())
        .collect()
}

/// The numbers of the posts on a page of a list or of a search, in order.
fn numbers(page: &Value) -> Vec<i64> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["number"].as_i64().unwrap())
        .collect()
}

/// Where `member` is sent on giving `repository` on the page of the **Problem** numbered 5.
async fn propose_for_5(pool: &PgPool, member: &LoggedIn, repository: &str) -> String {
    let request = from_the_site(Method::POST, "/api/v1/problems/5/solutions/check")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(format!(
            "repository={}",
            percent_encoded(repository)
        )))
        .unwrap();
    let response = Site::new(pool).send_from(NODE_PEER, request).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{repository}");
    response.header(header::LOCATION).to_owned()
}

/// What the second step of proposing `repository` for the **Problem** numbered 5 shows `member`.
async fn proposal_for_5(pool: &PgPool, member: &LoggedIn, repository: &str) -> Value {
    let uri = format!(
        "/api/v1/problems/5/solutions/proposal?repository={}",
        percent_encoded(repository)
    );
    read(pool, &uri, Some(member)).await
}

/// The second step of proposing the **Repository** at `address` for the **Problem** numbered 5.
fn second_step(address: &str) -> String {
    format!(
        "{PAGE_OF_5}/proponer?repositorio={}",
        address.replace(':', "%3A").replace('/', "%2F")
    )
}

/// The **Repository** of a seeded **Solution**.
#[derive(sqlx::FromRow)]
struct SeededRepository {
    number: i64,
    host: String,
    host_repository_id: i64,
    path: String,
    licence: Option<String>,
    hidden: bool,
}

impl SeededRepository {
    fn address(&self) -> String {
        format!("https://{}/{}", self.host, self.path)
    }
}

async fn seeded_repositories(pool: &PgPool) -> Vec<SeededRepository> {
    sqlx::query_as(
        "SELECT number, host, host_repository_id, path, licence, hidden_at IS NOT NULL AS hidden
         FROM solutions ORDER BY number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Every row of a **Solution** and of what one addresses, whole.
async fn solution_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT to_jsonb(s)::text FROM solutions AS s
         UNION ALL SELECT to_jsonb(a)::text FROM solution_addresses_problem AS a
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_dev_seed_shows_every_state_of_a_solution(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let whole = solution(&pool, 2, None).await;
    let edited = solution(&pool, 3, None).await;
    let by_nobody = solution(&pool, 4, None).await;
    let bare = solution(&pool, 5, None).await;

    // Two Problems, a licence and Where to use it, on GitHub.
    assert_eq!(problems_of(&whole), [1, 18]);
    assert_eq!(whole["repository"]["host"], "github.com");
    assert_eq!(whole["repository"]["licence"], "AGPL-3.0");
    assert_eq!(whole["whereToUse"], "https://buses.example.org/quito");
    assert_eq!(whole["postedBy"]["username"], "vecina");
    assert_eq!(whole["editedAt"], Value::Null);

    // Edited, with a licence and nowhere to use it, in a subgroup of GitLab.
    assert_ne!(edited["editedAt"], Value::Null);
    assert_eq!(edited["repository"]["host"], "gitlab.com");
    assert_eq!(edited["repository"]["licence"], "GPL-3.0");
    assert_eq!(edited["whereToUse"], Value::Null);

    // Posted by nobody, with no licence but Where to use it, on Codeberg.
    assert_eq!(by_nobody["postedBy"], Value::Null);
    assert_eq!(by_nobody["repository"]["host"], "codeberg.org");
    assert_eq!(by_nobody["repository"]["licence"], Value::Null);
    assert_ne!(by_nobody["whereToUse"], Value::Null);

    // With neither.
    assert_eq!(bare["repository"]["licence"], Value::Null);
    assert_eq!(bare["whereToUse"], Value::Null);

    // Hidden: its poster's alone, and gone from the Problem it addresses.
    assert_eq!(solution(&pool, 6, Some(&vecina)).await["hidden"], true);
    let to_nobody = send(&pool, Method::GET, "/api/v1/solutions/6", None).await;
    assert_eq!(to_nobody.status, StatusCode::NOT_FOUND);
    assert_eq!(solutions_of(&pool, 4, Some(&vecina)).await, []);

    // Its only Problem is Hidden, so it says that its Problems are gone, to its poster too.
    assert_eq!(
        problems_of(&solution(&pool, 1, None).await),
        Vec::<i64>::new()
    );
    assert_eq!(
        problems_of(&solution(&pool, 1, Some(&vecina)).await),
        Vec::<i64>::new()
    );

    assert_eq!(solutions_of(&pool, 3, Some(&vecina)).await, [(1, false)]);

    // A Problem with three, and one with none.
    assert_eq!(
        solutions_of(&pool, 1, None).await,
        [(2, false), (3, false), (4, false)]
    );
    assert_eq!(solutions_of(&pool, 5, None).await, []);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_sample_member_may_undo_a_statement_about_a_solution_another_posted(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let tendera = seeded_member(&pool, "tendera").await;

    assert_eq!(solutions_of(&pool, 18, Some(&tendera)).await, [(2, true)]);
    assert_eq!(solutions_of(&pool, 20, Some(&vecina)).await, [(5, true)]);

    for (number, reader) in [(2, &tendera), (5, &vecina)] {
        let posted = solution(&pool, number, Some(reader)).await;
        assert_eq!(posted["postedByMe"], false, "{number}");
    }
    // Who posted it says the same of their own statement, and not of another's.
    assert_eq!(solutions_of(&pool, 18, Some(&vecina)).await, [(2, false)]);
    assert_eq!(
        solutions_of(&pool, 1, Some(&vecina)).await,
        [(2, true), (3, false), (4, false)]
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_seeded_repository_is_one_the_sample_adapter_answers_as_public(pool: PgPool) {
    let seeded = seeded_repositories(&pool).await;

    assert_eq!(seeded.len(), 22);
    for repository in seeded {
        let address = RepositoryAddress::new(&repository.address()).unwrap();
        assert_eq!(address.host().domain_name(), repository.host);
        assert_eq!(
            HostsAdapter::Sample.ask(&address).await,
            HostAnswer::Public(PublicRepository {
                host: address.host(),
                host_repository_id: repository.host_repository_id,
                path: repository.path.clone(),
                licence: repository.licence.clone(),
            }),
            "{}",
            repository.address()
        );
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn every_seeded_solution_is_stored_as_the_site_would_store_it(pool: PgPool) {
    let texts: Vec<(String, String, Option<String>)> =
        sqlx::query_as("SELECT name, description, where_to_use FROM solutions")
            .fetch_all(&pool)
            .await
            .unwrap();

    for (name, description, where_to_use) in texts {
        let typed = where_to_use.as_deref();
        let text = SolutionText::new(&name, &description, typed).unwrap();
        assert!(text.is_stored_as(&name, &description, typed), "{name}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_seeded_repository_given_on_another_problem_leads_to_the_confirmation(pool: PgPool) {
    // In turns, since they are more than one Member may have checked in a day.
    let askers = [
        seeded_member(&pool, "ciclista").await,
        seeded_member(&pool, "tendera").await,
    ];

    for (repository, asker) in seeded_repositories(&pool)
        .await
        .into_iter()
        .zip(askers.iter().cycle())
    {
        let address = repository.address();
        let sent_to = propose_for_5(&pool, asker, &address).await;
        if repository.hidden {
            let refused = format!("{PAGE_OF_5}?error=solucion-no-disponible#proponer");
            assert_eq!(sent_to, refused);
            continue;
        }
        assert_eq!(sent_to, second_step(&address));
        let shown = proposal_for_5(&pool, asker, &address).await;
        assert_eq!(shown["refusal"], Value::Null, "{address}");
        assert_eq!(shown["solution"]["number"], repository.number, "{address}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_samples_the_seed_leaves_free_answer_as_their_names_say(pool: PgPool) {
    let ciclista = seeded_member(&pool, "ciclista").await;

    for (repository, error) in [
        ("no-existe", "repositorio-no-encontrado"),
        ("sin-respuesta", "repositorio-sin-respuesta"),
    ] {
        let address = format!("https://github.com/minka-ec/{repository}");
        assert_eq!(
            propose_for_5(&pool, &ciclista, &address).await,
            format!("{PAGE_OF_5}?error={error}#proponer")
        );
    }

    // The rest are no Solution yet, so each can be posted locally; the first was renamed, and
    // goes on under its current name.
    for (given, current) in [
        (
            "https://github.com/minka-ec/lluvia-quito",
            "https://github.com/minka-ec/alertas-de-lluvia",
        ),
        (
            "https://github.com/minka-ec/mapa-basura",
            "https://github.com/minka-ec/mapa-basura",
        ),
        (
            "https://github.com/minka-ec/farmacias-de-turno",
            "https://github.com/minka-ec/farmacias-de-turno",
        ),
        (
            "https://gitlab.com/minka-ec/salud/turnos-medicos",
            "https://gitlab.com/minka-ec/salud/turnos-medicos",
        ),
        (
            "https://codeberg.org/minka-ec/cortes-de-agua",
            "https://codeberg.org/minka-ec/cortes-de-agua",
        ),
    ] {
        assert_eq!(
            propose_for_5(&pool, &ciclista, given).await,
            second_step(current)
        );
        let shown = proposal_for_5(&pool, &ciclista, current).await;
        assert_eq!(shown["refusal"], Value::Null, "{current}");
        assert_eq!(shown["solution"], Value::Null, "{current}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_public_pages_of_the_sample_members_list_their_solutions(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let mut listed = Vec::new();
    for (username, reader) in [
        ("vecina", Some(&vecina)),
        ("vecina", None),
        ("tendera", None),
        ("ciclista", None),
    ] {
        let uri = format!("/api/v1/members/{username}/solutions");
        let page = read(&pool, &uri, reader).await;
        let numbers: Vec<Value> = page["solutions"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["number"].clone())
            .collect();
        listed.push(Value::from(numbers));
    }

    assert_eq!(
        listed,
        [
            json!([6, 2, 1]),
            json!([2, 1]),
            json!([
                22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 5, 3
            ]),
            json!([])
        ]
    );
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_list_of_the_sample_solutions_has_a_second_page(pool: PgPool) {
    let first = read(&pool, "/api/v1/solutions", None).await;
    let second = read(&pool, "/api/v1/solutions?page=2", None).await;

    assert_eq!(first["total"], 21);
    assert_eq!(
        numbers(&first),
        [
            22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 5, 4, 3, 2
        ]
    );
    assert_eq!(numbers(&second), [1]);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_category_lists_several_sample_solutions_one_none_and_one_solution_is_in_two(
    pool: PgPool,
) {
    let under = async |category: &str| {
        let uri = format!("/api/v1/solutions?category={category}");
        numbers(&read(&pool, &uri, None).await)
    };

    assert_eq!(under("movilidad").await, [22, 14, 11, 4, 3, 2]);

    // "Otro" holds a Problem anyone sees and no Solution; "Economía" only the Hidden Problem.
    let other = read(&pool, "/api/v1/problems?category=otro", None).await;
    assert_eq!(numbers(&other), [12]);
    assert_eq!(under("otro").await, Vec::<i64>::new());
    assert_eq!(under("economia").await, Vec::<i64>::new());

    // 7 addresses two Problems, each under one Category and not the same.
    assert_eq!(problems_of(&solution(&pool, 7, None).await), [23, 14]);
    for (category, holds) in [("comunidad", 23), ("educacion", 14)] {
        let uri = format!("/api/v1/problems/{holds}");
        let filed = read(&pool, &uri, None).await["categories"].clone();
        assert_eq!(filed.as_array().unwrap().len(), 1, "{filed}");
        assert_eq!(filed[0]["slug"], category);
        assert!(under(category).await.contains(&7), "{category}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn each_word_the_seed_names_finds_what_its_comment_says(pool: PgPool) {
    for (word, problems, solutions) in [
        // A name alone, a Repository's name alone, and a description's with its accent and without.
        ("verde", vec![], vec![17]),
        ("yachay", vec![], vec![8]),
        ("brújula", vec![], vec![11]),
        ("brujula", vec![], vec![11]),
        // Both kinds, and only Solutions.
        ("mercado", vec![8], vec![20]),
        ("decibeles", vec![], vec![12]),
        // Only Problems, and neither.
        ("arboles", vec![7], vec![]),
        ("madrugada", vec![2], vec![]),
        ("inventario", vec![], vec![]),
    ] {
        for (kind, expected) in [("problems", problems), ("solutions", solutions)] {
            let uri = format!("/api/v1/{kind}/search?q={}", percent_encoded(word));
            let found = read(&pool, &uri, None).await;
            assert_eq!(found["similar"], false, "{kind}, {word}: {found}");
            assert_eq!(numbers(&found), expected, "{kind}, {word}");
        }
    }

    // More than a page of Solutions, and no Problem; and the other way round.
    for (word, problems, solutions) in [("minka", 0, 21), ("barrio", 22, 0)] {
        for (kind, expected) in [("problems", problems), ("solutions", solutions)] {
            let uri = format!("/api/v1/{kind}/search?q={word}");
            let found = read(&pool, &uri, None).await;
            assert_eq!(found["similar"], false, "{kind}, {word}: {found}");
            assert_eq!(found["total"], expected, "{kind}, {word}");
        }
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn each_word_the_seed_names_is_held_only_where_its_comment_says(pool: PgPool) {
    // Read from the rows: a search answers what it found, not in which part.
    for (word, name, path, description) in [
        ("verde", 1, 0, 0),
        ("yachay", 0, 1, 0),
        ("brújula", 0, 0, 1),
        ("decibeles", 0, 0, 1),
    ] {
        let held: (i64, i64, i64) = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE search_fold(name) LIKE '%' || search_fold($1) || '%'),
                    count(*) FILTER (WHERE path LIKE '%' || search_fold($1) || '%'),
                    count(*) FILTER (
                        WHERE search_fold(description) LIKE '%' || search_fold($1) || '%'
                    )
             FROM solutions",
        )
        .bind(word)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(held, (name, path, description), "{word}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_changes_no_solution_and_brings_back_no_statement(pool: PgPool) {
    // tendera undid hers on 18.
    sqlx::query(
        "DELETE FROM solution_addresses_problem
         USING problems WHERE problems.id = problem_id AND problems.number = 18",
    )
    .execute(&pool)
    .await
    .unwrap();
    let rows = solution_rows(&pool).await;

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    assert_eq!(solution_rows(&pool).await, rows);
    let next: i64 = sqlx::query_scalar("SELECT nextval('solutions_number_seq')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(next, 23, "a new Solution takes the next number");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_does_not_bring_back_a_removed_solution(pool: PgPool) {
    let vecina = seeded_vecina(&pool).await;
    let remove = from_the_site(Method::POST, "/api/v1/solutions/2/remove")
        .header(header::COOKIE, &vecina.cookie)
        .body(Body::empty())
        .unwrap();
    let removed = Site::new(&pool).send_from(NODE_PEER, remove).await;
    assert_eq!(removed.status, StatusCode::SEE_OTHER);

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let read = send(&pool, Method::GET, "/api/v1/solutions/2", None).await;
    assert_eq!(read.status, StatusCode::NOT_FOUND);
    assert_eq!(solutions_of(&pool, 1, None).await, [(3, false), (4, false)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_dev_seed_loads_onto_a_database_where_solution_2_was_posted_locally(pool: PgPool) {
    sqlx::query(
        "INSERT INTO solutions (number, host, host_repository_id, path, name, description,
                                created_at, updated_at)
         VALUES (2, 'github.com', 900000001, 'minka-ec/mapa-basura', 'Posted locally', 'Así.',
                 now(), now())",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let posted_locally = solution(&pool, 2, None).await;
    assert_eq!(posted_locally["name"], "Posted locally");
    assert_eq!(problems_of(&posted_locally), Vec::<i64>::new());
    assert_eq!(seeded_repositories(&pool).await.len(), 22);
}

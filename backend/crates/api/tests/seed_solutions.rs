//! The dev seed's sample **Solutions** (spec #333, "Locally"; story 56), on a freshly migrated
//! Postgres per test with the sample **Repositories** in the hosts' place: each state of a
//! **Solution** as the reads answer it, the seeded **Repositories** held to the ones the sample
//! adapter knows, what proposing each sample leads to, what the lists and the words named in the
//! seed's comments find, their own **Categories**, **Tags** and **Votes** (spec #402), and that
//! seeding again changes nothing.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::HostsAdapter;
use axum::http::{Method, StatusCode, header};
use domain::problems::{CategoryChoice, MAX_TAGS};
use domain::solutions::application::{HostAnswer, PublicRepository, RepositoryHosts};
use domain::solutions::{RepositoryAddress, RepositoryHost, SolutionText};
use serde_json::{Value, json};
use sqlx::PgPool;

use common::{
    LoggedIn, NewSolution, SolutionRow, check_repository_as, insert_solution_row, numbers,
    percent_encoded, proposal_shown_to, read, seeded_member, seeded_vecina, send,
    without_statement,
};

/// The dev seed, run again below to show that it is idempotent.
const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

/// The page of the sample **Problem** numbered 5, which has no **Solution**.
const PAGE_OF_5: &str = "/problemas/5-cuidado-de-ninos-entre-vecinos";

/// What `uri` answers `reader`, which must be found.
async fn found_at(pool: &PgPool, uri: &str, reader: Option<&LoggedIn>) -> Value {
    let cookie = reader.map(|reader| reader.cookie.as_str());
    let response = read(pool, uri, cookie).await;
    assert_eq!(response.status, StatusCode::OK, "{uri}: {}", response.body);
    response.body
}

/// The **Solution** numbered `number`, as `reader` is answered.
async fn solution(pool: &PgPool, number: i64, reader: Option<&LoggedIn>) -> Value {
    found_at(pool, &format!("/api/v1/solutions/{number}"), reader).await
}

/// The number of each **Solution** of the **Problem** numbered `problem` and whether `reader` may
/// undo that it addresses it, in order.
async fn solutions_of(pool: &PgPool, problem: i64, reader: Option<&LoggedIn>) -> Vec<(i64, bool)> {
    let uri = format!("/api/v1/problems/{problem}/solutions");
    found_at(pool, &uri, reader).await["solutions"]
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
    numbers(&solution["problems"])
}

/// Where `member` is sent on giving `repository` on the page of the **Problem** numbered 5.
async fn propose_for_5(pool: &PgPool, member: &LoggedIn, repository: &str) -> String {
    let body = format!("repository={}", percent_encoded(repository));
    let response = check_repository_as(pool, member, 5, &body).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{repository}");
    response.header(header::LOCATION).to_owned()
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

/// Every row of a **Solution**, of what one addresses and of what it carries, whole.
async fn solution_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT to_jsonb(s)::text FROM solutions AS s
         UNION ALL SELECT to_jsonb(a)::text FROM solution_addresses_problem AS a
         UNION ALL SELECT to_jsonb(c)::text FROM solution_categories AS c
         UNION ALL SELECT to_jsonb(t)::text FROM solution_tags AS t
         UNION ALL SELECT to_jsonb(v)::text FROM solution_votes AS v
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// What a sample **Solution** carries of its own, read from the rows: no read answers it yet.
#[derive(Debug, sqlx::FromRow)]
struct Carried {
    number: i64,
    hidden: bool,
    /// The slugs of its **Categories**, in the list's order.
    categories: Vec<String>,
    /// The folded forms of its **Tags**.
    tags: Vec<String>,
    /// The **Usernames** of who cast a **Vote** on it.
    voters: Vec<String>,
}

/// What each **Solution** carries, newest first.
async fn carried(pool: &PgPool) -> Vec<Carried> {
    sqlx::query_as(
        "SELECT s.number, s.hidden_at IS NOT NULL AS hidden,
                ARRAY(SELECT c.slug
                      FROM solution_categories AS sc JOIN categories AS c ON c.slug = sc.category_slug
                      WHERE sc.solution_id = s.id ORDER BY c.position) AS categories,
                ARRAY(SELECT t.folded
                      FROM solution_tags AS st JOIN tags AS t ON t.id = st.tag_id
                      WHERE st.solution_id = s.id ORDER BY t.folded) AS tags,
                ARRAY(SELECT m.username
                      FROM solution_votes AS v JOIN members AS m ON m.id = v.member_id
                      WHERE v.solution_id = s.id ORDER BY m.username) AS voters
         FROM solutions AS s ORDER BY s.created_at DESC, s.number DESC",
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
    let to_nobody = read(&pool, "/api/v1/solutions/6", None).await;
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
        let shown = proposal_shown_to(&pool, asker, 5, &address).await;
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
        let shown = proposal_shown_to(&pool, &ciclista, 5, current).await;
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
        let page = found_at(&pool, &uri, reader).await;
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
    let first = found_at(&pool, "/api/v1/solutions", None).await;
    let second = found_at(&pool, "/api/v1/solutions?page=2", None).await;

    assert_eq!(first["total"], 21);
    assert_eq!(
        numbers(&first["items"]),
        [
            22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 5, 4, 3, 2
        ]
    );
    assert_eq!(numbers(&second["items"]), [1]);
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
        numbers(&found_at(&pool, &uri, None).await["items"])
    };

    assert_eq!(under("movilidad").await, [22, 14, 11, 4, 3, 2]);

    // "Otro" holds a Problem anyone sees and no Solution; "Economía" only the Hidden Problem.
    let other = found_at(&pool, "/api/v1/problems?category=otro", None).await;
    assert_eq!(numbers(&other["items"]), [12]);
    assert_eq!(under("otro").await, Vec::<i64>::new());
    assert_eq!(under("economia").await, Vec::<i64>::new());

    // 7 addresses two Problems, each under one Category and not the same.
    assert_eq!(problems_of(&solution(&pool, 7, None).await), [23, 14]);
    for (category, holds) in [("comunidad", 23), ("educacion", 14)] {
        let uri = format!("/api/v1/problems/{holds}");
        let filed = found_at(&pool, &uri, None).await["categories"].clone();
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
        // Only in a Category's name, and only in a Tag, each on both kinds.
        ("gobierno", vec![17, 2], vec![11, 5]),
        ("accesibilidad", vec![22], vec![14, 2]),
    ] {
        for (kind, expected) in [("problems", problems), ("solutions", solutions)] {
            let uri = format!("/api/v1/{kind}/search?q={}", percent_encoded(word));
            let found = found_at(&pool, &uri, None).await;
            assert_eq!(found["similar"], false, "{kind}, {word}: {found}");
            assert_eq!(numbers(&found["items"]), expected, "{kind}, {word}");
        }
    }

    // More than a page of Solutions, and no Problem; and the other way round.
    for (word, problems, solutions) in [("minka", 0, 21), ("barrio", 22, 0)] {
        for (kind, expected) in [("problems", problems), ("solutions", solutions)] {
            let uri = format!("/api/v1/{kind}/search?q={word}");
            let found = found_at(&pool, &uri, None).await;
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
        // In what a Solution is filed under or carries, and in none of these.
        ("gobierno", 0, 0, 0),
        ("accesibilidad", 0, 0, 0),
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
async fn every_sample_solution_but_12_is_filed_under_one_to_three_categories(pool: PgPool) {
    let carried = carried(&pool).await;
    assert_eq!(carried.len(), 22);

    for solution in &carried {
        if solution.number == 12 {
            // As the release before Categories posts one: with nothing of its own.
            assert!(solution.categories.is_empty(), "{solution:?}");
            assert!(solution.tags.is_empty(), "{solution:?}");
            continue;
        }
        let slugs = &solution.categories;
        assert!(CategoryChoice::new(slugs, slugs).is_ok(), "{solution:?}");
    }
    for count in 1..=3 {
        assert!(
            carried.iter().any(|one| one.categories.len() == count),
            "none is under {count}: {carried:?}"
        );
    }

    // Its own, and not those of the Problem it addresses, which is under "Movilidad" alone.
    let walks = carried.iter().find(|one| one.number == 4).unwrap();
    assert_eq!(walks.categories, ["movilidad", "salud", "medio-ambiente"]);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_sample_solution_with_no_category_is_in_every_read_that_shows_it(pool: PgPool) {
    assert_eq!(solution(&pool, 12, None).await["name"], "Hora de dormir");
    assert_eq!(solutions_of(&pool, 16, None).await, [(12, false)]);
    for (uri, items) in [
        ("/api/v1/solutions", "/items"),
        ("/api/v1/solutions/search?q=decibeles", "/items"),
        ("/api/v1/members/tendera/solutions", "/solutions/items"),
    ] {
        let page = found_at(&pool, uri, None).await;
        let listed = numbers(page.pointer(items).unwrap());
        assert!(listed.contains(&12), "{uri}: {listed:?}");
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn some_sample_tags_are_a_solutions_alone_and_some_are_shared_with_a_problem(pool: PgPool) {
    let solutions = carried(&pool).await;
    let on_problems: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT t.folded FROM problem_tags AS pt JOIN tags AS t ON t.id = pt.tag_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let carriers = |tag: &str| -> Vec<i64> {
        solutions
            .iter()
            .filter(|one| one.tags.iter().any(|carried| carried == tag))
            .map(|one| one.number)
            .collect()
    };

    for (tag, on, with_a_problem) in [
        ("mapas", vec![14, 4, 2], false),
        ("sin conexion", vec![8, 1], false),
        ("datos abiertos", vec![3, 2], false),
        // The Hidden Solution's alone, so nobody sees it on anything.
        ("fotos", vec![6], false),
        ("buses", vec![3, 2], true),
        ("turnos", vec![13, 5], true),
        ("alumbrado publico", vec![15], true),
    ] {
        assert_eq!(carriers(tag), on, "{tag}");
        let shared = on_problems.iter().any(|carried| carried == tag);
        assert_eq!(shared, with_a_problem, "{tag}");
    }
    assert!(
        solutions.iter().find(|one| one.number == 6).unwrap().hidden,
        "{solutions:?}"
    );

    // One with as many as a post may carry, and several with none.
    assert!(solutions.iter().all(|one| one.tags.len() <= MAX_TAGS));
    assert!(solutions.iter().any(|one| one.tags.len() == MAX_TAGS));
    assert!(solutions.iter().filter(|one| one.tags.is_empty()).count() > 1);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_sample_solutions_by_votes_come_in_another_order_than_by_newest(pool: PgPool) {
    let newest: Vec<Carried> = carried(&pool)
        .await
        .into_iter()
        .filter(|one| !one.hidden)
        .collect();
    let mut by_votes: Vec<&Carried> = newest.iter().collect();
    // Stable, so the newest stays first among equals.
    by_votes.sort_by_key(|one| std::cmp::Reverse(one.voters.len()));

    let voted: Vec<(i64, usize)> = by_votes
        .iter()
        .map(|one| (one.number, one.voters.len()))
        .take_while(|(_, votes)| *votes > 0)
        .collect();
    assert_eq!(
        voted,
        [(4, 3), (12, 2), (2, 2), (20, 1), (15, 1), (8, 1), (1, 1)]
    );
    assert_ne!(
        voted[0].0, newest[0].number,
        "the most voted is not the newest"
    );

    // vecina, who logs in locally, has voted on some of those and not on the others.
    let hers: Vec<i64> = by_votes
        .iter()
        .filter(|one| one.voters.iter().any(|voter| voter == "vecina"))
        .map(|one| one.number)
        .collect();
    assert_eq!(hers, [4, 12, 20]);

    // Nobody can vote on a Hidden post, so the sample one holds none.
    let all = carried(&pool).await;
    assert!(all.iter().all(|one| !one.hidden || one.voters.is_empty()));
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_sample_solution_15_was_posted_together_with_the_problem_26(pool: PgPool) {
    let solution = solution(&pool, 15, None).await;
    let problem = found_at(&pool, "/api/v1/problems/26", None).await;

    assert_eq!(problems_of(&solution), [26]);
    assert_eq!(solution["postedBy"]["username"], "tendera");
    assert_eq!(solution["postedBy"], problem["postedBy"]);
    assert_eq!(solution["createdAt"], problem["createdAt"]);
    let said_with_it: bool = sqlx::query_scalar(
        "SELECT a.said_at = s.created_at AND a.said_by = s.posted_by
         FROM solution_addresses_problem AS a JOIN solutions AS s ON s.id = a.solution_id
         WHERE s.number = 15",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(said_with_it);

    let carried = carried(&pool).await;
    let own = carried.iter().find(|one| one.number == 15).unwrap();
    let slugs: Vec<&str> = problem["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|category| category["slug"].as_str().unwrap())
        .collect();
    assert_eq!(own.categories, slugs);
    assert_eq!(own.categories, ["seguridad", "espacio-publico"]);
    let tags: Vec<String> = sqlx::query_scalar(
        "SELECT t.folded
         FROM problem_tags AS pt
         JOIN tags AS t ON t.id = pt.tag_id
         JOIN problems AS p ON p.id = pt.problem_id
         WHERE p.number = 26 ORDER BY t.folded",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(own.tags, tags);
    assert_eq!(own.tags, ["alumbrado publico"]);
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn seeding_again_changes_no_solution_and_brings_back_no_statement(pool: PgPool) {
    // tendera undid hers on 18.
    let tendera = seeded_member(&pool, "tendera").await;
    without_statement(&pool, &tendera, 2, 18).await;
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
    let uri = "/api/v1/solutions/2/remove";
    let removed = send(&pool, Method::POST, uri, Some(&vecina.cookie)).await;
    assert_eq!(removed.status, StatusCode::SEE_OTHER);

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let read = read(&pool, "/api/v1/solutions/2", None).await;
    assert_eq!(read.status, StatusCode::NOT_FOUND);
    assert_eq!(solutions_of(&pool, 1, None).await, [(3, false), (4, false)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_dev_seed_loads_onto_a_database_where_solution_2_was_posted_locally(pool: PgPool) {
    let posted = NewSolution::named("Posted locally").in_repository(
        RepositoryHost::GitHub,
        900_000_001,
        "minka-ec/mapa-basura",
    );
    let row = SolutionRow {
        number: Some(2),
        ..SolutionRow::of(posted)
    };
    insert_solution_row(&pool, &row).await;

    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();

    let posted_locally = solution(&pool, 2, None).await;
    assert_eq!(posted_locally["name"], "Posted locally");
    assert_eq!(problems_of(&posted_locally), Vec::<i64>::new());
    assert_eq!(seeded_repositories(&pool).await.len(), 22);
}

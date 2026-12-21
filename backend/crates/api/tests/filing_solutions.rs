//! The **Categories** and **Tags** of a **Solution** (spec #402, "What a Solution gains"; ADR
//! 0027), on a freshly migrated Postgres per test with the sample **Repositories** in the hosts'
//! place: posted through each of the two routes, edited by its poster, read on every read, found
//! by their words in a search, refused with the codes of a **Problem's** form, and gone with the
//! **Solution**. They are its own: nothing done to a **Problem** changes them. The pool of Tags and
//! the cap on new ones are one for both kinds of post; what the cap does to Problems alone is in
//! `tag_cap.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{TagToMerge, merge_tag_by_name, refuse_tag_by_name, tag_given};
use axum::http::{StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, NewSolution, TestResponse, assert_sent_to, check_standalone_as, count,
    edit_problem_as, edit_solution_as, end_first_day_of, let_problems_age, let_solutions_age,
    logged_in_member, numbers, percent_encoded, post_problem_as, post_solution_as,
    post_standalone_solution_as, read_as, remove_problem_as, remove_solution_as, stored_tags,
    unlocked, until_a_statement_waits, with_problem, with_solution,
    with_solution_addressing_no_problem, with_tags_created,
};

/// Two sample **Repositories** (CONTRIBUTING.md).
const MAP: &str = "https://github.com/minka-ec/mapa-basura";
const CUTS: &str = "https://codeberg.org/minka-ec/cortes-de-agua";

/// The same as the address of a form carries them.
const MAP_IN_QUERY: &str = "https%3A%2F%2Fgithub.com%2Fminka-ec%2Fmapa-basura";
const CUTS_IN_QUERY: &str = "https%3A%2F%2Fcodeberg.org%2Fminka-ec%2Fcortes-de-agua";

/// The page of the **Problem** numbered 1, and of the **Solution** numbered 1.
const ITS_PROBLEM: &str = "/problemas/1-falta-alumbrado-en-el-parque";
const PAGE: &str = "/soluciones/1-mapa-de-la-basura";

/// Every row a post that files something leaves, but its statement.
const TABLES: [&str; 5] = [
    "solutions",
    "solution_categories",
    "solution_tags",
    "tags",
    "tag_creations",
];

/// The two routes a **Solution** is posted through.
#[derive(Debug, Clone, Copy)]
enum Way {
    /// On the page of the **Problem** numbered 1.
    OnItsProblem,
    /// From the **Repository**, naming the **Problem** numbered 1.
    FromItsRepository,
}

const BOTH_WAYS: [Way; 2] = [Way::OnItsProblem, Way::FromItsRepository];

impl Way {
    /// `member` checked [`MAP`] or [`CUTS`], `repository`, and posts it with `filing`, the
    /// fields of the **Categories** and the **Tags** as the browser writes them.
    async fn post(
        self,
        pool: &PgPool,
        member: &LoggedIn,
        repository: &str,
        filing: &str,
    ) -> TestResponse {
        let repository = format!("repository={}", percent_encoded(repository));
        check_standalone_as(pool, member, &repository).await;
        let form = format!("{repository}&{TEXT}&{filing}");
        match self {
            Self::OnItsProblem => post_solution_as(pool, member, 1, &form).await,
            Self::FromItsRepository => {
                post_standalone_solution_as(pool, member, &format!("{form}&problem=1")).await
            }
        }
    }

    /// The form a **Repository**, as [`MAP_IN_QUERY`] writes it, is posted from, which a refusal
    /// goes back to.
    fn form_of(self, repository: &str) -> String {
        let form = match self {
            Self::OnItsProblem => format!("{ITS_PROBLEM}/proponer"),
            Self::FromItsRepository => "/publicar/solucion/formulario".to_owned(),
        };
        format!("{form}?repositorio={repository}")
    }

    /// The browser is back at the form of `repository` with `code`, and with what was typed after
    /// it, which `standalone_solutions.rs` reads in full.
    fn assert_refused(self, response: &TestResponse, repository: &str, code: &str) {
        let form = self.form_of(repository);
        assert_back_with_what_was_typed(response, &format!("{form}&{code}"));
    }

    /// Where a **Solution** posted lands.
    fn posted(self) -> String {
        let page = match self {
            Self::OnItsProblem => ITS_PROBLEM,
            Self::FromItsRepository => PAGE,
        };
        format!("{page}?aviso=solucion-publicada")
    }
}

/// The browser is back at `form`, whose address names why, with [`TEXT`] after it.
fn assert_back_with_what_was_typed(response: &TestResponse, form: &str) {
    let typed = "name=Mapa%20de%20la%20basura&description=Muestra%20el%20camino.";
    let location = response.header(header::LOCATION);
    assert!(
        location.starts_with(&format!("{form}&{typed}")),
        "{location}"
    );
}

/// The text of a **Solution**, every rule kept.
const TEXT: &str = "name=Mapa+de+la+basura&description=Muestra+el+camino.";

/// Ana, who posted the **Problem** numbered 1 days ago, filed under "seguridad" and carrying
/// "parques"; and José, whom no cap of a first day holds.
async fn ana_and_jose(pool: &PgPool) -> (LoggedIn, LoggedIn) {
    let ana = logged_in_member(pool, "Ana").await;
    let problem = NewProblem::titled("Falta alumbrado en el parque")
        .described("Así.")
        .under(&["seguridad"])
        .tagged(&["parques"])
        .posted_ago(Duration::days(9));
    with_problem(pool, &ana, problem).await;
    let jose = logged_in_member(pool, "José").await;
    end_first_day_of(pool, &jose).await;
    (ana, jose)
}

/// The **Solution** numbered 1, posted by `poster` two days ago under "medio-ambiente", carrying
/// "mapas" and "parques".
async fn with_the_map(pool: &PgPool, poster: &LoggedIn) {
    let map = NewSolution::named("Mapa de la basura")
        .described("Muestra el camino.")
        .under(&["medio-ambiente"])
        .tagged(&["mapas", "parques"])
        .posted_ago(Duration::days(2));
    with_solution(pool, poster, map, 1).await;
}

/// The slugs of the **Categories** and the **Tags** `post` was read with.
fn filing_in(post: &Value) -> (Vec<&str>, Vec<&str>) {
    let categories = post["categories"].as_array().unwrap();
    let tags = post["tags"].as_array().unwrap();
    (
        categories
            .iter()
            .map(|category| category["slug"].as_str().unwrap())
            .collect(),
        tags.iter().map(|tag| tag.as_str().unwrap()).collect(),
    )
}

/// Asserts that every read that carries the **Solution** numbered 1, the only one there is, shows
/// it under `categories` and carrying `tags`.
async fn assert_read_as_filed(pool: &PgPool, categories: &[&str], tags: &[&str]) {
    let one = read_as(pool, "/api/v1/solutions/1", None).await;
    assert_eq!(one.status, StatusCode::OK);
    let expected = (categories.to_vec(), tags.to_vec());
    assert_eq!(filing_in(&one.body), expected, "its page");
    for (list, cards) in [
        ("/api/v1/solutions", "/items/0"),
        ("/api/v1/problems/1/solutions", "/solutions/0"),
        ("/api/v1/members/jose/solutions", "/solutions/items/0"),
        ("/api/v1/solutions/search?q=mapa", "/items/0"),
    ] {
        let list_read = read_as(pool, list, None).await;
        let card = list_read.body.pointer(cards).expect(list);
        assert_eq!(filing_in(card), expected, "{list}");
    }
}

/// How many rows each of [`TABLES`] has.
async fn rows(pool: &PgPool) -> [i64; 5] {
    let mut rows = [0; 5];
    for (rows, table) in rows.iter_mut().zip(TABLES) {
        *rows = count(pool, table).await;
    }
    rows
}

// Posting.

async fn posted_with_its_filing(pool: &PgPool, way: Way) {
    let (_, jose) = ana_and_jose(pool).await;

    // The Categories out of order, a Tag twice, and one the Problem created.
    let filing = "category=movilidad&category=medio-ambiente&tags=Mapas%2C+PARQUES%2C+Ciclov%C3%ADa%2C+mapas";
    let response = way.post(pool, &jose, MAP, filing).await;

    assert_sent_to(&response, &way.posted());
    assert_read_as_filed(
        pool,
        &["movilidad", "medio-ambiente"],
        &["ciclovía", "mapas", "parques"],
    )
    .await;
    assert_eq!(count(pool, "tags").await, 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_on_its_problems_page_is_read_with_its_categories_and_tags(pool: PgPool) {
    posted_with_its_filing(&pool, Way::OnItsProblem).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_posted_from_its_repository_is_read_with_its_categories_and_tags(pool: PgPool) {
    posted_with_its_filing(&pool, Way::FromItsRepository).await;
}

/// Each way of breaking a rule of the **Categories** or the **Tags**, with its code. "groseria" is
/// a **Tag** a maintainer refused.
const REFUSED: [(&str, &str); 7] = [
    ("tags=mapas", "categoria"),
    ("category=inventada&tags=mapas", "categoria"),
    (
        "category=medio-ambiente&category=movilidad&category=salud&category=seguridad&tags=mapas",
        "categorias-demasiadas",
    ),
    (
        "category=otro&category=medio-ambiente&tags=mapas",
        "categoria-otro",
    ),
    (
        "category=medio-ambiente&tags=mapas%2C+%23Quito",
        "etiqueta-forma&etiqueta=%23Quito",
    ),
    (
        "category=medio-ambiente&tags=mapas%2C+Groser%C3%ADa",
        "etiqueta-no-disponible&etiqueta=groser%C3%ADa",
    ),
    (
        "category=medio-ambiente&tags=uno%2Cdos%2Ctres%2Ccuatro%2Ccinco%2Cseis%2Csiete",
        "etiquetas-demasiadas",
    ),
];

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_refused_for_its_filing_is_back_at_its_form_stores_no_tag_and_spends_no_cap(
    pool: PgPool,
) {
    let (_, jose) = ana_and_jose(&pool).await;
    refuse_tag_by_name(&pool, &tag_given("groseria").unwrap())
        .await
        .unwrap();
    let before = rows(&pool).await;

    for way in BOTH_WAYS {
        for (filing, code) in REFUSED {
            let response = way.post(&pool, &jose, MAP, filing).await;

            way.assert_refused(&response, MAP_IN_QUERY, &format!("error={code}"));
            assert_eq!(rows(&pool).await, before, "{way:?}: {filing}");
        }
    }

    // The minute holds one post, and it is still free.
    let way = Way::FromItsRepository;
    let posted = way.post(&pool, &jose, MAP, "category=otro").await;
    assert_sent_to(&posted, &way.posted());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_refusal_carries_the_categories_ticked_and_the_tags_typed_back_to_each_form(
    pool: PgPool,
) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    let filing = "category=otro&category=salud&tags=mapas%2C+Agua";
    let back = "&tags=mapas%2C%20Agua&category=otro&category=salud";

    for way in BOTH_WAYS {
        let response = way.post(&pool, &jose, CUTS, filing).await;
        let location = response.header(header::LOCATION);
        assert!(location.contains(back), "{way:?}: {location}");
    }
    let edited = edit_solution_as(&pool, &jose, 1, &format!("{TEXT}&{filing}")).await;
    let location = edited.header(header::LOCATION);
    assert!(location.ends_with(back), "{location}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_merged_tag_is_stored_as_the_one_it_was_merged_into(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    let merge = TagToMerge::read("plazas", "parques").unwrap();
    // A Problem of the test's own carries it, so that there is a Tag to merge.
    let beto = logged_in_member(&pool, "Beto").await;
    let plazas = NewProblem::titled("Plazas a oscuras").tagged(&["plazas"]);
    with_problem(&pool, &beto, plazas).await;
    merge_tag_by_name(&pool, &merge).await.unwrap();

    let way = Way::OnItsProblem;
    way.post(&pool, &jose, MAP, "category=medio-ambiente&tags=Plazas")
        .await;
    assert_read_as_filed(&pool, &["medio-ambiente"], &["parques"]).await;

    let edit = format!("{TEXT}&category=medio-ambiente&tags=mapas%2C+plazas");
    edit_solution_as(&pool, &jose, 1, &edit).await;
    assert_read_as_filed(&pool, &["medio-ambiente"], &["mapas", "parques"]).await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_filed_under_no_category_as_the_release_before_posted_it_is_read_without_error(
    pool: PgPool,
) {
    let (_, jose) = ana_and_jose(&pool).await;
    let map = NewSolution::named("Mapa de la basura").under(&[]);
    with_solution_addressing_no_problem(&pool, &jose, map).await;

    for (uri, card) in [
        ("/api/v1/solutions/1", ""),
        ("/api/v1/solutions", "/items/0"),
    ] {
        let read = read_as(&pool, uri, None).await;
        assert_eq!(read.status, StatusCode::OK, "{uri}");
        let solution = read.body.pointer(card).unwrap();
        assert_eq!(filing_in(solution), (vec![], vec![]), "{uri}");
    }
}

// The words they add to search (ADR 0023).

/// The numbers of the **Solutions** a search of `words` matches exactly, in its order.
async fn found(pool: &PgPool, words: &str) -> Vec<i64> {
    let uri = format!("/api/v1/solutions/search?q={}", percent_encoded(words));
    let response = read_as(pool, &uri, None).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["similar"], false, "{words:?}");
    numbers(&response.body["items"])
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_only_in_its_categorys_name_or_in_a_tag_finds_one_posted_either_way(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    let filing = "category=movilidad&category=servicios-basicos&tags=Ciclov%C3%ADa+rota%2C+norte";

    for (way, repository) in BOTH_WAYS.into_iter().zip([MAP, CUTS]) {
        let response = way.post(&pool, &jose, repository, filing).await;
        assert_sent_to(&response, &way.posted().replace("/1-mapa", "/2-mapa"));
        let_solutions_age(&pool, Duration::HOUR).await;
    }

    for word in [
        "transporte",
        "movilidad",
        "básicos",
        "BASICOS",
        "ciclovía",
        "ciclovia",
        "Ciclovía rota",
        "norte",
    ] {
        assert_eq!(found(&pool, word).await, [2, 1], "{word:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_of_its_categories_and_tags_changes_the_words_that_find_it(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    for word in ["ambiente", "parques"] {
        assert_eq!(found(&pool, word).await, [1], "{word:?}");
    }

    let edit = format!("{TEXT}&category=salud&tags=sem%C3%A1foro");
    let response = edit_solution_as(&pool, &jose, 1, &edit).await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    for gone in ["ambiente", "parques"] {
        assert!(found(&pool, gone).await.is_empty(), "{gone:?}");
    }
    for added in ["salud", "semáforo", "semaforo"] {
        assert_eq!(found(&pool, added).await, [1], "{added:?}");
    }
}

// Editing.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_poster_edits_its_categories_and_tags_and_that_alone_is_an_edit(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    let edit = format!("{TEXT}&category=salud&category=movilidad&tags=parques%2C+rutas");

    let response = edit_solution_as(&pool, &jose, 1, &edit).await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    assert_read_as_filed(&pool, &["movilidad", "salud"], &["parques", "rutas"]).await;
    let solution = read_as(&pool, "/api/v1/solutions/1", None).await.body;
    assert!(solution["editedAt"].is_string(), "{solution}");
    // "mapas" went with the last post that carried it.
    let tags = stored_tags(&pool).await;
    let folded: Vec<&str> = tags.iter().map(|(folded, _)| folded.as_str()).collect();
    assert_eq!(folded, ["parques", "rutas"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn saved_as_it_is_filed_in_another_order_and_spelling_it_is_not_edited(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    let edit = format!("{TEXT}&category=medio-ambiente&tags=PARQUES%2C+Mapas");

    let response = edit_solution_as(&pool, &jose, 1, &edit).await;

    assert_sent_to(&response, &format!("{PAGE}?aviso=editado"));
    let solution = read_as(&pool, "/api/v1/solutions/1", None).await.body;
    assert_eq!(solution["editedAt"], json!(null));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_edits_neither_its_categories_nor_its_tags(pool: PgPool) {
    let (ana, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    let edit = format!("{TEXT}&category=salud&tags=rutas");

    let response = edit_solution_as(&pool, &ana, 1, &edit).await;

    assert_sent_to(&response, "/soluciones/1");
    assert_read_as_filed(&pool, &["medio-ambiente"], &["mapas", "parques"]).await;
    assert_eq!(count(&pool, "tags").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_edit_refused_for_its_filing_is_back_at_its_page_and_changes_nothing(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    refuse_tag_by_name(&pool, &tag_given("groseria").unwrap())
        .await
        .unwrap();
    let before = rows(&pool).await;

    for (filing, code) in REFUSED {
        let edit = format!("{TEXT}&{filing}");
        let response = edit_solution_as(&pool, &jose, 1, &edit).await;

        assert_back_with_what_was_typed(&response, &format!("{PAGE}/editar?error={code}"));
        assert_eq!(rows(&pool).await, before, "{filing}");
    }
    assert_read_as_filed(&pool, &["medio-ambiente"], &["mapas", "parques"]).await;
}

// The cap on new Tags, one for both kinds.

/// `prefix1, prefix2, ...` up to 6, as the form's field writes them.
fn six_new(prefix: &str) -> String {
    (1..=6)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join("%2C+")
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn twenty_new_tags_on_both_kinds_in_a_day_refuse_the_next_on_either(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    let bus = "title=No+pasa+el+bus&description=Desde+mayo.&category=movilidad";
    with_tags_created(&pool, &jose, 7, Duration::hours(1)).await;
    let problem = post_problem_as(&pool, &jose, &format!("{bus}&tags={}", six_new("a"))).await;
    assert_sent_to(&problem, "/problemas/2-no-pasa-el-bus?aviso=publicado");
    let_problems_age(&pool, Duration::minutes(2)).await;
    let way = Way::FromItsRepository;
    let six = format!("category=medio-ambiente&tags={}", six_new("b"));
    assert_sent_to(&way.post(&pool, &jose, MAP, &six).await, &way.posted());
    let_solutions_age(&pool, Duration::minutes(2)).await;
    // The twentieth, on an edit.
    let twentieth = format!(
        "{TEXT}&category=medio-ambiente&tags={}",
        six_new("b").replace("b6", "c1")
    );
    let saved = edit_solution_as(&pool, &jose, 1, &twentieth).await;
    assert_sent_to(&saved, &format!("{PAGE}?aviso=editado"));
    let before = rows(&pool).await;

    // The seven leave the day in 23 hours.
    let code = "error=limite-etiquetas&horas=23";
    let one_more = "category=medio-ambiente&tags=d1";
    for way in BOTH_WAYS {
        let response = way.post(&pool, &jose, CUTS, one_more).await;
        way.assert_refused(&response, CUTS_IN_QUERY, code);
    }
    let edited = edit_solution_as(&pool, &jose, 1, &format!("{TEXT}&{one_more}")).await;
    assert_back_with_what_was_typed(&edited, &format!("{PAGE}/editar?{code}"));
    let edited = edit_problem_as(&pool, &jose, 2, &format!("{bus}&tags=d1")).await;
    assert_sent_to(
        &edited,
        &format!("/problemas/2-no-pasa-el-bus/editar?{code}"),
    );
    let another = "title=Sin+agua&description=Desde+ayer.&category=salud&tags=d1";
    let posted = post_problem_as(&pool, &jose, another).await;
    assert_sent_to(&posted, &format!("/publicar?{code}"));
    assert_eq!(rows(&pool).await, before);
    assert_eq!(count(&pool, "problems").await, 2);

    // One that exists already is no new Tag.
    let known = way
        .post(&pool, &jose, CUTS, "category=medio-ambiente&tags=a1")
        .await;
    let landed = known.header(header::LOCATION);
    assert!(landed.ends_with("?aviso=solucion-publicada"), "{landed}");
}

// A Solution's are its own.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nothing_done_to_its_problem_nor_the_cleanup_changes_a_solutions_categories_and_tags(
    pool: PgPool,
) {
    let (ana, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;

    let refiled = "title=Falta+alumbrado+en+el+parque&description=As%C3%AD.&category=salud";
    let edited = edit_problem_as(&pool, &ana, 1, refiled).await;
    assert_sent_to(&edited, &format!("{ITS_PROBLEM}?aviso=editado"));
    // No Problem carries "parques" now, and none ever carried "mapas".
    assert_read_as_filed(&pool, &["medio-ambiente"], &["mapas", "parques"]).await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();
    assert_read_as_filed(&pool, &["medio-ambiente"], &["mapas", "parques"]).await;

    remove_problem_as(&pool, &ana, 1).await;
    let solution = read_as(&pool, "/api/v1/solutions/1", None).await.body;
    assert_eq!(
        filing_in(&solution),
        (vec!["medio-ambiente"], vec!["mapas", "parques"])
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn nothing_done_to_a_solution_changes_its_problems_categories_and_tags(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    let its_problem = || read_as(&pool, "/api/v1/problems/1", None);

    edit_solution_as(&pool, &jose, 1, &format!("{TEXT}&category=salud")).await;
    let after_the_edit = its_problem().await.body;
    remove_solution_as(&pool, &jose, 1).await;
    let after_the_removal = its_problem().await.body;

    for problem in [after_the_edit, after_the_removal] {
        assert_eq!(filing_in(&problem), (vec!["seguridad"], vec!["parques"]));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn removing_one_leaves_none_of_its_categories_and_tags_nor_a_tag_no_post_carries(
    pool: PgPool,
) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;

    let response = remove_solution_as(&pool, &jose, 1).await;

    assert_sent_to(&response, "/?aviso=solucion-eliminada");
    for table in ["solutions", "solution_categories", "solution_tags"] {
        assert_eq!(count(&pool, table).await, 0, "{table}");
    }
    let parques = ("parques".to_owned(), "parques".to_owned());
    assert_eq!(stored_tags(&pool).await, [parques]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_waits_for_a_ruling_on_its_tag_before_it_takes_any_off(pool: PgPool) {
    let (_, jose) = ana_and_jose(&pool).await;
    with_the_map(&pool, &jose).await;
    // As a refusal or a merge holds the Tag, before it deletes the Tag's links.
    let mut ruling = pool.begin().await.unwrap();
    sqlx::query("SELECT FROM tags WHERE folded = 'mapas' FOR UPDATE")
        .execute(&mut *ruling)
        .await
        .unwrap();

    let (response, links_free) = tokio::join!(remove_solution_as(&pool, &jose, 1), async {
        until_a_statement_waits(&pool).await;
        let free = unlocked(&pool, "solution_tags").await;
        ruling.commit().await.unwrap();
        free
    });

    // Were a link taken already, the ruling would wait for it, and each for the other.
    assert_eq!(links_free, 2);
    assert_sent_to(&response, "/?aviso=solucion-eliminada");
    assert_eq!(count(&pool, "solution_tags").await, 0);
}

//! The schema check `backend serve` runs at startup (ADR 0007): every migration embedded in the
//! binary must be applied, while migrations the binary does not know (applied by a newer
//! release before a rollback) are tolerated. Also what the migrations leave behind that no
//! query reads yet, and what a search finds among the rows an older release writes.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MIGRATOR, SchemaError, check_schema};
use axum::http::{Method, StatusCode};
use sqlx::PgPool;

use common::send;

fn embedded_versions() -> Vec<i64> {
    MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| migration.version)
        .collect()
}

fn missing(result: Result<(), SchemaError>) -> Vec<i64> {
    match result {
        Err(SchemaError::Missing(versions)) => versions,
        other => panic!("expected missing migrations, got {other:?}"),
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_passes(pool: PgPool) {
    check_schema(&pool).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_database_never_migrated_fails_with_every_embedded_migration(pool: PgPool) {
    assert_eq!(missing(check_schema(&pool).await), embedded_versions());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_missing_migration_fails_naming_it(pool: PgPool) {
    let latest = *embedded_versions().last().unwrap();
    sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
        .bind(latest)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(missing(check_schema(&pool).await), vec![latest]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_migration_that_failed_counts_as_not_applied(pool: PgPool) {
    let latest = *embedded_versions().last().unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET success = false WHERE version = $1")
        .bind(latest)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(missing(check_schema(&pool).await), vec![latest]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_newer_unknown_migration_is_tolerated(pool: PgPool) {
    // What a rollback sees: a newer release applied a migration this binary does not embed.
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99991231235959, 'from a newer release', true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    check_schema(&pool).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_search_extensions(pool: PgPool) {
    // Keyword search needs them (ADR 0023).
    let installed: Vec<String> = sqlx::query_scalar(
        "SELECT extname::text FROM pg_extension
         WHERE extname IN ('unaccent', 'pg_trgm') ORDER BY extname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(installed, ["pg_trgm", "unaccent"]);
}

/// The migration that gives every Problem its number (ADR 0018).
const NUMBER_PROBLEMS: i64 = 20261211130000;

#[sqlx::test(migrations = false)]
async fn problems_that_predate_their_numbers_are_numbered_in_order_of_creation(pool: PgPool) {
    let before = embedded_versions()
        .into_iter()
        .take_while(|version| *version < NUMBER_PROBLEMS)
        .last()
        .unwrap();
    MIGRATOR.run_to(before, &pool).await.unwrap();
    // Inserted out of order of creation, two of them at the same instant so the id breaks the tie.
    sqlx::query(
        "INSERT INTO problems (id, title, description, created_at)
         VALUES ('019af5a0-6c00-7000-8000-000000000003', 'Third', '', '2026-03-01Z'),
                ('019af5a0-6c00-7000-8000-000000000002', 'Second', '', '2026-02-01Z'),
                ('019af5a0-6c00-7000-8000-000000000001', 'First', '', '2026-02-01Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    MIGRATOR.run(&pool).await.unwrap();
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Fourth', '')")
        .execute(&pool)
        .await
        .unwrap();

    let numbered: Vec<(i64, String)> =
        sqlx::query_as("SELECT number, title FROM problems ORDER BY number")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        numbered,
        [
            (1, "First".to_owned()),
            (2, "Second".to_owned()),
            (3, "Third".to_owned()),
            (4, "Fourth".to_owned()),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_vote_by_the_same_member_on_the_same_problem_is_refused(pool: PgPool) {
    // One Vote per Member per Problem is a rule the schema itself holds (spec #237).
    sqlx::query(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ('019af5a0-6c00-7000-8000-0000000000a1', 'vecina', 'vecina', now(), 2)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO problems (id, title, description)
         VALUES ('019af5a0-6c00-7000-8000-000000000001', 'Sin agua', '')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let cast = "INSERT INTO votes (problem_id, member_id, cast_at)
                VALUES ('019af5a0-6c00-7000-8000-000000000001',
                        '019af5a0-6c00-7000-8000-0000000000a1', now())";
    sqlx::query(cast).execute(&pool).await.unwrap();

    let second = sqlx::query(cast).execute(&pool).await.unwrap_err();

    let refusal = second.as_database_error().unwrap();
    assert_eq!(refusal.constraint(), Some("votes_pkey"));
}

/// The Member the tests below post, vote and remove as.
const MEMBER: &str = "019af5a0-6c00-7000-8000-0000000000a1";
/// The Problem the tests below vote on, report and delete.
const PROBLEM: &str = "019af5a0-6c00-7000-8000-000000000001";

async fn insert_member(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ($1::uuid, 'vecina', 'vecina', now(), 2)",
    )
    .bind(MEMBER)
    .execute(pool)
    .await
    .unwrap();
}

/// Records a Removed post of `kind` and `number`, posted by the Member above.
async fn record_removal(pool: &PgPool, kind: &str, number: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
         VALUES ($1, $2, now() - interval '1 hour', now(), $3::uuid)",
    )
    .bind(kind)
    .bind(number)
    .bind(MEMBER)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_record_of_the_same_removed_post_is_refused(pool: PgPool) {
    // A kind and number name at most one Removed post (spec #249, ADR 0018).
    insert_member(&pool).await;
    record_removal(&pool, "problem", 7).await.unwrap();

    let second = record_removal(&pool, "problem", 7).await.unwrap_err();

    let refusal = second.as_database_error().unwrap();
    assert_eq!(refusal.constraint(), Some("removed_posts_pkey"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_problem_and_a_removed_solution_may_share_a_number(pool: PgPool) {
    insert_member(&pool).await;
    record_removal(&pool, "problem", 7).await.unwrap();

    record_removal(&pool, "solution", 7).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_record_of_an_unknown_kind_is_refused(pool: PgPool) {
    insert_member(&pool).await;

    let refusal = record_removal(&pool, "comment", 7).await.unwrap_err();

    assert_eq!(
        refusal.as_database_error().unwrap().constraint(),
        Some("removed_posts_kind_is_known")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_member_row_clears_them_from_their_records_and_keeps_the_records(pool: PgPool) {
    // After a rollback, a release older than removing deletes a leaving Member's row (ADR 0007).
    insert_member(&pool).await;
    record_removal(&pool, "problem", 7).await.unwrap();

    sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();

    let posters: Vec<Option<uuid::Uuid>> =
        sqlx::query_scalar("SELECT posted_by FROM removed_posts WHERE number = 7")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(posters, [None]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_problem_row_deletes_its_reports_and_votes(pool: PgPool) {
    // Removing a Problem erases what is attached to it (ADR 0022, spec #249).
    insert_member(&pool).await;
    sqlx::query("INSERT INTO problems (id, title, description) VALUES ($1::uuid, 'Sin agua', '')")
        .bind(PROBLEM)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO votes (problem_id, member_id, cast_at) VALUES ($1::uuid, $2::uuid, now())",
    )
    .bind(PROBLEM)
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, received_at)
         VALUES ($1::uuid, 'spam', 'Publicidad', now())",
    )
    .bind(PROBLEM)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("DELETE FROM problems")
        .execute(&pool)
        .await
        .unwrap();

    let left: (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM votes), (SELECT count(*) FROM reports)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(left, (0, 0));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_has_no_edit_date_until_it_is_edited(pool: PgPool) {
    // A Problem the release before editing posts, naming its columns, is not edited (spec #249).
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Sin agua', '')")
        .execute(&pool)
        .await
        .unwrap();

    let edited: Option<time::OffsetDateTime> = sqlx::query_scalar("SELECT edited_at FROM problems")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(edited, None);
}

/// One text of every kind the two folds of ADR 0013 must agree on (spec #268, "Folding"): every
/// letter the fold handles, in both cases, other accented letters, digits and punctuation.
///
/// Capitals outside Spanish, such as `Ç` and `Ö`, are left out on purpose: the database
/// lowercases every capital Unicode knows and the `domain` crate only ASCII and the Spanish
/// letters, so they differ there, and search is the more forgiving one (spec #268, "One
/// difference is accepted").
const FOLD_SAMPLE: [&str; 9] = [
    "áéíóúüñ",
    "ÁÉÍÓÚÜÑ",
    "Organización del JARDÍN de los niños",
    "Pingüino en el AÑO",
    "abcxyz ABCXYZ",
    "àèìòù âêîôû ç ö ã ø ß",
    "0123456789",
    "¿Qué? ¡Sí! «comillas» - (paréntesis), punto. 50% @#&*/_",
    "",
];

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_database_and_the_domain_crate_fold_every_sample_alike(pool: PgPool) {
    for text in FOLD_SAMPLE {
        let in_the_database: String = sqlx::query_scalar("SELECT search_fold($1)")
            .bind(text)
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(
            in_the_database,
            domain::text::fold_all(text),
            "folding {text:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_fold_is_immutable_so_a_generated_column_may_use_it(pool: PgPool) {
    let volatility: String =
        sqlx::query_scalar("SELECT provolatile::text FROM pg_proc WHERE proname = 'search_fold'")
            .fetch_one(&pool)
            .await
            .unwrap();

    assert_eq!(volatility, "i");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problems_search_column_is_generated_and_indexed_with_gin(pool: PgPool) {
    let generated: String = sqlx::query_scalar(
        "SELECT attgenerated::text FROM pg_attribute
         WHERE attrelid = 'problems'::regclass AND attname = 'search'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let index_methods: Vec<String> = sqlx::query_scalar(
        "SELECT am.amname::text FROM pg_index i
         JOIN pg_class c ON c.oid = i.indexrelid
         JOIN pg_am am ON am.oid = c.relam
         JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = ANY (i.indkey)
         WHERE i.indrelid = 'problems'::regclass AND a.attname = 'search'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(generated, "s", "stored generated");
    assert_eq!(index_methods, ["gin"]);
}

/// The words of the Problem's search text, without their positions and weights.
async fn search_words(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT unnest(tsvector_to_array(search)) FROM problems ORDER BY 1")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_without_naming_its_search_text_has_it_filled_in(pool: PgPool) {
    // What the release before search runs: it names its columns and never `search` (ADR 0007).
    sqlx::query(
        "INSERT INTO problems (title, description, place)
         VALUES ('Organización del JARDÍN', 'Faltan árboles', 'Barrio Niño')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let words = search_words(&pool).await;

    for expected in [
        "organiz",
        "organizacion",
        "jardin",
        "falt",
        "arbol",
        "barri",
        "niñ",
        "nin",
    ] {
        assert!(
            words.contains(&expected.to_owned()),
            "{expected:?} in {words:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_posted_by_the_release_before_search_is_found_by_a_word_typed_without_its_accent(
    pool: PgPool,
) {
    // The release before search posts with this statement, which never names `search`; it still
    // serves while the migration runs, and again after a rollback (ADR 0007). What it posts
    // must be found by the search of the release that added the column.
    sqlx::query(
        "INSERT INTO problems (id, title, description, place, posted_by, created_at, updated_at)
         VALUES (gen_random_uuid(), 'Los baños del JARDÍN', 'Faltan árboles', 'Barrio Niño',
                 NULL, now(), now())",
    )
    .execute(&pool)
    .await
    .unwrap();

    // Only the fold finds `banos`: the stemmer drops the í of `jardín` but keeps the ñ of `baños`.
    let response = send(
        &pool,
        Method::GET,
        "/api/v1/problems/search?q=banos+jardin",
        None,
    )
    .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["similar"], false);
    assert_eq!(response.body["total"], 1);
    assert_eq!(response.body["items"][0]["title"], "Los baños del JARDÍN");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_search_text_weighs_the_title_above_the_place_above_the_description(pool: PgPool) {
    sqlx::query(
        "INSERT INTO problems (title, description, place) VALUES ('semáforo', 'basura', 'parque')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let weighted: Vec<String> = sqlx::query_scalar(
        "SELECT lexeme || ':' || array_to_string(weights, ',')
         FROM problems, unnest(search) ORDER BY lexeme",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    // Each word twice, as written and folded, which stem alike here.
    assert_eq!(weighted, ["basur:C,C", "parqu:B,B", "semafor:A,A"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_whose_title_is_edited_has_the_new_titles_words_and_none_of_the_old(
    pool: PgPool,
) {
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Sin agua', '')")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query("UPDATE problems SET title = 'Semáforo roto'")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(search_words(&pool).await, ["rot", "semafor"]);
}

/// The migration that stores a **Problem's** **Images**, a **Member's** **Avatar** key and the
/// upload log (spec #281, "The tables").
const PICTURES: i64 = 20261213140000;

/// A key as the API makes them: 128 random bits in lowercase hex (spec #281, "Keys").
const IMAGE_KEY: &str = "00112233445566778899aabbccddeeff";
/// The key of a second **Image** on the same **Problem**.
const OTHER_IMAGE_KEY: &str = "0123456789abcdef0123456789abcdef";
/// The key of the **Avatar** of the **Member** above.
const AVATAR_KEY: &str = "ffeeddccbbaa99887766554433221100";

async fn insert_problem(pool: &PgPool) {
    sqlx::query("INSERT INTO problems (id, title, description) VALUES ($1::uuid, 'Sin agua', '')")
        .bind(PROBLEM)
        .execute(pool)
        .await
        .unwrap();
}

/// Stores an **Image** keyed `key` on the **Problem** above, with `description`.
async fn add_image(pool: &PgPool, key: &str, description: Option<&str>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
         VALUES ($1, $2::uuid, $3, 1600, 1200, now())",
    )
    .bind(key)
    .bind(PROBLEM)
    .bind(description)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_picture_tables_and_the_avatar_column(pool: PgPool) {
    assert!(embedded_versions().contains(&PICTURES));
    let columns: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, data_type::text, is_nullable::text
         FROM information_schema.columns
         WHERE table_schema = 'public'
           AND (table_name IN ('problem_images', 'picture_uploads')
                OR (table_name = 'members' AND column_name = 'avatar_key'))
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let expected = [
        ("members", "avatar_key", "text", "YES"),
        ("picture_uploads", "id", "uuid", "NO"),
        ("picture_uploads", "kind", "text", "NO"),
        ("picture_uploads", "member_id", "uuid", "YES"),
        (
            "picture_uploads",
            "uploaded_at",
            "timestamp with time zone",
            "NO",
        ),
        ("problem_images", "key", "text", "NO"),
        ("problem_images", "problem_id", "uuid", "NO"),
        ("problem_images", "description", "text", "YES"),
        ("problem_images", "width", "bigint", "NO"),
        ("problem_images", "height", "bigint", "NO"),
        (
            "problem_images",
            "added_at",
            "timestamp with time zone",
            "NO",
        ),
    ]
    .map(|(table, column, kind, nullable)| {
        (
            table.to_owned(),
            column.to_owned(),
            kind.to_owned(),
            nullable.to_owned(),
        )
    });
    assert_eq!(columns, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_picture_tables_are_indexed_for_upload_order_and_the_caps(pool: PgPool) {
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes
         WHERE tablename IN ('problem_images', 'picture_uploads') ORDER BY indexname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(
        indexes,
        [
            "CREATE INDEX picture_uploads_member_id_uploaded_at_idx \
             ON public.picture_uploads USING btree (member_id, uploaded_at)",
            "CREATE UNIQUE INDEX picture_uploads_pkey ON public.picture_uploads USING btree (id)",
            "CREATE INDEX picture_uploads_uploaded_at_idx \
             ON public.picture_uploads USING btree (uploaded_at)",
            "CREATE UNIQUE INDEX problem_images_pkey ON public.problem_images USING btree (key)",
            "CREATE INDEX problem_images_problem_id_added_at_key_idx \
             ON public.problem_images USING btree (problem_id, added_at, key)",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_description_of_200_characters_is_kept_and_one_of_201_is_refused(pool: PgPool) {
    insert_problem(&pool).await;
    // Characters, not bytes: "ñ" is two bytes.
    add_image(&pool, IMAGE_KEY, Some(&"ñ".repeat(200)))
        .await
        .unwrap();

    let refusal = add_image(&pool, OTHER_IMAGE_KEY, Some(&"ñ".repeat(201)))
        .await
        .unwrap_err();

    assert_eq!(
        refusal.as_database_error().unwrap().constraint(),
        Some("problem_images_description_at_most_200_characters")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_without_a_description_is_kept(pool: PgPool) {
    insert_problem(&pool).await;

    add_image(&pool, IMAGE_KEY, None).await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_key_that_is_not_128_bits_in_lowercase_hex_is_refused(pool: PgPool) {
    // A key becomes part of an object's name, so nothing else may reach the store (ADR 0024).
    insert_problem(&pool).await;
    insert_member(&pool).await;

    for key in [
        "../../avatars/x",
        "00112233445566778899AABBCCDDEEFF",
        "0011",
    ] {
        let image = add_image(&pool, key, None).await.unwrap_err();
        assert_eq!(
            image.as_database_error().unwrap().constraint(),
            Some("problem_images_key_is_128_bits_in_hex"),
            "{key:?}"
        );
        let avatar = sqlx::query("UPDATE members SET avatar_key = $1")
            .bind(key)
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(
            avatar.as_database_error().unwrap().constraint(),
            Some("members_avatar_key_is_128_bits_in_hex"),
            "{key:?}"
        );
    }
}

/// An upload as the log holds it: the kind, the **Member** and the time.
type LoggedUpload = (String, Option<uuid::Uuid>, time::OffsetDateTime);

/// Logs an accepted upload of `kind` by the **Member** above, `hours_ago` hours ago.
async fn log_upload(pool: &PgPool, kind: &str, hours_ago: i32) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         VALUES ($1, $2::uuid, '2026-12-13T12:00:00Z'::timestamptz - make_interval(hours => $3))",
    )
    .bind(kind)
    .bind(MEMBER)
    .bind(hours_ago)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_upload_of_an_unknown_kind_is_refused(pool: PgPool) {
    insert_member(&pool).await;
    log_upload(&pool, "image", 0).await.unwrap();
    log_upload(&pool, "avatar", 0).await.unwrap();

    let refusal = log_upload(&pool, "video", 0).await.unwrap_err();

    assert_eq!(
        refusal.as_database_error().unwrap().constraint(),
        Some("picture_uploads_kind_is_known")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_removed_by_the_release_before_pictures_takes_its_images_with_it(pool: PgPool) {
    // After a rollback, the older release removes a Problem with these statements, which name
    // no picture table (ADR 0007, spec #281 "Rollback"); the reference takes its Images.
    insert_member(&pool).await;
    insert_problem(&pool).await;
    add_image(&pool, IMAGE_KEY, Some("La esquina"))
        .await
        .unwrap();
    add_image(&pool, OTHER_IMAGE_KEY, None).await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM votes WHERE problem_id = $1::uuid",
        "DELETE FROM reports WHERE problem_id = $1::uuid",
        "DELETE FROM problems WHERE id = $1::uuid",
    ] {
        sqlx::query(older_write)
            .bind(PROBLEM)
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO removed_posts (kind, number, posted_at, removed_at, posted_by)
         VALUES ('problem', 1, now(), now(), $1::uuid)",
    )
    .bind(MEMBER)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();

    let images: i64 = sqlx::query_scalar("SELECT count(*) FROM problem_images")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(images, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_erased_by_the_release_before_pictures_keeps_their_uploads_counted(pool: PgPool) {
    // After a rollback, the older release's leave runs these statements, which name neither the
    // Avatar nor the upload log (ADR 0007, spec #281 "Rollback"). The Avatar key goes with the
    // row; the log keeps each upload's time, naming nobody, so the site-wide caps still count it.
    insert_member(&pool).await;
    sqlx::query("UPDATE members SET avatar_key = $1 WHERE id = $2::uuid")
        .bind(AVATAR_KEY)
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();
    log_upload(&pool, "avatar", 2).await.unwrap();
    log_upload(&pool, "image", 1).await.unwrap();
    let logged = "SELECT kind, member_id, uploaded_at FROM picture_uploads ORDER BY uploaded_at";
    let before: Vec<LoggedUpload> = sqlx::query_as(logged).fetch_all(&pool).await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM sessions WHERE member_id = $1::uuid",
        "DELETE FROM logins WHERE member_id = $1::uuid",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1::uuid",
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "DELETE FROM members WHERE id = $1::uuid",
    ] {
        sqlx::query(older_write)
            .bind(MEMBER)
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();

    let avatars: i64 = sqlx::query_scalar("SELECT count(avatar_key) FROM members")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(avatars, 0);
    let after: Vec<LoggedUpload> = sqlx::query_as(logged).fetch_all(&pool).await.unwrap();
    let expected: Vec<_> = before
        .into_iter()
        .map(|(kind, _, uploaded_at)| (kind, None, uploaded_at))
        .collect();
    assert_eq!(after, expected);
}

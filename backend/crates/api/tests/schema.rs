//! The schema check `backend serve` runs at startup (ADR 0007): every migration embedded in the
//! binary must be applied, while migrations the binary does not know (applied by a newer
//! release before a rollback) are tolerated. Also what the migrations leave behind that no
//! query reads yet, what a search finds among the rows an older release writes, and the dev
//! seed's Categories and Tags, a Solution's among them, whose searched words are rebuilt here from
//! the tables.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{MIGRATOR, SchemaError, check_schema, remove_votes_by_username};
use axum::http::StatusCode;
use serde_json::json;
use sqlx::{PgPool, Row};

use common::{
    ana_and_two_posts, block, block_list_key, count, empty_store, logged_in_member, read,
    with_comment, with_votes_on_comments,
};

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
    let response = read(&pool, "/api/v1/problems/search?q=banos+jardin", None).await;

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
        // Nullable since an Image may be on a Solution instead (spec #333).
        ("problem_images", "problem_id", "uuid", "YES"),
        ("problem_images", "description", "text", "YES"),
        ("problem_images", "width", "bigint", "NO"),
        ("problem_images", "height", "bigint", "NO"),
        (
            "problem_images",
            "added_at",
            "timestamp with time zone",
            "NO",
        ),
        ("problem_images", "solution_id", "uuid", "YES"),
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
            "CREATE INDEX problem_images_solution_id_added_at_key_idx \
             ON public.problem_images USING btree (solution_id, added_at, key)",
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

/// The migration that stores **Categories**, **Tags**, their links to a **Problem** and the
/// searched words they add to it (spec #311, "The tables").
const CATEGORIES_AND_TAGS: i64 = 20261214120000;

/// A **Tag** as the tests below store it.
const TAG: &str = "019af5a0-6c00-7000-8000-0000000000c1";

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_category_and_tag_tables_and_the_classification_column(
    pool: PgPool,
) {
    assert!(embedded_versions().contains(&CATEGORIES_AND_TAGS));
    check_schema(&pool).await.unwrap();
    let columns: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, data_type::text, is_nullable::text,
                column_default::text
         FROM information_schema.columns
         WHERE table_schema = 'public'
           AND (table_name IN ('categories', 'problem_categories', 'tags', 'problem_tags',
                               'refused_tags', 'merged_tags', 'tag_creations')
                OR (table_name = 'problems' AND column_name = 'classification'))
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let expected = [
        ("categories", "slug", "text", "NO", None),
        ("categories", "name", "text", "NO", None),
        ("categories", "position", "bigint", "NO", None),
        ("merged_tags", "folded", "text", "NO", None),
        ("merged_tags", "display", "text", "NO", None),
        ("problem_categories", "problem_id", "uuid", "NO", None),
        ("problem_categories", "category_slug", "text", "NO", None),
        ("problem_tags", "problem_id", "uuid", "NO", None),
        ("problem_tags", "tag_id", "uuid", "NO", None),
        ("problems", "classification", "text", "NO", Some("''::text")),
        ("refused_tags", "folded", "text", "NO", None),
        ("tag_creations", "id", "uuid", "NO", Some("uuidv7()")),
        ("tag_creations", "member_id", "uuid", "NO", None),
        (
            "tag_creations",
            "created_at",
            "timestamp with time zone",
            "NO",
            None,
        ),
        ("tags", "id", "uuid", "NO", Some("uuidv7()")),
        ("tags", "folded", "text", "NO", None),
        ("tags", "display", "text", "NO", None),
    ]
    .map(|(table, column, kind, nullable, default)| {
        (
            table.to_owned(),
            column.to_owned(),
            kind.to_owned(),
            nullable.to_owned(),
            default.map(str::to_owned),
        )
    });
    assert_eq!(columns, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_category_and_tag_tables_are_keyed_and_indexed_for_narrowing_and_the_cap(pool: PgPool) {
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT indexdef FROM pg_indexes
         WHERE tablename IN ('categories', 'problem_categories', 'tags', 'problem_tags',
                             'refused_tags', 'merged_tags', 'tag_creations')
         ORDER BY indexname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(
        indexes,
        [
            "CREATE UNIQUE INDEX categories_pkey ON public.categories USING btree (slug)",
            "CREATE UNIQUE INDEX categories_position_key \
             ON public.categories USING btree (\"position\")",
            "CREATE UNIQUE INDEX merged_tags_pkey ON public.merged_tags USING btree (folded)",
            "CREATE INDEX problem_categories_category_slug_problem_id_idx \
             ON public.problem_categories USING btree (category_slug, problem_id)",
            "CREATE UNIQUE INDEX problem_categories_pkey \
             ON public.problem_categories USING btree (problem_id, category_slug)",
            "CREATE UNIQUE INDEX problem_tags_pkey \
             ON public.problem_tags USING btree (problem_id, tag_id)",
            "CREATE INDEX problem_tags_tag_id_problem_id_idx \
             ON public.problem_tags USING btree (tag_id, problem_id)",
            "CREATE UNIQUE INDEX refused_tags_pkey ON public.refused_tags USING btree (folded)",
            "CREATE INDEX tag_creations_created_at_idx \
             ON public.tag_creations USING btree (created_at)",
            "CREATE INDEX tag_creations_member_id_created_at_idx \
             ON public.tag_creations USING btree (member_id, created_at)",
            "CREATE UNIQUE INDEX tag_creations_pkey ON public.tag_creations USING btree (id)",
            "CREATE UNIQUE INDEX tags_folded_key ON public.tags USING btree (folded)",
            "CREATE UNIQUE INDEX tags_pkey ON public.tags USING btree (id)",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_categories_are_the_twelve_of_the_spec_in_its_order(pool: PgPool) {
    let categories: Vec<(String, String)> =
        sqlx::query_as("SELECT slug, name FROM categories ORDER BY position")
            .fetch_all(&pool)
            .await
            .unwrap();

    let expected = [
        ("movilidad", "Movilidad y transporte"),
        ("seguridad", "Seguridad"),
        ("basura", "Basura y reciclaje"),
        ("servicios-basicos", "Agua y servicios básicos"),
        ("espacio-publico", "Espacio público"),
        ("salud", "Salud"),
        ("educacion", "Educación"),
        ("medio-ambiente", "Medio ambiente"),
        ("tramites", "Trámites y gobierno"),
        ("economia", "Economía y empleo"),
        ("comunidad", "Comunidad y cultura"),
        ("otro", "Otro"),
    ]
    .map(|(slug, name)| (slug.to_owned(), name.to_owned()));
    assert_eq!(categories, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_tag_with_the_same_folded_form_is_refused(pool: PgPool) {
    // Two spellings that fold alike are one Tag (ADR 0026); the schema holds it, so two Members
    // typing the same new Tag at once cannot both create it.
    let create = "INSERT INTO tags (folded, display) VALUES ('ciclovia', $1)";
    sqlx::query(create)
        .bind("ciclovía")
        .execute(&pool)
        .await
        .unwrap();

    let second = sqlx::query(create)
        .bind("Ciclovia")
        .execute(&pool)
        .await
        .unwrap_err();

    assert_eq!(
        second.as_database_error().unwrap().constraint(),
        Some("tags_folded_key")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_cannot_be_filed_under_a_category_the_table_does_not_hold(pool: PgPool) {
    insert_problem(&pool).await;

    let refusal = sqlx::query(
        "INSERT INTO problem_categories (problem_id, category_slug) VALUES ($1::uuid, 'deportes')",
    )
    .bind(PROBLEM)
    .execute(&pool)
    .await
    .unwrap_err();

    assert_eq!(
        refusal.as_database_error().unwrap().constraint(),
        Some("problem_categories_category_slug_fkey")
    );
}

/// Files the **Problem** above under `movilidad` and `seguridad` and tags it with the **Tag**
/// above.
async fn file_and_tag_problem(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO problem_categories (problem_id, category_slug)
         VALUES ($1::uuid, 'movilidad'), ($1::uuid, 'seguridad')",
    )
    .bind(PROBLEM)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO tags (id, folded, display) VALUES ($1::uuid, 'buses', 'buses')")
        .bind(TAG)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO problem_tags (problem_id, tag_id) VALUES ($1::uuid, $2::uuid)")
        .bind(PROBLEM)
        .bind(TAG)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_categories_posts_edits_and_removes_a_problem_as_before(pool: PgPool) {
    // After a rollback, and while the migration runs, the older release writes with these
    // statements, which name neither the new tables nor `classification` (ADR 0007, spec #311
    // "Rollback"). Its removal takes the Problem's links with it by their references and leaves
    // the Tag's row for a later release's cleanup.
    insert_member(&pool).await;
    sqlx::query(
        "INSERT INTO problems (id, title, description, place, posted_by, created_at, updated_at)
         VALUES ($1::uuid, 'Sin agua', 'Desde el lunes', 'La Floresta', $2::uuid, now(), now())
         RETURNING number",
    )
    .bind(PROBLEM)
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();
    file_and_tag_problem(&pool).await;
    sqlx::query(
        "UPDATE problems
         SET title = $2, description = $3, place = $4, edited_at = now(), updated_at = now()
         WHERE id = $1::uuid",
    )
    .bind(PROBLEM)
    .bind("Sin agua potable")
    .bind("Desde el martes")
    .bind("La Mariscal")
    .execute(&pool)
    .await
    .unwrap();
    let filed: (String, i64, i64) = sqlx::query_as(
        "SELECT classification, (SELECT count(*) FROM problem_categories),
                (SELECT count(*) FROM problem_tags)
         FROM problems",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        filed,
        (String::new(), 2, 1),
        "the edit leaves how it is filed alone"
    );

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM votes WHERE problem_id = $1::uuid",
        "DELETE FROM reports WHERE problem_id = $1::uuid",
        "DELETE FROM problem_images WHERE problem_id = $1::uuid RETURNING key",
        "DELETE FROM problems WHERE id = $1::uuid",
    ] {
        sqlx::query(older_write)
            .bind(PROBLEM)
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    sqlx::query(
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ('problem', 1, now(), now(), $1::uuid, NULL, NULL, NULL)",
    )
    .bind(MEMBER)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();

    let left: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM problem_categories), (SELECT count(*) FROM problem_tags),
                (SELECT count(*) FROM tags)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, (0, 0, 1));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_member_row_deletes_their_tag_creations(pool: PgPool) {
    // When a Member leaves, their rows in the log go with them (spec #311, "The cap").
    insert_member(&pool).await;
    sqlx::query(
        "INSERT INTO tag_creations (member_id, created_at)
         VALUES ($1::uuid, now()), ($1::uuid, now())",
    )
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();

    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM tag_creations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_a_problems_classification_is_found_with_and_without_its_accent_at_the_weight_of_place(
    pool: PgPool,
) {
    sqlx::query(
        "INSERT INTO problems (title, description, place) VALUES ('semáforo', 'basura', 'parque')",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("UPDATE problems SET classification = 'Movilidad y transporte ciclovía'")
        .execute(&pool)
        .await
        .unwrap();

    // Found by the search of this release, which reads the `search` column, either way.
    // `ciclov%C3%ADa` is "ciclovía", encoded.
    for typed in ["ciclov%C3%ADa", "ciclovia", "CICLOVIA"] {
        let response = read(&pool, &format!("/api/v1/problems/search?q={typed}"), None).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        assert_eq!(response.body["similar"], false, "{typed:?}");
        assert_eq!(response.body["total"], 1, "{typed:?}");
    }
    let weighted: Vec<String> = sqlx::query_scalar(
        "SELECT lexeme || ':' || array_to_string(weights, ',')
         FROM problems, unnest(search) ORDER BY lexeme",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    // Each word twice, as written and folded: `ciclovía` and `ciclovia` stem apart.
    assert_eq!(
        weighted,
        [
            "basur:C,C",
            "ciclov:B",
            "ciclovi:B",
            "movil:B,B",
            "parqu:B,B",
            "semafor:A,A",
            "transport:B,B",
        ]
    );
}

/// The migration that stores **Solutions**, the **Problems** they address, the **Repository**
/// checks and the log of statements (spec #333, "The tables").
const SOLUTIONS: i64 = 20261216120000;

/// The **Solution** the tests below address, report and delete.
const SOLUTION: &str = "019af5a0-6c00-7000-8000-0000000000d1";
/// A second **Solution**.
const OTHER_SOLUTION: &str = "019af5a0-6c00-7000-8000-0000000000d2";

/// Stores the **Solution** `id` of the **Repository** `repository_id` on `host`, posted by the
/// **Member** above, and answers its number.
async fn add_solution(
    pool: &PgPool,
    id: &str,
    host: &str,
    repository_id: i64,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO solutions
             (id, host, host_repository_id, path, licence, name, description, where_to_use,
              posted_by, created_at, updated_at)
         VALUES ($1::uuid, $2, $3, 'ana/mapa-basura', 'MIT', 'Mapa de la basura',
                 'Dice cuándo pasa el camión', 'https://mapa.example.org', $4::uuid, now(), now())
         RETURNING number",
    )
    .bind(id)
    .bind(host)
    .bind(repository_id)
    .bind(MEMBER)
    .fetch_one(pool)
    .await
}

/// Stores that the **Solution** `solution` addresses the **Problem** above, as the **Member**
/// above said.
async fn say_it_addresses(pool: &PgPool, solution: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, now())",
    )
    .bind(solution)
    .bind(PROBLEM)
    .bind(MEMBER)
    .execute(pool)
    .await
    .map(|_| ())
}

/// Stores a **Report** about `problem`, `solution`, both or neither.
async fn add_report(
    pool: &PgPool,
    problem: Option<&str>,
    solution: Option<&str>,
) -> Result<(), sqlx::Error> {
    add_report_about(pool, problem, solution, None).await
}

/// Stores a **Report** about each of `problem`, `solution` and `comment` that is given.
async fn add_report_about(
    pool: &PgPool,
    problem: Option<&str>,
    solution: Option<&str>,
    comment: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO reports (problem_id, solution_id, comment_id, reason, text, received_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, 'spam', 'Publicidad', now())",
    )
    .bind(problem)
    .bind(solution)
    .bind(comment)
    .execute(pool)
    .await
    .map(|_| ())
}

/// The **Member**, the **Problem** and the **Solution** above, the second addressing the first.
async fn a_solution_that_addresses_a_problem(pool: &PgPool) {
    insert_member(pool).await;
    insert_problem(pool).await;
    add_solution(pool, SOLUTION, "github.com", 1).await.unwrap();
    say_it_addresses(pool, SOLUTION).await.unwrap();
}

/// Runs `statement`, which takes the id `id`, and expects it to succeed.
async fn run(connection: &mut sqlx::PgConnection, statement: &str, id: &str) {
    sqlx::query(sqlx::AssertSqlSafe(statement))
        .bind(id)
        .execute(connection)
        .await
        .unwrap_or_else(|error| panic!("{statement}: {error}"));
}

/// The name of the rule of the schema that refused a write.
fn broken_rule<T: std::fmt::Debug>(result: Result<T, sqlx::Error>) -> Option<String> {
    let refusal = result.unwrap_err();
    refusal
        .as_database_error()
        .unwrap()
        .constraint()
        .map(str::to_owned)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_tables_of_solutions(pool: PgPool) {
    assert!(embedded_versions().contains(&SOLUTIONS));
    let columns: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, data_type::text, is_nullable::text
         FROM information_schema.columns
         WHERE table_schema = 'public'
           AND (table_name IN ('solutions', 'solution_addresses_problem', 'repository_checks',
                               'address_statements')
                OR (table_name = 'reports' AND column_name IN ('problem_id', 'solution_id')))
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let time = "timestamp with time zone";
    let expected = [
        ("address_statements", "id", "uuid", "NO"),
        ("address_statements", "member_id", "uuid", "NO"),
        ("address_statements", "said_at", time, "NO"),
        ("reports", "problem_id", "uuid", "YES"),
        ("reports", "solution_id", "uuid", "YES"),
        ("repository_checks", "id", "uuid", "NO"),
        ("repository_checks", "member_id", "uuid", "NO"),
        ("repository_checks", "checked_at", time, "NO"),
        ("repository_checks", "host", "text", "NO"),
        ("repository_checks", "asked_path", "text", "NO"),
        ("repository_checks", "host_repository_id", "bigint", "YES"),
        ("repository_checks", "path", "text", "YES"),
        ("repository_checks", "licence", "text", "YES"),
        ("solution_addresses_problem", "solution_id", "uuid", "NO"),
        ("solution_addresses_problem", "problem_id", "uuid", "NO"),
        ("solution_addresses_problem", "said_by", "uuid", "YES"),
        ("solution_addresses_problem", "said_at", time, "NO"),
        ("solutions", "id", "uuid", "NO"),
        ("solutions", "number", "bigint", "NO"),
        ("solutions", "host", "text", "NO"),
        ("solutions", "host_repository_id", "bigint", "NO"),
        ("solutions", "path", "text", "NO"),
        ("solutions", "licence", "text", "YES"),
        ("solutions", "name", "text", "NO"),
        ("solutions", "description", "text", "NO"),
        ("solutions", "where_to_use", "text", "YES"),
        ("solutions", "posted_by", "uuid", "YES"),
        ("solutions", "created_at", time, "NO"),
        ("solutions", "updated_at", time, "NO"),
        ("solutions", "edited_at", time, "YES"),
        ("solutions", "hidden_at", time, "YES"),
        ("solutions", "hidden_reason", "text", "YES"),
        ("solutions", "hidden_note", "text", "YES"),
        ("solutions", "search", "tsvector", "YES"),
        ("solutions", "classification", "text", "NO"),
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
async fn a_second_solution_of_the_same_repository_is_refused(pool: PgPool) {
    // The host and its numeric id are a Repository's identity (ADR 0025).
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();

    let second = add_solution(&pool, OTHER_SOLUTION, "github.com", 1).await;

    assert_eq!(
        broken_rule(second).as_deref(),
        Some("solutions_host_host_repository_id_key")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_hosts_may_give_their_repositories_the_same_id(pool: PgPool) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();

    add_solution(&pool, OTHER_SOLUTION, "codeberg.org", 1)
        .await
        .unwrap();
}

/// Stores a check the **Member** above made on `host`, which found nothing.
async fn check_on(pool: &PgPool, host: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO repository_checks (member_id, checked_at, host, asked_path)
         VALUES ($1::uuid, now(), $2, 'ana/mapa-basura')",
    )
    .bind(MEMBER)
    .bind(host)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn only_the_hosts_the_domain_crate_accepts_are_stored(pool: PgPool) {
    use domain::solutions::RepositoryHost::{Codeberg, GitHub, GitLab};
    insert_member(&pool).await;
    for (id, host) in [
        (SOLUTION, GitHub),
        (OTHER_SOLUTION, GitLab),
        ("019af5a0-6c00-7000-8000-0000000000d3", Codeberg),
    ] {
        add_solution(&pool, id, host.domain_name(), 1)
            .await
            .unwrap();
        check_on(&pool, host.domain_name()).await.unwrap();
    }

    let refused = add_solution(
        &pool,
        "019af5a0-6c00-7000-8000-0000000000d4",
        "gitlab.example.org",
        1,
    )
    .await;
    let refused_check = check_on(&pool, "gitlab.example.org").await;

    assert_eq!(
        broken_rule(refused).as_deref(),
        Some("solutions_host_is_known")
    );
    assert_eq!(
        broken_rule(refused_check).as_deref(),
        Some("repository_checks_host_is_known")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn solutions_are_numbered_from_1_apart_from_problems(pool: PgPool) {
    insert_member(&pool).await;
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Uno', ''), ('Dos', '')")
        .execute(&pool)
        .await
        .unwrap();

    let first = add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();
    let second = add_solution(&pool, OTHER_SOLUTION, "github.com", 2)
        .await
        .unwrap();
    let problem: i64 = sqlx::query_scalar(
        "INSERT INTO problems (title, description) VALUES ('Tres', '') RETURNING number",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!((first, second, problem), (1, 2, 3));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_solution_has_a_known_reason_and_only_it_has_a_note(pool: PgPool) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();

    for (hide, rule) in [
        ("hidden_at = now()", "solutions_hidden_with_a_reason"),
        ("hidden_reason = 'spam'", "solutions_hidden_with_a_reason"),
        (
            "hidden_at = now(), hidden_reason = 'fea'",
            "solutions_hidden_reason_is_known",
        ),
        (
            "hidden_note = 'Aviso'",
            "solutions_hidden_note_only_when_hidden",
        ),
    ] {
        let refused = sqlx::query(sqlx::AssertSqlSafe(format!("UPDATE solutions SET {hide}")))
            .execute(&pool)
            .await;
        assert_eq!(broken_rule(refused).as_deref(), Some(rule), "{hide}");
    }
    sqlx::query(
        "UPDATE solutions SET hidden_at = now(), hidden_reason = 'spam', hidden_note = 'Aviso'",
    )
    .execute(&pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn saying_twice_that_a_solution_addresses_a_problem_is_refused(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;

    let second = say_it_addresses(&pool, SOLUTION).await;

    assert_eq!(
        broken_rule(second).as_deref(),
        Some("solution_addresses_problem_pkey")
    );
}

/// Stores a check the **Member** above made of `ana/mapa-basura`, with the host's answer.
async fn add_check(
    pool: &PgPool,
    repository_id: Option<i64>,
    path: Option<&str>,
    licence: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO repository_checks
             (member_id, checked_at, host, asked_path, host_repository_id, path, licence)
         VALUES ($1::uuid, now(), 'github.com', 'ana/mapa-basura', $2, $3, $4)",
    )
    .bind(MEMBER)
    .bind(repository_id)
    .bind(path)
    .bind(licence)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_check_holds_the_whole_answer_of_the_host_or_none_of_it(pool: PgPool) {
    // A check that found nothing is stored too, since the cap counts every one (spec #333).
    insert_member(&pool).await;
    add_check(&pool, None, None, None).await.unwrap();
    add_check(&pool, Some(1), Some("ana/mapa"), None)
        .await
        .unwrap();
    add_check(&pool, Some(1), Some("ana/mapa"), Some("MIT"))
        .await
        .unwrap();

    for (repository_id, path, licence) in [
        (Some(1), None, None),
        (None, Some("ana/mapa"), None),
        (None, None, Some("MIT")),
    ] {
        let refused = add_check(&pool, repository_id, path, licence).await;
        assert_eq!(
            broken_rule(refused).as_deref(),
            Some("repository_checks_answer_is_whole"),
            "{repository_id:?} {path:?} {licence:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_problem_row_deletes_the_statements_about_it_and_keeps_the_solution(
    pool: PgPool,
) {
    a_solution_that_addresses_a_problem(&pool).await;

    sqlx::query("DELETE FROM problems")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(count(&pool, "solution_addresses_problem").await, 0);
    assert_eq!(count(&pool, "solutions").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_solution_row_deletes_its_statements_and_its_reports_alone(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;
    add_solution(&pool, OTHER_SOLUTION, "github.com", 2)
        .await
        .unwrap();
    say_it_addresses(&pool, OTHER_SOLUTION).await.unwrap();
    add_report(&pool, None, Some(SOLUTION)).await.unwrap();
    add_report(&pool, None, Some(OTHER_SOLUTION)).await.unwrap();
    add_report(&pool, Some(PROBLEM), None).await.unwrap();

    sqlx::query("DELETE FROM solutions WHERE id = $1::uuid")
        .bind(SOLUTION)
        .execute(&pool)
        .await
        .unwrap();

    let addressing: Vec<String> =
        sqlx::query_scalar("SELECT solution_id::text FROM solution_addresses_problem")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(addressing, [OTHER_SOLUTION]);
    let reported: Vec<Option<String>> =
        sqlx::query_scalar("SELECT solution_id::text FROM reports ORDER BY solution_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(reported, [Some(OTHER_SOLUTION.to_owned()), None]);
    assert_eq!(count(&pool, "problems").await, 1);
}

/// Stores a login attempt that leads to `destination`.
async fn start_login(pool: &PgPool, destination: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO login_attempts
             (token_hash, address, code_hash, tries_left, code_expires_at, destination)
         VALUES (sha256(convert_to($1, 'UTF8')), 'vecina@example.test', sha256('code'), 5, now(),
                 $1)",
    )
    .bind(destination)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_may_lead_to_proposing_a_solution_to_a_solutions_page_and_to_every_page_it_did_before(
    pool: PgPool,
) {
    for destination in [
        "solucion-para-12",
        "solucion-para-9223372036854775807",
        "solucion-12",
        "solucion-9223372036854775807",
        "publicar",
        "mas-votados",
        "problema-12",
    ] {
        start_login(&pool, destination).await.unwrap();
    }

    for destination in [
        "solucion-para-",
        "solucion-para-0",
        "solucion-para-012",
        "solucion-para-12/../x",
        "solucion-",
        "solucion-0",
        "solucion-012",
        "solucion-12/../x",
        "https://otro.example/",
    ] {
        assert_eq!(
            broken_rule(start_login(&pool, destination).await).as_deref(),
            Some("login_attempts_destination_is_known"),
            "{destination:?}"
        );
    }
}

/// Whether the search of the **Solution** stored finds it by `words`, read the two ways
/// the search of **Problems** reads them (ADR 0023).
async fn solution_is_found_by(pool: &PgPool, words: &str) -> bool {
    sqlx::query_scalar(
        "SELECT search @@ websearch_to_tsquery('spanish', lower($1 COLLATE pg_unicode_fast))
                OR search @@ websearch_to_tsquery('spanish', search_fold($1))
         FROM solutions",
    )
    .bind(words)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_is_found_by_its_name_its_description_and_the_names_in_its_path(pool: PgPool) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE solutions SET name = 'Camión a la VISTA', description = 'Avisa a los niños',
                              path = 'Vecinos-Quito/sub_grupo/rutas-2.js'",
    )
    .execute(&pool)
    .await
    .unwrap();

    // Postgres reads `owner/name` and `rutas-2.js` as one token each, so a part of either
    // needs the separators apart, and the whole of either needs them kept.
    for words in [
        "camión",
        "CAMION vista",
        "niño",
        "nino",
        "vecinos",
        "vecinos-quito",
        "sub_grupo",
        "grupo",
        "rutas",
        "rutas-2.js",
        "Vecinos-Quito/sub_grupo/rutas-2.js",
        "vecinos rutas",
    ] {
        assert!(solution_is_found_by(&pool, words).await, "{words:?}");
    }
    for words in ["mapa", "github", "basura"] {
        assert!(!solution_is_found_by(&pool, words).await, "{words:?}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solutions_search_text_weighs_the_name_above_the_path_above_the_description(
    pool: PgPool,
) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();
    sqlx::query("UPDATE solutions SET name = 'semáforo', path = 'parque', description = 'basura'")
        .execute(&pool)
        .await
        .unwrap();

    let weighted: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT lexeme || ':' || weight
         FROM solutions, unnest(search), unnest(weights) AS weight ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(weighted, ["basur:C", "parqu:B", "semafor:A"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_tables_of_solutions_are_keyed_and_indexed_for_their_lists_and_caps(pool: PgPool) {
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT replace(indexdef, ' ON public.', ' ON ') FROM pg_indexes
         WHERE tablename IN ('solutions', 'solution_addresses_problem', 'repository_checks',
                             'address_statements')
            OR indexname = 'reports_solution_id_client_received_at_idx'
         ORDER BY indexname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(
        indexes,
        [
            "CREATE INDEX address_statements_member_id_said_at_idx \
             ON address_statements USING btree (member_id, said_at)",
            "CREATE UNIQUE INDEX address_statements_pkey ON address_statements USING btree (id)",
            "CREATE INDEX address_statements_said_at_idx \
             ON address_statements USING btree (said_at)",
            "CREATE INDEX reports_solution_id_client_received_at_idx \
             ON reports USING btree (solution_id, client, received_at)",
            "CREATE INDEX repository_checks_checked_at_idx \
             ON repository_checks USING btree (checked_at)",
            "CREATE INDEX repository_checks_member_id_checked_at_idx \
             ON repository_checks USING btree (member_id, checked_at)",
            "CREATE UNIQUE INDEX repository_checks_pkey ON repository_checks USING btree (id)",
            "CREATE UNIQUE INDEX solution_addresses_problem_pkey \
             ON solution_addresses_problem USING btree (solution_id, problem_id)",
            "CREATE INDEX solution_addresses_problem_problem_id_said_at_idx \
             ON solution_addresses_problem USING btree (problem_id, said_at)",
            "CREATE INDEX solution_addresses_problem_said_by_idx \
             ON solution_addresses_problem USING btree (said_by)",
            "CREATE INDEX solutions_created_at_id_idx \
             ON solutions USING btree (created_at DESC, id DESC)",
            "CREATE UNIQUE INDEX solutions_host_host_repository_id_key \
             ON solutions USING btree (host, host_repository_id)",
            "CREATE UNIQUE INDEX solutions_number_key ON solutions USING btree (number)",
            "CREATE UNIQUE INDEX solutions_pkey ON solutions USING btree (id)",
            "CREATE INDEX solutions_posted_by_created_at_idx \
             ON solutions USING btree (posted_by, created_at)",
            "CREATE INDEX solutions_search_idx ON solutions USING gin (search)",
        ]
    );
}

// The release before Solutions on their schema, after a rollback and while the migration runs
// (ADR 0007, spec #333 "Rollback"). The statements are those of that release that write or read
// what the migration touches, copied here, so none of them changes when the code does.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_solutions_posts_a_problem_as_before(pool: PgPool) {
    insert_member(&pool).await;
    let mut transaction = pool.begin().await.unwrap();

    let number: i64 = sqlx::query_scalar(
        "INSERT INTO problems (id, title, description, place, posted_by, created_at, updated_at)
         VALUES ($1::uuid, 'Sin agua', 'Desde el lunes', 'La Floresta', $2::uuid, now(), now())
         RETURNING number",
    )
    .bind(PROBLEM)
    .bind(MEMBER)
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    run(
        &mut transaction,
        "INSERT INTO problem_categories (problem_id, category_slug)
         SELECT $1::uuid, unnest('{servicios-basicos}'::text[])",
        PROBLEM,
    )
    .await;
    run(
        &mut transaction,
        "UPDATE problems SET classification = 'Agua y servicios básicos' WHERE id = $1::uuid",
        PROBLEM,
    )
    .await;
    transaction.commit().await.unwrap();

    assert_eq!(number, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_solutions_removes_a_problem_and_its_statements_go_with_it(
    pool: PgPool,
) {
    a_solution_that_addresses_a_problem(&pool).await;
    add_report(&pool, Some(PROBLEM), None).await.unwrap();
    add_report(&pool, None, Some(SOLUTION)).await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM votes WHERE problem_id = $1::uuid",
        "DELETE FROM reports WHERE problem_id = $1::uuid",
        "DELETE FROM problem_images WHERE problem_id = $1::uuid RETURNING key",
        "DELETE FROM problem_categories WHERE problem_id = $1::uuid",
        "DELETE FROM problem_tags WHERE problem_id = $1::uuid RETURNING tag_id",
        "DELETE FROM problems WHERE id = $1::uuid",
    ] {
        run(&mut transaction, older_write, PROBLEM).await;
    }
    run(
        &mut transaction,
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ('problem', 1, now(), now(), $1::uuid, NULL, NULL, NULL)",
        MEMBER,
    )
    .await;
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(count(&pool, "solution_addresses_problem").await, 0);
    assert_eq!(count(&pool, "solutions").await, 1);
    assert_eq!(
        count(&pool, "reports").await,
        1,
        "the Report about the Solution"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_solutions_reports_a_problem_and_lists_no_report_about_a_solution(
    pool: PgPool,
) {
    a_solution_that_addresses_a_problem(&pool).await;
    add_report(&pool, None, Some(SOLUTION)).await.unwrap();

    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, reply_address, client, received_at)
         VALUES ($1::uuid, 'other', 'Ya se arregló', NULL, '192.0.2.1', now())",
    )
    .bind(PROBLEM)
    .execute(&pool)
    .await
    .unwrap();

    let reported: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT FROM reports
             WHERE problem_id = $1::uuid AND client = '192.0.2.1'
               AND received_at > now() - interval '1 day'
         )",
    )
    .bind(PROBLEM)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(reported);
    let listed: Vec<(time::OffsetDateTime, i64, String, String, Option<String>)> = sqlx::query_as(
        "SELECT reports.received_at, problems.number AS problem_number, reports.reason,
                reports.text, reports.reply_address
         FROM reports JOIN problems ON problems.id = reports.problem_id
         WHERE reports.received_at >= now() - interval '1 day'
         ORDER BY reports.received_at, reports.id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let texts: Vec<&str> = listed.iter().map(|report| report.3.as_str()).collect();
    assert_eq!(texts, ["Ya se arregló"]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_erased_by_the_release_before_solutions_is_named_by_nothing_they_did(
    pool: PgPool,
) {
    a_solution_that_addresses_a_problem(&pool).await;
    add_check(&pool, Some(1), Some("ana/mapa-basura"), Some("MIT"))
        .await
        .unwrap();
    sqlx::query("INSERT INTO address_statements (member_id, said_at) VALUES ($1::uuid, now())")
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "SELECT username_folded, avatar_key FROM members WHERE id = $1::uuid FOR UPDATE",
        "DELETE FROM sessions WHERE member_id = $1::uuid",
        "DELETE FROM logins WHERE member_id = $1::uuid",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1::uuid",
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "DELETE FROM members WHERE id = $1::uuid",
        "INSERT INTO departures (member_id, departed_at) VALUES ($1::uuid, now())",
    ] {
        run(&mut transaction, older_write, MEMBER).await;
    }
    transaction.commit().await.unwrap();

    // The Solution and the statement stay, naming nobody; the checks and the log go.
    let posters: Vec<Option<uuid::Uuid>> = sqlx::query_scalar("SELECT posted_by FROM solutions")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(posters, [None]);
    let said_by: Vec<Option<uuid::Uuid>> =
        sqlx::query_scalar("SELECT said_by FROM solution_addresses_problem")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(said_by, [None]);
    assert_eq!(count(&pool, "repository_checks").await, 0);
    assert_eq!(count(&pool, "address_statements").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_solutions_reads_a_login_on_the_way_to_proposing_or_seeing_one(
    pool: PgPool,
) {
    // The row must still be read: that release then takes a code it does not know for no
    // destination, as the LoginDestination tests of the `domain` crate show.
    for destination in ["solucion-para-12", "solucion-12"] {
        start_login(&pool, destination).await.unwrap();

        let row = sqlx::query(
            "SELECT address, code_hash, tries_left, code_expires_at, hold_expires_at, destination
             FROM login_attempts WHERE token_hash = sha256(convert_to($1, 'UTF8'))",
        )
        .bind(destination)
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(row.get::<String, _>("address"), "vecina@example.test");
        assert_eq!(row.get::<String, _>("destination"), destination);
    }
}

// A Solution's Images in the table of a Problem's (spec #333, "The tables", second pull request;
// ADR 0024).

/// The version of the migration that lets an **Image's** row name a **Solution**.
const IMAGES_OF_SOLUTIONS: i64 = 20261217120000;

/// Stores an **Image** keyed `key` on `problem`, `solution`, both or neither.
async fn add_image_on(
    pool: &PgPool,
    key: &str,
    problem: Option<&str>,
    solution: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO problem_images
             (key, problem_id, solution_id, description, width, height, added_at)
         VALUES ($1, $2::uuid, $3::uuid, 'La pantalla de inicio', 1600, 1200, now())",
    )
    .bind(key)
    .bind(problem)
    .bind(solution)
    .execute(pool)
    .await
    .map(|_| ())
}

/// The key of every **Image's** row, in order.
async fn image_keys(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT key FROM problem_images ORDER BY key")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_is_on_one_problem_or_one_solution(pool: PgPool) {
    assert!(embedded_versions().contains(&IMAGES_OF_SOLUTIONS));
    a_solution_that_addresses_a_problem(&pool).await;
    add_image_on(&pool, IMAGE_KEY, Some(PROBLEM), None)
        .await
        .unwrap();
    add_image_on(&pool, OTHER_IMAGE_KEY, None, Some(SOLUTION))
        .await
        .unwrap();

    for (problem, solution) in [(Some(PROBLEM), Some(SOLUTION)), (None, None)] {
        let refused = add_image_on(&pool, AVATAR_KEY, problem, solution).await;
        assert_eq!(
            broken_rule(refused).as_deref(),
            Some("problem_images_on_one_post"),
            "{problem:?} {solution:?}"
        );
    }
    assert_eq!(image_keys(&pool).await, [IMAGE_KEY, OTHER_IMAGE_KEY]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn an_image_cannot_be_on_a_solution_the_table_does_not_hold(pool: PgPool) {
    let refused = add_image_on(&pool, IMAGE_KEY, None, Some(SOLUTION)).await;

    assert_eq!(
        broken_rule(refused).as_deref(),
        Some("problem_images_solution_id_fkey")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_solution_row_deletes_its_images_and_no_other(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;
    add_solution(&pool, OTHER_SOLUTION, "github.com", 2)
        .await
        .unwrap();
    add_image_on(&pool, IMAGE_KEY, None, Some(SOLUTION))
        .await
        .unwrap();
    add_image_on(&pool, OTHER_IMAGE_KEY, None, Some(OTHER_SOLUTION))
        .await
        .unwrap();
    add_image_on(&pool, AVATAR_KEY, Some(PROBLEM), None)
        .await
        .unwrap();

    // As removing a Solution deletes it, and as the release before this one does after a
    // rollback, knowing nothing of a Solution's Images.
    sqlx::query("DELETE FROM solutions WHERE id = $1::uuid")
        .bind(SOLUTION)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(image_keys(&pool).await, [OTHER_IMAGE_KEY, AVATAR_KEY]);
}

// The release before a Solution's Images on their schema, after a rollback and while the
// migration runs (ADR 0007, spec #333 "Rollback"). The statements are those of that release
// that name `problem_images`, copied here, so none of them changes when the code does.

/// The **Member**, the **Problem** they posted and the **Solution** above, with the **Image**
/// keyed [`OTHER_IMAGE_KEY`] on the Solution.
async fn a_problem_beside_a_solution_with_an_image(pool: &PgPool) {
    a_solution_that_addresses_a_problem(pool).await;
    sqlx::query("UPDATE problems SET posted_by = $2::uuid WHERE id = $1::uuid")
        .bind(PROBLEM)
        .bind(MEMBER)
        .execute(pool)
        .await
        .unwrap();
    add_image_on(pool, OTHER_IMAGE_KEY, None, Some(SOLUTION))
        .await
        .unwrap();
}

/// Adds the **Image** keyed `key` to the **Problem** above as the release before this one does:
/// it counts the Problem's Images under a lock, stores the row and marks the Problem edited.
/// Answers how many Images it counted.
async fn older_release_adds_an_image(pool: &PgPool, key: &str) -> i64 {
    let mut transaction = pool.begin().await.unwrap();
    let judged = sqlx::query(
        r#"SELECT id, hidden_at IS NOT NULL AS "hidden!",
               (SELECT count(*) FROM problem_images WHERE problem_id = problems.id) AS "held!"
           FROM problems
           WHERE number = $1 AND posted_by = $2::uuid
           FOR UPDATE"#,
    )
    .bind(1_i64)
    .bind(MEMBER)
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
                 VALUES ($1, $2, $3, $4, $5, now())",
    )
    .bind(key)
    .bind(judged.get::<uuid::Uuid, _>("id"))
    .bind("La esquina")
    .bind(1600_i64)
    .bind(1200_i64)
    .execute(&mut *transaction)
    .await
    .unwrap();
    run(
        &mut transaction,
        "UPDATE problems SET edited_at = now(), updated_at = now() WHERE id = $1::uuid",
        PROBLEM,
    )
    .await;
    transaction.commit().await.unwrap();
    judged.get("held!")
}

/// Whether the release before this one serves the **Image** `key` to a visitor.
/// The statement is on one line as `visible_problems!` builds it.
async fn older_release_serves(pool: &PgPool, key: &str) -> bool {
    sqlx::query_scalar::<_, bool>(
        r#"SELECT true AS "seen!" FROM problems WHERE (hidden_at IS NULL OR posted_by = $1) AND id = (SELECT problem_id FROM problem_images WHERE key = $2)"#,
    )
    .bind(None::<uuid::Uuid>)
    .bind(key)
    .fetch_optional(pool)
    .await
    .unwrap()
    .is_some()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_images_adds_one_to_a_problem_and_counts_the_problems_alone(
    pool: PgPool,
) {
    a_problem_beside_a_solution_with_an_image(&pool).await;

    let held_before = older_release_adds_an_image(&pool, IMAGE_KEY).await;

    assert_eq!(held_before, 0, "the Solution's Image is not the Problem's");
    assert_eq!(image_keys(&pool).await, [IMAGE_KEY, OTHER_IMAGE_KEY]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_images_shows_and_serves_a_problems_and_never_a_solutions(
    pool: PgPool,
) {
    a_problem_beside_a_solution_with_an_image(&pool).await;
    older_release_adds_an_image(&pool, IMAGE_KEY).await;

    let shown: Vec<String> = sqlx::query(
        "SELECT key, description, width, height FROM problem_images
         WHERE problem_id = $1::uuid
         ORDER BY added_at, key",
    )
    .bind(PROBLEM)
    .fetch_all(&pool)
    .await
    .unwrap()
    .iter()
    .map(|row| row.get("key"))
    .collect();

    assert_eq!(shown, [IMAGE_KEY]);
    assert!(older_release_serves(&pool, IMAGE_KEY).await);
    // It knows no post the row hangs from, so the picture answers 404 until the rollback ends.
    assert!(!older_release_serves(&pool, OTHER_IMAGE_KEY).await);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_images_deletes_a_problems_image_and_no_solutions(
    pool: PgPool,
) {
    a_problem_beside_a_solution_with_an_image(&pool).await;
    older_release_adds_an_image(&pool, IMAGE_KEY).await;
    older_release_adds_an_image(&pool, AVATAR_KEY).await;

    // Its poster's deletion, which names the Problem and the key.
    let by_the_poster =
        sqlx::query("DELETE FROM problem_images WHERE problem_id = $1::uuid AND key = $2");
    let deleted = by_the_poster
        .bind(PROBLEM)
        .bind(IMAGE_KEY)
        .execute(&pool)
        .await
        .unwrap()
        .rows_affected();
    assert_eq!(deleted, 1);
    // `backend image remove`, which names the key alone and answers the Problem's number.
    let by_a_maintainer = "DELETE FROM problem_images
              USING problems
              WHERE problem_images.key = $1 AND problems.id = problem_images.problem_id
          RETURNING problems.number";
    let number: Option<i64> = sqlx::query_scalar(by_a_maintainer)
        .bind(AVATAR_KEY)
        .fetch_optional(&pool)
        .await
        .unwrap();
    assert_eq!(number, Some(1));
    // A Solution's Image is on no Problem, so that release finds none to erase.
    let number: Option<i64> = sqlx::query_scalar(by_a_maintainer)
        .bind(OTHER_IMAGE_KEY)
        .fetch_optional(&pool)
        .await
        .unwrap();
    assert_eq!(number, None);

    assert_eq!(image_keys(&pool).await, [OTHER_IMAGE_KEY]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_images_removes_a_problem_with_images_and_no_solutions_go(
    pool: PgPool,
) {
    a_problem_beside_a_solution_with_an_image(&pool).await;
    older_release_adds_an_image(&pool, IMAGE_KEY).await;
    older_release_adds_an_image(&pool, AVATAR_KEY).await;

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM votes WHERE problem_id = $1::uuid",
        "DELETE FROM reports WHERE problem_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE problem_id = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "DELETE FROM solution_addresses_problem WHERE problem_id = $1::uuid",
    ] {
        run(&mut transaction, older_write, PROBLEM).await;
    }
    let keys: Vec<String> =
        sqlx::query_scalar("DELETE FROM problem_images WHERE problem_id = $1::uuid RETURNING key")
            .bind(PROBLEM)
            .fetch_all(&mut *transaction)
            .await
            .unwrap();
    for older_write in [
        "DELETE FROM problem_categories WHERE problem_id = $1::uuid",
        "DELETE FROM problem_tags WHERE problem_id = $1::uuid RETURNING tag_id",
        "DELETE FROM problems WHERE id = $1::uuid",
    ] {
        run(&mut transaction, older_write, PROBLEM).await;
    }
    run(
        &mut transaction,
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ('problem', 1, now(), now(), $1::uuid, NULL, NULL, NULL)",
        MEMBER,
    )
    .await;
    transaction.commit().await.unwrap();

    // The keys it answers are the objects that release deletes at once.
    assert_eq!(keys.len(), 2);
    assert!(!keys.contains(&OTHER_IMAGE_KEY.to_owned()));
    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(image_keys(&pool).await, [OTHER_IMAGE_KEY]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_of_the_release_before_a_solutions_images_counts_one_as_pointed_at(
    pool: PgPool,
) {
    a_problem_beside_a_solution_with_an_image(&pool).await;
    older_release_adds_an_image(&pool, IMAGE_KEY).await;

    // The hourly cleanup deletes every object in the store whose key is not among these, so a
    // Solution's Image kept in a table that release does not read would be gone within the hour.
    let pointed_at: Vec<String> = sqlx::query_scalar("SELECT key FROM problem_images")
        .fetch_all(&pool)
        .await
        .unwrap();

    assert!(pointed_at.contains(&OTHER_IMAGE_KEY.to_owned()));
    assert_eq!(pointed_at.len(), 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn reconciling_by_the_release_before_a_solutions_images_drops_the_rows_it_is_told_to(
    pool: PgPool,
) {
    a_problem_beside_a_solution_with_an_image(&pool).await;
    older_release_adds_an_image(&pool, IMAGE_KEY).await;

    // `backend image reconcile` drops the rows whose object the store lacks, by key: it reads a
    // Solution's Image as it reads a Problem's, and drops only the one it names.
    let dropped = sqlx::query("DELETE FROM problem_images WHERE key = ANY($1::text[])")
        .bind(vec![IMAGE_KEY])
        .execute(&pool)
        .await
        .unwrap()
        .rows_affected();

    assert_eq!(dropped, 1);
    assert_eq!(image_keys(&pool).await, [OTHER_IMAGE_KEY]);
}

// What a Solution's Categories, Tags, Votes and searched words need (spec #402, "The tables";
// ADR 0027).

/// The version of the migration that lets a **Solution** carry its own **Categories**, **Tags**
/// and **Votes**.
const SOLUTIONS_BESIDE_PROBLEMS: i64 = 20261221120000;

/// The **Member** and the **Solution** above, the Solution filed under `movilidad` and
/// `seguridad`, tagged with the **Tag** above and voted for by the Member.
async fn a_filed_tagged_and_voted_solution(pool: &PgPool) {
    insert_member(pool).await;
    add_solution(pool, SOLUTION, "github.com", 1).await.unwrap();
    tag_file_and_vote_for_the_solution(pool).await;
}

/// Creates the **Tag** above, then does what [`file_tag_and_vote`] does for the **Solution**
/// above, already stored.
async fn tag_file_and_vote_for_the_solution(pool: &PgPool) {
    sqlx::query("INSERT INTO tags (id, folded, display) VALUES ($1::uuid, 'buses', 'buses')")
        .bind(TAG)
        .execute(pool)
        .await
        .unwrap();
    file_tag_and_vote(pool, SOLUTION).await;
}

/// Files the **Solution** `solution` under `movilidad` and `seguridad`, puts the **Tag** above
/// on it and casts the **Vote** of the **Member** above on it.
async fn file_tag_and_vote(pool: &PgPool, solution: &str) {
    sqlx::query(
        "INSERT INTO solution_categories (solution_id, category_slug)
         VALUES ($1::uuid, 'movilidad'), ($1::uuid, 'seguridad')",
    )
    .bind(solution)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO solution_tags (solution_id, tag_id) VALUES ($1::uuid, $2::uuid)")
        .bind(solution)
        .bind(TAG)
        .execute(pool)
        .await
        .unwrap();
    cast_vote_on_solution(pool, solution).await.unwrap();
}

/// Stores the **Vote** of the **Member** above on the **Solution** `solution`.
async fn cast_vote_on_solution(pool: &PgPool, solution: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO solution_votes (solution_id, member_id, cast_at)
         VALUES ($1::uuid, $2::uuid, now())",
    )
    .bind(solution)
    .bind(MEMBER)
    .execute(pool)
    .await
    .map(|_| ())
}

/// How many rows link a **Solution** to its **Categories**, to its **Tags** and to its **Votes**.
async fn rows_of_solutions(pool: &PgPool) -> [i64; 3] {
    [
        count(pool, "solution_categories").await,
        count(pool, "solution_tags").await,
        count(pool, "solution_votes").await,
    ]
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_tables_of_a_solutions_categories_tags_and_votes(
    pool: PgPool,
) {
    assert!(embedded_versions().contains(&SOLUTIONS_BESIDE_PROBLEMS));
    check_schema(&pool).await.unwrap();
    let columns: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, data_type::text, is_nullable::text,
                column_default::text
         FROM information_schema.columns
         WHERE table_schema = 'public'
           AND (table_name IN ('solution_categories', 'solution_tags', 'solution_votes')
                OR (table_name = 'solutions' AND column_name = 'classification'))
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let time = "timestamp with time zone";
    let expected = [
        ("solution_categories", "solution_id", "uuid", None),
        ("solution_categories", "category_slug", "text", None),
        ("solution_tags", "solution_id", "uuid", None),
        ("solution_tags", "tag_id", "uuid", None),
        ("solution_votes", "solution_id", "uuid", None),
        ("solution_votes", "member_id", "uuid", None),
        ("solution_votes", "cast_at", time, None),
        ("solutions", "classification", "text", Some("''::text")),
    ]
    .map(|(table, column, kind, default)| {
        (
            table.to_owned(),
            column.to_owned(),
            kind.to_owned(),
            "NO".to_owned(),
            default.map(str::to_owned),
        )
    });
    assert_eq!(columns, expected);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solutions_categories_tags_and_votes_are_keyed_and_indexed_for_narrowing_and_leaving(
    pool: PgPool,
) {
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT replace(indexdef, ' ON public.', ' ON ') FROM pg_indexes
         WHERE tablename IN ('solution_categories', 'solution_tags', 'solution_votes')
         ORDER BY indexname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(
        indexes,
        [
            "CREATE INDEX solution_categories_category_slug_solution_id_idx \
             ON solution_categories USING btree (category_slug, solution_id)",
            "CREATE UNIQUE INDEX solution_categories_pkey \
             ON solution_categories USING btree (solution_id, category_slug)",
            "CREATE UNIQUE INDEX solution_tags_pkey \
             ON solution_tags USING btree (solution_id, tag_id)",
            "CREATE INDEX solution_tags_tag_id_solution_id_idx \
             ON solution_tags USING btree (tag_id, solution_id)",
            "CREATE INDEX solution_votes_member_id_idx \
             ON solution_votes USING btree (member_id)",
            "CREATE UNIQUE INDEX solution_votes_pkey \
             ON solution_votes USING btree (solution_id, member_id)",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_vote_by_the_same_member_on_the_same_solution_is_refused(pool: PgPool) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();
    add_solution(&pool, OTHER_SOLUTION, "github.com", 2)
        .await
        .unwrap();
    cast_vote_on_solution(&pool, SOLUTION).await.unwrap();
    cast_vote_on_solution(&pool, OTHER_SOLUTION).await.unwrap();

    let second = cast_vote_on_solution(&pool, SOLUTION).await;

    assert_eq!(broken_rule(second).as_deref(), Some("solution_votes_pkey"));
    assert_eq!(count(&pool, "solution_votes").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_solution_cannot_be_filed_under_a_category_the_table_does_not_hold(pool: PgPool) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();

    let refused = sqlx::query(
        "INSERT INTO solution_categories (solution_id, category_slug)
         VALUES ($1::uuid, 'deportes')",
    )
    .bind(SOLUTION)
    .execute(&pool)
    .await;

    assert_eq!(
        broken_rule(refused).as_deref(),
        Some("solution_categories_category_slug_fkey")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_solution_row_deletes_its_categories_tags_and_votes_and_no_others(pool: PgPool) {
    a_filed_tagged_and_voted_solution(&pool).await;
    add_solution(&pool, OTHER_SOLUTION, "github.com", 2)
        .await
        .unwrap();
    file_tag_and_vote(&pool, OTHER_SOLUTION).await;
    assert_eq!(rows_of_solutions(&pool).await, [4, 2, 2]);

    sqlx::query("DELETE FROM solutions WHERE id = $1::uuid")
        .bind(SOLUTION)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(rows_of_solutions(&pool).await, [2, 1, 1]);
    let left: Vec<String> = sqlx::query_scalar(
        "SELECT solution_id::text FROM solution_categories
         UNION SELECT solution_id::text FROM solution_tags
         UNION SELECT solution_id::text FROM solution_votes",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(left, [OTHER_SOLUTION]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_member_row_deletes_their_votes_on_solutions_and_keeps_the_solution(
    pool: PgPool,
) {
    a_filed_tagged_and_voted_solution(&pool).await;

    sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(count(&pool, "solutions").await, 1);
    assert_eq!(rows_of_solutions(&pool).await, [2, 1, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_word_of_a_solutions_classification_is_found_with_and_without_its_accent_at_the_weight_of_path(
    pool: PgPool,
) {
    insert_member(&pool).await;
    add_solution(&pool, SOLUTION, "github.com", 1)
        .await
        .unwrap();
    sqlx::query("UPDATE solutions SET name = 'semáforo', path = 'parque', description = 'basura'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!solution_is_found_by(&pool, "ciclovía").await);

    sqlx::query("UPDATE solutions SET classification = 'Movilidad y transporte ciclovía'")
        .execute(&pool)
        .await
        .unwrap();

    // Found by the search the site already has, which reads the `search` column.
    // `ciclov%C3%ADa` is "ciclovía", encoded.
    for typed in ["ciclov%C3%ADa", "ciclovia", "CICLOVIA"] {
        let response = read(&pool, &format!("/api/v1/solutions/search?q={typed}"), None).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        assert_eq!(response.body["similar"], false, "{typed:?}");
        assert_eq!(response.body["total"], 1, "{typed:?}");
    }
    let weighted: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT lexeme || ':' || weight
         FROM solutions, unnest(search), unnest(weights) AS weight ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        weighted,
        [
            "basur:C",
            "ciclov:B",
            "ciclovi:B",
            "movil:B",
            "parqu:B",
            "semafor:A",
            "transport:B",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_may_lead_to_the_form_of_a_solution_and_to_the_block_of_one(pool: PgPool) {
    for destination in ["publicar-solucion", "otro-problema-12"] {
        start_login(&pool, destination).await.unwrap();
    }

    for destination in [
        "publicar-",
        "publicar-solucion-12",
        "Publicar-solucion",
        "/publicar/solucion",
        "soluciones",
        "soluciones-mas-votadas",
        "otro-problema",
        "otro-problema-0",
        "otro-problema-012",
        "otro-problema-12/../x",
    ] {
        assert_eq!(
            broken_rule(start_login(&pool, destination).await).as_deref(),
            Some("login_attempts_destination_is_known"),
            "{destination:?}"
        );
    }
}

// The release before a Solution's own Categories, Tags and Votes on their schema, after a
// rollback and while the migration runs (ADR 0007, spec #402 "Scope and the pull request"). The
// statements are those of that release, copied here, so none of them changes when the code does.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_categories_posts_one_with_none_and_edits_it(pool: PgPool) {
    insert_member(&pool).await;
    insert_problem(&pool).await;
    let mut transaction = pool.begin().await.unwrap();

    let number: Option<i64> = sqlx::query_scalar(
        "INSERT INTO solutions (id, host, host_repository_id, path, licence, name, description,
                                where_to_use, posted_by, created_at, updated_at)
         VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9::uuid, now(), now())
         ON CONFLICT (host, host_repository_id) DO NOTHING
         RETURNING number",
    )
    .bind(SOLUTION)
    .bind("github.com")
    .bind(1_i64)
    .bind("ana/mapa-basura")
    .bind("MIT")
    .bind("Mapa de la basura")
    .bind("Dice cuándo pasa el camión")
    .bind("https://mapa.example.org")
    .bind(MEMBER)
    .fetch_optional(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, now())",
    )
    .bind(SOLUTION)
    .bind(PROBLEM)
    .bind(MEMBER)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(number, Some(1));
    tag_file_and_vote_for_the_solution(&pool).await;

    sqlx::query(
        "UPDATE solutions
                 SET name = $2, description = $3, where_to_use = $4, edited_at = now(),
                     updated_at = now()
                 WHERE id = $1::uuid",
    )
    .bind(SOLUTION)
    .bind("Mapa del reciclaje")
    .bind("Dice dónde reciclar")
    .bind(None::<String>)
    .execute(&pool)
    .await
    .unwrap();

    let stored: (String, String) = sqlx::query_as("SELECT name, classification FROM solutions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, ("Mapa del reciclaje".to_owned(), String::new()));
    assert_eq!(
        rows_of_solutions(&pool).await,
        [2, 1, 1],
        "the edit leaves how it is filed alone"
    );
}

/// The numbers of the **Solutions** the release before this one lists, whole or narrowed by the
/// **Categories** of the **Problems** they address. The statement is that of its list, with the
/// condition `visible_solutions!` splices in.
async fn older_release_lists(pool: &PgPool, category: Option<&str>) -> Vec<i64> {
    sqlx::query(
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at FROM solutions WHERE hidden_at IS NULL
         AND ($3::text IS NULL OR EXISTS (SELECT 1 FROM solution_addresses_problem AS statement
                JOIN problems ON problems.id = statement.problem_id
                JOIN problem_categories ON problem_categories.problem_id = problems.id
                WHERE statement.solution_id = solutions.id AND problems.hidden_at IS NULL
                  AND problem_categories.category_slug = $3))
         ORDER BY created_at DESC, id DESC
         LIMIT $1 OFFSET $2"#,
    )
    .bind(20_i64)
    .bind(0_i64)
    .bind(category)
    .fetch_all(pool)
    .await
    .unwrap()
    .iter()
    .map(|row| row.get("number"))
    .collect()
}

/// The numbers of the **Solutions** the release before this one finds by `words`, best match
/// first. The statement is that of its search, with the condition `visible_solutions!` splices in.
async fn older_release_finds(pool: &PgPool, words: &str) -> Vec<i64> {
    sqlx::query(
        r#"SELECT id, number, name, description, host, path, licence, where_to_use,
            (SELECT username FROM members WHERE members.id = posted_by) AS "posted_by?",
            false AS "posted_by_me!", false AS "hidden!", false AS "may_withdraw!", created_at,
            updated_at, edited_at FROM solutions WHERE hidden_at IS NULL
         AND (search @@ websearch_to_tsquery('spanish', lower($3::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($3::text))
              OR search @@ websearch_to_tsquery('spanish', lower($4::text COLLATE pg_unicode_fast))
              OR search @@ websearch_to_tsquery('spanish', search_fold($4::text)))
         ORDER BY greatest(
                ts_rank(search, websearch_to_tsquery('spanish', lower($3::text COLLATE pg_unicode_fast))),
                ts_rank(search, websearch_to_tsquery('spanish', search_fold($3::text))),
                ts_rank(search, websearch_to_tsquery('spanish', lower($4::text COLLATE pg_unicode_fast))),
                ts_rank(search, websearch_to_tsquery('spanish', search_fold($4::text)))
            ) DESC, created_at DESC, id DESC
         LIMIT $1 OFFSET $2"#,
    )
    .bind(20_i64)
    .bind(0_i64)
    .bind(words)
    .bind(words.replace('/', " "))
    .fetch_all(pool)
    .await
    .unwrap()
    .iter()
    .map(|row| row.get("number"))
    .collect()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_categories_lists_and_finds_solutions_as_before(
    pool: PgPool,
) {
    a_solution_that_addresses_a_problem(&pool).await;
    file_and_tag_problem(&pool).await;
    add_solution(&pool, OTHER_SOLUTION, "github.com", 2)
        .await
        .unwrap();
    file_tag_and_vote(&pool, OTHER_SOLUTION).await;
    sqlx::query(
        "UPDATE solutions SET name = 'Rutas', path = 'luis/rutas', description = 'Horarios'
         WHERE id = $1::uuid",
    )
    .bind(OTHER_SOLUTION)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(older_release_lists(&pool, None).await, [2, 1]);
    // Through the Problems it addresses alone, whatever it is filed under itself.
    assert_eq!(older_release_lists(&pool, Some("movilidad")).await, [1]);
    assert_eq!(older_release_finds(&pool, "basura").await, [1]);
    assert_eq!(older_release_finds(&pool, "luis/rutas").await, [2]);
    // No word of a Category or a Tag is searched until the code writes them.
    assert_eq!(
        older_release_finds(&pool, "movilidad").await,
        Vec::<i64>::new()
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_categories_removes_one_and_its_rows_go_with_it(
    pool: PgPool,
) {
    a_solution_that_addresses_a_problem(&pool).await;
    tag_file_and_vote_for_the_solution(&pool).await;

    let mut transaction = pool.begin().await.unwrap();
    run(
        &mut transaction,
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ('solution', 1, now(), now(), $1::uuid, NULL, NULL, NULL)",
        MEMBER,
    )
    .await;
    for older_write in [
        "SELECT FROM solution_addresses_problem WHERE solution_id = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "DELETE FROM solution_addresses_problem WHERE solution_id = $1::uuid",
        "DELETE FROM reports WHERE solution_id = $1::uuid",
        "DELETE FROM problem_images WHERE solution_id = $1::uuid RETURNING key",
        "DELETE FROM solutions WHERE id = $1::uuid",
    ] {
        run(&mut transaction, older_write, SOLUTION).await;
    }
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "solutions").await, 0);
    assert_eq!(rows_of_solutions(&pool).await, [0, 0, 0]);
    assert_eq!(count(&pool, "removed_posts").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_erased_by_the_release_before_votes_on_solutions_leaves_none(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;
    tag_file_and_vote_for_the_solution(&pool).await;

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "SELECT username_folded, avatar_key FROM members WHERE id = $1::uuid FOR UPDATE",
        "SELECT issuer, subject, blocked_until, blocked_reason
         FROM logins WHERE member_id = $1::uuid FOR UPDATE",
        "DELETE FROM login_attempts
         WHERE address IN (SELECT subject FROM logins WHERE member_id = $1::uuid
                           AND issuer = 'email')",
        "DELETE FROM sent_login_codes
         WHERE address IN (SELECT subject FROM logins WHERE member_id = $1::uuid
                           AND issuer = 'email')",
        "DELETE FROM sessions WHERE member_id = $1::uuid",
        "DELETE FROM logins WHERE member_id = $1::uuid",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE solutions SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1::uuid",
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE said_by = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "UPDATE solution_addresses_problem SET said_by = NULL WHERE said_by = $1::uuid",
        "DELETE FROM address_statements WHERE member_id = $1::uuid",
        "DELETE FROM repository_checks WHERE member_id = $1::uuid",
        "DELETE FROM members WHERE id = $1::uuid",
        "INSERT INTO retired_usernames (username_folded)
         SELECT 'vecina' WHERE $1::uuid IS NOT NULL ON CONFLICT DO NOTHING",
        "INSERT INTO departures (member_id, departed_at) VALUES ($1::uuid, now())",
    ] {
        run(&mut transaction, older_write, MEMBER).await;
    }
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "members").await, 0);
    assert_eq!(count(&pool, "solutions").await, 1);
    assert_eq!(rows_of_solutions(&pool).await, [2, 1, 0]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_solutions_tags_deletes_a_tag_only_a_solution_carries(pool: PgPool) {
    // That release deletes a Tag once no Problem carries it, when a Problem is removed or
    // edited, and hourly, and does not know a Solution may. Refusing the delete would fail the
    // removal of the Problem with it, so the Tag leaves the Solution instead.
    a_solution_that_addresses_a_problem(&pool).await;
    file_and_tag_problem(&pool).await;
    file_tag_and_vote(&pool, SOLUTION).await;

    let mut transaction = pool.begin().await.unwrap();
    for (older_write, id) in [
        (
            "DELETE FROM problem_tags WHERE problem_id = $1::uuid RETURNING tag_id",
            PROBLEM,
        ),
        ("DELETE FROM problems WHERE id = $1::uuid", PROBLEM),
        (
            "SELECT id FROM tags WHERE id = ANY(ARRAY[$1::uuid]) ORDER BY folded FOR UPDATE",
            TAG,
        ),
        (
            "DELETE FROM tags
             WHERE id = ANY(ARRAY[$1::uuid])
               AND NOT EXISTS (SELECT 1 FROM problem_tags WHERE tag_id = tags.id)",
            TAG,
        ),
    ] {
        run(&mut transaction, older_write, id).await;
    }
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "tags").await, 0);
    assert_eq!(count(&pool, "solutions").await, 1);
    assert_eq!(rows_of_solutions(&pool).await, [2, 0, 1]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_a_new_destination_reads_a_login_on_the_way_to_it(pool: PgPool) {
    // Its row must still be read: that release then takes a code it does not know for no
    // destination, and the login lands on the home page.
    for destination in ["publicar-solucion", "otro-problema-12"] {
        start_login(&pool, destination).await.unwrap();

        let row = sqlx::query(
            "SELECT address, code_hash, tries_left, code_expires_at, hold_expires_at, destination
             FROM login_attempts WHERE token_hash = sha256(convert_to($1, 'UTF8'))",
        )
        .bind(destination)
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(row.get::<String, _>("address"), "vecina@example.test");
        assert_eq!(row.get::<String, _>("destination"), destination);
    }
}

// Comments, the record of removed ones, a Report about one and the choice made when leaving
// (spec #480, "The tables"; ADR 0022; ADR 0029).

/// The migration that stores **Comments** and what they leave behind.
const COMMENTS: i64 = 20261228120000;

/// A **Comment** directly under the **Problem** above.
const COMMENT: &str = "019af5a0-6c00-7000-8000-0000000000e1";
/// A **Reply** to it.
const REPLY: &str = "019af5a0-6c00-7000-8000-0000000000e2";
/// A **Comment** directly under the **Solution** above.
const SOLUTION_COMMENT: &str = "019af5a0-6c00-7000-8000-0000000000e3";

/// Stores the **Comment** `id` under `problem`, `solution`, both or neither, posted by the
/// **Member** above, as a **Reply** to `replies_to` when given, and answers its number.
async fn add_comment(
    pool: &PgPool,
    id: &str,
    problem: Option<&str>,
    solution: Option<&str>,
    replies_to: Option<&str>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO comments (id, problem_id, solution_id, replies_to, text, posted_by, written_at)
         VALUES ($1::uuid, $2::uuid, $3::uuid, $4::uuid, 'A mí también', $5::uuid, now())
         RETURNING number",
    )
    .bind(id)
    .bind(problem)
    .bind(solution)
    .bind(replies_to)
    .bind(MEMBER)
    .fetch_one(pool)
    .await
}

/// The **Member**, the **Problem** and the **Solution** above, the Problem with a **Comment** and
/// a **Reply** to it, the Solution with a **Comment**, all posted by the Member, and a **Report**
/// about each of the two Comments.
async fn a_problem_and_a_solution_with_comments(pool: &PgPool) {
    a_solution_that_addresses_a_problem(pool).await;
    for (id, problem, solution, replies_to) in [
        (COMMENT, Some(PROBLEM), None, None),
        (REPLY, Some(PROBLEM), None, Some(COMMENT)),
        (SOLUTION_COMMENT, None, Some(SOLUTION), None),
    ] {
        add_comment(pool, id, problem, solution, replies_to)
            .await
            .unwrap();
    }
    for comment in [COMMENT, SOLUTION_COMMENT] {
        add_report_about(pool, None, None, Some(comment))
            .await
            .unwrap();
    }
}

/// The id of every **Comment** stored, by number.
async fn comment_ids(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT id::text FROM comments ORDER BY number")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// The **Comment** each **Report** about one is about.
async fn reported_comments(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT comment_id::text FROM reports WHERE comment_id IS NOT NULL ORDER BY comment_id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Records that the **Comment** numbered `number`, posted by the **Member** above under the post
/// of `kind` numbered 7, was **Removed**.
async fn record_comment_removal(pool: &PgPool, number: i64, kind: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO removed_comments
             (number, post_kind, post_number, written_at, removed_at, posted_by)
         VALUES ($1, $2, 7, now() - interval '1 hour', now(), $3::uuid)",
    )
    .bind(number)
    .bind(kind)
    .bind(MEMBER)
    .execute(pool)
    .await
    .map(|_| ())
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_tables_of_comments(pool: PgPool) {
    assert!(embedded_versions().contains(&COMMENTS));
    let columns: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text, data_type::text, is_nullable::text
         FROM information_schema.columns
         WHERE table_schema = 'public'
           AND (table_name IN ('comments', 'removed_comments')
                OR (table_name = 'reports' AND column_name = 'comment_id')
                OR (table_name = 'departures' AND column_name = 'comments_removed'))
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let time = "timestamp with time zone";
    let expected = [
        ("comments", "id", "uuid", "NO"),
        ("comments", "number", "bigint", "NO"),
        ("comments", "problem_id", "uuid", "YES"),
        ("comments", "solution_id", "uuid", "YES"),
        ("comments", "replies_to", "uuid", "YES"),
        ("comments", "text", "text", "YES"),
        ("comments", "posted_by", "uuid", "YES"),
        ("comments", "written_at", time, "YES"),
        ("comments", "edited_at", time, "YES"),
        ("comments", "hidden_at", time, "YES"),
        ("comments", "hidden_reason", "text", "YES"),
        ("comments", "hidden_note", "text", "YES"),
        ("comments", "hidden_with_comment", "boolean", "NO"),
        ("departures", "comments_removed", "boolean", "NO"),
        ("removed_comments", "number", "bigint", "NO"),
        ("removed_comments", "post_kind", "text", "NO"),
        ("removed_comments", "post_number", "bigint", "NO"),
        ("removed_comments", "written_at", time, "NO"),
        ("removed_comments", "removed_at", time, "NO"),
        ("removed_comments", "posted_by", "uuid", "YES"),
        ("removed_comments", "removed_reason", "text", "YES"),
        ("removed_comments", "hidden_at", time, "YES"),
        ("removed_comments", "hidden_reason", "text", "YES"),
        ("reports", "comment_id", "uuid", "YES"),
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
async fn the_tables_of_comments_are_indexed_for_the_thread_the_replies_and_the_caps(pool: PgPool) {
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT replace(indexdef, ' ON public.', ' ON ') FROM pg_indexes
         WHERE tablename IN ('comments', 'removed_comments')
         ORDER BY indexname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(
        indexes,
        [
            "CREATE UNIQUE INDEX comments_number_key ON comments USING btree (number)",
            "CREATE UNIQUE INDEX comments_pkey ON comments USING btree (id)",
            "CREATE INDEX comments_posted_by_written_at_idx \
             ON comments USING btree (posted_by, written_at)",
            "CREATE INDEX comments_problem_id_number_idx \
             ON comments USING btree (problem_id, number)",
            "CREATE INDEX comments_replies_to_number_idx \
             ON comments USING btree (replies_to, number)",
            "CREATE INDEX comments_solution_id_number_idx \
             ON comments USING btree (solution_id, number)",
            "CREATE INDEX comments_written_at_idx ON comments USING btree (written_at)",
            "CREATE UNIQUE INDEX removed_comments_pkey ON removed_comments USING btree (number)",
            "CREATE INDEX removed_comments_posted_by_written_at_idx \
             ON removed_comments USING btree (posted_by, written_at)",
            "CREATE INDEX removed_comments_written_at_idx \
             ON removed_comments USING btree (written_at)",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_is_under_one_problem_or_one_solution(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;

    for (problem, solution) in [(None, None), (Some(PROBLEM), Some(SOLUTION))] {
        let refused = add_comment(&pool, COMMENT, problem, solution, None).await;
        assert_eq!(
            broken_rule(refused).as_deref(),
            Some("comments_under_one_post"),
            "{problem:?} {solution:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comments_number_is_never_given_twice_across_both_kinds_of_post(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;
    let first = add_comment(&pool, COMMENT, Some(PROBLEM), None, None)
        .await
        .unwrap();
    let second = add_comment(&pool, SOLUTION_COMMENT, None, Some(SOLUTION), None)
        .await
        .unwrap();
    assert_eq!((first, second), (1, 2));

    // The highest number goes, and the next Comment does not take it.
    run(
        &mut pool.acquire().await.unwrap(),
        "DELETE FROM comments WHERE id = $1::uuid",
        SOLUTION_COMMENT,
    )
    .await;
    let third = add_comment(&pool, REPLY, Some(PROBLEM), None, Some(COMMENT))
        .await
        .unwrap();
    assert_eq!(third, 3);

    let taken = sqlx::query("UPDATE comments SET number = 1 WHERE number = 3")
        .execute(&pool)
        .await;
    assert_eq!(broken_rule(taken).as_deref(), Some("comments_number_key"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_holds_no_text_poster_date_or_hide(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;
    sqlx::query(
        "UPDATE comments SET text = NULL, posted_by = NULL, written_at = NULL WHERE number = 1",
    )
    .execute(&pool)
    .await
    .unwrap();

    for kept in [
        "text = 'A mí también'",
        "posted_by = (SELECT id FROM members)",
        "written_at = now()",
        "edited_at = now()",
        "hidden_at = now(), hidden_reason = 'spam'",
    ] {
        let sql = format!("UPDATE comments SET {kept} WHERE number = 1");
        let refused = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await;
        assert_eq!(
            broken_rule(refused).as_deref(),
            Some("comments_written_or_placeholder"),
            "{kept}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_with_a_blank_text_is_refused(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;

    let refused = sqlx::query("UPDATE comments SET text = ' '")
        .execute(&pool)
        .await;

    assert_eq!(
        broken_rule(refused).as_deref(),
        Some("comments_text_not_blank")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_has_a_known_reason_and_only_a_hidden_reply_was_hidden_with_another(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_comments(&pool).await;

    for (number, hide, rule) in [
        (1, "hidden_at = now()", "comments_hidden_with_a_reason"),
        (1, "hidden_reason = 'spam'", "comments_hidden_with_a_reason"),
        (
            1,
            "hidden_at = now(), hidden_reason = 'fea'",
            "comments_hidden_reason_is_known",
        ),
        (
            1,
            "hidden_note = 'Aviso'",
            "comments_hidden_note_only_when_hidden",
        ),
        (
            1,
            "hidden_at = now(), hidden_reason = 'spam', hidden_with_comment = true",
            "comments_hidden_with_comment_only_a_hidden_reply",
        ),
        (
            2,
            "hidden_with_comment = true",
            "comments_hidden_with_comment_only_a_hidden_reply",
        ),
    ] {
        let sql = format!("UPDATE comments SET {hide} WHERE number = {number}");
        let refused = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await;
        assert_eq!(broken_rule(refused).as_deref(), Some(rule), "{hide}");
    }
    sqlx::query(
        "UPDATE comments
         SET hidden_at = now(), hidden_reason = 'spam', hidden_note = 'Aviso',
             hidden_with_comment = replies_to IS NOT NULL",
    )
    .execute(&pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_is_about_one_problem_one_solution_or_one_comment(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;
    add_comment(&pool, COMMENT, Some(PROBLEM), None, None)
        .await
        .unwrap();
    let (problem, solution, comment) = (Some(PROBLEM), Some(SOLUTION), Some(COMMENT));

    for (problem, solution, comment) in [
        (problem, None, None),
        (None, solution, None),
        (None, None, comment),
    ] {
        add_report_about(&pool, problem, solution, comment)
            .await
            .unwrap();
    }
    for (problem, solution, comment) in [
        (None, None, None),
        (problem, solution, None),
        (problem, None, comment),
        (None, solution, comment),
        (problem, solution, comment),
    ] {
        let refused = add_report_about(&pool, problem, solution, comment).await;
        assert_eq!(
            broken_rule(refused).as_deref(),
            Some("reports_about_one_subject"),
            "{problem:?} {solution:?} {comment:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_cannot_be_about_a_comment_the_table_does_not_hold(pool: PgPool) {
    let refused = add_report_about(&pool, None, None, Some(COMMENT)).await;

    assert_eq!(
        broken_rule(refused).as_deref(),
        Some("reports_comment_id_fkey")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_with_replies_cannot_be_deleted_from_above_them(pool: PgPool) {
    // They are other Members' words, and stay when it is Removed (ADR 0022).
    a_problem_and_a_solution_with_comments(&pool).await;

    let refused = sqlx::query("DELETE FROM comments WHERE number = 1")
        .execute(&pool)
        .await;

    assert_eq!(
        broken_rule(refused).as_deref(),
        Some("comments_replies_to_fkey")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_post_of_either_kind_deletes_its_comments_and_their_reports_alone(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;

    sqlx::query("DELETE FROM problems")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(comment_ids(&pool).await, [SOLUTION_COMMENT]);
    assert_eq!(reported_comments(&pool).await, [SOLUTION_COMMENT]);

    sqlx::query("DELETE FROM solutions")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(count(&pool, "comments").await, 0);
    assert_eq!(count(&pool, "reports").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn deleting_a_member_row_clears_them_from_their_comments_and_records_and_keeps_the_rows(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_comments(&pool).await;
    record_comment_removal(&pool, 7, "problem").await.unwrap();

    run(
        &mut pool.acquire().await.unwrap(),
        "DELETE FROM members WHERE id = $1::uuid",
        MEMBER,
    )
    .await;

    let posters: Vec<Option<uuid::Uuid>> = sqlx::query_scalar(
        "SELECT posted_by FROM comments UNION ALL SELECT posted_by FROM removed_comments",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(posters, [None; 4]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removed_comment_leaves_one_record_under_a_known_kind_of_post(pool: PgPool) {
    insert_member(&pool).await;
    record_comment_removal(&pool, 1, "problem").await.unwrap();
    record_comment_removal(&pool, 2, "solution").await.unwrap();

    let again = record_comment_removal(&pool, 1, "solution").await;
    assert_eq!(broken_rule(again).as_deref(), Some("removed_comments_pkey"));
    let unknown = record_comment_removal(&pool, 3, "comment").await;
    assert_eq!(
        broken_rule(unknown).as_deref(),
        Some("removed_comments_post_kind_is_known")
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_record_of_a_removed_comment_holds_known_reasons_and_a_whole_hide(pool: PgPool) {
    insert_member(&pool).await;
    record_comment_removal(&pool, 1, "problem").await.unwrap();

    for (kept, rule) in [
        ("hidden_at = now()", "removed_comments_hidden_with_a_reason"),
        (
            "hidden_reason = 'spam'",
            "removed_comments_hidden_with_a_reason",
        ),
        (
            "hidden_at = now(), hidden_reason = 'fea'",
            "removed_comments_hidden_reason_is_known",
        ),
        (
            "removed_reason = 'fea'",
            "removed_comments_removed_reason_is_known",
        ),
    ] {
        let sql = format!("UPDATE removed_comments SET {kept}");
        let refused = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&pool).await;
        assert_eq!(broken_rule(refused).as_deref(), Some(rule), "{kept}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_list_of_reports_skips_those_about_what_only_a_newer_release_knows(pool: PgPool) {
    // The code's own list, not a copied statement: after a rollback it meets a Report about
    // something it has no column for, which a wider check than today's let in.
    a_problem_and_a_solution_with_comments(&pool).await;
    sqlx::query("ALTER TABLE reports DROP CONSTRAINT reports_about_one_subject")
        .execute(&pool)
        .await
        .unwrap();
    add_report_about(&pool, None, None, None).await.unwrap();

    let since = api::report_list_since("2026-12-01").unwrap();
    let list = api::list_reports(&pool, since).await.unwrap();

    let listed = list.matches("Received ").count();
    assert_eq!(listed, 2, "{list}");
}

// The release before Comments on their schema, after a rollback and while the migration runs
// (ADR 0007, spec #480 "Rollback"). The statements are those of that release that write or read
// what the migration touches, copied here, so none of them changes when the code does.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_comments_reports_a_post_of_either_kind_as_before(pool: PgPool) {
    a_solution_that_addresses_a_problem(&pool).await;

    for (problem, solution) in [(Some(PROBLEM), None), (None, Some(SOLUTION))] {
        sqlx::query(
            "INSERT INTO reports (problem_id, solution_id, reason, text, reply_address, client,
                                  received_at)
             VALUES ($1::uuid, $2::uuid, 'other', 'Ya se arregló', NULL, '192.0.2.1', now())",
        )
        .bind(problem)
        .bind(solution)
        .execute(&pool)
        .await
        .unwrap();
    }

    assert_eq!(count(&pool, "reports").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_comments_cannot_list_reports_when_one_is_about_a_comment(pool: PgPool) {
    // The risk the maintainer accepted on 2026-12-28 (spec #480, "Rollback"): that release reads
    // the number as never null, so one row without it fails the list of its whole period.
    a_problem_and_a_solution_with_comments(&pool).await;

    let numbers: Vec<Option<i64>> = sqlx::query_scalar(
        "SELECT COALESCE(problems.number, solutions.number)
         FROM reports
         LEFT JOIN problems ON problems.id = reports.problem_id
         LEFT JOIN solutions ON solutions.id = reports.solution_id
         WHERE reports.received_at >= now() - interval '1 day'
         ORDER BY reports.received_at, reports.id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(numbers, [None, None]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_comments_removes_a_problem_and_its_comments_go_with_it(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;
    add_report(&pool, Some(PROBLEM), None).await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "SELECT id, created_at, posted_by, hidden_at, hidden_reason, hidden_note
         FROM problems WHERE id = $1::uuid FOR UPDATE",
        "DELETE FROM votes WHERE problem_id = $1::uuid",
        "DELETE FROM reports WHERE problem_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE problem_id = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "DELETE FROM solution_addresses_problem WHERE problem_id = $1::uuid",
        "DELETE FROM problem_images WHERE problem_id = $1::uuid RETURNING key",
        "DELETE FROM problem_categories WHERE problem_id = $1::uuid",
        "DELETE FROM problem_tags WHERE problem_id = $1::uuid",
        "DELETE FROM problems WHERE id = $1::uuid",
    ] {
        run(&mut transaction, older_write, PROBLEM).await;
    }
    run(
        &mut transaction,
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ('problem', 1, now(), now(), $1::uuid, NULL, NULL, NULL)",
        MEMBER,
    )
    .await;
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(comment_ids(&pool).await, [SOLUTION_COMMENT]);
    assert_eq!(reported_comments(&pool).await, [SOLUTION_COMMENT]);
    assert_eq!(count(&pool, "reports").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_comments_removes_a_solution_and_its_comments_go_with_it(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;
    add_report(&pool, None, Some(SOLUTION)).await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    run(
        &mut transaction,
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ('solution', 1, now(), now(), $1::uuid, NULL, NULL, NULL)",
        MEMBER,
    )
    .await;
    for older_write in [
        "DELETE FROM solution_votes WHERE solution_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE solution_id = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "DELETE FROM solution_addresses_problem WHERE solution_id = $1::uuid",
        "DELETE FROM reports WHERE solution_id = $1::uuid",
        "DELETE FROM problem_images WHERE solution_id = $1::uuid RETURNING key",
        "DELETE FROM solution_categories WHERE solution_id = $1::uuid",
        "DELETE FROM solution_tags WHERE solution_id = $1::uuid",
        "DELETE FROM solutions WHERE id = $1::uuid",
    ] {
        run(&mut transaction, older_write, SOLUTION).await;
    }
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "solutions").await, 0);
    assert_eq!(comment_ids(&pool).await, [COMMENT, REPLY]);
    assert_eq!(reported_comments(&pool).await, [COMMENT]);
    assert_eq!(count(&pool, "reports").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_erased_by_the_release_before_comments_leaves_theirs_posted_by_nobody(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_comments(&pool).await;
    record_comment_removal(&pool, 7, "problem").await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "SELECT username_folded, avatar_key FROM members WHERE id = $1::uuid FOR UPDATE",
        "DELETE FROM sessions WHERE member_id = $1::uuid",
        "DELETE FROM logins WHERE member_id = $1::uuid",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE solutions SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1::uuid",
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "DELETE FROM solution_votes WHERE member_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE said_by = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "UPDATE solution_addresses_problem SET said_by = NULL WHERE said_by = $1::uuid",
        "DELETE FROM address_statements WHERE member_id = $1::uuid",
        "DELETE FROM repository_checks WHERE member_id = $1::uuid",
        "DELETE FROM members WHERE id = $1::uuid",
        "INSERT INTO retired_usernames (username_folded)
         SELECT 'vecina' WHERE $1::uuid IS NOT NULL ON CONFLICT DO NOTHING",
        "INSERT INTO departures (member_id, departed_at) VALUES ($1::uuid, now())",
    ] {
        run(&mut transaction, older_write, MEMBER).await;
    }
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "members").await, 0);
    let comments: Vec<(Option<String>, Option<uuid::Uuid>)> =
        sqlx::query_as("SELECT text, posted_by FROM comments")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(comments, vec![(Some("A mí también".to_owned()), None); 3]);
    let recorded: Vec<Option<uuid::Uuid>> =
        sqlx::query_scalar("SELECT posted_by FROM removed_comments")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(recorded, [None]);
    let removed: Vec<bool> = sqlx::query_scalar("SELECT comments_removed FROM departures")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(removed, [false], "that release never removes them");
}

// The release that laid the groundwork for Comments, which records no choice about them (spec #480,
// "Rollback").

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_erased_by_the_first_release_with_comments_leaves_theirs_posted_by_nobody(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_comments(&pool).await;
    record_comment_removal(&pool, 7, "problem").await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "SELECT username_folded, avatar_key FROM members WHERE id = $1::uuid FOR UPDATE",
        "DELETE FROM sessions WHERE member_id = $1::uuid",
        "DELETE FROM logins WHERE member_id = $1::uuid",
        "SELECT FROM problems
         WHERE posted_by = $1::uuid
            OR id IN (SELECT problem_id FROM comments WHERE posted_by = $1::uuid)
         ORDER BY number FOR NO KEY UPDATE",
        "SELECT FROM solutions
         WHERE posted_by = $1::uuid
            OR id IN (SELECT solution_id FROM comments WHERE posted_by = $1::uuid)
         ORDER BY number FOR NO KEY UPDATE",
        "SELECT FROM comments WHERE posted_by = $1::uuid ORDER BY number FOR UPDATE",
        "UPDATE comments SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_comments SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE solutions SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1::uuid",
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "DELETE FROM solution_votes WHERE member_id = $1::uuid",
        "UPDATE solution_addresses_problem SET said_by = NULL WHERE said_by = $1::uuid",
        "DELETE FROM address_statements WHERE member_id = $1::uuid",
        "DELETE FROM repository_checks WHERE member_id = $1::uuid",
        "DELETE FROM members WHERE id = $1::uuid",
        "INSERT INTO retired_usernames (username_folded)
         SELECT 'vecina' WHERE $1::uuid IS NOT NULL ON CONFLICT DO NOTHING",
        "INSERT INTO departures (member_id, departed_at) VALUES ($1::uuid, now())",
        // Its `reapply-leaves`, for a leave the database holds already.
        "INSERT INTO departures (member_id, departed_at)
         SELECT $1::uuid, now()
         WHERE NOT EXISTS (SELECT FROM departures WHERE member_id = $1::uuid)",
    ] {
        run(&mut transaction, older_write, MEMBER).await;
    }
    transaction.commit().await.unwrap();

    assert_eq!(count(&pool, "members").await, 0);
    let (there, named): (i64, i64) =
        sqlx::query_as("SELECT count(text), count(posted_by) FROM comments")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((there, named), (3, 0));
    let removed: Vec<bool> = sqlx::query_scalar("SELECT comments_removed FROM departures")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(removed, [false], "that release never removes them");
}

// The first release with Comments goes on showing, hiding and removing them once this one was
// serving (ADR 0007, spec #480 "Rollback"). The statements are those of that release, copied here,
// so none of them changes when the code does.

/// What that release puts between the columns and the conditions of every read of a thread: which
/// rows the reader `$1` is shown, and whether they may read each.
const OLDER_VISIBLE_COMMENTS: &str = " FROM comments
    CROSS JOIN LATERAL (
        SELECT comments.text IS NOT NULL
               AND (comments.hidden_at IS NULL
                    OR COALESCE(comments.posted_by = $1, false)) AS readable
    ) AS seen
    WHERE (seen.readable
           OR EXISTS (SELECT 1 FROM comments AS reply
                      WHERE reply.replies_to = comments.id
                        AND (reply.hidden_at IS NULL OR reply.posted_by = $1))) ";

/// A read of a thread by that release: `columns`, then its rule above, then `conditions`.
fn older_read(columns: &str, conditions: &str) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(format!("{columns}{OLDER_VISIBLE_COMMENTS}{conditions}"))
}

fn id(id: &str) -> uuid::Uuid {
    id.parse().unwrap()
}

/// A row of a thread as that release reads it.
#[derive(Debug, PartialEq)]
struct OlderThreadRow {
    id: uuid::Uuid,
    posted_by: Option<String>,
    text: Option<String>,
    edited: bool,
    hidden: bool,
    stored_replies: i64,
}

impl OlderThreadRow {
    /// `comment` with its text, posted by the **Member** above, neither edited nor **Hidden**.
    fn shown(comment: &str, text: &str, stored_replies: i64) -> Self {
        Self {
            id: id(comment),
            posted_by: Some("vecina".to_owned()),
            text: Some(text.to_owned()),
            edited: false,
            hidden: false,
            stored_replies,
        }
    }

    /// The line in the place of `comment`, over its one **Reply**.
    fn line(comment: &str, hidden: bool) -> Self {
        Self {
            id: id(comment),
            posted_by: None,
            text: None,
            edited: false,
            hidden,
            stored_replies: 1,
        }
    }
}

/// The first page of the thread of `problem` or `solution` for `reader`, as that release reads it.
async fn older_thread(
    pool: &PgPool,
    problem: Option<&str>,
    solution: Option<&str>,
    reader: Option<&str>,
) -> Vec<OlderThreadRow> {
    let reader = reader.map(id);
    let on_the_page: Vec<uuid::Uuid> = sqlx::query_scalar(older_read(
        "SELECT comments.id",
        "AND (comments.problem_id = $2 OR comments.solution_id = $3)
         AND comments.replies_to IS NULL
         ORDER BY comments.number LIMIT $4 OFFSET $5",
    ))
    .bind(reader)
    .bind(problem.map(id))
    .bind(solution.map(id))
    .bind(20_i64)
    .bind(0_i64)
    .fetch_all(pool)
    .await
    .unwrap();
    let rows = sqlx::query(older_read(
        "SELECT comments.id, comments.number, comments.replies_to,
            (SELECT username FROM members
              WHERE members.id = comments.posted_by AND seen.readable) AS posted_by,
            (SELECT avatar_key FROM members
              WHERE members.id = comments.posted_by AND seen.readable) AS avatar_key,
            CASE WHEN seen.readable THEN comments.written_at END AS written_at,
            CASE WHEN seen.readable THEN comments.edited_at END AS edited_at,
            CASE WHEN seen.readable THEN comments.text END AS text,
            comments.hidden_at IS NOT NULL AS hidden,
            (SELECT count(*) FROM comments AS reply WHERE reply.replies_to = comments.id)
                AS stored_replies",
        "AND (comments.id = ANY($2) OR comments.replies_to = ANY($2))
         ORDER BY comments.number",
    ))
    .bind(reader)
    .bind(&on_the_page)
    .fetch_all(pool)
    .await
    .unwrap();
    rows.iter()
        .map(|row| OlderThreadRow {
            id: row.get("id"),
            posted_by: row.get("posted_by"),
            text: row.get("text"),
            edited: row
                .get::<Option<time::OffsetDateTime>, _>("edited_at")
                .is_some(),
            hidden: row.get("hidden"),
            stored_replies: row.get("stored_replies"),
        })
        .collect()
}

/// Locks the **Post** of the **Comment** `number` and the rows around it, as that release does
/// before it hides, shows or removes one, and answers the number and the id of each row: the one
/// directly under the Post, then its **Replies**.
async fn older_lock_around(
    transaction: &mut sqlx::PgConnection,
    number: i64,
) -> Vec<(i64, uuid::Uuid)> {
    let (problem, solution, above): (Option<i64>, Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT (SELECT number FROM problems WHERE id = comments.problem_id),
                (SELECT number FROM solutions WHERE id = comments.solution_id),
                (SELECT number FROM comments AS above WHERE above.id = comments.replies_to)
         FROM comments WHERE number = $1",
    )
    .bind(number)
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    let (lock_post, post) = match (problem, solution) {
        (Some(problem), None) => (
            "SELECT id, hidden_at IS NOT NULL FROM problems WHERE number = $1 FOR SHARE",
            problem,
        ),
        (None, Some(solution)) => (
            "SELECT id, hidden_at IS NOT NULL FROM solutions WHERE number = $1 FOR SHARE",
            solution,
        ),
        other => panic!("a Comment under one Post, got {other:?}"),
    };
    sqlx::query(lock_post)
        .bind(post)
        .fetch_one(&mut *transaction)
        .await
        .unwrap();
    let comment = sqlx::query(
        "SELECT id, number, posted_by, written_at, hidden_at, hidden_reason, hidden_note,
                hidden_with_comment
         FROM comments WHERE number = $1 FOR UPDATE",
    )
    .bind(above.unwrap_or(number))
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    let replies = sqlx::query(
        "SELECT id, number, posted_by, written_at, hidden_at, hidden_reason, hidden_note,
                hidden_with_comment
         FROM comments WHERE replies_to = $1 ORDER BY number FOR UPDATE",
    )
    .bind(comment.get::<uuid::Uuid, _>("id"))
    .fetch_all(transaction)
    .await
    .unwrap();
    std::iter::once(&comment)
        .chain(&replies)
        .map(|row| (row.get("number"), row.get("id")))
        .collect()
}

/// The number of the **Comment** `comment`.
async fn number_of(pool: &PgPool, comment: &str) -> i64 {
    sqlx::query_scalar("SELECT number FROM comments WHERE id = $1")
        .bind(id(comment))
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Hides the **Comment** `comment` as `backend comment hide` of that release does, with its
/// **Replies**, by number, when `replies` names them.
async fn older_release_hides(pool: &PgPool, comment: &str, replies: &[i64]) {
    let number = number_of(pool, comment).await;
    let mut transaction = pool.begin().await.unwrap();
    older_lock_around(&mut transaction, number).await;
    let hidden = sqlx::query(
        "UPDATE comments
         SET hidden_at = $3, hidden_reason = $4, hidden_note = $5,
             hidden_with_comment = number <> $1
         WHERE number = $1 OR number = ANY($2)",
    )
    .bind(number)
    .bind(replies)
    .bind(time::OffsetDateTime::now_utc())
    .bind("spam")
    .bind("Es publicidad")
    .execute(&mut *transaction)
    .await
    .unwrap();
    assert_eq!(hidden.rows_affected(), 1 + replies.len() as u64);
    transaction.commit().await.unwrap();
}

/// Shows the **Comment** `comment` again as `backend comment unhide` of that release does, with its
/// **Replies**, by number, when `replies` names them.
async fn older_release_shows_again(pool: &PgPool, comment: &str, replies: &[i64]) {
    let number = number_of(pool, comment).await;
    let mut transaction = pool.begin().await.unwrap();
    older_lock_around(&mut transaction, number).await;
    let shown = sqlx::query(
        "UPDATE comments
         SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL,
             hidden_with_comment = false
         WHERE number = $1 OR number = ANY($2)",
    )
    .bind(number)
    .bind(replies)
    .execute(&mut *transaction)
    .await
    .unwrap();
    assert_eq!(shown.rows_affected(), 1 + replies.len() as u64);
    sqlx::query(
        "UPDATE comments SET hidden_with_comment = false
         WHERE hidden_with_comment
           AND replies_to = (SELECT id FROM comments WHERE number = $1)",
    )
    .bind(number)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
}

/// Removes the **Comment** `comment` as that release does, for its **Member**, or for `reason` as
/// `backend comment remove`: its record is stored, its **Reports** go, the rows of `placeholders`
/// lose what they held and those of `gone` go.
async fn older_release_removes(
    pool: &PgPool,
    comment: &str,
    (kind, post): (&str, i64),
    reason: Option<&str>,
    placeholders: &[i64],
    gone: &[i64],
) {
    let number = number_of(pool, comment).await;
    let mut transaction = pool.begin().await.unwrap();
    if reason.is_some() {
        let with_replies = false;
        sqlx::query(
            "SELECT FROM members
             WHERE id IN (
                 SELECT posted_by FROM comments
                 WHERE number = $1
                    OR ($2 AND replies_to = (SELECT id FROM comments WHERE number = $1))
             )
             ORDER BY id FOR KEY SHARE",
        )
        .bind(number)
        .bind(with_replies)
        .execute(&mut *transaction)
        .await
        .unwrap();
    } else {
        let lock_member = "SELECT 1 FROM members WHERE id = $1::uuid FOR NO KEY UPDATE";
        run(&mut transaction, lock_member, MEMBER).await;
        let already_removed: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM removed_comments WHERE number = $1 AND posted_by = $2)",
        )
        .bind(number)
        .bind(id(MEMBER))
        .fetch_one(&mut *transaction)
        .await
        .unwrap();
        assert!(!already_removed);
    }
    let locked = older_lock_around(&mut transaction, number).await;
    assert!(locked.contains(&(number, id(comment))));
    sqlx::query(
        "INSERT INTO removed_comments
             (number, post_kind, post_number, written_at, removed_at, posted_by, removed_reason,
              hidden_at, hidden_reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(number)
    .bind(kind)
    .bind(post)
    .bind(time::OffsetDateTime::now_utc())
    .bind(time::OffsetDateTime::now_utc())
    .bind(id(MEMBER))
    .bind(reason)
    .bind(None::<time::OffsetDateTime>)
    .bind(None::<&str>)
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("DELETE FROM reports WHERE comment_id = ANY($1)")
        .bind(vec![id(comment)])
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE comments
         SET text = NULL, posted_by = NULL, written_at = NULL, edited_at = NULL,
             hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
         WHERE number = ANY($1)",
    )
    .bind(placeholders)
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("DELETE FROM comments WHERE number = ANY($1)")
        .bind(gone)
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_shows_a_thread_one_was_edited_in(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;
    // What only this release writes: a text over the one it had, and when.
    sqlx::query("UPDATE comments SET text = 'A todos', edited_at = now() WHERE id = $1")
        .bind(id(COMMENT))
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        older_thread(&pool, Some(PROBLEM), None, None).await,
        [
            OlderThreadRow {
                edited: true,
                ..OlderThreadRow::shown(COMMENT, "A todos", 1)
            },
            OlderThreadRow::shown(REPLY, "A mí también", 0),
        ]
    );
    assert_eq!(
        older_thread(&pool, None, Some(SOLUTION), None).await,
        [OlderThreadRow::shown(SOLUTION_COMMENT, "A mí también", 0)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_counts_a_thread_and_finds_where_the_address_of_one_leads(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_comments(&pool).await;

    let counted: (i64, i64) = sqlx::query_as(older_read(
        "SELECT count(*) FILTER (WHERE seen.readable AND comments.hidden_at IS NULL),
                count(*) FILTER (WHERE comments.replies_to IS NULL)",
        "AND (comments.problem_id = $2 OR comments.solution_id = $3)",
    ))
    .bind(None::<uuid::Uuid>)
    .bind(Some(id(PROBLEM)))
    .bind(None::<uuid::Uuid>)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counted, (2, 1), "Comments, and places on its pages");

    let (comment, reply) = (
        number_of(&pool, COMMENT).await,
        number_of(&pool, REPLY).await,
    );
    let single: (uuid::Uuid, String, i64, Option<i64>, Option<i64>) = sqlx::query_as(older_read(
        "SELECT comments.id, comments.text,
            COALESCE((SELECT above.number FROM comments AS above
                       WHERE above.id = comments.replies_to), comments.number),
            (SELECT number FROM problems WHERE id = comments.problem_id),
            (SELECT number FROM solutions WHERE id = comments.solution_id)",
        "AND comments.number = $2 AND seen.readable",
    ))
    .bind(None::<uuid::Uuid>)
    .bind(reply)
    .fetch_one(&pool)
    .await
    .unwrap();
    let problem_number = Some(1);
    assert_eq!(
        single,
        (
            id(REPLY),
            "A mí también".to_owned(),
            comment,
            problem_number,
            None
        ),
        "where the address of one leads"
    );

    let before: i64 = sqlx::query_scalar(older_read(
        "SELECT count(*)",
        "AND (comments.problem_id = $2 OR comments.solution_id = $3)
         AND comments.replies_to IS NULL AND comments.number < $4",
    ))
    .bind(None::<uuid::Uuid>)
    .bind(Some(id(PROBLEM)))
    .bind(None::<uuid::Uuid>)
    .bind(reply)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(before, 1, "what tells the page one is on");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_hides_one_and_shows_it_again(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;
    let reply = number_of(&pool, REPLY).await;
    let as_written = [
        OlderThreadRow::shown(COMMENT, "A mí también", 1),
        OlderThreadRow::shown(REPLY, "A mí también", 0),
    ];

    older_release_hides(&pool, COMMENT, &[]).await;
    assert_eq!(
        older_thread(&pool, Some(PROBLEM), None, None).await,
        [
            OlderThreadRow::line(COMMENT, true),
            OlderThreadRow::shown(REPLY, "A mí también", 0),
        ]
    );
    let to_its_member = older_thread(&pool, Some(PROBLEM), None, Some(MEMBER)).await;
    assert_eq!(to_its_member[0].text.as_deref(), Some("A mí también"));
    older_release_shows_again(&pool, COMMENT, &[]).await;
    assert_eq!(
        older_thread(&pool, Some(PROBLEM), None, None).await,
        as_written
    );

    older_release_hides(&pool, COMMENT, &[reply]).await;
    assert_eq!(older_thread(&pool, Some(PROBLEM), None, None).await, []);
    older_release_shows_again(&pool, COMMENT, &[reply]).await;
    assert_eq!(
        older_thread(&pool, Some(PROBLEM), None, None).await,
        as_written
    );

    older_release_hides(&pool, SOLUTION_COMMENT, &[]).await;
    assert_eq!(older_thread(&pool, None, Some(SOLUTION), None).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_removes_them_and_lists_the_removals(pool: PgPool) {
    a_problem_and_a_solution_with_comments(&pool).await;
    let (comment, reply, under_the_solution) = (
        number_of(&pool, COMMENT).await,
        number_of(&pool, REPLY).await,
        number_of(&pool, SOLUTION_COMMENT).await,
    );

    older_release_removes(&pool, COMMENT, ("problem", 1), None, &[comment], &[]).await;
    assert_eq!(
        older_thread(&pool, Some(PROBLEM), None, None).await,
        [
            OlderThreadRow::line(COMMENT, false),
            OlderThreadRow::shown(REPLY, "A mí también", 0),
        ]
    );
    assert_eq!(reported_comments(&pool).await, [SOLUTION_COMMENT]);

    older_release_removes(&pool, REPLY, ("problem", 1), None, &[], &[comment, reply]).await;
    older_release_removes(
        &pool,
        SOLUTION_COMMENT,
        ("solution", 1),
        Some("spam"),
        &[],
        &[under_the_solution],
    )
    .await;
    assert_eq!(count(&pool, "comments").await, 0);
    assert_eq!(count(&pool, "reports").await, 0);

    // The list it saves before a restore names the three.
    let listed: Vec<(i64, time::OffsetDateTime, Option<String>)> = sqlx::query_as(
        "SELECT number, removed_at, removed_reason FROM removed_comments
         WHERE removed_at >= $1
         ORDER BY removed_at, number",
    )
    .bind(time::OffsetDateTime::now_utc() - time::Duration::days(1))
    .fetch_all(&pool)
    .await
    .unwrap();
    let named: Vec<(i64, Option<&str>)> = listed
        .iter()
        .map(|(number, _, reason)| (*number, reason.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            (comment, None),
            (reply, None),
            (under_the_solution, Some("spam"))
        ]
    );
}

// The Votes on Comments (spec #516, "The table" and "Rollback"; ADR 0027).

/// The migration that stores **Votes** on **Comments**.
const VOTES_ON_COMMENTS: i64 = 20261230120000;

/// What [`a_problem_and_a_solution_with_comments`] stores, with a **Vote** of the **Member** above
/// on each of the three **Comments**.
async fn a_problem_and_a_solution_with_voted_comments(pool: &PgPool) {
    a_problem_and_a_solution_with_comments(pool).await;
    for comment in [COMMENT, REPLY, SOLUTION_COMMENT] {
        cast_vote_on_comment(pool, comment).await.unwrap();
    }
}

/// Stores the **Vote** of the **Member** above on the **Comment** `comment`.
async fn cast_vote_on_comment(pool: &PgPool, comment: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO comment_votes (comment_id, member_id, cast_at)
         VALUES ($1::uuid, $2::uuid, now())",
    )
    .bind(comment)
    .bind(MEMBER)
    .execute(pool)
    .await
    .map(|_| ())
}

/// The id of each **Comment** that holds a **Vote**.
async fn voted_comments(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT comment_id::text FROM comment_votes ORDER BY comment_id")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_fully_migrated_database_has_the_table_of_votes_on_comments(pool: PgPool) {
    assert!(embedded_versions().contains(&VOTES_ON_COMMENTS));
    let columns: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT column_name::text, data_type::text, is_nullable::text, column_default::text
         FROM information_schema.columns
         WHERE table_schema = 'public' AND table_name = 'comment_votes'
         ORDER BY ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT replace(indexdef, ' ON public.', ' ON ') FROM pg_indexes
         WHERE tablename = 'comment_votes' ORDER BY indexname",
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let expected = [
        ("comment_id", "uuid"),
        ("member_id", "uuid"),
        ("cast_at", "timestamp with time zone"),
    ]
    .map(|(column, kind)| (column.to_owned(), kind.to_owned(), "NO".to_owned(), None));
    assert_eq!(columns, expected);
    assert_eq!(
        indexes,
        [
            "CREATE INDEX comment_votes_member_id_idx ON comment_votes USING btree (member_id)",
            "CREATE UNIQUE INDEX comment_votes_pkey \
             ON comment_votes USING btree (comment_id, member_id)",
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_second_vote_by_the_same_member_on_the_same_comment_is_refused(pool: PgPool) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;

    let second = cast_vote_on_comment(&pool, COMMENT).await;

    assert_eq!(broken_rule(second).as_deref(), Some("comment_votes_pkey"));
    assert_eq!(count(&pool, "comment_votes").await, 3);
}

/// Records, as that release does, that the post of `kind` numbered 1 was **Removed** by the **Member**
/// above.
async fn older_release_records_a_removal(transaction: &mut sqlx::PgConnection, kind: &str) {
    sqlx::query(
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ($1, 1, now(), now(), $2::uuid, NULL, NULL, NULL)",
    )
    .bind(kind)
    .bind(MEMBER)
    .execute(transaction)
    .await
    .unwrap();
}

/// Removes the post of `kind` with the id `post`, posted by the **Member** above and numbered 1, for
/// that Member, as the release before **Votes** on **Comments** does: the rows of `comments` under it
/// each leave a record, and `deletes` are what it deletes of the post itself, by its id.
async fn older_release_removes_a_post(pool: &PgPool, kind: &str, post: &str, deletes: &[&str]) {
    let mut transaction = pool.begin().await.unwrap();
    let lock_member = "SELECT 1 FROM members WHERE id = $1::uuid FOR NO KEY UPDATE";
    run(&mut transaction, lock_member, MEMBER).await;
    for older_write in [
        "SELECT FROM members
         WHERE id IN (
             SELECT posted_by FROM problems WHERE id = $1::uuid
             UNION ALL
             SELECT posted_by FROM solutions WHERE id = $1::uuid
             UNION ALL
             SELECT posted_by FROM comments WHERE problem_id = $1::uuid OR solution_id = $1::uuid
         )
         ORDER BY id FOR KEY SHARE",
        "SELECT FROM problems WHERE id = $1::uuid FOR UPDATE",
        "SELECT FROM solutions WHERE id = $1::uuid FOR UPDATE",
        "SELECT id, number, replies_to, posted_by, written_at, hidden_at, hidden_reason,
                hidden_note, hidden_with_comment
         FROM comments WHERE problem_id = $1::uuid OR solution_id = $1::uuid
         ORDER BY number FOR UPDATE",
    ] {
        run(&mut transaction, older_write, post).await;
    }
    // It records a Solution before anything under it goes, and a Problem last.
    if kind == "solution" {
        older_release_records_a_removal(&mut transaction, kind).await;
    }
    sqlx::query(
        "INSERT INTO removed_comments
             (number, post_kind, post_number, written_at, removed_at, posted_by, removed_reason,
              hidden_at, hidden_reason)
         SELECT number, $2, 1, written_at, now(), posted_by, NULL, NULL, NULL
         FROM comments WHERE problem_id = $1::uuid OR solution_id = $1::uuid",
    )
    .bind(post)
    .bind(kind)
    .execute(&mut *transaction)
    .await
    .unwrap();
    for older_write in [
        "DELETE FROM reports
         WHERE comment_id = ANY(ARRAY(SELECT id FROM comments
                                      WHERE problem_id = $1::uuid OR solution_id = $1::uuid))",
        "DELETE FROM comments
         WHERE number = ANY(ARRAY(SELECT number FROM comments
                                  WHERE problem_id = $1::uuid OR solution_id = $1::uuid))",
    ]
    .iter()
    .chain(deletes)
    {
        run(&mut transaction, older_write, post).await;
    }
    if kind == "problem" {
        older_release_records_a_removal(&mut transaction, kind).await;
    }
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_votes_on_comments_removes_a_problem_and_they_go_with_it(pool: PgPool) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;

    let deletes = [
        "DELETE FROM votes WHERE problem_id = $1::uuid",
        "DELETE FROM reports WHERE problem_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE problem_id = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "DELETE FROM solution_addresses_problem WHERE problem_id = $1::uuid",
        "DELETE FROM problem_images WHERE problem_id = $1::uuid RETURNING key",
        "DELETE FROM problem_categories WHERE problem_id = $1::uuid",
        "DELETE FROM problem_tags WHERE problem_id = $1::uuid",
        "DELETE FROM problems WHERE id = $1::uuid",
    ];
    older_release_removes_a_post(&pool, "problem", PROBLEM, &deletes).await;

    assert_eq!(count(&pool, "problems").await, 0);
    assert_eq!(comment_ids(&pool).await, [SOLUTION_COMMENT]);
    assert_eq!(voted_comments(&pool).await, [SOLUTION_COMMENT]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_release_before_votes_on_comments_removes_a_solution_and_they_go_with_it(pool: PgPool) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;

    let deletes = [
        "DELETE FROM solution_votes WHERE solution_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE solution_id = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "DELETE FROM solution_addresses_problem WHERE solution_id = $1::uuid",
        "DELETE FROM reports WHERE solution_id = $1::uuid",
        "DELETE FROM problem_images WHERE solution_id = $1::uuid RETURNING key",
        "DELETE FROM solution_categories WHERE solution_id = $1::uuid",
        "DELETE FROM solution_tags WHERE solution_id = $1::uuid",
        "DELETE FROM solutions WHERE id = $1::uuid",
    ];
    older_release_removes_a_post(&pool, "solution", SOLUTION, &deletes).await;

    assert_eq!(count(&pool, "solutions").await, 0);
    assert_eq!(comment_ids(&pool).await, [COMMENT, REPLY]);
    assert_eq!(voted_comments(&pool).await, [COMMENT, REPLY]);
}

/// Erases the **Member** above as the release before **Votes** on **Comments** does when they leave,
/// running `on_comments` where a leave with the box ticked removes their **Comments**.
async fn older_release_erases_the_member(pool: &PgPool, on_comments: &[&str]) {
    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "SELECT username_folded, avatar_key FROM members WHERE id = $1::uuid FOR UPDATE",
        "DELETE FROM sessions WHERE member_id = $1::uuid",
        "DELETE FROM logins WHERE member_id = $1::uuid",
        "SELECT FROM problems
         WHERE posted_by = $1::uuid
            OR id IN (SELECT problem_id FROM comments WHERE posted_by = $1::uuid)
         ORDER BY number FOR NO KEY UPDATE",
        "SELECT FROM solutions
         WHERE posted_by = $1::uuid
            OR id IN (SELECT solution_id FROM comments WHERE posted_by = $1::uuid)
         ORDER BY number FOR NO KEY UPDATE",
    ]
    .iter()
    .chain(on_comments)
    .chain(&[
        "SELECT FROM comments WHERE posted_by = $1::uuid ORDER BY number FOR UPDATE",
        "UPDATE comments SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_comments SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE solutions SET posted_by = NULL WHERE posted_by = $1::uuid",
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1::uuid",
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "DELETE FROM solution_votes WHERE member_id = $1::uuid",
        "SELECT FROM solution_addresses_problem WHERE said_by = $1::uuid
         ORDER BY solution_id, problem_id FOR UPDATE",
        "UPDATE solution_addresses_problem SET said_by = NULL WHERE said_by = $1::uuid",
        "DELETE FROM address_statements WHERE member_id = $1::uuid",
        "DELETE FROM repository_checks WHERE member_id = $1::uuid",
        "DELETE FROM members WHERE id = $1::uuid",
        "INSERT INTO retired_usernames (username_folded)
         SELECT 'vecina' WHERE $1::uuid IS NOT NULL ON CONFLICT DO NOTHING",
        "INSERT INTO departures (member_id, departed_at, comments_removed)
         VALUES ($1::uuid, now(), false)",
    ]) {
        run(&mut transaction, older_write, MEMBER).await;
    }
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_erased_by_the_release_before_votes_on_comments_leaves_none(pool: PgPool) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;

    older_release_erases_the_member(&pool, &[]).await;

    assert_eq!(count(&pool, "members").await, 0);
    assert_eq!(count(&pool, "comments").await, 3);
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_leave_of_the_release_before_that_removes_their_comments_takes_the_votes_on_them(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;

    let on_comments = [
        "SELECT id FROM comments WHERE posted_by = $1::uuid ORDER BY number FOR UPDATE",
        "INSERT INTO removed_comments
             (number, post_kind, post_number, written_at, removed_at, posted_by)
         SELECT number, CASE WHEN problem_id IS NULL THEN 'solution' ELSE 'problem' END, 1,
                written_at, now(), posted_by
         FROM comments WHERE posted_by = $1::uuid",
        "DELETE FROM reports
         WHERE comment_id IN (SELECT id FROM comments WHERE posted_by = $1::uuid)",
        "DELETE FROM comments WHERE posted_by = $1::uuid",
    ];
    older_release_erases_the_member(&pool, &on_comments).await;

    assert_eq!(count(&pool, "members").await, 0);
    assert_eq!(count(&pool, "comments").await, 0);
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_deletes_the_votes_the_release_before_them_leaves_on_a_placeholder(
    pool: PgPool,
) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;
    let comment = number_of(&pool, COMMENT).await;
    // A Hidden one is no placeholder, and keeps its own.
    older_release_hides(&pool, SOLUTION_COMMENT, &[]).await;

    // It knows the table no more than the first release with Comments, and removes one as that does.
    older_release_removes(&pool, COMMENT, ("problem", 1), None, &[comment], &[]).await;
    assert_eq!(
        voted_comments(&pool).await,
        [COMMENT, REPLY, SOLUTION_COMMENT]
    );

    api::clean_up(&pool, &empty_store(), &block_list_key())
        .await
        .unwrap();

    assert_eq!(count(&pool, "comments").await, 3);
    assert_eq!(voted_comments(&pool).await, [REPLY, SOLUTION_COMMENT]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn no_read_counts_a_vote_the_release_before_them_leaves_on_a_placeholder(pool: PgPool) {
    a_problem_and_a_solution_with_voted_comments(&pool).await;
    let comment = number_of(&pool, COMMENT).await;
    let zoe = logged_in_member(&pool, "Zoe").await;
    let later = with_comment(&pool, &zoe, common::PROBLEM, "Con un voto.").await;
    with_votes_on_comments(&pool, &[&zoe], &[later]).await;

    older_release_removes(&pool, COMMENT, ("problem", 1), None, &[comment], &[]).await;

    assert!(voted_comments(&pool).await.contains(&COMMENT.to_owned()));
    let thread = read(&pool, "/api/v1/problems/1/comments", None).await.body;
    // It would come first, being older, if the one left there counted.
    assert_eq!(thread["comments"][0]["number"], later);
    let mut place = thread["comments"][1].clone();
    // The Reply still in view keeps its own.
    assert_eq!(place["replies"].take()[0]["votes"], 1);
    assert_eq!(
        place,
        json!({ "kind": "removed", "number": comment, "takesReplies": true, "replies": null })
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_votes_on_comments_the_release_before_them_leaves_go_when_the_command_runs_again(
    pool: PgPool,
) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let comment = with_comment(&pool, &jose, common::PROBLEM, "Uno").await;
    with_votes_on_comments(&pool, &[&jose], &[comment]).await;
    block(&pool, &jose, "spam").await;
    let mut transaction = pool.begin().await.unwrap();
    for older_write in [
        "DELETE FROM votes WHERE member_id = $1::uuid",
        "DELETE FROM solution_votes WHERE member_id = $1::uuid",
    ] {
        run(&mut transaction, older_write, &jose.member.id().to_string()).await;
    }
    transaction.commit().await.unwrap();
    assert_eq!(count(&pool, "comment_votes").await, 1);

    let removed = remove_votes_by_username(&pool, &block_list_key(), "jose")
        .await
        .unwrap();

    assert_eq!(removed.on_comments, 1);
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

/// The destinations of a login on the way to commenting (spec #480, "Writing").
const COMMENT_DESTINATIONS: [&str; 6] = [
    "problema-12-comentar",
    "solucion-12-comentar",
    "problema-12-comentario-57",
    "solucion-12-comentario-57",
    "problema-9223372036854775807-comentar",
    "solucion-9223372036854775807-comentario-9223372036854775807",
];

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_may_lead_to_the_form_for_a_comment_and_to_a_comment(pool: PgPool) {
    for destination in COMMENT_DESTINATIONS {
        start_login(&pool, destination).await.unwrap();
    }

    for destination in [
        "comentar",
        "problema-comentar",
        "problema--comentar",
        "problema-0-comentar",
        "problema-012-comentar",
        "problema-12-comentar-",
        "problema-12-comentar-57",
        "problema-12-Comentar",
        "problema-12-comentario",
        "problema-12-comentario-",
        "problema-12-comentario-0",
        "problema-12-comentario-057",
        "problema-12-comentario-abc",
        "problema-12-comentario-57/../x",
        "problema-12-comentario-57-comentar",
        "problema-12-comentarios-57",
        "solucion-para-12-comentar",
        "otro-problema-12-comentario-57",
        "/problemas/12#comentar",
        "/problemas/12/comentarios/57",
    ] {
        assert_eq!(
            broken_rule(start_login(&pool, destination).await).as_deref(),
            Some("login_attempts_destination_is_known"),
            "{destination:?}"
        );
    }
}

// The first release with Comments, before a login could lead to one, on the schema that lets it,
// after a rollback and while the migration runs (ADR 0007, spec #480 "Rollback"). The statements
// are those of that release on `login_attempts`, the one table the migration touches, copied here,
// so none of them changes when the code does.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_starts_a_login_to_every_destination_it_knows(
    pool: PgPool,
) {
    for destination in [
        None,
        Some("publicar"),
        Some("mas-votados"),
        Some("publicar-solucion"),
        Some("problema-12"),
        Some("solucion-12"),
        Some("solucion-para-12"),
        Some("otro-problema-9223372036854775807"),
    ] {
        sqlx::query(
            "INSERT INTO login_attempts
                 (token_hash, address, code_hash, tries_left, code_expires_at, destination)
             VALUES (sha256(convert_to(coalesce($1, ''), 'UTF8')), 'vecina@example.test',
                     sha256('code'), 5, now(), $1)",
        )
        .bind(destination)
        .execute(&pool)
        .await
        .unwrap_or_else(|error| panic!("{destination:?}: {error}"));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_carries_a_login_on_the_way_to_one_to_its_end(
    pool: PgPool,
) {
    // It takes a code it does not know for no destination, so the login lands on the home page;
    // every write it makes on the way must pass the wider check.
    for destination in COMMENT_DESTINATIONS {
        start_login(&pool, destination).await.unwrap();

        let row = sqlx::query(
            "SELECT address, code_hash, tries_left, code_expires_at, hold_expires_at, destination
             FROM login_attempts WHERE token_hash = sha256(convert_to($1, 'UTF8'))",
        )
        .bind(destination)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row.get::<String, _>("address"), "vecina@example.test");
        assert_eq!(row.get::<String, _>("destination"), destination);

        let mut connection = pool.acquire().await.unwrap();
        for older_write in [
            "UPDATE login_attempts SET tries_left = tries_left - 1
             WHERE token_hash = sha256(convert_to($1, 'UTF8')) AND tries_left > 0
             RETURNING tries_left",
            "UPDATE login_attempts SET verified_at = now(), hold_expires_at = now()
             WHERE token_hash = sha256(convert_to($1, 'UTF8')) AND verified_at IS NULL",
            "DELETE FROM login_attempts WHERE token_hash = sha256(convert_to($1, 'UTF8'))
             RETURNING address",
        ] {
            run(&mut connection, older_write, destination).await;
        }
    }

    assert_eq!(count(&pool, "login_attempts").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_first_release_with_comments_deletes_a_login_on_the_way_to_one_whatever_ends_it(
    pool: PgPool,
) {
    insert_member(&pool).await;
    sqlx::query(
        "INSERT INTO logins (member_id, issuer, subject)
         VALUES ($1::uuid, 'email', 'vecina@example.test')",
    )
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();

    for (what_ends_it, older_delete) in [
        (
            "the person becomes a Member",
            "DELETE FROM login_attempts
             WHERE token_hash = sha256(convert_to('problema-12-comentario-57', 'UTF8'))",
        ),
        (
            "the hourly cleanup",
            "DELETE FROM login_attempts WHERE coalesce(hold_expires_at, code_expires_at) <= now()",
        ),
        (
            "the Member leaves the site",
            "DELETE FROM login_attempts
             WHERE address IN (SELECT subject FROM logins
                               WHERE member_id = '019af5a0-6c00-7000-8000-0000000000a1'
                                 AND issuer = 'email')",
        ),
    ] {
        start_login(&pool, "problema-12-comentario-57")
            .await
            .unwrap();

        let deleted = sqlx::query(older_delete).execute(&pool).await.unwrap();

        assert_eq!(deleted.rows_affected(), 1, "{what_ends_it}");
    }
}

// The dev seed's Categories and Tags (spec #311, "Locally" and "Search"; spec #402, "Commands,
// locally, docs").

/// The dev seed, run twice below to show that it is idempotent.
const DEV_SEED: &str = include_str!("../../../seeds/dev.sql");

/// A post, as its kind and its number.
type Post = (String, i64);

/// A post's searched words as stored, and what they are a copy of.
#[derive(sqlx::FromRow)]
struct WordsRow {
    kind: String,
    number: i64,
    stored: String,
    /// The names of its **Categories**, in the list's order.
    names: Vec<String>,
    /// The display forms of its **Tags**, by folded form.
    displays: Vec<String>,
}

/// Every post, as its kind and its number, its searched words as stored, and those words rebuilt
/// here from the tables they mirror: its **Categories'** names in the list's order, then its
/// **Tags'** display forms by folded form, joined by spaces. The order is the tables' own, as
/// `classify` reads it; what this compares is the stored copy against the rows it mirrors.
async fn searched_words(pool: &PgPool) -> Vec<(Post, String, String)> {
    let rows: Vec<WordsRow> = sqlx::query_as(
        "SELECT 'problem' AS kind, p.number, p.classification AS stored,
                ARRAY(SELECT c.name
                      FROM problem_categories AS pc JOIN categories AS c ON c.slug = pc.category_slug
                      WHERE pc.problem_id = p.id ORDER BY c.position) AS names,
                ARRAY(SELECT t.display
                      FROM problem_tags AS pt JOIN tags AS t ON t.id = pt.tag_id
                      WHERE pt.problem_id = p.id ORDER BY t.folded) AS displays
         FROM problems AS p
         UNION ALL
         SELECT 'solution', s.number, s.classification,
                ARRAY(SELECT c.name
                      FROM solution_categories AS sc JOIN categories AS c ON c.slug = sc.category_slug
                      WHERE sc.solution_id = s.id ORDER BY c.position),
                ARRAY(SELECT t.display
                      FROM solution_tags AS st JOIN tags AS t ON t.id = st.tag_id
                      WHERE st.solution_id = s.id ORDER BY t.folded)
         FROM solutions AS s
         ORDER BY 1, 2",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    rows.into_iter()
        .map(|row| {
            let rebuilt = row
                .names
                .into_iter()
                .chain(row.displays)
                .collect::<Vec<_>>()
                .join(" ");
            ((row.kind, row.number), row.stored, rebuilt)
        })
        .collect()
}

/// The posts whose searched words are not what the tables say.
async fn stale_searched_words(pool: &PgPool) -> Vec<Post> {
    searched_words(pool)
        .await
        .into_iter()
        .filter(|(_, stored, rebuilt)| stored != rebuilt)
        .map(|(post, _, _)| post)
        .collect()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_searched_words_of_every_sample_post_are_what_its_categories_and_tags_say(
    pool: PgPool,
) {
    // The column is a copy written beside the rows it mirrors, with no trigger (spec #311,
    // "Search"): a write that forgets it makes search go stale without an error.
    let words = searched_words(&pool).await;
    assert_eq!(words.len(), 26 + 22);
    assert_eq!(
        words
            .iter()
            .filter(|(_, stored, _)| stored.is_empty())
            .map(|(post, _, _)| post.clone())
            .collect::<Vec<_>>(),
        [("problem".to_owned(), 16), ("solution".to_owned(), 12)],
        "only the posts with neither have no searched words: {words:?}"
    );
    assert_eq!(stale_searched_words(&pool).await, [], "{words:?}");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn a_sample_posts_searched_words_changed_by_hand_are_found_stale(pool: PgPool) {
    for (number, words) in [(4, "Seguridad"), (16, "Otro"), (1, "")] {
        sqlx::query("UPDATE problems SET classification = $2 WHERE number = $1")
            .bind(number)
            .bind(words)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE solutions SET classification = 'Otro' WHERE number = 12")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        stale_searched_words(&pool).await,
        [
            ("problem".to_owned(), 1),
            ("problem".to_owned(), 4),
            ("problem".to_owned(), 16),
            ("solution".to_owned(), 12),
        ]
    );
}

/// The guide for maintainers, whose statement that renames a **Category** the test below runs.
const MAINTAINERS_GUIDE: &str = include_str!("../../../../docs/maintainers.md");

/// The SQL the guide gives for renaming a **Category**: the first block after "To rename one".
fn renaming_in_the_guide() -> &'static str {
    let (_, renaming) = MAINTAINERS_GUIDE.split_once("\nTo rename one, ").unwrap();
    let (_, block) = renaming.split_once("```sql\n").unwrap();
    block.split_once("```").unwrap().0
}

/// Every post filed under the **Category** `movilidad`, as its kind and its number.
async fn posts_under_movilidad(pool: &PgPool) -> Vec<Post> {
    sqlx::query_as(
        "SELECT 'problem' AS kind, number
         FROM problems JOIN problem_categories ON problem_id = id
         WHERE category_slug = 'movilidad'
         UNION ALL
         SELECT 'solution', number
         FROM solutions JOIN solution_categories ON solution_id = id
         WHERE category_slug = 'movilidad'
         ORDER BY 1, 2",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn the_guides_renaming_of_a_category_rewrites_the_words_of_the_posts_of_both_kinds_under_it(
    pool: PgPool,
) {
    let under_it = posts_under_movilidad(&pool).await;
    for kind in ["problem", "solution"] {
        assert!(under_it.iter().any(|(of, _)| of == kind), "no {kind}");
    }

    sqlx::raw_sql(renaming_in_the_guide())
        .execute(&pool)
        .await
        .unwrap();

    let renamed: Vec<Post> = searched_words(&pool)
        .await
        .into_iter()
        .filter(|(_, stored, _)| stored.contains("Movilidad, tránsito y transporte"))
        .map(|(post, _, _)| post)
        .collect();
    assert_eq!(renamed, under_it);
    assert_eq!(stale_searched_words(&pool).await, []);
}

/// Each sample **Problem's** number, the slugs of its **Categories** in the list's order and
/// the folded forms of its **Tags**, and whether it is **Hidden**.
async fn filing(pool: &PgPool) -> Vec<(i64, Vec<String>, Vec<String>, bool)> {
    sqlx::query_as(
        "SELECT p.number,
                coalesce((SELECT array_agg(c.slug ORDER BY c.position)
                          FROM problem_categories AS pc
                          JOIN categories AS c ON c.slug = pc.category_slug
                          WHERE pc.problem_id = p.id), '{}'),
                coalesce((SELECT array_agg(t.folded ORDER BY t.folded)
                          FROM problem_tags AS pt JOIN tags AS t ON t.id = pt.tag_id
                          WHERE pt.problem_id = p.id), '{}'),
                p.hidden_at IS NOT NULL
         FROM problems AS p ORDER BY p.number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// Every **Tag's** row, refused form and merge, so that seeding twice can be compared.
async fn tag_rows(pool: &PgPool) -> (Vec<(String, String)>, Vec<String>, Vec<(String, String)>) {
    let tags = sqlx::query_as("SELECT folded, display FROM tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap();
    let refused = sqlx::query_scalar("SELECT folded FROM refused_tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap();
    let merged = sqlx::query_as("SELECT folded, display FROM merged_tags ORDER BY folded")
        .fetch_all(pool)
        .await
        .unwrap();
    (tags, refused, merged)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_dev_seed_shows_every_state_of_categories_and_tags(pool: PgPool) {
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    let once = (filing(&pool).await, tag_rows(&pool).await);
    sqlx::raw_sql(DEV_SEED).execute(&pool).await.unwrap();
    assert_eq!((filing(&pool).await, tag_rows(&pool).await), once);
    let (problems, (tags, refused, merged)) = once;
    let under = |count: usize| {
        problems
            .iter()
            .filter(|(_, slugs, _, _)| slugs.len() == count)
            .count()
    };

    // Most under one or two Categories, one under three, one under "Otro" and one with none,
    // as from before the spec.
    assert_eq!(problems.len(), 26);
    assert!(under(1) + under(2) >= 20, "{problems:?}");
    assert!(under(1) > 1 && under(2) > 1, "{problems:?}");
    assert_eq!(under(3), 1, "{problems:?}");
    assert_eq!(under(0), 1, "{problems:?}");
    assert_eq!(
        problems
            .iter()
            .filter(|(_, slugs, _, _)| slugs.contains(&"otro".to_owned()))
            .map(|(_, slugs, _, _)| slugs.clone())
            .collect::<Vec<_>>(),
        [vec!["otro".to_owned()]]
    );

    // Two Tags shared by several Problems, each by a different number so the hints have an
    // order, and a Problem with six.
    let carriers = |folded: &str| {
        problems
            .iter()
            .filter(|(_, _, carried, _)| carried.iter().any(|tag| tag == folded))
            .collect::<Vec<_>>()
    };
    let mut counts: Vec<usize> = tags
        .iter()
        .map(|(folded, _)| carriers(folded).len())
        .collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    assert!(counts[1] >= 3 && counts[0] > counts[1], "{counts:?}");
    let unused: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM tags
         WHERE id NOT IN (SELECT tag_id FROM problem_tags)
           AND id NOT IN (SELECT tag_id FROM solution_tags)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(unused, 0, "a Tag goes with the last post that carries it");
    assert!(
        problems
            .iter()
            .any(|(_, _, carried, _)| carried.len() == domain::problems::MAX_TAGS),
        "{problems:?}"
    );

    // The Hidden Problem carries a Tag nobody else has.
    let (_, _, hidden_tags, _) = problems.iter().find(|(_, _, _, hidden)| *hidden).unwrap();
    assert!(
        hidden_tags.iter().any(|folded| carriers(folded).len() == 1),
        "{hidden_tags:?}"
    );

    // Each Tag as the `domain` crate cleans and folds what a Member types.
    for (folded, display) in &tags {
        let tag = domain::problems::Tag::new(display).unwrap();
        assert_eq!(
            (tag.folded(), tag.display()),
            (folded.as_str(), display.as_str())
        );
    }

    // One refused Tag and one merged one, carried by no post; the merge's target is a Tag.
    assert_eq!(refused.len(), 1);
    assert_eq!(merged.len(), 1);
    let (merged_away, target) = &merged[0];
    for folded in [&refused[0], merged_away] {
        assert_eq!(domain::problems::Tag::new(folded).unwrap().folded(), folded);
        assert!(tags.iter().all(|(tag, _)| tag != folded), "{folded}");
    }
    assert!(
        tags.iter().any(|(_, display)| display == target),
        "{target}"
    );
}

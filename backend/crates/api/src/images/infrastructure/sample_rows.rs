use domain::images::{IMAGES_PER_PROBLEM_MAX, ImageKey};
use domain::members::AvatarKey;
use sqlx::PgPool;
use uuid::Uuid;

/// The row of a sample **Image** the dev seed adds.
pub struct SampleImageRow<'a> {
    pub key: &'a ImageKey,
    /// The id `dev.sql` gives the **Problem** it is on.
    pub problem_id: Uuid,
    pub description: Option<&'a str>,
    /// The size of its large version, as the cleaner made it.
    pub width: u32,
    pub height: u32,
    /// How long after its **Problem** was posted it was added, which orders a Problem's
    /// **Images**.
    pub minutes_after: i32,
}

/// Adds `image`'s row unless it is there already, or its **Problem** is gone or holds
/// `IMAGES_PER_PROBLEM_MAX` **Images**, the local stack's own included. Answers whether the
/// row is there now.
///
/// Written straight to the table, as `dev.sql` writes its rows: the seed is sample data, not a
/// **Member's** write, so it goes through no use case, sets no edit mark and logs no upload.
pub async fn add_sample_image(pool: &PgPool, image: &SampleImageRow<'_>) -> sqlx::Result<bool> {
    sqlx::query!(
        "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
         SELECT $1, id, $3, $4, $5, created_at + make_interval(mins => $6)
         FROM problems
         WHERE id = $2
           AND (SELECT count(*) FROM problem_images WHERE problem_id = $2) < $7
         ON CONFLICT (key) DO NOTHING",
        image.key.as_str(),
        image.problem_id,
        image.description,
        i64::from(image.width),
        i64::from(image.height),
        image.minutes_after,
        i64::try_from(IMAGES_PER_PROBLEM_MAX).unwrap_or(i64::MAX),
    )
    .execute(pool)
    .await?;
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM problem_images WHERE key = $1 AND problem_id = $2
           ) AS "held!""#,
        image.key.as_str(),
        image.problem_id,
    )
    .fetch_one(pool)
    .await
}

/// Makes `key` the **Avatar** of the **Member** `member_id` unless they have one, as
/// [`add_sample_image`] writes its row. Answers whether it is theirs now.
pub async fn set_sample_avatar(
    pool: &PgPool,
    member_id: Uuid,
    key: &AvatarKey,
) -> sqlx::Result<bool> {
    sqlx::query!(
        "UPDATE members SET avatar_key = $1 WHERE id = $2 AND avatar_key IS NULL",
        key.as_str(),
        member_id,
    )
    .execute(pool)
    .await?;
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM members WHERE id = $2 AND avatar_key = $1
           ) AS "held!""#,
        key.as_str(),
        member_id,
    )
    .fetch_one(pool)
    .await
}

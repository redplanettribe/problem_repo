use domain::members::MemberId;
use domain::solutions::RepositoryAddress;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::read_models::CheckedRepositoryReadModel;

/// What its host answered the **Member** `member_id` about the **Repository** at `address`, in
/// the latest of their checks asked for after `after` that found it public, or `None` when no
/// check of theirs did.
///
/// A renamed **Repository** is found by the path it was asked for by and by the one it has now.
/// Paths are compared without regard to capitals, as the hosts compare them.
pub async fn usable_check(
    pool: &PgPool,
    member_id: MemberId,
    address: &RepositoryAddress,
    after: OffsetDateTime,
) -> Result<Option<CheckedRepositoryReadModel>, sqlx::Error> {
    sqlx::query_as!(
        CheckedRepositoryReadModel,
        r#"SELECT host, path AS "path!", licence FROM repository_checks
           WHERE member_id = $1 AND checked_at > $2 AND host = $3 AND path IS NOT NULL
             AND lower($4) IN (lower(path), lower(asked_path))
           ORDER BY checked_at DESC, id DESC
           LIMIT 1"#,
        member_id.as_uuid(),
        after,
        address.host().domain_name(),
        address.path(),
    )
    .fetch_optional(pool)
    .await
}

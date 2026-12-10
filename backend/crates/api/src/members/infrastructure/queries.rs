use domain::members::MemberId;
use sqlx::PgPool;

use super::EMAIL_ISSUER;

/// The email address the **Member** logs in with.
///
/// # Errors
///
/// `sqlx::Error::RowNotFound` when the **Member** has no email **Login**, which v1 never
/// leaves them without (ADR 0012).
pub async fn login_email(pool: &PgPool, member_id: MemberId) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT subject FROM logins WHERE member_id = $1 AND issuer = $2",
        member_id.as_uuid(),
        EMAIL_ISSUER,
    )
    .fetch_one(pool)
    .await
}

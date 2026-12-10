use domain::members::{LoginAttemptTokenHash, MemberId};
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

/// The address the **Login code** of the attempt keyed by `token_hash` was sent to, or `None`
/// when there is no such attempt.
///
/// # Errors
///
/// The database's refusal.
pub async fn login_attempt_address(
    pool: &PgPool,
    token_hash: LoginAttemptTokenHash,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT address FROM login_attempts WHERE token_hash = $1",
        token_hash.as_bytes().as_slice(),
    )
    .fetch_optional(pool)
    .await
}

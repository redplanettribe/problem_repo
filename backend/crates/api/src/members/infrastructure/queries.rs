use domain::members::{MemberId, Username};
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

/// The **Member** known by `username`, on its folded form, so in whatever capitals and
/// accents it is written (ADR 0013); `None` when it is no Member's.
///
/// # Errors
///
/// The database's failure.
pub async fn member_with_username(
    pool: &PgPool,
    username: &Username,
) -> Result<Option<MemberId>, sqlx::Error> {
    let member_id = sqlx::query_scalar!(
        "SELECT id FROM members WHERE username_folded = $1",
        username.folded(),
    )
    .fetch_optional(pool)
    .await?;
    Ok(member_id.map(MemberId::new))
}

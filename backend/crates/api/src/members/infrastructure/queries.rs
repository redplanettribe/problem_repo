use domain::members::{MemberId, Username};
use sqlx::PgPool;
use time::OffsetDateTime;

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

/// Every departure that still holds the id the **Member** had, with when they left, from the
/// earliest to the latest: the leaves that a restored database backup can undo (ADR 0017).
///
/// # Errors
///
/// The database's failure.
pub async fn departures_that_hold_a_member_id(
    pool: &PgPool,
) -> Result<Vec<(MemberId, OffsetDateTime)>, sqlx::Error> {
    let departures = sqlx::query!(
        r#"SELECT member_id AS "member_id!", departed_at FROM departures
           WHERE member_id IS NOT NULL ORDER BY departed_at, member_id"#,
    )
    .fetch_all(pool)
    .await?;
    Ok(departures
        .into_iter()
        .map(|departure| (MemberId::new(departure.member_id), departure.departed_at))
        .collect())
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

/// The **Member** known by `username`, on its folded form as [`member_with_username`] finds
/// them, with their **Username** as they typed it; `None` when it is no Member's, as once they
/// left the site.
///
/// # Errors
///
/// The database's failure.
pub async fn member_named(
    pool: &PgPool,
    username: &Username,
) -> Result<Option<(MemberId, Username)>, sqlx::Error> {
    let member = sqlx::query!(
        "SELECT id, username FROM members WHERE username_folded = $1",
        username.folded(),
    )
    .fetch_optional(pool)
    .await?;
    Ok(member.map(|member| {
        (
            MemberId::new(member.id),
            Username::from_storage(member.username),
        )
    }))
}

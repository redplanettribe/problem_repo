use domain::members::{AvatarKey, CommentsOnLeaving, MemberId, Username};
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

/// A departure that still holds the id the **Member** had, as the departures list carries it.
pub struct ListedDeparture {
    /// The id the **Member** had.
    pub member_id: MemberId,
    /// When they left.
    pub departed_at: OffsetDateTime,
    /// What they chose for their **Comments**.
    pub comments: CommentsOnLeaving,
}

/// Every departure that still holds the id the **Member** had, from the earliest to
/// the latest: the leaves that a restored database backup can undo (ADR 0017).
///
/// # Errors
///
/// The database's failure.
pub async fn departures_that_hold_a_member_id(
    pool: &PgPool,
) -> Result<Vec<ListedDeparture>, sqlx::Error> {
    let departures = sqlx::query!(
        r#"SELECT member_id AS "member_id!", departed_at, comments_removed FROM departures
           WHERE member_id IS NOT NULL ORDER BY departed_at, member_id"#,
    )
    .fetch_all(pool)
    .await?;
    Ok(departures
        .into_iter()
        .map(|departure| ListedDeparture {
            member_id: MemberId::new(departure.member_id),
            departed_at: departure.departed_at,
            comments: CommentsOnLeaving::removed_if(departure.comments_removed),
        })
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
    Ok(member_named(pool, username).await?.map(|member| member.id))
}

/// A **Member** as their **Public page** shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedMember {
    /// Their internal identity, which their posts are posted by.
    pub id: MemberId,
    /// Their **Username** as they typed it.
    pub username: Username,
    /// The key of their **Avatar**, or `None` when they have none.
    pub avatar: Option<AvatarKey>,
}

/// The **Member** known by `username`, on its folded form as [`member_with_username`] finds
/// them, with their **Username** as they typed it and their **Avatar**; `None` when it is no
/// Member's, as once they left the site.
///
/// # Errors
///
/// The database's failure.
pub async fn member_named(
    pool: &PgPool,
    username: &Username,
) -> Result<Option<NamedMember>, sqlx::Error> {
    let member = sqlx::query!(
        "SELECT id, username, avatar_key FROM members WHERE username_folded = $1",
        username.folded(),
    )
    .fetch_optional(pool)
    .await?;
    Ok(member.map(|member| NamedMember {
        id: MemberId::new(member.id),
        username: Username::from_storage(member.username),
        avatar: member.avatar_key.as_deref().and_then(AvatarKey::parse),
    }))
}

/// The key of the **Avatar** of the **Member** `member_id`, or `None` when they have none.
///
/// # Errors
///
/// The database's failure.
pub async fn avatar_of(
    pool: &PgPool,
    member_id: MemberId,
) -> Result<Option<AvatarKey>, sqlx::Error> {
    let key = sqlx::query_scalar!(
        "SELECT avatar_key FROM members WHERE id = $1",
        member_id.as_uuid(),
    )
    .fetch_optional(pool)
    .await?
    .flatten();
    Ok(key.as_deref().and_then(AvatarKey::parse))
}

/// Whether a **Member** holds the **Avatar** keyed `key`: an **Avatar** has no hidden state, so
/// whoever asks sees it while its **Member** holds it, and nobody once they removed or changed
/// it, or left the site.
///
/// # Errors
///
/// The database's failure.
pub async fn avatar_is_held(pool: &PgPool, key: &AvatarKey) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM members WHERE avatar_key = $1) AS "held!""#,
        key.as_str(),
    )
    .fetch_one(pool)
    .await
}

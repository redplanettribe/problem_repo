use domain::members::MemberId;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::EMAIL_ISSUER;

/// Erases the **Member** `member_id`, who leaves the site at `departed_at`, and answers
/// whether there was such a Member (ADR 0017).
///
/// Every row that names the Member or the address of their email **Login** is deleted, the
/// folded form of their **Username** joins the retired ones and the departure is recorded.
/// It takes a connection so that the caller makes all of it one transaction, as
/// `PgMemberRepository::erase` does.
///
/// # Errors
///
/// The database's refusal; the caller's transaction must then be rolled back.
pub async fn erase_member(
    connection: &mut PgConnection,
    member_id: MemberId,
    departed_at: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let id = member_id.as_uuid();
    // The lock makes a session or a Login that is being stored for the Member at this moment
    // wait and then be refused by its reference, so none is left behind, and it makes a second
    // leave of the same Member find nobody.
    let username_folded = sqlx::query_scalar!(
        "SELECT username_folded FROM members WHERE id = $1 FOR UPDATE",
        id,
    )
    .fetch_optional(&mut *connection)
    .await?;
    let Some(username_folded) = username_folded else {
        return Ok(false);
    };
    delete_what_is_kept_for_the_address(connection, member_id).await?;
    sqlx::query!("DELETE FROM sessions WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM logins WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM members WHERE id = $1", id)
        .execute(&mut *connection)
        .await?;
    // The name cannot be retired already while a Member holds it; should it ever be, leaving
    // must still work.
    sqlx::query!(
        "INSERT INTO retired_usernames (username_folded) VALUES ($1) ON CONFLICT DO NOTHING",
        username_folded,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO departures (member_id, departed_at) VALUES ($1, $2)",
        id,
        departed_at,
    )
    .execute(&mut *connection)
    .await?;
    Ok(true)
}

/// Deletes every login attempt, **Pending login** and record of a sent **Login code** for
/// the address the **Member** logs in with. It reads the address from their **Login**, so it
/// runs before that is deleted.
async fn delete_what_is_kept_for_the_address(
    connection: &mut PgConnection,
    member_id: MemberId,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM login_attempts
         WHERE address IN (SELECT subject FROM logins WHERE member_id = $1 AND issuer = $2)",
        member_id.as_uuid(),
        EMAIL_ISSUER,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM sent_login_codes
         WHERE address IN (SELECT subject FROM logins WHERE member_id = $1 AND issuer = $2)",
        member_id.as_uuid(),
        EMAIL_ISSUER,
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

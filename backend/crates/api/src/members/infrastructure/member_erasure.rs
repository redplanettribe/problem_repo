use domain::members::MemberId;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::EMAIL_ISSUER;
use super::block_list::{BlockListKey, list_blocks_of};

/// Erases the **Member** `member_id`, who leaves the site at `departed_at`, and answers
/// whether there was such a Member (ADR 0017).
///
/// Every row that names the Member or the address of their email **Login** is deleted, each
/// **Problem** they posted is kept as **posted by** nobody, the folded form of their
/// **Username** joins the retired ones and the departure is recorded.
/// Each Login **Blocked** at `departed_at` joins the block list, hashed under `key`
/// (ADR 0020).
/// It takes a connection so that the caller makes all of it one transaction, as
/// `PgMemberRepository::erase` does.
///
/// # Errors
///
/// The database's refusal; the caller's transaction must then be rolled back.
pub async fn erase_member(
    connection: &mut PgConnection,
    key: &BlockListKey,
    member_id: MemberId,
    departed_at: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    if !erase_what_is_kept_of(connection, key, member_id, departed_at).await? {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO departures (member_id, departed_at) VALUES ($1, $2)",
        member_id.as_uuid(),
        departed_at,
    )
    .execute(&mut *connection)
    .await?;
    Ok(true)
}

/// Erases again the **Member** `member_id`, who left the site at `departed_at` and whom a
/// restored database backup brought back, and answers whether they were back (ADR 0017).
///
/// It erases, retires and lists what [`erase_member`] does, so a Login the backup holds as
/// **Blocked** is listed again with the block the backup held. The departure is recorded unless one is
/// already kept for that id, and whether or not the Member was back: the backup holds no
/// record of a leave made after it was taken. So a second run changes nothing. It takes a
/// connection so that the caller makes all of it one transaction.
///
/// # Errors
///
/// The database's refusal; the caller's transaction must then be rolled back.
pub async fn erase_member_again(
    connection: &mut PgConnection,
    key: &BlockListKey,
    member_id: MemberId,
    departed_at: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let erased = erase_what_is_kept_of(connection, key, member_id, departed_at).await?;
    sqlx::query!(
        "INSERT INTO departures (member_id, departed_at)
         SELECT $1, $2 WHERE NOT EXISTS (SELECT FROM departures WHERE member_id = $1)",
        member_id.as_uuid(),
        departed_at,
    )
    .execute(&mut *connection)
    .await?;
    Ok(erased)
}

/// Deletes every row that names the **Member** `member_id` or the address of their email
/// **Login**, keeps each **Problem** they posted, and the record of each **Removed** one, as
/// posted by nobody, lists each Login **Blocked** at `departed_at` and retires the folded form
/// of their **Username**. Answers whether there was such a Member; when there was none,
/// nothing changes.
async fn erase_what_is_kept_of(
    connection: &mut PgConnection,
    key: &BlockListKey,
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
    // Read from the Logins, so before they are deleted.
    list_blocks_of(connection, key, member_id, departed_at).await?;
    delete_what_is_kept_for_the_address(connection, member_id).await?;
    sqlx::query!("DELETE FROM sessions WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM logins WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    // What a Member posted belongs to the community and stays, posted by nobody (ADR 0017).
    // Done here, as for every other reference to a Member; the reference's ON DELETE SET NULL
    // is for an older release after a rollback, which does not know `posted_by`.
    sqlx::query!(
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1",
        id
    )
    .execute(&mut *connection)
    .await?;
    // The record of a Removed post forgets its poster too, so it no longer counts toward
    // anyone's caps and names nobody (ADR 0022). The reference's ON DELETE SET NULL is, again,
    // for an older release, which does not know `removed_posts`.
    sqlx::query!(
        "UPDATE removed_posts SET posted_by = NULL WHERE posted_by = $1",
        id
    )
    .execute(&mut *connection)
    .await?;
    // A Member's Votes go with them, so the counts drop at once (ADR 0017). Done here, as for
    // every other reference to a Member; the reference's ON DELETE CASCADE is for an older
    // release after a rollback, which does not know `votes`.
    sqlx::query!("DELETE FROM votes WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM members WHERE id = $1", id)
        .execute(&mut *connection)
        .await?;
    // The name cannot be retired already while a Member holds it, unless a restored backup
    // brought the Member back; leaving must work either way.
    sqlx::query!(
        "INSERT INTO retired_usernames (username_folded) VALUES ($1) ON CONFLICT DO NOTHING",
        username_folded,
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

use domain::members::application::ErasedMember;
use domain::members::{AvatarKey, CommentsOnLeaving, MemberId};
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::EMAIL_ISSUER;
use super::block_list::{BlockListKey, list_blocks_of};
use crate::comments;

/// Erases the **Member** `member_id`, who leaves the site at `departed_at`, and answers what
/// was erased if there was such a Member (ADR 0017).
///
/// Every row that is about the Member or the address of their email **Login** is deleted, each
/// **Problem**, each **Solution** and each **Comment** they posted is kept as **posted by** nobody,
/// what they said a Solution **addresses** is kept as said by nobody, their **Avatar's** key goes
/// with their row, the folded form of their **Username** joins the retired ones and the departure
/// is recorded. When `comments` says so, each Comment is **Removed** instead. Each Login
/// **Blocked** at `departed_at` joins the block list, hashed under `key` (ADR 0020). It takes a connection so that the caller makes all of it one transaction, as
/// `PgMemberRepository::erase` does.
///
/// # Errors
///
/// The database's refusal; the caller's transaction must then be rolled back.
pub async fn erase_member(
    connection: &mut PgConnection,
    key: &BlockListKey,
    member_id: MemberId,
    comments: CommentsOnLeaving,
    departed_at: OffsetDateTime,
) -> Result<Option<ErasedMember>, sqlx::Error> {
    let Some(erased) =
        erase_what_is_kept_of(connection, key, member_id, comments, departed_at).await?
    else {
        return Ok(None);
    };
    sqlx::query!(
        "INSERT INTO departures (member_id, departed_at, comments_removed) VALUES ($1, $2, $3)",
        member_id.as_uuid(),
        departed_at,
        comments.are_removed(),
    )
    .execute(&mut *connection)
    .await?;
    Ok(Some(erased))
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
    comments: CommentsOnLeaving,
    departed_at: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    // The Avatar's object, if the backup held one, is left to the hourly cleanup, as the
    // objects of a removal applied again are.
    let erased = erase_what_is_kept_of(connection, key, member_id, comments, departed_at)
        .await?
        .is_some();
    sqlx::query!(
        "INSERT INTO departures (member_id, departed_at, comments_removed)
         SELECT $1, $2, $3 WHERE NOT EXISTS (SELECT FROM departures WHERE member_id = $1)",
        member_id.as_uuid(),
        departed_at,
        comments.are_removed(),
    )
    .execute(&mut *connection)
    .await?;
    Ok(erased)
}

/// Deletes every row that is about the **Member** `member_id` or the address of their email
/// **Login**, keeps each **Problem**, each **Solution** and each **Comment** they posted, and the
/// record of each **Removed** one, as posted by nobody, and what they said a Solution **addresses**
/// as said by nobody, lists each Login **Blocked** at `departed_at` and retires the folded form of
/// their **Username**. Answers what was erased, with the key of their **Avatar**, if there was such
/// a Member; when there was none, nothing changes. When `comments` says so, their Comments are
/// **Removed** at `departed_at` instead.
async fn erase_what_is_kept_of(
    connection: &mut PgConnection,
    key: &BlockListKey,
    member_id: MemberId,
    comments: CommentsOnLeaving,
    departed_at: OffsetDateTime,
) -> Result<Option<ErasedMember>, sqlx::Error> {
    let id = member_id.as_uuid();
    // The lock makes a session or a Login that is being stored for the Member at this moment
    // wait and then be refused by its reference, so none is left behind, and it makes a second
    // leave of the same Member find nobody. A change of Avatar waits for it too, so the key
    // read here is the last one.
    let member = sqlx::query!(
        "SELECT username_folded, avatar_key FROM members WHERE id = $1 FOR UPDATE",
        id,
    )
    .fetch_optional(&mut *connection)
    .await?;
    let Some(member) = member else {
        return Ok(None);
    };
    let username_folded = member.username_folded;
    let erased = ErasedMember {
        avatar: member.avatar_key.as_deref().and_then(AvatarKey::parse),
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
    // The Member, the Posts, then the Comments: the order of every write on Comments (spec #480).
    comments::lock_posts_of(connection, member_id).await?;
    if comments.are_removed() {
        comments::erase_comments_of(connection, member_id, departed_at).await?;
    }
    leave_what_they_posted_by_nobody(connection, member_id).await?;
    delete_their_votes(connection, member_id).await?;
    // After the Votes, the order in which the removal of a Problem or of a Solution locks the
    // two, so that a removal and a leave at once never deadlock over them.
    clear_who_made_their_statements(connection, member_id).await?;
    sqlx::query!("DELETE FROM address_statements WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM repository_checks WHERE member_id = $1", id)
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
    Ok(Some(erased))
}

/// Keeps every **Comment**, **Problem** and **Solution** the **Member** posted, and the record of
/// each **Removed** one, as posted by nobody. The caller holds the locks on the Member and on
/// the **Posts**.
async fn leave_what_they_posted_by_nobody(
    connection: &mut PgConnection,
    member_id: MemberId,
) -> Result<(), sqlx::Error> {
    let id = member_id.as_uuid();
    comments::forget_who_commented(connection, member_id).await?;
    // What a Member posted belongs to the community and stays, posted by nobody (ADR 0017).
    // Done here, as for every other reference to a Member; the reference's ON DELETE SET NULL
    // is for an older release after a rollback, which does not know `posted_by`.
    sqlx::query!(
        "UPDATE problems SET posted_by = NULL WHERE posted_by = $1",
        id
    )
    .execute(&mut *connection)
    .await?;
    // The Problems before the Solutions, as every write that locks both takes them.
    sqlx::query!(
        "UPDATE solutions SET posted_by = NULL WHERE posted_by = $1",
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
    Ok(())
}

/// Deletes the **Votes** of the **Member** `member_id`, on **Comments**, on **Problems** and on
/// **Solutions**, so the counts drop at once (ADR 0017). Done here, as for every other reference to
/// a Member; the references' ON DELETE CASCADE is for an older release after a rollback, which does
/// not know `votes`, `solution_votes` or `comment_votes`.
async fn delete_their_votes(
    connection: &mut PgConnection,
    member_id: MemberId,
) -> Result<(), sqlx::Error> {
    let id = member_id.as_uuid();
    // Before those on the Posts, the order in which the removal of a Post takes them.
    comments::delete_votes_cast_by(connection, member_id).await?;
    sqlx::query!("DELETE FROM votes WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM solution_votes WHERE member_id = $1", id)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

/// Keeps every statement the **Member** made that a **Solution** **addresses** a **Problem**, as
/// said by nobody, so no Member may undo it.
async fn clear_who_made_their_statements(
    connection: &mut PgConnection,
    member_id: MemberId,
) -> Result<(), sqlx::Error> {
    let id = member_id.as_uuid();
    // In the order of their key, as the removal of a Solution or of a Problem locks the
    // statements it deletes, so that one under way is waited for and never deadlocks with this.
    sqlx::query!(
        "SELECT FROM solution_addresses_problem WHERE said_by = $1
         ORDER BY solution_id, problem_id FOR UPDATE",
        id,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE solution_addresses_problem SET said_by = NULL WHERE said_by = $1",
        id,
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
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

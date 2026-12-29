use domain::members::application::{
    AvatarReplaced, AvatarRepository, ErasedMember, HiddenWithBlock, MemberCreation,
    MemberRepository, NotSet, RepositoryError,
};
use domain::members::{
    AvatarKey, Block, CommentsOnLeaving, EmailAddress, LoginAttemptTokenHash, Member, MemberId,
    Session, Username,
};
use domain::problems::{CapsInForce, Hiding};
use domain::reports::ReportReason;
use sqlx::{PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;

use super::block_list::{BlockListKey, delete_lapsed_entries, take_listed_block};
use super::member_erasure::{erase_member, erase_member_again};
use super::member_store::insert_member;
use super::session_repository::insert_session;
use super::{EMAIL_ISSUER, failed};
use crate::comments::{hide_comments_of, lock_member, lock_posts_of};
use crate::images::{UploadKind, judge_upload, log_upload};

/// The constraints that refuse a new **Member**: a **Username** whose folded form is a
/// Member's (ADR 0013), and an address that already is a Member's **Login** (ADR 0012).
const REFUSALS: [&str; 2] = ["members_username_folded_key", "logins_pkey"];

/// The **Members** and their **Logins** in Postgres (ADR 0012), with the block a Login may
/// carry and the block list of those who left while **Blocked** (ADR 0020), and the record of
/// the Members who left (ADR 0017).
pub struct PgMemberRepository<'a> {
    pool: &'a PgPool,
    /// What a Login is hashed under on the block list.
    block_list_key: &'a BlockListKey,
}

impl<'a> PgMemberRepository<'a> {
    /// The repository over `pool`, which lists a departed **Blocked** **Login** under
    /// `block_list_key`.
    #[must_use]
    pub const fn new(pool: &'a PgPool, block_list_key: &'a BlockListKey) -> Self {
        Self {
            pool,
            block_list_key,
        }
    }
}

impl MemberRepository for PgMemberRepository<'_> {
    async fn find_by_email_login(
        &self,
        address: &EmailAddress,
    ) -> Result<Option<MemberId>, RepositoryError> {
        let member_id = sqlx::query_scalar!(
            "SELECT member_id FROM logins WHERE issuer = $1 AND subject = $2",
            EMAIL_ISSUER,
            address.as_str(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read the Login"))?;
        Ok(member_id.map(MemberId::new))
    }

    async fn create(
        &self,
        member: &Member,
        address: &EmailAddress,
        session: &Session,
        pending_login: LoginAttemptTokenHash,
    ) -> Result<MemberCreation, RepositoryError> {
        let create = async {
            let mut transaction = self.pool.begin().await?;
            match insert_member(&mut transaction, member, address.as_str()).await {
                // Dropping the transaction rolls back whichever of the two rows was written.
                Err(error) if is_refusal(&error) => return Ok(MemberCreation::Refused),
                inserted => inserted?,
            }
            // Asked once the Member is stored, not before: a Member who is leaving with this
            // name at this moment makes the insert wait for their transaction, and only a
            // read made after it sees the name they retired.
            if is_retired(&mut transaction, member.username()).await? {
                return Ok(MemberCreation::Refused);
            }
            carry_over_listed_block(&mut transaction, self.block_list_key, member, address).await?;
            insert_session(&mut *transaction, session).await?;
            if !delete_attempt(&mut transaction, pending_login).await? {
                // "Cancelar" or the cleanup got there first; dropping the transaction keeps
                // the site's word that nothing is stored.
                return Ok(MemberCreation::NoPendingLogin);
            }
            transaction.commit().await?;
            Ok(MemberCreation::Created)
        };
        create.await.map_err(failed("create the Member"))
    }

    async fn record_consent(
        &self,
        member_id: MemberId,
        consent_version: u32,
        consented_at: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE members SET consent_version = $2, consented_at = $3 WHERE id = $1",
            member_id.as_uuid(),
            i64::from(consent_version),
            consented_at,
        )
        .execute(self.pool)
        .await
        .map_err(failed("record the Member's consent"))?;
        Ok(())
    }

    async fn erase(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Result<Option<ErasedMember>, RepositoryError> {
        let erase = async {
            let mut transaction = self.pool.begin().await?;
            let erased = erase_member(
                &mut transaction,
                self.block_list_key,
                member_id,
                comments,
                departed_at,
            )
            .await?;
            transaction.commit().await?;
            Ok(erased)
        };
        erase.await.map_err(failed("erase the Member"))
    }

    async fn erase_again(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        let erase = async {
            let mut transaction = self.pool.begin().await?;
            let erased = erase_member_again(
                &mut transaction,
                self.block_list_key,
                member_id,
                comments,
                departed_at,
            )
            .await?;
            transaction.commit().await?;
            Ok(erased)
        };
        erase.await.map_err(failed("erase the Member again"))
    }

    async fn clear_departed_member_ids(
        &self,
        departed_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE departures SET member_id = NULL
             WHERE member_id IS NOT NULL AND departed_at <= $1",
            departed_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("clear the Member ids of the old departures"))?;
        Ok(())
    }

    async fn delete_departures(
        &self,
        departed_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM departures WHERE departed_at <= $1",
            departed_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("delete the old departures"))?;
        Ok(())
    }

    async fn block(&self, member_id: MemberId, block: &Block) -> Result<bool, RepositoryError> {
        block_logins(self.pool, member_id, block)
            .await
            .map_err(failed("block the Member's Logins"))
    }

    async fn block_hiding_posts(
        &self,
        member_id: MemberId,
        block: &Block,
        hiding: &Hiding,
    ) -> Result<Option<HiddenWithBlock>, RepositoryError> {
        let block_and_hide = async {
            let mut transaction = self.pool.begin().await?;
            // The Member, the Posts, then the Comments: the order of every write on Comments
            // (spec #480). A Comment they are storing now is waited for and hidden with the rest,
            // and so is a leave, which then leaves nobody to block.
            if !lock_member(&mut transaction, member_id).await?
                || !block_logins(&mut *transaction, member_id, block).await?
            {
                return Ok(None);
            }
            let hidden = hide_what_they_posted(&mut transaction, member_id, hiding).await?;
            transaction.commit().await?;
            Ok(Some(hidden))
        };
        block_and_hide
            .await
            .map_err(failed("block the Member and hide what they posted"))
    }

    async fn unblock(&self, member_id: MemberId) -> Result<bool, RepositoryError> {
        let unblocked = sqlx::query!(
            "UPDATE logins SET blocked_until = NULL, blocked_reason = NULL
             WHERE member_id = $1 AND blocked_until IS NOT NULL",
            member_id.as_uuid(),
        )
        .execute(self.pool)
        .await
        .map_err(failed("unblock the Member's Logins"))?;
        Ok(unblocked.rows_affected() > 0)
    }

    async fn blocks(&self, member_id: MemberId) -> Result<Vec<Block>, RepositoryError> {
        let rows = sqlx::query!(
            r#"SELECT blocked_until AS "blocked_until!", blocked_reason AS "blocked_reason!"
               FROM logins WHERE member_id = $1 AND blocked_until IS NOT NULL"#,
            member_id.as_uuid(),
        )
        .fetch_all(self.pool)
        .await
        .map_err(failed("read the blocks of the Member's Logins"))?;
        rows.into_iter()
            .map(|row| {
                // The schema holds a reason on every Blocked Login, and only one of the four.
                let reason = ReportReason::from_name(&row.blocked_reason).ok_or_else(|| {
                    tracing::error!(%member_id, "a Blocked Login has no reason the site knows");
                    RepositoryError
                })?;
                Ok(Block::from_storage(reason, row.blocked_until))
            })
            .collect()
    }

    async fn lift_blocks(&self, until_at_or_before: OffsetDateTime) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE logins SET blocked_until = NULL, blocked_reason = NULL
             WHERE blocked_until <= $1",
            until_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("lift the lapsed blocks"))?;
        Ok(())
    }

    async fn unlist_block(&self, address: &EmailAddress) -> Result<bool, RepositoryError> {
        let unlisted = take_listed_block(self.pool, self.block_list_key, address)
            .await
            .map_err(failed("take the Login off the block list"))?;
        Ok(unlisted.is_some())
    }

    async fn delete_listed_blocks(
        &self,
        until_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        delete_lapsed_entries(self.pool, until_at_or_before)
            .await
            .map_err(failed("delete the lapsed entries of the block list"))
    }
}

impl AvatarRepository for PgMemberRepository<'_> {
    async fn set_avatar(
        &self,
        member_id: MemberId,
        key: &AvatarKey,
        set_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<AvatarReplaced, NotSet>, RepositoryError> {
        let set = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their uploads, Avatars and Images alike, so
            // two changes at once cannot step over their cap nor both keep the old key to
            // delete; a Member leaving waits too, and then finds the new key to delete.
            let previous = sqlx::query_scalar!(
                "SELECT avatar_key FROM members WHERE id = $1 FOR UPDATE",
                member_id.as_uuid(),
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(previous) = previous else {
                return Ok(Err(NotSet::NoMember));
            };
            let judged =
                judge_upload(&mut transaction, UploadKind::Avatar, member_id, caps).await?;
            let fills_site_cap = match judged {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(Err(NotSet::CapReached(reached))),
            };
            sqlx::query!(
                "UPDATE members SET avatar_key = $2 WHERE id = $1",
                member_id.as_uuid(),
                key.as_str(),
            )
            .execute(&mut *transaction)
            .await?;
            log_upload(&mut transaction, UploadKind::Avatar, member_id, set_at).await?;
            transaction.commit().await?;
            Ok(Ok(AvatarReplaced {
                previous: previous.as_deref().and_then(AvatarKey::parse),
                fills_site_cap,
            }))
        };
        set.await.map_err(failed("set the Avatar"))
    }

    async fn remove_avatar(
        &self,
        member_id: MemberId,
    ) -> Result<Option<AvatarKey>, RepositoryError> {
        // RETURNING names the row as updated, so the key cleared is read from the row as it
        // was, locked until the statement ends.
        let removed = sqlx::query_scalar!(
            r#"UPDATE members SET avatar_key = NULL
               FROM (SELECT id, avatar_key FROM members WHERE id = $1 FOR UPDATE) AS before
               WHERE members.id = before.id AND before.avatar_key IS NOT NULL
               RETURNING before.avatar_key AS "avatar_key!""#,
            member_id.as_uuid(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("remove the Avatar"))?;
        Ok(removed.as_deref().and_then(AvatarKey::parse))
    }
}

/// Records `block` on every **Login** of the **Member** `member_id`, and answers whether they
/// have one.
async fn block_logins(
    executor: impl PgExecutor<'_>,
    member_id: MemberId,
    block: &Block,
) -> Result<bool, sqlx::Error> {
    let blocked = sqlx::query!(
        "UPDATE logins SET blocked_until = $2, blocked_reason = $3 WHERE member_id = $1",
        member_id.as_uuid(),
        block.until(),
        block.reason().name(),
    )
    .execute(executor)
    .await?;
    Ok(blocked.rows_affected() > 0)
}

/// Records `hiding` on every **Problem**, every **Solution** and every **Comment** the **Member**
/// `member_id` posted that is not **Hidden** yet, and answers how many of each. The caller holds
/// the lock on the Member.
///
/// It writes `problems` and `solutions` directly, as erasing a Member does, so that the block and
/// the hides are one transaction (spec #202); the Comments are the Comments feature's to write.
/// The Posts are locked before any Comment, the Problems first.
async fn hide_what_they_posted(
    connection: &mut PgConnection,
    member_id: MemberId,
    hiding: &Hiding,
) -> Result<HiddenWithBlock, sqlx::Error> {
    lock_posts_of(connection, member_id).await?;
    let problems = sqlx::query!(
        "UPDATE problems SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
         WHERE posted_by = $1 AND hidden_at IS NULL",
        member_id.as_uuid(),
        hiding.hidden_at(),
        hiding.reason().name(),
        hiding.note(),
    )
    .execute(&mut *connection)
    .await?;
    let solutions = sqlx::query!(
        "UPDATE solutions SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
         WHERE posted_by = $1 AND hidden_at IS NULL",
        member_id.as_uuid(),
        hiding.hidden_at(),
        hiding.reason().name(),
        hiding.note(),
    )
    .execute(&mut *connection)
    .await?;
    let comments = hide_comments_of(connection, member_id, hiding).await?;
    Ok(HiddenWithBlock {
        problems: problems.rows_affected(),
        solutions: solutions.rows_affected(),
        comments,
    })
}

/// Takes the email **Login** `address` of the new **Member** off the block list, and when its
/// block has not lapsed by the moment they consented, records it on their Login, so that
/// leaving was no way around it (ADR 0020). A block lives in one place at a time: on the list
/// or on the Login.
async fn carry_over_listed_block(
    connection: &mut PgConnection,
    key: &BlockListKey,
    member: &Member,
    address: &EmailAddress,
) -> Result<(), sqlx::Error> {
    let Some(block) = take_listed_block(&mut *connection, key, address).await? else {
        return Ok(());
    };
    if !block.is_in_force_at(member.consented_at()) {
        return Ok(());
    }
    sqlx::query!(
        "UPDATE logins SET blocked_until = $3, blocked_reason = $4
         WHERE issuer = $1 AND subject = $2",
        EMAIL_ISSUER,
        address.as_str(),
        block.until(),
        block.reason().name(),
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Whether `username` was that of a **Member** who left the site, which nobody may take
/// again (ADR 0017).
async fn is_retired(
    connection: &mut PgConnection,
    username: &Username,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT FROM retired_usernames WHERE username_folded = $1
           ) AS "is_retired!""#,
        username.folded(),
    )
    .fetch_one(connection)
    .await
}

/// Whether the database refused the **Member** because the **Username** or the **Login** is
/// taken, and not because it failed.
fn is_refusal(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .is_some_and(|constraint| REFUSALS.contains(&constraint))
}

/// Deletes the attempt keyed by `token_hash` and answers whether it was still there.
async fn delete_attempt(
    connection: &mut PgConnection,
    token_hash: LoginAttemptTokenHash,
) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query!(
        "DELETE FROM login_attempts WHERE token_hash = $1",
        token_hash.as_bytes().as_slice(),
    )
    .execute(connection)
    .await?;
    Ok(deleted.rows_affected() == 1)
}

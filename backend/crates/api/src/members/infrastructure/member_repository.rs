use domain::members::application::{MemberCreation, MemberRepository, RepositoryError};
use domain::members::{EmailAddress, LoginAttemptTokenHash, Member, MemberId, Session, Username};
use sqlx::{PgConnection, PgPool};

use super::member_store::insert_member;
use super::session_repository::insert_session;
use super::{EMAIL_ISSUER, failed};

/// The constraints that refuse a new **Member**: a **Username** whose folded form is a
/// Member's (ADR 0013), and an address that already is a Member's **Login** (ADR 0012).
const REFUSALS: [&str; 2] = ["members_username_folded_key", "logins_pkey"];

/// The **Members** and their **Logins** in Postgres (ADR 0012).
pub struct PgMemberRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgMemberRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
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
            if is_retired(&mut transaction, member.username()).await? {
                return Ok(MemberCreation::Refused);
            }
            match insert_member(&mut transaction, member, address.as_str()).await {
                // Dropping the transaction rolls back whichever of the two rows was written.
                Err(error) if is_refusal(&error) => return Ok(MemberCreation::Refused),
                inserted => inserted?,
            }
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

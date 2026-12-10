use domain::members::application::{LoginAttemptRepository, RepositoryError, SendsCounted};
use domain::members::{EmailAddress, LoginAttempt, LoginAttemptTokenHash};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::failed;

/// The login attempts and the record of sent **Login codes** in Postgres (ADR 0012, ADR 0015).
pub struct PgLoginAttemptRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgLoginAttemptRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl LoginAttemptRepository for PgLoginAttemptRepository<'_> {
    async fn nth_latest_send(
        &self,
        counted: SendsCounted<'_>,
        after: OffsetDateTime,
        nth: u32,
    ) -> Result<Option<OffsetDateTime>, RepositoryError> {
        let Some(skipped) = nth.checked_sub(1).map(i64::from) else {
            return Ok(None);
        };
        // One query per kind of cap, each served by its own index.
        let sent_at = match counted {
            SendsCounted::ToAddress(address) => {
                sqlx::query_scalar!(
                    "SELECT sent_at FROM sent_login_codes
                     WHERE address = $1 AND sent_at > $2
                     ORDER BY sent_at DESC OFFSET $3 LIMIT 1",
                    address.as_str(),
                    after,
                    skipped,
                )
                .fetch_optional(self.pool)
                .await
            }
            SendsCounted::FromClient(client) => {
                sqlx::query_scalar!(
                    "SELECT sent_at FROM sent_login_codes
                     WHERE client = $1 AND sent_at > $2
                     ORDER BY sent_at DESC OFFSET $3 LIMIT 1",
                    client,
                    after,
                    skipped,
                )
                .fetch_optional(self.pool)
                .await
            }
            SendsCounted::AcrossTheSite => {
                sqlx::query_scalar!(
                    "SELECT sent_at FROM sent_login_codes
                     WHERE sent_at > $1
                     ORDER BY sent_at DESC OFFSET $2 LIMIT 1",
                    after,
                    skipped,
                )
                .fetch_optional(self.pool)
                .await
            }
        };
        sent_at.map_err(failed("count the Login codes sent"))
    }

    async fn start(
        &self,
        attempt: &LoginAttempt,
        client: &str,
        sent_at: OffsetDateTime,
        voided: Option<LoginAttemptTokenHash>,
    ) -> Result<Option<EmailAddress>, RepositoryError> {
        let start = async {
            let mut transaction = self.pool.begin().await?;
            let voided_address = match voided {
                Some(token_hash) => delete_attempt(&mut transaction, token_hash).await?,
                None => None,
            };
            insert_attempt(&mut transaction, attempt).await?;
            record_send(&mut transaction, attempt.address(), client, sent_at).await?;
            transaction.commit().await?;
            Ok(voided_address)
        };
        start.await.map_err(failed("start the login attempt"))
    }

    async fn delete_sends(&self, sent_at_or_before: OffsetDateTime) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM sent_login_codes WHERE sent_at <= $1",
            sent_at_or_before,
        )
        .execute(self.pool)
        .await
        .map(|_| ())
        .map_err(failed("delete the old records of sent Login codes"))
    }
}

/// Deletes the attempt keyed by `token_hash` and answers the address it was for.
async fn delete_attempt(
    connection: &mut PgConnection,
    token_hash: LoginAttemptTokenHash,
) -> Result<Option<EmailAddress>, sqlx::Error> {
    let address = sqlx::query_scalar!(
        "DELETE FROM login_attempts WHERE token_hash = $1 RETURNING address",
        token_hash.as_bytes().as_slice(),
    )
    .fetch_optional(connection)
    .await?;
    Ok(address.map(EmailAddress::from_storage))
}

async fn insert_attempt(
    connection: &mut PgConnection,
    attempt: &LoginAttempt,
) -> Result<(), sqlx::Error> {
    let token_hash = attempt.token_hash();
    let code_hash = attempt.code_hash();
    sqlx::query!(
        "INSERT INTO login_attempts (token_hash, address, code_hash, tries_left, code_expires_at)
         VALUES ($1, $2, $3, $4, $5)",
        token_hash.as_bytes().as_slice(),
        attempt.address().as_str(),
        code_hash.as_bytes().as_slice(),
        i64::from(attempt.tries_left()),
        attempt.code_expires_at(),
    )
    .execute(connection)
    .await
    .map(|_| ())
}

async fn record_send(
    connection: &mut PgConnection,
    address: &EmailAddress,
    client: &str,
    sent_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO sent_login_codes (address, client, sent_at) VALUES ($1, $2, $3)",
        address.as_str(),
        client,
        sent_at,
    )
    .execute(connection)
    .await
    .map(|_| ())
}

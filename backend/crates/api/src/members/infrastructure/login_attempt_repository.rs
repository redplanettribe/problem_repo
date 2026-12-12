use domain::members::application::{LoginAttemptRepository, RepositoryError, SendsCounted};
use domain::members::{
    EmailAddress, LoginAttempt, LoginAttemptTokenHash, LoginCodeHash, LoginDestination,
};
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
    ) -> Result<(), RepositoryError> {
        let start = async {
            let mut transaction = self.pool.begin().await?;
            insert_attempt(&mut transaction, attempt).await?;
            record_send(&mut transaction, attempt.address(), client, sent_at).await?;
            transaction.commit().await
        };
        start.await.map_err(failed("start the login attempt"))
    }

    async fn find(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<LoginAttempt>, RepositoryError> {
        let row = sqlx::query!(
            "SELECT address, code_hash, tries_left, code_expires_at, hold_expires_at, destination
             FROM login_attempts WHERE token_hash = $1",
            token_hash.as_bytes().as_slice(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read the login attempt"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let code_hash = <[u8; 32]>::try_from(row.code_hash).map_err(|_| {
            tracing::error!("the login attempt's code hash is not a SHA-256 hash");
            RepositoryError
        })?;
        Ok(Some(
            LoginAttempt::from_storage(
                token_hash,
                EmailAddress::from_storage(row.address),
                LoginCodeHash::new(code_hash),
                tries_left_from_storage(row.tries_left)?,
                row.code_expires_at,
                row.hold_expires_at,
            )
            .leading_to(destination_from_storage(row.destination.as_deref())),
        ))
    }

    async fn spend_try(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<u32>, RepositoryError> {
        // One statement, so two checks made at once each take their own try or none.
        let tries_left = sqlx::query_scalar!(
            "UPDATE login_attempts SET tries_left = tries_left - 1
             WHERE token_hash = $1 AND tries_left > 0
             RETURNING tries_left",
            token_hash.as_bytes().as_slice(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("take a try from the login attempt"))?;
        tries_left.map(tries_left_from_storage).transpose()
    }

    async fn hold_as_pending_login(
        &self,
        token_hash: LoginAttemptTokenHash,
        verified_at: OffsetDateTime,
        hold_expires_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        // One statement, so a code verified twice at once is held from the first moment only.
        let held = sqlx::query!(
            "UPDATE login_attempts SET verified_at = $2, hold_expires_at = $3
             WHERE token_hash = $1 AND verified_at IS NULL",
            token_hash.as_bytes().as_slice(),
            verified_at,
            hold_expires_at,
        )
        .execute(self.pool)
        .await
        .map_err(failed("hold the login attempt as a Pending login"))?;
        Ok(held.rows_affected() == 1)
    }

    async fn void(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<EmailAddress>, RepositoryError> {
        let address = sqlx::query_scalar!(
            "DELETE FROM login_attempts WHERE token_hash = $1 RETURNING address",
            token_hash.as_bytes().as_slice(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("void the login attempt"))?;
        Ok(address.map(EmailAddress::from_storage))
    }

    async fn delete_expired(
        &self,
        expired_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        // `LoginAttempt::has_expired`, as SQL: the hold decides once there is one.
        sqlx::query!(
            "DELETE FROM login_attempts WHERE coalesce(hold_expires_at, code_expires_at) <= $1",
            expired_at_or_before,
        )
        .execute(self.pool)
        .await
        .map(|_| ())
        .map_err(failed("delete the expired login attempts"))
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

/// The destination a stored code names. A code this version does not know, which a newer
/// one rolled back from may have stored, is ignored as the login form ignores one: the person
/// still logs in, and lands home.
fn destination_from_storage(stored: Option<&str>) -> Option<LoginDestination> {
    let code = stored?;
    let destination = LoginDestination::from_code(code);
    if destination.is_none() {
        tracing::warn!(
            code,
            "the login attempt's destination is not on the list; ignored"
        );
    }
    destination
}

/// The tries left as the entity counts them; the schema keeps them from being negative.
fn tries_left_from_storage(stored: i64) -> Result<u32, RepositoryError> {
    u32::try_from(stored).map_err(|error| {
        tracing::error!(%error, "the login attempt's tries left are out of range");
        RepositoryError
    })
}

async fn insert_attempt(
    connection: &mut PgConnection,
    attempt: &LoginAttempt,
) -> Result<(), sqlx::Error> {
    let token_hash = attempt.token_hash();
    let code_hash = attempt.code_hash();
    sqlx::query!(
        "INSERT INTO login_attempts
             (token_hash, address, code_hash, tries_left, code_expires_at, destination)
         VALUES ($1, $2, $3, $4, $5, $6)",
        token_hash.as_bytes().as_slice(),
        attempt.address().as_str(),
        code_hash.as_bytes().as_slice(),
        i64::from(attempt.tries_left()),
        attempt.code_expires_at(),
        attempt.destination().map(LoginDestination::code),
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

use domain::members::application::{RepositoryError, SessionRepository};
use domain::members::{Member, MemberId, Session, SessionTokenHash, Username};
use sqlx::{PgExecutor, PgPool};
use time::OffsetDateTime;

use super::failed;

/// The sessions in Postgres: one row each, keyed by the hash of its token (ADR 0011).
pub struct PgSessionRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgSessionRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl SessionRepository for PgSessionRepository<'_> {
    async fn insert(&self, session: &Session) -> Result<(), RepositoryError> {
        insert_session(self.pool, session)
            .await
            .map_err(failed("start the session"))
    }

    async fn find(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<(Session, Member)>, RepositoryError> {
        // One query for the session and its Member: every authenticated request runs it.
        let row = sqlx::query!(
            "SELECT s.member_id, s.created_at, s.last_seen_at,
                    m.username, m.consented_at, m.consent_version
             FROM sessions AS s
             JOIN members AS m ON m.id = s.member_id
             WHERE s.token_hash = $1",
            token_hash.as_bytes().as_slice(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read the session"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let consent_version = u32::try_from(row.consent_version).map_err(|error| {
            tracing::error!(%error, "the Member's consent version is out of range");
            RepositoryError
        })?;
        let member_id = MemberId::new(row.member_id);
        let session =
            Session::from_storage(token_hash, member_id, row.created_at, row.last_seen_at);
        let member = Member::from_storage(
            member_id,
            Username::from_storage(row.username),
            consent_version,
            row.consented_at,
        );
        Ok(Some((session, member)))
    }

    async fn record_activity(
        &self,
        token_hash: SessionTokenHash,
        seen_at: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE sessions SET last_seen_at = $2 WHERE token_hash = $1",
            token_hash.as_bytes().as_slice(),
            seen_at,
        )
        .execute(self.pool)
        .await
        .map(|_| ())
        .map_err(failed("record the session's activity"))
    }

    async fn delete(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<Session>, RepositoryError> {
        let row = sqlx::query!(
            "DELETE FROM sessions WHERE token_hash = $1
             RETURNING member_id, created_at, last_seen_at",
            token_hash.as_bytes().as_slice(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("end the session"))?;
        Ok(row.map(|row| {
            Session::from_storage(
                token_hash,
                MemberId::new(row.member_id),
                row.created_at,
                row.last_seen_at,
            )
        }))
    }

    async fn delete_ended(
        &self,
        started_at_or_before: OffsetDateTime,
        last_seen_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM sessions WHERE created_at <= $1 OR last_seen_at <= $2",
            started_at_or_before,
            last_seen_at_or_before,
        )
        .execute(self.pool)
        .await
        .map(|_| ())
        .map_err(failed("delete the sessions that have ended"))
    }
}

/// Stores a session that has just started, on the pool or inside the transaction that creates
/// its **Member**.
///
/// # Errors
///
/// The database's refusal: among others, a session for a **Member** who does not exist
/// (`sessions_member_id_fkey`).
pub async fn insert_session(
    executor: impl PgExecutor<'_>,
    session: &Session,
) -> Result<(), sqlx::Error> {
    let token_hash = session.token_hash();
    sqlx::query!(
        "INSERT INTO sessions (token_hash, member_id, created_at, last_seen_at)
         VALUES ($1, $2, $3, $4)",
        token_hash.as_bytes().as_slice(),
        session.member_id().as_uuid(),
        session.created_at(),
        session.last_seen_at(),
    )
    .execute(executor)
    .await
    .map(|_| ())
}

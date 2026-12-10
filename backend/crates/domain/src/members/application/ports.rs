use time::OffsetDateTime;

use crate::members::{Member, Session, SessionTokenHash};

/// Storage failed. The adapter has already logged why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the repository failed")]
pub struct RepositoryError;

/// Where sessions are kept (ADR 0011).
///
/// The repository applies no rule: it hands back a session that has ended like any other, and
/// the use cases decide what that means.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait SessionRepository {
    /// Stores a session that has just started.
    async fn insert(&self, session: &Session) -> Result<(), RepositoryError>;

    /// The session keyed by `token_hash` and the **Member** it logs in, if there is one.
    async fn find(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<(Session, Member)>, RepositoryError>;

    /// Moves the last activity of the session keyed by `token_hash` to `seen_at`.
    async fn record_activity(
        &self,
        token_hash: SessionTokenHash,
        seen_at: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Deletes the session keyed by `token_hash` and answers it, or `None` when there was none.
    async fn delete(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<Session>, RepositoryError>;

    /// Deletes every session that started at or before `started_by`, or was last seen at or
    /// before `last_seen_by`.
    async fn delete_ended(
        &self,
        started_by: OffsetDateTime,
        last_seen_by: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

use time::OffsetDateTime;

use super::ports::{RepositoryError, SessionRepository};
use crate::members::{MemberId, Session, SessionTokenHash};

/// Logs the **Member** `member_id` in on one device: starts a session at `now`, keyed by
/// `token_hash`.
///
/// Every login starts a fresh session with a new token (ADR 0011), so the caller issues the
/// token and never passes one it has used before.
///
/// # Errors
///
/// [`RepositoryError`] when the session could not be stored; nobody is logged in then.
pub async fn start_session<R: SessionRepository>(
    sessions: &R,
    token_hash: SessionTokenHash,
    member_id: MemberId,
    now: OffsetDateTime,
) -> Result<Session, RepositoryError> {
    let session = Session::start(token_hash, member_id, now);
    sessions.insert(&session).await?;
    Ok(session)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemorySessions, NOW, key, member};
    use super::*;

    #[test]
    fn starting_a_session_stores_it_as_last_seen_now() {
        let ana = member(1, "ana");
        let sessions = InMemorySessions::default();

        let started = block_on(start_session(&sessions, key(1), ana.id(), NOW)).unwrap();

        assert_eq!(sessions.session(key(1)), Some(started.clone()));
        assert_eq!(started.member_id(), ana.id());
        assert_eq!(started.created_at(), NOW);
        assert_eq!(started.last_seen_at(), NOW);
    }

    #[test]
    fn a_member_can_have_a_session_on_each_device() {
        let ana = member(1, "ana");
        let sessions = InMemorySessions::default();

        block_on(start_session(&sessions, key(1), ana.id(), NOW)).unwrap();
        block_on(start_session(&sessions, key(2), ana.id(), NOW)).unwrap();

        assert_eq!(sessions.keys(), [key(1), key(2)]);
    }

    #[test]
    fn a_session_that_cannot_be_stored_is_an_error() {
        let sessions = InMemorySessions::default();
        sessions.fail();

        let outcome = block_on(start_session(&sessions, key(1), member(1, "ana").id(), NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

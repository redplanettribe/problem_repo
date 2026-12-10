use time::OffsetDateTime;

use super::ports::{RepositoryError, SessionRepository};
use crate::members::Session;

/// Deletes every session that has ended by `now`, and no session that is still live.
///
/// Lookups already ignore a session that has ended; this keeps the table to what is in use.
///
/// # Errors
///
/// [`RepositoryError`] when the sessions could not be deleted; they stay ignored.
pub async fn delete_ended_sessions<R: SessionRepository>(
    sessions: &R,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    sessions
        .delete_ended(now - Session::ABSOLUTE_LIFETIME, now - Session::IDLE_LIMIT)
        .await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemorySessions, NOW, key, member};
    use super::*;

    const SECOND: Duration = Duration::seconds(1);

    fn session(seed: u8, age: Duration, idle: Duration) -> Session {
        Session::from_storage(key(seed), member(1, "ana").id(), NOW - age, NOW - idle)
    }

    #[test]
    fn exactly_the_sessions_that_have_ended_are_deleted() {
        let sessions = InMemorySessions::default()
            .with_session(session(1, Duration::days(1), Duration::ZERO))
            .with_session(session(2, Duration::days(40), Duration::days(30)))
            .with_session(session(3, Duration::days(40), Duration::days(30) - SECOND))
            .with_session(session(4, Duration::days(90), Duration::ZERO))
            .with_session(session(5, Duration::days(90) - SECOND, Duration::ZERO));

        block_on(delete_ended_sessions(&sessions, NOW)).unwrap();

        assert_eq!(sessions.keys(), [key(1), key(3), key(5)]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let sessions = InMemorySessions::default();
        sessions.fail();

        let outcome = block_on(delete_ended_sessions(&sessions, NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

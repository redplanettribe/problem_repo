use time::OffsetDateTime;

use super::ports::{RepositoryError, SessionRepository};
use crate::members::{MemberId, SessionTokenHash};

/// Logs a **Member** out of one device: ends the session keyed by `token_hash`, and no other.
///
/// Answers the **Member** who was logged in at `now`, or `None` when the token logged nobody
/// in: it keyed no session, or one that had already ended. Either way no session is left under
/// the token, so logging out twice is harmless.
///
/// # Errors
///
/// [`RepositoryError`] when the session could not be deleted; it may still be live.
pub async fn log_out<R: SessionRepository>(
    sessions: &R,
    token_hash: SessionTokenHash,
    now: OffsetDateTime,
) -> Result<Option<MemberId>, RepositoryError> {
    let ended = sessions.delete(token_hash).await?;
    Ok(ended
        .filter(|session| session.is_live(now))
        .map(|session| session.member_id()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemorySessions, NOW, key, member};
    use super::*;
    use crate::members::Session;

    #[test]
    fn logging_out_ends_the_session_and_answers_its_member() {
        let ana = member(1, "ana");
        let sessions =
            InMemorySessions::default().with_session(Session::start(key(1), ana.id(), NOW));

        let logged_out = block_on(log_out(&sessions, key(1), NOW + Duration::days(1))).unwrap();

        assert_eq!(logged_out, Some(ana.id()));
        assert_eq!(sessions.session(key(1)), None);
    }

    #[test]
    fn logging_out_leaves_the_members_session_on_another_device() {
        let ana = member(1, "ana");
        let sessions = InMemorySessions::default()
            .with_session(Session::start(key(1), ana.id(), NOW))
            .with_session(Session::start(key(2), ana.id(), NOW));

        block_on(log_out(&sessions, key(1), NOW)).unwrap();

        assert_eq!(sessions.keys(), [key(2)]);
    }

    #[test]
    fn logging_out_leaves_another_members_session() {
        let sessions = InMemorySessions::default()
            .with_session(Session::start(key(1), member(1, "ana").id(), NOW))
            .with_session(Session::start(key(2), member(2, "bea").id(), NOW));

        block_on(log_out(&sessions, key(1), NOW)).unwrap();

        assert_eq!(sessions.keys(), [key(2)]);
    }

    #[test]
    fn logging_out_with_a_token_that_keys_no_session_logs_nobody_out() {
        let sessions = InMemorySessions::default().with_session(Session::start(
            key(1),
            member(1, "ana").id(),
            NOW,
        ));

        let logged_out = block_on(log_out(&sessions, key(9), NOW)).unwrap();

        assert_eq!(logged_out, None);
        assert_eq!(sessions.keys(), [key(1)]);
    }

    #[test]
    fn logging_out_of_a_session_that_had_ended_logs_nobody_out_and_still_deletes_it() {
        let sessions = InMemorySessions::default().with_session(Session::start(
            key(1),
            member(1, "ana").id(),
            NOW,
        ));

        let logged_out = block_on(log_out(&sessions, key(1), NOW + Session::IDLE_LIMIT)).unwrap();

        assert_eq!(logged_out, None);
        assert_eq!(sessions.session(key(1)), None);
    }

    #[test]
    fn a_session_that_cannot_be_deleted_is_an_error() {
        let sessions = InMemorySessions::default().with_session(Session::start(
            key(1),
            member(1, "ana").id(),
            NOW,
        ));
        sessions.fail();

        let outcome = block_on(log_out(&sessions, key(1), NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

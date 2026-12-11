use time::OffsetDateTime;

use super::ports::{RepositoryError, SessionRepository};
use crate::members::{Member, SessionTokenHash};

/// The **Member** the session keyed by `token_hash` logs in at `now`, or `None` when there is
/// no such session or it has ended.
///
/// Being asked is activity: it is recorded, at most once every
/// [`Session::ACTIVITY_INTERVAL`](crate::members::Session::ACTIVITY_INTERVAL), so the idle
/// limit counts from the **Member**'s last request (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when the session could not be read or its activity recorded.
pub async fn authenticate<R: SessionRepository>(
    sessions: &R,
    token_hash: SessionTokenHash,
    now: OffsetDateTime,
) -> Result<Option<Member>, RepositoryError> {
    let Some((session, member)) = sessions.find(token_hash).await? else {
        return Ok(None);
    };
    if !session.is_live(now) {
        return Ok(None);
    }
    if session.activity_is_due(now) {
        sessions.record_activity(token_hash, now).await?;
    }
    Ok(Some(member))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemorySessions, NOW, key, member};
    use super::*;
    use crate::members::Session;

    /// Sessions holding one of `ana`'s, started `age` ago and last seen `idle` ago.
    fn sessions_with(ana: &Member, age: Duration, idle: Duration) -> InMemorySessions {
        InMemorySessions::default()
            .with_member(ana)
            .with_session(Session::from_storage(
                key(1),
                ana.id(),
                NOW - age,
                NOW - idle,
            ))
    }

    #[test]
    fn a_live_session_answers_its_member() {
        let ana = member(1, "ana");
        let sessions = sessions_with(&ana, Duration::days(2), Duration::minutes(5));

        let found = block_on(authenticate(&sessions, key(1), NOW)).unwrap();

        assert_eq!(found, Some(ana));
    }

    #[test]
    fn a_token_that_keys_no_session_answers_nobody() {
        let sessions = sessions_with(&member(1, "ana"), Duration::days(2), Duration::ZERO);

        let found = block_on(authenticate(&sessions, key(9), NOW)).unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn a_session_idle_for_30_days_answers_nobody() {
        let sessions = sessions_with(&member(1, "ana"), Duration::days(40), Duration::days(30));

        let found = block_on(authenticate(&sessions, key(1), NOW)).unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn a_session_that_started_90_days_ago_answers_nobody_however_active() {
        let sessions = sessions_with(&member(1, "ana"), Duration::days(90), Duration::minutes(5));

        let found = block_on(authenticate(&sessions, key(1), NOW)).unwrap();

        assert_eq!(found, None);
    }

    #[test]
    fn a_session_that_has_ended_is_not_seen_again() {
        let idle = Duration::days(30);
        let sessions = sessions_with(&member(1, "ana"), Duration::days(40), idle);

        block_on(authenticate(&sessions, key(1), NOW)).unwrap();

        let session = sessions.session(key(1)).unwrap();
        assert_eq!(session.last_seen_at(), NOW - idle);
    }

    #[test]
    fn a_request_an_hour_after_the_last_recorded_one_is_recorded_as_activity() {
        let sessions = sessions_with(&member(1, "ana"), Duration::days(2), Duration::hours(1));

        block_on(authenticate(&sessions, key(1), NOW)).unwrap();

        let session = sessions.session(key(1)).unwrap();
        assert_eq!(session.last_seen_at(), NOW);
        assert_eq!(session.created_at(), NOW - Duration::days(2));
    }

    #[test]
    fn a_request_within_the_hour_is_not_recorded() {
        let idle = Duration::minutes(59);
        let sessions = sessions_with(&member(1, "ana"), Duration::days(2), idle);

        block_on(authenticate(&sessions, key(1), NOW)).unwrap();

        let session = sessions.session(key(1)).unwrap();
        assert_eq!(session.last_seen_at(), NOW - idle);
    }

    #[test]
    fn a_repository_that_fails_is_an_error_not_a_logged_out_member() {
        let sessions = sessions_with(&member(1, "ana"), Duration::days(2), Duration::ZERO);
        sessions.fail();

        let outcome = block_on(authenticate(&sessions, key(1), NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

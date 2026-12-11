use time::OffsetDateTime;

use super::ports::{LoginAttemptRepository, RepositoryError};

/// Deletes every login attempt that had expired at `now`: one whose **Login code** ran out of
/// time unverified, and a **Pending login** whose hour passed (ADR 0012). None that can still
/// be used is deleted.
///
/// # Errors
///
/// [`RepositoryError`] when the attempts could not be deleted; lookups ignore them regardless.
pub async fn delete_expired_login_attempts<R: LoginAttemptRepository>(
    attempts: &R,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    attempts.delete_expired(now).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{
        InMemoryLoginAttempts, NOW, address, attempt_key, code_hash, pending_login,
    };
    use super::*;
    use crate::members::LoginAttempt;

    /// An attempt whose code was sent `ago` and never verified.
    fn unverified(seed: u8, ago: Duration) -> LoginAttempt {
        LoginAttempt::start(
            attempt_key(seed),
            address("ana"),
            code_hash(seed),
            NOW - ago,
        )
    }

    #[test]
    fn exactly_the_attempts_whose_code_ran_out_unverified_are_deleted() {
        let attempts = InMemoryLoginAttempts::default()
            .with_attempt(unverified(1, Duration::minutes(11)))
            .with_attempt(unverified(2, Duration::minutes(10)))
            .with_attempt(unverified(3, Duration::minutes(10) - Duration::SECOND))
            .with_attempt(unverified(4, Duration::ZERO));

        block_on(delete_expired_login_attempts(&attempts, NOW)).unwrap();

        assert_eq!(attempts.keys(), [attempt_key(3), attempt_key(4)]);
    }

    #[test]
    fn exactly_the_pending_logins_older_than_an_hour_are_deleted() {
        let just_held = NOW - Duration::hours(1) + Duration::SECOND;
        let attempts = InMemoryLoginAttempts::default()
            .with_attempt(pending_login(1, "ana", NOW - Duration::hours(2)))
            .with_attempt(pending_login(2, "ana", NOW - Duration::hours(1)))
            .with_attempt(pending_login(3, "ana", just_held))
            .with_attempt(pending_login(4, "ana", NOW));

        block_on(delete_expired_login_attempts(&attempts, NOW)).unwrap();

        assert_eq!(attempts.keys(), [attempt_key(3), attempt_key(4)]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let attempts = InMemoryLoginAttempts::default();
        attempts.fail();

        let outcome = block_on(delete_expired_login_attempts(&attempts, NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

use time::OffsetDateTime;

use super::ports::{LoginAttemptRepository, RepositoryError};
use crate::members::SendCap;

/// Deletes the record of every **Login code** sent so long before `now` that no cap counts it
/// any more, and no record a cap still counts (ADR 0015).
///
/// # Errors
///
/// [`RepositoryError`] when the records could not be deleted; the caps ignore them regardless.
pub async fn delete_old_send_records<R: LoginAttemptRepository>(
    attempts: &R,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    attempts.delete_sends(now - SendCap::LONGEST_WINDOW).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryLoginAttempts, NOW, address};
    use super::*;

    #[test]
    fn exactly_the_records_older_than_24_hours_are_deleted() {
        let ana = address("ana");
        let just_kept = NOW - Duration::hours(24) + Duration::seconds(1);
        let attempts = InMemoryLoginAttempts::default()
            .with_send(&ana, "203.0.113.7", NOW - Duration::hours(25))
            .with_send(&ana, "203.0.113.7", NOW - Duration::hours(24))
            .with_send(&ana, "203.0.113.7", just_kept)
            .with_send(&ana, "203.0.113.7", NOW);

        block_on(delete_old_send_records(&attempts, NOW)).unwrap();

        assert_eq!(attempts.send_times(), [just_kept, NOW]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let attempts = InMemoryLoginAttempts::default();
        attempts.fail();

        let outcome = block_on(delete_old_send_records(&attempts, NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

use super::ports::{LoginAttemptRepository, RepositoryError};
use crate::members::LoginAttemptTokenHash;

/// Forgets the person behind the **Pending login** keyed by `token_hash`, who pressed
/// "Cancelar" instead of picking a **Username** (ADR 0012).
///
/// It deletes whatever attempt the key names, verified or not: all of it is what the site
/// held about a person who is not a **Member**. A key that names nothing changes nothing.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the **Pending login** may still be held, until
/// its hour passes.
pub async fn cancel_pending_login<R: LoginAttemptRepository>(
    attempts: &R,
    token_hash: LoginAttemptTokenHash,
) -> Result<(), RepositoryError> {
    attempts.void(token_hash).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryLoginAttempts, NOW, address, attempt_key, pending_login};
    use super::*;

    #[test]
    fn cancelling_deletes_the_pending_login_and_no_other() {
        let attempts = InMemoryLoginAttempts::default()
            .with_attempt(pending_login(1, "ana", NOW))
            .with_attempt(pending_login(2, "ana", NOW));

        block_on(cancel_pending_login(&attempts, attempt_key(1))).unwrap();

        assert_eq!(attempts.keys(), [attempt_key(2)]);
    }

    #[test]
    fn cancelling_what_is_not_there_changes_nothing() {
        let attempts = InMemoryLoginAttempts::default().with_attempt(pending_login(1, "ana", NOW));

        let cancelled = block_on(cancel_pending_login(&attempts, attempt_key(2)));

        assert_eq!(cancelled, Ok(()));
        assert_eq!(attempts.keys(), [attempt_key(1)]);
        assert_eq!(
            attempts.attempt(attempt_key(1)).unwrap().address(),
            &address("ana")
        );
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let attempts = InMemoryLoginAttempts::default();
        attempts.fail();

        let cancelled = block_on(cancel_pending_login(&attempts, attempt_key(1)));

        assert_eq!(cancelled, Err(RepositoryError));
    }
}

use time::{Duration, OffsetDateTime};

use super::{EmailAddress, LoginCodeHash};

/// The key of a login attempt: the SHA-256 hash of the random token the `__Host-login` cookie
/// carries (ADR 0012).
///
/// Only the hash is ever stored, as for a session. The adapter does the hashing; here it is
/// 32 opaque bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoginAttemptTokenHash([u8; 32]);

impl LoginAttemptTokenHash {
    /// The key wrapping `hash`, which the adapter computed from the token.
    #[must_use]
    pub const fn new(hash: [u8; 32]) -> Self {
        Self(hash)
    }

    /// The hash as the bytes adapters store.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// One browser's attempt to log in with an address, from "send me a code" on (ADR 0012).
///
/// It belongs to the browser whose cookie carries its token: the **Login code** it holds can
/// only be checked from there, so nobody else can spend its tries or void it (ADR 0015).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginAttempt {
    token_hash: LoginAttemptTokenHash,
    address: EmailAddress,
    code_hash: LoginCodeHash,
    tries_left: u32,
    code_expires_at: OffsetDateTime,
}

impl LoginAttempt {
    /// How long a **Login code** can be used after it is sent.
    pub const CODE_LIFETIME: Duration = Duration::minutes(10);

    /// How many wrong codes may be typed before the **Login code** is void.
    pub const TRIES: u32 = 5;

    /// The attempt that starts at `now`, when a **Login code** hashed as `code_hash` is sent
    /// to `address` for the browser whose token hashes to `token_hash`.
    #[must_use]
    pub fn start(
        token_hash: LoginAttemptTokenHash,
        address: EmailAddress,
        code_hash: LoginCodeHash,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            token_hash,
            address,
            code_hash,
            tries_left: Self::TRIES,
            code_expires_at: now + Self::CODE_LIFETIME,
        }
    }

    /// The attempt as storage holds it; nothing is validated.
    #[must_use]
    pub const fn from_storage(
        token_hash: LoginAttemptTokenHash,
        address: EmailAddress,
        code_hash: LoginCodeHash,
        tries_left: u32,
        code_expires_at: OffsetDateTime,
    ) -> Self {
        Self {
            token_hash,
            address,
            code_hash,
            tries_left,
            code_expires_at,
        }
    }

    /// Whether the **Login code** can still be typed at `now`: it has tries left and its
    /// 10 minutes have not passed. A code that cannot is void, and only a new one helps.
    #[must_use]
    pub fn code_can_be_tried(&self, now: OffsetDateTime) -> bool {
        self.tries_left > 0 && now < self.code_expires_at
    }

    /// Whether `typed`, hashed as the code that was sent was, is that code.
    #[must_use]
    pub fn code_is(&self, typed: LoginCodeHash) -> bool {
        self.code_hash == typed
    }

    /// The attempt's key.
    #[must_use]
    pub const fn token_hash(&self) -> LoginAttemptTokenHash {
        self.token_hash
    }

    /// The address the **Login code** was sent to.
    #[must_use]
    pub const fn address(&self) -> &EmailAddress {
        &self.address
    }

    /// The hash of the **Login code** that was sent.
    #[must_use]
    pub const fn code_hash(&self) -> LoginCodeHash {
        self.code_hash
    }

    /// How many more wrong codes may be typed.
    #[must_use]
    pub const fn tries_left(&self) -> u32 {
        self.tries_left
    }

    /// The moment from which the **Login code** no longer works.
    #[must_use]
    pub const fn code_expires_at(&self) -> OffsetDateTime {
        self.code_expires_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const KEY: LoginAttemptTokenHash = LoginAttemptTokenHash::new([7; 32]);
    const CODE_HASH: LoginCodeHash = LoginCodeHash::new([9; 32]);

    fn started() -> LoginAttempt {
        let address = EmailAddress::new("ana@correo.com").unwrap();
        LoginAttempt::start(KEY, address, CODE_HASH, NOW)
    }

    #[test]
    fn an_attempt_that_starts_keeps_its_key_its_address_and_the_hash_of_its_code() {
        let attempt = started();

        assert_eq!(attempt.token_hash(), KEY);
        assert_eq!(attempt.address().as_str(), "ana@correo.com");
        assert_eq!(attempt.code_hash(), CODE_HASH);
    }

    #[test]
    fn a_login_code_lasts_10_minutes() {
        assert_eq!(started().code_expires_at(), NOW + Duration::minutes(10));
    }

    #[test]
    fn a_login_code_starts_with_5_tries() {
        assert_eq!(started().tries_left(), 5);
    }

    #[test]
    fn a_login_code_can_be_tried_until_its_10_minutes_have_passed() {
        let attempt = started();

        assert!(attempt.code_can_be_tried(NOW));
        assert!(attempt.code_can_be_tried(NOW + Duration::minutes(10) - Duration::SECOND));
        assert!(!attempt.code_can_be_tried(NOW + Duration::minutes(10)));
    }

    #[test]
    fn a_login_code_with_no_tries_left_cannot_be_tried() {
        let address = EmailAddress::new("ana@correo.com").unwrap();
        let one_left = LoginAttempt::from_storage(KEY, address.clone(), CODE_HASH, 1, NOW);
        let none_left = LoginAttempt::from_storage(KEY, address, CODE_HASH, 0, NOW);

        assert!(one_left.code_can_be_tried(NOW - Duration::SECOND));
        assert!(!none_left.code_can_be_tried(NOW - Duration::SECOND));
    }

    #[test]
    fn only_the_code_that_was_sent_is_the_code() {
        let attempt = started();

        assert!(attempt.code_is(CODE_HASH));
        assert!(!attempt.code_is(LoginCodeHash::new([8; 32])));
    }

    #[test]
    fn an_attempt_rebuilt_from_storage_keeps_every_stored_field() {
        let address = EmailAddress::new("ana@correo.com").unwrap();
        let expires_at = NOW + Duration::minutes(3);

        let attempt = LoginAttempt::from_storage(KEY, address, CODE_HASH, 2, expires_at);

        assert_eq!(attempt.token_hash(), KEY);
        assert_eq!(attempt.address().as_str(), "ana@correo.com");
        assert_eq!(attempt.code_hash(), CODE_HASH);
        assert_eq!(attempt.tries_left(), 2);
        assert_eq!(attempt.code_expires_at(), expires_at);
    }
}

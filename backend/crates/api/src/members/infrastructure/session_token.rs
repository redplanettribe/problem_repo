use domain::members::SessionTokenHash;

use super::secret_token::{NoRandomness, SecretToken};

/// The secret a session's cookie carries (ADR 0011).
///
/// Only its SHA-256 hash is stored. This is the one place that hashes it, so what a login
/// stores and what a later request looks up cannot disagree.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionToken(SecretToken);

impl SessionToken {
    /// A fresh token from the operating system's random source.
    ///
    /// # Errors
    ///
    /// [`NoRandomness`] when that source fails.
    pub fn generate() -> Result<Self, NoRandomness> {
        SecretToken::generate().map(Self)
    }

    /// The token a cookie carried as `text`, or `None` when `text` is not one this API issued.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        SecretToken::parse(text).map(Self)
    }

    /// The token as the cookie carries it.
    #[must_use]
    pub fn as_text(&self) -> String {
        self.0.as_text()
    }

    /// The key of the token's session.
    #[must_use]
    pub fn hash(&self) -> SessionTokenHash {
        SessionTokenHash::new(self.0.sha256_with(&[]))
    }
}

/// Never prints the secret, so a token cannot reach a log through `{:?}`.
impl std::fmt::Debug for SessionToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SessionToken(..)")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_token_read_back_from_its_text_has_the_same_hash() {
        let token = SessionToken::generate().unwrap();

        let read = SessionToken::parse(&token.as_text()).unwrap();

        assert_eq!(read.hash(), token.hash());
    }

    #[test]
    fn the_hash_is_the_sha_256_of_the_tokens_bytes() {
        let token = SessionToken::parse(&"00".repeat(32)).unwrap();

        // SHA-256 of 32 zero bytes.
        let expected = [
            0x66, 0x68, 0x7a, 0xad, 0xf8, 0x62, 0xbd, 0x77, 0x6c, 0x8f, 0xc1, 0x8b, 0x8e, 0x9f,
            0x8e, 0x20, 0x08, 0x97, 0x14, 0x85, 0x6e, 0xe2, 0x33, 0xb3, 0x90, 0x2a, 0x59, 0x1d,
            0x0d, 0x5f, 0x29, 0x25,
        ];
        assert_eq!(token.hash().as_bytes(), &expected);
    }

    #[test]
    fn a_token_does_not_print_its_secret() {
        let token = SessionToken::generate().unwrap();

        assert_eq!(format!("{token:?}"), "SessionToken(..)");
    }
}

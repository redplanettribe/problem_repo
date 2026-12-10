use std::fmt::Write as _;

use domain::members::SessionTokenHash;
use sha2::{Digest as _, Sha256};

/// How many random bytes name a session: enough that guessing one is hopeless.
const TOKEN_BYTES: usize = 32;

/// The operating system could not supply random bytes, so no token was issued.
#[derive(Debug, thiserror::Error)]
#[error("the system could not supply random bytes")]
pub struct NoRandomness;

/// The secret a session's cookie carries (ADR 0011): 32 random bytes, written as 64 lowercase
/// hexadecimal digits.
///
/// Only its SHA-256 hash is stored. This is the one place that hashes it, so what a login
/// stores and what a later request looks up cannot disagree.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionToken([u8; TOKEN_BYTES]);

impl SessionToken {
    /// A fresh token from the operating system's random source.
    ///
    /// # Errors
    ///
    /// [`NoRandomness`] when that source fails.
    pub fn generate() -> Result<Self, NoRandomness> {
        let mut bytes = [0; TOKEN_BYTES];
        getrandom::fill(&mut bytes).map_err(|error| {
            tracing::error!(%error, "cannot issue a session token");
            NoRandomness
        })?;
        Ok(Self(bytes))
    }

    /// The token a cookie carried as `text`, or `None` when `text` is not one this API issued.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.as_bytes();
        if digits.len() != TOKEN_BYTES * 2 {
            return None;
        }
        let mut bytes = [0; TOKEN_BYTES];
        let (pairs, _) = digits.as_chunks::<2>();
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = hex_value(*high)? << 4 | hex_value(*low)?;
        }
        Some(Self(bytes))
    }

    /// The token as the cookie carries it.
    #[must_use]
    pub fn as_text(&self) -> String {
        let mut text = String::with_capacity(TOKEN_BYTES * 2);
        for byte in self.0 {
            // Writing to a `String` cannot fail.
            let _ = write!(text, "{byte:02x}");
        }
        text
    }

    /// The key of the token's session.
    #[must_use]
    pub fn hash(&self) -> SessionTokenHash {
        SessionTokenHash::new(Sha256::digest(self.0).into())
    }
}

/// Never prints the secret, so a token cannot reach a log through `{:?}`.
impl std::fmt::Debug for SessionToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SessionToken(..)")
    }
}

/// The value of a lowercase hexadecimal digit. Uppercase is refused: this API never writes it,
/// and one token must have one spelling.
const fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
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
    fn a_token_is_written_as_64_lowercase_hexadecimal_digits() {
        let text = SessionToken::generate().unwrap().as_text();

        assert_eq!(text.len(), 64);
        assert!(
            text.bytes().all(|digit| hex_value(digit).is_some()),
            "{text}"
        );
    }

    #[test]
    fn two_tokens_are_never_the_same() {
        let first = SessionToken::generate().unwrap();
        let second = SessionToken::generate().unwrap();

        assert_ne!(first.hash(), second.hash());
    }

    #[test]
    fn the_hash_is_the_sha_256_of_the_tokens_bytes() {
        let token = SessionToken::parse(&"00".repeat(32)).unwrap();

        // SHA-256 of 32 zero bytes.
        let expected =
            SessionToken::parse("66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925")
                .unwrap();
        assert_eq!(token.hash().as_bytes(), &expected.0);
    }

    #[test]
    fn text_that_is_not_a_token_is_refused() {
        for text in [
            "",
            "abc",
            &"g".repeat(64),
            &"A".repeat(64),
            &"a".repeat(63),
            &"a".repeat(65),
            &"á".repeat(32),
        ] {
            assert!(SessionToken::parse(text).is_none(), "{text:?}");
        }
    }

    #[test]
    fn a_token_does_not_print_its_secret() {
        let token = SessionToken::generate().unwrap();

        assert_eq!(format!("{token:?}"), "SessionToken(..)");
    }
}

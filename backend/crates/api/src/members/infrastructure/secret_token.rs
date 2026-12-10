use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

/// How many random bytes make a token: enough that guessing one is hopeless.
const TOKEN_BYTES: usize = 32;

/// The operating system could not supply random bytes, so nothing was issued.
#[derive(Debug, thiserror::Error)]
#[error("the system could not supply random bytes")]
pub struct NoRandomness;

/// Fills `bytes` from the operating system's random source.
///
/// # Errors
///
/// [`NoRandomness`] when that source fails; why is logged here.
pub(super) fn fill_random(bytes: &mut [u8]) -> Result<(), NoRandomness> {
    getrandom::fill(bytes).map_err(|error| {
        tracing::error!(%error, "the system could not supply random bytes");
        NoRandomness
    })
}

/// The secret a cookie of this API carries: 32 random bytes, written as 64 lowercase
/// hexadecimal digits (ADR 0011, ADR 0012).
///
/// Only a SHA-256 hash of it is ever stored. The session token and the login token wrap it, so
/// both are issued, written and hashed in this one place.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct SecretToken([u8; TOKEN_BYTES]);

impl SecretToken {
    /// A fresh token from the operating system's random source.
    pub fn generate() -> Result<Self, NoRandomness> {
        let mut bytes = [0; TOKEN_BYTES];
        fill_random(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// The token a cookie carried as `text`, or `None` when `text` is not one this API issued.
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
    pub fn as_text(&self) -> String {
        let mut text = String::with_capacity(TOKEN_BYTES * 2);
        for byte in self.0 {
            // Writing to a `String` cannot fail.
            let _ = write!(text, "{byte:02x}");
        }
        text
    }

    /// The SHA-256 hash of the token's bytes followed by `suffix`.
    pub fn sha256_with(&self, suffix: &[u8]) -> [u8; 32] {
        Sha256::new()
            .chain_update(self.0)
            .chain_update(suffix)
            .finalize()
            .into()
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
    fn a_token_read_back_from_its_text_is_the_same_token() {
        let token = SecretToken::generate().unwrap();

        let read = SecretToken::parse(&token.as_text()).unwrap();

        assert!(read == token);
    }

    #[test]
    fn a_token_is_written_as_64_lowercase_hexadecimal_digits() {
        let text = SecretToken::generate().unwrap().as_text();

        assert_eq!(text.len(), 64);
        assert!(
            text.bytes().all(|digit| hex_value(digit).is_some()),
            "{text}"
        );
    }

    #[test]
    fn two_tokens_are_never_the_same() {
        let first = SecretToken::generate().unwrap();
        let second = SecretToken::generate().unwrap();

        assert!(first != second);
    }

    #[test]
    fn the_hash_is_the_sha_256_of_the_tokens_bytes_and_the_suffix() {
        let token = SecretToken::parse(&"00".repeat(32)).unwrap();

        // SHA-256 of 32 zero bytes, and of 32 zero bytes followed by "123456".
        let alone =
            SecretToken::parse("66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925")
                .unwrap();
        assert_eq!(token.sha256_with(&[]), alone.0);
        assert_ne!(token.sha256_with(b"123456"), alone.0);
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
            assert!(SecretToken::parse(text).is_none(), "{text:?}");
        }
    }
}

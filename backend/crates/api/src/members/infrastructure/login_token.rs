use domain::members::{LoginAttemptTokenHash, LoginCode, LoginCodeHash};

use super::secret_token::{NoRandomness, SecretToken, fill_random};

/// The secret the `__Host-login` cookie carries: it names one browser's login attempt
/// (ADR 0012).
///
/// Only hashes made from it are stored, and this is the one place that makes them.
#[derive(Clone, PartialEq, Eq)]
pub struct LoginToken(SecretToken);

impl LoginToken {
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

    /// The key of the token's login attempt.
    #[must_use]
    pub fn hash(&self) -> LoginAttemptTokenHash {
        LoginAttemptTokenHash::new(self.0.sha256_with(&[]))
    }

    /// What is stored of `code` for this token's attempt.
    ///
    /// The code is hashed after the token, which is stored nowhere: there are only a million
    /// codes, so a hash of the code alone could be searched by whoever read the database.
    #[must_use]
    pub fn code_hash(&self, code: LoginCode) -> LoginCodeHash {
        LoginCodeHash::new(self.0.sha256_with(code.to_string().as_bytes()))
    }
}

/// Never prints the secret, so a token cannot reach a log through `{:?}`.
impl std::fmt::Debug for LoginToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LoginToken(..)")
    }
}

/// The largest multiple of the number of codes that a `u32` holds. A draw at or above it is
/// drawn again, so every code is as likely as any other.
const UNBIASED_DRAWS: u32 = u32::MAX - u32::MAX % LoginCode::COUNT;

/// A fresh **Login code**, every one of the million equally likely.
///
/// # Errors
///
/// [`NoRandomness`] when the operating system's random source fails.
pub fn issue_login_code() -> Result<LoginCode, NoRandomness> {
    loop {
        let mut bytes = [0; 4];
        fill_random(&mut bytes)?;
        let draw = u32::from_le_bytes(bytes);
        if draw < UNBIASED_DRAWS
            && let Some(code) = LoginCode::new(draw % LoginCode::COUNT)
        {
            return Ok(code);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_token_read_back_from_its_text_has_the_same_hash() {
        let token = LoginToken::generate().unwrap();

        let read = LoginToken::parse(&token.as_text()).unwrap();

        assert_eq!(read.hash(), token.hash());
    }

    #[test]
    fn the_same_code_is_stored_differently_for_each_attempt() {
        let code = LoginCode::new(123_456).unwrap();
        let first = LoginToken::generate().unwrap();
        let second = LoginToken::generate().unwrap();

        assert_eq!(first.code_hash(code), first.code_hash(code));
        assert_ne!(first.code_hash(code), second.code_hash(code));
    }

    #[test]
    fn two_codes_of_one_attempt_are_stored_differently() {
        let token = LoginToken::generate().unwrap();

        let stored = token.code_hash(LoginCode::new(123_456).unwrap());

        assert_ne!(stored, token.code_hash(LoginCode::new(123_457).unwrap()));
    }

    #[test]
    fn what_is_stored_of_a_code_is_not_the_key_of_its_attempt() {
        let token = LoginToken::generate().unwrap();

        let stored = token.code_hash(LoginCode::new(0).unwrap());

        assert_ne!(stored.as_bytes(), token.hash().as_bytes());
    }

    #[test]
    fn an_issued_code_has_6_digits() {
        for _ in 0..100 {
            let digits = issue_login_code().unwrap().to_string();

            assert_eq!(digits.len(), 6, "{digits}");
            assert!(
                digits.bytes().all(|digit| digit.is_ascii_digit()),
                "{digits}"
            );
        }
    }

    #[test]
    fn a_token_does_not_print_its_secret() {
        let token = LoginToken::generate().unwrap();

        assert_eq!(format!("{token:?}"), "LoginToken(..)");
    }
}

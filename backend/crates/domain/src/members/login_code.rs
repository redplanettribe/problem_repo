use std::fmt;

/// A **Login code**: the 6-digit number emailed to an address to prove that whoever is logging
/// in controls it (GLOSSARY.md, ADR 0012).
///
/// It is held only between being issued and being sent; storage keeps a [`LoginCodeHash`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LoginCode(u32);

impl LoginCode {
    /// How many codes there are: every number of 6 digits, leading zeros included.
    pub const COUNT: u32 = 1_000_000;

    /// The code whose digits spell `number`, or `None` when `number` has more than 6 digits.
    ///
    /// The caller draws `number` at random, so this value object stays pure.
    #[must_use]
    pub const fn new(number: u32) -> Option<Self> {
        if number < Self::COUNT {
            Some(Self(number))
        } else {
            None
        }
    }
}

/// The 6 digits a person reads in the email and types, leading zeros included.
impl fmt::Display for LoginCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:06}", self.0)
    }
}

/// Never prints the digits, so a code cannot reach a log through `{:?}`.
impl fmt::Debug for LoginCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoginCode(..)")
    }
}

/// What is stored of a **Login code**: a SHA-256 hash the adapter computes (ADR 0012).
///
/// The adapter hashes the code together with its attempt's secret token, so a leaked database
/// cannot be searched for the million possible codes. Here it is 32 opaque bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoginCodeHash([u8; 32]);

impl LoginCodeHash {
    /// The hash wrapping `hash`, which the adapter computed.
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_code_is_written_as_6_digits() {
        assert_eq!(LoginCode::new(123_456).unwrap().to_string(), "123456");
        assert_eq!(LoginCode::new(999_999).unwrap().to_string(), "999999");
    }

    #[test]
    fn a_code_keeps_its_leading_zeros() {
        assert_eq!(LoginCode::new(42).unwrap().to_string(), "000042");
        assert_eq!(LoginCode::new(0).unwrap().to_string(), "000000");
    }

    #[test]
    fn a_number_of_more_than_6_digits_is_not_a_code() {
        assert_eq!(LoginCode::new(1_000_000), None);
        assert_eq!(LoginCode::new(u32::MAX), None);
    }

    #[test]
    fn a_code_does_not_print_its_digits() {
        let code = LoginCode::new(123_456).unwrap();

        assert_eq!(format!("{code:?}"), "LoginCode(..)");
    }
}

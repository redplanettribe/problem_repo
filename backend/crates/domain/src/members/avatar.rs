//! A **Member's** **Avatar**: the key its one object is kept under (GLOSSARY.md). An **Avatar**
//! is not an **Image**: it belongs to the **Member**, not to a post, and goes with them.

use crate::images::is_written_key;

/// The key an **Avatar's** object is kept under, and which its address carries: 128 random
/// bits, written as 32 lowercase hexadecimal digits (spec #281, "Storing"). A new **Avatar** is
/// a new key, and the bytes under a key never change.
///
/// The bits come from the operating system's random source, which the `api` crate reaches; this
/// crate only writes them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AvatarKey(String);

impl AvatarKey {
    /// The key written from `bits`.
    #[must_use]
    pub fn from_bits(bits: u128) -> Self {
        Self(format!("{bits:032x}"))
    }

    /// The key an address or a row names, if `written` is one: exactly 32 lowercase
    /// hexadecimal digits, as [`Self::from_bits`] writes them. Anything else names no
    /// **Avatar**, and must never become part of an object's name.
    #[must_use]
    pub fn parse(written: &str) -> Option<Self> {
        is_written_key(written).then(|| Self(written.to_owned()))
    }

    /// The key as stored and as its address carries it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name of the object that holds the **Avatar**: `avatars/<key>.jpg`.
    #[must_use]
    pub fn object(&self) -> String {
        format!("avatars/{}.jpg", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_its_128_bits_in_32_lowercase_hex_digits() {
        assert_eq!(
            AvatarKey::from_bits(0xABCD).as_str(),
            "0000000000000000000000000000abcd"
        );
    }

    #[test]
    fn an_avatar_is_kept_as_one_object_under_avatars() {
        assert_eq!(
            AvatarKey::from_bits(0xABCD).object(),
            "avatars/0000000000000000000000000000abcd.jpg"
        );
    }

    #[test]
    fn a_written_key_is_parsed_back_to_the_same_key() {
        let key = AvatarKey::from_bits(u128::MAX);

        assert_eq!(AvatarKey::parse(key.as_str()), Some(key));
    }

    #[test]
    fn anything_but_32_lowercase_hex_digits_is_no_key() {
        for written in [
            "",
            "0000000000000000000000000000ABCD",
            "0000000000000000000000000000abc",
            "0000000000000000000000000000abcd.jpg",
            "../../images/0000000000000000000",
        ] {
            assert_eq!(AvatarKey::parse(written), None, "{written}");
        }
    }
}

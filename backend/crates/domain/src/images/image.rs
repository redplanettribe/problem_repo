//! An **Image** of a **Problem**: the key its objects are kept under and what the **Member**
//! said it shows.

use crate::images::{DESCRIPTION_CHARS_MAX, IMAGES_PER_PROBLEM_MAX};
use crate::problems::CapReached;
use crate::text::one_line;

/// The key an **Image's** two objects are kept under, and which its address carries: 128 random
/// bits, written as 32 lowercase hexadecimal digits (spec #281, "Storing"). A key never changes
/// and the bytes under it never change.
///
/// The bits come from the operating system's random source, which the `api` crate reaches; this
/// crate only writes them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageKey(String);

impl ImageKey {
    /// The key written from `bits`.
    #[must_use]
    pub fn from_bits(bits: u128) -> Self {
        Self(format!("{bits:032x}"))
    }

    /// The key an address names, if `written` is one: exactly 32 lowercase hexadecimal digits,
    /// as [`Self::from_bits`] writes them. Anything else names no **Image**, and must never
    /// become part of an object's name.
    #[must_use]
    pub fn parse(written: &str) -> Option<Self> {
        is_written_key(written).then(|| Self(written.to_owned()))
    }

    /// The key as stored and as its address carries it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name of the object that holds the version a **Problem's** page shows:
    /// `images/<key>/1600.jpg`.
    #[must_use]
    pub fn large_object(&self) -> String {
        format!("images/{}/1600.jpg", self.0)
    }

    /// The name of the object that holds the small version: `images/<key>/400.jpg`.
    #[must_use]
    pub fn small_object(&self) -> String {
        format!("images/{}/400.jpg", self.0)
    }
}

/// Whether `written` is a key as [`ImageKey::from_bits`] writes one: exactly 32 lowercase
/// hexadecimal digits. An **Avatar's** key is written the same way, so the rule is shared.
pub(crate) fn is_written_key(written: &str) -> bool {
    written.len() == 32
        && written
            .bytes()
            .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
}

/// A rule of an **Image** that was broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// The description, read as one line, had more than [`DESCRIPTION_CHARS_MAX`] characters.
    #[error("an Image's description must not be longer than 200 characters")]
    DescriptionTooLong,
}

/// What a **Member** typed to say what an **Image** shows, read as one line, as a title is:
/// `None` when it is blank, so the page gives the default alt text instead.
///
/// # Errors
///
/// [`ImageError::DescriptionTooLong`] past [`DESCRIPTION_CHARS_MAX`] characters.
pub fn image_description(typed: &str) -> Result<Option<String>, ImageError> {
    let description = one_line(typed);
    if description.chars().count() > DESCRIPTION_CHARS_MAX {
        return Err(ImageError::DescriptionTooLong);
    }
    Ok(Some(description).filter(|description| !description.is_empty()))
}

/// Why an **Image** is not added to a **Problem**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotAdded {
    /// No **Problem** the **Member** posted has the number, whoever else can see one there.
    NoProblem,
    /// The **Problem** is **Hidden**, so what a maintainer reviews does not grow under them.
    Hidden,
    /// The **Problem** already holds `IMAGES_PER_PROBLEM_MAX` **Images**.
    Full,
    /// A cap of the whole site or of the **Member** on uploads is reached
    /// ([`IMAGE_UPLOAD_CAPS`](crate::images::IMAGE_UPLOAD_CAPS)), with the wait until one more
    /// fits.
    CapReached(CapReached),
}

/// Whether one more **Image** may be added to a **Problem** of its **Member's**, as stored: it
/// is not **Hidden**, and it holds fewer than [`IMAGES_PER_PROBLEM_MAX`]. The one place the rule
/// is written, for the adapters that read the **Problem** and for its read.
///
/// # Errors
///
/// [`NotAdded::Hidden`] first, then [`NotAdded::Full`].
pub const fn judge_adding(hidden: bool, held: usize) -> Result<(), NotAdded> {
    if hidden {
        Err(NotAdded::Hidden)
    } else if held >= IMAGES_PER_PROBLEM_MAX {
        Err(NotAdded::Full)
    } else {
        Ok(())
    }
}

/// An **Image** as it is added to a **Problem**: its key, its description and the size of the
/// version its page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewImage {
    pub key: ImageKey,
    /// What the **Member** said it shows, or `None`.
    pub description: Option<String>,
    /// The width of the version kept at most `IMAGE_LARGE_SIDE`, in pixels.
    pub width: u32,
    /// Its height, in pixels.
    pub height: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_its_128_bits_in_32_lowercase_hex_digits() {
        assert_eq!(
            ImageKey::from_bits(0xABCD).as_str(),
            "0000000000000000000000000000abcd"
        );
        assert_eq!(ImageKey::from_bits(u128::MAX).as_str(), "f".repeat(32));
    }

    #[test]
    fn a_key_is_read_back_from_what_it_writes() {
        let key = ImageKey::from_bits(0x0123_4567_89ab_cdef);

        assert_eq!(ImageKey::parse(key.as_str()), Some(key));
    }

    #[test]
    fn only_32_lowercase_hexadecimal_digits_are_a_key() {
        let key = "0123456789abcdef0123456789abcdef";
        for not_a_key in [
            "",
            &key[1..],
            &format!("{key}0"),
            &key.to_uppercase(),
            "0123456789abcdef0123456789abcdeg",
            "../../avatars/0123456789abcdef0",
            "+123456789abcdef0123456789abcdef",
        ] {
            assert_eq!(ImageKey::parse(not_a_key), None, "{not_a_key:?}");
        }
    }

    #[test]
    fn an_images_two_objects_are_named_by_its_key_and_their_size() {
        let key = ImageKey::from_bits(1);

        assert_eq!(
            key.large_object(),
            "images/00000000000000000000000000000001/1600.jpg"
        );
        assert_eq!(
            key.small_object(),
            "images/00000000000000000000000000000001/400.jpg"
        );
    }

    #[test]
    fn a_problem_takes_an_image_until_it_holds_three() {
        assert_eq!(judge_adding(false, 0), Ok(()));
        assert_eq!(judge_adding(false, IMAGES_PER_PROBLEM_MAX - 1), Ok(()));
        assert_eq!(
            judge_adding(false, IMAGES_PER_PROBLEM_MAX),
            Err(NotAdded::Full)
        );
    }

    #[test]
    fn a_hidden_problem_takes_no_image_whatever_it_holds() {
        assert_eq!(judge_adding(true, 0), Err(NotAdded::Hidden));
        assert_eq!(
            judge_adding(true, IMAGES_PER_PROBLEM_MAX),
            Err(NotAdded::Hidden)
        );
    }

    #[test]
    fn a_description_is_read_as_one_line() {
        assert_eq!(
            image_description("  La vereda\r\nrota  "),
            Ok(Some("La vereda rota".to_owned()))
        );
    }

    #[test]
    fn a_blank_description_is_none() {
        assert_eq!(image_description(""), Ok(None));
        assert_eq!(image_description(" \n\t "), Ok(None));
    }

    #[test]
    fn a_description_may_have_200_characters_and_not_201() {
        let at_most = "ñ".repeat(DESCRIPTION_CHARS_MAX);
        let past = "ñ".repeat(DESCRIPTION_CHARS_MAX + 1);

        assert_eq!(image_description(&at_most), Ok(Some(at_most.clone())));
        assert_eq!(
            image_description(&past),
            Err(ImageError::DescriptionTooLong)
        );
    }
}

//! An **Image** of a **Problem**: the key its objects are kept under and what the **Member**
//! said it shows.

use crate::images::DESCRIPTION_CHARS_MAX;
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

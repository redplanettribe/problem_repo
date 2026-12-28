use crate::text::paragraphs;

/// The most characters the text of a **Comment** may have, counted after it is cleaned.
const MAX_CHARACTERS: usize = 2_000;

/// A rule of the text of a **Comment** that was broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommentTextError {
    /// The text was empty or held only whitespace.
    #[error("a Comment's text must not be blank")]
    Blank,
    /// The cleaned text had more than 2,000 characters.
    #[error("a Comment's text must not be longer than 2,000 characters")]
    TooLong,
}

/// What a **Member** types for a **Comment**, a **Reply** included, cleaned and held to its
/// rules: what writing one stores and what an edit writes over it, so the two cannot drift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentText(String);

impl CommentText {
    /// The text `typed`, cleaned as the description of a **Problem** is, and counted after that,
    /// in characters, so what is refused is what would have been stored.
    ///
    /// # Errors
    ///
    /// [`CommentTextError`] when the text is blank or too long.
    pub fn new(typed: &str) -> Result<Self, CommentTextError> {
        let text = paragraphs(typed);
        if text.is_empty() {
            return Err(CommentTextError::Blank);
        }
        if text.chars().count() > MAX_CHARACTERS {
            return Err(CommentTextError::TooLong);
        }
        Ok(Self(text))
    }

    /// The text, cleaned, as it is stored.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(typed: &str) -> Result<String, CommentTextError> {
        CommentText::new(typed).map(|text| text.as_str().to_owned())
    }

    #[test]
    fn a_blank_text_is_refused() {
        for blank in ["", " ", "\r\n\t\n", "\u{a0}"] {
            assert_eq!(
                cleaned(blank),
                Err(CommentTextError::Blank),
                "typed {blank:?}"
            );
        }
    }

    #[test]
    fn a_text_of_2000_characters_is_accepted_and_one_of_2001_is_refused() {
        let longest = "ñ".repeat(2_000);

        assert_eq!(cleaned(&longest), Ok(longest.clone()));
        assert_eq!(
            cleaned(&format!("{longest}a")),
            Err(CommentTextError::TooLong)
        );
    }

    #[test]
    fn the_characters_are_counted_after_cleaning() {
        let half = "a".repeat(999);

        assert_eq!(
            cleaned(&format!("\n {half} \r\n\r\n\r\n\r\n{half}  \n")),
            Ok(format!("{half}\n\n{half}"))
        );
    }

    #[test]
    fn paragraphs_are_kept_as_a_description_keeps_them() {
        assert_eq!(
            cleaned(" Lo probé ayer.  \r\nFunciona:\r\n  1. abrir\r\n\r\n\r\n\r\nGracias. "),
            Ok("Lo probé ayer.\nFunciona:\n  1. abrir\n\nGracias.".to_owned())
        );
    }
}

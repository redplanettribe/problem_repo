use super::{WhereToUse, WhereToUseError};
use crate::text::{one_line, paragraphs};

/// The most characters a name may have, counted after it is cleaned.
const MAX_NAME_CHARACTERS: usize = 120;

/// The most characters a description may have, counted after it is cleaned.
const MAX_DESCRIPTION_CHARACTERS: usize = 5_000;

/// A rule about the text of a **Solution** that was broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SolutionError {
    /// The name was empty or held only whitespace.
    #[error("a Solution's name must not be blank")]
    BlankName,
    /// The cleaned name had more than 120 characters.
    #[error("a Solution's name must not be longer than 120 characters")]
    NameTooLong,
    /// The description was empty or held only whitespace.
    #[error("a Solution's description must not be blank")]
    BlankDescription,
    /// The cleaned description had more than 5,000 characters.
    #[error("a Solution's description must not be longer than 5,000 characters")]
    DescriptionTooLong,
    /// **Where to use it** broke one of its own rules.
    #[error(transparent)]
    WhereToUse(#[from] WhereToUseError),
}

/// What a **Member** types for a **Solution** besides its **Repository**: its name, its
/// description and **Where to use it**, cleaned and held to their rules. It is what posting
/// stores and what an edit writes over it, so the two cannot drift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionText {
    name: String,
    description: String,
    where_to_use: Option<WhereToUse>,
}

impl SolutionText {
    /// The text typed, the name cleaned as a **Problem's** title and the description as a
    /// **Problem's**, each counted after it is cleaned. A blank **Where to use it** is none.
    ///
    /// # Errors
    ///
    /// [`SolutionError`] naming the first rule broken: of the name, then of the description,
    /// then of **Where to use it**.
    pub fn new(
        name: &str,
        description: &str,
        where_to_use: Option<&str>,
    ) -> Result<Self, SolutionError> {
        let name = one_line(name);
        if name.is_empty() {
            return Err(SolutionError::BlankName);
        }
        if name.chars().count() > MAX_NAME_CHARACTERS {
            return Err(SolutionError::NameTooLong);
        }
        let description = paragraphs(description);
        if description.is_empty() {
            return Err(SolutionError::BlankDescription);
        }
        if description.chars().count() > MAX_DESCRIPTION_CHARACTERS {
            return Err(SolutionError::DescriptionTooLong);
        }
        let where_to_use = WhereToUse::new(where_to_use.unwrap_or_default())?;
        Ok(Self {
            name,
            description,
            where_to_use,
        })
    }

    /// The name, cleaned.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The description, cleaned.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// **Where to use it**, if there is somewhere.
    #[must_use]
    pub const fn where_to_use(&self) -> Option<&WhereToUse> {
        self.where_to_use.as_ref()
    }

    /// Whether this text is exactly what is stored as `name`, `description` and `where_to_use`,
    /// so writing it would change nothing.
    #[must_use]
    pub fn is_stored_as(&self, name: &str, description: &str, where_to_use: Option<&str>) -> bool {
        self.name == name
            && self.description == description
            && self.where_to_use().map(WhereToUse::as_str) == where_to_use
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "Mapa de farmacias";
    const DESCRIPTION: &str = "Shows which pharmacy is open tonight.";

    fn named(name: &str) -> Result<String, SolutionError> {
        SolutionText::new(name, DESCRIPTION, None).map(|text| text.name().to_owned())
    }

    fn described(description: &str) -> Result<String, SolutionError> {
        SolutionText::new(NAME, description, None).map(|text| text.description().to_owned())
    }

    fn used_at(where_to_use: Option<&str>) -> Result<Option<String>, SolutionError> {
        SolutionText::new(NAME, DESCRIPTION, where_to_use).map(|text| {
            text.where_to_use()
                .map(|address| address.as_str().to_owned())
        })
    }

    #[test]
    fn a_name_is_cleaned_as_a_problems_title_is() {
        assert_eq!(
            named("  Mapa  de\tfarmacias\r\nde\u{a0}\u{3000}turno \n"),
            Ok("Mapa de farmacias de turno".to_owned())
        );
    }

    #[test]
    fn a_blank_name_is_refused() {
        for blank in ["", " ", " \t\r\n ", "\u{a0}"] {
            assert_eq!(
                named(blank),
                Err(SolutionError::BlankName),
                "name {blank:?}"
            );
        }
    }

    #[test]
    fn a_name_of_120_characters_is_accepted_and_one_of_121_is_refused() {
        let longest = "ñ".repeat(120);

        assert_eq!(named(&format!("  {longest}  ")), Ok(longest));
        assert_eq!(named(&"ñ".repeat(121)), Err(SolutionError::NameTooLong));
    }

    #[test]
    fn a_description_is_cleaned_as_a_problems_is() {
        assert_eq!(
            described("\r\n One.  \r\n  Two.\r\n\r\n \r\n\r\nThree. \n"),
            Ok("One.\n  Two.\n\nThree.".to_owned())
        );
    }

    #[test]
    fn a_blank_description_is_refused() {
        for blank in ["", " ", "\n\n", " \t\r\n ", "\u{a0}"] {
            assert_eq!(
                described(blank),
                Err(SolutionError::BlankDescription),
                "description {blank:?}"
            );
        }
    }

    #[test]
    fn a_description_of_5000_characters_is_accepted_and_one_of_5001_is_refused() {
        let longest = "ñ".repeat(5_000);

        assert_eq!(described(&format!("\n\n{longest}  \n")), Ok(longest));
        assert_eq!(
            described(&"ñ".repeat(5_001)),
            Err(SolutionError::DescriptionTooLong)
        );
    }

    #[test]
    fn a_text_is_stored_as_what_it_cleans_to_and_not_as_anything_else() {
        let Ok(text) = SolutionText::new(&format!("  {NAME} "), DESCRIPTION, Some("Example.org"))
        else {
            panic!("the text keeps every rule");
        };
        let address = Some("https://example.org");

        assert!(text.is_stored_as(NAME, DESCRIPTION, address));
        assert!(!text.is_stored_as("Another name", DESCRIPTION, address));
        assert!(!text.is_stored_as(NAME, "Another description.", address));
        assert!(!text.is_stored_as(NAME, DESCRIPTION, None));
        assert!(!text.is_stored_as(NAME, DESCRIPTION, Some("https://example.org/mapa")));
    }

    #[test]
    fn where_to_use_it_is_optional() {
        assert_eq!(used_at(None), Ok(None));
        assert_eq!(used_at(Some("  ")), Ok(None));
    }

    #[test]
    fn where_to_use_it_is_held_to_its_own_rules() {
        assert_eq!(
            used_at(Some("Example.org/mapa")),
            Ok(Some("https://example.org/mapa".to_owned()))
        );
        assert_eq!(
            used_at(Some("http://example.org")),
            Err(SolutionError::WhereToUse(WhereToUseError::NotHttps))
        );
    }
}

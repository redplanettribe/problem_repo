//! The words a person searches, as search reads them (spec #268).

/// The most characters of a search that are searched; the rest is dropped without an error, so
/// a slip that pastes a long text does not break the page.
pub const SEARCHED_WORDS_MAX: usize = 100;

/// `typed` as search reads it: control characters and line breaks made spaces, every run of
/// spaces made one, the ends trimmed, and the result cut to its first [`SEARCHED_WORDS_MAX`]
/// characters, never inside one. A cut that ends on a space drops it, so the words read the same
/// as the API answers them. Words that clean to nothing are an empty text, not an error.
#[must_use]
pub fn searched_words(typed: &str) -> String {
    let spaced: String = typed
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let one_line = super::one_line(&spaced);
    let cut: String = one_line.chars().take(SEARCHED_WORDS_MAX).collect();
    cut.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_become_spaces() {
        assert_eq!(
            searched_words("agua\r\npotable\nQuito"),
            "agua potable Quito"
        );
    }

    #[test]
    fn control_characters_become_spaces() {
        assert_eq!(
            searched_words("agua\u{0}potable\u{1b}Quito\u{7f}sur"),
            "agua potable Quito sur"
        );
    }

    #[test]
    fn runs_of_spaces_collapse_into_one() {
        assert_eq!(searched_words("agua   \t potable"), "agua potable");
    }

    #[test]
    fn the_ends_are_trimmed() {
        assert_eq!(searched_words("  \u{0}vidrio\t\n "), "vidrio");
    }

    #[test]
    fn a_hundred_characters_are_kept_and_the_hundred_and_first_is_not() {
        let hundred = "a".repeat(SEARCHED_WORDS_MAX);

        assert_eq!(searched_words(&hundred), hundred);
        assert_eq!(searched_words(&format!("{hundred}b")), hundred);
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        let hundred = "ñ".repeat(SEARCHED_WORDS_MAX);

        let cleaned = searched_words(&format!("{hundred}ñ"));

        assert_eq!(cleaned, hundred);
        assert_eq!(cleaned.chars().count(), SEARCHED_WORDS_MAX);
    }

    #[test]
    fn a_cut_after_a_space_drops_it() {
        let words = format!("{} vidrio", "a".repeat(SEARCHED_WORDS_MAX - 1));

        assert_eq!(searched_words(&words), "a".repeat(SEARCHED_WORDS_MAX - 1));
    }

    #[test]
    fn the_hundred_characters_are_counted_after_the_cleaning() {
        let words = format!("  {}", "a".repeat(SEARCHED_WORDS_MAX));

        assert_eq!(searched_words(&words), "a".repeat(SEARCHED_WORDS_MAX));
    }

    #[test]
    fn words_that_clean_to_nothing_are_nothing() {
        assert_eq!(searched_words(" \t\r\n\u{0}\u{a0}"), "");
        assert_eq!(searched_words(""), "");
    }
}

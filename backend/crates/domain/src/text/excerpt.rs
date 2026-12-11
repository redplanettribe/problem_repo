//! The excerpt of a post's description, shown in a list and as a page's description.

/// The most characters of the description an excerpt keeps, before its "…".
const MAX_CHARACTERS: usize = 280;

/// What ends an excerpt that was cut.
const ELLIPSIS: char = '…';

/// The excerpt of a description: the first 280 characters of it, read as one line.
///
/// Line breaks and runs of whitespace are first collapsed to one space, and whitespace at
/// either end is dropped. A description of 280 characters or fewer is then returned whole;
/// a longer one is cut at the last word boundary within its first 280 characters (or at 280
/// when its first word is longer) and ends in "…". Characters are counted as characters, not
/// bytes.
#[must_use]
pub fn excerpt(description: &str) -> String {
    let one_line = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((cut, _)) = one_line.char_indices().nth(MAX_CHARACTERS) else {
        return one_line;
    };
    let (kept, rest) = one_line.split_at(cut);
    let ends_a_word = rest.starts_with(' ');
    let kept = match kept.rfind(' ') {
        Some(last_space) if !ends_a_word => &kept[..last_space],
        _ => kept,
    };
    format!("{}{ELLIPSIS}", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` words of 9 letters, each followed by a space but the last: 10 characters a word.
    fn words(count: usize) -> String {
        vec!["abcdefghi"; count].join(" ")
    }

    #[test]
    fn a_short_description_is_returned_whole_with_no_ellipsis() {
        assert_eq!(excerpt("No hay agua."), "No hay agua.");
    }

    #[test]
    fn a_description_of_exactly_280_characters_is_returned_whole_with_no_ellipsis() {
        let description = format!("{} abcdefghi", words(27));

        assert_eq!(description.chars().count(), 279);
        assert_eq!(excerpt(&description), description);
        let description = format!("{description}j");
        assert_eq!(excerpt(&description), description);
    }

    #[test]
    fn a_long_description_is_cut_at_a_word_boundary_within_280_characters_and_ends_in_an_ellipsis()
    {
        // 28 words fill 279 characters; the 29th word would cross 280.
        let description = format!("{} siguiente palabra", words(28));

        assert_eq!(excerpt(&description), format!("{}…", words(28)));
    }

    #[test]
    fn a_word_that_ends_exactly_at_280_characters_is_kept() {
        let description = format!("{}j y más", words(28));

        assert_eq!(description.chars().nth(280), Some(' '));
        assert_eq!(excerpt(&description), format!("{}j…", words(28)));
    }

    #[test]
    fn a_first_word_longer_than_280_characters_is_cut_at_280() {
        let description = "a".repeat(300);

        assert_eq!(excerpt(&description), format!("{}…", "a".repeat(280)));
    }

    #[test]
    fn line_breaks_become_spaces() {
        assert_eq!(
            excerpt("Primer párrafo.\n\nSegundo párrafo.\r\nTercera línea."),
            "Primer párrafo. Segundo párrafo. Tercera línea."
        );
    }

    #[test]
    fn runs_of_whitespace_are_collapsed_to_one_space_and_dropped_at_either_end() {
        assert_eq!(excerpt("  No   hay\t\tagua.  "), "No hay agua.");
    }

    #[test]
    fn collapsing_whitespace_comes_before_counting() {
        let description = format!("{}\n\n\n\n\nfin", words(27));

        assert_eq!(excerpt(&description), format!("{} fin", words(27)));
    }

    #[test]
    fn characters_are_counted_as_characters_not_bytes() {
        // 28 words of 10 characters but 20 bytes each: 280 characters, 560 bytes.
        let description = vec!["ñññññññññ"; 28].join(" ") + " ";

        assert_eq!(excerpt(&description), vec!["ñññññññññ"; 28].join(" "));
        let longer = format!("{description}más");
        assert_eq!(
            excerpt(&longer),
            format!("{}…", vec!["ñññññññññ"; 28].join(" "))
        );
    }

    #[test]
    fn an_excerpt_never_ends_in_a_space_before_its_ellipsis() {
        let description = format!("{}  {}", words(28), words(5));

        assert!(!excerpt(&description).ends_with(" …"));
    }
}

//! The slug of a post's address (ADR 0018).

use super::fold_all;

/// The longest a slug may be, in characters.
const MAX_CHARACTERS: usize = 60;

/// The slug of a post's address, derived from its current title (ADR 0018).
///
/// The title is folded as a **Username** is (ADR 0013); every run of anything that is not `a`
/// to `z` or `0` to `9` becomes one hyphen, with none at either end; the result is cut at a
/// word boundary to at most 60 characters, or at 60 if its first word is longer.
///
/// A title that leaves nothing usable (only punctuation, emoji or another script) gives an
/// empty slug, and the address is then the bare number. The slug is never stored, so it is
/// derived again on every read and follows the title when it is edited.
#[must_use]
pub fn slug(title: &str) -> String {
    let folded = fold_all(title);
    let mut words = folded
        .split(|character: char| !is_kept(character))
        .filter(|word| !word.is_empty());
    let Some(first) = words.next() else {
        return String::new();
    };
    // Every kept character is ASCII, so a byte index is a character index from here on.
    let mut joined = first[..first.len().min(MAX_CHARACTERS)].to_owned();
    for word in words {
        if joined.len() + 1 + word.len() > MAX_CHARACTERS {
            break;
        }
        joined.push('-');
        joined.push_str(word);
    }
    joined
}

/// Whether a folded character stays in a slug: `a` to `z` and `0` to `9`, nothing else.
const fn is_kept(character: char) -> bool {
    character.is_ascii_lowercase() || character.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_and_the_n_tilde_are_folded_as_a_username_is() {
        assert_eq!(slug("Niños sin Agua"), "ninos-sin-agua");
    }

    #[test]
    fn punctuation_and_runs_of_spaces_become_one_hyphen() {
        assert_eq!(slug("¿Agua,   luz y gas?  ¡Ya!"), "agua-luz-y-gas-ya");
        assert_eq!(slug("calle - 10 / norte"), "calle-10-norte");
        assert_eq!(slug("línea\nnueva\tde bus"), "linea-nueva-de-bus");
    }

    #[test]
    fn a_slug_has_no_hyphen_at_either_end() {
        assert_eq!(slug("  ...¿Por qué?  "), "por-que");
        assert_eq!(slug("-guion-"), "guion");
    }

    #[test]
    fn digits_are_kept() {
        assert_eq!(slug("Bus 24 sin parada"), "bus-24-sin-parada");
    }

    #[test]
    fn a_title_that_starts_with_a_digit_keeps_it() {
        assert_eq!(slug("3 calles sin luz"), "3-calles-sin-luz");
    }

    #[test]
    fn a_letter_outside_a_to_z_after_folding_separates_words() {
        assert_eq!(slug("Garçon straße"), "gar-on-stra-e");
    }

    #[test]
    fn a_slug_of_exactly_60_characters_is_kept_whole() {
        let title = "abcdefghij abcdefghij abcdefghij abcdefghij abcdefghij abcde";

        assert_eq!(slug(title).chars().count(), 60);
        assert_eq!(
            slug(title),
            "abcdefghij-abcdefghij-abcdefghij-abcdefghij-abcdefghij-abcde"
        );
    }

    #[test]
    fn a_slug_of_61_characters_is_cut_at_the_last_word_boundary() {
        let title = "abcdefghij abcdefghij abcdefghij abcdefghij abcdefghij abcdef";

        assert_eq!(
            slug(title),
            "abcdefghij-abcdefghij-abcdefghij-abcdefghij-abcdefghij"
        );
    }

    #[test]
    fn a_slug_cut_at_a_word_boundary_ignores_punctuation_after_the_cut() {
        let title = "abcdefghij abcdefghij abcdefghij abcdefghij abcdefghij abcde, más";

        assert_eq!(
            slug(title),
            "abcdefghij-abcdefghij-abcdefghij-abcdefghij-abcdefghij-abcde"
        );
    }

    #[test]
    fn one_word_longer_than_60_characters_is_cut_at_60() {
        let word = "a".repeat(70);

        assert_eq!(slug(&word), "a".repeat(60));
        assert_eq!(slug(&format!("{word} corto")), "a".repeat(60));
    }

    #[test]
    fn a_title_of_only_punctuation_gives_an_empty_slug() {
        assert_eq!(slug("¿?¡! ... ---"), "");
    }

    #[test]
    fn a_title_of_only_emoji_gives_an_empty_slug() {
        assert_eq!(slug("😀💧🚰"), "");
    }

    #[test]
    fn a_title_in_another_script_gives_an_empty_slug() {
        assert_eq!(slug("Нет воды"), "");
        assert_eq!(slug("没有水"), "");
    }

    #[test]
    fn an_empty_title_gives_an_empty_slug() {
        assert_eq!(slug(""), "");
    }
}

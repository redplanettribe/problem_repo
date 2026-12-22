use std::collections::BTreeSet;

use crate::text::{fold, fold_all, one_line};

/// The fewest characters a **Tag** may have, counted after it is cleaned.
const MIN_TAG_CHARACTERS: usize = 2;

/// The most characters a **Tag** may have, counted after it is cleaned.
const MAX_TAG_CHARACTERS: usize = 30;

/// The most **Tags** a post carries, a **Problem** or a **Solution** (ADR 0026, ADR 0027).
pub const MAX_TAGS: usize = 6;

/// A rule of a post's **Tags** that was broken.
///
/// Every rule of a **Tag's** shape answers the one [`TagError::OutOfShape`]: the form tells the
/// person which **Tag** to fix and the rules it must keep, not which rule it broke.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TagError {
    /// A **Tag** is too short or too long, holds a character outside the allowed ones, does
    /// not begin and end with a letter or a digit, or holds two hyphens together or a hyphen
    /// beside a space. `tag` is the first such **Tag** of the field, cleaned but not lowercased,
    /// as the person typed it.
    #[error("the Tag {tag:?} is out of shape")]
    OutOfShape {
        /// The **Tag** out of shape.
        tag: String,
    },
    /// A **Tag** a maintainer refused, or one merged into a refused one. `tag` is the first
    /// such **Tag** of the field, as the site would display it. The person is not told why.
    #[error("the Tag {tag:?} is not available")]
    Unavailable {
        /// The **Tag** refused.
        tag: String,
    },
    /// The field holds more than six **Tags** once repeats are merged and merged **Tags** are
    /// followed to their target.
    #[error("a post carries at most six Tags")]
    TooMany,
}

/// A word or short phrase the **Member** who posted a **Problem** or a **Solution** attaches
/// to it (GLOSSARY.md, ADR 0026, ADR 0027). Both kinds draw on one pool.
///
/// Two **Tags** that differ only in capitals or accents are the same **Tag**, by the folding of
/// ADR 0013, so equality and hashing use the folded form alone. "la floresta" and
/// "la-floresta" fold apart and stay two **Tags**: merging them is a maintainer's command.
#[derive(Debug, Clone)]
pub struct Tag {
    display: String,
    folded: String,
}

impl Tag {
    /// The **Tag** a person typed, cleaned, if it has a **Tag's** shape.
    ///
    /// The text is trimmed and every inner run of whitespace becomes one space, as a title is.
    /// It must then have 2 to 30 characters; hold only the letters `a` to `z`, `á é í ó ú ü ñ`
    /// and their capitals, digits, spaces and hyphens; begin and end with a letter or a digit;
    /// and never hold two hyphens together nor a hyphen beside a space. The letters are exactly
    /// the ones the fold knows, so two **Tags** never differ by a letter it does not reach, and
    /// a `#` is refused like any other character.
    ///
    /// # Errors
    ///
    /// [`TagError::OutOfShape`] naming the cleaned text, when it breaks any of those rules.
    pub fn new(typed: &str) -> Result<Self, TagError> {
        let cleaned = one_line(typed);
        if !has_shape(&cleaned) {
            return Err(TagError::OutOfShape { tag: cleaned });
        }
        Ok(Self {
            // Lowercased here, never in SQL: production's databases run the `C` locale, which
            // does not lowercase an accented capital.
            display: cleaned.to_lowercase(),
            folded: fold_all(&cleaned),
        })
    }

    /// How the site shows the **Tag**: lowercase, as first written.
    #[must_use]
    pub fn display(&self) -> &str {
        &self.display
    }

    /// The form the **Tag** is unique on: lowercased, accents removed, ñ read as n.
    #[must_use]
    pub fn folded(&self) -> &str {
        &self.folded
    }
}

impl PartialEq for Tag {
    fn eq(&self, other: &Self) -> bool {
        self.folded == other.folded
    }
}

impl Eq for Tag {}

impl std::hash::Hash for Tag {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.folded.hash(state);
    }
}

impl std::fmt::Display for Tag {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.display)
    }
}

/// The **Tags** of one post: no two alike, six at most, in the order first written.
///
/// Each remembers whether the form reached it by following a merge a maintainer recorded, as
/// [`TagRulings::judge`](crate::problems::TagRulings::judge) follows one: such a Tag is free of
/// the cap on new Tags whether or not it has a row yet (spec #311, ADR 0019).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    tags: Vec<Tag>,
    /// The folded forms of the **Tags** reached by following a merge.
    merge_targets: BTreeSet<String>,
}

impl Tags {
    /// The **Tags** of the field a person types them in, separated by commas.
    ///
    /// Each piece is cleaned as [`Tag::new`] cleans it and an empty piece is dropped, so a
    /// blank field is no **Tags**. Every piece is judged for shape before the **Tags** are
    /// counted, so a person is told of a **Tag** to fix before being told to remove one.
    ///
    /// # Errors
    ///
    /// [`TagError::OutOfShape`] naming the first piece out of shape, else what [`Tags::new`]
    /// answers.
    pub fn from_field(field: &str) -> Result<Self, TagError> {
        Self::new(Self::typed(field)?)
    }

    /// Every **Tag** of the field, cleaned as [`Tags::from_field`] cleans them, in the order
    /// typed, repeats and all: what is judged against the refusals and merges maintainers
    /// recorded (see [`TagRulings`](crate::problems::TagRulings)) before the six are counted.
    ///
    /// # Errors
    ///
    /// [`TagError::OutOfShape`] naming the first piece out of shape.
    pub fn typed(field: &str) -> Result<Vec<Tag>, TagError> {
        field
            .split(',')
            .filter(|piece| !one_line(piece).is_empty())
            .map(Tag::new)
            .collect()
    }

    /// `tags` with each repeat merged into the first that folds alike, which keeps its
    /// spelling, without complaint. None is marked as reached by a merge: only
    /// [`TagRulings::judge`](crate::problems::TagRulings::judge) marks them, so a form's Tags
    /// are built there.
    ///
    /// The six are counted after the merge, so the caller that follows a merged **Tag** to its
    /// target (spec #311) counts what the post would carry by building these again.
    ///
    /// # Errors
    ///
    /// [`TagError::TooMany`] when more than six remain.
    pub fn new(tags: impl IntoIterator<Item = Tag>) -> Result<Self, TagError> {
        let mut kept: Vec<Tag> = Vec::new();
        for tag in tags {
            if !kept.contains(&tag) {
                kept.push(tag);
            }
        }
        if kept.len() > MAX_TAGS {
            return Err(TagError::TooMany);
        }
        Ok(Self {
            tags: kept,
            merge_targets: BTreeSet::new(),
        })
    }

    /// These **Tags**, those of `targets` that they hold marked as reached by following a
    /// merge.
    #[must_use]
    pub(crate) fn reached_by_merge<'a>(
        mut self,
        targets: impl IntoIterator<Item = &'a Tag>,
    ) -> Self {
        for target in targets {
            if self.tags.contains(target) {
                self.merge_targets.insert(target.folded().to_owned());
            }
        }
        self
    }

    /// The **Tags**, in the order first written.
    #[must_use]
    pub fn as_slice(&self) -> &[Tag] {
        &self.tags
    }

    /// The **Tags** the cap on new Tags may count when they have no row: those typed as they
    /// are, in the order first written. A Tag the form reached by following a merge is never
    /// counted, even when it was also typed as it is.
    pub fn countable(&self) -> impl Iterator<Item = &Tag> {
        self.tags.iter().filter(|tag| self.counts(tag.folded()))
    }

    /// Whether the **Tag** folded as `folded` is one of these and the cap on new Tags may
    /// count it, as [`Tags::countable`] answers.
    #[must_use]
    pub fn counts(&self, folded: &str) -> bool {
        !self.merge_targets.contains(folded) && self.tags.iter().any(|tag| tag.folded() == folded)
    }
}

fn has_shape(cleaned: &str) -> bool {
    let characters = cleaned.chars().count();
    (MIN_TAG_CHARACTERS..=MAX_TAG_CHARACTERS).contains(&characters)
        && cleaned.chars().all(is_allowed)
        && cleaned.starts_with(is_letter_or_digit)
        && cleaned.ends_with(is_letter_or_digit)
        && !["--", "- ", " -"]
            .iter()
            .any(|together| cleaned.contains(together))
}

fn is_allowed(character: char) -> bool {
    is_letter_or_digit(character) || character == ' ' || character == '-'
}

/// Whether `character` is a digit or a letter the fold knows, in either case.
fn is_letter_or_digit(character: char) -> bool {
    fold(character).is_ascii_lowercase() || character.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(typed: &str) -> Option<TagError> {
        Tag::new(typed).err()
    }

    fn out_of_shape(tag: &str) -> Option<TagError> {
        Some(TagError::OutOfShape {
            tag: tag.to_owned(),
        })
    }

    fn displayed(field: &str) -> Result<Vec<String>, TagError> {
        Tags::from_field(field).map(|tags| {
            tags.as_slice()
                .iter()
                .map(|tag| tag.display().to_owned())
                .collect()
        })
    }

    #[test]
    fn a_tag_of_2_characters_passes() {
        assert_eq!(refusal("ab"), None);
        assert_eq!(refusal("ñú"), None);
    }

    #[test]
    fn a_tag_of_1_character_is_refused() {
        assert_eq!(refusal("a"), out_of_shape("a"));
    }

    #[test]
    fn a_tag_of_30_characters_passes() {
        assert_eq!(refusal("abcdefghijklmnopqrstuvwxyz1234"), None);
        assert_eq!(refusal(&"ñ".repeat(30)), None);
    }

    #[test]
    fn a_tag_of_31_characters_is_refused() {
        let typed = "abcdefghijklmnopqrstuvwxyz12345";

        assert_eq!(refusal(typed), out_of_shape(typed));
    }

    #[test]
    fn a_tag_is_counted_after_its_spaces_are_cleaned() {
        assert_eq!(refusal("  a  "), out_of_shape("a"));
        assert_eq!(refusal(&format!("  {}  ", "a".repeat(30))), None);
    }

    #[test]
    fn a_tag_may_use_every_letter_the_fold_knows_in_either_case() {
        for typed in [
            "abcdefghijklm",
            "nopqrstuvwxyz",
            "ABCDEFGHIJKLM",
            "NOPQRSTUVWXYZ",
            "áéíóúüñ",
            "ÁÉÍÓÚÜÑ",
        ] {
            assert_eq!(refusal(typed), None, "Tag {typed:?}");
        }
    }

    #[test]
    fn a_tag_may_use_digits_single_spaces_and_hyphens() {
        for typed in ["0123456789", "linea 2", "bus-24", "av 6 de diciembre", "24"] {
            assert_eq!(refusal(typed), None, "Tag {typed:?}");
        }
    }

    #[test]
    fn a_tag_with_a_hash_is_refused() {
        for typed in ["#buses", "bu#ses", "buses#"] {
            assert_eq!(refusal(typed), out_of_shape(typed), "Tag {typed:?}");
        }
    }

    #[test]
    fn a_tag_with_any_other_character_is_refused() {
        for typed in [
            "bus_24",
            "bus.24",
            "bus/24",
            "@buses",
            "buses!",
            "¿buses?",
            "bus'24",
            "bus&metro",
            "buses😀",
            "автобус",
            // Digits of other scripts are not digits here.
            "bus١٢",
        ] {
            assert_eq!(refusal(typed), out_of_shape(typed), "Tag {typed:?}");
        }
    }

    #[test]
    fn a_tag_with_a_letter_the_fold_does_not_know_is_refused() {
        for typed in [
            "français",
            "àvila",
            "straße",
            "ça va",
            "øster",
            // A decomposed accent (e followed by U+0301) is not the letter é.
            "cafe\u{301}",
        ] {
            assert_eq!(refusal(typed), out_of_shape(typed), "Tag {typed:?}");
        }
    }

    #[test]
    fn a_tag_that_begins_or_ends_with_a_hyphen_is_refused() {
        for typed in ["-buses", "buses-", "-buses-"] {
            assert_eq!(refusal(typed), out_of_shape(typed), "Tag {typed:?}");
        }
    }

    #[test]
    fn a_tag_that_begins_or_ends_with_a_space_once_cleaned_cannot_exist() {
        assert_eq!(
            Tag::new("  la floresta ").map(|tag| tag.display().to_owned()),
            Ok("la floresta".to_owned())
        );
    }

    #[test]
    fn a_tag_with_two_hyphens_together_is_refused() {
        assert_eq!(refusal("bus--24"), out_of_shape("bus--24"));
    }

    #[test]
    fn a_tag_with_a_hyphen_beside_a_space_is_refused() {
        for typed in ["bus -24", "bus- 24", "bus - 24"] {
            assert_eq!(refusal(typed), out_of_shape(typed), "Tag {typed:?}");
        }
    }

    #[test]
    fn runs_of_spaces_in_a_tag_become_one() {
        assert_eq!(
            Tag::new("la   floresta").map(|tag| tag.display().to_owned()),
            Ok("la floresta".to_owned())
        );
        assert_eq!(
            Tag::new("la \t floresta").map(|tag| tag.display().to_owned()),
            Ok("la floresta".to_owned())
        );
    }

    #[test]
    fn a_refusal_names_the_tag_cleaned_but_as_written() {
        assert_eq!(refusal("  La   Flo#resta "), out_of_shape("La Flo#resta"));
    }

    #[test]
    fn a_tag_is_displayed_in_lowercase_as_written() {
        let tag = Tag::new("CICLOVÍA Ñu");

        assert_eq!(tag.as_ref().map(Tag::display), Ok("ciclovía ñu"));
        assert_eq!(tag.map(|tag| tag.to_string()), Ok("ciclovía ñu".to_owned()));
    }

    #[test]
    fn a_tag_folds_as_a_username_does() {
        assert_eq!(
            Tag::new("CICLOVÍA Ñu").map(|tag| tag.folded().to_owned()),
            Ok("ciclovia nu".to_owned())
        );
    }

    #[test]
    fn two_tags_that_differ_only_in_capitals_or_accents_are_one_tag() {
        assert_eq!(Tag::new("Ciclovía").ok(), Tag::new("ciclovia").ok());
        assert_eq!(Tag::new("Ciclovía").ok(), Tag::new("CICLOVÍA").ok());
        assert_ne!(Tag::new("Ciclovía").ok(), Tag::new("ciclovias").ok());
    }

    #[test]
    fn a_space_and_a_hyphen_make_two_tags() {
        assert_ne!(Tag::new("la floresta").ok(), Tag::new("la-floresta").ok());
        assert_eq!(
            displayed("la floresta, la-floresta"),
            Ok(vec!["la floresta".to_owned(), "la-floresta".to_owned()])
        );
    }

    #[test]
    fn the_field_splits_on_commas_and_cleans_each_piece() {
        assert_eq!(
            displayed("ciclovía,  la   floresta ,Buses"),
            Ok(vec![
                "ciclovía".to_owned(),
                "la floresta".to_owned(),
                "buses".to_owned()
            ])
        );
    }

    #[test]
    fn the_field_drops_empty_pieces() {
        assert_eq!(
            displayed(",buses,, ,\t,metro,"),
            Ok(vec!["buses".to_owned(), "metro".to_owned()])
        );
    }

    #[test]
    fn the_tags_typed_keep_their_order_and_repeats() {
        assert_eq!(
            Tags::typed(" Basura, ,metro, basura").map(|typed| typed
                .iter()
                .map(|tag| tag.display().to_owned())
                .collect::<Vec<_>>()),
            Ok(vec![
                "basura".to_owned(),
                "metro".to_owned(),
                "basura".to_owned()
            ])
        );
        assert_eq!(
            Tags::typed("buses, #metro"),
            Err(TagError::OutOfShape {
                tag: "#metro".to_owned()
            })
        );
    }

    #[test]
    fn a_blank_field_is_no_tags() {
        for field in ["", "  ", " , ,"] {
            assert_eq!(Tags::from_field(field), Ok(Tags::default()), "{field:?}");
        }
    }

    #[test]
    fn spellings_of_one_tag_are_merged_keeping_the_first_without_complaint() {
        assert_eq!(
            displayed("Ciclovía, buses, ciclovia, CICLOVÍA"),
            Ok(vec!["ciclovía".to_owned(), "buses".to_owned()])
        );
    }

    #[test]
    fn six_tags_pass() {
        assert_eq!(
            displayed("uno, dos, tres, cuatro, cinco, seis").map(|tags| tags.len()),
            Ok(6)
        );
    }

    #[test]
    fn a_seventh_tag_is_refused() {
        assert_eq!(
            Tags::from_field("uno, dos, tres, cuatro, cinco, seis, siete"),
            Err(TagError::TooMany)
        );
    }

    #[test]
    fn the_six_are_counted_after_repeats_are_merged() {
        assert_eq!(
            displayed("uno, dos, tres, cuatro, cinco, seis, Uno, DOS, trés").map(|tags| tags.len()),
            Ok(6)
        );
    }

    #[test]
    fn a_refusal_for_shape_names_the_first_tag_out_of_shape() {
        assert_eq!(
            Tags::from_field("buses, #metro, x, la floresta"),
            Err(TagError::OutOfShape {
                tag: "#metro".to_owned()
            })
        );
    }

    #[test]
    fn a_tag_out_of_shape_is_told_before_there_being_too_many() {
        assert_eq!(
            Tags::from_field("uno, dos, tres, cuatro, cinco, seis, siete, o"),
            Err(TagError::OutOfShape {
                tag: "o".to_owned()
            })
        );
    }

    #[test]
    fn tags_built_from_tags_merge_repeats_and_count_six() {
        let tags = |typed: &[&str]| {
            Tags::new(typed.iter().filter_map(|typed| Tag::new(typed).ok()))
                .map(|tags| tags.as_slice().len())
        };

        assert_eq!(tags(&["basura", "Basura", "basuras"]), Ok(2));
        assert_eq!(
            tags(&["a1", "a2", "a3", "a4", "a5", "a6", "a7"]),
            Err(TagError::TooMany)
        );
    }

    #[test]
    fn each_error_says_which_rule_was_broken() {
        assert_eq!(
            TagError::OutOfShape {
                tag: "#metro".to_owned()
            }
            .to_string(),
            "the Tag \"#metro\" is out of shape"
        );
        assert_eq!(
            TagError::Unavailable {
                tag: "basura".to_owned()
            }
            .to_string(),
            "the Tag \"basura\" is not available"
        );
        assert_eq!(
            TagError::TooMany.to_string(),
            "a post carries at most six Tags"
        );
    }
}

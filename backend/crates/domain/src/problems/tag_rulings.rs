use std::collections::{BTreeMap, BTreeSet};

use crate::problems::{Tag, TagError, Tags};

/// What maintainers decided about some **Tags** (spec #311, "Refusing, allowing and merging"):
/// which are refused, by `tag refuse`, and which stand for another, by `tag merge`.
///
/// A form is judged against the rulings on the **Tags** it holds and on the Tags those were
/// merged into, so the repository answers both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagRulings {
    /// The folded forms refused.
    refused: BTreeSet<String>,
    /// The **Tag** each folded form stands for, by the merge that recorded it.
    merged: BTreeMap<String, Tag>,
}

impl TagRulings {
    /// The rulings `refused`, as folded forms, and `merged`, each folded form beside the **Tag**
    /// it stands for.
    #[must_use]
    pub fn new(
        refused: impl IntoIterator<Item = String>,
        merged: impl IntoIterator<Item = (String, Tag)>,
    ) -> Self {
        Self {
            refused: refused.into_iter().collect(),
            merged: merged.into_iter().collect(),
        }
    }

    /// The **Tag** `typed` stands for: the target of the merge recorded for it, or itself.
    #[must_use]
    pub fn followed(&self, typed: &Tag) -> Tag {
        self.merged.get(typed.folded()).unwrap_or(typed).clone()
    }

    /// Whether `tag` was refused.
    #[must_use]
    pub fn refuses(&self, tag: &Tag) -> bool {
        self.refused.contains(tag.folded())
    }

    /// The **Tags** a **Problem** carries when `typed` is what was typed, as
    /// [`Tags::typed`] reads it: each merged Tag followed to its target, silently, then repeats
    /// merged and the six counted, so a merged Tag may make a repeat. Each Tag reached by
    /// following a merge is marked so, and [`Tags::countable`] leaves it out.
    ///
    /// # Errors
    ///
    /// [`TagError::Unavailable`] naming the first **Tag** typed that is refused, or that was
    /// merged into one since refused, before the six are counted, so a person is told of a Tag
    /// to change before being told to remove one; else what [`Tags::new`] answers.
    pub fn judge(&self, typed: Vec<Tag>) -> Result<Tags, TagError> {
        let mut carried = Vec::with_capacity(typed.len());
        let mut reached = Vec::new();
        for tag in typed {
            let merged_into = self.merged.get(tag.folded());
            let target = merged_into.unwrap_or(&tag);
            if self.refuses(&tag) || self.refuses(target) {
                return Err(TagError::Unavailable {
                    tag: tag.display().to_owned(),
                });
            }
            if let Some(target) = merged_into {
                reached.push(target.clone());
            }
            carried.push(target.clone());
        }
        Ok(Tags::new(carried)?.reached_by_merge(&reached))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn tag(typed: &str) -> Tag {
        Tag::new(typed).unwrap()
    }

    fn typed(field: &str) -> Vec<Tag> {
        Tags::typed(field).unwrap()
    }

    fn displayed(judged: Result<Tags, TagError>) -> Result<Vec<String>, TagError> {
        judged.map(|tags| {
            tags.as_slice()
                .iter()
                .map(|tag| tag.display().to_owned())
                .collect()
        })
    }

    fn refusing(folded: &[&str]) -> TagRulings {
        TagRulings::new(folded.iter().map(|folded| (*folded).to_owned()), [])
    }

    fn merging(merges: &[(&str, &str)]) -> TagRulings {
        TagRulings::new(
            [],
            merges
                .iter()
                .map(|(folded, into)| ((*folded).to_owned(), tag(into))),
        )
    }

    fn countable(tags: &Tags) -> Vec<&str> {
        tags.countable().map(Tag::folded).collect()
    }

    #[test]
    fn a_tag_reached_by_a_merge_is_not_countable_and_one_typed_as_it_is_is() {
        let rulings = merging(&[("basuras", "Basura")]);

        let judged = rulings.judge(typed("agua, Basuras")).unwrap();

        assert_eq!(countable(&judged), ["agua"]);
        assert_eq!(
            countable(&rulings.judge(typed("basura")).unwrap()),
            ["basura"]
        );
    }

    #[test]
    fn a_target_typed_as_it_is_and_reached_by_a_merge_is_not_countable() {
        let rulings = merging(&[("basuras", "Basura")]);

        let judged = rulings.judge(typed("basura, basuras")).unwrap();

        assert_eq!(displayed(Ok(judged.clone())), Ok(vec!["basura".to_owned()]));
        assert!(countable(&judged).is_empty());
    }

    #[test]
    fn with_no_rulings_the_tags_are_what_was_typed() {
        assert_eq!(
            displayed(TagRulings::default().judge(typed("Basura, metro"))),
            Ok(vec!["basura".to_owned(), "metro".to_owned()])
        );
    }

    #[test]
    fn a_refused_tag_is_unavailable_in_any_spelling() {
        for spelling in ["groseria", "Grosería", "GROSERÍA"] {
            assert_eq!(
                refusing(&["groseria"]).judge(typed(&format!("metro, {spelling}"))),
                Err(TagError::Unavailable {
                    tag: tag(spelling).display().to_owned()
                }),
                "{spelling:?}"
            );
        }
    }

    #[test]
    fn the_first_refused_tag_is_named() {
        assert_eq!(
            refusing(&["feo", "malo"]).judge(typed("metro, malo, feo")),
            Err(TagError::Unavailable {
                tag: "malo".to_owned()
            })
        );
    }

    #[test]
    fn a_refused_tag_is_told_before_there_being_too_many() {
        assert_eq!(
            refusing(&["feo"]).judge(typed("a1, a2, a3, a4, a5, a6, a7, feo")),
            Err(TagError::Unavailable {
                tag: "feo".to_owned()
            })
        );
    }

    #[test]
    fn a_merged_tag_is_followed_to_its_target_silently() {
        assert_eq!(
            displayed(merging(&[("basuras", "basura")]).judge(typed("metro, Basuras"))),
            Ok(vec!["metro".to_owned(), "basura".to_owned()])
        );
    }

    #[test]
    fn a_merged_tag_may_make_a_repeat() {
        assert_eq!(
            displayed(merging(&[("basuras", "basura")]).judge(typed("basura, basuras"))),
            Ok(vec!["basura".to_owned()])
        );
    }

    #[test]
    fn six_after_merging_pass_and_seven_do_not() {
        let rulings = merging(&[("a7", "a1")]);

        assert_eq!(
            rulings
                .judge(typed("a1, a2, a3, a4, a5, a6, a7"))
                .map(|tags| tags.as_slice().len()),
            Ok(6)
        );
        assert_eq!(
            rulings.judge(typed("a1, a2, a3, a4, a5, a6, a8")),
            Err(TagError::TooMany)
        );
    }

    #[test]
    fn a_tag_merged_into_a_refused_one_is_unavailable_named_as_typed() {
        let rulings = TagRulings::new(
            ["basura".to_owned()],
            [("basuras".to_owned(), tag("basura"))],
        );

        assert_eq!(
            rulings.judge(typed("Basuras")),
            Err(TagError::Unavailable {
                tag: "basuras".to_owned()
            })
        );
    }
}

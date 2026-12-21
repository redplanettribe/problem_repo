use super::ports::{TagRepository, TaggedPosts};
use crate::members::application::RepositoryError;
use crate::problems::Tag;

/// Why a **Tag** was not merged. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MergeTagError {
    /// The **Tag** to merge into is refused: a merge would put it back on posts.
    #[error("the Tag to merge into is refused")]
    TargetRefused,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer merges `from` into `into` (spec #311, "Refusing, allowing and merging"; ADR
/// 0026), so "basuras" and "basura" become one: every post that carries `from`, a
/// **Hidden** one included, carries `into` in its place, once, and `from's` row is deleted.
/// Answers how many posts of each kind carried `from`.
///
/// The merge is remembered, so the next poster does not undo it: a **Member** who types `from`
/// later gets `into`, silently and free of the cap on new Tags, and so does one who types a
/// Tag merged into `from` before, which moves along with it. `into` stands for nothing else
/// from then on, so merging back the other way undoes a merge.
///
/// `into` need not exist, and takes the display form given, so merging is also how a
/// maintainer fixes the spelling a **Tag** displays with, `from` and `into` folding alike. It
/// must have a **Tag's** shape, which [`Tag`] holds, and may not be refused.
///
/// No post's edit mark moves, since its poster did not edit; the searched words of each
/// post touched are rewritten in the same step.
///
/// # Errors
///
/// [`MergeTagError::TargetRefused`] when `into` is refused, or [`RepositoryError`] when storage
/// failed; nothing changed.
pub async fn merge_tag<T: TagRepository>(
    tag_pool: &T,
    from: &Tag,
    into: &Tag,
) -> Result<TaggedPosts, MergeTagError> {
    let rulings = tag_pool.rulings(std::slice::from_ref(into)).await?;
    if rulings.refuses(into) {
        return Err(MergeTagError::TargetRefused);
    }
    Ok(tag_pool.merge(from, into).await?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryProblems, ana_posts_tagged, hide_the_first, tags_by_number};
    use super::super::refuse_tag::refuse_tag;
    use super::*;

    fn tag(typed: &str) -> Tag {
        Tag::new(typed).unwrap()
    }

    /// `problems` **Problems** and no **Solution**: the fake holds Problems alone.
    const fn problems_alone(problems: u64) -> TaggedPosts {
        TaggedPosts {
            problems,
            solutions: 0,
        }
    }

    fn merge(
        problems: &InMemoryProblems,
        from: &str,
        into: &str,
    ) -> Result<TaggedPosts, MergeTagError> {
        block_on(merge_tag(problems, &tag(from), &tag(into)))
    }

    fn displays(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| (*tag).to_owned()).collect()
    }

    #[test]
    fn every_problem_carrying_the_first_carries_the_second_in_its_place_once() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "basuras, metro").unwrap();
        ana_posts_tagged(&problems, 2, "basura, Basuras").unwrap();
        ana_posts_tagged(&problems, 3, "metro").unwrap();
        hide_the_first(&problems);

        let touched = merge(&problems, "BASURAS", "basura");

        assert_eq!(touched, Ok(problems_alone(2)));
        assert_eq!(
            tags_by_number(&problems),
            [
                (1, displays(&["basura", "metro"])),
                (2, displays(&["basura"])),
                (3, displays(&["metro"])),
            ]
        );
        assert_eq!(problems.tags(), ["basura", "metro"]);
    }

    #[test]
    fn the_merge_is_remembered() {
        let problems = InMemoryProblems::default();

        merge(&problems, "basuras", "basura").unwrap();

        assert_eq!(
            problems.merged_tags(),
            [("basuras".to_owned(), "basura".to_owned())]
        );
    }

    #[test]
    fn the_old_word_typed_later_is_stored_as_the_target_creating_no_tag() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "basura").unwrap();
        merge(&problems, "basuras", "basura").unwrap();

        ana_posts_tagged(&problems, 2, "Basuras").unwrap();

        assert_eq!(tags_by_number(&problems)[1], (2, displays(&["basura"])));
        assert_eq!(problems.tags(), ["basura"]);
        assert_eq!(problems.tag_creations().len(), 1);
    }

    #[test]
    fn a_later_merge_of_the_second_into_a_third_moves_the_first_along() {
        let problems = InMemoryProblems::default();
        merge(&problems, "basuras", "basura").unwrap();

        merge(&problems, "basura", "residuos").unwrap();

        assert_eq!(
            problems.merged_tags(),
            [
                ("basura".to_owned(), "residuos".to_owned()),
                ("basuras".to_owned(), "residuos".to_owned()),
            ]
        );
        ana_posts_tagged(&problems, 1, "basuras").unwrap();
        assert_eq!(tags_by_number(&problems), [(1, displays(&["residuos"]))]);
    }

    #[test]
    fn merging_back_the_other_way_undoes_a_merge() {
        let problems = InMemoryProblems::default();
        merge(&problems, "basuras", "basura").unwrap();

        merge(&problems, "basura", "basuras").unwrap();

        assert_eq!(
            problems.merged_tags(),
            [("basura".to_owned(), "basuras".to_owned())]
        );
    }

    #[test]
    fn a_target_that_does_not_exist_is_created_with_the_display_form_given() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "ciclovia").unwrap();

        merge(&problems, "ciclovia", "Ciclovía Norte").unwrap();

        assert_eq!(
            tags_by_number(&problems),
            [(1, displays(&["ciclovía norte"]))]
        );
        assert_eq!(problems.tags(), ["ciclovia norte"]);
    }

    #[test]
    fn a_merge_into_a_spelling_that_folds_alike_fixes_the_display_form() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "ciclovia").unwrap();

        let touched = merge(&problems, "ciclovia", "ciclovía");

        assert_eq!(touched, Ok(problems_alone(1)));
        assert_eq!(tags_by_number(&problems), [(1, displays(&["ciclovía"]))]);
        assert_eq!(problems.tags(), ["ciclovia"]);
        assert_eq!(problems.merged_tags(), []);
    }

    #[test]
    fn a_refused_target_is_refused_and_nothing_changes() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "basuras").unwrap();
        block_on(refuse_tag(&problems, &tag("basura"))).unwrap();

        let merged = merge(&problems, "basuras", "Basura");

        assert_eq!(merged, Err(MergeTagError::TargetRefused));
        assert_eq!(tags_by_number(&problems), [(1, displays(&["basuras"]))]);
        assert_eq!(problems.merged_tags(), []);
    }

    #[test]
    fn a_misshapen_target_cannot_be_named() {
        assert!(Tag::new("#basura").is_err());
    }

    #[test]
    fn merging_sets_no_edit_mark() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "basuras").unwrap();

        merge(&problems, "basuras", "basura").unwrap();

        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn a_repository_that_fails_fails_the_merge() {
        let problems = InMemoryProblems::default();
        problems.fail();

        assert_eq!(
            merge(&problems, "basuras", "basura"),
            Err(MergeTagError::Repository(RepositoryError))
        );
    }
}

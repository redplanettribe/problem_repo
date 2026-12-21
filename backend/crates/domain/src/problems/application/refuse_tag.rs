use super::ports::{TagRepository, TaggedPosts};
use crate::members::application::RepositoryError;
use crate::problems::Tag;

/// A maintainer refuses `tag` (spec #311, "Refusing, allowing and merging"; ADR 0026), so a
/// slur or a person's name comes down everywhere at once and stays down: it is taken off every
/// post, **Hidden** ones included, its row is deleted, and from then on a post or an
/// edit that holds it, in any spelling, is refused. It works on a word no post carries yet.
/// Answers how many posts of each kind carried it.
///
/// No post's edit mark moves, since its poster did not edit; the searched words of each
/// post it was on are rewritten in the same step, so search no longer finds it by the Tag.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; nothing changed.
pub async fn refuse_tag<T: TagRepository>(
    tag_pool: &T,
    tag: &Tag,
) -> Result<TaggedPosts, RepositoryError> {
    tag_pool.refuse(tag).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryProblems, ana_posts_tagged, hide_the_first, tags_by_number};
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

    #[test]
    fn a_refused_tag_comes_off_every_problem_hidden_ones_too_and_loses_its_row() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "grosería, metro").unwrap();
        ana_posts_tagged(&problems, 2, "Groseria").unwrap();
        ana_posts_tagged(&problems, 3, "metro").unwrap();
        hide_the_first(&problems);

        let touched = block_on(refuse_tag(&problems, &tag("GROSERIA")));

        assert_eq!(touched, Ok(problems_alone(2)));
        assert_eq!(
            tags_by_number(&problems),
            [
                (1, vec!["metro".to_owned()]),
                (2, vec![]),
                (3, vec!["metro".to_owned()]),
            ]
        );
        assert_eq!(problems.tags(), ["metro"]);
        assert_eq!(problems.refused_tags(), ["groseria"]);
    }

    #[test]
    fn a_word_no_problem_carries_is_refused_too() {
        let problems = InMemoryProblems::default();

        let touched = block_on(refuse_tag(&problems, &tag("Grosería")));

        assert_eq!(touched, Ok(problems_alone(0)));
        assert_eq!(problems.refused_tags(), ["groseria"]);
    }

    #[test]
    fn refusing_sets_no_edit_mark() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "groseria").unwrap();

        block_on(refuse_tag(&problems, &tag("groseria"))).unwrap();

        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn a_repository_that_fails_fails_the_refusal() {
        let problems = InMemoryProblems::default();
        problems.fail();

        assert_eq!(
            block_on(refuse_tag(&problems, &tag("groseria"))),
            Err(RepositoryError)
        );
    }
}

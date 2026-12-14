use super::ports::ProblemRepository;
use crate::members::application::RepositoryError;
use crate::problems::Tag;

/// A maintainer forgets the refusal of `tag` (spec #311), so a refusal made by mistake is not
/// permanent: a **Member** may type it again. It puts the **Tag** back on no **Problem**.
/// Answers whether it was refused.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; nothing changed.
pub async fn allow_tag<P: ProblemRepository>(
    problems: &P,
    tag: &Tag,
) -> Result<bool, RepositoryError> {
    problems.allow_tag(tag).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryProblems, ana_posts_tagged, tags_by_number};
    use super::super::refuse_tag::refuse_tag;
    use super::*;
    use crate::problems::TagError;
    use crate::problems::application::PostProblemError;

    fn tag(typed: &str) -> Tag {
        Tag::new(typed).unwrap()
    }

    #[test]
    fn an_allowed_tag_may_be_typed_again_and_is_put_back_on_no_problem() {
        let problems = InMemoryProblems::default();
        ana_posts_tagged(&problems, 1, "pelado, metro").unwrap();
        block_on(refuse_tag(&problems, &tag("pelado"))).unwrap();
        assert_eq!(
            ana_posts_tagged(&problems, 2, "pelado"),
            Err(PostProblemError::Tags(TagError::Unavailable {
                tag: "pelado".to_owned()
            }))
        );

        let allowed = block_on(allow_tag(&problems, &tag("Pelado")));

        assert_eq!(allowed, Ok(true));
        assert_eq!(problems.refused_tags(), Vec::<String>::new());
        assert_eq!(tags_by_number(&problems), [(1, vec!["metro".to_owned()])]);
        ana_posts_tagged(&problems, 2, "pelado").unwrap();
        assert_eq!(problems.tags(), ["metro", "pelado"]);
    }

    #[test]
    fn allowing_a_tag_that_was_not_refused_changes_nothing() {
        let problems = InMemoryProblems::default();

        assert_eq!(block_on(allow_tag(&problems, &tag("pelado"))), Ok(false));
    }

    #[test]
    fn a_repository_that_fails_fails_the_allowing() {
        let problems = InMemoryProblems::default();
        problems.fail();

        assert_eq!(
            block_on(allow_tag(&problems, &tag("pelado"))),
            Err(RepositoryError)
        );
    }
}

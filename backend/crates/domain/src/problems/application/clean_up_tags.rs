use time::OffsetDateTime;

use super::ports::TagRepository;
use crate::members::application::RepositoryError;
use crate::problems::TAG_CREATIONS_KEPT_FOR;

/// The **Tags'** part of the hourly cleanup, as of `now` (spec #311): forgets each creation
/// logged more than [`TAG_CREATIONS_KEPT_FOR`] ago, which no cap counts any more, then deletes
/// every Tag no post carries, a **Hidden** one counted. A post, an edit and a removal already
/// delete a Tag with the last post that carried it; this finishes what they did not cover, as
/// after a release rolled back to, or removals reapplied after a restore. Answers how many Tags
/// it deleted.
///
/// The Tags are deleted even when the log could not be pruned, as the two do not depend on each
/// other.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed, after doing what it allowed; the next run does the
/// rest.
pub async fn clean_up_tags<T: TagRepository>(
    tag_pool: &T,
    now: OffsetDateTime,
) -> Result<u64, RepositoryError> {
    let forgotten = tag_pool
        .forget_creations_before(now - TAG_CREATIONS_KEPT_FOR)
        .await;
    let deleted = tag_pool.delete_unused().await?;
    forgotten.map(|()| deleted)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::{InMemoryProblems, ana, beto, hide_the_first, site};
    use super::super::post_problem::{PostingRequest, post_problem};
    use super::*;
    use crate::members::application::fakes::{InMemoryOperator, NOW};

    /// Ana posts a **Problem** tagged `tags` at [`NOW`], which must be stored.
    fn ana_posts_tagged(problems: &InMemoryProblems, tags: &str) {
        let ana = ana();
        let request = PostingRequest {
            member: &ana,
            consent_version: 1,
            id: Uuid::from_u128(1),
            title: "No bus after ten",
            description: "What happens.",
            place: None,
            categories: &["movilidad"],
            tags,
        };
        let operator = InMemoryOperator::default();
        block_on(post_problem(
            &site(),
            problems,
            problems,
            &operator,
            request,
            NOW,
        ))
        .unwrap();
    }

    #[test]
    fn the_creations_no_cap_counts_are_forgotten_and_the_rest_kept() {
        let ana = ana().id();
        let problems = InMemoryProblems::default()
            .with_tag_created(ana, NOW - TAG_CREATIONS_KEPT_FOR - Duration::SECOND)
            .with_tag_created(ana, NOW - TAG_CREATIONS_KEPT_FOR)
            .with_tag_created(ana, NOW - TAG_CREATIONS_KEPT_FOR + Duration::SECOND)
            .with_tag_created(beto().id(), NOW);

        block_on(clean_up_tags(&problems, NOW)).unwrap();

        assert_eq!(
            problems.tag_creations(),
            [
                (ana, NOW - TAG_CREATIONS_KEPT_FOR + Duration::SECOND),
                (beto().id(), NOW),
            ]
        );
    }

    #[test]
    fn a_tag_no_problem_carries_is_deleted_and_one_a_hidden_problem_carries_is_kept() {
        let problems = InMemoryProblems::default().with_tag("bache");
        ana_posts_tagged(&problems, "agua");
        hide_the_first(&problems);

        let deleted = block_on(clean_up_tags(&problems, NOW)).unwrap();

        assert_eq!(deleted, 1);
        assert_eq!(problems.tags(), ["agua"]);
    }

    #[test]
    fn a_repository_that_fails_fails_the_cleanup() {
        let problems = InMemoryProblems::default().with_tag("bache");
        problems.fail();

        assert_eq!(
            block_on(clean_up_tags(&problems, NOW)),
            Err(RepositoryError)
        );
    }
}

use time::OffsetDateTime;

use super::ports::PostRepository;
use crate::members::application::RepositoryError;
use crate::problems::{POSTER_KEPT_FOR, PostKind};

/// Lets the records of **Removed** **Posts** of `kind` forget their posters, as of `now` (spec
/// #249, ADR 0022): the poster is cleared from the record of each one posted more than
/// [`POSTER_KEPT_FOR`] ago, the longest window a posting cap looks back, so a record names a
/// **Member** exactly as long as a cap can count it toward them. The records themselves are
/// never deleted, and those of the other kind are left alone.
///
/// The hourly cleanup runs it once per kind (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run does it.
pub async fn forget_old_posters<P: PostRepository>(
    posts: &P,
    kind: PostKind,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    posts
        .forget_posters_before(kind, now - POSTER_KEPT_FOR)
        .await
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryPosts, ana};
    use super::*;
    use crate::members::MemberId;
    use crate::members::application::fakes::NOW;
    use crate::problems::{RemovalRecord, Remover};

    /// The record of the **Post** of `kind` numbered `number`, which Ana posted at `posted_at`
    /// and removed at once.
    fn record(kind: PostKind, number: i64, posted_at: OffsetDateTime) -> RemovalRecord {
        let ana = ana().id();
        let remover = Remover::Poster(ana);
        RemovalRecord::new(kind, number, posted_at, Some(ana), None, remover, posted_at)
    }

    /// The records of two **Posts** of each kind, the first posted just over a day before [`NOW`]
    /// and the second exactly a day before.
    fn posts_with_records() -> InMemoryPosts {
        let a_day_ago = NOW - Duration::hours(24);
        let just_over = a_day_ago - Duration::SECOND;
        InMemoryPosts::default()
            .with_record(record(PostKind::Problem, 1, just_over))
            .with_record(record(PostKind::Problem, 2, a_day_ago))
            .with_record(record(PostKind::Solution, 1, just_over))
            .with_record(record(PostKind::Solution, 2, a_day_ago))
    }

    /// The kind and the number of each record, and who it names as its poster.
    fn posters(posts: &InMemoryPosts) -> Vec<(PostKind, i64, Option<MemberId>)> {
        posts
            .records()
            .iter()
            .map(|record| (record.kind(), record.number(), record.posted_by()))
            .collect()
    }

    #[test]
    fn the_poster_of_that_kind_is_forgotten_once_it_was_posted_more_than_a_day_ago() {
        let ana = Some(ana().id());
        for (kind, first_problem, first_solution) in [
            (PostKind::Problem, None, ana),
            (PostKind::Solution, ana, None),
        ] {
            let posts = posts_with_records();

            assert_eq!(block_on(forget_old_posters(&posts, kind, NOW)), Ok(()));

            assert_eq!(
                posters(&posts),
                [
                    (PostKind::Problem, 1, first_problem),
                    (PostKind::Problem, 2, ana),
                    (PostKind::Solution, 1, first_solution),
                    (PostKind::Solution, 2, ana),
                ]
            );
        }
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let posts = posts_with_records();
        posts.fail();

        let forgotten = block_on(forget_old_posters(&posts, PostKind::Problem, NOW));

        assert_eq!(forgotten, Err(RepositoryError));
    }
}

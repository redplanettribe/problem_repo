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
    use crate::members::application::fakes::NOW;
    use crate::problems::{RemovalRecord, Remover};

    /// The record of the **Post** of `kind` numbered `number`, which Ana posted at `posted_at`
    /// and removed at once.
    fn record(kind: PostKind, number: i64, posted_at: OffsetDateTime) -> RemovalRecord {
        let ana = ana().id();
        let remover = Remover::Poster(ana);
        RemovalRecord::new(kind, number, posted_at, Some(ana), None, remover, posted_at)
    }

    /// Of each kind, the records of one **Post** posted just over a day before [`NOW`] and of
    /// one posted exactly a day before.
    fn removed() -> InMemoryPosts {
        let a_day_ago = NOW - Duration::hours(24);
        [PostKind::Problem, PostKind::Solution].into_iter().fold(
            InMemoryPosts::default(),
            |posts, kind| {
                posts
                    .with_record(record(kind, 1, a_day_ago - Duration::SECOND))
                    .with_record(record(kind, 2, a_day_ago))
            },
        )
    }

    /// `records` once the one of `kind` numbered 1 names nobody, and nothing else changed.
    fn with_the_first_forgotten(
        mut records: Vec<RemovalRecord>,
        kind: PostKind,
    ) -> Vec<RemovalRecord> {
        for record in &mut records {
            if record.kind() == kind && record.number() == 1 {
                record.forget_poster();
            }
        }
        records
    }

    #[test]
    fn the_poster_of_that_kind_is_forgotten_once_it_was_posted_more_than_a_day_ago() {
        for kind in [PostKind::Problem, PostKind::Solution] {
            let posts = removed();
            let expected = with_the_first_forgotten(posts.records(), kind);
            assert_ne!(posts.records(), expected);

            assert_eq!(block_on(forget_old_posters(&posts, kind, NOW)), Ok(()));

            assert_eq!(posts.records(), expected);
        }
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let posts = removed();
        posts.fail();

        let forgotten = block_on(forget_old_posters(&posts, PostKind::Problem, NOW));

        assert_eq!(forgotten, Err(RepositoryError));
    }
}

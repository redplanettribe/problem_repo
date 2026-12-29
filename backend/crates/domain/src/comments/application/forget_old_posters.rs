use time::OffsetDateTime;

use super::ports::CommentRepository;
use crate::members::application::RepositoryError;
use crate::problems::POSTER_KEPT_FOR;

/// Lets the records of **Removed** **Comments** forget who posted them, as of `now` (spec #480, "The
/// tables"; ADR 0022): cleared from the record of each one written more than [`POSTER_KEPT_FOR`]
/// ago, the longest window a cap on commenting looks back, so a record names a **Member** exactly
/// as long as a cap can count it toward them. The records themselves are never deleted.
///
/// The hourly cleanup runs it (ADR 0011).
///
/// # Errors
///
/// [`RepositoryError`] when storage failed; the next run does it.
pub async fn forget_old_posters<C: CommentRepository>(
    comments: &C,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    comments.forget_posters_before(now - POSTER_KEPT_FOR).await
}

#[cfg(test)]
mod tests {
    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::InMemoryComments;
    use super::*;
    use crate::comments::{CommentRemovalRecord, CommentToRecord};
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::PostNumber;

    /// The record of Ana's **Comment** numbered `number`, removed as soon as it was written.
    fn record(number: i64, written_at: OffsetDateTime) -> CommentRemovalRecord {
        let comment = CommentToRecord {
            number,
            post: PostNumber::problem(1),
            written_at,
            posted_by: Some(member(1, "ana").id()),
            hiding: None,
        };
        CommentRemovalRecord::new(&comment, None, written_at)
    }

    /// The record of one written just over a day before [`NOW`] and of one written exactly a day
    /// before.
    fn records() -> InMemoryComments {
        let a_day_ago = NOW - Duration::hours(24);
        InMemoryComments::default()
            .with_record(record(1, a_day_ago - Duration::SECOND))
            .with_record(record(2, a_day_ago))
    }

    #[test]
    fn who_posted_it_is_forgotten_once_it_was_written_more_than_a_day_ago() {
        let comments = records();

        assert_eq!(block_on(forget_old_posters(&comments, NOW)), Ok(()));

        let named: Vec<_> = comments
            .records()
            .iter()
            .map(|record| (record.number(), record.posted_by()))
            .collect();
        assert_eq!(named, [(1, None), (2, Some(member(1, "ana").id()))]);
    }

    #[test]
    fn a_failing_repository_is_an_error() {
        let comments = records();
        comments.fail();

        let forgotten = block_on(forget_old_posters(&comments, NOW));

        assert_eq!(forgotten, Err(RepositoryError));
    }
}

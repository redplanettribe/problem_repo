use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::Departure;

/// Lets the records of departures age, as of `now` (ADR 0017): clears the **Member** id from
/// each one older than 8 days, since no database backup that still holds that Member can be
/// restored any more, and deletes each one older than 5 years. Nothing younger is touched.
///
/// # Errors
///
/// [`RepositoryError`] when either step could not be done; the next run does it.
pub async fn forget_old_departures<M: MemberRepository>(
    members: &M,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    members
        .clear_departed_member_ids(now - Departure::MEMBER_ID_LIFETIME)
        .await?;
    members.delete_departures(now - Departure::LIFETIME).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, NOW, member};
    use super::*;
    use crate::members::CommentsOnLeaving::Stay;

    /// The record that the **Member** numbered `id` left `ago` before [`NOW`].
    fn departed(id: u128, ago: Duration) -> Departure {
        Departure::record(member(id, "ana").id(), Stay, NOW - ago)
    }

    #[test]
    fn the_member_id_is_cleared_from_exactly_the_departures_older_than_8_days() {
        let just_kept = departed(1, Duration::days(8) - Duration::SECOND);
        let just_due = departed(2, Duration::days(8));
        let long_due = departed(3, Duration::days(400));
        let members = InMemoryMembers::default()
            .with_departure(just_kept)
            .with_departure(just_due)
            .with_departure(long_due);

        block_on(forget_old_departures(&members, NOW)).unwrap();

        assert_eq!(
            members.departures(),
            [
                just_kept,
                just_due.without_member_id(),
                long_due.without_member_id()
            ]
        );
    }

    #[test]
    fn exactly_the_departures_older_than_5_years_are_deleted() {
        let just_kept = departed(1, Departure::LIFETIME - Duration::SECOND);
        let members = InMemoryMembers::default()
            .with_departure(just_kept)
            .with_departure(departed(2, Departure::LIFETIME))
            .with_departure(departed(3, Duration::days(366 * 6)));

        block_on(forget_old_departures(&members, NOW)).unwrap();

        assert_eq!(members.departures(), [just_kept.without_member_id()]);
    }

    #[test]
    fn a_departure_of_today_is_left_as_it_is() {
        let today = departed(1, Duration::ZERO);
        let members = InMemoryMembers::default().with_departure(today);

        block_on(forget_old_departures(&members, NOW)).unwrap();

        assert_eq!(members.departures(), [today]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let members = InMemoryMembers::default();
        members.fail();

        let outcome = block_on(forget_old_departures(&members, NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

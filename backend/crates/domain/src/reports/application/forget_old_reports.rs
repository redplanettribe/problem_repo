use time::OffsetDateTime;

use super::ports::ReportRepository;
use crate::members::application::RepositoryError;
use crate::reports::Report;

/// Lets the stored **Reports** age, as of `now` (spec #202): clears the client of each one
/// received [`Report::CLIENT_LIFETIME`] ago or more, and deletes each one received a calendar
/// year ago or more ([`Report::a_year_before`]). Nothing younger is touched, so the 24-hour repeat and the
/// client's caps still see every client they count.
///
/// # Errors
///
/// [`RepositoryError`] when either step could not be done; the next run does it.
pub async fn forget_old_reports<R: ReportRepository>(
    reports: &R,
    now: OffsetDateTime,
) -> Result<(), RepositoryError> {
    reports.clear_clients(now - Report::CLIENT_LIFETIME).await?;
    reports.delete_reports(Report::a_year_before(now)).await
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::InMemoryReports;
    use super::super::{REPEAT_WINDOW, ReportReceived, SendReportError, send_report};
    use super::*;
    use crate::members::application::fakes::InMemoryOperator;
    use crate::problems::PostId;
    use crate::reports::{ReportCap, TypedReport};
    use crate::reports::{ReportSubject, Reported, ReportedPost};

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const CLIENT: &str = "203.0.113.7";
    const SPAM: TypedReport<'static> = TypedReport {
        reason: "spam",
        text: "",
        reply_address: "",
    };

    /// The **Problem** with the id `id`.
    fn about(id: u128) -> ReportSubject {
        ReportSubject::Post(PostId::problem(Uuid::from_u128(id)))
    }

    /// A **Report** from [`CLIENT`] about the **Problem** with the id `problem`, received
    /// `ago` before [`NOW`].
    fn received(problem: u128, ago: Duration) -> Report {
        Report::new(about(problem), SPAM, CLIENT.to_owned(), NOW - ago).unwrap()
    }

    #[test]
    fn the_client_is_cleared_from_exactly_the_reports_received_24_hours_ago_or_more() {
        let just_kept = received(1, Duration::hours(24) - Duration::SECOND);
        let just_due = received(2, Duration::hours(24));
        let long_due = received(3, Duration::days(200));
        let reports = InMemoryReports::default()
            .with_report(just_kept.clone())
            .with_report(just_due.clone())
            .with_report(long_due.clone());

        block_on(forget_old_reports(&reports, NOW)).unwrap();

        assert_eq!(
            reports.reports(),
            [
                just_kept,
                just_due.without_client(),
                long_due.without_client()
            ]
        );
    }

    #[test]
    fn exactly_the_reports_received_a_year_ago_or_more_are_deleted() {
        let a_year = NOW - Report::a_year_before(NOW);
        let just_kept = received(1, a_year - Duration::SECOND);
        let reports = InMemoryReports::default()
            .with_report(just_kept.clone())
            .with_report(received(2, a_year))
            .with_report(received(3, Duration::days(800)));

        block_on(forget_old_reports(&reports, NOW)).unwrap();

        assert_eq!(reports.reports(), [just_kept.without_client()]);
    }

    #[test]
    fn a_report_received_now_is_left_as_it_is() {
        let now = received(1, Duration::ZERO);
        let reports = InMemoryReports::default().with_report(now.clone());

        block_on(forget_old_reports(&reports, NOW)).unwrap();

        assert_eq!(reports.reports(), [now]);
    }

    #[test]
    fn the_client_is_kept_for_as_long_as_the_repeat_or_a_client_cap_counts_it() {
        assert!(Report::CLIENT_LIFETIME >= REPEAT_WINDOW);
        for cap in ReportCap::PER_CLIENT {
            assert!(Report::CLIENT_LIFETIME >= cap.window(), "{cap:?}");
        }
    }

    fn reported(id: u128) -> Reported {
        Reported::Post(ReportedPost {
            id: PostId::problem(Uuid::from_u128(id)),
            number: i64::try_from(id).unwrap(),
            address: format!("https://problemas.example.test/problemas/{id}"),
        })
    }

    #[test]
    fn after_the_cleanup_a_report_within_24_hours_of_the_clients_last_is_still_a_repeat() {
        let reports = InMemoryReports::default()
            .with_report(received(1, Duration::hours(24) - Duration::SECOND));
        block_on(forget_old_reports(&reports, NOW)).unwrap();

        let outcome = block_on(send_report(
            &reports,
            &InMemoryOperator::default(),
            &reported(1),
            SPAM,
            CLIENT,
            NOW,
        ));

        assert_eq!(outcome, Ok(ReportReceived::Repeat));
    }

    #[test]
    fn after_the_cleanup_a_client_at_its_daily_cap_is_still_refused() {
        let reports = (0..10_u32).fold(InMemoryReports::default(), |reports, index| {
            let ago = Duration::hours(23) - Duration::minutes(10 * i64::from(index));
            reports.with_report(received(100 + u128::from(index), ago))
        });
        block_on(forget_old_reports(&reports, NOW)).unwrap();

        let outcome = block_on(send_report(
            &reports,
            &InMemoryOperator::default(),
            &reported(1),
            SPAM,
            CLIENT,
            NOW,
        ));

        assert_eq!(outcome, Err(SendReportError::TooMany));
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let reports = InMemoryReports::default();
        reports.fail();

        let outcome = block_on(forget_old_reports(&reports, NOW));

        assert_eq!(outcome, Err(RepositoryError));
    }
}

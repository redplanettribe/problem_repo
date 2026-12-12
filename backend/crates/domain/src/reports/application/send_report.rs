use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::ports::ReportRepository;
use crate::members::application::RepositoryError;
use crate::reports::{Report, ReportError, TypedReport};

/// How long after a client's **Report** about a **Problem** another one from it about the
/// same **Problem** is a repeat (spec #202).
pub const REPEAT_WINDOW: Duration = Duration::hours(24);

/// What became of a **Report** the site accepted. The person is thanked either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportReceived {
    /// The **Report** was stored.
    Stored,
    /// The same client reported the same **Problem** within [`REPEAT_WINDOW`], so nothing
    /// was stored twice.
    Repeat,
}

/// Why a **Report** was not accepted. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SendReportError {
    /// What was typed breaks a rule of the **Report**.
    #[error(transparent)]
    Refused(#[from] ReportError),
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Keeps the **Report** `typed` about the **Problem** `problem_id`, sent from `client` at
/// `now`, unless the same client reported the same **Problem** within [`REPEAT_WINDOW`].
///
/// # Errors
///
/// [`SendReportError::Refused`] when `typed` breaks a rule of the **Report**, judged before
/// storage is asked anything; [`SendReportError::Repository`] when storage fails.
pub async fn send_report<R: ReportRepository>(
    reports: &R,
    problem_id: Uuid,
    typed: TypedReport<'_>,
    client: &str,
    now: OffsetDateTime,
) -> Result<ReportReceived, SendReportError> {
    let report = Report::new(problem_id, typed, client.to_owned(), now)?;
    if reports
        .has_reported_since(problem_id, client, now - REPEAT_WINDOW)
        .await?
    {
        return Ok(ReportReceived::Repeat);
    }
    reports.insert(&report).await?;
    Ok(ReportReceived::Stored)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::*;
    use crate::reports::application::fakes::InMemoryReports;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const CLIENT: &str = "203.0.113.7";

    fn problem(id: u128) -> Uuid {
        Uuid::from_u128(id)
    }

    const SPAM: TypedReport<'static> = TypedReport {
        reason: "spam",
        text: "Es publicidad.",
        reply_address: "",
    };

    fn earlier_report(problem_id: Uuid, client: &str, received_at: OffsetDateTime) -> Report {
        Report::new(problem_id, SPAM, client.to_owned(), received_at).unwrap()
    }

    #[test]
    fn a_report_is_stored_with_what_was_typed_its_client_and_when_it_was_received() {
        let reports = InMemoryReports::default();

        let received = block_on(send_report(&reports, problem(1), SPAM, CLIENT, NOW));

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(
            reports.reports(),
            [Report::new(problem(1), SPAM, CLIENT.to_owned(), NOW).unwrap()]
        );
    }

    #[test]
    fn a_report_that_breaks_a_rule_is_refused_and_nothing_is_stored() {
        let reports = InMemoryReports::default();
        let typed = TypedReport {
            reply_address: "ana@correo",
            ..SPAM
        };

        let received = block_on(send_report(&reports, problem(1), typed, CLIENT, NOW));

        assert_eq!(
            received,
            Err(SendReportError::Refused(ReportError::InvalidReplyAddress))
        );
        assert_eq!(reports.reports(), []);
    }

    #[test]
    fn a_report_that_breaks_a_rule_is_refused_before_storage_is_asked() {
        let reports = InMemoryReports::default();
        reports.fail();
        let typed = TypedReport { reason: "", ..SPAM };

        let received = block_on(send_report(&reports, problem(1), typed, CLIENT, NOW));

        assert_eq!(
            received,
            Err(SendReportError::Refused(ReportError::NoReason))
        );
    }

    #[test]
    fn a_second_report_of_a_problem_from_a_client_within_24_hours_is_not_stored_twice() {
        let first = earlier_report(problem(1), CLIENT, NOW - Duration::hours(23));
        let reports = InMemoryReports::default().with_report(first.clone());

        let received = block_on(send_report(&reports, problem(1), SPAM, CLIENT, NOW));

        assert_eq!(received, Ok(ReportReceived::Repeat));
        assert_eq!(reports.reports(), [first]);
    }

    #[test]
    fn a_report_from_a_client_24_hours_after_its_last_about_the_problem_is_stored() {
        let first = earlier_report(problem(1), CLIENT, NOW - REPEAT_WINDOW);
        let reports = InMemoryReports::default().with_report(first);

        let received = block_on(send_report(&reports, problem(1), SPAM, CLIENT, NOW));

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(reports.reports().len(), 2);
    }

    #[test]
    fn a_report_of_another_problem_or_from_another_client_is_no_repeat() {
        let reports = InMemoryReports::default()
            .with_report(earlier_report(problem(2), CLIENT, NOW))
            .with_report(earlier_report(problem(1), "198.51.100.1", NOW));

        let received = block_on(send_report(&reports, problem(1), SPAM, CLIENT, NOW));

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(reports.reports().len(), 3);
    }

    #[test]
    fn a_report_that_cannot_be_stored_is_an_error() {
        let reports = InMemoryReports::default();
        reports.fail();

        let received = block_on(send_report(&reports, problem(1), SPAM, CLIENT, NOW));

        assert_eq!(received, Err(SendReportError::Repository(RepositoryError)));
    }
}

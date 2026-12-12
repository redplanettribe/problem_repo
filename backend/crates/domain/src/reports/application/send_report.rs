use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::ports::ReportRepository;
use crate::members::application::{OperatorEmail, OperatorEmailSender, RepositoryError};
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

/// The **Problem** a **Report** is about, as the use case needs it: to store the Report, and
/// to name the Problem to the **Operator**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedProblem {
    pub id: Uuid,
    /// Its public number (ADR 0018).
    pub number: i64,
    /// The absolute address of its page on the site.
    pub address: String,
}

/// Keeps the **Report** `typed` about `problem`, sent from `client` at `now`, and emails it to
/// the **Operator**, unless the same client reported the same **Problem** within
/// [`REPEAT_WINDOW`].
///
/// The **Report** is stored whether or not the email goes out: the sender has logged why it
/// did not, and the Operator can still read the Report with `backend report list`.
///
/// # Errors
///
/// [`SendReportError::Refused`] when `typed` breaks a rule of the **Report**, judged before
/// storage is asked anything; [`SendReportError::Repository`] when storage fails, and then no
/// email is sent.
pub async fn send_report<R: ReportRepository, O: OperatorEmailSender>(
    reports: &R,
    operator: &O,
    problem: &ReportedProblem,
    typed: TypedReport<'_>,
    client: &str,
    now: OffsetDateTime,
) -> Result<ReportReceived, SendReportError> {
    let report = Report::new(problem.id, typed, client.to_owned(), now)?;
    if reports
        .has_reported_since(problem.id, client, now - REPEAT_WINDOW)
        .await?
    {
        return Ok(ReportReceived::Repeat);
    }
    reports.insert(&report).await?;
    let email = OperatorEmail::Report {
        report,
        problem_number: problem.number,
        problem_address: problem.address.clone(),
    };
    // A failed email fails nothing: the Report is kept, and the person is thanked.
    let _ = operator.tell_operator(&email).await;
    Ok(ReportReceived::Stored)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::*;
    use crate::reports::application::fakes::{InMemoryOperator, InMemoryReports};

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const CLIENT: &str = "203.0.113.7";

    fn problem(id: u128) -> Uuid {
        Uuid::from_u128(id)
    }

    /// The **Problem** with the id `id`, which takes `id` as its number too.
    fn reported(id: u128) -> ReportedProblem {
        ReportedProblem {
            id: problem(id),
            number: i64::try_from(id).unwrap(),
            address: format!("https://problemas.example.test/problemas/{id}"),
        }
    }

    /// Sends `typed` about the **Problem** `id` from `client`, telling `operator`.
    fn send(
        reports: &InMemoryReports,
        operator: &InMemoryOperator,
        id: u128,
        typed: TypedReport<'_>,
        client: &str,
    ) -> Result<ReportReceived, SendReportError> {
        block_on(send_report(
            reports,
            operator,
            &reported(id),
            typed,
            client,
            NOW,
        ))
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
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(
            reports.reports(),
            [Report::new(problem(1), SPAM, CLIENT.to_owned(), NOW).unwrap()]
        );
    }

    #[test]
    fn a_stored_report_is_emailed_to_the_operator_with_the_problems_number_and_address() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();

        send(&reports, &operator, 1, SPAM, CLIENT).unwrap();

        assert_eq!(
            operator.told(),
            [OperatorEmail::Report {
                report: Report::new(problem(1), SPAM, CLIENT.to_owned(), NOW).unwrap(),
                problem_number: 1,
                problem_address: "https://problemas.example.test/problemas/1".to_owned(),
            }]
        );
    }

    #[test]
    fn a_report_the_operator_cannot_be_emailed_is_stored_all_the_same() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();
        operator.fail();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(reports.reports().len(), 1);
    }

    #[test]
    fn a_report_that_breaks_a_rule_is_refused_and_nothing_is_stored() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();
        let typed = TypedReport {
            reply_address: "ana@correo",
            ..SPAM
        };

        let received = send(&reports, &operator, 1, typed, CLIENT);

        assert_eq!(
            received,
            Err(SendReportError::Refused(ReportError::InvalidReplyAddress))
        );
        assert_eq!(reports.reports(), []);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn a_report_that_breaks_a_rule_is_refused_before_storage_is_asked() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();
        reports.fail();
        let typed = TypedReport { reason: "", ..SPAM };

        let received = send(&reports, &operator, 1, typed, CLIENT);

        assert_eq!(
            received,
            Err(SendReportError::Refused(ReportError::NoReason))
        );
    }

    #[test]
    fn a_second_report_of_a_problem_from_a_client_within_24_hours_is_not_stored_twice() {
        let first = earlier_report(problem(1), CLIENT, NOW - Duration::hours(23));
        let reports = InMemoryReports::default().with_report(first.clone());
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Repeat));
        assert_eq!(reports.reports(), [first]);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn a_report_from_a_client_24_hours_after_its_last_about_the_problem_is_stored() {
        let first = earlier_report(problem(1), CLIENT, NOW - REPEAT_WINDOW);
        let reports = InMemoryReports::default().with_report(first);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(reports.reports().len(), 2);
    }

    #[test]
    fn a_report_of_another_problem_or_from_another_client_is_no_repeat() {
        let reports = InMemoryReports::default()
            .with_report(earlier_report(problem(2), CLIENT, NOW))
            .with_report(earlier_report(problem(1), "198.51.100.1", NOW));
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(reports.reports().len(), 3);
    }

    #[test]
    fn a_report_that_cannot_be_stored_is_an_error() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();
        reports.fail();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Err(SendReportError::Repository(RepositoryError)));
        assert_eq!(operator.told(), []);
    }
}

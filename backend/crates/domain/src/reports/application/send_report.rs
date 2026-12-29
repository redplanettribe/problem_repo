use time::{Duration, OffsetDateTime};

use super::ports::{ReportRepository, ReportsCounted};
use crate::members::application::{OperatorEmail, OperatorEmailSender, RepositoryError};
use crate::reports::{Report, ReportCap, ReportError, Reported, TypedReport};

/// How long after a client's **Report** about a post or a **Comment** another one from it about the
/// same one is a repeat (spec #202).
pub const REPEAT_WINDOW: Duration = Duration::hours(24);

/// What became of a **Report** the site accepted. The person is thanked either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportReceived {
    /// The **Report** was stored and emailed to the **Operator**.
    Stored,
    /// The **Report** was stored and filled the site-wide `cap`: its email warned the
    /// **Operator** that the next ones will not be emailed until the window rolls over.
    StoredFillingSiteCap(ReportCap),
    /// The **Report** was stored but not emailed: the site-wide cap was already full.
    StoredOverSiteCap,
    /// The same client reported the same post, or the same **Comment**, within
    /// [`REPEAT_WINDOW`], so nothing was stored twice.
    Repeat,
}

/// Why a **Report** was not accepted. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SendReportError {
    /// What was typed breaks a rule of the **Report**.
    #[error(transparent)]
    Refused(#[from] ReportError),
    /// The client already sent as many **Reports** as one of [`ReportCap::PER_CLIENT`]
    /// allows.
    #[error("the client sent too many Reports")]
    TooMany,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Keeps the **Report** `typed` about `reported`, sent from `client` at `now`, and emails it to
/// the **Operator**, unless the same client reported the same post, or the same **Comment**,
/// within [`REPEAT_WINDOW`].
///
/// The caps count stored **Reports**, whatever each is about, in rolling windows (spec #202).
/// A client over one of [`ReportCap::PER_CLIENT`] is refused. Once the site is over one of
/// [`ReportCap::SITE_WIDE`], a **Report** is still stored but not emailed; the one that fills a cap
/// is emailed with a warning, so the Operator hears of it once.
///
/// The **Report** is stored whether or not the email goes out: the sender has logged why it
/// did not, and the Report stays where the Operator can read it later.
///
/// # Errors
///
/// [`SendReportError::Refused`] when `typed` breaks a rule of the **Report**, judged before
/// storage is asked anything; [`SendReportError::TooMany`] when the client is over its cap;
/// [`SendReportError::Repository`] when storage fails, and then no email is sent.
pub async fn send_report<R: ReportRepository, O: OperatorEmailSender>(
    reports: &R,
    operator: &O,
    reported: &Reported,
    typed: TypedReport<'_>,
    client: &str,
    now: OffsetDateTime,
) -> Result<ReportReceived, SendReportError> {
    let report = Report::new(reported.subject(), typed, client.to_owned(), now)?;
    for cap in ReportCap::PER_CLIENT {
        let sent = reports
            .count_received_since(ReportsCounted::FromClient(client), cap.window_start(now))
            .await?;
        if sent >= cap.limit() {
            return Err(SendReportError::TooMany);
        }
    }
    if reports
        .has_reported_since(reported.subject(), client, now - REPEAT_WINDOW)
        .await?
    {
        return Ok(ReportReceived::Repeat);
    }
    // Counted before the insert, so a failed count stores nothing; Reports landing in the same
    // instant may overshoot a cap by a few, or warn twice.
    let site = site_caps(reports, now).await?;
    reports.insert(&report).await?;
    let fills_site_cap = match site {
        SiteCaps::Over => return Ok(ReportReceived::StoredOverSiteCap),
        SiteCaps::Open => None,
        SiteCaps::Filled(cap) => Some(cap),
    };
    let email = OperatorEmail::Report {
        report,
        reported: Box::new(reported.clone()),
        fills_site_cap,
    };
    // A failed email fails nothing: the Report is kept, and the person is thanked.
    let _ = operator.tell_operator(&email).await;
    Ok(fills_site_cap.map_or(ReportReceived::Stored, ReportReceived::StoredFillingSiteCap))
}

/// Where one more **Report** at `now` leaves the site-wide caps.
enum SiteCaps {
    /// Every cap still has room after it.
    Open,
    /// It fills this cap, the one with the longest window when it fills several.
    Filled(ReportCap),
    /// A cap was already full without it.
    Over,
}

async fn site_caps<R: ReportRepository>(
    reports: &R,
    now: OffsetDateTime,
) -> Result<SiteCaps, RepositoryError> {
    let mut site = SiteCaps::Open;
    for cap in ReportCap::SITE_WIDE {
        let stored = reports
            .count_received_since(ReportsCounted::AcrossTheSite, cap.window_start(now))
            .await?;
        if stored >= cap.limit() {
            return Ok(SiteCaps::Over);
        }
        if stored + 1 == cap.limit() {
            site = SiteCaps::Filled(cap);
        }
    }
    Ok(site)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use uuid::Uuid;

    use super::*;
    use crate::members::application::fakes::InMemoryOperator;
    use crate::problems::PostId;
    use crate::reports::application::fakes::InMemoryReports;
    use crate::reports::{ReportSubject, ReportedComment, ReportedPost};

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const CLIENT: &str = "203.0.113.7";

    fn problem(id: u128) -> ReportSubject {
        ReportSubject::Post(PostId::problem(Uuid::from_u128(id)))
    }

    /// The **Problem** with the id `id`, which takes `id` as its number too.
    fn reported(id: u128) -> Reported {
        Reported::Post(ReportedPost {
            id: PostId::problem(Uuid::from_u128(id)),
            number: i64::try_from(id).unwrap(),
            address: format!("https://problemas.example.test/problemas/{id}"),
        })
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

    fn earlier_report(subject: ReportSubject, client: &str, received_at: OffsetDateTime) -> Report {
        Report::new(subject, SPAM, client.to_owned(), received_at).unwrap()
    }

    /// Reports with `count` **Reports** on record from `client`, each about another
    /// **Problem**, the latest received `latest_ago` ago and each one `apart` before the next.
    fn sent_from(
        client: &str,
        count: u32,
        latest_ago: Duration,
        apart: Duration,
    ) -> InMemoryReports {
        (0..count).fold(InMemoryReports::default(), |reports, index| {
            let received_at = NOW - latest_ago - apart * index;
            let about = problem(1_000 + u128::from(index));
            reports.with_report(earlier_report(about, client, received_at))
        })
    }

    /// Reports with `count` **Reports** on record, each from another client about another
    /// **Problem**, the latest received `latest_ago` ago and each one `apart` before the next.
    fn stored_across_the_site(
        count: u32,
        latest_ago: Duration,
        apart: Duration,
    ) -> InMemoryReports {
        (0..count).fold(InMemoryReports::default(), |reports, index| {
            let received_at = NOW - latest_ago - apart * index;
            let about = problem(1_000 + u128::from(index));
            let client = format!("198.51.100.{index}");
            reports.with_report(earlier_report(about, &client, received_at))
        })
    }

    /// What the **Operator** was told of the last **Report**, about the **Problem** 1, when it
    /// fills `cap`.
    fn the_report_filling(cap: Option<ReportCap>) -> OperatorEmail {
        OperatorEmail::Report {
            report: Report::new(problem(1), SPAM, CLIENT.to_owned(), NOW).unwrap(),
            reported: Box::new(reported(1)),
            fills_site_cap: cap,
        }
    }

    /// The **Solution** with the id `id`, which takes `id` as its number too, so it shares both
    /// with the **Problem** of [`reported`].
    fn reported_solution(id: u128) -> Reported {
        Reported::Post(ReportedPost {
            id: PostId::solution(Uuid::from_u128(id)),
            number: i64::try_from(id).unwrap(),
            address: format!("https://problemas.example.test/soluciones/{id}"),
        })
    }

    /// The **Comment** with the id `id`, which takes `id` as its number too and is under the
    /// **Problem** with the same, so it shares both with the **Post** it is under.
    fn reported_comment(id: u128) -> Reported {
        let Reported::Post(post) = reported(id) else {
            unreachable!("reported names a Problem");
        };
        Reported::Comment(ReportedComment {
            id: Uuid::from_u128(id),
            number: post.number,
            address: format!("{}/comentarios/{id}", post.address),
            post,
        })
    }

    const MINUTE: Duration = Duration::minutes(1);
    const HOURLY: ReportCap = ReportCap::SITE_WIDE[0];
    const DAILY: ReportCap = ReportCap::SITE_WIDE[1];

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
                reported: Box::new(reported(1)),
                fills_site_cap: None,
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

    #[test]
    fn a_clients_fourth_report_of_an_hour_is_refused_and_nothing_is_stored_or_emailed() {
        let reports = sent_from(CLIENT, 3, MINUTE, MINUTE * 10);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Err(SendReportError::TooMany));
        assert_eq!(reports.reports().len(), 3);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn a_report_received_an_hour_ago_has_left_a_clients_hourly_window() {
        let reports = sent_from(CLIENT, 3, Duration::minutes(40), Duration::minutes(10));
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(reports.reports().len(), 4);
    }

    #[test]
    fn a_clients_eleventh_report_of_a_day_is_refused_and_nothing_is_stored() {
        let reports = sent_from(CLIENT, 10, Duration::hours(1), Duration::hours(2));
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Err(SendReportError::TooMany));
        assert_eq!(reports.reports().len(), 10);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn a_report_received_a_day_ago_has_left_a_clients_daily_window() {
        let reports = sent_from(CLIENT, 10, Duration::hours(6), Duration::hours(2));
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
    }

    #[test]
    fn another_clients_reports_do_not_count_toward_a_clients_cap() {
        let reports = sent_from("198.51.100.1", 10, MINUTE, MINUTE);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
    }

    #[test]
    fn a_client_over_its_cap_is_refused_before_a_repeat_is_looked_for() {
        let repeat = earlier_report(problem(1), CLIENT, NOW - MINUTE * 5);
        let reports = sent_from(CLIENT, 2, MINUTE, MINUTE).with_report(repeat);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Err(SendReportError::TooMany));
    }

    #[test]
    fn the_report_that_fills_the_sites_hourly_cap_is_stored_and_its_email_warns_the_operator() {
        let reports = stored_across_the_site(29, MINUTE, MINUTE);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::StoredFillingSiteCap(HOURLY)));
        assert_eq!(reports.reports().len(), 30);
        assert_eq!(operator.told(), [the_report_filling(Some(HOURLY))]);
        assert_eq!((HOURLY.limit(), HOURLY.window()), (30, Duration::hours(1)));
    }

    #[test]
    fn a_report_over_the_sites_hourly_cap_is_stored_and_not_emailed() {
        let reports = stored_across_the_site(30, MINUTE, MINUTE);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::StoredOverSiteCap));
        assert_eq!(reports.reports().len(), 31);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn emails_resume_once_the_sites_hourly_window_has_rolled_over() {
        let reports = stored_across_the_site(30, Duration::hours(1), Duration::ZERO);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
        assert_eq!(operator.told(), [the_report_filling(None)]);
    }

    #[test]
    fn the_report_that_fills_the_sites_daily_cap_is_stored_and_its_email_warns_the_operator() {
        let reports = stored_across_the_site(99, Duration::hours(1), MINUTE * 10);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::StoredFillingSiteCap(DAILY)));
        assert_eq!(operator.told(), [the_report_filling(Some(DAILY))]);
        assert_eq!((DAILY.limit(), DAILY.window()), (100, Duration::hours(24)));
    }

    #[test]
    fn a_report_over_the_sites_daily_cap_is_stored_and_not_emailed() {
        let reports = stored_across_the_site(100, Duration::hours(1), MINUTE * 10);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::StoredOverSiteCap));
        assert_eq!(reports.reports().len(), 101);
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn emails_resume_once_the_sites_daily_window_has_rolled_over() {
        let reports = stored_across_the_site(100, Duration::hours(24), Duration::ZERO);
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::Stored));
    }

    #[test]
    fn a_report_that_fills_both_site_caps_at_once_warns_of_the_daily_one() {
        let reports = stored_across_the_site(29, MINUTE, Duration::ZERO).with_reports(
            stored_across_the_site(70, Duration::hours(2), Duration::ZERO),
        );
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::StoredFillingSiteCap(DAILY)));
    }

    #[test]
    fn a_report_over_one_site_cap_is_not_emailed_even_when_it_fills_another() {
        let reports = stored_across_the_site(29, MINUTE, Duration::ZERO).with_reports(
            stored_across_the_site(71, Duration::hours(2), Duration::ZERO),
        );
        let operator = InMemoryOperator::default();

        let received = send(&reports, &operator, 1, SPAM, CLIENT);

        assert_eq!(received, Ok(ReportReceived::StoredOverSiteCap));
        assert_eq!(operator.told(), []);
    }

    #[test]
    fn a_report_about_a_solution_is_stored_and_emailed_as_one_about_a_solution() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();
        let solution = reported_solution(1);

        let received = block_on(send_report(
            &reports, &operator, &solution, SPAM, CLIENT, NOW,
        ));

        assert_eq!(received, Ok(ReportReceived::Stored));
        let report = Report::new(solution.subject(), SPAM, CLIENT.to_owned(), NOW).unwrap();
        assert_eq!(reports.reports(), std::slice::from_ref(&report));
        assert_eq!(
            operator.told(),
            [OperatorEmail::Report {
                report,
                reported: Box::new(solution),
                fills_site_cap: None,
            }]
        );
    }

    #[test]
    fn a_report_of_a_solution_repeats_the_clients_last_about_it_and_not_one_about_a_problem() {
        let reports = InMemoryReports::default().with_report(earlier_report(
            problem(1),
            CLIENT,
            NOW - MINUTE,
        ));
        let operator = InMemoryOperator::default();
        let report = || {
            block_on(send_report(
                &reports,
                &operator,
                &reported_solution(1),
                SPAM,
                CLIENT,
                NOW,
            ))
        };

        assert_eq!(report(), Ok(ReportReceived::Stored));
        assert_eq!(report(), Ok(ReportReceived::Repeat));
        assert_eq!(reports.reports().len(), 2);
    }

    #[test]
    fn reports_about_both_kinds_count_together_toward_a_clients_cap_and_the_sites() {
        let of_a_client = sent_from(CLIENT, 3, MINUTE, MINUTE);
        let across_the_site = stored_across_the_site(29, MINUTE, MINUTE);
        let operator = InMemoryOperator::default();
        let report = |reports| {
            block_on(send_report(
                reports,
                &operator,
                &reported_solution(1),
                SPAM,
                CLIENT,
                NOW,
            ))
        };

        assert_eq!(report(&of_a_client), Err(SendReportError::TooMany));
        assert_eq!(
            report(&across_the_site),
            Ok(ReportReceived::StoredFillingSiteCap(HOURLY))
        );
    }

    #[test]
    fn a_report_about_a_comment_is_stored_and_emailed_as_one_about_a_comment_and_its_post() {
        let reports = InMemoryReports::default();
        let operator = InMemoryOperator::default();
        let comment = reported_comment(1);

        let received = block_on(send_report(
            &reports, &operator, &comment, SPAM, CLIENT, NOW,
        ));

        assert_eq!(received, Ok(ReportReceived::Stored));
        let subject = ReportSubject::Comment(Uuid::from_u128(1));
        let report = Report::new(subject, SPAM, CLIENT.to_owned(), NOW).unwrap();
        assert_eq!(reports.reports(), std::slice::from_ref(&report));
        assert_eq!(
            operator.told(),
            [OperatorEmail::Report {
                report,
                reported: Box::new(comment),
                fills_site_cap: None,
            }]
        );
    }

    #[test]
    fn a_report_of_a_comment_repeats_the_clients_last_about_it_and_not_one_about_its_post() {
        let on_its_post = earlier_report(problem(1), CLIENT, NOW - MINUTE);
        let reports = InMemoryReports::default().with_report(on_its_post);
        let operator = InMemoryOperator::default();
        let report = || {
            let comment = reported_comment(1);
            block_on(send_report(
                &reports, &operator, &comment, SPAM, CLIENT, NOW,
            ))
        };

        assert_eq!(report(), Ok(ReportReceived::Stored));
        assert_eq!(report(), Ok(ReportReceived::Repeat));
        assert_eq!(reports.reports().len(), 2);
    }

    #[test]
    fn a_report_about_a_comment_counts_with_those_about_posts_toward_every_cap() {
        let of_a_client = sent_from(CLIENT, 3, MINUTE, MINUTE);
        let across_the_site = stored_across_the_site(29, MINUTE, MINUTE);
        let operator = InMemoryOperator::default();
        let report = |reports, reported| {
            block_on(send_report(
                reports, &operator, &reported, SPAM, CLIENT, NOW,
            ))
        };

        assert_eq!(
            report(&of_a_client, reported_comment(1)),
            Err(SendReportError::TooMany)
        );
        assert_eq!(
            report(&across_the_site, reported_comment(1)),
            Ok(ReportReceived::StoredFillingSiteCap(HOURLY))
        );
        assert_eq!(
            report(&across_the_site, reported(1)),
            Ok(ReportReceived::StoredOverSiteCap)
        );
    }
}

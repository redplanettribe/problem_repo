//! A handwritten in-memory fake of the port, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;

use super::ports::{ReportRepository, ReportsCounted};
use crate::members::application::RepositoryError;
use crate::reports::{Report, ReportSubject};

/// **Reports** kept in memory. It can be told to fail.
#[derive(Default)]
pub struct InMemoryReports {
    reports: RefCell<Vec<Report>>,
    failing: Cell<bool>,
}

impl InMemoryReports {
    /// Keeps `report` as storage would hand it back.
    pub fn with_report(self, report: Report) -> Self {
        self.reports.borrow_mut().push(report);
        self
    }

    /// Keeps every **Report** `other` keeps too.
    pub fn with_reports(self, other: Self) -> Self {
        self.reports.borrow_mut().extend(other.reports());
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every **Report** kept, oldest first.
    pub fn reports(&self) -> Vec<Report> {
        self.reports.borrow().clone()
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl ReportRepository for InMemoryReports {
    async fn has_reported_since(
        &self,
        subject: ReportSubject,
        client: &str,
        after: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        self.check()?;
        Ok(self.reports.borrow().iter().any(|report| {
            report.subject() == subject
                && report.client() == Some(client)
                && report.received_at() > after
        }))
    }

    async fn count_received_since(
        &self,
        counted: ReportsCounted<'_>,
        after: OffsetDateTime,
    ) -> Result<u32, RepositoryError> {
        self.check()?;
        let count = self
            .reports
            .borrow()
            .iter()
            .filter(|report| report.received_at() > after)
            .filter(|report| match counted {
                ReportsCounted::FromClient(client) => report.client() == Some(client),
                ReportsCounted::AcrossTheSite => true,
            })
            .count();
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    async fn insert(&self, report: &Report) -> Result<(), RepositoryError> {
        self.check()?;
        self.reports.borrow_mut().push(report.clone());
        Ok(())
    }

    async fn clear_clients(
        &self,
        received_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.check()?;
        let mut reports = self.reports.borrow_mut();
        for report in reports.iter_mut() {
            if report.received_at() <= received_at_or_before {
                *report = report.clone().without_client();
            }
        }
        Ok(())
    }

    async fn delete_reports(
        &self,
        received_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.check()?;
        self.reports
            .borrow_mut()
            .retain(|report| report.received_at() > received_at_or_before);
        Ok(())
    }
}

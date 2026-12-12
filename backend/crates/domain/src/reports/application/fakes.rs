//! A handwritten in-memory fake of the port, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{ReportRepository, ReportsCounted};
use crate::members::application::{
    OperatorEmail, OperatorEmailSender, RepositoryError, SenderError,
};
use crate::reports::Report;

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
        problem_id: Uuid,
        client: &str,
        after: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        self.check()?;
        Ok(self.reports.borrow().iter().any(|report| {
            report.problem_id() == problem_id
                && report.client() == client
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
                ReportsCounted::FromClient(client) => report.client() == client,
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
}

/// A sender that keeps what the **Operator** was told. It can be told to fail.
#[derive(Default)]
pub struct InMemoryOperator {
    told: RefCell<Vec<OperatorEmail>>,
    failing: Cell<bool>,
}

impl InMemoryOperator {
    /// Makes every later email fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every email sent to the Operator, oldest first.
    pub fn told(&self) -> Vec<OperatorEmail> {
        self.told.borrow().clone()
    }
}

impl OperatorEmailSender for InMemoryOperator {
    async fn tell_operator(&self, email: &OperatorEmail) -> Result<(), SenderError> {
        if self.failing.get() {
            return Err(SenderError);
        }
        self.told.borrow_mut().push(email.clone());
        Ok(())
    }
}

//! A handwritten in-memory fake of the port, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::ReportRepository;
use crate::members::application::RepositoryError;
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

    async fn insert(&self, report: &Report) -> Result<(), RepositoryError> {
        self.check()?;
        self.reports.borrow_mut().push(report.clone());
        Ok(())
    }
}

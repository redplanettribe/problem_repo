use time::OffsetDateTime;
use uuid::Uuid;

use crate::members::application::RepositoryError;
use crate::reports::Report;

/// Where **Reports** are kept (spec #202).
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait ReportRepository {
    /// Whether `client` sent a **Report** about the **Problem** `problem_id` that was received
    /// after `after`.
    async fn has_reported_since(
        &self,
        problem_id: Uuid,
        client: &str,
        after: OffsetDateTime,
    ) -> Result<bool, RepositoryError>;

    /// Stores `report`.
    async fn insert(&self, report: &Report) -> Result<(), RepositoryError>;
}

use time::OffsetDateTime;
use uuid::Uuid;

use crate::members::application::RepositoryError;
use crate::reports::Report;

/// Which stored **Reports** a cap counts (spec #202).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportsCounted<'a> {
    /// The **Reports** one client sent; the client is named as the adapter groups it, an IPv4
    /// address or the /64 of an IPv6 address (ADR 0015).
    FromClient(&'a str),
    /// Every **Report** the site stored.
    AcrossTheSite,
}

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

    /// How many of the `counted` **Reports** were received after `after`.
    async fn count_received_since(
        &self,
        counted: ReportsCounted<'_>,
        after: OffsetDateTime,
    ) -> Result<u32, RepositoryError>;

    /// Stores `report`.
    async fn insert(&self, report: &Report) -> Result<(), RepositoryError>;

    /// Clears the client of every **Report** received at or before
    /// `received_at_or_before`.
    async fn clear_clients(
        &self,
        received_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Deletes every **Report** received at or before `received_at_or_before`.
    async fn delete_reports(
        &self,
        received_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

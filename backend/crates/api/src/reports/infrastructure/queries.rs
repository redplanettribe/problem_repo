use sqlx::PgPool;
use time::OffsetDateTime;

use super::read_models::ReportReadModel;

/// Every **Report** received at or after `since`, oldest first.
///
/// It reads `problems` directly, not through `visible_problems!`: the **Reports** of a
/// **Problem** nobody may see any more are still the Operator's to read.
///
/// # Errors
///
/// The database's error.
pub async fn received_since(
    pool: &PgPool,
    since: OffsetDateTime,
) -> Result<Vec<ReportReadModel>, sqlx::Error> {
    sqlx::query_as!(
        ReportReadModel,
        r#"SELECT reports.received_at, problems.number AS problem_number, reports.reason,
                  reports.text, reports.reply_address
           FROM reports JOIN problems ON problems.id = reports.problem_id
           WHERE reports.received_at >= $1
           ORDER BY reports.received_at, reports.id"#,
        since,
    )
    .fetch_all(pool)
    .await
}

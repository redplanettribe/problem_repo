use domain::problems::PostKind;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::read_models::ReportReadModel;

/// Every **Report** about a post received at or after `since`, oldest first.
///
/// It reads `problems` and `solutions` directly, not through `visible_problems!` and
/// `visible_solutions!`: the **Reports** of a post nobody may see any more are still the
/// Operator's to read.
///
/// # Errors
///
/// The database's error.
pub async fn received_since(
    pool: &PgPool,
    since: OffsetDateTime,
) -> Result<Vec<ReportReadModel>, sqlx::Error> {
    // Each Report listed is about one post, so exactly one of the two joins finds a row. One about
    // neither is about something a newer release stored before a rollback (ADR 0007): it is
    // skipped, since with no number to read it would fail the whole list.
    let reports = sqlx::query!(
        r#"SELECT reports.received_at, reports.solution_id IS NOT NULL AS "about_a_solution!",
                  COALESCE(problems.number, solutions.number) AS "number!",
                  COALESCE(problems.title, solutions.name) AS "title!",
                  reports.reason, reports.text, reports.reply_address
           FROM reports
           LEFT JOIN problems ON problems.id = reports.problem_id
           LEFT JOIN solutions ON solutions.id = reports.solution_id
           WHERE reports.received_at >= $1
             AND num_nonnulls(reports.problem_id, reports.solution_id) = 1
           ORDER BY reports.received_at, reports.id"#,
        since,
    )
    .fetch_all(pool)
    .await?;
    Ok(reports
        .into_iter()
        .map(|report| ReportReadModel {
            received_at: report.received_at,
            kind: if report.about_a_solution {
                PostKind::Solution
            } else {
                PostKind::Problem
            },
            number: report.number,
            title: report.title,
            reason: report.reason,
            text: report.text,
            reply_address: report.reply_address,
        })
        .collect())
}

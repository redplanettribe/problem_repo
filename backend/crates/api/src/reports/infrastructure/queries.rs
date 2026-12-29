use domain::problems::PostNumber;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::read_models::ReportReadModel;

/// Every **Report** received at or after `since`, about a post or a **Comment**, oldest first.
///
/// It reads `problems`, `solutions` and `comments` directly, not through `visible_problems!`,
/// `visible_solutions!` and `visible_comments!`: the **Reports** of what nobody may see any more are
/// still the Operator's to read.
///
/// # Errors
///
/// The database's error.
pub async fn received_since(
    pool: &PgPool,
    since: OffsetDateTime,
) -> Result<Vec<ReportReadModel>, sqlx::Error> {
    // Each Report listed is about one post, by itself or through its Comment, so exactly one of the
    // two joins of a post finds a row. One about none of the three is about something a newer
    // release stored before a rollback (ADR 0007): it is skipped, since with no number to read it
    // would fail the whole list.
    let reports = sqlx::query!(
        r#"SELECT reports.received_at, comments.number AS "comment?",
                  problems.number AS "problem?", COALESCE(problems.number, solutions.number) AS "number!",
                  COALESCE(problems.title, solutions.name) AS "title!",
                  reports.reason, reports.text, reports.reply_address
           FROM reports
           LEFT JOIN comments ON comments.id = reports.comment_id
           LEFT JOIN problems ON problems.id = COALESCE(reports.problem_id, comments.problem_id)
           LEFT JOIN solutions ON solutions.id = COALESCE(reports.solution_id, comments.solution_id)
           WHERE reports.received_at >= $1
             AND num_nonnulls(reports.problem_id, reports.solution_id, reports.comment_id) = 1
           ORDER BY reports.received_at, reports.id"#,
        since,
    )
    .fetch_all(pool)
    .await?;
    Ok(reports
        .into_iter()
        .map(|report| ReportReadModel {
            received_at: report.received_at,
            comment: report.comment,
            post: if report.problem.is_some() {
                PostNumber::problem(report.number)
            } else {
                PostNumber::solution(report.number)
            },
            title: report.title,
            reason: report.reason,
            text: report.text,
            reply_address: report.reply_address,
        })
        .collect())
}

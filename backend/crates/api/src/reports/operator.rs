use std::fmt::Write as _;

use time::{Date, OffsetDateTime, UtcOffset};

use super::infrastructure::{ReportReadModel, received_since};
use super::post_page::post_page_path;
use crate::comments::comment_path;
use crate::operator_arguments::{NotADate, date_given};

/// The day `backend report list --since <date>` lists **Reports** from, read from `since`,
/// a date written as `YYYY-MM-DD`. The command reads it before it connects to anything.
///
/// # Errors
///
/// [`NotADate`] when `since` is not a date written that way, a time included.
pub fn report_list_since(since: &str) -> Result<Date, NotADate> {
    date_given(since)
}

/// `backend report list` could not read the **Reports**. Why is already in the log.
#[derive(Debug, thiserror::Error)]
#[error("the Reports could not be read")]
pub struct ListReportsError;

/// Every stored **Report** received since the start of `since`, in UTC, oldest first, as the text
/// `backend report list` prints: for each, when it was received, the kind and the number of the
/// post it is about, or the number of the **Comment**, the path of that post's page, or the one
/// that redirects to the **Comment**, the reason, the reply address and the text, with a blank line
/// between two (specs #202, #333 and #480). It is how no **Report** is lost when its
/// email stopped at the site-wide cap or failed.
///
/// The text's lines are indented, so none can pass for the next field or the next
/// **Report**. When none was received, the text says so.
///
/// # Errors
///
/// [`ListReportsError`] when the database refused.
pub async fn list_reports(pool: &sqlx::PgPool, since: Date) -> Result<String, ListReportsError> {
    let reports = received_since(pool, since.midnight().assume_utc())
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the Reports");
            ListReportsError
        })?;
    if reports.is_empty() {
        return Ok(format!("No Report was received since {since}.\n"));
    }
    let listed: Vec<String> = reports.iter().map(listed).collect();
    Ok(listed.join("\n"))
}

/// One **Report** as the list prints it.
fn listed(report: &ReportReadModel) -> String {
    // A number says what it names only beside its kind: each is numbered apart.
    let post_page = post_page_path(report.post, &report.title);
    let (kind, number, address) = match report.comment {
        Some(number) => ("Comment", number, comment_path(&post_page, number)),
        None => (report.post.kind.term(), report.post.number, post_page),
    };
    let mut listed = format!(
        "Received {} about {kind} {number}\nAddress: {address}\nReason: {}\nReply address: {}\n",
        received(report.received_at),
        report.reason,
        report.reply_address.as_deref().unwrap_or("none"),
    );
    if report.text.is_empty() {
        listed.push_str("Text: none\n");
    } else {
        listed.push_str("Text:\n");
        for line in report.text.lines() {
            // Writing to a String cannot fail.
            let _ = writeln!(listed, "  {line}");
        }
    }
    listed
}

/// When the **Report** was received, to the second, in UTC, as its email names it.
fn received(at: OffsetDateTime) -> String {
    let at = at.to_offset(UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

use std::fmt::Write as _;

use time::{Date, Month, OffsetDateTime, UtcOffset};

use super::infrastructure::{ReportReadModel, received_since};

/// What `backend report list --since` was given is not a date written as `YYYY-MM-DD`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a date; write it as YYYY-MM-DD, such as 2026-12-01")]
pub struct NotADate(String);

/// The day `backend report list --since <date>` lists **Reports** from, read from `since`,
/// a date written as `YYYY-MM-DD`. The command reads it before it connects to anything.
///
/// # Errors
///
/// [`NotADate`] when `since` is not a date written that way, a time included.
pub fn report_list_since(since: &str) -> Result<Date, NotADate> {
    read_date(since).ok_or_else(|| NotADate(since.to_owned()))
}

fn read_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |part: &str, length: usize| {
        part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if parts.next().is_some() || !digits(year, 4) || !digits(month, 2) || !digits(day, 2) {
        return None;
    }
    let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()
}

/// `backend report list` could not read the **Reports**. Why is already in the log.
#[derive(Debug, thiserror::Error)]
#[error("the Reports could not be read")]
pub struct ListReportsError;

/// Every stored **Report** received since the start of `since`, in UTC, oldest first, as the
/// text `backend report list` prints: for each, when it was received, the number of the
/// **Problem** it is about, the reason, the reply address and the text, with a blank line
/// between two (spec #202). It is how no **Report** is lost when its email stopped at the
/// site-wide cap or failed.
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
    let mut listed = format!(
        "Received {} about Problem {}\nReason: {}\nReply address: {}\n",
        received(report.received_at),
        report.problem_number,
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

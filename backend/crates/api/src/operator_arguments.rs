//! What several features' Operator commands are given and read alike: a date, such as
//! `backend report list --since` and `backend member block --until`, and the four reasons of
//! a **Report**, which `backend member block` and the commands that hide and remove a **Problem**,
//! a **Solution** or a **Comment** take.

use domain::reports::ReportReason;
use time::{Date, Month};

/// The names of the four reasons, as the commands take them, for the message that refuses
/// another: "personal-data, spam, offensive-or-illegal or other".
pub fn reason_names() -> String {
    let names = ReportReason::ALL.map(ReportReason::name);
    let (last, others) = names.split_last().unwrap_or((&"", &[]));
    format!("{} or {last}", others.join(", "))
}

/// What a command was given is not a date written as `YYYY-MM-DD`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a date; write it as YYYY-MM-DD, such as 2026-12-01")]
pub struct NotADate(String);

/// The day `text` names, written strictly as `YYYY-MM-DD`. A command reads it before it
/// connects to anything.
///
/// # Errors
///
/// [`NotADate`] when `text` is not a date written that way, a time included.
pub fn date_given(text: &str) -> Result<Date, NotADate> {
    read_date(text).ok_or_else(|| NotADate(text.to_owned()))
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

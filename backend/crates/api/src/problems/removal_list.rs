//! The list of removals the **Operator** saves before a database backup is restored and hands
//! back afterwards, as text: one line per **Removed** post. Each kind of post has a list of its
//! own, which the commands of its feature write and read.
//!
//! A **Solution's** line starts with the word `solution`, and a **Problem's** with its number, as
//! the first release that wrote one did, so that a list saved then is still read. Neither kind's
//! list reads as the other's: the two are numbered apart, so one handed to the wrong command
//! would erase posts nobody removed.

use domain::problems::{ListedRemoval, PostKind};
use domain::reports::ReportReason;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::http::problem_number;

/// A line of a list of removals is not one that its kind's list holds. It carries the line's
/// number, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("line {0} of the list of removals cannot be read")]
pub struct UnreadableRemoval(pub usize);

/// The list of `removals`, all of posts of `kind`, in their order: for each, its number, when it
/// was removed, in RFC 3339, and the reason when a maintainer removed it, a space between them.
///
/// # Errors
///
/// When a removal's time cannot be written.
pub fn write_removals(
    kind: PostKind,
    removals: &[ListedRemoval],
) -> Result<String, time::error::Format> {
    let mut list = String::new();
    for removal in removals {
        let removed_at = removal.removed_at.format(&Rfc3339)?;
        if let Some(word) = first_word(kind) {
            list.push_str(&format!("{word} "));
        }
        list.push_str(&format!("{} {removed_at}", removal.number));
        if let Some(reason) = removal.reason {
            list.push_str(&format!(" {}", reason.name()));
        }
        list.push('\n');
    }
    Ok(list)
}

/// Every removal of `list`, one of posts of `kind`, in its order. Blank lines are skipped.
///
/// # Errors
///
/// [`UnreadableRemoval`] for the first line that is not one [`write_removals`] writes for `kind`.
pub fn read_removals(kind: PostKind, list: &str) -> Result<Vec<ListedRemoval>, UnreadableRemoval> {
    let lines = list.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| read_removal(kind, line).ok_or(UnreadableRemoval(index + 1)))
        .collect()
}

/// The word every line of the list of `kind` starts with, if it has one.
const fn first_word(kind: PostKind) -> Option<&'static str> {
    match kind {
        PostKind::Problem => None,
        PostKind::Solution => Some(kind.name()),
    }
}

/// The removal a line of the list of `kind` holds, or `None` when it is not one.
fn read_removal(kind: PostKind, line: &str) -> Option<ListedRemoval> {
    let mut fields = line.split_whitespace();
    if let Some(word) = first_word(kind)
        && fields.next() != Some(word)
    {
        return None;
    }
    // Both kinds write their number alike (ADR 0018).
    let number = problem_number(fields.next()?)?;
    let removed_at = OffsetDateTime::parse(fields.next()?, &Rfc3339).ok()?;
    let reason = match fields.next() {
        Some(reason) => Some(ReportReason::from_name(reason)?),
        None => None,
    };
    if fields.next().is_some() {
        return None;
    }
    Some(ListedRemoval {
        number,
        removed_at,
        reason,
    })
}

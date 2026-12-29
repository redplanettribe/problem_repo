//! The list of removals the **Operator** saves before a database backup is restored and hands
//! back afterwards, as text: one line per **Removed** post or **Comment**. Each kind of post has a
//! list of its own, and so have the **Comments**, which the commands of its feature write and read.
//!
//! A **Solution's** line starts with the word `solution` and a **Comment's** with `comment`, while a
//! **Problem's** starts with its number, as the first release that wrote one did, so that a list
//! saved then is still read. None of the lists reads as another: the three are numbered apart, so
//! one handed to the wrong command would erase what nobody removed.

use domain::problems::{ListedRemoval, PostKind};
use domain::reports::ReportReason;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::http::post_number;

/// What a list of removals is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovalsOf {
    /// The posts of one kind.
    Posts(PostKind),
    /// The **Comments**, under posts of both kinds, which have one numbering.
    Comments,
}

impl RemovalsOf {
    /// The word every line of the list starts with, if it has one.
    const fn first_word(self) -> Option<&'static str> {
        match self {
            Self::Posts(PostKind::Problem) => None,
            Self::Posts(PostKind::Solution) => Some(PostKind::Solution.name()),
            Self::Comments => Some("comment"),
        }
    }
}

/// A line of a list of removals is not one that the list it was read as holds. It carries the line's
/// number, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("line {0} of the list of removals cannot be read")]
pub struct UnreadableRemoval(pub usize);

/// The list of `removals`, all of what `of` says, in their order: for each, the word its list starts
/// a line with, if any, its number, when it was removed, in RFC 3339, and the reason when a
/// maintainer removed it, a space between them.
///
/// # Errors
///
/// When a removal's time cannot be written.
pub fn write_removals(
    of: RemovalsOf,
    removals: &[ListedRemoval],
) -> Result<String, time::error::Format> {
    let mut list = String::new();
    for removal in removals {
        let removed_at = removal.removed_at.format(&Rfc3339)?;
        if let Some(word) = of.first_word() {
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

/// Every removal of `list`, one of what `of` says, in its order. Blank lines are skipped.
///
/// # Errors
///
/// [`UnreadableRemoval`] for the first line that is not one [`write_removals`] writes for `of`.
pub fn read_removals(of: RemovalsOf, list: &str) -> Result<Vec<ListedRemoval>, UnreadableRemoval> {
    let lines = list.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| read_removal(of, line).ok_or(UnreadableRemoval(index + 1)))
        .collect()
}

/// The removal a line of the list of what `of` says holds, or `None` when it is not one.
fn read_removal(of: RemovalsOf, line: &str) -> Option<ListedRemoval> {
    let mut fields = line.split_whitespace();
    if let Some(word) = of.first_word()
        && fields.next() != Some(word)
    {
        return None;
    }
    let number = post_number(fields.next()?)?;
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

use domain::members::application::{
    OperatorEmail, OperatorEmailSender as _, SenderError, leave_the_site, reapply_leave,
};
use domain::members::{MemberId, Username};
use sqlx::PgPool;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::infrastructure::{
    PgMemberRepository, SenderAdapter, departures_that_hold_a_member_id, member_with_username,
};

/// The Operator's command could not finish. What failed is already in the log. The one thing
/// the command was doing did not happen: a **Member** who was leaving is as they were, and a
/// leave that was being applied again is not applied.
#[derive(Debug, thiserror::Error)]
#[error("the Operator's command could not finish")]
pub struct OperatorCommandError;

/// Sends the fixed test email to the **Operator** by the route a **Report** and the cap
/// warnings take, so a maintainer can prove the sending policy, the addresses and the mailbox
/// before anything else uses it (spec #202).
///
/// # Errors
///
/// [`SenderError`] when the sender refused the email; why is already in the log.
pub async fn send_operator_email_test(sender: &SenderAdapter) -> Result<(), SenderError> {
    sender.tell_operator(&OperatorEmail::Test).await
}

/// The **Member** known by `username` leaves the site now, for the Operator, who was asked
/// by email by a Member who can no longer log in (ADR 0017). It runs the use case the
/// "Sí, dejar el sitio" button runs, so the erasure is the same.
///
/// The name is read as the site reads one, on its folded form, so the Operator need not
/// match its capitals or accents. Answers the id the Member had, which is what the
/// Operator's log of the request keeps, or `None` when `username` is no Member's.
///
/// # Errors
///
/// [`OperatorCommandError`] when the database refused.
pub async fn leave_by_username(
    pool: &PgPool,
    username: &str,
) -> Result<Option<MemberId>, OperatorCommandError> {
    // Not `Username::new`: a Member's name must still be found if a rule tightened or a list
    // grew after they picked it.
    let username = Username::from_storage(username.to_owned());
    let member_id = member_with_username(pool, &username)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the Member with that Username");
            OperatorCommandError
        })?;
    let Some(member_id) = member_id else {
        return Ok(None);
    };
    let members = PgMemberRepository::new(pool);
    let left = leave_the_site(&members, member_id, OffsetDateTime::now_utc())
        .await
        .map_err(|_| OperatorCommandError)?;
    Ok(left.then_some(member_id))
}

/// The departures list: every departure that still holds the id the **Member** had, one per
/// line as `<Member id> <when they left, RFC 3339>`, from the earliest to the latest.
///
/// The Operator saves it before restoring a database backup, and hands it to
/// [`reapply_leaves`] afterwards (ADR 0017). It is read from the database that is about to be
/// replaced, since the backup holds no record of the leaves made after it was taken.
///
/// # Errors
///
/// [`OperatorCommandError`] when the database refused.
pub async fn list_departures(pool: &PgPool) -> Result<String, OperatorCommandError> {
    let departures = departures_that_hold_a_member_id(pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the departures");
            OperatorCommandError
        })?;
    let mut list = String::new();
    for (member_id, departed_at) in departures {
        let departed_at = departed_at.format(&Rfc3339).map_err(|error| {
            tracing::error!(%error, "cannot write when a Member left");
            OperatorCommandError
        })?;
        list.push_str(&format!("{member_id} {departed_at}\n"));
    }
    Ok(list)
}

/// What [`reapply_leaves`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeavesReapplied {
    /// How many departures the list held.
    pub listed: usize,
    /// How many of them named a **Member** the restored backup had brought back, who is
    /// erased again.
    pub erased_again: usize,
}

/// Why [`reapply_leaves`] could not finish.
#[derive(Debug, thiserror::Error)]
pub enum ReapplyLeavesError {
    /// A line of the departures list is not a **Member** id, a space and an RFC 3339 time.
    /// Nothing changed.
    #[error("line {0} of the departures list is not a Member id and the time they left")]
    UnreadableLine(usize),
    /// The database refused. The leaves before the one that failed are applied; running the
    /// command again applies the rest.
    #[error(transparent)]
    Failed(#[from] OperatorCommandError),
}

/// Applies again every leave in `departures`, the list [`list_departures`] wrote before a
/// database backup was restored, so that the restore brings no erased **Member** back
/// (ADR 0017).
///
/// Each **Member** listed whom the backup holds is erased as leaving erased them, and each
/// departure the backup does not hold is recorded again with the time the Member left. A
/// leave the restored database already holds is left alone, so running it twice changes
/// nothing more. The whole list is read before anything changes; blank lines are skipped.
///
/// # Errors
///
/// [`ReapplyLeavesError`]: a line that cannot be read, or the database's refusal.
pub async fn reapply_leaves(
    pool: &PgPool,
    departures: &str,
) -> Result<LeavesReapplied, ReapplyLeavesError> {
    let departures = read_departures(departures)?;
    let members = PgMemberRepository::new(pool);
    let mut erased_again = 0;
    for &(member_id, departed_at) in &departures {
        let erased = reapply_leave(&members, member_id, departed_at)
            .await
            .map_err(|_| OperatorCommandError)?;
        erased_again += usize::from(erased);
    }
    Ok(LeavesReapplied {
        listed: departures.len(),
        erased_again,
    })
}

/// Every departure of the list, in its order.
fn read_departures(list: &str) -> Result<Vec<(MemberId, OffsetDateTime)>, ReapplyLeavesError> {
    let lines = list.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            read_departure(line).ok_or(ReapplyLeavesError::UnreadableLine(index + 1))
        })
        .collect()
}

/// The departure a line of the list holds, or `None` when it is not one.
fn read_departure(line: &str) -> Option<(MemberId, OffsetDateTime)> {
    let (member_id, departed_at) = line.trim().split_once(' ')?;
    let member_id = Uuid::try_parse(member_id).ok()?;
    let departed_at = OffsetDateTime::parse(departed_at, &Rfc3339).ok()?;
    Some((MemberId::new(member_id), departed_at))
}

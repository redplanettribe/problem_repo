use domain::members::application::leave_the_site;
use domain::members::{MemberId, Username};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{PgMemberRepository, member_with_username};

/// The Operator's command could not finish. What failed is already in the log, and nothing
/// changed: the **Member** is as they were.
#[derive(Debug, thiserror::Error)]
#[error("the Operator's command could not finish")]
pub struct OperatorCommandError;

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

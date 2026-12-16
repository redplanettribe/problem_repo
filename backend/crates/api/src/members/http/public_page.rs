use domain::members::Username;
use sqlx::PgPool;

use crate::http::error::AppError;
use crate::members::infrastructure::{NamedMember, member_named};

/// The **Member** whose **Public page** a path names by the Username `typed`, in any capitals and
/// accents, for the read of each list of the page.
///
/// # Errors
///
/// [`AppError::NoMember`] when it is no Member's, as once they left the site, or could not be a
/// Username; and the database's failure.
pub async fn public_page_member(pool: &PgPool, typed: String) -> Result<NamedMember, AppError> {
    // Folded by the `domain` crate, but not `Username::new`: a Member's name must still be found
    // if a rule tightened or a list grew after they picked it, and a text that could not be a
    // Username folds to no Member's and answers the `404` of a name nobody has.
    let asked_for = Username::from_storage(typed);
    member_named(pool, &asked_for)
        .await?
        .ok_or(AppError::NoMember)
}
